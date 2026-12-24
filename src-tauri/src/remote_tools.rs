use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult, ErrorCode},
    host_keys::HostKeyContext,
    models::ServerId,
    ssh::shell_quote,
};

pub type ToolInstallRunId = Uuid;

const INSPECT_BEGIN: &str = "TUNNELDESK_TOOLS_BEGIN";
const INSPECT_END: &str = "TUNNELDESK_TOOLS_END";
const NODE_LTS_VERSION: &str = "v22.14.0";
const MAX_HISTORY: usize = 32;
const MAX_LOG_LINES: usize = 300;
const MAX_LOG_LINE_CHARS: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolId {
    Git,
    Tmux,
    Node,
    Codex,
    Uv,
    Miniconda,
}

impl ToolId {
    pub const ALL: [ToolId; 6] = [
        ToolId::Git,
        ToolId::Tmux,
        ToolId::Node,
        ToolId::Codex,
        ToolId::Uv,
        ToolId::Miniconda,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Git => "git",
            Self::Tmux => "tmux",
            Self::Node => "node",
            Self::Codex => "codex",
            Self::Uv => "uv",
            Self::Miniconda => "miniconda",
        }
    }

    pub const fn category(self) -> ToolCategory {
        match self {
            Self::Git | Self::Tmux => ToolCategory::Essentials,
            Self::Node | Self::Codex => ToolCategory::Ai,
            Self::Uv | Self::Miniconda => ToolCategory::Ml,
        }
    }

    pub const fn requires(self) -> &'static [ToolId] {
        match self {
            Self::Codex => &[ToolId::Node],
            _ => &[],
        }
    }

    pub const fn requires_privilege(self) -> bool {
        matches!(self, Self::Git | Self::Tmux)
    }

    pub const fn touches_shell_rc(self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolCategory {
    Essentials,
    Ai,
    Ml,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PackageManager {
    Apt,
    Dnf,
    Yum,
    Apk,
    Brew,
    Unknown,
}

impl PackageManager {
    fn from_token(raw: &str) -> Self {
        match raw.trim() {
            "apt" => Self::Apt,
            "dnf" => Self::Dnf,
            "yum" => Self::Yum,
            "apk" => Self::Apk,
            "brew" => Self::Brew,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSystemInfo {
    pub os: String,
    pub arch: String,
    pub package_manager: PackageManager,
    pub is_root: bool,
    pub has_passwordless_sudo: bool,
    pub shell: String,
}

impl RemoteSystemInfo {
    pub fn can_use_privilege(&self) -> bool {
        self.is_root || self.has_passwordless_sudo
    }

    fn normalized_arch(&self) -> Option<(&'static str, &'static str)> {
        match self.arch.trim().to_ascii_lowercase().as_str() {
            "x86_64" | "amd64" => Some(("x64", "x86_64")),
            "aarch64" | "arm64" => Some(("arm64", "aarch64")),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub id: ToolId,
    pub category: ToolCategory,
    pub installed: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub requires: Vec<ToolId>,
    pub requires_privilege: bool,
    pub touches_shell_rc: bool,
    pub can_install: bool,
    pub blocked_reason: Option<String>,
    pub preview_command: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteToolsInspection {
    pub system: RemoteSystemInfo,
    pub proxy_url: String,
    pub tools: Vec<ToolStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolInstallPhase {
    Queued,
    Running,
    Finished,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolStepState {
    Pending,
    Running,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInstallStep {
    pub id: ToolId,
    pub state: ToolStepState,
    pub exit_code: Option<u32>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInstallSnapshot {
    pub run_id: ToolInstallRunId,
    pub server_id: ServerId,
    pub operation_id: Uuid,
    pub attempt_id: u32,
    pub phase: ToolInstallPhase,
    pub current_tool: Option<ToolId>,
    pub steps: Vec<ToolInstallStep>,
    pub logs: Vec<String>,
    pub error: Option<String>,
}

pub fn build_inspect_script() -> String {
    format!(
        r#"PATH="/usr/local/bin:/usr/bin:/bin:$HOME/.local/bin:$HOME/miniconda3/bin:$HOME/.npm-global/bin:$PATH"
export PATH
echo "{INSPECT_BEGIN}"
OS=$(uname -s 2>/dev/null | tr '[:upper:]' '[:lower:]' || echo unknown)
ARCH=$(uname -m 2>/dev/null || echo unknown)
UID_NUM=$(id -u 2>/dev/null || echo 1)
IS_ROOT=0
[ "$UID_NUM" = "0" ] && IS_ROOT=1
HAS_SUDO=0
if [ "$IS_ROOT" = "0" ] && command -v sudo >/dev/null 2>&1; then
  if sudo -n true >/dev/null 2>&1; then HAS_SUDO=1; fi
fi
PKG=unknown
if command -v apt-get >/dev/null 2>&1; then PKG=apt
elif command -v dnf >/dev/null 2>&1; then PKG=dnf
elif command -v yum >/dev/null 2>&1; then PKG=yum
elif command -v apk >/dev/null 2>&1; then PKG=apk
elif command -v brew >/dev/null 2>&1; then PKG=brew
fi
echo "SYS|os=$OS|arch=$ARCH|root=$IS_ROOT|sudo=$HAS_SUDO|pkg=$PKG|shell=${{SHELL:-unknown}}"

td_probe() {{
  _id="$1"
  _bin="$2"
  _flag="$3"
  _path=$(command -v "$_bin" 2>/dev/null || true)
  if [ -z "$_path" ] && [ -x "$HOME/miniconda3/bin/$_bin" ]; then
    _path="$HOME/miniconda3/bin/$_bin"
  fi
  if [ -n "$_path" ]; then
    _ver=$("$_path" "$_flag" 2>&1 | head -n 1 | tr '\r\t|' '   ' || true)
    echo "TOOL|$_id|1|$_path|$_ver"
  else
    echo "TOOL|$_id|0||"
  fi
}}

td_probe git git --version
td_probe tmux tmux -V
td_probe node node -v
td_probe codex codex --version
td_probe uv uv --version
td_probe miniconda conda --version
echo "{INSPECT_END}""#
    )
}

fn clean_option(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn check_blocked_reason(id: ToolId, system: &RemoteSystemInfo) -> Option<&'static str> {
    let os = system.os.as_str();
    let is_linux = os == "linux";
    let is_macos = os == "darwin";
    let has_arch = system.normalized_arch().is_some();
    match id {
        ToolId::Git | ToolId::Tmux => {
            if system.package_manager == PackageManager::Unknown {
                return Some("noPackageManager");
            }
            if system.package_manager != PackageManager::Brew && !system.can_use_privilege() {
                return Some("needsPrivilege");
            }
            None
        }
        ToolId::Node => {
            if is_linux && has_arch {
                None
            } else if is_macos && system.package_manager == PackageManager::Brew {
                None
            } else {
                Some("unsupportedPlatform")
            }
        }
        ToolId::Codex => None,
        ToolId::Uv => {
            if is_linux || is_macos {
                None
            } else {
                Some("unsupportedPlatform")
            }
        }
        ToolId::Miniconda => {
            if (is_linux || is_macos) && has_arch {
                None
            } else {
                Some("unsupportedPlatform")
            }
        }
    }
}

fn preview_command(id: ToolId, system: &RemoteSystemInfo) -> String {
    let sudo = if system.is_root { "" } else { "sudo -E " };
    match id {
        ToolId::Git | ToolId::Tmux => {
            let pkg_name = id.as_str();
            match system.package_manager {
                PackageManager::Apt => format!("{sudo}apt-get update && {sudo}apt-get install -y {pkg_name}"),
                PackageManager::Dnf => format!("{sudo}dnf install -y {pkg_name}"),
                PackageManager::Yum => format!("{sudo}yum install -y {pkg_name}"),
                PackageManager::Apk => format!("{sudo}apk add --no-cache {pkg_name}"),
                PackageManager::Brew => format!("brew install {pkg_name}"),
                PackageManager::Unknown => format!("# install {pkg_name}"),
            }
        }
        ToolId::Node => {
            if system.os == "darwin" && system.package_manager == PackageManager::Brew {
                "brew install node@22".to_owned()
            } else {
                let node_arch = system.normalized_arch().map(|(n, _)| n).unwrap_or("x64");
                let dest = if system.can_use_privilege() {
                    "/usr/local/lib/nodejs"
                } else {
                    "$HOME/.local/lib/nodejs"
                };
                format!("Download Node.js {NODE_LTS_VERSION} (linux-{node_arch}) -> {dest} & symlink node/npm/npx")
            }
        }
        ToolId::Codex => {
            if system.can_use_privilege() {
                format!("{sudo}npm install -g @openai/codex && symlink to /usr/local/bin/codex")
            } else {
                "npm install -g --prefix \"$HOME/.local\" @openai/codex".to_owned()
            }
        }
        ToolId::Uv => {
            if system.can_use_privilege() {
                "curl -fsSL https://astral.sh/uv/install.sh | sh && symlink to /usr/local/bin/uv".to_owned()
            } else {
                "curl -fsSL https://astral.sh/uv/install.sh | sh".to_owned()
            }
        }
        ToolId::Miniconda => {
            let os_part = if system.os == "darwin" { "MacOSX" } else { "Linux" };
            let arch_part = system
                .normalized_arch()
                .map(|(_, c)| {
                    if os_part == "MacOSX" && c == "aarch64" {
                        "arm64"
                    } else {
                        c
                    }
                })
                .unwrap_or("x86_64");
            format!("Miniconda3-latest-{os_part}-{arch_part}.sh -b -u -p \"$HOME/miniconda3\"")
        }
    }
}

pub fn parse_inspect_output(stdout: &str, proxy_url: &str) -> RemoteToolsInspection {
    let mut system = RemoteSystemInfo {
        os: "unknown".to_owned(),
        arch: "unknown".to_owned(),
        package_manager: PackageManager::Unknown,
        is_root: false,
        has_passwordless_sudo: false,
        shell: "unknown".to_owned(),
    };
    let mut parsed_tools: HashMap<&str, (bool, Option<String>, Option<String>)> = HashMap::new();

    let mut inside = false;
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line == INSPECT_BEGIN {
            inside = true;
            continue;
        }
        if line == INSPECT_END {
            break;
        }
        if !inside {
            continue;
        }
        if let Some(rest) = line.strip_prefix("SYS|") {
            for kv in rest.split('|') {
                if let Some((k, v)) = kv.split_once('=') {
                    match k {
                        "os" => system.os = v.trim().to_ascii_lowercase(),
                        "arch" => system.arch = v.trim().to_owned(),
                        "root" => system.is_root = v.trim() == "1",
                        "sudo" => system.has_passwordless_sudo = v.trim() == "1",
                        "pkg" => system.package_manager = PackageManager::from_token(v),
                        "shell" => system.shell = v.trim().to_owned(),
                        _ => {}
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("TOOL|") {
            let mut parts = rest.splitn(4, '|');
            if let (Some(id), Some(flag), Some(path), Some(ver)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            {
                let installed = flag.trim() == "1";
                parsed_tools.insert(id.trim(), (installed, clean_option(path), clean_option(ver)));
            }
        }
    }

    let node_installed = parsed_tools
        .get("node")
        .is_some_and(|(installed, _, _)| *installed);
    let node_blocked = check_blocked_reason(ToolId::Node, &system);

    let tools = ToolId::ALL
        .into_iter()
        .map(|id| {
            let (installed, path, version) = parsed_tools
                .remove(id.as_str())
                .unwrap_or((false, None, None));
            let blocked_reason = if id == ToolId::Codex && !node_installed && node_blocked.is_some()
            {
                node_blocked.map(str::to_owned)
            } else {
                check_blocked_reason(id, &system).map(str::to_owned)
            };
            let can_install = blocked_reason.is_none();
            ToolStatus {
                id,
                category: id.category(),
                installed,
                version,
                path,
                requires: id.requires().to_vec(),
                requires_privilege: id.requires_privilege(),
                touches_shell_rc: id.touches_shell_rc(),
                can_install,
                blocked_reason,
                preview_command: preview_command(id, &system),
            }
        })
        .collect();

    RemoteToolsInspection {
        system,
        proxy_url: proxy_url.to_owned(),
        tools,
    }
}

pub fn resolve_install_order(selected: &[ToolId], inspection: &RemoteToolsInspection) -> Vec<ToolId> {
    let installed_map: HashMap<ToolId, bool> = inspection
        .tools
        .iter()
        .map(|tool| (tool.id, tool.installed))
        .collect();
    let mut wanted = HashSet::new();
    for &id in selected {
        wanted.insert(id);
        for &dep in id.requires() {
            if !installed_map.get(&dep).copied().unwrap_or(false) {
                wanted.insert(dep);
            }
        }
    }
    ToolId::ALL
        .into_iter()
        .filter(|id| wanted.contains(id))
        .collect()
}

pub fn build_install_script(
    id: ToolId,
    system: &RemoteSystemInfo,
    proxy_url: &str,
) -> AppResult<String> {
    if check_blocked_reason(id, system).is_some() {
        return Err(AppError::new(
            ErrorCode::Validation,
            "This tool cannot be installed automatically on the remote system",
        ));
    }
    let quoted_proxy = shell_quote(proxy_url).ok_or_else(|| {
        AppError::new(ErrorCode::Validation, "Invalid proxy URL for remote install")
    })?;
    let priv_prefix = if system.is_root {
        ""
    } else if system.has_passwordless_sudo {
        "sudo -E "
    } else {
        ""
    };
    let can_priv = system.can_use_privilege();

    let header = format!(
        r#"set -eu
export PATH="/usr/local/bin:/usr/bin:/bin:$HOME/.local/bin:$HOME/miniconda3/bin:$HOME/.npm-global/bin:$PATH"
export http_proxy={quoted_proxy}
export https_proxy={quoted_proxy}
export HTTP_PROXY={quoted_proxy}
export HTTPS_PROXY={quoted_proxy}
export no_proxy='localhost,127.0.0.1,::1'
export NO_PROXY='localhost,127.0.0.1,::1'
export DEBIAN_FRONTEND=noninteractive

td_fetch() {{
  _url="$1"
  _out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 2 --connect-timeout 20 "$_url" -o "$_out"
  elif command -v wget >/dev/null 2>&1; then
    wget -q --timeout=20 "$_url" -O "$_out"
  elif command -v python3 >/dev/null 2>&1; then
    python3 -c 'import sys, urllib.request; urllib.request.urlretrieve(sys.argv[1], sys.argv[2])' "$_url" "$_out"
  else
    echo "ERROR: curl, wget, or python3 is required to download packages" >&2
    return 1
  fi
}}
"#
    );

    let body = match id {
        ToolId::Git | ToolId::Tmux => {
            let pkg = id.as_str();
            match system.package_manager {
                PackageManager::Apt => format!(
                    r#"echo "==> Installing {pkg} via apt-get"
{priv_prefix}apt-get -o Acquire::http::Proxy={quoted_proxy} -o Acquire::https::Proxy={quoted_proxy} update -y
{priv_prefix}apt-get -o Acquire::http::Proxy={quoted_proxy} -o Acquire::https::Proxy={quoted_proxy} install -y {pkg}
{pkg} --version 2>/dev/null || {pkg} -V
"#
                ),
                PackageManager::Dnf => format!(
                    r#"echo "==> Installing {pkg} via dnf"
{priv_prefix}dnf install -y {pkg}
{pkg} --version 2>/dev/null || {pkg} -V
"#
                ),
                PackageManager::Yum => format!(
                    r#"echo "==> Installing {pkg} via yum"
{priv_prefix}yum install -y {pkg}
{pkg} --version 2>/dev/null || {pkg} -V
"#
                ),
                PackageManager::Apk => format!(
                    r#"echo "==> Installing {pkg} via apk"
{priv_prefix}apk add --no-cache {pkg}
{pkg} --version 2>/dev/null || {pkg} -V
"#
                ),
                PackageManager::Brew => format!(
                    r#"echo "==> Installing {pkg} via brew"
brew install {pkg}
{pkg} --version 2>/dev/null || {pkg} -V
"#
                ),
                PackageManager::Unknown => {
                    return Err(AppError::new(
                        ErrorCode::Validation,
                        "No supported package manager found on the remote system",
                    ));
                }
            }
        }
        ToolId::Node => {
            if system.os == "darwin" && system.package_manager == PackageManager::Brew {
                r#"echo "==> Installing Node.js LTS via brew"
brew install node@22 || brew upgrade node@22
brew link --overwrite --force node@22 || true
node -v && npm -v
"#
                .to_owned()
            } else {
                let (node_arch, _) = system.normalized_arch().ok_or_else(|| {
                    AppError::new(ErrorCode::Validation, "Unsupported remote CPU architecture")
                })?;
                let lib_dir = if can_priv {
                    "/usr/local/lib/nodejs"
                } else {
                    "$HOME/.local/lib/nodejs"
                };
                let bin_dir = if can_priv {
                    "/usr/local/bin"
                } else {
                    "$HOME/.local/bin"
                };
                let fs_priv = if can_priv { priv_prefix } else { "" };
                let folder = format!("node-{NODE_LTS_VERSION}-linux-{node_arch}");
                let url = format!("https://nodejs.org/dist/{NODE_LTS_VERSION}/{folder}.tar.gz");
                format!(
                    r#"echo "==> Downloading Node.js {NODE_LTS_VERSION} (linux-{node_arch})"
_tmp="/tmp/tunneldesk-node.tar.gz"
td_fetch '{url}' "$_tmp"
{fs_priv}mkdir -p "{lib_dir}" "{bin_dir}"
{fs_priv}rm -rf "{lib_dir}/{folder}"
{fs_priv}tar -xzf "$_tmp" -C "{lib_dir}"
rm -f "$_tmp"
{fs_priv}ln -sf "{lib_dir}/{folder}/bin/node" "{bin_dir}/node"
{fs_priv}ln -sf "{lib_dir}/{folder}/bin/npm" "{bin_dir}/npm"
{fs_priv}ln -sf "{lib_dir}/{folder}/bin/npx" "{bin_dir}/npx"
echo "==> Installed Node.js"
"{bin_dir}/node" -v
"{bin_dir}/npm" -v
"#
                )
            }
        }
        ToolId::Codex => {
            if can_priv {
                format!(
                    r#"echo "==> Installing @openai/codex globally"
{priv_prefix}env PATH="$PATH" http_proxy={quoted_proxy} https_proxy={quoted_proxy} HTTP_PROXY={quoted_proxy} HTTPS_PROXY={quoted_proxy} npm install -g @openai/codex
_codex=$(command -v codex || true)
if [ -n "$_codex" ] && [ "$_codex" != "/usr/local/bin/codex" ]; then
  {priv_prefix}mkdir -p /usr/local/bin
  {priv_prefix}ln -sf "$_codex" /usr/local/bin/codex
fi
codex --version
"#
                )
            } else {
                r#"echo "==> Installing @openai/codex into $HOME/.local"
mkdir -p "$HOME/.local/bin"
npm install -g --prefix "$HOME/.local" @openai/codex
"$HOME/.local/bin/codex" --version
"#
                .to_owned()
            }
        }
        ToolId::Uv => {
            let link_step = if can_priv {
                format!(
                    r#"if [ -x "$HOME/.local/bin/uv" ]; then
  {priv_prefix}mkdir -p /usr/local/bin
  {priv_prefix}ln -sf "$HOME/.local/bin/uv" /usr/local/bin/uv
fi
if [ -x "$HOME/.local/bin/uvx" ]; then
  {priv_prefix}ln -sf "$HOME/.local/bin/uvx" /usr/local/bin/uvx
fi
"#
                )
            } else {
                String::new()
            };
            format!(
                r#"echo "==> Installing uv"
_tmp="/tmp/tunneldesk-uv-install.sh"
td_fetch 'https://astral.sh/uv/install.sh' "$_tmp"
sh "$_tmp"
rm -f "$_tmp"
{link_step}uv --version
"#
            )
        }
        ToolId::Miniconda => {
            let (_, conda_arch) = system.normalized_arch().ok_or_else(|| {
                AppError::new(ErrorCode::Validation, "Unsupported remote CPU architecture")
            })?;
            let os_part = if system.os == "darwin" {
                "MacOSX"
            } else {
                "Linux"
            };
            let arch_part = if os_part == "MacOSX" && conda_arch == "aarch64" {
                "arm64"
            } else {
                conda_arch
            };
            let url = format!(
                "https://repo.anaconda.com/miniconda/Miniconda3-latest-{os_part}-{arch_part}.sh"
            );
            let link_step = if can_priv {
                format!(
                    r#"{priv_prefix}mkdir -p /usr/local/bin
{priv_prefix}ln -sf "$HOME/miniconda3/bin/conda" /usr/local/bin/conda
"#
                )
            } else {
                String::new()
            };
            format!(
                r#"echo "==> Downloading Miniconda ({os_part}-{arch_part})"
_tmp="/tmp/tunneldesk-miniconda.sh"
td_fetch '{url}' "$_tmp"
sh "$_tmp" -b -u -p "$HOME/miniconda3"
rm -f "$_tmp"
{link_step}"$HOME/miniconda3/bin/conda" --version
"#
            )
        }
    };

    Ok(format!("{header}{body}"))
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

fn truncate_line(line: String) -> String {
    if line.chars().count() <= MAX_LOG_LINE_CHARS {
        return line;
    }
    let mut out: String = line.chars().take(MAX_LOG_LINE_CHARS).collect();
    out.push('…');
    out
}

struct RunEntry {
    snapshot: ToolInstallSnapshot,
    stop: CancellationToken,
}

struct State {
    runs: HashMap<ToolInstallRunId, RunEntry>,
    order: VecDeque<ToolInstallRunId>,
}

pub(crate) struct ToolInstallManager {
    state: Mutex<State>,
    events: broadcast::Sender<ToolInstallSnapshot>,
}

impl Default for ToolInstallManager {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                runs: HashMap::new(),
                order: VecDeque::new(),
            }),
            events: broadcast::channel(256).0,
        }
    }
}

impl ToolInstallManager {
    pub fn subscribe(&self) -> broadcast::Receiver<ToolInstallSnapshot> {
        self.events.subscribe()
    }

    pub fn start(
        &self,
        context: HostKeyContext,
        tools: Vec<ToolId>,
    ) -> AppResult<(ToolInstallRunId, CancellationToken)> {
        let mut state = self.state.lock().unwrap();
        let busy = state.runs.values().any(|entry| {
            entry.snapshot.server_id == context.server_id
                && matches!(
                    entry.snapshot.phase,
                    ToolInstallPhase::Queued | ToolInstallPhase::Running
                )
        });
        if busy {
            return Err(AppError::new(
                ErrorCode::ToolInstallBusy,
                "A tool installation is already running for this server",
            ));
        }

        let run_id = Uuid::new_v4();
        let stop = CancellationToken::new();
        let steps = tools
            .into_iter()
            .map(|id| ToolInstallStep {
                id,
                state: ToolStepState::Pending,
                exit_code: None,
                error: None,
            })
            .collect();
        let snapshot = ToolInstallSnapshot {
            run_id,
            server_id: context.server_id,
            operation_id: context.operation_id,
            attempt_id: context.attempt_id,
            phase: ToolInstallPhase::Running,
            current_tool: None,
            steps,
            logs: Vec::new(),
            error: None,
        };
        state.runs.insert(
            run_id,
            RunEntry {
                snapshot: snapshot.clone(),
                stop: stop.clone(),
            },
        );
        state.order.push_back(run_id);
        while state.order.len() > MAX_HISTORY {
            if let Some(oldest) = state.order.front().copied() {
                let removable = state.runs.get(&oldest).is_some_and(|e| {
                    matches!(
                        e.snapshot.phase,
                        ToolInstallPhase::Finished | ToolInstallPhase::Cancelled
                    )
                });
                if removable {
                    state.order.pop_front();
                    state.runs.remove(&oldest);
                } else {
                    break;
                }
            }
        }
        let _ = self.events.send(snapshot);
        Ok((run_id, stop))
    }

    pub fn snapshot(&self, run_id: ToolInstallRunId) -> AppResult<ToolInstallSnapshot> {
        self.state
            .lock()
            .unwrap()
            .runs
            .get(&run_id)
            .map(|entry| entry.snapshot.clone())
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Tool installation run not found"))
    }

    pub fn cancel(&self, run_id: ToolInstallRunId) -> AppResult<()> {
        let state = self.state.lock().unwrap();
        let entry = state
            .runs
            .get(&run_id)
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Tool installation run not found"))?;
        entry.stop.cancel();
        Ok(())
    }

    pub fn cancel_context(&self, context: HostKeyContext) {
        let state = self.state.lock().unwrap();
        for entry in state.runs.values() {
            if entry.snapshot.server_id == context.server_id
                && entry.snapshot.operation_id == context.operation_id
            {
                entry.stop.cancel();
            }
        }
    }

    pub fn cancel_all(&self) {
        let state = self.state.lock().unwrap();
        for entry in state.runs.values() {
            entry.stop.cancel();
        }
    }

    pub fn mark_step(
        &self,
        run_id: ToolInstallRunId,
        tool_id: ToolId,
        step_state: ToolStepState,
        exit_code: Option<u32>,
        error: Option<String>,
    ) {
        let mut state = self.state.lock().unwrap();
        if let Some(entry) = state.runs.get_mut(&run_id) {
            if step_state == ToolStepState::Running {
                entry.snapshot.current_tool = Some(tool_id);
            }
            if let Some(step) = entry.snapshot.steps.iter_mut().find(|s| s.id == tool_id) {
                step.state = step_state;
                step.exit_code = exit_code;
                step.error = error;
            }
            let _ = self.events.send(entry.snapshot.clone());
        }
    }

    pub fn append_log(&self, run_id: ToolInstallRunId, line: String) {
        let mut state = self.state.lock().unwrap();
        if let Some(entry) = state.runs.get_mut(&run_id) {
            let trimmed = truncate_line(line);
            if entry.snapshot.logs.len() >= MAX_LOG_LINES {
                entry.snapshot.logs.remove(0);
            }
            entry.snapshot.logs.push(trimmed);
            let _ = self.events.send(entry.snapshot.clone());
        }
    }

    pub fn finish(&self, run_id: ToolInstallRunId, phase: ToolInstallPhase, error: Option<String>) {
        let mut state = self.state.lock().unwrap();
        if let Some(entry) = state.runs.get_mut(&run_id) {
            entry.snapshot.phase = phase;
            entry.snapshot.current_tool = None;
            entry.snapshot.error = error;
            for step in &mut entry.snapshot.steps {
                if step.state == ToolStepState::Pending {
                    step.state = if phase == ToolInstallPhase::Cancelled {
                        ToolStepState::Cancelled
                    } else {
                        ToolStepState::Skipped
                    };
                }
            }
            let _ = self.events.send(entry.snapshot.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_ROOT_UBUNTU: &str = "\
noise before
TUNNELDESK_TOOLS_BEGIN
SYS|os=linux|arch=x86_64|root=1|sudo=0|pkg=apt|shell=/bin/bash
TOOL|git|1|/usr/bin/git|git version 2.34.1
TOOL|tmux|0||
TOOL|node|0||
TOOL|codex|0||
TOOL|uv|0||
TOOL|miniconda|1|/root/miniconda3/bin/conda|conda 24.9.2
TUNNELDESK_TOOLS_END
noise after";

    const SAMPLE_NONROOT_NOSUDO: &str = "\
TUNNELDESK_TOOLS_BEGIN
SYS|os=linux|arch=aarch64|root=0|sudo=0|pkg=apt|shell=/bin/sh
TOOL|git|1|/usr/bin/git|git version 2.43.0
TOOL|tmux|0||
TOOL|node|1|/home/user/.local/bin/node|v22.14.0
TOOL|codex|0||
TOOL|uv|0||
TOOL|miniconda|0||
TUNNELDESK_TOOLS_END";

    #[test]
    fn parses_root_ubuntu_and_resolves_codex_dependency() {
        let inspection = parse_inspect_output(SAMPLE_ROOT_UBUNTU, "http://127.0.0.1:17892");
        assert_eq!(inspection.system.os, "linux");
        assert_eq!(inspection.system.arch, "x86_64");
        assert!(inspection.system.is_root);
        assert_eq!(inspection.system.package_manager, PackageManager::Apt);

        let git = inspection.tools.iter().find(|t| t.id == ToolId::Git).unwrap();
        assert!(git.installed);
        assert_eq!(git.version.as_deref(), Some("git version 2.34.1"));
        assert!(git.can_install);

        let codex = inspection
            .tools
            .iter()
            .find(|t| t.id == ToolId::Codex)
            .unwrap();
        assert!(!codex.installed);
        assert_eq!(codex.requires, vec![ToolId::Node]);

        let order = resolve_install_order(&[ToolId::Codex, ToolId::Tmux, ToolId::Codex], &inspection);
        assert_eq!(order, vec![ToolId::Tmux, ToolId::Node, ToolId::Codex]);
    }

    #[test]
    fn blocks_privileged_tools_when_nonroot_without_sudo() {
        let inspection = parse_inspect_output(SAMPLE_NONROOT_NOSUDO, "http://127.0.0.1:17892");
        let tmux = inspection
            .tools
            .iter()
            .find(|t| t.id == ToolId::Tmux)
            .unwrap();
        assert!(!tmux.can_install);
        assert_eq!(tmux.blocked_reason.as_deref(), Some("needsPrivilege"));
        assert!(build_install_script(ToolId::Tmux, &inspection.system, "http://127.0.0.1:17892").is_err());

        // Node is already installed, so selecting Codex does not re-add Node
        let order = resolve_install_order(&[ToolId::Codex], &inspection);
        assert_eq!(order, vec![ToolId::Codex]);

        // Non-root Codex script installs into $HOME/.local
        let codex_script =
            build_install_script(ToolId::Codex, &inspection.system, "http://127.0.0.1:17892")
                .unwrap();
        assert!(codex_script.contains("--prefix \"$HOME/.local\""));
        assert!(codex_script.contains("http_proxy='http://127.0.0.1:17892'"));
    }

    #[test]
    fn builds_proxy_aware_scripts_for_all_tier1_tools() {
        let inspection = parse_inspect_output(SAMPLE_ROOT_UBUNTU, "http://127.0.0.1:17892");
        let proxy = "http://127.0.0.1:17892";

        let git = build_install_script(ToolId::Git, &inspection.system, proxy).unwrap();
        assert!(git.contains("Acquire::http::Proxy='http://127.0.0.1:17892'"));
        assert!(git.contains("DEBIAN_FRONTEND=noninteractive"));

        let node = build_install_script(ToolId::Node, &inspection.system, proxy).unwrap();
        assert!(node.contains("linux-x64.tar.gz"));
        assert!(node.contains("/usr/local/bin/node"));

        let codex = build_install_script(ToolId::Codex, &inspection.system, proxy).unwrap();
        assert!(codex.contains("npm install -g @openai/codex"));
        assert!(codex.contains("/usr/local/bin/codex"));

        let uv = build_install_script(ToolId::Uv, &inspection.system, proxy).unwrap();
        assert!(uv.contains("https://astral.sh/uv/install.sh"));

        let conda = build_install_script(ToolId::Miniconda, &inspection.system, proxy).unwrap();
        assert!(conda.contains("Miniconda3-latest-Linux-x86_64.sh"));
        assert!(conda.contains("-b -u -p \"$HOME/miniconda3\""));
    }

    #[test]
    fn strips_ansi_escape_sequences() {
        let raw = "\x1b[32mOK\x1b[0m installed \x1b]0;title\x07done\r";
        assert_eq!(strip_ansi(raw), "OK installed done");
    }

    #[test]
    fn manager_guards_concurrency_caps_logs_and_cancels() {
        let manager = ToolInstallManager::default();
        let ctx = HostKeyContext {
            server_id: Uuid::new_v4(),
            operation_id: Uuid::new_v4(),
            attempt_id: 1,
        };
        let (run_id, stop) = manager.start(ctx, vec![ToolId::Node, ToolId::Codex]).unwrap();
        let err = manager.start(ctx, vec![ToolId::Uv]).unwrap_err();
        assert_eq!(err.code, ErrorCode::ToolInstallBusy);

        for i in 0..(MAX_LOG_LINES + 10) {
            manager.append_log(run_id, format!("line-{i}"));
        }
        let snap = manager.snapshot(run_id).unwrap();
        assert_eq!(snap.logs.len(), MAX_LOG_LINES);
        assert_eq!(snap.logs[0], "line-10");

        manager.cancel(run_id).unwrap();
        assert!(stop.is_cancelled());
        manager.mark_step(run_id, ToolId::Node, ToolStepState::Cancelled, None, None);
        manager.finish(run_id, ToolInstallPhase::Cancelled, None);
        let done = manager.snapshot(run_id).unwrap();
        assert_eq!(done.phase, ToolInstallPhase::Cancelled);
        assert_eq!(done.steps[1].state, ToolStepState::Cancelled);
    }
}
