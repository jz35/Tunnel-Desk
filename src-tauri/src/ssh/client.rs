use std::{
    future::Future,
    net::{Shutdown, SocketAddr},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use russh::{Disconnect, client};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::watch,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

use super::{
    Authentication,
    auth::{AgentUnavailableError, authenticate},
    forwarding::{Forwarding, TrafficCounters},
    handler::{HostKeyVerifier, PinnedHandler, Trust},
    remote_exec::{
        ListenerBindings, ListenerCheck, ListenerCheckError, RemoteEnvInspection, RemoteProbe,
        parse_remote_env_inspection, run_probe, run_script_capture,
    },
};
use crate::{
    diagnostics::{DiagnosticTarget, ProbeOutcome, ProbeResult, classify_curl},
    error::{AppError, AppResult, ErrorCode},
    events::DisconnectReport,
    host_keys::cancelled,
};

const LOOPBACK: &str = "127.0.0.1";
const NETWORK_TIMEOUT: Duration = Duration::from_secs(15);
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy)]
pub enum ProxyProtocol {
    Http,
    Socks5,
}

#[derive(Clone, Copy)]
pub enum ProbeTarget {
    Example,
    OpenAiApi,
}

impl ProbeTarget {
    pub(crate) fn url(self) -> &'static str {
        match self {
            Self::Example => "https://example.com/",
            Self::OpenAiApi => "https://api.openai.com/v1/models",
        }
    }
}

pub struct SshSession {
    handle: client::Handle<PinnedHandler>,
    forwarding: Arc<Forwarding>,
    stop: CancellationToken,
    remote_port: Option<u16>,
    listener_check: Option<ListenerCheck>,
    requested_forward: bool,
    synced_remote_env: bool,
    transport_ended: bool,
    transport_guard: Option<TransportGuard>,
    jump_handle: Option<client::Handle<PinnedHandler>>,
    jump_transport_guard: Option<TransportGuard>,
}

struct TransportGuard(std::net::TcpStream);

impl Drop for TransportGuard {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum SshError {
    #[error(transparent)]
    Russh(#[from] russh::Error),
    #[error(transparent)]
    Trust(#[from] AppError),
}

impl SshSession {
    pub async fn connect(
        address: (&str, u16),
        username: &str,
        fingerprint: String,
        auth: Authentication,
        target: SocketAddr,
        stop: CancellationToken,
    ) -> Result<Self> {
        ensure!(
            target.ip().is_loopback() && target.port() != 0,
            "Local target must be a loopback address with a port"
        );
        ensure!(
            fingerprint.starts_with("SHA256:"),
            "An independently verified SHA256 host fingerprint is required"
        );
        let forwarding = Arc::new(Forwarding::new(target));
        let config = client::Config {
            keepalive_interval: Some(Duration::from_secs(15)),
            keepalive_max: 3,
            ..Default::default()
        };
        let handshake = async {
            client::connect(
                Arc::new(config),
                address,
                PinnedHandler {
                    trust: Trust::Pinned(fingerprint),
                    forwarding: Arc::clone(&forwarding),
                },
            )
            .await
            .context("SSH handshake or host fingerprint verification failed")
        };
        let handle = run_bounded(&stop, "SSH connection", handshake).await?;
        let mut session = Self {
            handle,
            forwarding,
            stop,
            remote_port: None,
            listener_check: None,
            requested_forward: false,
            synced_remote_env: false,
            transport_ended: false,
            transport_guard: None,
            jump_handle: None,
            jump_transport_guard: None,
        };
        let authentication = authenticate(&mut session.handle, username, auth);
        if let Err(error) = run_bounded(&session.stop, "SSH authentication", authentication).await {
            let _ = session.close().await;
            return Err(error);
        }
        Ok(session)
    }

    pub(crate) async fn open_verified(
        address: (&str, u16),
        target: SocketAddr,
        stop: CancellationToken,
        verify: HostKeyVerifier,
        confirming: watch::Receiver<bool>,
    ) -> AppResult<Self> {
        let (handle, forwarding, guard) =
            connect_tcp_verified(address, target, &stop, verify, confirming).await?;
        Ok(Self {
            handle,
            forwarding,
            stop,
            remote_port: None,
            listener_check: None,
            requested_forward: false,
            synced_remote_env: false,
            transport_ended: false,
            transport_guard: Some(guard),
            jump_handle: None,
            jump_transport_guard: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn open_via_jump(
        jump_address: (&str, u16),
        jump_username: &str,
        jump_auth: Authentication,
        jump_verify: HostKeyVerifier,
        jump_confirming: watch::Receiver<bool>,
        target_address: (&str, u16),
        target: SocketAddr,
        stop: CancellationToken,
        target_verify: HostKeyVerifier,
        target_confirming: watch::Receiver<bool>,
    ) -> AppResult<Self> {
        let (mut jump_handle, _jump_forwarding, jump_guard) =
            connect_tcp_verified(jump_address, target, &stop, jump_verify, jump_confirming)
                .await?;
        if let Err(error) =
            authenticate_handle(&mut jump_handle, jump_username, jump_auth, &stop).await
        {
            close_handle(jump_handle, Some(jump_guard), "Jump tunnel closed").await;
            return Err(error);
        }
        let channel = tokio::select! {
            biased;
            _ = stop.cancelled() => {
                close_handle(jump_handle, Some(jump_guard), "Jump tunnel closed").await;
                return Err(cancelled());
            }
            result = timeout(
                NETWORK_TIMEOUT,
                jump_handle.channel_open_direct_tcpip(
                    target_address.0,
                    u32::from(target_address.1),
                    LOOPBACK,
                    0,
                ),
            ) => {
                match result {
                    Ok(Ok(channel)) => channel,
                    Ok(Err(error)) => {
                        close_handle(jump_handle, Some(jump_guard), "Jump tunnel closed").await;
                        return Err(match error {
                            russh::Error::Disconnect | russh::Error::SendError => network_error(),
                            _ => connection_error(),
                        });
                    }
                    Err(_) => {
                        close_handle(jump_handle, Some(jump_guard), "Jump tunnel closed").await;
                        return Err(ssh_timeout());
                    }
                }
            }
        };
        let forwarding = Arc::new(Forwarding::new(target));
        let deadline = tokio::time::Instant::now() + NETWORK_TIMEOUT;
        let handle = match handshake_verified(
            channel.into_stream(),
            Arc::clone(&forwarding),
            &stop,
            target_verify,
            target_confirming,
            deadline,
        )
        .await
        {
            Ok(handle) => handle,
            Err(error) => {
                close_handle(jump_handle, Some(jump_guard), "Jump tunnel closed").await;
                return Err(error);
            }
        };
        Ok(Self {
            handle,
            forwarding,
            stop,
            remote_port: None,
            listener_check: None,
            requested_forward: false,
            synced_remote_env: false,
            transport_ended: false,
            transport_guard: None,
            jump_handle: Some(jump_handle),
            jump_transport_guard: Some(jump_guard),
        })
    }

    pub(crate) async fn authenticate(
        &mut self,
        username: &str,
        auth: Authentication,
    ) -> AppResult<()> {
        authenticate_handle(&mut self.handle, username, auth, &self.stop).await
    }

    pub(crate) async fn open_forward(&mut self, port: u16) -> AppResult<()> {
        self.check_remote_port_available(port).await?;
        self.requested_forward = true;
        tokio::select! {
            biased;
            _ = self.stop.cancelled() => return Err(cancelled()),
            result = timeout(NETWORK_TIMEOUT, self.handle.tcpip_forward(LOOPBACK, u32::from(port))) => {
                result.map_err(|_| ssh_timeout())?.map_err(|error| match error {
                    russh::Error::Disconnect | russh::Error::SendError => network_error(),
                    _ => AppError::new(ErrorCode::ForwardRequestRejected, "The SSH server did not accept the remote forwarding request"),
                })?;
            }
        }
        self.remote_port = Some(port);
        self.verify_remote_forward(port).await
    }

    pub(crate) async fn wait_transport_closed(&self) {
        while !self.handle.is_closed() {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    pub async fn request_remote_forward(&mut self, port: u16) -> Result<u16> {
        ensure!(
            self.remote_port.is_none(),
            "A remote listener is already registered"
        );
        ensure!(
            port == 0 || port >= 1024,
            "Remote port must be zero (automatic) or at least 1024"
        );
        if port != 0 {
            self.check_remote_port_available(port).await?;
        }
        let request = async {
            self.handle
                .tcpip_forward(LOOPBACK, u32::from(port))
                .await
                .context("Server did not accept the remote forwarding request")
        };
        self.requested_forward = true;
        let allocated = run_bounded(&self.stop, "Remote forwarding request", request).await?;
        let port = if port == 0 {
            u16::try_from(allocated)?
        } else {
            port
        };
        ensure!(port >= 1024, "Server returned an invalid forwarded port");
        self.remote_port = Some(port);
        self.verify_remote_forward(port).await?;
        Ok(port)
    }

    async fn check_remote_port_available(&mut self, port: u16) -> AppResult<()> {
        if self.select_listener_check(port).await? != ListenerBindings::Absent {
            return Err(AppError::new(
                ErrorCode::ListenerPortInUse,
                "The requested remote port already has a TCP listener",
            ));
        }
        Ok(())
    }

    async fn select_listener_check(&mut self, port: u16) -> AppResult<ListenerBindings> {
        let (check, bindings) = ListenerCheck::select(&self.handle, port, &self.stop)
            .await
            .map_err(listener_error)?;
        self.listener_check = Some(check);
        Ok(bindings)
    }

    async fn verify_remote_forward(&mut self, port: u16) -> AppResult<()> {
        let bindings = match self.listener_check {
            Some(check) => check
                .read(&self.handle, port, &self.stop)
                .await
                .map_err(listener_error),
            None => self.select_listener_check(port).await,
        };
        if self.stop.is_cancelled() {
            return Err(cancelled());
        }
        match bindings? {
            ListenerBindings::Absent => {
                return Err(AppError::new(
                    ErrorCode::ListenerUnverified,
                    "No remote listener was found on the forwarded port",
                ));
            }
            ListenerBindings::OtherAddress => {
                return Err(AppError::new(
                    ErrorCode::ListenerAddressMismatch,
                    "The remote port is listening on an address other than 127.0.0.1",
                ));
            }
            ListenerBindings::Ipv4Loopback => {}
        }
        self.forwarding.enable(port);
        Ok(())
    }

    pub async fn probe_https(&self, protocol: ProxyProtocol, target: ProbeTarget) -> Result<u16> {
        self.probe_target(
            protocol,
            &DiagnosticTarget::parse(target.url())?,
            &self.stop,
        )
        .await
        .http_status
        .context("No valid HTTP status returned")
    }

    pub(crate) async fn probe_target(
        &self,
        protocol: ProxyProtocol,
        target: &DiagnosticTarget,
        stop: &CancellationToken,
    ) -> ProbeResult {
        let Some(port) = self.remote_port else {
            return ProbeResult::new(ProbeOutcome::ExecUnavailable);
        };
        let curl_result = match run_probe(
            &self.handle,
            RemoteProbe::Https {
                protocol,
                port,
                target,
            },
            stop,
        )
        .await
        {
            Ok(output) => classify_curl(output.exit, &output.stdout),
            Err(outcome) => ProbeResult::new(outcome),
        };
        if curl_result.outcome != ProbeOutcome::ToolUnavailable {
            return curl_result;
        }
        match run_probe(
            &self.handle,
            RemoteProbe::HttpsPython {
                protocol,
                port,
                target,
            },
            stop,
        )
        .await
        {
            Ok(output) => classify_curl(output.exit, &output.stdout),
            Err(outcome) => ProbeResult::new(outcome),
        }
    }

    pub(crate) async fn sync_remote_env(&mut self, lines: Vec<String>) -> AppResult<()> {
        let output = run_probe(&self.handle, RemoteProbe::SyncRemoteEnv { lines: &lines }, &self.stop)
            .await
            .map_err(remote_exec_error)?;
        if output.exit != Some(0) {
            return Err(AppError::new(
                ErrorCode::ListenerExecUnavailable,
                "Could not update remote ~/.ssh/environment",
            ));
        }
        self.synced_remote_env = true;
        Ok(())
    }

    pub(crate) async fn clear_remote_env(&mut self) -> AppResult<()> {
        let stop = CancellationToken::new();
        let output = run_probe(&self.handle, RemoteProbe::ClearRemoteEnv, &stop)
            .await
            .map_err(remote_exec_error)?;
        if output.exit != Some(0) {
            return Err(AppError::new(
                ErrorCode::ListenerExecUnavailable,
                "Could not clear remote ~/.ssh/environment",
            ));
        }
        self.synced_remote_env = false;
        Ok(())
    }

    pub(crate) async fn inspect_remote_env(
        &self,
        expected_port: u16,
        stop: &CancellationToken,
    ) -> AppResult<RemoteEnvInspection> {
        let output = run_probe(&self.handle, RemoteProbe::InspectRemoteEnv, stop)
            .await
            .map_err(remote_exec_error)?;
        if output.exit != Some(0) {
            return Err(AppError::new(
                ErrorCode::ListenerOutputInvalid,
                "Could not inspect remote SSH environment",
            ));
        }
        let stdout = std::str::from_utf8(&output.stdout).map_err(|_| {
            AppError::new(
                ErrorCode::ListenerOutputInvalid,
                "Remote SSH environment inspection returned invalid UTF-8",
            )
        })?;
        parse_remote_env_inspection(stdout, expected_port).ok_or_else(|| {
            AppError::new(
                ErrorCode::ListenerOutputInvalid,
                "Remote SSH environment inspection returned unrecognized output",
            )
        })
    }

    pub(crate) async fn enable_permit_user_environment(
        &self,
        stop: &CancellationToken,
    ) -> AppResult<()> {
        let output = run_probe(&self.handle, RemoteProbe::EnablePermitUserEnvironment, stop)
            .await
            .map_err(remote_exec_error)?;
        match output.exit {
            Some(0) => Ok(()),
            Some(13) => Err(AppError::new(
                ErrorCode::ListenerExecUnavailable,
                "Root or passwordless sudo privileges are required to update /etc/ssh/sshd_config",
            )),
            Some(5) => Err(AppError::new(
                ErrorCode::ListenerOutputInvalid,
                "sshd -t rejected the updated sshd_config; restored backup",
            )),
            _ => Err(AppError::new(
                ErrorCode::ListenerExecUnavailable,
                "Could not enable PermitUserEnvironment or reload sshd",
            )),
        }
    }

    pub(crate) async fn install_authorized_key(
        &self,
        public_key: &str,
        stop: &CancellationToken,
    ) -> AppResult<bool> {
        let output = run_probe(
            &self.handle,
            RemoteProbe::InstallAuthorizedKey { public_key },
            stop,
        )
        .await
        .map_err(remote_exec_error)?;
        if output.exit != Some(0) {
            return Err(AppError::new(
                ErrorCode::ListenerExecUnavailable,
                "Could not write public key to remote authorized_keys",
            ));
        }
        let stdout = std::str::from_utf8(&output.stdout).unwrap_or_default().trim();
        match stdout {
            "ADDED" => Ok(true),
            "EXISTS" => Ok(false),
            _ => Err(AppError::new(
                ErrorCode::ListenerOutputInvalid,
                "Remote authorized_keys update returned unexpected output",
            )),
        }
    }

    pub(crate) async fn inspect_remote_tools(
        &self,
        proxy_url: &str,
        stop: &CancellationToken,
    ) -> AppResult<crate::remote_tools::RemoteToolsInspection> {
        let script = crate::remote_tools::build_inspect_script();
        let output = run_script_capture(
            &self.handle,
            script,
            Duration::from_secs(20),
            64 * 1024,
            stop,
        )
        .await
        .map_err(remote_exec_error)?;
        let stdout = std::str::from_utf8(&output.stdout).unwrap_or_default();
        Ok(crate::remote_tools::parse_inspect_output(stdout, proxy_url))
    }

    pub(crate) async fn open_session_channel(
        &self,
        stop: &CancellationToken,
    ) -> AppResult<russh::Channel<client::Msg>> {
        tokio::select! {
            biased;
            _ = stop.cancelled() => Err(cancelled()),
            result = timeout(NETWORK_TIMEOUT, self.handle.channel_open_session()) => {
                result
                    .map_err(|_| ssh_timeout())?
                    .map_err(|_| AppError::new(ErrorCode::ListenerExecUnavailable, "Could not open remote SSH channel"))
            }
        }
    }

    pub async fn verify_fixture(&self, expected_body: &str) -> Result<()> {
        let port = self.remote_port.context("No active remote listener")?;
        let output = self
            .read_success(RemoteProbe::Fixture(port), &self.stop)
            .await?;
        ensure!(
            output == expected_body,
            "Response from the local fixture did not match"
        );
        Ok(())
    }

    pub fn accepted_channels(&self) -> usize {
        self.forwarding.accepted()
    }

    pub fn traffic(&self) -> TrafficCounters {
        self.forwarding.traffic()
    }

    pub async fn close(mut self) -> Result<()> {
        let report = self.cleanup().await;
        ensure!(
            report.local_cleanup_complete,
            "SSH transport or forwarding tasks did not stop"
        );
        ensure!(
            report.remote_listener_release_confirmed != Some(false),
            "Remote listener release was not confirmed"
        );
        Ok(())
    }

    pub(crate) async fn cleanup(&mut self) -> DisconnectReport {
        self.forwarding.disable();
        if self.synced_remote_env && !self.transport_ended {
            let _ = timeout(CLEANUP_TIMEOUT, self.clear_remote_env()).await;
        }
        let mut release = None;
        if self.requested_forward {
            release = Some(
                !self.transport_ended
                    && self.remote_port.is_some()
                    && self.cancel_and_verify_listener().await.is_ok(),
            );
        }
        if !self.transport_ended {
            let _ = timeout(
                CLEANUP_TIMEOUT,
                self.handle
                    .disconnect(Disconnect::ByApplication, "Tunnel closed", ""),
            )
            .await;
            self.transport_ended = timeout(CLEANUP_TIMEOUT, &mut self.handle).await.is_ok();
            if !self.transport_ended && self.transport_guard.take().is_some() {
                let _ = (&mut self.handle).await;
                self.transport_ended = true;
            }
        }
        if let Some(jump_handle) = self.jump_handle.take() {
            close_handle(
                jump_handle,
                self.jump_transport_guard.take(),
                "Jump tunnel closed",
            )
            .await;
            if !self.transport_ended {
                self.transport_ended = timeout(CLEANUP_TIMEOUT, &mut self.handle).await.is_ok();
            }
        }
        let drained = if self.transport_ended {
            self.forwarding.wait_for_tasks().await;
            true
        } else {
            timeout(CLEANUP_TIMEOUT, self.forwarding.wait_for_tasks())
                .await
                .is_ok()
        };
        DisconnectReport {
            local_cleanup_complete: self.transport_ended && drained,
            remote_listener_release_confirmed: release,
        }
    }

    async fn cancel_and_verify_listener(&mut self) -> Result<()> {
        let Some(port) = self.remote_port.take() else {
            return Ok(());
        };
        let cancel_and_verify = async {
            self.handle
                .cancel_tcpip_forward(LOOPBACK, u32::from(port))
                .await
                .context("Remote forwarding cancellation failed")?;
            let stop = CancellationToken::new();
            let bindings = match self.listener_check.take() {
                Some(check) => check.read(&self.handle, port, &stop).await?,
                None => ListenerCheck::select(&self.handle, port, &stop).await?.1,
            };
            ensure!(
                bindings == ListenerBindings::Absent,
                "A listener is still present on the remote port after cancellation"
            );
            Ok(())
        };
        timeout(CLEANUP_TIMEOUT, cancel_and_verify)
            .await
            .context("Could not confirm remote listener release before the deadline")?
    }

    async fn read_success(
        &self,
        probe: RemoteProbe<'_>,
        stop: &CancellationToken,
    ) -> Result<String> {
        let output = run_probe(&self.handle, probe, stop)
            .await
            .map_err(|outcome| anyhow::anyhow!("Remote inspection failed: {outcome:?}"))?;
        ensure!(
            output.exit == Some(0),
            "Remote inspection failed (exit status {:?})",
            output.exit
        );
        String::from_utf8(output.stdout).context("Remote inspection did not return UTF-8")
    }
}

fn remote_exec_error(outcome: ProbeOutcome) -> AppError {
    match outcome {
        ProbeOutcome::Cancelled => cancelled(),
        ProbeOutcome::TimedOut => ssh_timeout(),
        ProbeOutcome::ExecUnavailable => AppError::new(
            ErrorCode::ListenerExecUnavailable,
            "Could not execute remote SSH command",
        ),
        _ => AppError::new(
            ErrorCode::ListenerOutputInvalid,
            "Remote SSH command returned invalid output",
        ),
    }
}

fn ssh_timeout() -> AppError {
    AppError::new(ErrorCode::SshTimeout, "The SSH stage timed out")
}

fn connection_error() -> AppError {
    AppError::new(ErrorCode::SshConnection, "The SSH handshake failed")
}

fn listener_error(error: ListenerCheckError) -> AppError {
    let (code, message) = match error {
        ListenerCheckError::ToolUnavailable => (
            ErrorCode::ListenerToolUnavailable,
            "No supported remote listener tool is available",
        ),
        ListenerCheckError::ExecUnavailable => (
            ErrorCode::ListenerExecUnavailable,
            "Could not execute a remote listener check over SSH",
        ),
        ListenerCheckError::TimedOut => (
            ErrorCode::ListenerCheckTimedOut,
            "Remote listener inspection timed out",
        ),
        ListenerCheckError::InvalidOutput => (
            ErrorCode::ListenerOutputInvalid,
            "Remote listener inspection failed or returned invalid output",
        ),
        ListenerCheckError::Cancelled => return cancelled(),
    };
    AppError::new(code, message)
}

fn network_error() -> AppError {
    AppError::new(
        ErrorCode::SshNetwork,
        "The SSH network connection was interrupted or unavailable",
    )
}

fn network_or_connection(error: std::io::Error) -> AppError {
    use std::io::ErrorKind::*;
    match error.kind() {
        ConnectionRefused | ConnectionReset | ConnectionAborted | NetworkDown
        | NetworkUnreachable | HostUnreachable | TimedOut | NotConnected | BrokenPipe
        | UnexpectedEof => network_error(),
        _ => connection_error(),
    }
}

impl Drop for SshSession {
    fn drop(&mut self) {
        self.forwarding.disable();
    }
}

async fn connect_tcp_verified(
    address: (&str, u16),
    target: SocketAddr,
    stop: &CancellationToken,
    verify: HostKeyVerifier,
    confirming: watch::Receiver<bool>,
) -> AppResult<(client::Handle<PinnedHandler>, Arc<Forwarding>, TransportGuard)> {
    let forwarding = Arc::new(Forwarding::new(target));
    let deadline = tokio::time::Instant::now() + NETWORK_TIMEOUT;
    let socket = tokio::select! {
        biased;
        _ = stop.cancelled() => return Err(cancelled()),
        result = tokio::time::timeout_at(deadline, tokio::net::TcpStream::connect(address)) => {
            result
                .map_err(|_| ssh_timeout())?
                .and_then(tokio::net::TcpStream::into_std)
                .map_err(network_or_connection)?
        }
    };
    let guard = TransportGuard(socket.try_clone().map_err(|_| connection_error())?);
    let socket = tokio::net::TcpStream::from_std(socket).map_err(|_| connection_error())?;
    let handle = handshake_verified(
        socket,
        Arc::clone(&forwarding),
        stop,
        verify,
        confirming,
        deadline,
    )
    .await?;
    Ok((handle, forwarding, guard))
}

async fn handshake_verified<S>(
    stream: S,
    forwarding: Arc<Forwarding>,
    stop: &CancellationToken,
    verify: HostKeyVerifier,
    mut confirming: watch::Receiver<bool>,
    deadline: tokio::time::Instant,
) -> AppResult<client::Handle<PinnedHandler>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let config = Arc::new(client::Config {
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
        ..Default::default()
    });
    let handshake = client::connect_stream(
        config,
        stream,
        PinnedHandler {
            trust: Trust::Verify(verify),
            forwarding,
        },
    );
    tokio::pin!(handshake);
    tokio::select! {
        biased;
        _ = stop.cancelled() => return Err(cancelled()),
        result = &mut handshake => result,
        Ok(()) = async { confirming.wait_for(|waiting| *waiting).await.map(|_| ()) } => {
            tokio::select! {
                biased;
                _ = stop.cancelled() => return Err(cancelled()),
                result = timeout(Duration::from_secs(138), &mut handshake) => result.map_err(|_| ssh_timeout())?,
            }
        }
        _ = tokio::time::sleep_until(deadline) => return Err(ssh_timeout()),
    }
    .map_err(|error| match error {
        SshError::Trust(error) => error,
        SshError::Russh(russh::Error::UnknownKey) => {
            AppError::new(ErrorCode::HostKeyRejected, "The SSH host key was rejected")
        }
        SshError::Russh(russh::Error::IO(error)) => network_or_connection(error),
        SshError::Russh(russh::Error::Disconnect) => network_error(),
        SshError::Russh(_) => connection_error(),
    })
}

async fn authenticate_handle(
    handle: &mut client::Handle<PinnedHandler>,
    username: &str,
    auth: Authentication,
    stop: &CancellationToken,
) -> AppResult<()> {
    tokio::select! {
        biased;
        _ = stop.cancelled() => Err(cancelled()),
        result = timeout(NETWORK_TIMEOUT, authenticate(handle, username, auth)) => {
            result.map_err(|_| ssh_timeout())?.map_err(|error| {
                if matches!(
                    error.downcast_ref::<russh::Error>(),
                    Some(russh::Error::Disconnect | russh::Error::SendError)
                ) {
                    network_error()
                } else if error.downcast_ref::<AgentUnavailableError>().is_some() {
                    AppError::new(
                        ErrorCode::AgentUnavailable,
                        "The system SSH agent is unavailable or has no keys loaded",
                    )
                } else {
                    AppError::new(
                        ErrorCode::SshAuthentication,
                        "SSH authentication failed. Check the credentials and supported methods.",
                    )
                }
            })
        }
    }
}

async fn close_handle(
    mut handle: client::Handle<PinnedHandler>,
    guard: Option<TransportGuard>,
    reason: &str,
) {
    let _ = timeout(
        CLEANUP_TIMEOUT,
        handle.disconnect(Disconnect::ByApplication, reason, ""),
    )
    .await;
    if timeout(CLEANUP_TIMEOUT, &mut handle).await.is_err()
        && let Some(guard) = guard
    {
        drop(guard);
        let _ = timeout(CLEANUP_TIMEOUT, &mut handle).await;
    }
}

async fn run_bounded<T>(
    stop: &CancellationToken,
    stage: &str,
    job: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! {
        biased;
        _ = stop.cancelled() => bail!("{stage} cancelled"),
        result = timeout(NETWORK_TIMEOUT, job) => result.with_context(|| format!("{stage} timed out"))?,
    }
}
