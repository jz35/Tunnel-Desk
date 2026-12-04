use std::time::Duration;

use russh::{ChannelMsg, client};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_util::sync::CancellationToken;

use super::{ProxyProtocol, handler::PinnedHandler};
use crate::diagnostics::{DiagnosticTarget, ProbeOutcome};

const OUTPUT_LIMIT: usize = 16 * 1024;

pub(super) enum RemoteProbe<'a> {
    Listener(u16),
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
        RemoteProbe::Listener(port) => format!("LC_ALL=C ss -nltH 'sport = :{port}'"),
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
    let deadline = Instant::now() + Duration::from_secs(15);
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
                    if stdout.len() + data.len() > OUTPUT_LIMIT {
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
        Ok(ExecOutput { stdout, exit })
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
}
