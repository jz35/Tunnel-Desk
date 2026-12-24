use std::{
    future::Future,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use tokio::sync::{Mutex, broadcast, oneshot};
use uuid::Uuid;

use crate::{
    credentials::{CredentialWorker, missing_credential},
    diagnostics::{
        DiagnosticSnapshot, DiagnosticSource, DiagnosticTarget, Diagnostics, ProbeJob,
        ProbeOutcome, ProbeResult, RunId,
    },
    error::{AppError, AppResult, ErrorCode},
    events::{ConnectionEvent, ConnectionSnapshot, DisconnectReport, OperationId, TrafficSnapshot},
    host_keys::{Endpoint, HostKeyContext, HostKeyDecision, HostKeyService},
    models::{
        AppSettings, AuthMethod, CredentialUpdate, MutationResult, Revision, SaveServerInput,
        SecretString, ServerDraft, ServerId, ServerView, identity_changed,
    },
    remote_tools::{
        RemoteToolsInspection, ToolId, ToolInstallManager, ToolInstallPhase, ToolInstallRunId,
        ToolInstallSnapshot, ToolStepState, build_install_script, resolve_install_order,
    },
    ssh::{RemoteEnvInspection, stream_exec_channel},
    ssh_config::{SshConfigUpsert, upsert_ssh_config_entry},
    ssh_keys::{
        LocalSshKey, SshKeySetupReport, default_ssh_dir, ensure_local_ed25519_key,
        upsert_known_host,
    },
    storage::Storage,
    tunnel::{RemoteSessionOp, TunnelManager, supervisor},
};

pub struct ServerService {
    storage: Storage,
    credentials: AppResult<CredentialWorker>,
    gate: Arc<Mutex<()>>,
    closing: AtomicBool,
    catalog_events: broadcast::Sender<()>,
    pub(crate) tunnels: TunnelManager,
    pub(crate) host_keys: HostKeyService,
    pub(crate) diagnostics: Diagnostics,
    pub(crate) remote_tools: ToolInstallManager,
}

impl ServerService {
    pub(crate) fn new(storage: Storage, credentials: AppResult<CredentialWorker>) -> Self {
        Self {
            storage,
            credentials,
            gate: Arc::new(Mutex::new(())),
            closing: AtomicBool::new(false),
            catalog_events: broadcast::channel(16).0,
            tunnels: TunnelManager::default(),
            host_keys: HostKeyService::default(),
            diagnostics: Diagnostics::default(),
            remote_tools: ToolInstallManager::default(),
        }
    }

    pub fn subscribe_catalog(&self) -> broadcast::Receiver<()> {
        self.catalog_events.subscribe()
    }

    pub(crate) fn storage(&self) -> &Storage {
        &self.storage
    }

    pub async fn connect(
        self: &Arc<Self>,
        id: ServerId,
        supplied: Option<SecretString>,
    ) -> AppResult<OperationId> {
        let _server = self.tunnels.gate(id).lock_owned().await;
        let _registration = self.gate.lock().await;
        self.ensure_running()?;
        if let Some(active) = self.tunnels.active(id) {
            return Ok(active.context.operation_id);
        }
        let config = self.storage.get_server(id).await?;
        self.ensure_running()?;
        let (operation, probes, remote_ops) = self.tunnels.register(id);
        let operation_id = operation.context.operation_id;
        tokio::spawn(supervisor::run(
            Arc::clone(self),
            operation,
            config,
            supplied,
            probes,
            remote_ops,
        ));
        Ok(operation_id)
    }

    pub async fn disconnect(
        &self,
        id: ServerId,
        operation_id: OperationId,
    ) -> AppResult<DisconnectReport> {
        let _server = self.tunnels.gate(id).lock_owned().await;
        if let Some(active) = self
            .tunnels
            .active(id)
            .filter(|op| op.context.operation_id == operation_id)
        {
            return self.tunnels.disconnect(active).await;
        }
        let snapshot = self.tunnels.snapshot(id);
        if snapshot.operation_id == Some(operation_id) {
            return snapshot.cleanup.ok_or_else(stale_operation);
        }
        Err(stale_operation())
    }

    pub fn connection_snapshot(&self, id: ServerId) -> ConnectionSnapshot {
        self.tunnels.snapshot(id)
    }

    pub fn subscribe_connections(&self) -> broadcast::Receiver<ConnectionEvent> {
        self.tunnels.subscribe()
    }

    pub fn subscribe_traffic(&self) -> broadcast::Receiver<TrafficSnapshot> {
        self.tunnels.subscribe_traffic()
    }

    pub fn confirm_host_key(
        &self,
        context: HostKeyContext,
        request_id: Uuid,
        decision: HostKeyDecision,
    ) -> AppResult<()> {
        self.ensure_running()?;
        self.host_keys.confirm(context, request_id, decision)
    }

    pub async fn verify_tunnel(
        &self,
        id: ServerId,
        operation_id: OperationId,
        target: crate::ssh::ProbeTarget,
    ) -> AppResult<u16> {
        let job =
            self.queue_diagnostic(id, operation_id, DiagnosticTarget::parse(target.url())?)?;
        let result = job.wait().await;
        if result.outcome == ProbeOutcome::Cancelled {
            return Err(crate::host_keys::cancelled());
        }
        result.http_status.ok_or_else(|| {
            AppError::new(ErrorCode::ProxyUnavailable, "The remote proxy check failed")
        })
    }

    pub async fn start_remote_diagnostic(
        &self,
        id: ServerId,
        operation: OperationId,
    ) -> AppResult<RunId> {
        let settings = self.get_settings().await?;
        Ok(self
            .queue_diagnostic(
                id,
                operation,
                DiagnosticTarget::parse(&settings.diagnostic_url)?,
            )?
            .id())
    }

    pub fn diagnostic_snapshot(&self, run: RunId) -> AppResult<DiagnosticSnapshot> {
        self.diagnostics.snapshot(run)
    }

    pub fn recent_diagnostics(&self, id: ServerId) -> Vec<DiagnosticSnapshot> {
        self.diagnostics.recent(id)
    }

    pub fn cancel_diagnostic(&self, run: RunId) -> AppResult<()> {
        self.diagnostics.cancel(run)
    }

    pub fn subscribe_diagnostics(&self) -> broadcast::Receiver<DiagnosticSnapshot> {
        self.diagnostics.subscribe()
    }

    pub fn subscribe_tool_installs(&self) -> broadcast::Receiver<ToolInstallSnapshot> {
        self.remote_tools.subscribe()
    }

    pub fn tool_install_snapshot(&self, run_id: ToolInstallRunId) -> AppResult<ToolInstallSnapshot> {
        self.remote_tools.snapshot(run_id)
    }

    pub fn cancel_tool_install(&self, run_id: ToolInstallRunId) -> AppResult<()> {
        self.remote_tools.cancel(run_id)
    }

    pub async fn inspect_remote_tools(
        &self,
        id: ServerId,
        operation: OperationId,
    ) -> AppResult<RemoteToolsInspection> {
        self.ensure_running()?;
        let (active, _) = self
            .tunnels
            .connected(id)
            .filter(|(_, context)| context.operation_id == operation)
            .ok_or_else(stale_operation)?;
        let (reply, rx) = oneshot::channel();
        active
            .remote_ops
            .try_send(RemoteSessionOp::InspectRemoteTools { reply })
            .map_err(|_| stale_operation())?;
        tokio::select! {
            biased;
            _ = active.stop.cancelled() => Err(crate::host_keys::cancelled()),
            res = tokio::time::timeout(Duration::from_secs(25), rx) => match res {
                Ok(Ok(inner)) => inner,
                Ok(Err(_)) => Err(stale_operation()),
                Err(_) => Err(AppError::new(ErrorCode::SshTimeout, "Remote tools inspection timed out")),
            }
        }
    }

    pub async fn start_tool_install(
        self: &Arc<Self>,
        id: ServerId,
        operation: OperationId,
        tool_ids: Vec<ToolId>,
    ) -> AppResult<ToolInstallRunId> {
        if tool_ids.is_empty() {
            return Err(AppError::new(
                ErrorCode::Validation,
                "Select at least one tool to install",
            ));
        }
        self.ensure_running()?;
        let (active, context) = self
            .tunnels
            .connected(id)
            .filter(|(_, context)| context.operation_id == operation)
            .ok_or_else(stale_operation)?;
        let inspection = self.inspect_remote_tools(id, operation).await?;
        let ordered = resolve_install_order(&tool_ids, &inspection);
        if ordered.is_empty() {
            return Err(AppError::new(
                ErrorCode::Validation,
                "Select at least one tool to install",
            ));
        }
        let mut plan = Vec::with_capacity(ordered.len());
        for tool_id in &ordered {
            let script = build_install_script(*tool_id, &inspection.system, &inspection.proxy_url)?;
            plan.push((*tool_id, script));
        }

        let (run_id, run_stop) = self.remote_tools.start(context, ordered)?;
        let service = Arc::clone(self);
        tokio::spawn(async move {
            for (tool_id, script) in plan {
                if run_stop.is_cancelled() || active.stop.is_cancelled() {
                    service.remote_tools.mark_step(
                        run_id,
                        tool_id,
                        ToolStepState::Cancelled,
                        None,
                        None,
                    );
                    service
                        .remote_tools
                        .finish(run_id, ToolInstallPhase::Cancelled, None);
                    return;
                }
                service
                    .remote_tools
                    .mark_step(run_id, tool_id, ToolStepState::Running, None, None);
                service
                    .remote_tools
                    .append_log(run_id, format!("--- [{}] ---", tool_id.as_str()));

                let (reply, rx) = oneshot::channel();
                if active
                    .remote_ops
                    .try_send(RemoteSessionOp::OpenExecChannel { reply })
                    .is_err()
                {
                    let msg = "SSH session is no longer connected".to_owned();
                    service.remote_tools.append_log(run_id, format!("ERROR: {msg}"));
                    service.remote_tools.mark_step(
                        run_id,
                        tool_id,
                        ToolStepState::Failed,
                        None,
                        Some(msg.clone()),
                    );
                    service
                        .remote_tools
                        .finish(run_id, ToolInstallPhase::Finished, Some(msg));
                    return;
                }

                let channel_res = tokio::select! {
                    biased;
                    _ = run_stop.cancelled() => {
                        service.remote_tools.mark_step(
                            run_id,
                            tool_id,
                            ToolStepState::Cancelled,
                            None,
                            None,
                        );
                        service.remote_tools.finish(run_id, ToolInstallPhase::Cancelled, None);
                        return;
                    }
                    _ = active.stop.cancelled() => {
                        service.remote_tools.mark_step(
                            run_id,
                            tool_id,
                            ToolStepState::Cancelled,
                            None,
                            None,
                        );
                        service.remote_tools.finish(run_id, ToolInstallPhase::Cancelled, None);
                        return;
                    }
                    res = tokio::time::timeout(Duration::from_secs(20), rx) => match res {
                        Ok(Ok(inner)) => inner,
                        Ok(Err(_)) => Err(stale_operation()),
                        Err(_) => Err(AppError::new(ErrorCode::SshTimeout, "Opening remote install channel timed out")),
                    }
                };
                let channel = match channel_res {
                    Ok(ch) => ch,
                    Err(err) => {
                        let msg = err.to_string();
                        service.remote_tools.append_log(run_id, format!("ERROR: {msg}"));
                        service.remote_tools.mark_step(
                            run_id,
                            tool_id,
                            ToolStepState::Failed,
                            None,
                            Some(msg.clone()),
                        );
                        service
                            .remote_tools
                            .finish(run_id, ToolInstallPhase::Finished, Some(msg));
                        return;
                    }
                };

                let combined_stop = run_stop.child_token();
                let cancel_watcher = active.stop.clone();
                let watcher_token = combined_stop.clone();
                let watcher = tokio::spawn(async move {
                    tokio::select! {
                        _ = cancel_watcher.cancelled() => watcher_token.cancel(),
                        _ = watcher_token.cancelled() => {}
                    }
                });

                let log_service = Arc::clone(&service);
                let exec_res = stream_exec_channel(
                    channel,
                    script,
                    Duration::from_secs(300),
                    &combined_stop,
                    |line| {
                        log_service.remote_tools.append_log(run_id, line);
                    },
                )
                .await;
                watcher.abort();

                if run_stop.is_cancelled() || active.stop.is_cancelled() {
                    service.remote_tools.mark_step(
                        run_id,
                        tool_id,
                        ToolStepState::Cancelled,
                        None,
                        None,
                    );
                    service
                        .remote_tools
                        .finish(run_id, ToolInstallPhase::Cancelled, None);
                    return;
                }

                match exec_res {
                    Ok(0) => {
                        service.remote_tools.mark_step(
                            run_id,
                            tool_id,
                            ToolStepState::Succeeded,
                            Some(0),
                            None,
                        );
                    }
                    Ok(code) => {
                        let msg = format!("{} exited with code {code}", tool_id.as_str());
                        service.remote_tools.append_log(run_id, format!("ERROR: {msg}"));
                        service.remote_tools.mark_step(
                            run_id,
                            tool_id,
                            ToolStepState::Failed,
                            Some(code),
                            Some(msg.clone()),
                        );
                        service
                            .remote_tools
                            .finish(run_id, ToolInstallPhase::Finished, Some(msg));
                        return;
                    }
                    Err(msg) => {
                        service.remote_tools.append_log(run_id, format!("ERROR: {msg}"));
                        service.remote_tools.mark_step(
                            run_id,
                            tool_id,
                            ToolStepState::Failed,
                            None,
                            Some(msg.clone()),
                        );
                        service
                            .remote_tools
                            .finish(run_id, ToolInstallPhase::Finished, Some(msg));
                        return;
                    }
                }
            }
            service
                .remote_tools
                .finish(run_id, ToolInstallPhase::Finished, None);
        });
        Ok(run_id)
    }

    pub async fn inspect_remote_env(
        &self,
        id: ServerId,
        operation: OperationId,
    ) -> AppResult<RemoteEnvInspection> {
        self.ensure_running()?;
        let (active, _) = self
            .tunnels
            .connected(id)
            .filter(|(_, context)| context.operation_id == operation)
            .ok_or_else(stale_operation)?;
        let (reply, rx) = oneshot::channel();
        active
            .remote_ops
            .try_send(RemoteSessionOp::InspectRemoteEnv { reply })
            .map_err(|_| stale_operation())?;
        tokio::select! {
            biased;
            _ = active.stop.cancelled() => Err(crate::host_keys::cancelled()),
            res = tokio::time::timeout(Duration::from_secs(20), rx) => match res {
                Ok(Ok(inner)) => inner,
                Ok(Err(_)) => Err(stale_operation()),
                Err(_) => Err(AppError::new(ErrorCode::SshTimeout, "Remote environment inspection timed out")),
            }
        }
    }

    pub async fn enable_permit_user_environment(
        &self,
        id: ServerId,
        operation: OperationId,
    ) -> AppResult<RemoteEnvInspection> {
        self.ensure_running()?;
        let (active, _) = self
            .tunnels
            .connected(id)
            .filter(|(_, context)| context.operation_id == operation)
            .ok_or_else(stale_operation)?;
        let (reply, rx) = oneshot::channel();
        active
            .remote_ops
            .try_send(RemoteSessionOp::EnablePermitUserEnvironment { reply })
            .map_err(|_| stale_operation())?;
        tokio::select! {
            biased;
            _ = active.stop.cancelled() => Err(crate::host_keys::cancelled()),
            res = tokio::time::timeout(Duration::from_secs(25), rx) => match res {
                Ok(Ok(inner)) => inner,
                Ok(Err(_)) => Err(stale_operation()),
                Err(_) => Err(AppError::new(ErrorCode::SshTimeout, "Enabling PermitUserEnvironment timed out")),
            }
        }
    }

    pub async fn setup_ssh_key(
        self: &Arc<Self>,
        id: ServerId,
        operation: OperationId,
    ) -> AppResult<SshKeySetupReport> {
        let ssh_dir = default_ssh_dir()?;
        self.setup_ssh_key_in_dir(id, operation, &ssh_dir).await
    }

    pub async fn setup_ssh_key_in_dir(
        self: &Arc<Self>,
        id: ServerId,
        operation: OperationId,
        ssh_dir: &std::path::Path,
    ) -> AppResult<SshKeySetupReport> {
        self.ensure_running()?;
        let (active, context) = self
            .tunnels
            .connected(id)
            .filter(|(_, context)| context.operation_id == operation)
            .ok_or_else(stale_operation)?;
        let server = self.storage.get_server(id).await?;
        let key = self.prepare_local_ssh_key_in(ssh_dir).await?;

        let (reply, rx) = oneshot::channel();
        active
            .remote_ops
            .try_send(RemoteSessionOp::InstallAuthorizedKey {
                public_key: key.public_key_line.clone(),
                reply,
            })
            .map_err(|_| stale_operation())?;
        let remote_added = tokio::select! {
            biased;
            _ = active.stop.cancelled() => return Err(crate::host_keys::cancelled()),
            res = tokio::time::timeout(Duration::from_secs(20), rx) => match res {
                Ok(Ok(inner)) => inner?,
                Ok(Err(_)) => return Err(stale_operation()),
                Err(_) => return Err(AppError::new(ErrorCode::SshTimeout, "Remote SSH key installation timed out")),
            }
        };

        self.finalize_ssh_key_setup_in(ssh_dir, context, &server.view.draft, &key, remote_added)
            .await
    }

    pub(crate) async fn prepare_local_ssh_key(&self) -> AppResult<LocalSshKey> {
        let ssh_dir = default_ssh_dir()?;
        self.prepare_local_ssh_key_in(&ssh_dir).await
    }

    async fn prepare_local_ssh_key_in(&self, ssh_dir: &std::path::Path) -> AppResult<LocalSshKey> {
        let dir = ssh_dir.to_path_buf();
        tokio::task::spawn_blocking(move || ensure_local_ed25519_key(&dir))
            .await
            .map_err(|_| AppError::new(ErrorCode::Storage, "Failed to prepare local SSH key"))?
    }

    pub(crate) async fn finalize_ssh_key_setup(
        self: &Arc<Self>,
        context: HostKeyContext,
        draft: &ServerDraft,
        key: &LocalSshKey,
        remote_key_added: bool,
    ) -> AppResult<SshKeySetupReport> {
        let ssh_dir = default_ssh_dir()?;
        self.finalize_ssh_key_setup_in(&ssh_dir, context, draft, key, remote_key_added)
            .await
    }

    async fn finalize_ssh_key_setup_in(
        self: &Arc<Self>,
        ssh_dir: &std::path::Path,
        context: HostKeyContext,
        draft: &ServerDraft,
        key: &LocalSshKey,
        remote_key_added: bool,
    ) -> AppResult<SshKeySetupReport> {
        let config_path = ssh_dir.join("config");
        let upsert_input = SshConfigUpsert {
            preferred_alias: draft.name.clone(),
            host: draft.host.clone(),
            ssh_port: draft.ssh_port,
            username: draft.username.clone(),
            key_path: key.private_key_path.clone(),
            jump_host: draft.jump_host.clone(),
            remote_port: draft.remote_port,
        };
        let config_path_clone = config_path.clone();
        let config_result = tokio::task::spawn_blocking(move || {
            upsert_ssh_config_entry(&config_path_clone, &upsert_input)
        })
        .await
        .map_err(|_| AppError::new(ErrorCode::Storage, "Failed to update local SSH config"))??;

        let mut trusted_keys = Vec::new();
        let target_endpoint = Endpoint {
            host: draft.host.clone(),
            port: draft.ssh_port,
        };
        if let Some(trusted) = self.storage.find_host_key(target_endpoint.clone()).await? {
            trusted_keys.push((target_endpoint, trusted));
        }
        if let Some(jump) = &draft.jump_host {
            let jump_endpoint = Endpoint {
                host: jump.host.clone(),
                port: jump.ssh_port,
            };
            if let Some(trusted) = self.storage.find_host_key(jump_endpoint.clone()).await? {
                trusted_keys.push((jump_endpoint, trusted));
            }
        }
        let known_hosts_updated = if trusted_keys.is_empty() {
            false
        } else {
            let known_hosts_path = ssh_dir.join("known_hosts");
            tokio::task::spawn_blocking(move || {
                let mut updated = false;
                for (endpoint, trusted) in trusted_keys {
                    if upsert_known_host(
                        &known_hosts_path,
                        &endpoint.host,
                        endpoint.port,
                        &trusted.algorithm,
                        &trusted.bytes,
                    )? {
                        updated = true;
                    }
                }
                Ok::<bool, AppError>(updated)
            })
            .await
            .map_err(|_| {
                AppError::new(ErrorCode::Storage, "Failed to update local SSH known_hosts")
            })??
        };

        let switched_to_private_key = self
            .promote_to_private_key(context.server_id, key.private_key_path.clone())
            .await?;

        let report = SshKeySetupReport {
            key_path: key.private_key_path.to_string_lossy().into_owned(),
            created_new_key: key.created_new,
            remote_key_added,
            ssh_config_path: config_path.to_string_lossy().into_owned(),
            ssh_config_alias: config_result.alias,
            ssh_config_updated: config_result.updated,
            known_hosts_updated,
            switched_to_private_key,
            remote_forward_conflict: config_result.remote_forward_conflict,
        };
        self.tunnels.set_key_setup_status(context, report.clone());
        Ok(report)
    }

    pub(crate) async fn promote_to_private_key(
        self: &Arc<Self>,
        id: ServerId,
        key_path: PathBuf,
    ) -> AppResult<bool> {
        self.mutate_server(Some(id), move |service| async move {
            let _write = service.gate.lock().await;
            service.ensure_running()?;
            let record = service.storage.get_server(id).await?;
            if record.view.draft.auth_method != AuthMethod::Password {
                return Ok(false);
            }
            let mut draft = record.view.draft;
            draft.auth_method = AuthMethod::PrivateKey;
            draft.key_path = Some(key_path);
            draft.auto_setup_ssh_key = false;
            service
                .storage
                .save_server_tx(id, Some(record.view.revision), draft, None)
                .await?;
            let _ = service.drain_cleanup().await;
            let _ = service.catalog_events.send(());
            Ok(true)
        })
        .await
    }

    pub async fn proxy_commands(
        &self,
        id: ServerId,
    ) -> AppResult<crate::proxy_commands::ProxyCommandBundle> {
        let server = self.get(id).await?;
        let settings = self.get_settings().await?;
        crate::proxy_commands::generate_with_options(
            server.draft.proxy.protocol,
            server.draft.remote_port,
            &settings.diagnostic_url,
            &settings.no_proxy,
        )
    }

    fn queue_diagnostic(
        &self,
        id: ServerId,
        operation: OperationId,
        target: DiagnosticTarget,
    ) -> AppResult<Arc<ProbeJob>> {
        self.ensure_running()?;
        let (active, context) = self
            .tunnels
            .connected(id)
            .filter(|(_, context)| context.operation_id == operation)
            .ok_or_else(stale_operation)?;
        let (job, new) = self
            .diagnostics
            .start(context, target, DiagnosticSource::Manual)?;
        if new
            && (active.probes.try_send(job.clone()).is_err()
                || !self
                    .tunnels
                    .connected(id)
                    .is_some_and(|(_, current)| current == context))
        {
            job.stop.cancel();
            self.diagnostics
                .finish(&job, ProbeResult::new(ProbeOutcome::Cancelled));
            return Err(stale_operation());
        }
        Ok(job)
    }

    pub(crate) async fn resolve_tunnel_secret(
        &self,
        reference: Option<Uuid>,
        supplied: Option<SecretString>,
    ) -> AppResult<Option<SecretString>> {
        if supplied.is_some() {
            return Ok(supplied);
        }
        match reference {
            Some(reference) => self.credential_worker()?.get(reference).await.map(Some),
            None => Ok(None),
        }
    }

    pub(crate) fn credential_status(&self) -> Option<ErrorCode> {
        self.credentials.as_ref().err().map(|error| error.code)
    }

    pub async fn list(&self) -> AppResult<Vec<ServerView>> {
        self.ensure_running()?;
        Ok(self
            .storage
            .list_servers()
            .await?
            .iter()
            .map(|r| r.to_view())
            .collect())
    }

    pub async fn get(&self, id: ServerId) -> AppResult<ServerView> {
        self.ensure_running()?;
        Ok(self.storage.get_server(id).await?.to_view())
    }

    pub async fn save(
        self: &Arc<Self>,
        mut input: SaveServerInput,
    ) -> AppResult<MutationResult<ServerView>> {
        input.draft = input.draft.validate()?;
        if input.id.is_some() != input.expected_revision.is_some() {
            return Err(AppError::invalid_field(
                "expectedRevision",
                "Updating an existing server requires its revision",
            ));
        }
        self.mutate_server(input.id, move |service| async move {
            let _write = service.gate.lock().await;
            service.ensure_running()?;
            service.save_inner(input).await
        })
        .await
    }

    async fn save_inner(&self, input: SaveServerInput) -> AppResult<MutationResult<ServerView>> {
        let old = match input.id {
            Some(id) => {
                let record = self.storage.get_server(id).await?;
                if Some(record.view.revision) != input.expected_revision {
                    return Err(AppError::conflict());
                }
                Some(record)
            }
            None => None,
        };
        if let Some(record) = old.as_ref()
            && self.tunnels.active(record.view.id).is_some()
        {
            let mut before = record.view.draft.clone();
            before.name.clone_from(&input.draft.name);
            if before != input.draft || !matches!(&input.credential_update, CredentialUpdate::Keep)
            {
                return Err(active_connection());
            }
        }
        let old_ref = old.as_ref().and_then(|record| record.credential_ref);
        let mut staged = None;
        let new_ref = match input.credential_update {
            CredentialUpdate::Keep => {
                if old.as_ref().is_some_and(|r| {
                    r.credential_ref.is_some() && identity_changed(&r.view.draft, &input.draft)
                }) {
                    return Err(AppError::new(
                        ErrorCode::CredentialDecisionRequired,
                        "Replace or forget the saved credential when changing the server identity",
                    ));
                }
                old_ref
            }
            CredentialUpdate::Forget => None,
            CredentialUpdate::Replace(secret) => {
                let credentials = self.credential_worker()?;
                let reference = Uuid::new_v4();
                self.storage
                    .stage_credential(reference, Uuid::new_v4())
                    .await?;
                if let Err(error) = credentials.put(reference, secret).await {
                    self.rollback_staged(reference).await;
                    return Err(error);
                }
                staged = Some(reference);
                Some(reference)
            }
        };
        let commit = self
            .storage
            .save_server_tx(
                input.id.unwrap_or_else(Uuid::new_v4),
                input.expected_revision,
                input.draft,
                new_ref,
            )
            .await;
        match commit {
            Ok(record) => Ok(self.after_commit(record.view).await),
            Err(error) => {
                if let Some(reference) = staged {
                    self.rollback_staged(reference).await;
                }
                Err(error)
            }
        }
    }

    pub async fn delete(
        self: &Arc<Self>,
        id: ServerId,
        revision: Revision,
    ) -> AppResult<MutationResult<()>> {
        let result = self.delete_with_report(id, revision).await?;
        Ok(MutationResult {
            value: (),
            cleanup_pending: result.cleanup_pending,
        })
    }

    pub async fn delete_with_report(
        self: &Arc<Self>,
        id: ServerId,
        revision: Revision,
    ) -> AppResult<MutationResult<Option<DisconnectReport>>> {
        self.mutate_server(Some(id), move |service| async move {
            if service.storage.get_server(id).await?.view.revision != revision {
                return Err(AppError::conflict());
            }
            let report = if let Some(active) = service.tunnels.active(id) {
                let report = service.tunnels.disconnect(active).await?;
                if !report.local_cleanup_complete {
                    return Err(AppError::new(
                        ErrorCode::CleanupIncomplete,
                        "Local tunnel cleanup could not be confirmed",
                    ));
                }
                Some(report)
            } else {
                None
            };
            let _write = service.gate.lock().await;
            service.ensure_running()?;
            service.storage.delete_server_tx(id, revision).await?;
            service.tunnels.remove(id);
            Ok(service.after_commit(report).await)
        })
        .await
    }

    pub async fn disconnect_all(&self) -> AppResult<Vec<(ServerId, AppResult<DisconnectReport>)>> {
        let active = {
            let _gate = self.gate.lock().await;
            self.ensure_running()?;
            self.tunnels.cancel_all()
        };
        Ok(TunnelManager::wait_all(active).await)
    }

    pub async fn forget_credentials(
        self: &Arc<Self>,
        id: ServerId,
        revision: Revision,
    ) -> AppResult<MutationResult<ServerView>> {
        self.mutate_server(Some(id), move |service| async move {
            let _write = service.gate.lock().await;
            service.ensure_running()?;
            if service.tunnels.active(id).is_some() {
                return Err(active_connection());
            }
            let old = service.storage.get_server(id).await?;
            let updated = service
                .storage
                .save_server_tx(id, Some(revision), old.view.draft, None)
                .await?;
            Ok(service.after_commit(updated.view).await)
        })
        .await
    }

    pub async fn get_settings(&self) -> AppResult<AppSettings> {
        self.ensure_running()?;
        self.storage.load_settings().await
    }

    pub async fn save_settings(self: &Arc<Self>, settings: AppSettings) -> AppResult<AppSettings> {
        let settings = settings.validate()?;
        self.mutate(move |service| async move { service.storage.save_settings(settings).await })
            .await
    }

    pub async fn load_saved_secret(&self, id: ServerId) -> AppResult<SecretString> {
        let _gate = self.gate.lock().await;
        self.ensure_running()?;
        let reference = self
            .storage
            .get_server(id)
            .await?
            .credential_ref
            .ok_or_else(missing_credential)?;
        self.credential_worker()?.get(reference).await
    }

    pub async fn pending_cleanup_count(&self) -> AppResult<u32> {
        self.ensure_running()?;
        self.storage.pending_cleanup_count().await
    }

    pub async fn retry_cleanup(self: &Arc<Self>) -> AppResult<u32> {
        self.mutate(|service| async move { service.drain_cleanup().await })
            .await
    }

    pub(crate) async fn recover_pending_cleanup(&self) -> AppResult<u32> {
        let _gate = self.gate.lock().await;
        self.storage.recover_staged_jobs().await?;
        self.drain_cleanup().await
    }

    async fn drain_cleanup(&self) -> AppResult<u32> {
        if let Ok(credentials) = self.credentials.as_ref() {
            for reference in self.storage.list_ready_cleanup().await? {
                if self.storage.is_credential_referenced(reference).await? {
                    self.storage
                        .record_cleanup_failure(reference, "stillReferenced")
                        .await?;
                    continue;
                }
                match credentials.delete(reference).await {
                    Ok(()) => self.storage.complete_cleanup(reference).await?,
                    Err(error) => {
                        let code = if error.code == ErrorCode::CredentialAccessDenied {
                            "accessDenied"
                        } else {
                            "credentialUnavailable"
                        };
                        self.storage.record_cleanup_failure(reference, code).await?;
                    }
                }
            }
        }
        self.storage.pending_cleanup_count().await
    }

    async fn rollback_staged(&self, reference: Uuid) {
        // Even if marking Ready fails, restart still sees the original Staged record.
        if self.storage.mark_cleanup_ready(reference).await.is_ok() {
            let _ = self.drain_cleanup().await;
        }
    }

    async fn after_commit<T>(&self, value: T) -> MutationResult<T> {
        MutationResult {
            value,
            cleanup_pending: !matches!(self.drain_cleanup().await, Ok(0)),
        }
    }

    fn credential_worker(&self) -> AppResult<&CredentialWorker> {
        self.credentials.as_ref().map_err(Clone::clone)
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.closing.load(Ordering::Acquire) {
            Err(AppError::closing())
        } else {
            Ok(())
        }
    }

    async fn mutate<R, F, Fut>(self: &Arc<Self>, run: F) -> AppResult<R>
    where
        R: Send + 'static,
        F: FnOnce(Arc<Self>) -> Fut + Send + 'static,
        Fut: Future<Output = AppResult<R>> + Send + 'static,
    {
        self.ensure_running()?;
        let gate = Arc::clone(&self.gate).lock_owned().await;
        self.ensure_running()?;
        let service = Arc::clone(self);
        // Accepted mutations hold the same gate until completion, even if the caller leaves.
        tokio::spawn(async move {
            let _gate = gate;
            run(service).await
        })
        .await
        .map_err(|_| {
            AppError::new(
                ErrorCode::Storage,
                "The configuration operation did not complete",
            )
        })?
    }

    async fn mutate_server<R, F, Fut>(
        self: &Arc<Self>,
        id: Option<ServerId>,
        run: F,
    ) -> AppResult<R>
    where
        R: Send + 'static,
        F: FnOnce(Arc<Self>) -> Fut + Send + 'static,
        Fut: Future<Output = AppResult<R>> + Send + 'static,
    {
        self.ensure_running()?;
        let server_gate = match id {
            Some(id) => Some(self.tunnels.gate(id).lock_owned().await),
            None => None,
        };
        let service = Arc::clone(self);
        tokio::spawn(async move {
            let _server_gate = server_gate;
            service.ensure_running()?;
            run(service).await
        })
        .await
        .map_err(|_| {
            AppError::new(
                ErrorCode::Storage,
                "The configuration operation did not complete",
            )
        })?
    }

    pub(crate) async fn shutdown(&self) -> AppResult<()> {
        self.closing.store(true, Ordering::Release);
        self.remote_tools.cancel_all();
        let _gate = self.gate.lock().await;
        self.tunnels.shutdown().await?;
        let credentials = match &self.credentials {
            Ok(worker) => worker.close().await,
            Err(_) => Ok(()),
        };
        let storage = self.storage.close().await;
        credentials.and(storage)
    }
}

fn active_connection() -> AppError {
    AppError::new(
        ErrorCode::ConnectionActive,
        "Disconnect before changing connection settings or credentials",
    )
}

fn stale_operation() -> AppError {
    AppError::new(
        ErrorCode::StaleOperation,
        "The connection operation is no longer current",
    )
}
