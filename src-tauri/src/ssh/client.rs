use std::{future::Future, net::SocketAddr, sync::Arc, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use russh::{ChannelMsg, Disconnect, client};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use super::{Authentication, auth::authenticate, forwarding::Forwarding, handler::PinnedHandler};

const LOOPBACK: &str = "127.0.0.1";
const NETWORK_TIMEOUT: Duration = Duration::from_secs(15);
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_OUTPUT: usize = 16 * 1024;

#[derive(Clone, Copy)]
pub enum ProxyProtocol {
    Http,
    Socks5,
}

#[derive(Clone, Copy)]
pub enum ProbeTarget {
    Example,
    OpenAiApi,
}

pub struct SshSession {
    handle: client::Handle<PinnedHandler>,
    forwarding: Arc<Forwarding>,
    stop: CancellationToken,
    remote_port: Option<u16>,
}

impl SshSession {
    pub async fn connect(
        address: (&str, u16),
        username: &str,
        fingerprint: String,
        auth: Authentication,
        target: SocketAddr,
        stop: CancellationToken,
    ) -> Result<Self> {
        ensure!(
            target.ip().is_loopback() && target.port() != 0,
            "Local target must be a loopback address with a port"
        );
        ensure!(
            fingerprint.starts_with("SHA256:"),
            "An independently verified SHA256 host fingerprint is required"
        );
        let forwarding = Arc::new(Forwarding::new(target));
        let config = client::Config {
            keepalive_interval: Some(Duration::from_secs(15)),
            keepalive_max: 3,
            ..Default::default()
        };
        let handshake = async {
            client::connect(
                Arc::new(config),
                address,
                PinnedHandler {
                    fingerprint,
                    forwarding: Arc::clone(&forwarding),
                },
            )
            .await
            .context("SSH handshake or host fingerprint verification failed")
        };
        let handle = run_bounded(&stop, "SSH connection", handshake).await?;
        let mut session = Self {
            handle,
            forwarding,
            stop,
            remote_port: None,
        };
        let authentication = authenticate(&mut session.handle, username, auth);
        if let Err(error) = run_bounded(&session.stop, "SSH authentication", authentication).await {
            let _ = session.close().await;
            return Err(error);
        }
        Ok(session)
    }

    pub async fn request_remote_forward(&mut self, port: u16) -> Result<u16> {
        ensure!(
            self.remote_port.is_none(),
            "A remote listener is already registered"
        );
        ensure!(
            port == 0 || port >= 1024,
            "Remote port must be zero (automatic) or at least 1024"
        );
        let request = async {
            self.handle
                .tcpip_forward(LOOPBACK, u32::from(port))
                .await
                .context("Server did not accept the remote forwarding request")
        };
        let allocated = run_bounded(&self.stop, "Remote forwarding request", request).await?;
        let port = if port == 0 {
            u16::try_from(allocated)?
        } else {
            port
        };
        ensure!(port >= 1024, "Server returned an invalid forwarded port");
        self.remote_port = Some(port);
        let binding = self.read_remote_bindings(port, &self.stop).await?;
        ensure!(
            only_ipv4_loopback(&binding, port),
            "Remote listener is missing or is not confined to IPv4 loopback; forwarding disabled"
        );
        self.forwarding.enable(port);
        Ok(port)
    }

    pub async fn probe_https(&self, protocol: ProxyProtocol, target: ProbeTarget) -> Result<u16> {
        let port = self.remote_port.context("No active remote listener")?;
        let scheme = match protocol {
            ProxyProtocol::Http => "http",
            ProxyProtocol::Socks5 => "socks5h",
        };
        let url = match target {
            ProbeTarget::Example => "https://example.com/",
            ProbeTarget::OpenAiApi => "https://api.openai.com/v1/models",
        };
        let command = format!(
            "curl -q --silent --show-error --max-time 10 --noproxy '' --proxy {scheme}://{LOOPBACK}:{port} --output /dev/null --write-out '%{{http_code}}' {url}"
        );
        let output = self.run_command(&command, &self.stop).await?;
        let status: u16 = output
            .trim()
            .parse()
            .context("No valid HTTP status returned")?;
        ensure!((100..=599).contains(&status), "Invalid HTTP status");
        Ok(status)
    }

    pub async fn verify_fixture(&self, expected_body: &str) -> Result<()> {
        let port = self.remote_port.context("No active remote listener")?;
        let command = format!(
            "curl -q --silent --show-error --fail --max-time 10 --noproxy '*' http://{LOOPBACK}:{port}/"
        );
        let output = self.run_command(&command, &self.stop).await?;
        ensure!(
            output == expected_body,
            "Response from the local fixture did not match"
        );
        Ok(())
    }

    pub fn accepted_channels(&self) -> usize {
        self.forwarding.accepted()
    }

    pub async fn close(mut self) -> Result<()> {
        self.forwarding.disable();
        let release = self.cancel_and_verify_listener().await;
        let disconnect = timeout(
            CLEANUP_TIMEOUT,
            self.handle
                .disconnect(Disconnect::ByApplication, "Probe finished", ""),
        )
        .await;
        let drain = timeout(CLEANUP_TIMEOUT, self.forwarding.wait_for_tasks()).await;
        release?;
        disconnect.context("SSH disconnect timed out")??;
        drain.context("Forwarding tasks did not stop before the deadline")?;
        let transport = timeout(CLEANUP_TIMEOUT, &mut self.handle)
            .await
            .context("SSH transport did not shut down")?;
        // russh reports Disconnect even when it processed our own Disconnect message.
        match transport {
            Ok(()) | Err(russh::Error::Disconnect) => Ok(()),
            Err(error) => Err(anyhow::Error::from(error).context("SSH transport cleanup failed")),
        }
    }

    async fn cancel_and_verify_listener(&mut self) -> Result<()> {
        let Some(port) = self.remote_port.take() else {
            return Ok(());
        };
        let cancel_and_verify = async {
            self.handle
                .cancel_tcpip_forward(LOOPBACK, u32::from(port))
                .await
                .context("Remote forwarding cancellation failed")?;
            let output = self
                .read_remote_bindings(port, &CancellationToken::new())
                .await?;
            ensure!(
                output.trim().is_empty(),
                "A listener is still present on the test port after cancellation"
            );
            Ok(())
        };
        timeout(CLEANUP_TIMEOUT, cancel_and_verify)
            .await
            .context("Could not confirm remote listener release before the deadline")?
    }

    async fn read_remote_bindings(&self, port: u16, stop: &CancellationToken) -> Result<String> {
        self.run_command(&format!("LC_ALL=C ss -nltH 'sport = :{port}'"), stop)
            .await
    }

    async fn run_command(&self, command: &str, stop: &CancellationToken) -> Result<String> {
        let channel = run_bounded(stop, "Opening inspection channel", async {
            self.handle
                .channel_open_session()
                .await
                .context("Opening SSH session channel failed")
        })
        .await?;
        let (mut read, write) = channel.split();
        let exec = async {
            write
                .exec(true, command)
                .await
                .context("Remote inspection command could not start")?;
            let mut output = Vec::new();
            let mut status = None;
            while let Some(message) = read.wait().await {
                match message {
                    ChannelMsg::Data { data } => {
                        ensure!(
                            output.len() + data.len() <= MAX_OUTPUT,
                            "Remote inspection exceeded its output limit"
                        );
                        output.extend_from_slice(&data);
                    }
                    ChannelMsg::ExitStatus { exit_status } => status = Some(exit_status),
                    ChannelMsg::ExitSignal { .. } => bail!("Remote inspection was terminated"),
                    ChannelMsg::Close => break,
                    _ => {}
                }
            }
            ensure!(
                status == Some(0),
                "Remote inspection failed (exit status {status:?})"
            );
            String::from_utf8(output).context("Remote inspection did not return UTF-8")
        };
        let result = run_bounded(stop, "Remote inspection", exec).await;
        if result.is_err() {
            let _ = timeout(CLEANUP_TIMEOUT, write.close()).await;
        }
        result
    }
}

impl Drop for SshSession {
    fn drop(&mut self) {
        self.forwarding.disable();
    }
}

fn only_ipv4_loopback(output: &str, port: u16) -> bool {
    let mut lines = output.lines().filter(|line| !line.trim().is_empty());
    let expected = format!("{LOOPBACK}:{port}");
    let valid_line = |line: &str| line.split_ascii_whitespace().nth(3) == Some(expected.as_str());
    lines.next().is_some_and(valid_line) && lines.all(valid_line)
}

async fn run_bounded<T>(
    stop: &CancellationToken,
    stage: &str,
    job: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! {
        biased;
        _ = stop.cancelled() => bail!("{stage} cancelled"),
        result = timeout(NETWORK_TIMEOUT, job) => result.with_context(|| format!("{stage} timed out"))?,
    }
}

#[cfg(test)]
mod tests {
    use super::only_ipv4_loopback;

    #[test]
    fn listener_verification_fails_closed() {
        let port = 17892;
        let expected = "LISTEN 0 128 127.0.0.1:17892 0.0.0.0:*";
        assert!(only_ipv4_loopback(expected, port));
        assert!(!only_ipv4_loopback("", port));
        assert!(!only_ipv4_loopback(expected, 17893));
        let public = "LISTEN 0 128 0.0.0.0:17892 0.0.0.0:*";
        assert!(!only_ipv4_loopback(public, port));
        assert!(!only_ipv4_loopback(&format!("{expected}\n{public}"), port));
    }
}
