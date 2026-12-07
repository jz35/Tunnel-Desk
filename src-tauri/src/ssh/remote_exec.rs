use std::{net::IpAddr, time::Duration};

use russh::{ChannelMsg, client};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_util::sync::CancellationToken;

use super::{ProxyProtocol, handler::PinnedHandler};
use crate::diagnostics::{DiagnosticTarget, ProbeOutcome};

const OUTPUT_LIMIT: usize = 16 * 1024;
const LISTENER_TABLE_LIMIT: usize = 256 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const TCP6_TABLE_MARKER: &str = "TUNNELDESK_TCP6";

pub(super) enum RemoteProbe<'a> {
    Listener(ListenerCheck, u16),
    Https {
        protocol: ProxyProtocol,
        port: u16,
        target: &'a DiagnosticTarget,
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
        let table = if matches!(self, Self::Netstat) {
            // netstat can exit successfully even when /proc/net/tcp6 could not be opened.
            let (table, tcp6) = output.split_once(&format!("\n{TCP6_TABLE_MARKER}\n"))?;
            if tcp6_has_listener(tcp6, port)? {
                return Some(ListenerBindings::OtherAddress);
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
            Self::Netstat => return None,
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

fn tcp6_has_listener(output: &str, port: u16) -> Option<bool> {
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
                     {{ PATH=/usr/bin:/bin cat /proc/net/tcp6 || exit 125; }}"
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
        RemoteProbe::Fixture(port) => format!(
            "curl -q --silent --show-error --fail --max-time 10 --noproxy '*' http://127.0.0.1:{port}/"
        ),
    }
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
    }
}
