use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

use tokio::sync::{Mutex as AsyncMutex, broadcast, mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    diagnostics::{ProbeJob, ProbeOutcome},
    error::{AppError, AppResult, ErrorCode, FailureStage},
    events::{
        ConnectionEvent, ConnectionSnapshot, ConnectionState, DisconnectReport, Health,
        TrafficSnapshot,
    },
    host_keys::{HostKeyContext, PendingHostKey},
    models::ServerId,
    remote_tools::RemoteToolsInspection,
    ssh::{RemoteEnvInspection, RemoteEnvSyncStatus},
    ssh_keys::SshKeySetupReport,
};

const CLEANUP_WAIT: Duration = Duration::from_secs(18);

pub(crate) enum RemoteSessionOp {
    InspectRemoteEnv {
        reply: oneshot::Sender<AppResult<RemoteEnvInspection>>,
    },
    EnablePermitUserEnvironment {
        reply: oneshot::Sender<AppResult<RemoteEnvInspection>>,
    },
    InstallAuthorizedKey {
        public_key: String,
        reply: oneshot::Sender<AppResult<bool>>,
    },
    InspectRemoteTools {
        reply: oneshot::Sender<AppResult<RemoteToolsInspection>>,
    },
    OpenExecChannel {
        reply: oneshot::Sender<AppResult<russh::Channel<russh::client::Msg>>>,
    },
}

pub(crate) struct Operation {
    pub context: HostKeyContext,
    pub stop: CancellationToken,
    pub done: watch::Sender<Option<DisconnectReport>>,
    pub probes: mpsc::Sender<ProbeRequest>,
    pub remote_ops: mpsc::Sender<RemoteSessionOp>,
}

pub(crate) type ProbeRequest = Arc<ProbeJob>;

struct Slot {
    snapshot: ConnectionSnapshot,
    active: Option<Arc<Operation>>,
}

pub(crate) struct TunnelManager {
    slots: Mutex<HashMap<ServerId, Slot>>,
    gates: Mutex<HashMap<ServerId, Weak<AsyncMutex<()>>>>,
    events: broadcast::Sender<ConnectionEvent>,
    traffic_events: broadcast::Sender<TrafficSnapshot>,
}

impl Default for TunnelManager {
    fn default() -> Self {
        Self {
            slots: Mutex::default(),
            gates: Mutex::default(),
            events: broadcast::channel(128).0,
            traffic_events: broadcast::channel(128).0,
        }
    }
}

impl TunnelManager {
    pub fn gate(&self, id: ServerId) -> Arc<AsyncMutex<()>> {
        let mut gates = self.gates.lock().unwrap();
        gates.retain(|_, gate| gate.strong_count() != 0);
        if let Some(gate) = gates.get(&id).and_then(Weak::upgrade) {
            return gate;
        }
        let gate = Arc::new(AsyncMutex::new(()));
        gates.insert(id, Arc::downgrade(&gate));
        gate
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ConnectionEvent> {
        self.events.subscribe()
    }

    pub fn subscribe_traffic(&self) -> broadcast::Receiver<TrafficSnapshot> {
        self.traffic_events.subscribe()
    }

    pub fn publish_traffic(&self, snapshot: TrafficSnapshot) {
        if self
            .connected(snapshot.server_id)
            .is_some_and(|(_, context)| context.operation_id == snapshot.operation_id)
        {
            let _ = self.traffic_events.send(snapshot);
        }
    }

    pub fn snapshot(&self, id: ServerId) -> ConnectionSnapshot {
        self.slots
            .lock()
            .unwrap()
            .get(&id)
            .map(|slot| slot.snapshot.clone())
            .unwrap_or_else(|| ConnectionSnapshot::initial(id))
    }

    pub fn active(&self, id: ServerId) -> Option<Arc<Operation>> {
        self.slots.lock().unwrap().get(&id)?.active.clone()
    }

    pub fn connected(&self, id: ServerId) -> Option<(Arc<Operation>, HostKeyContext)> {
        let slots = self.slots.lock().unwrap();
        let slot = slots.get(&id)?;
        let op = slot.active.as_ref()?;
        if slot.snapshot.state != ConnectionState::Connected || op.stop.is_cancelled() {
            return None;
        }
        Some((
            op.clone(),
            HostKeyContext {
                attempt_id: slot.snapshot.attempt_id,
                ..op.context
            },
        ))
    }

    pub fn begin_retry(&self, context: HostKeyContext) -> Option<HostKeyContext> {
        let mut next = None;
        self.update(context, |slot, op| {
            if slot.snapshot.state != ConnectionState::WaitingRetry || op.stop.is_cancelled() {
                return false;
            }
            let Some(attempt_id) = context.attempt_id.checked_add(1) else {
                return false;
            };
            let seq = slot.snapshot.seq;
            slot.snapshot = ConnectionSnapshot::initial(context.server_id);
            slot.snapshot.seq = seq;
            slot.snapshot.operation_id = Some(context.operation_id);
            slot.snapshot.attempt_id = attempt_id;
            slot.snapshot.state = ConnectionState::CheckingProxy;
            next = Some(HostKeyContext {
                attempt_id,
                ..context
            });
            true
        });
        next
    }

    pub fn waiting_retry(
        &self,
        context: HostKeyContext,
        stage: FailureStage,
        code: ErrorCode,
        report: DisconnectReport,
        delay: Duration,
    ) {
        self.update(context, |slot, op| {
            if op.stop.is_cancelled() || slot.snapshot.state != ConnectionState::CleaningUp {
                return false;
            }
            slot.snapshot.state = ConnectionState::WaitingRetry;
            slot.snapshot.health = Health::Unknown;
            slot.snapshot.connected_at = None;
            slot.snapshot.last_error = Some(code);
            slot.snapshot.failure_stage = Some(stage);
            slot.snapshot.cleanup = Some(report);
            slot.snapshot.retry_at = (time::OffsetDateTime::now_utc() + delay)
                .format(&time::format_description::well_known::Rfc3339)
                .ok();
            true
        });
    }

    pub fn diagnostic_health(
        &self,
        context: HostKeyContext,
        health: Health,
        outcome: Option<ProbeOutcome>,
        target: Option<String>,
        stale: bool,
    ) {
        self.update(context, |slot, op| {
            let state = &mut slot.snapshot;
            if state.state != ConnectionState::Connected || op.stop.is_cancelled() {
                return false;
            }
            state.health = health;
            if let Some(target) = target {
                state.checked_at = time::OffsetDateTime::now_utc()
                    .format(&time::format_description::well_known::Rfc3339)
                    .ok();
                state.checked_target = Some(target);
            }
            state.check_outcome = outcome;
            state.health_stale = stale;
            true
        });
    }

    pub fn set_remote_env_status(&self, context: HostKeyContext, status: RemoteEnvSyncStatus) {
        self.update(context, |slot, op| {
            if slot.snapshot.state != ConnectionState::Connected || op.stop.is_cancelled() {
                return false;
            }
            slot.snapshot.remote_env_status = Some(status);
            true
        });
    }

    pub fn set_key_setup_status(&self, context: HostKeyContext, report: SshKeySetupReport) {
        self.update(context, |slot, op| {
            if slot.snapshot.state != ConnectionState::Connected || op.stop.is_cancelled() {
                return false;
            }
            slot.snapshot.key_setup_status = Some(report);
            true
        });
    }

    pub fn register(
        &self,
        id: ServerId,
    ) -> (
        Arc<Operation>,
        mpsc::Receiver<ProbeRequest>,
        mpsc::Receiver<RemoteSessionOp>,
    ) {
        let mut slots = self.slots.lock().unwrap();
        let slot = slots.entry(id).or_insert_with(|| Slot {
            snapshot: ConnectionSnapshot::initial(id),
            active: None,
        });
        assert!(
            slot.active.is_none(),
            "server gate must prevent a duplicate connection"
        );
        let (probes, probe_rx) = mpsc::channel(1);
        let (remote_ops, remote_ops_rx) = mpsc::channel(8);
        let operation = Arc::new(Operation {
            context: HostKeyContext {
                server_id: id,
                operation_id: Uuid::new_v4(),
                attempt_id: 1,
            },
            stop: CancellationToken::new(),
            done: watch::channel(None).0,
            probes,
            remote_ops,
        });
        let seq = slot.snapshot.seq;
        slot.snapshot = ConnectionSnapshot::initial(id);
        slot.snapshot.seq = seq;
        slot.snapshot.operation_id = Some(operation.context.operation_id);
        slot.snapshot.attempt_id = 1;
        slot.snapshot.state = ConnectionState::CheckingProxy;
        slot.active = Some(Arc::clone(&operation));
        self.publish(&mut slot.snapshot);
        (operation, probe_rx, remote_ops_rx)
    }

    pub fn phase(
        &self,
        context: HostKeyContext,
        state: ConnectionState,
        pending: Option<PendingHostKey>,
    ) {
        self.update(context, |slot, op| {
            use ConnectionState::*;
            let allowed = matches!(
                (slot.snapshot.state, state),
                (CheckingProxy, Connecting)
                    | (Connecting, AwaitingHostKey | Authenticating)
                    | (AwaitingHostKey, Authenticating)
                    | (Authenticating, OpeningForward)
                    | (OpeningForward, Connected)
                    | (
                        CheckingProxy
                            | Connecting
                            | AwaitingHostKey
                            | Authenticating
                            | OpeningForward
                            | Connected
                            | WaitingRetry,
                        Disconnecting
                    )
                    | (
                        CheckingProxy
                            | Connecting
                            | AwaitingHostKey
                            | Authenticating
                            | OpeningForward
                            | Connected
                            | Disconnecting,
                        CleaningUp
                    )
            );
            if !allowed || (op.stop.is_cancelled() && !matches!(state, Disconnecting | CleaningUp))
            {
                return false;
            }
            slot.snapshot.state = state;
            slot.snapshot.pending_host_key = pending;
            if state == Connected {
                slot.snapshot.health = Health::Unverified;
                slot.snapshot.connected_at = time::OffsetDateTime::now_utc()
                    .format(&time::format_description::well_known::Rfc3339)
                    .ok();
            }
            true
        });
    }

    pub fn finish(
        &self,
        context: HostKeyContext,
        error: Option<(FailureStage, ErrorCode)>,
        report: DisconnectReport,
    ) {
        self.update(context, |slot, op| {
            slot.active = None;
            slot.snapshot.state = if error.is_some() {
                ConnectionState::Failed
            } else {
                ConnectionState::Disconnected
            };
            slot.snapshot.health = Health::Unknown;
            slot.snapshot.connected_at = None;
            slot.snapshot.last_error = error.map(|(_, code)| code);
            slot.snapshot.failure_stage = error.map(|(stage, _)| stage);
            slot.snapshot.retry_at = None;
            slot.snapshot.pending_host_key = None;
            slot.snapshot.cleanup = Some(report);
            op.done.send_replace(Some(report));
            true
        });
    }

    pub fn remove(&self, id: ServerId) {
        self.slots.lock().unwrap().remove(&id);
    }

    pub async fn disconnect(&self, operation: Arc<Operation>) -> AppResult<DisconnectReport> {
        self.cancel(&operation);
        wait_done(&operation, tokio::time::Instant::now() + CLEANUP_WAIT).await
    }

    pub async fn shutdown(&self) -> AppResult<()> {
        let operations = self.cancel_all();
        let mut result = Ok(());
        for (_, outcome) in Self::wait_all(operations).await {
            if let Err(error) = outcome {
                result = Err(error);
            }
        }
        result
    }

    pub fn cancel_all(&self) -> Vec<Arc<Operation>> {
        let operations: Vec<_> = self
            .slots
            .lock()
            .unwrap()
            .values()
            .filter_map(|slot| slot.active.clone())
            .collect();
        for operation in &operations {
            self.cancel(operation);
        }
        operations
    }

    pub async fn wait_all(
        operations: Vec<Arc<Operation>>,
    ) -> Vec<(ServerId, AppResult<DisconnectReport>)> {
        let deadline = tokio::time::Instant::now() + CLEANUP_WAIT;
        let mut result = Vec::with_capacity(operations.len());
        for operation in operations {
            result.push((
                operation.context.server_id,
                wait_done(&operation, deadline).await,
            ));
        }
        result
    }

    fn cancel(&self, operation: &Operation) {
        operation.stop.cancel();
        let attempt_id = self.snapshot(operation.context.server_id).attempt_id;
        self.phase(
            HostKeyContext {
                attempt_id,
                ..operation.context
            },
            ConnectionState::Disconnecting,
            None,
        );
    }

    fn update(&self, context: HostKeyContext, apply: impl FnOnce(&mut Slot, &Operation) -> bool) {
        let mut slots = self.slots.lock().unwrap();
        if let Some(slot) = slots.get_mut(&context.server_id)
            && slot.snapshot.attempt_id == context.attempt_id
            && let Some(op) = slot
                .active
                .clone()
                .filter(|op| op.context.operation_id == context.operation_id)
            && apply(slot, &op)
        {
            self.publish(&mut slot.snapshot);
        }
    }

    fn publish(&self, snapshot: &mut ConnectionSnapshot) {
        snapshot.seq += 1;
        let _ = self.events.send(snapshot.clone());
    }
}

async fn wait_done(
    operation: &Operation,
    deadline: tokio::time::Instant,
) -> AppResult<DisconnectReport> {
    let mut receiver = operation.done.subscribe();
    let result = tokio::time::timeout_at(deadline, receiver.wait_for(Option::is_some)).await;
    match result {
        Ok(Ok(report)) => Ok(report.expect("wait_for checked that the report exists")),
        _ => Err(AppError::new(
            ErrorCode::CleanupIncomplete,
            "The connection is still being cleaned up",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stale_operation_cannot_publish_or_cancel_new_operation() {
        let manager = TunnelManager::default();
        let id = Uuid::new_v4();
        let (old, _, _) = manager.register(id);
        manager.phase(old.context, ConnectionState::CleaningUp, None);
        manager.finish(old.context, None, DisconnectReport::default());
        let (new, _, _) = manager.register(id);
        let before = manager.snapshot(id);
        manager.phase(old.context, ConnectionState::Connecting, None);
        manager.finish(
            old.context,
            Some((FailureStage::Transport, ErrorCode::TransportLost)),
            DisconnectReport::default(),
        );
        manager.cancel(&old);
        let after = manager.snapshot(id);
        assert_eq!(after.operation_id, Some(new.context.operation_id));
        assert_eq!(after.seq, before.seq);
        assert_eq!(after.state, ConnectionState::CheckingProxy);
        assert!(!new.stop.is_cancelled());
    }

    #[tokio::test]
    async fn lagged_receiver_can_reload_snapshot() {
        let manager = TunnelManager::default();
        let id = Uuid::new_v4();
        let mut events = manager.subscribe();
        for _ in 0..129 {
            let (operation, _, _) = manager.register(id);
            manager.phase(operation.context, ConnectionState::CleaningUp, None);
            manager.finish(operation.context, None, DisconnectReport::default());
        }
        assert!(matches!(
            events.recv().await,
            Err(broadcast::error::RecvError::Lagged(_))
        ));
        let latest = manager.snapshot(id);
        assert_eq!(latest.state, ConnectionState::Disconnected);
        assert_eq!(latest.seq, 129 * 3);
    }

    #[tokio::test]
    async fn late_attempt_cannot_mutate_the_new_snapshot() {
        let manager = TunnelManager::default();
        let id = Uuid::new_v4();
        let (first, _, _) = manager.register(id);
        manager.phase(first.context, ConnectionState::CleaningUp, None);
        manager.waiting_retry(
            first.context,
            FailureStage::Transport,
            ErrorCode::TransportLost,
            DisconnectReport::default(),
            Duration::from_secs(2),
        );
        let second = manager.begin_retry(first.context).unwrap();
        manager.phase(second, ConnectionState::Connecting, None);
        let before = manager.snapshot(id);
        manager.phase(first.context, ConnectionState::Authenticating, None);
        manager.finish(
            first.context,
            Some((FailureStage::Transport, ErrorCode::TransportLost)),
            DisconnectReport::default(),
        );
        let after = manager.snapshot(id);
        assert_eq!(after.attempt_id, 2);
        assert_eq!(after.seq, before.seq);
        assert_eq!(after.state, ConnectionState::Connecting);
    }
}
