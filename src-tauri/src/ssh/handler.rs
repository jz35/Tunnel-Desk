use std::{future::Future, pin::Pin, sync::Arc};

use russh::{
    Channel,
    client::{self, ChannelOpenHandle},
    keys::{HashAlg, PublicKeyOrCertificate},
};

use super::forwarding::Forwarding;
use crate::{error::AppResult, host_keys::HostKey};

pub(crate) type HostKeyVerifier =
    Box<dyn FnOnce(HostKey) -> Pin<Box<dyn Future<Output = AppResult<()>> + Send>> + Send>;

pub(super) enum Trust {
    Pinned(String),
    Verify(HostKeyVerifier),
    Verified(HostKey),
    Rejected,
}

pub(super) struct PinnedHandler {
    pub trust: Trust,
    pub forwarding: Arc<Forwarding>,
}

impl client::Handler for PinnedHandler {
    type Error = super::client::SshError;

    async fn check_server_key(
        &mut self,
        identity: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = identity else {
            return Ok(false);
        };
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        if let Trust::Pinned(expected) = &self.trust {
            return Ok(fingerprint == *expected);
        }
        let observed = HostKey {
            algorithm: key.algorithm().to_string(),
            bytes: key.to_bytes().map_err(russh::Error::from)?,
            fingerprint,
        };
        match std::mem::replace(&mut self.trust, Trust::Rejected) {
            Trust::Verify(verify) => {
                verify(observed.clone()).await?;
                self.trust = Trust::Verified(observed);
                Ok(true)
            }
            Trust::Verified(expected) if expected == observed => {
                self.trust = Trust::Verified(expected);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<client::Msg>,
        connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        if connected_address == "127.0.0.1" && self.forwarding.is_enabled_for(connected_port) {
            self.forwarding.spawn_bridge(channel, reply);
        }
        // Dropping an unanswered reply rejects the channel.
        Ok(())
    }
}
