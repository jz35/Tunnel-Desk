use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use russh::keys::{
    PrivateKey, decode_secret_key,
    ssh_key::{LineEnding, private::Ed25519Keypair},
};
use serde::Serialize;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult, ErrorCode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSshKey {
    pub private_key_path: PathBuf,
    pub public_key_path: PathBuf,
    pub public_key_line: String,
    pub created_new: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeySetupReport {
    pub key_path: String,
    pub created_new_key: bool,
    pub remote_key_added: bool,
    pub ssh_config_path: String,
    pub ssh_config_alias: String,
    pub ssh_config_updated: bool,
    pub switched_to_private_key: bool,
    pub remote_forward_conflict: bool,
}

pub fn default_ssh_dir() -> AppResult<PathBuf> {
    let dirs = directories::BaseDirs::new().ok_or_else(|| {
        AppError::new(
            ErrorCode::Storage,
            "Could not resolve user home directory for SSH keys",
        )
    })?;
    Ok(dirs.home_dir().join(".ssh"))
}

pub fn ensure_local_ed25519_key(ssh_dir: &Path) -> AppResult<LocalSshKey> {
    ensure_ssh_dir(ssh_dir)?;
    let default_priv = ssh_dir.join("id_ed25519");
    if default_priv.exists() {
        if let Some(reused) = try_reuse_existing_key(&default_priv)? {
            return Ok(reused);
        }
        let dedicated = ssh_dir.join("id_ed25519_tunneldesk");
        if dedicated.exists()
            && let Some(reused) = try_reuse_existing_key(&dedicated)?
        {
            return Ok(reused);
        }
        return generate_keypair_at(&dedicated);
    }
    generate_keypair_at(&default_priv)
}

fn ensure_ssh_dir(ssh_dir: &Path) -> AppResult<()> {
    fs::create_dir_all(ssh_dir).map_err(|_| {
        AppError::new(
            ErrorCode::Storage,
            "Could not create the local .ssh directory",
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(ssh_dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn try_reuse_existing_key(private_key_path: &Path) -> AppResult<Option<LocalSshKey>> {
    if !private_key_path
        .metadata()
        .map(|meta| meta.is_file())
        .unwrap_or(false)
    {
        return Ok(None);
    }
    let public_key_path = public_path_for(private_key_path);
    if public_key_path.exists()
        && let Ok(raw) = fs::read_to_string(&public_key_path)
        && let Some(line) = validate_public_key_line(&raw)
    {
        return Ok(Some(LocalSshKey {
            private_key_path: private_key_path.to_path_buf(),
            public_key_path,
            public_key_line: line,
            created_new: false,
        }));
    }

    let Ok(raw_priv) = fs::read_to_string(private_key_path) else {
        return Ok(None);
    };
    let secret_pem = Zeroizing::new(raw_priv);
    let Ok(key) = decode_secret_key(&secret_pem, None) else {
        return Ok(None);
    };
    let Ok(pub_openssh) = key.public_key().to_openssh() else {
        return Ok(None);
    };
    let line = format!("{pub_openssh} tunneldesk");
    let Some(validated) = validate_public_key_line(&line) else {
        return Ok(None);
    };
    write_file_mode(&public_key_path, format!("{validated}\n").as_bytes(), 0o644)?;
    Ok(Some(LocalSshKey {
        private_key_path: private_key_path.to_path_buf(),
        public_key_path,
        public_key_line: validated,
        created_new: false,
    }))
}

fn generate_keypair_at(private_key_path: &Path) -> AppResult<LocalSshKey> {
    let mut seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *seed).map_err(|_| {
        AppError::new(
            ErrorCode::Storage,
            "Could not collect entropy for SSH key generation",
        )
    })?;
    let key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
    let pem = key.to_openssh(LineEnding::LF).map_err(|_| {
        AppError::new(
            ErrorCode::Storage,
            "Could not encode generated SSH private key",
        )
    })?;
    let pub_openssh = key.public_key().to_openssh().map_err(|_| {
        AppError::new(
            ErrorCode::Storage,
            "Could not encode generated SSH public key",
        )
    })?;
    let public_key_line = format!("{pub_openssh} tunneldesk");
    let public_key_path = public_path_for(private_key_path);

    write_file_mode(private_key_path, pem.as_bytes(), 0o600)?;
    write_file_mode(
        &public_key_path,
        format!("{public_key_line}\n").as_bytes(),
        0o644,
    )?;

    Ok(LocalSshKey {
        private_key_path: private_key_path.to_path_buf(),
        public_key_path,
        public_key_line,
        created_new: true,
    })
}

fn public_path_for(private_key_path: &Path) -> PathBuf {
    let mut os = private_key_path.as_os_str().to_os_string();
    os.push(".pub");
    PathBuf::from(os)
}

fn validate_public_key_line(raw: &str) -> Option<String> {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))?;
    if line.chars().any(char::is_control) || line.contains('\'') {
        return None;
    }
    let mut parts = line.split_ascii_whitespace();
    let algo = parts.next()?;
    let data = parts.next()?;
    if !matches!(
        algo,
        "ssh-ed25519" | "ssh-rsa" | "ecdsa-sha2-nistp256" | "ecdsa-sha2-nistp384" | "ecdsa-sha2-nistp521"
    ) || data.is_empty()
    {
        return None;
    }
    Some(line.to_owned())
}

fn write_file_mode(path: &Path, bytes: &[u8], mode: u32) -> AppResult<()> {
    let mut file = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(mode)
                .open(path)
        }
        #[cfg(not(unix))]
        {
            let _ = mode;
            fs::File::create(path)
        }
    }
    .map_err(|_| {
        AppError::new(
            ErrorCode::Storage,
            "Could not write local SSH key file",
        )
    })?;
    file.write_all(bytes).map_err(|_| {
        AppError::new(
            ErrorCode::Storage,
            "Could not write local SSH key file",
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssh::read_private_key;
    use tempfile::tempdir;

    #[test]
    fn generates_and_reuses_ed25519_keypair() {
        let dir = tempdir().unwrap();
        let ssh_dir = dir.path().join(".ssh");

        let first = ensure_local_ed25519_key(&ssh_dir).unwrap();
        assert!(first.created_new);
        assert_eq!(first.private_key_path, ssh_dir.join("id_ed25519"));
        assert_eq!(first.public_key_path, ssh_dir.join("id_ed25519.pub"));
        assert!(first.public_key_line.starts_with("ssh-ed25519 "));
        assert!(read_private_key(&first.private_key_path, None).is_ok());

        let second = ensure_local_ed25519_key(&ssh_dir).unwrap();
        assert!(!second.created_new);
        assert_eq!(second.private_key_path, first.private_key_path);
        assert_eq!(second.public_key_line, first.public_key_line);
    }

    #[test]
    fn derives_missing_pub_file_without_overwriting_private_key() {
        let dir = tempdir().unwrap();
        let ssh_dir = dir.path().join(".ssh");
        let generated = ensure_local_ed25519_key(&ssh_dir).unwrap();
        let original_priv = fs::read_to_string(&generated.private_key_path).unwrap();
        fs::remove_file(&generated.public_key_path).unwrap();

        let reused = ensure_local_ed25519_key(&ssh_dir).unwrap();
        assert!(!reused.created_new);
        assert_eq!(
            fs::read_to_string(&reused.private_key_path).unwrap(),
            original_priv
        );
        assert!(reused.public_key_path.exists());
        assert!(reused.public_key_line.starts_with("ssh-ed25519 "));
    }

    #[test]
    fn falls_back_to_dedicated_key_when_existing_default_key_is_encrypted_without_pub() {
        let dir = tempdir().unwrap();
        let ssh_dir = dir.path().join(".ssh");
        fs::create_dir_all(&ssh_dir).unwrap();

        let encrypted_key = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAACmFlczI1Ni1jdHIAAAAGYmNyeXB0AAAAGAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAA==\n-----END OPENSSH PRIVATE KEY-----\n";
        let default_priv = ssh_dir.join("id_ed25519");
        fs::write(&default_priv, encrypted_key.as_bytes()).unwrap();

        let result = ensure_local_ed25519_key(&ssh_dir).unwrap();
        assert!(result.created_new);
        assert_eq!(
            result.private_key_path,
            ssh_dir.join("id_ed25519_tunneldesk")
        );
        assert_eq!(fs::read_to_string(&default_priv).unwrap(), encrypted_key);
        assert!(read_private_key(&result.private_key_path, None).is_ok());
    }
}
