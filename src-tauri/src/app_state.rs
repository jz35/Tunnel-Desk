use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Serialize;

use crate::{
    credentials::{CredentialNamespace, CredentialStore, CredentialWorker, native_store},
    error::{AppError, AppResult, ErrorCode},
    server_service::ServerService,
    storage::Storage,
};

#[derive(Clone, Debug)]
pub struct AppPaths {
    directory: PathBuf,
}

impl AppPaths {
    pub fn resolve_default() -> AppResult<Self> {
        let dirs =
            directories::ProjectDirs::from("", "TunnelDesk", "TunnelDesk").ok_or_else(|| {
                AppError::new(
                    ErrorCode::Storage,
                    "The application data directory is unavailable",
                )
            })?;
        Self::from_directory(dirs.data_local_dir())
    }

    pub fn from_directory(path: impl AsRef<Path>) -> AppResult<Self> {
        let path = path.as_ref();
        if !path.is_absolute() {
            return Err(AppError::invalid_field(
                "dataDirectory",
                "An absolute data directory is required",
            ));
        }
        fs::create_dir_all(path).map_err(|_| directory_error())?;
        Ok(Self {
            directory: path.canonicalize().map_err(|_| directory_error())?,
        })
    }

    pub fn database_path(&self) -> PathBuf {
        self.directory.join("tunneldesk.sqlite3")
    }

    fn acquire_lock(&self) -> AppResult<File> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.directory.join("tunneldesk.lock"))
            .map_err(|_| directory_error())?;
        fs2::FileExt::try_lock_exclusive(&file).map_err(|error| {
            if error.kind() == fs2::lock_contended_error().kind()
                && error.raw_os_error() == fs2::lock_contended_error().raw_os_error()
            {
                AppError::new(
                    ErrorCode::DataDirectoryInUse,
                    "Another TunnelDesk instance is using this data directory",
                )
            } else {
                directory_error()
            }
        })?;
        Ok(file)
    }
}

fn directory_error() -> AppError {
    AppError::new(
        ErrorCode::Storage,
        "The application data directory could not be opened",
    )
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupReport {
    pub storage_ready: bool,
    pub credential_error: Option<ErrorCode>,
    pub pending_cleanup_count: u32,
}

pub struct AppState {
    service: Arc<ServerService>,
    report: StartupReport,
    _lease: Arc<File>,
}

impl AppState {
    pub async fn initialize(paths: AppPaths) -> AppResult<Self> {
        Self::initialize_with_store(paths, || native_store(CredentialNamespace::Application)).await
    }

    pub async fn initialize_with_store(
        paths: AppPaths,
        factory: impl FnOnce() -> AppResult<Box<dyn CredentialStore>> + Send + 'static,
    ) -> AppResult<Self> {
        let lease = Arc::new(paths.acquire_lock()?);
        let storage =
            Storage::open_with_lease(paths.database_path(), Some(Arc::clone(&lease))).await?;
        let credentials = CredentialWorker::start(factory, Arc::clone(&lease)).await;
        let service = Arc::new(ServerService::new(storage, credentials));
        let pending_cleanup_count = match service.recover_pending_cleanup().await {
            Ok(count) => count,
            Err(error) => {
                let _ = service.shutdown().await;
                return Err(error);
            }
        };
        let report = StartupReport {
            storage_ready: true,
            credential_error: service.credential_status(),
            pending_cleanup_count,
        };
        Ok(Self {
            service,
            report,
            _lease: lease,
        })
    }

    pub fn service(&self) -> &Arc<ServerService> {
        &self.service
    }

    pub fn startup_report(&self) -> &StartupReport {
        &self.report
    }

    pub async fn shutdown(self) -> AppResult<()> {
        self.service.shutdown().await
    }
}
