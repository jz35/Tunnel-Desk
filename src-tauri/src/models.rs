use std::{net::IpAddr, path::PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub type ServerId = Uuid;
pub type Revision = u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthMethod {
    Password,
    PrivateKey,
    Agent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProxyProtocol {
    Http,
    Socks5,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfig {
    pub loopback_host: String,
    pub port: u16,
    pub protocol: ProxyProtocol,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            loopback_host: "127.0.0.1".into(),
            port: 7892,
            protocol: ProxyProtocol::Http,
        }
    }
}

impl ProxyConfig {
    pub fn validate(mut self) -> AppResult<Self> {
        self.loopback_host = if self.loopback_host.eq_ignore_ascii_case("localhost") {
            "localhost".into()
        } else {
            self.loopback_host
                .parse::<IpAddr>()
                .ok()
                .filter(IpAddr::is_loopback)
                .ok_or_else(|| {
                    AppError::invalid_field("loopbackHost", "Expected localhost or a loopback IP")
                })?
                .to_string()
        };
        validate_port(u32::from(self.port), "proxyPort", 1)?;
        Ok(self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpHostConfig {
    pub host: String,
    pub ssh_port: u16,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key_path: Option<PathBuf>,
}

impl JumpHostConfig {
    pub fn validate(mut self) -> AppResult<Self> {
        self.host = normalize_host_field(&self.host, "jumpHost")?;
        validate_username(&self.username, "jumpUsername")?;
        validate_port(u32::from(self.ssh_port), "jumpSshPort", 1)?;
        if self.auth_method == AuthMethod::Password {
            return Err(AppError::invalid_field(
                "jumpAuthMethod",
                "Jump hosts only support private-key or ssh-agent authentication",
            ));
        }
        self.key_path = validate_key_path(self.auth_method, self.key_path, "jumpKeyPath")?;
        Ok(self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerDraft {
    pub name: String,
    pub host: String,
    pub ssh_port: u16,
    pub username: String,
    pub auth_method: AuthMethod,
    pub key_path: Option<PathBuf>,
    #[serde(default)]
    pub jump_host: Option<JumpHostConfig>,
    pub proxy: ProxyConfig,
    pub remote_port: u16,
    pub auto_reconnect: bool,
    #[serde(default)]
    pub sync_remote_env: bool,
    #[serde(default)]
    pub auto_setup_ssh_key: bool,
}

impl ServerDraft {
    pub fn validate(mut self) -> AppResult<Self> {
        self.name = self.name.trim().to_owned();
        if self.name.is_empty()
            || self.name.chars().count() > 80
            || self.name.chars().any(char::is_control)
        {
            return Err(AppError::invalid_field(
                "name",
                "Expected 1 to 80 printable characters",
            ));
        }
        self.host = normalize_host(&self.host)?;
        validate_username(&self.username, "username")?;
        self.key_path = validate_key_path(self.auth_method, self.key_path, "keyPath")?;
        validate_port(u32::from(self.ssh_port), "sshPort", 1)?;
        validate_port(u32::from(self.remote_port), "remotePort", 1024)?;
        self.jump_host = self.jump_host.map(JumpHostConfig::validate).transpose()?;
        self.proxy = self.proxy.validate()?;
        Ok(self)
    }
}

fn validate_username(username: &str, field: &'static str) -> AppResult<()> {
    if username.is_empty()
        || username.len() > 64
        || !username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        return Err(AppError::invalid_field(field, "Invalid SSH username"));
    }
    Ok(())
}

fn validate_key_path(
    auth_method: AuthMethod,
    mut key_path: Option<PathBuf>,
    field: &'static str,
) -> AppResult<Option<PathBuf>> {
    if auth_method == AuthMethod::PrivateKey
        && let Some(path) = &key_path
        && let Some(raw) = path.to_str()
        && let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\"))
        && let Some(dirs) = directories::BaseDirs::new()
    {
        let mut expanded = dirs.home_dir().to_path_buf();
        for segment in rest.split(['/', '\\']).filter(|s| !s.is_empty()) {
            expanded.push(segment);
        }
        key_path = Some(expanded);
    }
    match (auth_method, &key_path) {
        (AuthMethod::Password | AuthMethod::Agent, None) => Ok(None),
        (AuthMethod::PrivateKey, Some(path))
            if path.is_absolute()
                && path
                    .to_str()
                    .is_some_and(|s| !s.chars().any(char::is_control)) =>
        {
            Ok(key_path)
        }
        (AuthMethod::PrivateKey, _) => Err(AppError::invalid_field(
            field,
            "Private-key authentication requires an absolute UTF-8 path",
        )),
        _ => Err(AppError::invalid_field(
            field,
            "Only private-key authentication accepts a key path",
        )),
    }
}

pub fn validate_port(port: u32, field: &'static str, min: u16) -> AppResult<u16> {
    u16::try_from(port)
        .ok()
        .filter(|p| *p >= min)
        .ok_or_else(|| AppError::invalid_field(field, "Port outside allowed range"))
}

pub fn normalize_host(host: &str) -> AppResult<String> {
    normalize_host_field(host, "host")
}

pub fn normalize_host_field(host: &str, field: &'static str) -> AppResult<String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(ip.to_string());
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    if name.len() > 253
        || !name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err(AppError::invalid_field(
            field,
            "Expected a DNS name or IP address",
        ));
    }
    Ok(host.to_ascii_lowercase())
}

pub const DEFAULT_NO_PROXY: &str = "localhost,127.0.0.1,::1";

fn default_no_proxy() -> String {
    DEFAULT_NO_PROXY.into()
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub revision: Revision,
    pub close_to_tray: bool,
    pub default_proxy: ProxyConfig,
    pub diagnostic_url: String,
    #[serde(default = "default_no_proxy")]
    pub no_proxy: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            revision: 1,
            close_to_tray: true,
            default_proxy: ProxyConfig::default(),
            diagnostic_url: "https://example.com/".into(),
            no_proxy: default_no_proxy(),
        }
    }
}

pub fn normalize_no_proxy(input: &str) -> AppResult<String> {
    if input.len() > 512 || input.chars().any(char::is_control) {
        return Err(AppError::invalid_field(
            "noProxy",
            "NO_PROXY entries exceed length or contain control characters",
        ));
    }
    let mut entries = Vec::new();
    for raw in input.split(',') {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".:_/*-".contains(&b))
        {
            return Err(AppError::invalid_field(
                "noProxy",
                "NO_PROXY entries may only contain hostnames, IP/CIDR ranges, wildcards, and ports",
            ));
        }
        entries.push(trimmed);
    }
    if entries.is_empty() {
        Ok(DEFAULT_NO_PROXY.into())
    } else {
        Ok(entries.join(","))
    }
}

impl AppSettings {
    pub fn validate(mut self) -> AppResult<Self> {
        self.default_proxy = self.default_proxy.validate()?;
        let invalid = || {
            AppError::invalid_field(
                "diagnosticUrl",
                "Expected an HTTPS URL without credentials or a fragment",
            )
        };
        if self.diagnostic_url.len() > 2048
            || self
                .diagnostic_url
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
        {
            return Err(invalid());
        }
        let (_, rest) = self.diagnostic_url.split_once("://").ok_or_else(invalid)?;
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.is_empty() || authority.contains('@') {
            return Err(invalid());
        }
        let url = url::Url::parse(&self.diagnostic_url).map_err(|_| invalid())?;
        if url.scheme() != "https"
            || url.host().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid());
        }
        self.diagnostic_url = url.to_string();
        self.no_proxy = normalize_no_proxy(&self.no_proxy)?;
        Ok(self)
    }
}

pub struct SecretString(Zeroizing<String>);

impl SecretString {
    pub fn new(value: String) -> AppResult<Self> {
        let value = Zeroizing::new(value);
        if value.is_empty() || value.len() > 4096 {
            return Err(AppError::invalid_field(
                "secret",
                "Expected 1 to 4096 UTF-8 bytes",
            ));
        }
        Ok(Self(value))
    }

    pub fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Debug for SecretString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

#[derive(Debug)]
pub enum CredentialUpdate {
    Keep,
    Replace(SecretString),
    Forget,
}

#[derive(Debug)]
pub struct SaveServerInput {
    pub id: Option<ServerId>,
    pub expected_revision: Option<Revision>,
    pub draft: ServerDraft,
    pub credential_update: CredentialUpdate,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerView {
    pub id: ServerId,
    pub revision: Revision,
    #[serde(flatten)]
    pub draft: ServerDraft,
    pub has_saved_credential: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServerRecord {
    pub view: ServerView,
    pub credential_ref: Option<Uuid>,
}

impl ServerRecord {
    pub fn to_view(&self) -> ServerView {
        self.view.clone()
    }
}

pub fn identity_changed(old: &ServerDraft, new: &ServerDraft) -> bool {
    old.host != new.host
        || old.ssh_port != new.ssh_port
        || old.username != new.username
        || old.auth_method != new.auth_method
        || old.key_path != new.key_path
        || old.jump_host != new.jump_host
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationResult<T> {
    pub value: T,
    pub cleanup_pending: bool,
}
