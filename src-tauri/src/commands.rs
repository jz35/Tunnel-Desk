use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use uuid::Uuid;

use crate::{
    app_state::StartupReport,
    desktop::DesktopState,
    diagnostics::{
        DetectedProxy, DiagnosticSnapshot, LocalProbeResult, RunId,
        detect_local_proxies as probe_local_proxies, test_local_proxy as probe_local,
    },
    error::{AppError, ErrorCode, PublicError},
    events::{ConnectionSnapshot, DisconnectReport, OperationId},
    host_keys::{HostKeyContext, HostKeyDecision},
    models::{
        AppSettings, CredentialUpdate, MutationResult, ProxyConfig, Revision, SaveServerInput,
        SecretString, ServerDraft, ServerId, ServerView,
    },
    proxy_commands::ProxyCommandBundle,
    remote_tools::{RemoteToolsInspection, ToolId, ToolInstallRunId, ToolInstallSnapshot},
    ssh::RemoteEnvInspection,
    ssh_config::{SshConfigEntry, scan_default_ssh_config, scan_ssh_config_file},
    ssh_keys::SshKeySetupReport,
};

type Response<T> = Result<T, PublicError>;

impl From<AppError> for PublicError {
    fn from(value: AppError) -> Self {
        value.to_public()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Catalog {
    generation: String,
    servers: Vec<ServerView>,
    connections: Vec<ConnectionSnapshot>,
    diagnostics: Vec<DiagnosticSnapshot>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bootstrap {
    schema_version: u32,
    #[serde(flatten)]
    catalog: Catalog,
    settings: AppSettings,
    startup: StartupReport,
}

pub(crate) struct IncomingSecret(SecretString);

impl<'de> Deserialize<'de> for IncomingSecret {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        SecretString::new(String::deserialize(deserializer)?)
            .map(Self)
            .map_err(|_| serde::de::Error::custom("Invalid credential length"))
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum CredentialInput {
    Keep,
    Replace { secret: IncomingSecret },
    Forget,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveInput {
    server_id: Option<ServerId>,
    expected_revision: Option<Revision>,
    draft: ServerDraft,
    credential_update: CredentialInput,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum HostDecision {
    Reject,
    AcceptOnce,
    AcceptAndRemember,
    ReplaceTrusted,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DisconnectEntry {
    server_id: ServerId,
    report: Option<DisconnectReport>,
    error: Option<PublicError>,
}

async fn catalog(
    service: &crate::server_service::ServerService,
    generation: u64,
) -> Response<Catalog> {
    let servers = service.list().await?;
    let connections = servers
        .iter()
        .map(|s| service.connection_snapshot(s.id))
        .collect();
    let diagnostics = servers
        .iter()
        .flat_map(|s| service.recent_diagnostics(s.id))
        .collect();
    Ok(Catalog {
        generation: generation.to_string(),
        servers,
        connections,
        diagnostics,
    })
}

fn catalog_changed(window: &WebviewWindow, generation: &mut u64) {
    *generation += 1;
    let _ = window.emit_to("main", "servers_changed", generation.to_string());
}

#[tauri::command]
pub(crate) async fn bootstrap(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
) -> Response<Bootstrap> {
    let (service, mut startup) = desktop.access(&window).await?;
    let generation = desktop.catalog.lock().await;
    startup.pending_cleanup_count = service.pending_cleanup_count().await?;
    Ok(Bootstrap {
        schema_version: 1,
        catalog: catalog(&service, *generation).await?,
        startup,
        settings: service.get_settings().await?,
    })
}

#[tauri::command]
pub(crate) async fn list_servers(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
) -> Response<Catalog> {
    let (service, _) = desktop.access(&window).await?;
    let generation = desktop.catalog.lock().await;
    catalog(&service, *generation).await
}

#[tauri::command]
pub(crate) async fn save_server(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    input: SaveInput,
) -> Response<MutationResult<ServerView>> {
    let (service, _) = desktop.access(&window).await?;
    let mut generation = desktop.catalog.lock().await;
    let value = service
        .save(SaveServerInput {
            id: input.server_id,
            expected_revision: input.expected_revision,
            draft: input.draft,
            credential_update: match input.credential_update {
                CredentialInput::Keep => CredentialUpdate::Keep,
                CredentialInput::Replace { secret } => CredentialUpdate::Replace(secret.0),
                CredentialInput::Forget => CredentialUpdate::Forget,
            },
        })
        .await?;
    catalog_changed(&window, &mut generation);
    Ok(value)
}

#[tauri::command]
pub(crate) async fn delete_server(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    expected_revision: Revision,
) -> Response<MutationResult<Option<DisconnectReport>>> {
    let (service, _) = desktop.access(&window).await?;
    let mut generation = desktop.catalog.lock().await;
    let value = service
        .delete_with_report(server_id, expected_revision)
        .await?;
    catalog_changed(&window, &mut generation);
    Ok(value)
}

#[tauri::command]
pub(crate) async fn forget_credentials(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    expected_revision: Revision,
) -> Response<MutationResult<ServerView>> {
    let (service, _) = desktop.access(&window).await?;
    let mut generation = desktop.catalog.lock().await;
    let value = service
        .forget_credentials(server_id, expected_revision)
        .await?;
    catalog_changed(&window, &mut generation);
    Ok(value)
}

#[tauri::command]
pub(crate) async fn connect_server(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    secret: Option<IncomingSecret>,
) -> Response<OperationId> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service
        .connect(server_id, secret.map(|value| value.0))
        .await?)
}

#[tauri::command]
pub(crate) async fn disconnect_server(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
) -> Response<DisconnectReport> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.disconnect(server_id, operation_id).await?)
}

#[tauri::command]
pub(crate) async fn disconnect_all(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
) -> Response<Vec<DisconnectEntry>> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service
        .disconnect_all()
        .await?
        .into_iter()
        .map(|(server_id, result)| match result {
            Ok(report) => DisconnectEntry {
                server_id,
                report: Some(report),
                error: None,
            },
            Err(error) => DisconnectEntry {
                server_id,
                report: None,
                error: Some(error.into()),
            },
        })
        .collect())
}

#[tauri::command]
pub(crate) async fn get_connection_snapshot(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
) -> Response<ConnectionSnapshot> {
    let (service, _) = desktop.access(&window).await?;
    service.get(server_id).await?;
    Ok(service.connection_snapshot(server_id))
}

#[tauri::command]
pub(crate) async fn confirm_host_key(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
    attempt_id: u32,
    request_id: Uuid,
    decision: HostDecision,
) -> Response<()> {
    let (service, _) = desktop.access(&window).await?;
    let context = HostKeyContext {
        server_id,
        operation_id,
        attempt_id,
    };
    let decision = match decision {
        HostDecision::Reject => HostKeyDecision::Reject,
        HostDecision::AcceptOnce => HostKeyDecision::AcceptOnce,
        HostDecision::AcceptAndRemember => HostKeyDecision::AcceptAndRemember,
        HostDecision::ReplaceTrusted => HostKeyDecision::ReplaceTrusted,
    };
    Ok(service.confirm_host_key(context, request_id, decision)?)
}

#[tauri::command]
pub(crate) async fn test_local_proxy(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    proxy: ProxyConfig,
) -> Response<LocalProbeResult> {
    let (service, _) = desktop.access(&window).await?;
    let settings = service.get_settings().await?;
    Ok(probe_local(&proxy, &settings.diagnostic_url, &desktop.stop).await?)
}

#[tauri::command]
pub(crate) async fn detect_local_proxies(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
) -> Response<Vec<DetectedProxy>> {
    let _ = desktop.access(&window).await?;
    Ok(probe_local_proxies(&desktop.stop).await?)
}

#[tauri::command]
pub(crate) async fn scan_ssh_config(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    path: Option<String>,
) -> Response<Vec<SshConfigEntry>> {
    let (service, _) = desktop.access(&window).await?;
    let existing = service.list().await?;
    let path = path
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let entries = tokio::task::spawn_blocking(move || match path {
        Some(path) => scan_ssh_config_file(std::path::Path::new(&path), &existing),
        None => scan_default_ssh_config(&existing),
    })
    .await
    .map_err(|_| AppError::new(ErrorCode::Storage, "SSH config scan failed"))??;
    Ok(entries)
}

#[tauri::command]
pub(crate) async fn diagnose_server(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
) -> Response<RunId> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service
        .start_remote_diagnostic(server_id, operation_id)
        .await?)
}

#[tauri::command]
pub(crate) async fn get_diagnostic_snapshot(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    run_id: RunId,
) -> Response<DiagnosticSnapshot> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.diagnostic_snapshot(run_id)?)
}

#[tauri::command]
pub(crate) async fn cancel_diagnostic(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    run_id: RunId,
) -> Response<()> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.cancel_diagnostic(run_id)?)
}

#[tauri::command]
pub(crate) async fn inspect_remote_env(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
) -> Response<RemoteEnvInspection> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.inspect_remote_env(server_id, operation_id).await?)
}

#[tauri::command]
pub(crate) async fn enable_permit_user_environment(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
) -> Response<RemoteEnvInspection> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service
        .enable_permit_user_environment(server_id, operation_id)
        .await?)
}

#[tauri::command]
pub(crate) async fn setup_ssh_key(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
) -> Response<SshKeySetupReport> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.setup_ssh_key(server_id, operation_id).await?)
}

#[tauri::command]
pub(crate) async fn inspect_remote_tools(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
) -> Response<RemoteToolsInspection> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.inspect_remote_tools(server_id, operation_id).await?)
}

#[tauri::command]
pub(crate) async fn start_tool_install(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
    operation_id: OperationId,
    tool_ids: Vec<ToolId>,
) -> Response<ToolInstallRunId> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service
        .start_tool_install(server_id, operation_id, tool_ids)
        .await?)
}

#[tauri::command]
pub(crate) async fn get_tool_install_snapshot(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    run_id: ToolInstallRunId,
) -> Response<ToolInstallSnapshot> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.tool_install_snapshot(run_id)?)
}

#[tauri::command]
pub(crate) async fn cancel_tool_install(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    run_id: ToolInstallRunId,
) -> Response<()> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.cancel_tool_install(run_id)?)
}

#[tauri::command]
pub(crate) async fn get_proxy_commands(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    server_id: ServerId,
) -> Response<ProxyCommandBundle> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.proxy_commands(server_id).await?)
}

#[tauri::command]
pub(crate) async fn get_settings(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
) -> Response<AppSettings> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.get_settings().await?)
}

#[tauri::command]
pub(crate) async fn save_settings(
    window: WebviewWindow,
    desktop: State<'_, DesktopState>,
    settings: AppSettings,
) -> Response<AppSettings> {
    let (service, _) = desktop.access(&window).await?;
    Ok(service.save_settings(settings).await?)
}

#[tauri::command]
pub(crate) fn set_locale(
    window: WebviewWindow,
    app: AppHandle,
    locale: String,
) -> Response<()> {
    if window.label() != "main" {
        return Err(AppError::new(
            ErrorCode::PlatformUnsupported,
            "This window cannot access TunnelDesk",
        )
        .into());
    }
    if let Some(tray) = app.try_state::<crate::desktop::TrayHandles>() {
        tray.set_locale(&locale);
    }
    Ok(())
}
