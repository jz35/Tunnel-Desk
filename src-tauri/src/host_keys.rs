use std::{collections::HashMap, sync::Mutex, time::Duration};

use serde::Serialize;
use tokio::{sync::oneshot, time::Instant};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult, ErrorCode},
    events::OperationId,
    models::ServerId,
    storage::Storage,
};

const CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Endpoint {
    pub host: String,
    pub port: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HostKey {
    pub algorithm: String,
    pub bytes: Vec<u8>,
    pub fingerprint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostKeyContext {
    pub server_id: ServerId,
    pub operation_id: OperationId,
    pub attempt_id: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingHostKey {
    #[serde(flatten)]
    pub context: HostKeyContext,
    pub request_id: Uuid,
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub fingerprint: String,
    pub old_fingerprint: Option<String>,
    pub expires_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKeyDecision {
    Reject,
    AcceptOnce,
    AcceptAndRemember,
    ReplaceTrusted,
}

struct Request {
    context: HostKeyContext,
    expires: Instant,
    changed: bool,
    stop: CancellationToken,
    answer: oneshot::Sender<HostKeyDecision>,
}

#[derive(Default)]
pub(crate) struct HostKeyService {
    pending: Mutex<HashMap<Uuid, Request>>,
}

impl HostKeyService {
    pub(crate) async fn verify_retry(
        &self,
        storage: &Storage,
        endpoint: Endpoint,
        observed: &HostKey,
        operation_key: Option<&HostKey>,
    ) -> AppResult<()> {
        let stored = storage.find_host_key(endpoint).await?;
        match stored.as_ref().or(operation_key) {
            Some(expected) if expected == observed => Ok(()),
            Some(_) => Err(AppError::new(
                ErrorCode::HostKeyChanged,
                "The host key changed during reconnect",
            )),
            None => Err(AppError::new(
                ErrorCode::HostKeyConfirmationRequired,
                "Reconnect manually to confirm the host key",
            )),
        }
    }

    pub async fn verify(
        &self,
        storage: &Storage,
        context: HostKeyContext,
        endpoint: Endpoint,
        key: HostKey,
        stop: &CancellationToken,
        publish: impl FnOnce(PendingHostKey) + Send,
    ) -> AppResult<()> {
        let old = storage.find_host_key(endpoint.clone()).await?;
        if stop.is_cancelled() {
            return Err(cancelled());
        }
        if old.as_ref() == Some(&key) {
            return Ok(());
        }
        let request_id = Uuid::new_v4();
        let expires = Instant::now() + CONFIRMATION_TIMEOUT;
        let expires_at = (time::OffsetDateTime::now_utc() + CONFIRMATION_TIMEOUT)
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| {
                AppError::new(ErrorCode::Storage, "Could not format host key expiration")
            })?;
        let (answer, receive) = oneshot::channel();
        self.pending.lock().unwrap().insert(
            request_id,
            Request {
                context,
                expires,
                changed: old.is_some(),
                stop: stop.clone(),
                answer,
            },
        );
        publish(PendingHostKey {
            context,
            request_id,
            host: endpoint.host.clone(),
            port: endpoint.port,
            algorithm: key.algorithm.clone(),
            fingerprint: key.fingerprint.clone(),
            old_fingerprint: old.as_ref().map(|key| key.fingerprint.clone()),
            expires_at,
        });
        let decision = tokio::select! {
            biased;
            _ = stop.cancelled() => Err(cancelled()),
            _ = tokio::time::sleep_until(expires) => Err(AppError::new(
                ErrorCode::HostKeyConfirmationExpired, "Host key confirmation expired")),
            result = receive => result.map_err(|_| cancelled()),
        };
        self.pending.lock().unwrap().remove(&request_id);
        match decision? {
            HostKeyDecision::Reject => Err(AppError::new(
                if old.is_some() {
                    ErrorCode::HostKeyChanged
                } else {
                    ErrorCode::HostKeyRejected
                },
                "The server host key was rejected",
            )),
            HostKeyDecision::AcceptOnce => {
                let current = storage.find_host_key(endpoint).await?;
                if current.is_some() && current.as_ref() != Some(&key) {
                    return Err(AppError::new(
                        ErrorCode::HostKeyChanged,
                        "Another connection trusted a different host key",
                    ));
                }
                Ok(())
            }
            HostKeyDecision::AcceptAndRemember | HostKeyDecision::ReplaceTrusted => {
                storage
                    .compare_and_set_host_key(endpoint, old, key, stop.clone())
                    .await
            }
        }
    }

    pub fn confirm(
        &self,
        context: HostKeyContext,
        id: Uuid,
        decision: HostKeyDecision,
    ) -> AppResult<()> {
        let mut pending = self.pending.lock().unwrap();
        let request = pending
            .get(&id)
            .filter(|request| {
                request.context == context
                    && !request.stop.is_cancelled()
                    && Instant::now() < request.expires
            })
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::StaleOperation,
                    "The host key request is no longer active",
                )
            })?;
        let valid = match decision {
            HostKeyDecision::Reject => true,
            HostKeyDecision::ReplaceTrusted => request.changed,
            HostKeyDecision::AcceptOnce | HostKeyDecision::AcceptAndRemember => !request.changed,
        };
        if !valid {
            return Err(AppError::new(
                ErrorCode::HostKeyChanged,
                "A changed key requires explicit replacement",
            ));
        }
        pending
            .remove(&id)
            .unwrap()
            .answer
            .send(decision)
            .map_err(|_| cancelled())
    }

    pub fn cancel_pending(&self, operation_id: OperationId) {
        self.pending
            .lock()
            .unwrap()
            .retain(|_, request| request.context.operation_id != operation_id);
    }
}

pub(crate) fn cancelled() -> AppError {
    AppError::new(ErrorCode::Cancelled, "The connection was cancelled")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(id: u8) -> HostKey {
        HostKey {
            algorithm: "ssh-ed25519".into(),
            bytes: vec![id],
            fingerprint: format!("SHA256:{id}"),
        }
    }

    #[tokio::test]
    async fn changed_key_requires_explicit_replace() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::open(dir.path().join("test.sqlite3"))
            .await
            .unwrap();
        let endpoint = Endpoint {
            host: "test.example".into(),
            port: 22,
        };
        let stop = CancellationToken::new();
        storage
            .compare_and_set_host_key(endpoint.clone(), None, key(1), stop.clone())
            .await
            .unwrap();
        let service = HostKeyService::default();
        let context = HostKeyContext {
            server_id: Uuid::new_v4(),
            operation_id: Uuid::new_v4(),
            attempt_id: 1,
        };
        let verified = service
            .verify(
                &storage,
                context,
                endpoint.clone(),
                key(2),
                &stop,
                |pending| {
                    assert_eq!(pending.old_fingerprint, Some(key(1).fingerprint));
                    assert_eq!(
                        service
                            .confirm(context, pending.request_id, HostKeyDecision::AcceptOnce)
                            .unwrap_err()
                            .code,
                        ErrorCode::HostKeyChanged,
                    );
                    service
                        .confirm(context, pending.request_id, HostKeyDecision::ReplaceTrusted)
                        .unwrap();
                },
            )
            .await;
        assert!(verified.is_ok());
        assert_eq!(storage.find_host_key(endpoint).await.unwrap(), Some(key(2)));
        storage.close().await.unwrap();
    }

    #[tokio::test]
    async fn concurrent_replace_has_one_winner() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::open(dir.path().join("test.sqlite3"))
            .await
            .unwrap();
        let endpoint = Endpoint {
            host: "test.example".into(),
            port: 22,
        };
        let stop = CancellationToken::new();
        storage
            .compare_and_set_host_key(endpoint.clone(), None, key(1), stop.clone())
            .await
            .unwrap();
        let (a, b) = tokio::join!(
            storage.compare_and_set_host_key(endpoint.clone(), Some(key(1)), key(2), stop.clone()),
            storage.compare_and_set_host_key(endpoint.clone(), Some(key(1)), key(3), stop),
        );
        assert_eq!(u8::from(a.is_ok()) + u8::from(b.is_ok()), 1);
        assert_eq!(a.err().or(b.err()).unwrap().code, ErrorCode::HostKeyChanged);
        storage.close().await.unwrap();
    }

    #[tokio::test]
    async fn cancellation_invalidates_pending_request_without_saving_key() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::open(dir.path().join("test.sqlite3"))
            .await
            .unwrap();
        let endpoint = Endpoint {
            host: "test.example".into(),
            port: 22,
        };
        let stop = CancellationToken::new();
        let service = HostKeyService::default();
        let context = HostKeyContext {
            server_id: Uuid::new_v4(),
            operation_id: Uuid::new_v4(),
            attempt_id: 1,
        };
        let result = service
            .verify(
                &storage,
                context,
                endpoint.clone(),
                key(1),
                &stop,
                |pending| {
                    stop.cancel();
                    assert_eq!(
                        service
                            .confirm(
                                context,
                                pending.request_id,
                                HostKeyDecision::AcceptAndRemember
                            )
                            .unwrap_err()
                            .code,
                        ErrorCode::StaleOperation,
                    );
                },
            )
            .await;
        assert_eq!(result.unwrap_err().code, ErrorCode::Cancelled);
        assert!(storage.find_host_key(endpoint).await.unwrap().is_none());
        storage.close().await.unwrap();
    }
}
