use std::{
    collections::HashMap,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
    time::{Instant, timeout},
};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use super::{
    Operation, ProbeRequest, RemoteSessionOp,
    retry::{RetryClass, STABLE_CONNECTION, classify_failure, jitter, retry_delay},
};
use crate::{
    credentials::missing_credential,
    diagnostics::{
        DiagnosticSource, DiagnosticTarget, ProbeJob, ProbeOutcome, ProbeResult, check_proxy,
    },
    error::{AppError, AppResult, ErrorCode, FailureStage},
    events::{ConnectionState, DisconnectReport, Health, TrafficSnapshot},
    host_keys::{Endpoint, HostKey, HostKeyContext, cancelled},
    models::{
        AuthMethod, DEFAULT_NO_PROXY, JumpHostConfig, ProxyProtocol, SecretString, ServerDraft,
        ServerRecord,
    },
    proxy_commands::remote_env_lines,
    server_service::ServerService,
    ssh::{
        Authentication, HostKeyVerifier, KeyReadError, RemoteEnvInspection, RemoteEnvSyncStatus,
        SshSession, SshdDirectiveState, read_private_key,
    },
};

const LOCAL_PERIOD: Duration = Duration::from_secs(30);
const FULL_PERIOD: Duration = Duration::from_secs(300);
const HEALTH_EXPIRY: Duration = Duration::from_secs(600);

pub(crate) async fn run(
    service: Arc<ServerService>,
    operation: Arc<Operation>,
    config: ServerRecord,
    supplied: Option<SecretString>,
    mut probes: mpsc::Receiver<ProbeRequest>,
    mut remote_ops: mpsc::Receiver<RemoteSessionOp>,
) {
    let mut context = operation.context;
    let draft = config.view.draft;
    let secret = tokio::select! {
        biased;
        _ = operation.stop.cancelled() => Err(cancelled()),
        value = service.resolve_tunnel_secret(config.credential_ref, supplied) => value,
    };
    let secret = match secret {
        Ok(secret) => secret,
        Err(error) => {
            let failure = (!operation.stop.is_cancelled())
                .then_some((FailureStage::Authenticate, error.code));
            service.tunnels.finish(context, failure, no_listener());
            return;
        }
    };
    let operation_key = Mutex::new(HashMap::new());
    let mut retries = 0usize;
    loop {
        let stop = operation.stop.child_token();
        let attempt = Attempt {
            service: &service,
            context,
            draft: &draft,
            stop: &stop,
            operation_key: &operation_key,
        };
        let (failure, report, stable) = attempt
            .run(secret.as_ref(), &mut probes, &mut remote_ops)
            .await;
        let (stage, error) = failure;
        let can_retry = draft.auto_reconnect
            && report.local_cleanup_complete
            && classify_failure(stage, error.code) == RetryClass::Transient
            && !operation.stop.is_cancelled();
        if !can_retry {
            let failure = if !report.local_cleanup_complete {
                Some((FailureStage::Cleanup, ErrorCode::CleanupIncomplete))
            } else if operation.stop.is_cancelled() || error.code == ErrorCode::Cancelled {
                None
            } else {
                Some((stage, error.code))
            };
            service.tunnels.finish(context, failure, report);
            return;
        }
        if stable {
            retries = 0;
        }
        let delay = retry_delay(retries, jitter());
        retries = retries.saturating_add(1);
        service
            .tunnels
            .waiting_retry(context, stage, error.code, report, delay);
        tokio::select! {
            biased;
            _ = operation.stop.cancelled() => {},
            _ = tokio::time::sleep(delay) => {},
        }
        if let Some(next) = service.tunnels.begin_retry(context) {
            context = next;
        } else {
            let failure = (!operation.stop.is_cancelled()).then_some((stage, error.code));
            service.tunnels.finish(context, failure, report);
            return;
        }
    }
}

type Failure = (FailureStage, AppError);

struct Attempt<'a> {
    service: &'a Arc<ServerService>,
    context: HostKeyContext,
    draft: &'a ServerDraft,
    stop: &'a CancellationToken,
    operation_key: &'a Mutex<HashMap<Endpoint, HostKey>>,
}

impl Attempt<'_> {
    async fn run(
        &self,
        secret: Option<&SecretString>,
        probes: &mut mpsc::Receiver<ProbeRequest>,
        remote_ops: &mut mpsc::Receiver<RemoteSessionOp>,
    ) -> (Failure, DisconnectReport, bool) {
        let mut session = None;
        let mut connected = None;
        let result: Result<(), Failure> = async {
            let target = check_proxy(&self.draft.proxy, self.stop).await.map_err(|error| (FailureStage::LocalProxy, error))?;
            self.phase(ConnectionState::Connecting);
            let mut ssh = self.open(target).await.map_err(|error| {
                let stage = match error.code {
                    ErrorCode::HostKeyChanged | ErrorCode::HostKeyRejected | ErrorCode::HostKeyConfirmationExpired
                    | ErrorCode::HostKeyConfirmationRequired => FailureStage::HostKey,
                    ErrorCode::AgentUnavailable
                    | ErrorCode::SshAuthentication
                    | ErrorCode::PrivateKeyInvalid
                    | ErrorCode::CredentialMissing => FailureStage::Authenticate,
                    _ => FailureStage::SshConnect,
                };
                (stage, error)
            })?;
            self.phase(ConnectionState::Authenticating);
            let auth = build_auth(self.draft, secret).await;
            let auth = auth.map_err(|error| (FailureStage::Authenticate, error));
            let authenticated = match auth {
                Ok(auth) => ssh.authenticate(&self.draft.username, auth).await,
                Err((_, error)) => Err(error),
            };
            session = Some(ssh);
            authenticated.map_err(|error| (FailureStage::Authenticate, error))?;
            self.phase(ConnectionState::OpeningForward);
            let ssh = session.as_mut().expect("open SSH session");
            ssh.open_forward(self.draft.remote_port).await.map_err(|error| {
                let stage = if error.code.is_listener_check() {
                    FailureStage::VerifyListener
                } else {
                    FailureStage::OpenForward
                };
                (stage, error)
            })?;
            self.phase(ConnectionState::Connected);
            connected = Some(Instant::now());
            self.run_post_connect_hooks(ssh, target, secret).await;
            if self.stop.is_cancelled() {
                return Err((FailureStage::Transport, cancelled()));
            }
            let diagnostics = self.observe(ssh, target, secret, probes, remote_ops);
            tokio::pin!(diagnostics);
            let error = tokio::select! {
                biased;
                _ = self.stop.cancelled() => cancelled(),
                _ = ssh.wait_transport_closed() => AppError::new(ErrorCode::TransportLost, "The SSH session ended"),
                _ = &mut diagnostics => return Err((FailureStage::Transport, cancelled())),
            };
            self.stop.cancel();
            diagnostics.await;
            Err((FailureStage::Transport, error))
        }.await;
        let stable = connected.is_some_and(|time| time.elapsed() >= STABLE_CONNECTION);
        self.phase(ConnectionState::CleaningUp);
        self.stop.cancel();
        self.service
            .host_keys
            .cancel_pending(self.context.operation_id);
        self.service.diagnostics.cancel_context(self.context);
        self.service.remote_tools.cancel_context(self.context);
        let report = match session.as_mut() {
            Some(ssh) => ssh.cleanup().await,
            None => no_listener(),
        };
        (
            result.expect_err("connection ends with an outcome"),
            report,
            stable,
        )
    }

    fn phase(&self, phase: ConnectionState) {
        self.service.tunnels.phase(self.context, phase, None);
    }

    fn build_verifier(
        &self,
        endpoint: Endpoint,
    ) -> (
        HostKeyVerifier,
        watch::Receiver<bool>,
        tokio::sync::oneshot::Receiver<HostKey>,
    ) {
        let service = self.service.clone();
        let context = self.context;
        let verify_stop = self.stop.clone();
        let previous_key = self.operation_key.lock().unwrap().get(&endpoint).cloned();
        let (remember_key, remembered_key) = tokio::sync::oneshot::channel();
        let (waiting, waiting_rx) = watch::channel(false);
        let verify: HostKeyVerifier = Box::new(move |key| {
            Box::pin(async move {
                if context.attempt_id == 1 {
                    service
                        .host_keys
                        .verify(
                            service.storage(),
                            context,
                            endpoint,
                            key.clone(),
                            &verify_stop,
                            |pending| {
                                service.tunnels.phase(
                                    context,
                                    ConnectionState::AwaitingHostKey,
                                    Some(pending),
                                );
                                waiting.send_replace(true);
                            },
                        )
                        .await?;
                } else {
                    service
                        .host_keys
                        .verify_retry(service.storage(), endpoint, &key, previous_key.as_ref())
                        .await?;
                }
                let _ = remember_key.send(key);
                Ok(())
            })
        });
        (verify, waiting_rx, remembered_key)
    }

    async fn open(&self, target: SocketAddr) -> AppResult<SshSession> {
        let target_endpoint = Endpoint {
            host: self.draft.host.clone(),
            port: self.draft.ssh_port,
        };
        let (target_verify, target_waiting_rx, mut target_remembered) =
            self.build_verifier(target_endpoint.clone());

        if let Some(jump) = &self.draft.jump_host {
            let jump_endpoint = Endpoint {
                host: jump.host.clone(),
                port: jump.ssh_port,
            };
            let (jump_verify, jump_waiting_rx, mut jump_remembered) =
                self.build_verifier(jump_endpoint.clone());
            let jump_auth = build_jump_auth(jump).await?;
            let result = SshSession::open_via_jump(
                (&jump.host, jump.ssh_port),
                &jump.username,
                jump_auth,
                jump_verify,
                jump_waiting_rx,
                (&self.draft.host, self.draft.ssh_port),
                target,
                self.stop.clone(),
                target_verify,
                target_waiting_rx,
            )
            .await;
            if let Ok(key) = jump_remembered.try_recv() {
                self.operation_key.lock().unwrap().insert(jump_endpoint, key);
            }
            if let Ok(key) = target_remembered.try_recv() {
                self.operation_key
                    .lock()
                    .unwrap()
                    .insert(target_endpoint, key);
            }
            return result;
        }

        let session = SshSession::open_verified(
            (&self.draft.host, self.draft.ssh_port),
            target,
            self.stop.clone(),
            target_verify,
            target_waiting_rx,
        )
        .await?;
        if let Ok(key) = target_remembered.try_recv() {
            self.operation_key
                .lock()
                .unwrap()
                .insert(target_endpoint, key);
        }
        Ok(session)
    }

    fn build_silent_verifier(&self, endpoint: Endpoint) -> (HostKeyVerifier, watch::Receiver<bool>) {
        let service = self.service.clone();
        let previous_key = self.operation_key.lock().unwrap().get(&endpoint).cloned();
        let (_waiting, waiting_rx) = watch::channel(false);
        let verify: HostKeyVerifier = Box::new(move |key| {
            Box::pin(async move {
                service
                    .host_keys
                    .verify_retry(service.storage(), endpoint, &key, previous_key.as_ref())
                    .await?;
                Ok(())
            })
        });
        (verify, waiting_rx)
    }

    async fn open_probe_session(
        &self,
        target: SocketAddr,
        secret: Option<&SecretString>,
    ) -> AppResult<SshSession> {
        let target_endpoint = Endpoint {
            host: self.draft.host.clone(),
            port: self.draft.ssh_port,
        };
        let (target_verify, target_waiting_rx) = self.build_silent_verifier(target_endpoint);
        let mut probe_ssh = if let Some(jump) = &self.draft.jump_host {
            let jump_endpoint = Endpoint {
                host: jump.host.clone(),
                port: jump.ssh_port,
            };
            let (jump_verify, jump_waiting_rx) = self.build_silent_verifier(jump_endpoint);
            let jump_auth = build_jump_auth(jump).await?;
            SshSession::open_via_jump(
                (&jump.host, jump.ssh_port),
                &jump.username,
                jump_auth,
                jump_verify,
                jump_waiting_rx,
                (&self.draft.host, self.draft.ssh_port),
                target,
                self.stop.clone(),
                target_verify,
                target_waiting_rx,
            )
            .await?
        } else {
            SshSession::open_verified(
                (&self.draft.host, self.draft.ssh_port),
                target,
                self.stop.clone(),
                target_verify,
                target_waiting_rx,
            )
            .await?
        };
        let auth = build_auth(self.draft, secret).await?;
        probe_ssh.authenticate(&self.draft.username, auth).await?;
        Ok(probe_ssh)
    }

    async fn inspect_remote_env_fresh(
        &self,
        ssh: &SshSession,
        target: SocketAddr,
        secret: Option<&SecretString>,
        prefer_fresh: bool,
    ) -> AppResult<RemoteEnvInspection> {
        let current = if !prefer_fresh {
            let inspection = ssh
                .inspect_remote_env(self.draft.remote_port, self.stop)
                .await?;
            if inspection.effective_for_port
                || inspection.permit_user_environment == SshdDirectiveState::Disabled
            {
                return Ok(inspection);
            }
            Some(inspection)
        } else {
            None
        };

        let fresh = timeout(Duration::from_secs(4), async {
            let mut probe_ssh = self.open_probe_session(target, secret).await?;
            let result = probe_ssh
                .inspect_remote_env(self.draft.remote_port, self.stop)
                .await;
            let _ = probe_ssh.cleanup().await;
            result
        })
        .await;
        if let Ok(Ok(inspection)) = fresh {
            return Ok(inspection);
        }
        match current {
            Some(inspection) => Ok(inspection),
            None => ssh.inspect_remote_env(self.draft.remote_port, self.stop).await,
        }
    }

    fn update_remote_env_status(&self, synced: bool, inspection: Option<&RemoteEnvInspection>) {
        let status = match inspection {
            Some(inspection) => RemoteEnvSyncStatus {
                synced,
                permit_user_environment: inspection.permit_user_environment,
                use_pam: inspection.use_pam,
                effective_in_session: inspection.effective_for_port,
                can_configure_sshd: inspection.can_configure_sshd,
            },
            None => RemoteEnvSyncStatus {
                synced,
                permit_user_environment: SshdDirectiveState::Unknown,
                use_pam: SshdDirectiveState::Unknown,
                effective_in_session: false,
                can_configure_sshd: false,
            },
        };
        self.service
            .tunnels
            .set_remote_env_status(self.context, status);
    }

    async fn run_post_connect_hooks(
        &self,
        ssh: &mut SshSession,
        target: SocketAddr,
        secret: Option<&SecretString>,
    ) {
        if self.draft.sync_remote_env && !self.stop.is_cancelled() {
            let no_proxy = self
                .service
                .get_settings()
                .await
                .map(|settings| settings.no_proxy)
                .unwrap_or_else(|_| DEFAULT_NO_PROXY.into());
            let lines = remote_env_lines(self.draft.proxy.protocol, self.draft.remote_port, &no_proxy);
            let synced = ssh.sync_remote_env(lines).await.is_ok();
            let inspection = self
                .inspect_remote_env_fresh(ssh, target, secret, false)
                .await
                .ok();
            self.update_remote_env_status(synced, inspection.as_ref());
        }

        if self.draft.auto_setup_ssh_key
            && self.draft.auth_method == AuthMethod::Password
            && self.context.attempt_id == 1
            && !self.stop.is_cancelled()
            && let Ok(key) = self.service.prepare_local_ssh_key().await
            && let Ok(remote_added) = ssh
                .install_authorized_key(&key.public_key_line, self.stop)
                .await
        {
            let _ = self
                .service
                .finalize_ssh_key_setup(self.context, self.draft, &key, remote_added)
                .await;
        }
    }

    async fn observe(
        &self,
        ssh: &SshSession,
        address: SocketAddr,
        secret: Option<&SecretString>,
        probes: &mut mpsc::Receiver<ProbeRequest>,
        remote_ops: &mut mpsc::Receiver<RemoteSessionOp>,
    ) {
        let protocol = match self.draft.proxy.protocol {
            ProxyProtocol::Http => crate::ssh::ProxyProtocol::Http,
            ProxyProtocol::Socks5 => crate::ssh::ProxyProtocol::Socks5,
        };
        let mut local_at = Instant::now() + jittered(LOCAL_PERIOD);
        let mut full_at = Instant::now();
        let mut traffic_tick = tokio::time::interval(Duration::from_secs(1));
        traffic_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        traffic_tick.tick().await;
        let mut last_traffic = ssh.traffic();
        let mut last_sample = Instant::now();
        let mut last_success: Option<Instant> = None;
        let mut local_failed = false;
        let mut stale = false;
        loop {
            let task = tokio::select! {
                biased;
                _ = self.stop.cancelled() => return,
                Some(job) = probes.recv() => (job.context == self.context).then_some(job),
                Some(op) = remote_ops.recv() => {
                    match op {
                        RemoteSessionOp::InspectRemoteEnv { reply } => {
                            let res = self.inspect_remote_env_fresh(ssh, address, secret, false).await;
                            if self.draft.sync_remote_env
                                && let Ok(inspection) = &res
                            {
                                self.update_remote_env_status(
                                    inspection.env_file_managed,
                                    Some(inspection),
                                );
                            }
                            let _ = reply.send(res);
                        }
                        RemoteSessionOp::EnablePermitUserEnvironment { reply } => {
                            let res = async {
                                ssh.enable_permit_user_environment(self.stop).await?;
                                self.inspect_remote_env_fresh(ssh, address, secret, true).await
                            }
                            .await;
                            if let Ok(inspection) = &res {
                                self.update_remote_env_status(
                                    inspection.env_file_managed,
                                    Some(inspection),
                                );
                            }
                            let _ = reply.send(res);
                        }
                        RemoteSessionOp::InstallAuthorizedKey { public_key, reply } => {
                            let _ = reply.send(ssh.install_authorized_key(&public_key, self.stop).await);
                        }
                        RemoteSessionOp::InspectRemoteTools { reply } => {
                            let scheme = match self.draft.proxy.protocol {
                                ProxyProtocol::Http => "http",
                                ProxyProtocol::Socks5 => "socks5h",
                            };
                            let proxy_url = format!("{scheme}://127.0.0.1:{}", self.draft.remote_port);
                            let _ = reply.send(ssh.inspect_remote_tools(&proxy_url, self.stop).await);
                        }
                        RemoteSessionOp::OpenExecChannel { reply } => {
                            let _ = reply.send(ssh.open_session_channel(self.stop).await);
                        }
                    }
                    None
                }
                _ = traffic_tick.tick() => {
                    let current = ssh.traffic();
                    let now = Instant::now();
                    let elapsed_ms = u64::try_from(now.duration_since(last_sample).as_millis().max(1)).unwrap_or(u64::MAX);
                    let rate_up_bps = current
                        .bytes_up
                        .saturating_sub(last_traffic.bytes_up)
                        .saturating_mul(1000)
                        / elapsed_ms;
                    let rate_down_bps = current
                        .bytes_down
                        .saturating_sub(last_traffic.bytes_down)
                        .saturating_mul(1000)
                        / elapsed_ms;
                    last_traffic = current;
                    last_sample = now;
                    let sampled_at = time::OffsetDateTime::now_utc()
                        .format(&time::format_description::well_known::Rfc3339)
                        .unwrap_or_default();
                    self.service.tunnels.publish_traffic(TrafficSnapshot {
                        server_id: self.context.server_id,
                        operation_id: self.context.operation_id,
                        bytes_up: current.bytes_up,
                        bytes_down: current.bytes_down,
                        rate_up_bps,
                        rate_down_bps,
                        active_channels: current.active_channels,
                        sampled_at,
                    });
                    None
                }
                _ = tokio::time::sleep_until(local_at) => {
                    local_at = Instant::now() + jittered(LOCAL_PERIOD);
                    let reach = tokio::select! {
                        biased;
                        _ = self.stop.cancelled() => return,
                        result = timeout(Duration::from_secs(3), TcpStream::connect(address)) => result,
                    };
                    if !matches!(reach, Ok(Ok(_))) {
                        local_failed = true;
                        self.service.tunnels.diagnostic_health(self.context, Health::Degraded, Some(ProbeOutcome::ProxyUnavailable), None, stale);
                    } else if local_failed {
                        local_failed = false;
                        full_at = Instant::now();
                    }
                    if !stale && last_success.is_some_and(|time| time.elapsed() >= HEALTH_EXPIRY) {
                        stale = true;
                        let snapshot = self.service.connection_snapshot(self.context.server_id);
                        self.service.tunnels.diagnostic_health(self.context, Health::Unverified, snapshot.check_outcome, None, true);
                    }
                    None
                }
                _ = tokio::time::sleep_until(full_at) => {
                    full_at = Instant::now() + jittered(FULL_PERIOD);
                    let settings = tokio::select! {
                        biased;
                        _ = self.stop.cancelled() => return,
                        settings = self.service.get_settings() => settings,
                    };
                    settings.ok().and_then(|settings| DiagnosticTarget::parse(&settings.diagnostic_url).ok())
                        .and_then(|target| self.service.diagnostics.start(self.context, target, DiagnosticSource::Automatic).ok())
                        .and_then(|(job, is_new)| is_new.then_some(job))
                }
            };
            if let Some(job) = task {
                let result = self.run_probe(ssh, protocol, &job, stale).await;
                if result.outcome == ProbeOutcome::Success {
                    last_success = Some(Instant::now());
                    stale = false;
                }
            }
        }
    }

    async fn run_probe(
        &self,
        ssh: &SshSession,
        protocol: crate::ssh::ProxyProtocol,
        job: &ProbeJob,
        stale: bool,
    ) -> ProbeResult {
        if self.stop.is_cancelled() || job.stop.is_cancelled() {
            let result = ProbeResult::new(ProbeOutcome::Cancelled);
            self.service.diagnostics.finish(job, result);
            return result;
        }
        self.service.diagnostics.mark_running(job);
        let before = self.service.connection_snapshot(self.context.server_id);
        self.service.tunnels.diagnostic_health(
            self.context,
            Health::Checking,
            before.check_outcome,
            None,
            stale,
        );
        let probe = ssh.probe_target(protocol, &job.target, &job.stop);
        tokio::pin!(probe);
        let result = tokio::select! {
            biased;
            _ = self.stop.cancelled() => {
                job.stop.cancel();
                probe.await
            }
            result = &mut probe => result,
        };
        let health = match result.outcome {
            ProbeOutcome::Success => Health::Healthy,
            ProbeOutcome::ToolUnavailable
            | ProbeOutcome::ExecUnavailable
            | ProbeOutcome::InvalidOutput => Health::Unverified,
            ProbeOutcome::Cancelled => before.health,
            _ => Health::Degraded,
        };
        if result.outcome == ProbeOutcome::Cancelled {
            self.service.tunnels.diagnostic_health(
                self.context,
                health,
                before.check_outcome,
                None,
                stale,
            );
        } else {
            self.service.tunnels.diagnostic_health(
                self.context,
                health,
                Some(result.outcome),
                Some(job.target.public_label()),
                stale && health != Health::Healthy,
            );
        }
        self.service.diagnostics.finish(job, result);
        result
    }
}

fn no_listener() -> DisconnectReport {
    DisconnectReport {
        local_cleanup_complete: true,
        remote_listener_release_confirmed: None,
    }
}

fn jittered(period: Duration) -> Duration {
    period.mul_f64(1.0 + 0.2 * jitter())
}

async fn build_auth(
    draft: &ServerDraft,
    secret: Option<&SecretString>,
) -> AppResult<Authentication> {
    if draft.auth_method == AuthMethod::Agent {
        return Ok(Authentication::Agent);
    }
    if draft.auth_method == AuthMethod::Password {
        let secret = secret.ok_or_else(missing_credential)?;
        return Ok(Authentication::Password(Zeroizing::new(
            secret.expose().to_owned(),
        )));
    }
    let path = draft.key_path.clone().ok_or_else(invalid_key)?;
    let passphrase = secret.map(|secret| Zeroizing::new(secret.expose().to_owned()));
    load_private_key(path, passphrase).await
}

async fn build_jump_auth(jump: &JumpHostConfig) -> AppResult<Authentication> {
    match jump.auth_method {
        AuthMethod::Agent => Ok(Authentication::Agent),
        AuthMethod::PrivateKey => {
            let path = jump.key_path.clone().ok_or_else(invalid_key)?;
            load_private_key(path, None).await
        }
        AuthMethod::Password => Err(AppError::invalid_field(
            "jumpAuthMethod",
            "Jump hosts only support private-key or ssh-agent authentication",
        )),
    }
}

async fn load_private_key(
    path: PathBuf,
    passphrase: Option<Zeroizing<String>>,
) -> AppResult<Authentication> {
    tokio::task::spawn_blocking(move || {
        read_private_key(&path, passphrase.as_ref().map(|value| value.as_str()))
    })
    .await
    .map_err(|_| invalid_key())?
    .map_err(|error| match error {
        KeyReadError::PassphraseRequired => missing_credential(),
        KeyReadError::Invalid => invalid_key(),
    })
}

fn invalid_key() -> AppError {
    AppError::new(
        ErrorCode::PrivateKeyInvalid,
        "The private key could not be loaded",
    )
}
