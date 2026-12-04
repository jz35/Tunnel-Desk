use std::{
    future::Future,
    net::{Shutdown, SocketAddr},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use russh::{Disconnect, client};
use tokio::{sync::watch, time::timeout};
use tokio_util::sync::CancellationToken;

use super::{
    Authentication,
    auth::authenticate,
    forwarding::Forwarding,
    handler::{HostKeyVerifier, PinnedHandler, Trust},
    remote_exec::{RemoteProbe, run_probe},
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
    requested_forward: bool,
    transport_ended: bool,
    transport_guard: Option<TransportGuard>,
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
            requested_forward: false,
            transport_ended: false,
            transport_guard: None,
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
        mut confirming: watch::Receiver<bool>,
    ) -> AppResult<Self> {
        let forwarding = Arc::new(Forwarding::new(target));
        let config = Arc::new(client::Config {
            keepalive_interval: Some(Duration::from_secs(15)),
            keepalive_max: 3,
            ..Default::default()
        });
        let deadline = tokio::time::Instant::now() + NETWORK_TIMEOUT;
        let socket = tokio::select! {
            biased;
            _ = stop.cancelled() => return Err(cancelled()),
            result = tokio::time::timeout_at(deadline, tokio::net::TcpStream::connect(address)) => {
                result.map_err(|_| ssh_timeout())?.and_then(tokio::net::TcpStream::into_std)
                    .map_err(network_or_connection)?
            }
        };
        let guard = TransportGuard(socket.try_clone().map_err(|_| connection_error())?);
        let socket = tokio::net::TcpStream::from_std(socket).map_err(|_| connection_error())?;
        let handshake = client::connect_stream(
            config,
            socket,
            PinnedHandler {
                trust: Trust::Verify(verify),
                forwarding: Arc::clone(&forwarding),
            },
        );
        tokio::pin!(handshake);
        let handle = tokio::select! {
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
        }.map_err(|error| match error {
            SshError::Trust(error) => error,
            SshError::Russh(russh::Error::UnknownKey) => AppError::new(ErrorCode::HostKeyRejected, "The SSH host key was rejected"),
            SshError::Russh(russh::Error::IO(error)) => network_or_connection(error),
            SshError::Russh(russh::Error::Disconnect) => network_error(),
            SshError::Russh(_) => connection_error(),
        })?;
        Ok(Self {
            handle,
            forwarding,
            stop,
            remote_port: None,
            requested_forward: false,
            transport_ended: false,
            transport_guard: Some(guard),
        })
    }

    pub(crate) async fn authenticate(
        &mut self,
        username: &str,
        auth: Authentication,
    ) -> AppResult<()> {
        tokio::select! {
            biased;
            _ = self.stop.cancelled() => Err(cancelled()),
            result = timeout(NETWORK_TIMEOUT, authenticate(&mut self.handle, username, auth)) => {
                result.map_err(|_| ssh_timeout())?.map_err(|error| {
                    if matches!(error.downcast_ref::<russh::Error>(), Some(russh::Error::Disconnect | russh::Error::SendError)) {
                        network_error()
                    } else {
                        AppError::new(ErrorCode::SshAuthentication, "SSH authentication failed. Check the credentials and supported methods.")
                    }
                })
            }
        }
    }

    pub(crate) async fn open_forward(&mut self, port: u16) -> AppResult<()> {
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
        let binding = self.read_remote_bindings(port, &self.stop).await;
        if self.stop.is_cancelled() {
            return Err(cancelled());
        }
        if !binding.is_ok_and(|output| only_ipv4_loopback(&output, port)) {
            return Err(AppError::new(
                ErrorCode::ListenerUnverified,
                "Could not verify that the remote listener is confined to loopback",
            ));
        }
        self.forwarding.enable(port);
        Ok(())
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
        let binding = self.read_remote_bindings(port, &self.stop).await?;
        ensure!(
            only_ipv4_loopback(&binding, port),
            "Remote listener is missing or is not confined to IPv4 loopback; forwarding disabled"
        );
        self.forwarding.enable(port);
        Ok(port)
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
        match run_probe(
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
            let output = self
                .read_remote_bindings(port, &CancellationToken::new())
                .await?;
            ensure!(
                output.trim().is_empty(),
                "A listener is still present on the test port after cancellation"
            );
            Ok(())
        };
        timeout(CLEANUP_TIMEOUT, cancel_and_verify)
            .await
            .context("Could not confirm remote listener release before the deadline")?
    }

    async fn read_remote_bindings(&self, port: u16, stop: &CancellationToken) -> Result<String> {
        self.read_success(RemoteProbe::Listener(port), stop).await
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

fn ssh_timeout() -> AppError {
    AppError::new(ErrorCode::SshTimeout, "The SSH stage timed out")
}

fn connection_error() -> AppError {
    AppError::new(ErrorCode::SshConnection, "The SSH handshake failed")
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

fn only_ipv4_loopback(output: &str, port: u16) -> bool {
    let mut lines = output.lines().filter(|line| !line.trim().is_empty());
    let expected = format!("{LOOPBACK}:{port}");
    let valid_line = |line: &str| line.split_ascii_whitespace().nth(3) == Some(expected.as_str());
    lines.next().is_some_and(valid_line) && lines.all(valid_line)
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

#[cfg(test)]
mod tests {
    use super::only_ipv4_loopback;

    #[test]
    fn listener_verification_fails_closed() {
        let port = 17892;
        let expected = "LISTEN 0 128 127.0.0.1:17892 0.0.0.0:*";
        assert!(only_ipv4_loopback(expected, port));
        assert!(!only_ipv4_loopback("", port));
        assert!(!only_ipv4_loopback(expected, 17893));
        let public = "LISTEN 0 128 0.0.0.0:17892 0.0.0.0:*";
        assert!(!only_ipv4_loopback(public, port));
        assert!(!only_ipv4_loopback(&format!("{expected}\n{public}"), port));
    }
}
