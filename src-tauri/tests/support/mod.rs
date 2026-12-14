#![allow(dead_code)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use tempfile::TempDir;
use tokio::sync::oneshot;
use tunneldesk::{
    app_state::{AppPaths, AppState},
    credentials::{CredentialStore, missing_credential},
    error::{AppError, AppResult, ErrorCode},
    models::{
        AuthMethod, CredentialUpdate, ProxyConfig, SaveServerInput, SecretString, ServerDraft,
    },
};
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct Vault(Arc<Mutex<VaultState>>);

#[derive(Default)]
struct VaultState {
    entries: HashMap<Uuid, SecretString>,
    fail_delete: bool,
    fail_after_put: bool,
    pause_put: Option<(oneshot::Sender<()>, mpsc::Receiver<()>)>,
}

impl Vault {
    pub fn count(&self) -> usize {
        self.0.lock().unwrap().entries.len()
    }
    pub fn fail_delete(&self, fail: bool) {
        self.0.lock().unwrap().fail_delete = fail;
    }
    pub fn fail_after_put(&self) {
        self.0.lock().unwrap().fail_after_put = true;
    }
    pub fn pause_put(&self) -> (oneshot::Receiver<()>, mpsc::Sender<()>) {
        let (started, entered) = oneshot::channel();
        let (resume, wait) = mpsc::channel();
        self.0.lock().unwrap().pause_put = Some((started, wait));
        (entered, resume)
    }
}

impl CredentialStore for Vault {
    fn put(&mut self, reference: Uuid, secret: &SecretString) -> AppResult<()> {
        let (pause, fail) = {
            let mut state = self.0.lock().unwrap();
            state
                .entries
                .insert(reference, SecretString::new(secret.expose().into())?);
            (
                state.pause_put.take(),
                std::mem::take(&mut state.fail_after_put),
            )
        };
        if let Some((started, wait)) = pause {
            let _ = started.send(());
            wait.recv_timeout(Duration::from_secs(5))
                .map_err(|_| unavailable())?;
        }
        if fail { Err(unavailable()) } else { Ok(()) }
    }

    fn get(&mut self, reference: Uuid) -> AppResult<SecretString> {
        let state = self.0.lock().unwrap();
        SecretString::new(
            state
                .entries
                .get(&reference)
                .ok_or_else(missing_credential)?
                .expose()
                .into(),
        )
    }

    fn delete(&mut self, reference: Uuid) -> AppResult<()> {
        let mut state = self.0.lock().unwrap();
        if state.fail_delete {
            return Err(unavailable());
        }
        state
            .entries
            .remove(&reference)
            .map(|_| ())
            .ok_or_else(missing_credential)
    }
}

pub fn unavailable() -> AppError {
    AppError::new(
        ErrorCode::CredentialUnavailable,
        "Test credential store unavailable",
    )
}

pub struct TestContext {
    pub directory: TempDir,
    pub paths: AppPaths,
    pub vault: Vault,
}

impl TestContext {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_directory(directory.path()).unwrap();
        Self {
            directory,
            paths,
            vault: Vault::default(),
        }
    }

    pub async fn open(&self) -> AppState {
        let vault = self.vault.clone();
        AppState::initialize_with_store(self.paths.clone(), || Ok(Box::new(vault)))
            .await
            .unwrap()
    }
}

pub fn new_server(update: CredentialUpdate) -> SaveServerInput {
    SaveServerInput {
        id: None,
        expected_revision: None,
        draft: ServerDraft {
            name: "Test server".into(),
            host: "SERVER.Example".into(),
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
        },
        credential_update: update,
    }
}

pub fn secret(value: &str) -> SecretString {
    SecretString::new(value.into()).unwrap()
}

pub fn replace(value: &str) -> CredentialUpdate {
    CredentialUpdate::Replace(secret(value))
}
