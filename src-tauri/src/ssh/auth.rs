use std::{io::Read, path::Path, sync::Arc};

use anyhow::{Context, Result, bail, ensure};
use russh::{
    client,
    keys::{
        Algorithm, PrivateKey, PrivateKeyWithHashAlg,
        agent::{
            AgentIdentity,
            client::{AgentClient, AgentStream},
        },
        decode_secret_key,
    },
};
use zeroize::Zeroizing;

use super::handler::PinnedHandler;

const MAX_KEY_SIZE: u64 = 1024 * 1024;

pub enum Authentication {
    Password(Zeroizing<String>),
    PrivateKey(Box<PrivateKey>),
    Agent,
}

#[derive(Debug, thiserror::Error)]
#[error("The system SSH agent is unavailable or has no usable keys")]
pub(crate) struct AgentUnavailableError;

pub fn load_private_key(path: &Path, passphrase: Option<&str>) -> Result<Authentication> {
    read_private_key(path, passphrase).map_err(|error| error.into())
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum KeyReadError {
    #[error("The private key requires a passphrase")]
    PassphraseRequired,
    #[error("Cannot load private key. Check its path, format and passphrase.")]
    Invalid,
}

pub(crate) fn read_private_key(
    path: &Path,
    passphrase: Option<&str>,
) -> Result<Authentication, KeyReadError> {
    if !path
        .metadata()
        .map_err(|_| KeyReadError::Invalid)?
        .is_file()
    {
        return Err(KeyReadError::Invalid);
    }
    let mut text = Zeroizing::new(String::new());
    std::fs::File::open(path)
        .map_err(|_| KeyReadError::Invalid)?
        .take(MAX_KEY_SIZE + 1)
        .read_to_string(&mut text)
        .map_err(|_| KeyReadError::Invalid)?;
    if text.len() as u64 > MAX_KEY_SIZE {
        return Err(KeyReadError::Invalid);
    }
    let key = decode_secret_key(&text, passphrase).map_err(|error| {
        if passphrase.is_none() && matches!(error, russh::keys::Error::KeyIsEncrypted) {
            KeyReadError::PassphraseRequired
        } else {
            KeyReadError::Invalid
        }
    })?;
    Ok(Authentication::PrivateKey(Box::new(key)))
}

async fn connect_agent() -> Result<AgentClient<Box<dyn AgentStream + Send + Unpin>>> {
    #[cfg(unix)]
    {
        AgentClient::connect_env()
            .await
            .map(AgentClient::dynamic)
            .map_err(|_| AgentUnavailableError.into())
    }
    #[cfg(windows)]
    {
        if let Ok(client) = AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await {
            return Ok(client.dynamic());
        }
        AgentClient::connect_pageant()
            .await
            .map(AgentClient::dynamic)
            .map_err(|_| AgentUnavailableError.into())
    }
    #[cfg(not(any(unix, windows)))]
    {
        Err(AgentUnavailableError.into())
    }
}

pub(super) async fn authenticate(
    handle: &mut client::Handle<PinnedHandler>,
    username: &str,
    auth: Authentication,
) -> Result<()> {
    match auth {
        Authentication::Password(secret) => {
            let result = handle
                .authenticate_password(username, secret.as_str())
                .await
                .context("SSH authentication exchange failed")?;
            ensure!(
                result.success(),
                "SSH authentication did not complete. Check the credentials and enabled authentication methods."
            );
            Ok(())
        }
        Authentication::PrivateKey(key) => {
            let hash = if key.algorithm().is_rsa() {
                Some(
                    handle
                        .best_supported_rsa_hash()
                        .await?
                        .flatten()
                        .context("Server did not negotiate an RSA SHA-2 signature algorithm")?,
                )
            } else {
                ensure!(
                    key.algorithm() == Algorithm::Ed25519,
                    "P0 supports Ed25519 and RSA keys"
                );
                None
            };
            let result = handle
                .authenticate_publickey(username, PrivateKeyWithHashAlg::new(Arc::new(*key), hash))
                .await
                .context("SSH authentication exchange failed")?;
            ensure!(
                result.success(),
                "SSH authentication did not complete. Check the credentials and enabled authentication methods."
            );
            Ok(())
        }
        Authentication::Agent => {
            let mut agent = connect_agent().await?;
            let identities = agent
                .request_identities()
                .await
                .map_err(|_| AgentUnavailableError)?;
            let keys: Vec<_> = identities
                .into_iter()
                .filter_map(|identity| match identity {
                    AgentIdentity::PublicKey { key, .. } => Some(key),
                    AgentIdentity::Certificate { .. } => None,
                })
                .collect();
            if keys.is_empty() {
                return Err(AgentUnavailableError.into());
            }
            for key in keys {
                let hash = if key.algorithm().is_rsa() {
                    handle.best_supported_rsa_hash().await?.flatten()
                } else {
                    None
                };
                match handle
                    .authenticate_publickey_with(username, key, hash, &mut agent)
                    .await
                {
                    Ok(result) if result.success() => return Ok(()),
                    Ok(_) => continue,
                    Err(err) => {
                        if handle.is_closed() {
                            return Err(russh::Error::Disconnect.into());
                        }
                        return Err(anyhow::Error::new(err));
                    }
                }
            }
            bail!("No key in the system SSH agent was accepted by the server")
        }
    }
}
