use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    error::{AppError, AppResult, ErrorCode},
    models::{ServerView, normalize_host},
};

const MAX_CONFIG_SIZE: u64 = 1024 * 1024;
const MAX_INCLUDE_DEPTH: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JumpHostSuggestion {
    pub host: String,
    pub ssh_port: u16,
    pub username: Option<String>,
    pub key_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConfigEntry {
    pub alias: String,
    pub host: String,
    pub ssh_port: u16,
    pub username: Option<String>,
    pub key_path: Option<String>,
    pub proxy_jump: Option<String>,
    pub jump_suggestion: Option<JumpHostSuggestion>,
    pub already_exists: bool,
}

#[derive(Clone, Debug, Default)]
struct HostBlock {
    patterns: Vec<String>,
    hostname: Option<String>,
    port: Option<u16>,
    user: Option<String>,
    identity_file: Option<String>,
    proxy_jump: Option<String>,
}

pub fn scan_default_ssh_config(existing: &[ServerView]) -> AppResult<Vec<SshConfigEntry>> {
    let Some(dirs) = directories::BaseDirs::new() else {
        return Ok(Vec::new());
    };
    let ssh_dir = dirs.home_dir().join(".ssh");
    let config_path = ssh_dir.join("config");
    if !config_path.exists() {
        return Ok(Vec::new());
    }
    let mut entries = parse_ssh_config_file(&config_path, &ssh_dir, Some(dirs.home_dir()))?;
    mark_existing(&mut entries, existing);
    Ok(entries)
}

pub fn scan_ssh_config_file(
    path: &Path,
    existing: &[ServerView],
) -> AppResult<Vec<SshConfigEntry>> {
    if !path.exists() {
        return Err(AppError::new(
            ErrorCode::NotFound,
            "The specified SSH config file does not exist",
        ));
    }
    let home = directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf());
    let base_dir = path
        .parent()
        .map(Path::to_path_buf)
        .or_else(|| home.as_ref().map(|h| h.join(".ssh")))
        .unwrap_or_else(|| PathBuf::from("."));
    let mut entries = parse_ssh_config_file(path, &base_dir, home.as_deref())?;
    mark_existing(&mut entries, existing);
    Ok(entries)
}

pub fn parse_ssh_config_file(
    path: &Path,
    base_dir: &Path,
    home_dir: Option<&Path>,
) -> AppResult<Vec<SshConfigEntry>> {
    let mut visited = HashSet::new();
    let mut blocks = Vec::new();
    collect_blocks(path, base_dir, home_dir, 0, &mut visited, &mut blocks)?;

    let mut seen_aliases = HashSet::new();
    let mut aliases = Vec::new();
    for block in &blocks {
        for pattern in &block.patterns {
            if is_concrete_alias(pattern) && seen_aliases.insert(pattern.clone()) {
                aliases.push(pattern.clone());
            }
        }
    }

    let mut entries = Vec::new();
    for alias in aliases {
        let mut hostname: Option<String> = None;
        let mut port: Option<u16> = None;
        let mut user: Option<String> = None;
        let mut identity_file: Option<String> = None;
        let mut proxy_jump: Option<String> = None;

        for block in &blocks {
            if !matches_patterns(&block.patterns, &alias) {
                continue;
            }
            if hostname.is_none() {
                hostname.clone_from(&block.hostname);
            }
            if port.is_none() {
                port = block.port;
            }
            if user.is_none() {
                user.clone_from(&block.user);
            }
            if identity_file.is_none() {
                identity_file.clone_from(&block.identity_file);
            }
            if proxy_jump.is_none() {
                proxy_jump.clone_from(&block.proxy_jump);
            }
        }

        let raw_host = hostname.unwrap_or_else(|| alias.clone());
        let Ok(host) = normalize_host(&raw_host) else {
            continue;
        };
        entries.push(SshConfigEntry {
            alias,
            host,
            ssh_port: port.unwrap_or(22),
            username: user,
            key_path: identity_file,
            proxy_jump,
            jump_suggestion: None,
            already_exists: false,
        });
    }

    let snapshot = entries.clone();
    for entry in &mut entries {
        entry.jump_suggestion = entry
            .proxy_jump
            .as_deref()
            .and_then(|raw| resolve_proxy_jump(raw, &snapshot));
    }

    Ok(entries)
}

fn resolve_proxy_jump(raw: &str, entries: &[SshConfigEntry]) -> Option<JumpHostSuggestion> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains(',') {
        return None;
    }
    let (username_override, host_port) = match trimmed.rsplit_once('@') {
        Some((user, rest)) if !user.is_empty() && !rest.is_empty() => (Some(user), rest),
        Some(_) => return None,
        None => (None, trimmed),
    };
    let (host_part, port_override) = parse_host_port(host_port)?;

    if let Some(matched) = entries
        .iter()
        .find(|candidate| candidate.alias.eq_ignore_ascii_case(host_part))
    {
        return Some(JumpHostSuggestion {
            host: matched.host.clone(),
            ssh_port: port_override.unwrap_or(matched.ssh_port),
            username: username_override
                .map(str::to_owned)
                .or_else(|| matched.username.clone()),
            key_path: matched.key_path.clone(),
        });
    }

    let host = normalize_host(host_part).ok()?;
    Some(JumpHostSuggestion {
        host,
        ssh_port: port_override.unwrap_or(22),
        username: username_override.map(str::to_owned),
        key_path: None,
    })
}

fn parse_host_port(input: &str) -> Option<(&str, Option<u16>)> {
    if let Some(inner) = input.strip_prefix('[') {
        let (host, rest) = inner.split_once(']')?;
        if rest.is_empty() {
            return Some((host, None));
        }
        let port_str = rest.strip_prefix(':')?;
        let port = port_str.parse::<u16>().ok().filter(|p| *p >= 1)?;
        return Some((host, Some(port)));
    }
    if input.matches(':').count() == 1 {
        let (host, port_str) = input.rsplit_once(':')?;
        let port = port_str.parse::<u16>().ok().filter(|p| *p >= 1)?;
        return Some((host, Some(port)));
    }
    Some((input, None))
}

fn mark_existing(entries: &mut [SshConfigEntry], existing: &[ServerView]) {
    for entry in entries {
        entry.already_exists = existing.iter().any(|server| {
            server.draft.host.eq_ignore_ascii_case(&entry.host)
                && server.draft.ssh_port == entry.ssh_port
                && entry
                    .username
                    .as_deref()
                    .is_some_and(|user| server.draft.username == user)
        });
    }
}

fn collect_blocks(
    path: &Path,
    base_dir: &Path,
    home_dir: Option<&Path>,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
    blocks: &mut Vec<HostBlock>,
) -> AppResult<()> {
    if depth > MAX_INCLUDE_DEPTH {
        return Ok(());
    }
    let Ok(metadata) = fs::metadata(path) else {
        return Ok(());
    };
    if !metadata.is_file() || metadata.len() > MAX_CONFIG_SIZE {
        return Ok(());
    }
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !visited.insert(canonical.clone()) {
        return Ok(());
    }

    let mut content = String::new();
    let Ok(file) = fs::File::open(path) else {
        visited.remove(&canonical);
        return Ok(());
    };
    if file
        .take(MAX_CONFIG_SIZE + 1)
        .read_to_string(&mut content)
        .is_err()
        || content.len() as u64 > MAX_CONFIG_SIZE
    {
        visited.remove(&canonical);
        return Ok(());
    }

    // OpenSSH top-level directives before any Host line behave like Host *
    let mut current = HostBlock {
        patterns: vec!["*".to_owned()],
        ..HostBlock::default()
    };
    let mut in_match_block = false;

    for raw_line in content.lines() {
        let tokens = tokenize_directive(raw_line);
        if tokens.is_empty() {
            continue;
        }
        let keyword = tokens[0].to_ascii_lowercase();
        let args = &tokens[1..];
        if args.is_empty() {
            continue;
        }

        match keyword.as_str() {
            "host" => {
                if !in_match_block {
                    blocks.push(current);
                }
                in_match_block = false;
                current = HostBlock {
                    patterns: args.to_vec(),
                    ..HostBlock::default()
                };
            }
            "match" => {
                if !in_match_block {
                    blocks.push(current);
                }
                in_match_block = true;
                current = HostBlock::default();
            }
            "include" => {
                if !in_match_block {
                    blocks.push(current.clone());
                }
                for pattern in args {
                    for include_path in resolve_include_paths(pattern, base_dir, home_dir) {
                        collect_blocks(
                            &include_path,
                            base_dir,
                            home_dir,
                            depth + 1,
                            visited,
                            blocks,
                        )?;
                    }
                }
                if !in_match_block {
                    current = HostBlock {
                        patterns: current.patterns,
                        ..HostBlock::default()
                    };
                }
            }
            _ if in_match_block => {}
            "hostname" if current.hostname.is_none() => {
                current.hostname = Some(args[0].clone());
            }
            "port" if current.port.is_none() => {
                if let Ok(port) = args[0].parse::<u16>()
                    && port >= 1
                {
                    current.port = Some(port);
                }
            }
            "user" if current.user.is_none() => {
                current.user = Some(args[0].clone());
            }
            "identityfile" if current.identity_file.is_none() => {
                if !args[0].eq_ignore_ascii_case("none") {
                    current.identity_file = Some(expand_tilde(&args[0], home_dir));
                }
            }
            "proxyjump" if current.proxy_jump.is_none() => {
                if !args[0].eq_ignore_ascii_case("none") {
                    current.proxy_jump = Some(args[0].clone());
                }
            }
            _ => {}
        }
    }

    if !in_match_block {
        blocks.push(current);
    }
    visited.remove(&canonical);
    Ok(())
}

fn tokenize_directive(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut seen_key = false;
    let chars = line.chars().peekable();

    for ch in chars {
        match quote {
            Some(q) if ch == q => {
                quote = None;
            }
            Some(_) => {
                current.push(ch);
            }
            None => match ch {
                '#' => break,
                '"' | '\'' => {
                    quote = Some(ch);
                }
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                        seen_key = true;
                    }
                }
                '=' if seen_key == false && !current.is_empty() => {
                    tokens.push(std::mem::take(&mut current));
                    seen_key = true;
                }
                '=' if tokens.len() == 1 && current.is_empty() => {}
                _ => current.push(ch),
            },
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn expand_tilde(raw: &str, home_dir: Option<&Path>) -> String {
    if let Some(home) = home_dir {
        if raw == "~" {
            return home.to_string_lossy().into_owned();
        }
        if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
            let mut path = home.to_path_buf();
            for segment in rest.split(['/', '\\']).filter(|s| !s.is_empty()) {
                path.push(segment);
            }
            return path.to_string_lossy().into_owned();
        }
    }
    raw.to_owned()
}

fn resolve_include_paths(pattern: &str, base_dir: &Path, home_dir: Option<&Path>) -> Vec<PathBuf> {
    let expanded = expand_tilde(pattern, home_dir);
    let candidate = PathBuf::from(&expanded);
    let full = if candidate.is_absolute() {
        candidate
    } else {
        base_dir.join(candidate)
    };
    let Some(file_pat) = full.file_name().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    if !file_pat.contains('*') && !file_pat.contains('?') {
        return vec![full];
    }
    let Some(parent) = full.parent() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut matched = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| wildcard_match(file_pat, name))
        })
        .collect::<Vec<_>>();
    matched.sort();
    matched
}

fn is_concrete_alias(pattern: &str) -> bool {
    !pattern.is_empty()
        && !pattern.starts_with('!')
        && !pattern.contains('*')
        && !pattern.contains('?')
}

fn matches_patterns(patterns: &[String], alias: &str) -> bool {
    let mut positive = false;
    for pattern in patterns {
        if let Some(neg) = pattern.strip_prefix('!') {
            if wildcard_match(neg, alias) {
                return false;
            }
        } else if wildcard_match(pattern, alias) {
            positive = true;
        }
    }
    positive
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut match_ti) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            match_ti = ti;
            pi += 1;
        } else if let Some(star_idx) = star {
            pi = star_idx + 1;
            match_ti += 1;
            ti = match_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}
