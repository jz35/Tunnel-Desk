use std::sync::Arc;

use russh::{
    Channel,
    client::{self, ChannelOpenHandle},
    keys::{HashAlg, PublicKeyOrCertificate},
};

use super::forwarding::Forwarding;

pub(super) struct PinnedHandler {
    pub fingerprint: String,
    pub forwarding: Arc<Forwarding>,
}

impl client::Handler for PinnedHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        identity: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = identity else {
            return Ok(false);
        };
        Ok(key.fingerprint(HashAlg::Sha256).to_string() == self.fingerprint)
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
