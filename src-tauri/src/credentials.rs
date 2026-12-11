use std::{fs::File, sync::Arc};

use uuid::Uuid;

use crate::{
    error::{AppError, AppResult, ErrorCode},
    models::SecretString,
    storage::Worker,
};

pub trait CredentialStore: Send + 'static {
    fn put(&mut self, reference: Uuid, secret: &SecretString) -> AppResult<()>;
    fn get(&mut self, reference: Uuid) -> AppResult<SecretString>;
    fn delete(&mut self, reference: Uuid) -> AppResult<()>;
}

pub fn missing_credential() -> AppError {
    AppError::new(
        ErrorCode::CredentialMissing,
        "No saved credential is available",
    )
}

#[derive(Clone, Copy)]
pub enum CredentialNamespace {
    Application,
    Probe,
}

pub fn native_store(namespace: CredentialNamespace) -> AppResult<Box<dyn CredentialStore>> {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    let service = match namespace {
        CredentialNamespace::Application => "TunnelDesk",
        CredentialNamespace::Probe => "TunnelDesk.P1.Test",
    };

    #[cfg(windows)]
    {
        Ok(Box::new(KeyringCredentialStore {
            store: windows_native_keyring_store::Store::new().map_err(keyring_error)?,
            service,
        }))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(KeyringCredentialStore {
            store: apple_native_keyring_store::keychain::Store::new().map_err(keyring_error)?,
            service,
        }))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(KeyringCredentialStore {
            store: dbus_secret_service_keyring_store::Store::new().map_err(keyring_error)?,
            service,
        }))
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = namespace;
        Err(AppError::new(
            ErrorCode::PlatformUnsupported,
            "Native credential storage is supported on Windows, macOS, and Linux",
        ))
    }
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
struct KeyringCredentialStore {
    store: Arc<keyring_core::CredentialStore>,
    service: &'static str,
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
impl KeyringCredentialStore {
    fn entry(&self, reference: Uuid) -> AppResult<keyring_core::Entry> {
        keyring_core::Entry::new_in_store(&self.store, self.service, &reference.to_string())
            .map_err(keyring_error)
    }
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
impl CredentialStore for KeyringCredentialStore {
    fn put(&mut self, reference: Uuid, secret: &SecretString) -> AppResult<()> {
        #[cfg(windows)]
        if secret.expose().len() > 2560 {
            return Err(AppError::invalid_field(
                "secret",
                "The secret exceeds Windows Credential Manager's capacity",
            ));
        }
        self.entry(reference)?
            .set_secret(secret.expose().as_bytes())
            .map_err(keyring_error)
    }

    fn get(&mut self, reference: Uuid) -> AppResult<SecretString> {
        let bytes =
            zeroize::Zeroizing::new(self.entry(reference)?.get_secret().map_err(keyring_error)?);
        let value = std::str::from_utf8(&bytes).map_err(|_| {
            AppError::new(
                ErrorCode::CredentialUnavailable,
                "Saved credential has invalid encoding",
            )
        })?;
        SecretString::new(value.to_owned())
    }

    fn delete(&mut self, reference: Uuid) -> AppResult<()> {
        match self.entry(reference)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(keyring_error(error)),
        }
    }
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn keyring_error(error: keyring_core::Error) -> AppError {
    match error {
        keyring_core::Error::NoEntry => missing_credential(),
        keyring_core::Error::NoStorageAccess(_) => AppError::new(
            ErrorCode::CredentialAccessDenied,
            "Access to the system credential store was denied",
        ),
        _ => AppError::new(
            ErrorCode::CredentialUnavailable,
            "The system credential store operation failed",
        ),
    }
}

pub(crate) struct CredentialWorker(Worker<Box<dyn CredentialStore>>);

impl CredentialWorker {
    pub(crate) async fn start(
        initialize: impl FnOnce() -> AppResult<Box<dyn CredentialStore>> + Send + 'static,
        lease: Arc<File>,
    ) -> AppResult<Self> {
        Worker::start("tunneldesk-credentials", initialize, Some(lease))
            .await
            .map(Self)
    }

    pub(crate) async fn put(&self, reference: Uuid, secret: SecretString) -> AppResult<()> {
        self.0
            .call(move |store| store.put(reference, &secret))
            .await
    }

    pub(crate) async fn get(&self, reference: Uuid) -> AppResult<SecretString> {
        self.0.call(move |store| store.get(reference)).await
    }

    pub(crate) async fn delete(&self, reference: Uuid) -> AppResult<()> {
        match self.0.call(move |store| store.delete(reference)).await {
            Err(error) if error.code == ErrorCode::CredentialMissing => Ok(()),
            result => result,
        }
    }

    pub(crate) async fn close(&self) -> AppResult<()> {
        self.0.close().await
    }
}
