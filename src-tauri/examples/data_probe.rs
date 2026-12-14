use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use clap::Parser;
use tunneldesk::{
    app_state::{AppPaths, AppState},
    credentials::{CredentialNamespace, native_store},
    error::{AppError, ErrorCode},
    models::{
        AppSettings, AuthMethod, CredentialUpdate, ProxyConfig, SaveServerInput, SecretString,
        ServerDraft,
    },
};
use uuid::Uuid;

const MARKER: &str = "tunneldesk-p1-probe";

#[derive(Parser)]
struct Args {
    #[arg(
        long,
        help = "Absolute directory in which to create an isolated probe fixture"
    )]
    data_dir: PathBuf,
    #[arg(long)]
    windows_credentials: bool,
    #[arg(
        long,
        requires = "windows_credentials",
        help = "Clean credentials from an earlier failed probe fixture"
    )]
    cleanup_only: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        args.data_dir.is_absolute(),
        "An absolute data directory is required"
    );
    if args.cleanup_only {
        return clean_saved_fixture(&args.data_dir).await;
    }
    let fixture = tempfile::Builder::new()
        .prefix("tunneldesk-p1-")
        .tempdir_in(&args.data_dir)?;
    fs::write(fixture.path().join(MARKER), MARKER)?;
    let paths = AppPaths::from_directory(fixture.path())?;
    let result = run_storage_probe(paths.clone()).await;
    let result = match result {
        Ok(()) if args.windows_credentials => run_credential_probe(paths).await,
        other => other,
    };
    if let Err(error) = result {
        let retained = fixture.keep();
        return Err(error.context(format!("Probe fixture retained at {}", retained.display())));
    }
    fixture.close()?;
    Ok(())
}

fn draft() -> ServerDraft {
    ServerDraft {
        name: "P1 data probe".into(),
        host: "example.com".into(),
        ssh_port: 22,
        username: "tester".into(),
        auth_method: AuthMethod::Password,
        key_path: None,
        jump_host: None,
        proxy: ProxyConfig::default(),
        remote_port: 17892,
        auto_reconnect: true,
        sync_remote_env: false,
        auto_setup_ssh_key: false,
    }
}

async fn run_storage_probe(paths: AppPaths) -> Result<()> {
    let unavailable = || {
        Err(AppError::new(
            ErrorCode::PlatformUnsupported,
            "Native credentials not requested in storage probe",
        ))
    };
    let state = AppState::initialize_with_store(paths.clone(), unavailable).await?;
    let service = state.service();
    ensure!(service.get_settings().await? == AppSettings::default());
    let created = service
        .save(SaveServerInput {
            id: None,
            expected_revision: None,
            draft: draft(),
            credential_update: CredentialUpdate::Keep,
        })
        .await?
        .value;
    let mut edited = created.draft.clone();
    edited.name = "P1 data probe updated".into();
    let updated = service
        .save(SaveServerInput {
            id: Some(created.id),
            expected_revision: Some(created.revision),
            draft: edited,
            credential_update: CredentialUpdate::Keep,
        })
        .await?
        .value;
    let conflict = service
        .delete(created.id, created.revision)
        .await
        .unwrap_err();
    ensure!(conflict.code == ErrorCode::RevisionConflict);
    state.shutdown().await?;
    let state = AppState::initialize_with_store(paths, unavailable).await?;
    ensure!(state.service().get(updated.id).await? == updated);
    state.service().delete(updated.id, updated.revision).await?;
    ensure!(state.service().list().await?.is_empty());
    state.shutdown().await?;
    println!("PASS SQLite defaults, revision checks, reopen and server deletion");
    Ok(())
}

async fn run_credential_probe(paths: AppPaths) -> Result<()> {
    let state = open_native_probe(paths.clone()).await?;
    let secret = SecretString::new(Uuid::new_v4().to_string())?;
    let created = state
        .service()
        .save(SaveServerInput {
            id: None,
            expected_revision: None,
            draft: draft(),
            credential_update: CredentialUpdate::Replace(SecretString::new(
                secret.expose().into(),
            )?),
        })
        .await?
        .value;
    state.shutdown().await?;

    let state = open_native_probe(paths.clone()).await?;
    let service = state.service();
    ensure!(service.load_saved_secret(created.id).await?.expose() == secret.expose());
    let replaced = service
        .save(SaveServerInput {
            id: Some(created.id),
            expected_revision: Some(created.revision),
            draft: created.draft,
            credential_update: CredentialUpdate::Replace(SecretString::new(
                Uuid::new_v4().to_string(),
            )?),
        })
        .await?;
    ensure!(!replaced.cleanup_pending);
    let forgotten = service
        .forget_credentials(created.id, replaced.value.revision)
        .await?;
    ensure!(!forgotten.value.has_saved_credential && !forgotten.cleanup_pending);
    ensure!(
        service
            .load_saved_secret(created.id)
            .await
            .unwrap_err()
            .code
            == ErrorCode::CredentialMissing
    );
    service.delete(created.id, forgotten.value.revision).await?;
    state.shutdown().await?;
    println!("PASS Windows Credential Manager save, reopen, replacement and removal");
    run_recovery_probe(paths).await
}

async fn open_native_probe(paths: AppPaths) -> Result<AppState> {
    let state =
        AppState::initialize_with_store(paths, || native_store(CredentialNamespace::Probe)).await?;
    ensure!(
        state.startup_report().credential_error.is_none(),
        "Windows test credential storage unavailable"
    );
    Ok(state)
}

async fn run_recovery_probe(paths: AppPaths) -> Result<()> {
    let reference = Uuid::new_v4();
    let path = paths.database_path();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let conn = rusqlite::Connection::open(path)?;
        conn.execute("INSERT INTO credential_cleanup_jobs (credential_ref,state,created_at) VALUES (?1,'Staged','probe')", [reference.to_string()])?;
        native_store(CredentialNamespace::Probe)?.put(reference, &SecretString::new(Uuid::new_v4().to_string())?)?;
        Ok(())
    }).await??;
    let state = open_native_probe(paths).await?;
    ensure!(state.startup_report().pending_cleanup_count == 0);
    let missing = tokio::task::spawn_blocking(move || {
        native_store(CredentialNamespace::Probe)?.get(reference)
    })
    .await?;
    ensure!(missing.unwrap_err().code == ErrorCode::CredentialMissing);
    state.shutdown().await?;
    println!("PASS startup reclaimed a staged Windows credential without a server record");
    Ok(())
}

async fn clean_saved_fixture(path: &Path) -> Result<()> {
    let path = path.canonicalize()?;
    ensure!(
        path.file_name()
            .and_then(|p| p.to_str())
            .is_some_and(|p| p.starts_with("tunneldesk-p1-"))
            && fs::read_to_string(path.join(MARKER)).is_ok_and(|s| s == MARKER),
        "Expected a marked P1 probe fixture"
    );
    let state = open_native_probe(AppPaths::from_directory(path)?).await?;
    let service = state.service();
    for server in service.list().await? {
        service.delete(server.id, server.revision).await?;
    }
    let pending = service
        .retry_cleanup()
        .await
        .context("Credential cleanup failed")?;
    state.shutdown().await?;
    ensure!(pending == 0, "Some probe credentials still need cleanup");
    println!("PASS no probe credentials remain pending");
    Ok(())
}
