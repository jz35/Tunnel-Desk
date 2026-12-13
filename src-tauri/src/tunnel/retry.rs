use std::time::Duration;

use crate::error::{ErrorCode, FailureStage};

pub(super) const STABLE_CONNECTION: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RetryClass {
    Transient,
    UserAction,
    Cancelled,
    Fatal,
}

pub(super) fn classify_failure(stage: FailureStage, code: ErrorCode) -> RetryClass {
    use ErrorCode::*;
    use FailureStage as Stage;
    match (stage, code) {
        (_, Cancelled | AppClosing) => RetryClass::Cancelled,
        (Stage::LocalProxy, ProxyUnavailable)
        | (Stage::SshConnect, SshTimeout | SshNetwork)
        | (Stage::Authenticate | Stage::OpenForward, SshNetwork)
        | (Stage::Transport, TransportLost) => RetryClass::Transient,
        (_, code) if code.is_listener_check() => RetryClass::UserAction,
        (
            _,
            HostKeyChanged
            | HostKeyRejected
            | HostKeyConfirmationRequired
            | HostKeyConfirmationExpired
            | CredentialMissing
            | CredentialAccessDenied
            | SshAuthentication
            | AgentUnavailable
            | PrivateKeyInvalid
            | ForwardRequestRejected,
        ) => RetryClass::UserAction,
        _ => RetryClass::Fatal,
    }
}

pub(super) fn retry_delay(index: usize, jitter: f64) -> Duration {
    let delays = [2.0, 5.0, 10.0, 30.0, 60.0];
    let seconds = delays[index.min(delays.len() - 1)];
    Duration::from_secs_f64((seconds * (1.0 + 0.2 * jitter.clamp(-1.0, 1.0))).min(60.0))
}

pub(super) fn jitter() -> f64 {
    let bytes = *uuid::Uuid::new_v4().as_bytes();
    f64::from(u16::from_be_bytes([bytes[0], bytes[1]])) / 32767.5 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_delays_are_bounded() {
        assert_eq!(
            (0..6)
                .map(|i| retry_delay(i, 0.0).as_secs())
                .collect::<Vec<_>>(),
            [2, 5, 10, 30, 60, 60]
        );
        assert_eq!(retry_delay(0, -1.0), Duration::from_millis(1600));
        assert_eq!(retry_delay(12, 1.0), Duration::from_secs(60));
    }

    #[test]
    fn retry_requires_transient_failure() {
        assert_eq!(
            classify_failure(FailureStage::SshConnect, ErrorCode::SshTimeout),
            RetryClass::Transient
        );
        assert_eq!(
            classify_failure(FailureStage::SshConnect, ErrorCode::SshConnection),
            RetryClass::Fatal
        );
        assert_eq!(
            classify_failure(FailureStage::Authenticate, ErrorCode::SshAuthentication),
            RetryClass::UserAction
        );
        assert_eq!(
            classify_failure(FailureStage::OpenForward, ErrorCode::ForwardRequestRejected),
            RetryClass::UserAction
        );
    }
}
