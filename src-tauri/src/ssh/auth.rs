use std::{io::Read, path::Path, sync::Arc};

use anyhow::{Context, Result, ensure};
use russh::{
    client,
    keys::{Algorithm, PrivateKey, PrivateKeyWithHashAlg, decode_secret_key},
};
use zeroize::Zeroizing;

use super::handler::PinnedHandler;

const MAX_KEY_SIZE: u64 = 1024 * 1024;

pub enum Authentication {
    Password(Zeroizing<String>),
    PrivateKey(Box<PrivateKey>),
}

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

pub(super) async fn authenticate(
    handle: &mut client::Handle<PinnedHandler>,
    username: &str,
    auth: Authentication,
) -> Result<()> {
    let result = match auth {
        Authentication::Password(secret) => {
            handle
                .authenticate_password(username, secret.as_str())
                .await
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
            handle
                .authenticate_publickey(username, PrivateKeyWithHashAlg::new(Arc::new(*key), hash))
                .await
        }
    }
    .context("SSH authentication exchange failed")?;
    ensure!(
        result.success(),
        "SSH authentication did not complete. Check the credentials and enabled authentication methods."
    );
    Ok(())
}
