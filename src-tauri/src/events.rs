use serde::Serialize;
use uuid::Uuid;

use crate::{
    diagnostics::ProbeOutcome,
    error::{ErrorCode, FailureStage},
    host_keys::PendingHostKey,
    models::ServerId,
    ssh::RemoteEnvSyncStatus,
    ssh_keys::SshKeySetupReport,
};

pub type OperationId = Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionState {
    Disconnected,
    CheckingProxy,
    Connecting,
    AwaitingHostKey,
    Authenticating,
    OpeningForward,
    Connected,
    WaitingRetry,
    Disconnecting,
    CleaningUp,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Health {
    Unknown,
    Unverified,
    Checking,
    Healthy,
    Degraded,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSnapshot {
    pub server_id: ServerId,
    pub operation_id: Option<OperationId>,
    pub attempt_id: u32,
    #[serde(serialize_with = "serialize_sequence")]
    pub seq: u64,
    pub state: ConnectionState,
    pub health: Health,
    pub connected_at: Option<String>,
    pub last_error: Option<ErrorCode>,
    pub failure_stage: Option<FailureStage>,
    pub retry_at: Option<String>,
    pub checked_at: Option<String>,
    pub checked_target: Option<String>,
    pub check_outcome: Option<ProbeOutcome>,
    pub health_stale: bool,
    pub cleanup: Option<DisconnectReport>,
    pub pending_host_key: Option<PendingHostKey>,
    pub remote_env_status: Option<RemoteEnvSyncStatus>,
    pub key_setup_status: Option<SshKeySetupReport>,
}

fn serialize_sequence<S: serde::Serializer>(seq: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(seq)
}

impl ConnectionSnapshot {
    pub(crate) fn initial(server_id: ServerId) -> Self {
        Self {
            server_id,
            operation_id: None,
            attempt_id: 0,
            seq: 0,
            state: ConnectionState::Disconnected,
            health: Health::Unknown,
            connected_at: None,
            last_error: None,
            failure_stage: None,
            retry_at: None,
            checked_at: None,
            checked_target: None,
            check_outcome: None,
            health_stale: false,
            cleanup: None,
            pending_host_key: None,
            remote_env_status: None,
            key_setup_status: None,
        }
    }
}

pub type ConnectionEvent = ConnectionSnapshot;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisconnectReport {
    pub local_cleanup_complete: bool,
    pub remote_listener_release_confirmed: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSnapshot {
    pub server_id: ServerId,
    pub operation_id: OperationId,
    #[serde(serialize_with = "serialize_sequence")]
    pub bytes_up: u64,
    #[serde(serialize_with = "serialize_sequence")]
    pub bytes_down: u64,
    pub rate_up_bps: u64,
    pub rate_down_bps: u64,
    pub active_channels: usize,
    pub sampled_at: String,
}
