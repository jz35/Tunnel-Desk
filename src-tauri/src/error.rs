use serde::Serialize;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    Validation,
    NotFound,
    RevisionConflict,
    CredentialDecisionRequired,
    CredentialMissing,
    CredentialUnavailable,
    CredentialAccessDenied,
    DatabaseBusy,
    DatabaseCorrupt,
    Storage,
    Migration,
    SchemaTooNew,
    AppClosing,
    DataDirectoryInUse,
    PlatformUnsupported,
    ConnectionActive,
    StaleOperation,
    Cancelled,
    ProxyUnavailable,
    SshConnection,
    SshNetwork,
    SshTimeout,
    HostKeyRejected,
    HostKeyChanged,
    HostKeyConfirmationExpired,
    SshAuthentication,
    AgentUnavailable,
    PrivateKeyInvalid,
    ForwardRequestRejected,
    ListenerUnverified,
    ListenerToolUnavailable,
    ListenerExecUnavailable,
    ListenerCheckTimedOut,
    ListenerOutputInvalid,
    ListenerPortInUse,
    ListenerAddressMismatch,
    TransportLost,
    CleanupIncomplete,
    DiagnosticBusy,
    ToolInstallBusy,
    HostKeyConfirmationRequired,
}

impl ErrorCode {
    pub(crate) fn is_listener_check(self) -> bool {
        matches!(
            self,
            Self::ListenerUnverified
                | Self::ListenerToolUnavailable
                | Self::ListenerExecUnavailable
                | Self::ListenerCheckTimedOut
                | Self::ListenerOutputInvalid
                | Self::ListenerPortInUse
                | Self::ListenerAddressMismatch
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureStage {
    LocalProxy,
    SshConnect,
    HostKey,
    Authenticate,
    OpenForward,
    VerifyListener,
    Transport,
    Cleanup,
}

#[derive(Clone, Debug, thiserror::Error)]
#[error("{message}")]
pub struct AppError {
    pub code: ErrorCode,
    message: &'static str,
    field: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicError {
    pub code: ErrorCode,
    pub message: &'static str,
    pub field: Option<&'static str>,
    pub retryable: bool,
}

impl AppError {
    pub fn new(code: ErrorCode, message: &'static str) -> Self {
        Self {
            code,
            message,
            field: None,
        }
    }

    pub fn invalid_field(field: &'static str, message: &'static str) -> Self {
        Self {
            code: ErrorCode::Validation,
            message,
            field: Some(field),
        }
    }

    pub(crate) fn closing() -> Self {
        Self::new(ErrorCode::AppClosing, "The application is closing")
    }

    pub(crate) fn conflict() -> Self {
        Self::new(
            ErrorCode::RevisionConflict,
            "The configuration revision changed",
        )
    }

    pub fn to_public(&self) -> PublicError {
        PublicError {
            code: self.code,
            message: self.message,
            field: self.field,
            retryable: matches!(
                self.code,
                ErrorCode::DatabaseBusy | ErrorCode::CredentialUnavailable | ErrorCode::SshNetwork
            ),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode as SqlCode;
        match error.sqlite_error_code() {
            Some(SqlCode::DatabaseBusy | SqlCode::DatabaseLocked) => Self::new(
                ErrorCode::DatabaseBusy,
                "The configuration database is busy",
            ),
            Some(SqlCode::DatabaseCorrupt | SqlCode::NotADatabase) => Self::new(
                ErrorCode::DatabaseCorrupt,
                "The configuration database is unreadable",
            ),
            _ => Self::new(
                ErrorCode::Storage,
                "The configuration database operation failed",
            ),
        }
    }
}
