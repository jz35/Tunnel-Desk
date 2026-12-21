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
    pub known_hosts_updated: bool,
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

const MAX_KNOWN_HOSTS_SIZE: u64 = 16 * 1024 * 1024;

pub fn format_known_host_pattern(host: &str, port: u16) -> String {
    if port == 22 {
        host.to_owned()
    } else {
        format!("[{host}]:{port}")
    }
}

pub fn upsert_known_host(
    known_hosts_path: &Path,
    host: &str,
    port: u16,
    algorithm: &str,
    public_key_bytes: &[u8],
) -> AppResult<bool> {
    if host.is_empty()
        || host.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, ',' | '[' | ']'))
        || algorithm.is_empty()
        || algorithm.chars().any(|c| c.is_control() || c.is_whitespace())
        || public_key_bytes.is_empty()
    {
        return Err(AppError::new(
            ErrorCode::Validation,
            "Invalid host key entry for known_hosts",
        ));
    }

    if let Some(parent) = known_hosts_path.parent() {
        ensure_ssh_dir(parent)?;
    }

    let existing = if known_hosts_path.exists() {
        let meta = fs::metadata(known_hosts_path).map_err(|_| {
            AppError::new(
                ErrorCode::Storage,
                "Could not read local SSH known_hosts file",
            )
        })?;
        if meta.len() > MAX_KNOWN_HOSTS_SIZE {
            return Err(AppError::new(
                ErrorCode::Storage,
                "Local SSH known_hosts file is too large to update safely",
            ));
        }
        fs::read_to_string(known_hosts_path).map_err(|_| {
            AppError::new(
                ErrorCode::Storage,
                "Could not read local SSH known_hosts file",
            )
        })?
    } else {
        String::new()
    };

    let line_ending = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let host_pattern = format_known_host_pattern(host, port);
    let b64_key = encode_base64(public_key_bytes);
    let entry = format!("{host_pattern} {algorithm} {b64_key}");

    let mut out_lines: Vec<String> = Vec::new();
    let mut matched_exact = false;
    let mut replaced = false;
    let mut changed = false;

    for raw_line in existing.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('@') {
            out_lines.push(raw_line.to_owned());
            continue;
        }
        let parts: Vec<&str> = trimmed.split_ascii_whitespace().collect();
        if parts.len() >= 3 && !parts[0].starts_with('|') && parts[1] == algorithm {
            let hosts: Vec<&str> = parts[0].split(',').collect();
            if hosts.iter().any(|h| *h == host_pattern) {
                if parts[2] == b64_key && !matched_exact && !replaced {
                    matched_exact = true;
                    out_lines.push(raw_line.to_owned());
                } else if hosts.len() == 1 {
                    changed = true;
                    if !matched_exact && !replaced {
                        replaced = true;
                        out_lines.push(entry.clone());
                    }
                } else {
                    changed = true;
                    let remaining: Vec<&str> = hosts
                        .into_iter()
                        .filter(|h| *h != host_pattern)
                        .collect();
                    if !remaining.is_empty() {
                        out_lines.push(format!("{} {}", remaining.join(","), parts[1..].join(" ")));
                    }
                }
                continue;
            }
        }
        out_lines.push(raw_line.to_owned());
    }

    if !matched_exact && !replaced {
        out_lines.push(entry);
        changed = true;
    }

    if !changed {
        return Ok(false);
    }

    let mut rendered = out_lines.join(line_ending);
    rendered.push_str(line_ending);
    write_file_mode(known_hosts_path, rendered.as_bytes(), 0o644)?;
    Ok(true)
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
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

    #[test]
    fn encodes_base64_matches_rfc4648_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foob"), "Zm9vYg==");
        assert_eq!(encode_base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn upsert_known_host_creates_deduplicates_and_updates_rotated_keys() {
        let dir = tempdir().unwrap();
        let kh = dir.path().join(".ssh").join("known_hosts");

        assert!(upsert_known_host(&kh, "10.1.3.100", 25766, "ssh-ed25519", b"key-v1").unwrap());
        assert!(upsert_known_host(&kh, "example.com", 22, "ssh-ed25519", b"key-22").unwrap());

        let content = fs::read_to_string(&kh).unwrap();
        assert!(content.contains("[10.1.3.100]:25766 ssh-ed25519 a2V5LXYx"));
        assert!(content.contains("example.com ssh-ed25519 a2V5LTIy"));

        // Second call with the same key is a no-op
        assert!(!upsert_known_host(&kh, "10.1.3.100", 25766, "ssh-ed25519", b"key-v1").unwrap());

        // Rotated key replaces the old line cleanly
        assert!(upsert_known_host(&kh, "10.1.3.100", 25766, "ssh-ed25519", b"key-v2").unwrap());
        let updated = fs::read_to_string(&kh).unwrap();
        assert!(!updated.contains("a2V5LXYx"));
        assert!(updated.contains("[10.1.3.100]:25766 ssh-ed25519 a2V5LXYy"));
        assert!(updated.contains("example.com ssh-ed25519 a2V5LTIy"));
    }

    #[test]
    fn upsert_known_host_preserves_sibling_hosts_on_comma_separated_line() {
        let dir = tempdir().unwrap();
        let kh = dir.path().join("known_hosts");
        fs::write(&kh, "other.host,[10.1.3.100]:25766 ssh-ed25519 b2xk\n").unwrap();

        assert!(upsert_known_host(&kh, "10.1.3.100", 25766, "ssh-ed25519", b"new").unwrap());
        let updated = fs::read_to_string(&kh).unwrap();
        assert!(updated.contains("other.host ssh-ed25519 b2xk"));
        assert!(updated.contains("[10.1.3.100]:25766 ssh-ed25519 bmV3"));
    }
}
