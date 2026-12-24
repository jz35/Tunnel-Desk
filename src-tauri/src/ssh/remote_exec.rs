use std::{net::IpAddr, time::Duration};

use russh::{ChannelMsg, client};
use serde::Serialize;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_util::sync::CancellationToken;

use super::{ProxyProtocol, handler::PinnedHandler};
use crate::{
    diagnostics::{DiagnosticTarget, ProbeOutcome},
    proxy_commands::{REMOTE_ENV_BEGIN, REMOTE_ENV_END},
};

const OUTPUT_LIMIT: usize = 16 * 1024;
const LISTENER_TABLE_LIMIT: usize = 1024 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const TCP6_TABLE_MARKER: &str = "TUNNELDESK_TCP6";
const TCP6_ABSENT_MARKER: &str = "TUNNELDESK_TCP6_ABSENT";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SshdDirectiveState {
    Enabled,
    Disabled,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteEnvInspection {
    pub env_file_exists: bool,
    pub env_file_managed: bool,
    pub permit_user_environment: SshdDirectiveState,
    pub use_pam: SshdDirectiveState,
    pub active_proxy_env: Option<String>,
    pub active_no_proxy: Option<String>,
    pub effective_for_port: bool,
    pub can_configure_sshd: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteEnvSyncStatus {
    pub synced: bool,
    pub permit_user_environment: SshdDirectiveState,
    pub use_pam: SshdDirectiveState,
    pub effective_in_session: bool,
    pub can_configure_sshd: bool,
}

pub(super) enum RemoteProbe<'a> {
    Listener(ListenerCheck, u16),
    Https {
        protocol: ProxyProtocol,
        port: u16,
        target: &'a DiagnosticTarget,
    },
    HttpsPython {
        protocol: ProxyProtocol,
        port: u16,
        target: &'a DiagnosticTarget,
    },
    SyncRemoteEnv {
        lines: &'a [String],
    },
    ClearRemoteEnv,
    InspectRemoteEnv,
    EnablePermitUserEnvironment,
    InstallAuthorizedKey {
        public_key: &'a str,
    },
    Fixture(u16),
}

pub(super) struct ExecOutput {
    pub stdout: Vec<u8>,
    pub exit: Option<u32>,
    stderr_len: usize,
}

#[derive(Clone, Copy)]
enum ListenerFormat {
    SsFiltered,
    SsTable,
    Netstat,
    ProcNet,
}

#[derive(Clone, Copy)]
pub(super) struct ListenerCheck {
    program: &'static str,
    format: ListenerFormat,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ListenerBindings {
    Absent,
    Ipv4Loopback,
    OtherAddress,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ListenerCheckError {
    #[error("No supported remote listener tool is available")]
    ToolUnavailable,
    #[error("Could not execute a command over SSH")]
    ExecUnavailable,
    #[error("Remote listener inspection timed out")]
    TimedOut,
    #[error("Remote listener inspection failed or returned invalid output")]
    InvalidOutput,
    #[error("Remote listener inspection was cancelled")]
    Cancelled,
}

impl ListenerCheck {
    pub(super) async fn select(
        handle: &client::Handle<PinnedHandler>,
        port: u16,
        stop: &CancellationToken,
    ) -> Result<(Self, ListenerBindings), ListenerCheckError> {
        let deadline = Instant::now() + PROBE_TIMEOUT;
        let candidates: &[(&[&str], &[ListenerFormat])] = &[
            (
                &["ss", "/usr/bin/ss", "/bin/ss", "/usr/sbin/ss", "/sbin/ss"],
                &[ListenerFormat::SsFiltered, ListenerFormat::SsTable],
            ),
            (
                &[
                    "netstat",
                    "/usr/bin/netstat",
                    "/bin/netstat",
                    "/usr/sbin/netstat",
                    "/sbin/netstat",
                ],
                &[ListenerFormat::Netstat],
            ),
            (&["/proc/net/tcp"], &[ListenerFormat::ProcNet]),
        ];
        let mut failure = ListenerCheckError::ToolUnavailable;
        for &(programs, formats) in candidates {
            for &program in programs {
                for &format in formats {
                    let check = Self { program, format };
                    match check.read_until(handle, port, stop, deadline).await {
                        Ok(bindings) => return Ok((check, bindings)),
                        Err(ListenerCheckError::ToolUnavailable) => break,
                        Err(ListenerCheckError::InvalidOutput) => {
                            failure = ListenerCheckError::InvalidOutput;
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
        }
        Err(failure)
    }

    pub(super) async fn read(
        self,
        handle: &client::Handle<PinnedHandler>,
        port: u16,
        stop: &CancellationToken,
    ) -> Result<ListenerBindings, ListenerCheckError> {
        self.read_until(handle, port, stop, Instant::now() + PROBE_TIMEOUT)
            .await
    }

    async fn read_until(
        self,
        handle: &client::Handle<PinnedHandler>,
        port: u16,
        stop: &CancellationToken,
        deadline: Instant,
    ) -> Result<ListenerBindings, ListenerCheckError> {
        let output = run_probe_until(handle, RemoteProbe::Listener(self, port), stop, deadline)
            .await
            .map_err(|outcome| match outcome {
                ProbeOutcome::ExecUnavailable => ListenerCheckError::ExecUnavailable,
                ProbeOutcome::TimedOut => ListenerCheckError::TimedOut,
                ProbeOutcome::Cancelled => ListenerCheckError::Cancelled,
                _ => ListenerCheckError::InvalidOutput,
            })?;
        match output.exit {
            Some(126 | 127) => Err(ListenerCheckError::ToolUnavailable),
            Some(0) if output.stderr_len == 0 => std::str::from_utf8(&output.stdout)
                .ok()
                .and_then(|stdout| self.format.parse(stdout, port))
                .ok_or(ListenerCheckError::InvalidOutput),
            _ => Err(ListenerCheckError::InvalidOutput),
        }
    }
}

impl ListenerFormat {
    fn parse(self, output: &str, port: u16) -> Option<ListenerBindings> {
        let table = if matches!(self, Self::Netstat | Self::ProcNet) {
            // netstat can exit successfully even when /proc/net/tcp6 could not be opened.
            let (table, tcp6) = output.split_once(&format!("\n{TCP6_TABLE_MARKER}\n"))?;
            if tcp6_has_listener(tcp6, port)? {
                return Some(ListenerBindings::OtherAddress);
            }
            if matches!(self, Self::ProcNet) {
                return parse_proc_tcp4(table, port);
            }
            table
        } else {
            output
        };
        let mut lines = table.lines().filter(|line| !line.trim().is_empty());
        match self {
            Self::SsFiltered => {}
            Self::SsTable => {
                let mut columns = lines.next()?.split_ascii_whitespace().peekable();
                if columns.peek() == Some(&"Netid") {
                    columns.next();
                }
                if !columns.take(7).eq([
                    "State",
                    "Recv-Q",
                    "Send-Q",
                    "Local",
                    "Address:Port",
                    "Peer",
                    "Address:Port",
                ]) {
                    return None;
                }
            }
            Self::Netstat => {
                if lines.next()?.trim() != "Active Internet connections (only servers)"
                    || !lines.next()?.split_ascii_whitespace().eq([
                        "Proto", "Recv-Q", "Send-Q", "Local", "Address", "Foreign", "Address",
                        "State",
                    ])
                {
                    return None;
                }
            }
            Self::ProcNet => unreachable!("ProcNet returns before tabular parsing"),
        }
        let mut bindings = ListenerBindings::Absent;
        let mut malformed = false;
        for line in lines {
            match self.socket(line) {
                Some((address, local_port)) if local_port == port => {
                    if address != "127.0.0.1" {
                        return Some(ListenerBindings::OtherAddress);
                    }
                    bindings = ListenerBindings::Ipv4Loopback;
                }
                Some(_) => {}
                None => malformed = true,
            }
        }
        (!malformed).then_some(bindings)
    }

    fn socket(self, line: &str) -> Option<(&str, u16)> {
        let mut fields = line.split_ascii_whitespace();
        let first = fields.next()?;
        match self {
            Self::SsFiltered | Self::SsTable => {
                let state = if first == "tcp" {
                    fields.next()?
                } else {
                    first
                };
                if state != "LISTEN" {
                    return None;
                }
            }
            Self::Netstat if matches!(first, "tcp" | "tcp6") => {}
            Self::Netstat | Self::ProcNet => return None,
        }
        fields.next()?.parse::<u32>().ok()?;
        fields.next()?.parse::<u32>().ok()?;
        let (address, port) = fields.next()?.rsplit_once(':')?;
        fields.next()?;
        if matches!(self, Self::Netstat) && fields.next()? != "LISTEN" {
            return None;
        }
        let bare_address = address
            .strip_prefix('[')
            .and_then(|address| address.strip_suffix(']'))
            .unwrap_or(address);
        let ip = bare_address
            .split_once('%')
            .map_or(bare_address, |(ip, _)| ip);
        if ip != "*" {
            ip.parse::<IpAddr>().ok()?;
        }
        Some((address, port.parse().ok()?))
    }
}

fn parse_proc_tcp4(output: &str, port: u16) -> Option<ListenerBindings> {
    if !output.ends_with('\n') {
        return None;
    }
    let mut lines = output.lines().filter(|line| !line.trim().is_empty());
    let mut header = lines.next()?.split_ascii_whitespace();
    if header.next()? != "sl"
        || header.next()? != "local_address"
        || !matches!(header.next()?, "remote_address" | "rem_address")
        || header.next()? != "st"
    {
        return None;
    }
    let mut bindings = ListenerBindings::Absent;
    for line in lines {
        let mut fields = line.split_ascii_whitespace();
        fields.next()?.strip_suffix(':')?.parse::<u32>().ok()?;
        let (address, local_port) = fields.next()?.split_once(':')?;
        if address.len() != 8
            || !address.bytes().all(|byte| byte.is_ascii_hexdigit())
            || local_port.len() != 4
        {
            return None;
        }
        let local_port = u16::from_str_radix(local_port, 16).ok()?;
        fields.next()?;
        let state = u8::from_str_radix(fields.next()?, 16).ok()?;
        if state == 0x0a && local_port == port {
            if !address.eq_ignore_ascii_case("0100007F") {
                return Some(ListenerBindings::OtherAddress);
            }
            bindings = ListenerBindings::Ipv4Loopback;
        }
    }
    Some(bindings)
}

fn tcp6_has_listener(output: &str, port: u16) -> Option<bool> {
    if output == format!("{TCP6_ABSENT_MARKER}\n") {
        return Some(false);
    }
    if !output.ends_with('\n') {
        return None;
    }
    let mut lines = output.lines().filter(|line| !line.trim().is_empty());
    let mut header = lines.next()?.split_ascii_whitespace();
    if header.next()? != "sl"
        || header.next()? != "local_address"
        || !matches!(header.next()?, "remote_address" | "rem_address")
        || header.next()? != "st"
    {
        return None;
    }
    for line in lines {
        let mut fields = line.split_ascii_whitespace();
        fields.next()?.strip_suffix(':')?.parse::<u32>().ok()?;
        let (address, local_port) = fields.next()?.split_once(':')?;
        if address.len() != 32
            || !address.bytes().all(|byte| byte.is_ascii_hexdigit())
            || local_port.len() != 4
        {
            return None;
        }
        let local_port = u16::from_str_radix(local_port, 16).ok()?;
        fields.next()?;
        let state = u8::from_str_radix(fields.next()?, 16).ok()?;
        if state == 0x0a && local_port == port {
            return Some(true);
        }
    }
    Some(false)
}

pub(crate) fn shell_quote(value: &str) -> Option<String> {
    if value.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return None;
    }
    Some(format!("'{}'", value.replace('\'', "'\\''")))
}

const PYTHON_HTTPS_PROBE: &str = r#"import http.client
import socket
import ssl
import sys
import urllib.parse

proto, port_s, url = sys.argv[1], sys.argv[2], sys.argv[3]
port = int(port_s)
u = urllib.parse.urlsplit(url)
host = u.hostname
if not host:
    sys.exit(7)
dport = u.port or (443 if u.scheme == "https" else 80)
path = (u.path or "/") + (("?" + u.query) if u.query else "")
host_fmt = f"[{host}]" if ":" in host else host
host_hdr = host_fmt if u.port is None else f"{host_fmt}:{dport}"

def recv_exact(sock, n):
    buf = b""
    while len(buf) < n:
        chunk = sock.recv(n - len(buf))
        if not chunk:
            sys.exit(7)
        buf += chunk
    return buf

try:
    s = socket.create_connection(("127.0.0.1", port), timeout=10)
    s.settimeout(10)
    if proto == "socks5h":
        s.sendall(b"\x05\x01\x00")
        r = recv_exact(s, 2)
        if r[0] != 5 or r[1] != 0:
            sys.exit(7)
        hb = host.encode("idna")
        if len(hb) > 255:
            sys.exit(7)
        s.sendall(b"\x05\x01\x00\x03" + bytes([len(hb)]) + hb + dport.to_bytes(2, "big"))
        h = recv_exact(s, 4)
        if h[0] != 5 or h[1] != 0:
            sys.exit(7)
        atyp = h[3]
        if atyp == 1:
            recv_exact(s, 6)
        elif atyp == 3:
            recv_exact(s, recv_exact(s, 1)[0] + 2)
        elif atyp == 4:
            recv_exact(s, 18)
        else:
            sys.exit(7)
        if u.scheme == "https":
            s = ssl.create_default_context().wrap_socket(s, server_hostname=host)
        req_path = path
    else:
        if u.scheme == "https":
            s.sendall(f"CONNECT {host_fmt}:{dport} HTTP/1.1\r\nHost: {host_fmt}:{dport}\r\n\r\n".encode("ascii"))
            buf = b""
            while b"\r\n\r\n" not in buf and len(buf) < 8192:
                chunk = s.recv(4096)
                if not chunk:
                    sys.exit(7)
                buf += chunk
            if b"\r\n\r\n" not in buf:
                sys.exit(7)
            parts = buf.split(b"\r\n", 1)[0].split(b" ", 2)
            if len(parts) < 2 or not parts[1].startswith(b"2"):
                sys.exit(7)
            s = ssl.create_default_context().wrap_socket(s, server_hostname=host)
            req_path = path
        else:
            req_path = url
    s.sendall(
        f"GET {req_path} HTTP/1.1\r\nHost: {host_hdr}\r\nUser-Agent: TunnelDesk\r\nConnection: close\r\n\r\n".encode("ascii")
    )
    resp = http.client.HTTPResponse(s)
    resp.begin()
    sys.stdout.write(f"{resp.status:03d}")
except (socket.timeout, TimeoutError):
    sys.exit(28)
except ssl.SSLError:
    sys.exit(60)
except Exception:
    sys.exit(7)
"#;

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn curl_command(
    protocol: ProxyProtocol,
    port: u16,
    target: &DiagnosticTarget,
) -> String {
    let scheme = match protocol {
        ProxyProtocol::Http => "http",
        ProxyProtocol::Socks5 => "socks5h",
    };
    let url = shell_quote(target.as_str()).expect("diagnostic URL already validated");
    format!(
        "curl -q --silent --show-error --globoff --max-time 10 --noproxy '' --proxy {scheme}://127.0.0.1:{port} --output /dev/null --write-out '%{{http_code}}' -- {url}"
    )
}

fn command(probe: RemoteProbe<'_>) -> String {
    match probe {
        RemoteProbe::Listener(check, port) => {
            let program = check.program;
            match check.format {
                ListenerFormat::SsFiltered => format!("LC_ALL=C {program} -nltH 'sport = :{port}'"),
                ListenerFormat::SsTable => format!("LC_ALL=C {program} -nlt"),
                ListenerFormat::Netstat => format!(
                    "LC_ALL=C PROC_ROOT=/proc {program} -nltW -A inet && \
                     printf '\\n%s\\n' '{TCP6_TABLE_MARKER}' && \
                     {{ if [ -e /proc/net/tcp6 ]; then PATH=\"/usr/bin:/bin${{PATH:+:$PATH}}\" cat /proc/net/tcp6 || exit 125; \
                     else printf '%s\\n' '{TCP6_ABSENT_MARKER}'; fi; }}"
                ),
                ListenerFormat::ProcNet => format!(
                    "/bin/sh -c 'if [ ! -r /proc/net/tcp ]; then exit 127; fi; \
                     PATH=\"/usr/bin:/bin${{PATH:+:$PATH}}\"; \
                     cat /proc/net/tcp && \
                     printf \"\\n%s\\n\" {TCP6_TABLE_MARKER} && \
                     if [ -e /proc/net/tcp6 ]; then cat /proc/net/tcp6 || exit 125; \
                     else printf \"%s\\n\" {TCP6_ABSENT_MARKER}; fi'"
                ),
            }
        }
        RemoteProbe::Https {
            protocol,
            port,
            target,
        } => {
            format!(
                "command -v curl >/dev/null 2>&1 || exit 127; exec {}",
                curl_command(protocol, port, target)
            )
        }
        RemoteProbe::HttpsPython {
            protocol,
            port,
            target,
        } => {
            let scheme = match protocol {
                ProxyProtocol::Http => "http",
                ProxyProtocol::Socks5 => "socks5h",
            };
            let url = shell_quote(target.as_str()).expect("diagnostic URL already validated");
            let script_hex = hex_encode(PYTHON_HTTPS_PROBE.as_bytes());
            format!(
                "/bin/sh -c 'P=\"\"; \
                 for c in python3 /usr/bin/python3 /usr/local/bin/python3 /opt/homebrew/bin/python3 /opt/conda/bin/python3 \
                 \"$HOME/miniconda3/bin/python3\" \"$HOME/anaconda3/bin/python3\" \
                 \"$HOME/miniforge3/bin/python3\" \"$HOME/mambaforge/bin/python3\"; \
                 do if command -v \"$c\" >/dev/null 2>&1; then P=\"$c\"; break; fi; done; \
                 [ -n \"$P\" ] || exit 127; \
                 exec \"$P\" -c \"import sys; exec(bytes.fromhex(sys.argv[4]).decode())\" \"$1\" \"$2\" \"$3\" \"$4\"' \
                 _ {scheme} {port} {url} {script_hex}"
            )
        }
        RemoteProbe::SyncRemoteEnv { lines } => {
            let quoted = lines
                .iter()
                .filter_map(|line| shell_quote(line))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "/bin/sh -c 'PATH=\"/usr/bin:/bin${{PATH:+:$PATH}}\"; umask 077; d=\"$HOME/.ssh\"; f=\"$d/environment\"; t=\"$d/.environment.td.$$\"; mkdir -p \"$d\" && chmod 700 \"$d\" || exit 1; : > \"$t\" || exit 1; if [ -f \"$f\" ]; then skip=0; while IFS= read -r line || [ -n \"$line\" ]; do case \"$line\" in \"{REMOTE_ENV_BEGIN}\") skip=1 ;; \"{REMOTE_ENV_END}\") skip=0 ;; *) [ \"$skip\" -eq 0 ] && printf \"%s\\n\" \"$line\" >> \"$t\" ;; esac; done < \"$f\"; fi; for line in \"$@\"; do printf \"%s\\n\" \"$line\" >> \"$t\"; done; chmod 600 \"$t\" && mv -f \"$t\" \"$f\" || {{ rm -f \"$t\"; exit 1; }}' _ {quoted}"
            )
        }
        RemoteProbe::ClearRemoteEnv => format!(
            "/bin/sh -c 'PATH=\"/usr/bin:/bin${{PATH:+:$PATH}}\"; f=\"$HOME/.ssh/environment\"; [ -f \"$f\" ] || exit 0; t=\"$HOME/.ssh/.environment.td.$$\"; : > \"$t\" || exit 1; skip=0; while IFS= read -r line || [ -n \"$line\" ]; do case \"$line\" in \"{REMOTE_ENV_BEGIN}\") skip=1 ;; \"{REMOTE_ENV_END}\") skip=0 ;; *) [ \"$skip\" -eq 0 ] && printf \"%s\\n\" \"$line\" >> \"$t\" ;; esac; done < \"$f\"; if [ -s \"$t\" ]; then chmod 600 \"$t\" && mv -f \"$t\" \"$f\" || {{ rm -f \"$t\"; exit 1; }}; else rm -f \"$t\" \"$f\"; fi'"
        ),
        RemoteProbe::InspectRemoteEnv => format!(
            "/bin/sh -c 'PATH=\"/usr/sbin:/sbin:/usr/bin:/bin${{PATH:+:$PATH}}\"; printf \"TD_ENV_START\\n\"; printf \"HTTP_PROXY=%s\\nHTTPS_PROXY=%s\\nALL_PROXY=%s\\nNO_PROXY=%s\\n\" \"${{http_proxy:-${{HTTP_PROXY:-}}}}\" \"${{https_proxy:-${{HTTPS_PROXY:-}}}}\" \"${{all_proxy:-${{ALL_PROXY:-}}}}\" \"${{no_proxy:-${{NO_PROXY:-}}}}\"; f=\"$HOME/.ssh/environment\"; if [ -f \"$f\" ]; then printf \"ENV_FILE_EXISTS=1\\n\"; mg=0; while IFS= read -r l || [ -n \"$l\" ]; do [ \"$l\" = \"{REMOTE_ENV_BEGIN}\" ] && mg=1; done < \"$f\"; printf \"ENV_FILE_MANAGED=%s\\n\" \"$mg\"; else printf \"ENV_FILE_EXISTS=0\\nENV_FILE_MANAGED=0\\n\"; fi; if [ \"$(id -u)\" -eq 0 ] || (command -v sudo >/dev/null 2>&1 && sudo -n true 2>/dev/null); then printf \"CAN_CONFIGURE_SSHD=1\\n\"; else printf \"CAN_CONFIGURE_SSHD=0\\n\"; fi; printf \"TD_SSHD_T\\n\"; (sshd -T 2>/dev/null || /usr/sbin/sshd -T 2>/dev/null || true); printf \"TD_SSHD_CFG\\n\"; for cfg in /etc/ssh/sshd_config.d/*.conf /etc/ssh/sshd_config; do [ -r \"$cfg\" ] && printf \"TD_CFG_FILE\\n\" && cat \"$cfg\"; done; printf \"TD_ENV_END\\n\"'"
        ),
        RemoteProbe::EnablePermitUserEnvironment => String::from(
            "/bin/sh -c 'PATH=\"/usr/sbin:/sbin:/usr/bin:/bin${PATH:+:$PATH}\"; \
             if [ \"$(id -u)\" -eq 0 ]; then S=\"\"; \
             elif command -v sudo >/dev/null 2>&1 && sudo -n true 2>/dev/null; then S=\"sudo -n\"; \
             else exit 13; fi; \
             cfg=\"/etc/ssh/sshd_config\"; \
             bak=\"/etc/ssh/sshd_config.bak.tunneldesk\"; \
             tmp=\"/etc/ssh/sshd_config.tunneldesk.tmp.$$\"; \
             [ -f \"$cfg\" ] || exit 2; \
             [ -f \"$bak\" ] || $S cp \"$cfg\" \"$bak\" || exit 3; \
             ($S awk '\\''BEGIN{done=0} /^[[:space:]]*#?[[:space:]]*PermitUserEnvironment([[:space:]]|$)/ && !done {print \"PermitUserEnvironment yes\"; done=1; next} {print} END{if(!done) print \"PermitUserEnvironment yes\"}'\\'' \"$cfg\" | $S tee \"$tmp\" >/dev/null && [ -s \"$tmp\" ] && $S chmod 600 \"$tmp\" && $S mv -f \"$tmp\" \"$cfg\") || { $S rm -f \"$tmp\"; exit 4; }; \
             if ! $S sshd -t >/dev/null 2>&1; then \
               $S cp \"$bak\" \"$cfg\" >/dev/null 2>&1 || true; \
               exit 5; \
             fi; \
             if $S systemctl reload sshd >/dev/null 2>&1 || \
                $S systemctl reload ssh >/dev/null 2>&1 || \
                $S service ssh reload >/dev/null 2>&1 || \
                $S launchctl kickstart -k system/com.openssh.sshd >/dev/null 2>&1; then \
               exit 0; \
             fi; \
             P=\"$(cat /run/sshd.pid /var/run/sshd.pid 2>/dev/null | head -n 1)\"; \
             if [ -n \"$P\" ] && $S kill -HUP \"$P\" >/dev/null 2>&1; then \
               exit 0; \
             fi; \
             $S pkill -HUP -x sshd >/dev/null 2>&1 || exit 6'"
        ),
        RemoteProbe::InstallAuthorizedKey { public_key } => {
            let quoted = shell_quote(public_key.trim()).unwrap_or_else(|| "''".to_owned());
            String::from(
                "/bin/sh -c 'PATH=\"/usr/bin:/bin${PATH:+:$PATH}\"; umask 077; k=\"$1\"; [ -n \"$k\" ] || exit 1; d=\"$HOME/.ssh\"; f=\"$d/authorized_keys\"; mkdir -p \"$d\" && chmod 700 \"$d\" || exit 1; [ -f \"$f\" ] || : > \"$f\" || exit 1; chmod 600 \"$f\" || exit 1; found=0; while IFS= read -r l || [ -n \"$l\" ]; do [ \"$l\" = \"$k\" ] && found=1; done < \"$f\"; if [ \"$found\" -eq 1 ]; then printf \"EXISTS\\n\"; else if [ -s \"$f\" ] && [ -n \"$(tail -c 1 \"$f\" 2>/dev/null)\" ]; then printf \"\\n\" >> \"$f\"; fi; printf \"%s\\n\" \"$k\" >> \"$f\" && chmod 600 \"$f\" && printf \"ADDED\\n\"; fi' _ ",
            ) + &quoted
        }
        RemoteProbe::Fixture(port) => format!(
            "curl -q --silent --show-error --fail --max-time 10 --noproxy '*' http://127.0.0.1:{port}/"
        ),
    }
}

pub(crate) fn parse_remote_env_inspection(
    output: &str,
    expected_port: u16,
) -> Option<RemoteEnvInspection> {
    let (_, body) = output.split_once("TD_ENV_START\n")?;
    let (body, _) = body.split_once("TD_ENV_END\n")?;
    let (header, rest) = body.split_once("TD_SSHD_T\n")?;
    let (sshd_t, sshd_cfg) = rest.split_once("TD_SSHD_CFG\n")?;

    let mut http_proxy = None;
    let mut https_proxy = None;
    let mut all_proxy = None;
    let mut active_no_proxy = None;
    let mut env_file_exists = false;
    let mut env_file_managed = false;
    let mut can_configure_sshd = false;

    for line in header.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let trimmed = value.trim();
        let non_empty = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        match key {
            "HTTP_PROXY" => http_proxy = non_empty,
            "HTTPS_PROXY" => https_proxy = non_empty,
            "ALL_PROXY" => all_proxy = non_empty,
            "NO_PROXY" => active_no_proxy = non_empty,
            "ENV_FILE_EXISTS" => env_file_exists = trimmed == "1",
            "ENV_FILE_MANAGED" => env_file_managed = trimmed == "1",
            "CAN_CONFIGURE_SSHD" => can_configure_sshd = trimmed == "1",
            _ => {}
        }
    }

    let mut permit_user_environment = SshdDirectiveState::Unknown;
    let mut use_pam = SshdDirectiveState::Unknown;
    for line in sshd_t.lines() {
        let mut parts = line.split_ascii_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(value) = parts.next() else {
            continue;
        };
        if key.eq_ignore_ascii_case("permituserenvironment") {
            permit_user_environment = parse_sshd_bool(value);
        } else if key.eq_ignore_ascii_case("usepam") {
            use_pam = parse_sshd_bool(value);
        }
    }

    if permit_user_environment == SshdDirectiveState::Unknown || use_pam == SshdDirectiveState::Unknown {
        let mut in_match = false;
        let mut saw_cfg_file = false;
        for line in sshd_cfg.lines() {
            let trimmed = line.trim();
            if trimmed == "TD_CFG_FILE" {
                saw_cfg_file = true;
                in_match = false;
                continue;
            }
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let code = trimmed.split('#').next().unwrap_or_default().trim();
            let mut parts = code.split_ascii_whitespace();
            let Some(key) = parts.next() else {
                continue;
            };
            if key.eq_ignore_ascii_case("match") {
                in_match = true;
                continue;
            }
            if in_match {
                continue;
            }
            let Some(value) = parts.next() else {
                continue;
            };
            if permit_user_environment == SshdDirectiveState::Unknown
                && key.eq_ignore_ascii_case("permituserenvironment")
            {
                permit_user_environment = parse_sshd_bool(value);
            } else if use_pam == SshdDirectiveState::Unknown && key.eq_ignore_ascii_case("usepam") {
                use_pam = parse_sshd_bool(value);
            }
        }
        // OpenSSH defaults PermitUserEnvironment to "no" when omitted or commented out.
        if permit_user_environment == SshdDirectiveState::Unknown && saw_cfg_file {
            permit_user_environment = SshdDirectiveState::Disabled;
        }
    }

    let effective_for_port = [&https_proxy, &http_proxy, &all_proxy]
        .into_iter()
        .flatten()
        .any(|value| proxy_url_matches_port(value, expected_port));
    let active_proxy_env = https_proxy.or(http_proxy).or(all_proxy);

    Some(RemoteEnvInspection {
        env_file_exists,
        env_file_managed,
        permit_user_environment,
        use_pam,
        active_proxy_env,
        active_no_proxy,
        effective_for_port,
        can_configure_sshd,
    })
}

fn parse_sshd_bool(value: &str) -> SshdDirectiveState {
    if value.eq_ignore_ascii_case("yes") {
        SshdDirectiveState::Enabled
    } else if value.eq_ignore_ascii_case("no") {
        SshdDirectiveState::Disabled
    } else {
        SshdDirectiveState::Unknown
    }
}

fn proxy_url_matches_port(proxy: &str, expected_port: u16) -> bool {
    let Ok(parsed) = url::Url::parse(proxy) else {
        return false;
    };
    matches!(
        parsed.host_str(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    ) && parsed.port() == Some(expected_port)
}

pub(super) async fn run_probe(
    handle: &client::Handle<PinnedHandler>,
    probe: RemoteProbe<'_>,
    stop: &CancellationToken,
) -> Result<ExecOutput, ProbeOutcome> {
    run_probe_until(handle, probe, stop, Instant::now() + PROBE_TIMEOUT).await
}

async fn run_probe_until(
    handle: &client::Handle<PinnedHandler>,
    probe: RemoteProbe<'_>,
    stop: &CancellationToken,
    deadline: Instant,
) -> Result<ExecOutput, ProbeOutcome> {
    let stdout_limit = match &probe {
        RemoteProbe::Listener(check, _) if !matches!(check.format, ListenerFormat::SsFiltered) => {
            LISTENER_TABLE_LIMIT
        }
        RemoteProbe::InspectRemoteEnv => LISTENER_TABLE_LIMIT,
        _ => OUTPUT_LIMIT,
    };
    let channel = tokio::select! {
        biased;
        _ = stop.cancelled() => return Err(ProbeOutcome::Cancelled),
        result = timeout_at(deadline, handle.channel_open_session()) => {
            result.map_err(|_| ProbeOutcome::TimedOut)?.map_err(|_| ProbeOutcome::ExecUnavailable)?
        }
    };
    let (mut read, write) = channel.split();
    let exec = async {
        write
            .exec(true, command(probe))
            .await
            .map_err(|_| ProbeOutcome::ExecUnavailable)?;
        let mut stdout = Vec::new();
        let mut stderr_len = 0;
        let mut exit = None;
        while let Some(message) = read.wait().await {
            match message {
                ChannelMsg::Data { data } => {
                    if stdout.len() + data.len() > stdout_limit {
                        return Err(ProbeOutcome::InvalidOutput);
                    }
                    stdout.extend_from_slice(&data);
                }
                ChannelMsg::ExtendedData { data, .. } => {
                    stderr_len += data.len();
                    if stderr_len > OUTPUT_LIMIT {
                        return Err(ProbeOutcome::InvalidOutput);
                    }
                }
                ChannelMsg::ExitStatus { exit_status } => exit = Some(exit_status),
                ChannelMsg::Failure => return Err(ProbeOutcome::ExecUnavailable),
                ChannelMsg::ExitSignal { .. } => return Err(ProbeOutcome::InvalidOutput),
                ChannelMsg::Close => break,
                _ => {}
            }
        }
        Ok(ExecOutput {
            stdout,
            exit,
            stderr_len,
        })
    };
    let result = tokio::select! {
        biased;
        _ = stop.cancelled() => Err(ProbeOutcome::Cancelled),
        result = timeout_at(deadline, exec) => result.unwrap_or(Err(ProbeOutcome::TimedOut)),
    };
    if result.is_err() {
        let _ = timeout(Duration::from_secs(2), write.close()).await;
    }
    result
}

pub(super) async fn run_script_capture(
    handle: &client::Handle<PinnedHandler>,
    script: String,
    timeout_dur: Duration,
    max_bytes: usize,
    stop: &CancellationToken,
) -> Result<ExecOutput, ProbeOutcome> {
    let deadline = Instant::now() + timeout_dur;
    let channel = tokio::select! {
        biased;
        _ = stop.cancelled() => return Err(ProbeOutcome::Cancelled),
        result = timeout_at(deadline, handle.channel_open_session()) => {
            result.map_err(|_| ProbeOutcome::TimedOut)?.map_err(|_| ProbeOutcome::ExecUnavailable)?
        }
    };
    let (mut read, write) = channel.split();
    let exec = async {
        write
            .exec(true, script)
            .await
            .map_err(|_| ProbeOutcome::ExecUnavailable)?;
        let mut stdout = Vec::new();
        let mut stderr_len = 0;
        let mut exit = None;
        while let Some(message) = read.wait().await {
            match message {
                ChannelMsg::Data { data } => {
                    if stdout.len() + data.len() > max_bytes {
                        return Err(ProbeOutcome::InvalidOutput);
                    }
                    stdout.extend_from_slice(&data);
                }
                ChannelMsg::ExtendedData { data, .. } => {
                    stderr_len += data.len();
                    if stderr_len > OUTPUT_LIMIT {
                        return Err(ProbeOutcome::InvalidOutput);
                    }
                }
                ChannelMsg::ExitStatus { exit_status } => exit = Some(exit_status),
                ChannelMsg::Failure => return Err(ProbeOutcome::ExecUnavailable),
                ChannelMsg::ExitSignal { .. } => return Err(ProbeOutcome::InvalidOutput),
                ChannelMsg::Close => break,
                _ => {}
            }
        }
        Ok(ExecOutput {
            stdout,
            exit,
            stderr_len,
        })
    };
    let result = tokio::select! {
        biased;
        _ = stop.cancelled() => Err(ProbeOutcome::Cancelled),
        result = timeout_at(deadline, exec) => result.unwrap_or(Err(ProbeOutcome::TimedOut)),
    };
    if result.is_err() {
        let _ = timeout(Duration::from_secs(2), write.close()).await;
    }
    result
}

fn drain_lines<F>(buf: &mut Vec<u8>, chunk: &[u8], on_line: &mut F)
where
    F: FnMut(String),
{
    const MAX_PARTIAL: usize = 8192;
    for &byte in chunk {
        if byte == b'\n' || byte == b'\r' {
            if !buf.is_empty() {
                let raw = String::from_utf8_lossy(buf);
                let clean = crate::remote_tools::strip_ansi(&raw);
                let trimmed = clean.trim_end();
                if !trimmed.is_empty() {
                    on_line(trimmed.to_owned());
                }
                buf.clear();
            }
        } else if buf.len() < MAX_PARTIAL {
            buf.push(byte);
        }
    }
}

fn flush_line<F>(buf: &mut Vec<u8>, on_line: &mut F)
where
    F: FnMut(String),
{
    if !buf.is_empty() {
        let raw = String::from_utf8_lossy(buf);
        let clean = crate::remote_tools::strip_ansi(&raw);
        let trimmed = clean.trim_end();
        if !trimmed.is_empty() {
            on_line(trimmed.to_owned());
        }
        buf.clear();
    }
}

pub(crate) async fn stream_exec_channel<F>(
    channel: russh::Channel<client::Msg>,
    script: String,
    timeout_dur: Duration,
    stop: &CancellationToken,
    mut on_line: F,
) -> Result<u32, String>
where
    F: FnMut(String),
{
    let deadline = Instant::now() + timeout_dur;
    let (mut read, write) = channel.split();
    let exec = async {
        write
            .exec(true, script)
            .await
            .map_err(|_| "Failed to execute remote install script".to_owned())?;
        let mut stdout_buf = Vec::new();
        let mut stderr_buf = Vec::new();
        let mut exit_code: Option<u32> = None;
        while let Some(message) = read.wait().await {
            match message {
                ChannelMsg::Data { data } => {
                    drain_lines(&mut stdout_buf, &data, &mut on_line);
                }
                ChannelMsg::ExtendedData { data, .. } => {
                    drain_lines(&mut stderr_buf, &data, &mut on_line);
                }
                ChannelMsg::ExitStatus { exit_status } => exit_code = Some(exit_status),
                ChannelMsg::Failure => {
                    return Err("Remote shell rejected exec request".to_owned());
                }
                ChannelMsg::ExitSignal { signal_name, .. } => {
                    return Err(format!("Remote command terminated by signal {signal_name:?}"));
                }
                ChannelMsg::Close => break,
                _ => {}
            }
        }
        flush_line(&mut stdout_buf, &mut on_line);
        flush_line(&mut stderr_buf, &mut on_line);
        exit_code.ok_or_else(|| "Remote command closed without exit status".to_owned())
    };
    let result = tokio::select! {
        biased;
        _ = stop.cancelled() => Err("Cancelled".to_owned()),
        res = timeout_at(deadline, exec) => res.unwrap_or_else(|_| Err("Timed out".to_owned())),
    };
    if result.is_err() {
        let _ = timeout(Duration::from_secs(2), write.close()).await;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_keeps_values_in_one_shell_argument() {
        assert_eq!(shell_quote("a'b").as_deref(), Some("'a'\\''b'"));
        assert_eq!(shell_quote("bad\nargument"), None);
        assert_eq!(shell_quote("bad\0argument"), None);
    }

    #[test]
    fn ss_checks_every_binding_for_the_requested_port() {
        let port = 17892;
        let format = ListenerFormat::SsFiltered;
        let loopback = "LISTEN 0 128 127.0.0.1:17892 0.0.0.0:*";
        for address in ["0.0.0.0", "[::]", "::1", "*", "10.1.3.100"] {
            let mixed = format!("{loopback}\nLISTEN 0 128 {address}:{port} *:*");
            assert_eq!(
                format.parse(&mixed, port),
                Some(ListenerBindings::OtherAddress)
            );
        }
        assert_eq!(
            format.parse(loopback, port),
            Some(ListenerBindings::Ipv4Loopback)
        );
        assert_eq!(
            format.parse(loopback, 17893),
            Some(ListenerBindings::Absent)
        );
        assert_eq!(format.parse("", port), Some(ListenerBindings::Absent));
        assert_eq!(format.parse(&format!("{loopback}\nunexpected"), port), None);
        assert_eq!(
            format.parse("not-a-socket 0 0 127.0.0.1:17892 ignored", port),
            None
        );
    }

    #[test]
    fn netstat_requires_its_header_and_checks_ipv6_and_ipv4() {
        let port = 17892;
        let format = ListenerFormat::Netstat;
        let header = "Active Internet connections (only servers)\nProto Recv-Q Send-Q Local Address Foreign Address State\n";
        let local = "tcp 0 0 127.0.0.1:17892 0.0.0.0:* LISTEN\n";
        let tcp6 = format!("\n{TCP6_TABLE_MARKER}\nsl local_address remote_address st\n");
        let address = "00000000000000000000000000000000";
        let wildcard = format!("0: {address}:{port:04X} {address}:0000 0A\n");
        let established = format!("1: {address}:{port:04X} {address}:1234 01\n");
        assert_eq!(format.parse("", port), None);
        assert_eq!(format.parse(local, port), None);
        assert_eq!(format.parse(&format!("{header}{local}"), port), None);
        assert_eq!(
            format.parse(&format!("{header}{tcp6}"), port),
            Some(ListenerBindings::Absent)
        );
        assert_eq!(
            format.parse(&format!("{header}{local}{tcp6}{established}"), port),
            Some(ListenerBindings::Ipv4Loopback)
        );
        assert_eq!(
            format.parse(&format!("{header}{local}{tcp6}{wildcard}"), port),
            Some(ListenerBindings::OtherAddress)
        );
        assert_eq!(
            format.parse(&format!("{header}{local}{tcp6}truncated"), port),
            None
        );
        let tcp6_absent = format!("\n{TCP6_TABLE_MARKER}\n{TCP6_ABSENT_MARKER}\n");
        assert_eq!(
            format.parse(&format!("{header}{local}{tcp6_absent}"), port),
            Some(ListenerBindings::Ipv4Loopback)
        );
    }

    #[test]
    fn proc_net_parses_ipv4_and_ipv6_tables_and_handles_missing_tcp6() {
        let port = 17892;
        let format = ListenerFormat::ProcNet;
        let tcp4_header = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";
        let loopback = format!(
            "   0: 0100007F:{port:04X} 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1000 0 12345\n"
        );
        let wildcard = format!(
            "   1: 00000000:{port:04X} 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1000 0 12346\n"
        );
        let established = format!(
            "   2: 00000000:{port:04X} 0100007F:C350 01 00000000:00000000 00:00000000 00000000 1000 0 12347\n"
        );
        let other_port = "   3: 00000000:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000 0 0 12348\n";
        let tcp6_empty = format!("\n{TCP6_TABLE_MARKER}\nsl local_address remote_address st\n");
        let tcp6_absent = format!("\n{TCP6_TABLE_MARKER}\n{TCP6_ABSENT_MARKER}\n");
        let ipv6_addr = "00000000000000000000000000000000";
        let tcp6_listen = format!("0: {ipv6_addr}:{port:04X} {ipv6_addr}:0000 0A\n");

        assert_eq!(format.parse("", port), None);
        assert_eq!(
            format.parse(&format!("{tcp4_header}{other_port}{tcp6_empty}"), port),
            Some(ListenerBindings::Absent)
        );
        assert_eq!(
            format.parse(
                &format!("{tcp4_header}{loopback}{established}{other_port}{tcp6_empty}"),
                port
            ),
            Some(ListenerBindings::Ipv4Loopback)
        );
        assert_eq!(
            format.parse(&format!("{tcp4_header}{loopback}{tcp6_absent}"), port),
            Some(ListenerBindings::Ipv4Loopback)
        );
        assert_eq!(
            format.parse(
                &format!("{tcp4_header}{loopback}{wildcard}{tcp6_empty}"),
                port
            ),
            Some(ListenerBindings::OtherAddress)
        );
        assert_eq!(
            format.parse(
                &format!("{tcp4_header}{loopback}{tcp6_empty}{tcp6_listen}"),
                port
            ),
            Some(ListenerBindings::OtherAddress)
        );
        assert_eq!(
            format.parse(&format!("{tcp4_header}truncated{tcp6_empty}"), port),
            None
        );
    }

    #[test]
    fn remote_env_inspection_parses_sshd_t_and_cfg_fallback() {
        let sshd_t_output = "\
TD_ENV_START
HTTP_PROXY=http://127.0.0.1:17892
HTTPS_PROXY=http://127.0.0.1:17892
ALL_PROXY=
NO_PROXY=localhost,127.0.0.1,::1
ENV_FILE_EXISTS=1
ENV_FILE_MANAGED=1
TD_SSHD_T
permituserenvironment yes
usepam no
TD_SSHD_CFG
TD_ENV_END
";
        let parsed = parse_remote_env_inspection(sshd_t_output, 17892).unwrap();
        assert!(parsed.env_file_exists);
        assert!(parsed.env_file_managed);
        assert_eq!(parsed.permit_user_environment, SshdDirectiveState::Enabled);
        assert_eq!(parsed.use_pam, SshdDirectiveState::Disabled);
        assert_eq!(
            parsed.active_proxy_env.as_deref(),
            Some("http://127.0.0.1:17892")
        );
        assert!(parsed.effective_for_port);
        assert!(!parse_remote_env_inspection(sshd_t_output, 1789).unwrap().effective_for_port);

        let cfg_fallback = "\
TD_ENV_START
HTTP_PROXY=
HTTPS_PROXY=
ALL_PROXY=
NO_PROXY=
ENV_FILE_EXISTS=0
ENV_FILE_MANAGED=0
TD_SSHD_T
TD_SSHD_CFG
TD_CFG_FILE
#PermitUserEnvironment yes
UsePAM no
Match User root
PermitUserEnvironment yes
TD_CFG_FILE
PermitUserEnvironment no
TD_ENV_END
";
        let parsed = parse_remote_env_inspection(cfg_fallback, 17892).unwrap();
        assert!(!parsed.env_file_exists);
        assert!(!parsed.env_file_managed);
        assert_eq!(parsed.permit_user_environment, SshdDirectiveState::Disabled);
        assert_eq!(parsed.use_pam, SshdDirectiveState::Disabled);
        assert!(!parsed.effective_for_port);
        assert!(!parsed.can_configure_sshd);

        let omitted_directive = "\
TD_ENV_START
HTTP_PROXY=
HTTPS_PROXY=
ALL_PROXY=
NO_PROXY=
ENV_FILE_EXISTS=1
ENV_FILE_MANAGED=1
CAN_CONFIGURE_SSHD=1
TD_SSHD_T
TD_SSHD_CFG
TD_CFG_FILE
#PermitUserEnvironment no
UsePAM yes
TD_ENV_END
";
        let parsed = parse_remote_env_inspection(omitted_directive, 17892).unwrap();
        assert_eq!(parsed.permit_user_environment, SshdDirectiveState::Disabled);
        assert_eq!(parsed.use_pam, SshdDirectiveState::Enabled);
        assert!(parsed.can_configure_sshd);
        assert!(parse_remote_env_inspection("truncated", 17892).is_none());
    }

    #[test]
    fn enable_permit_user_environment_command_has_valid_shell_quoting() {
        let cmd = command(RemoteProbe::EnablePermitUserEnvironment);
        assert!(
            cmd.contains("awk '\\''BEGIN{done=0}"),
            "expected shell-escaped single quotes in awk script, got: {cmd}"
        );
        assert!(
            !cmd.contains("'''"),
            "unexpected unescaped triple single quotes in command: {cmd}"
        );
        #[cfg(unix)]
        {
            let status = std::process::Command::new("/bin/sh")
                .arg("-n")
                .arg("-c")
                .arg(&cmd)
                .status()
                .expect("run /bin/sh -n");
            assert!(status.success(), "outer shell syntax check failed for: {cmd}");
        }
    }
}
