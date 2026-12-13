use std::{
    collections::VecDeque,
    net::SocketAddr,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::Serialize;
use tokio::{
    io::AsyncReadExt,
    net::{TcpStream, lookup_host},
    process::Command,
    sync::{broadcast, watch},
    time::{Instant, timeout},
};
use tokio_util::sync::CancellationToken;
use url::Url;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult, ErrorCode},
    host_keys::{HostKeyContext, cancelled},
    models::{AppSettings, ProxyConfig, ProxyProtocol},
};

pub type RunId = Uuid;
const HISTORY_SIZE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProbeOutcome {
    Success,
    Redirect,
    TargetRejected,
    TargetError,
    ProxyUnavailable,
    NetworkOrProxy,
    TlsFailure,
    TimedOut,
    ToolUnavailable,
    ExecUnavailable,
    InvalidOutput,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub outcome: ProbeOutcome,
    pub http_status: Option<u16>,
}

impl ProbeResult {
    pub(crate) const fn new(outcome: ProbeOutcome) -> Self {
        Self {
            outcome,
            http_status: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalProbeResult {
    pub tcp_reachable: bool,
    pub https: ProbeResult,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedProxy {
    pub label: String,
    pub loopback_host: String,
    pub port: u16,
    pub protocol: ProxyProtocol,
}

pub const DEFAULT_PROXY_CANDIDATES: &[(&str, u16, ProxyProtocol)] = &[
    ("Clash / Mihomo", 7890, ProxyProtocol::Http),
    ("Clash Verge / Mihomo", 7897, ProxyProtocol::Http),
    ("Clash / TunnelDesk Default", 7892, ProxyProtocol::Http),
    ("v2rayN HTTP", 10809, ProxyProtocol::Http),
    ("v2rayN SOCKS5", 10808, ProxyProtocol::Socks5),
    ("Surge HTTP", 6152, ProxyProtocol::Http),
    ("Surge SOCKS5", 6153, ProxyProtocol::Socks5),
    ("Sing-box / Nekoray", 2080, ProxyProtocol::Http),
    ("SOCKS5", 1080, ProxyProtocol::Socks5),
];

pub async fn detect_local_proxies(stop: &CancellationToken) -> AppResult<Vec<DetectedProxy>> {
    detect_local_proxies_on("127.0.0.1", DEFAULT_PROXY_CANDIDATES, stop).await
}

pub async fn detect_local_proxies_on(
    host: &str,
    candidates: &[(&str, u16, ProxyProtocol)],
    stop: &CancellationToken,
) -> AppResult<Vec<DetectedProxy>> {
    let loopback_host = ProxyConfig {
        loopback_host: host.to_owned(),
        port: 7892,
        protocol: ProxyProtocol::Http,
    }
    .validate()?
    .loopback_host;
    let mut seen_ports = std::collections::HashSet::new();
    let mut ordered = Vec::new();
    for &(label, port, protocol) in candidates {
        if port > 0 && seen_ports.insert(port) {
            ordered.push((ordered.len(), label.to_owned(), port, protocol));
        }
    }

    let mut set = tokio::task::JoinSet::new();
    for (index, label, port, protocol) in ordered {
        let host = loopback_host.clone();
        let stop = stop.clone();
        set.spawn(async move {
            let probe = ProxyConfig {
                loopback_host: host.clone(),
                port,
                protocol,
            };
            let check = async {
                let addresses: Vec<_> = lookup_host((probe.loopback_host.as_str(), port))
                    .await
                    .ok()?
                    .collect();
                if addresses.is_empty() || addresses.iter().any(|addr| !addr.ip().is_loopback()) {
                    return None;
                }
                TcpStream::connect(addresses.as_slice()).await.ok()?;
                Some(())
            };
            let reachable = tokio::select! {
                biased;
                _ = stop.cancelled() => return Err(cancelled()),
                result = timeout(Duration::from_millis(350), check) => result.ok().flatten().is_some(),
            };
            Ok(reachable.then_some((
                index,
                DetectedProxy {
                    label,
                    loopback_host: host,
                    port,
                    protocol,
                },
            )))
        });
    }

    let mut found = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(Some(item))) => found.push(item),
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                set.abort_all();
                return Err(error);
            }
            Err(_) => {}
        }
    }
    found.sort_by_key(|(index, _)| *index);
    Ok(found.into_iter().map(|(_, proxy)| proxy).collect())
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct DiagnosticTarget(Url);

impl DiagnosticTarget {
    pub(crate) fn parse(input: &str) -> AppResult<Self> {
        let settings = AppSettings {
            diagnostic_url: input.into(),
            ..Default::default()
        }
        .validate()?;
        Ok(Self(
            Url::parse(&settings.diagnostic_url).expect("validated URL"),
        ))
    }

    pub(crate) fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub(crate) fn public_label(&self) -> String {
        self.0.origin().ascii_serialization()
    }
}

pub(crate) fn classify_curl(exit: Option<u32>, output: &[u8]) -> ProbeResult {
    use ProbeOutcome::*;
    if exit != Some(0) {
        return ProbeResult::new(match exit {
            Some(28) => TimedOut,
            Some(35 | 51 | 53 | 54 | 58 | 59 | 60 | 66 | 77 | 80 | 82 | 83 | 90 | 91 | 98) => {
                TlsFailure
            }
            Some(127) => ToolUnavailable,
            Some(_) => NetworkOrProxy,
            None => InvalidOutput,
        });
    }
    let text = std::str::from_utf8(output).unwrap_or_default().trim();
    let status = (text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse::<u16>().ok())
        .flatten();
    let outcome = match status {
        Some(200..=299) => Success,
        Some(300..=399) => Redirect,
        Some(400..=499) => TargetRejected,
        Some(500..=599) => TargetError,
        _ => return ProbeResult::new(InvalidOutput),
    };
    ProbeResult {
        outcome,
        http_status: status,
    }
}

pub(crate) async fn check_proxy(
    proxy: &ProxyConfig,
    stop: &CancellationToken,
) -> AppResult<SocketAddr> {
    let check = async {
        let addresses: Vec<_> = lookup_host((proxy.loopback_host.as_str(), proxy.port))
            .await?
            .collect();
        if addresses.is_empty() || addresses.iter().any(|address| !address.ip().is_loopback()) {
            return Err(std::io::Error::other(
                "The proxy must only resolve to loopback addresses",
            ));
        }
        TcpStream::connect(addresses.as_slice()).await?.peer_addr()
    };
    tokio::select! {
        biased;
        _ = stop.cancelled() => Err(cancelled()),
        result = timeout(Duration::from_secs(3), check) => result.ok().and_then(Result::ok).ok_or_else(|| {
            AppError::new(ErrorCode::ProxyUnavailable, "The configured loopback proxy is not reachable")
        }),
    }
}

pub async fn test_local_proxy(
    proxy: &ProxyConfig,
    target: &str,
    stop: &CancellationToken,
) -> AppResult<LocalProbeResult> {
    let proxy = proxy.clone().validate()?;
    let target = DiagnosticTarget::parse(target)?;
    let address = match check_proxy(&proxy, stop).await {
        Ok(address) => address,
        Err(error) if error.code == ErrorCode::Cancelled => return Err(error),
        Err(_) => {
            return Ok(LocalProbeResult {
                tcp_reachable: false,
                https: ProbeResult::new(ProbeOutcome::ProxyUnavailable),
            });
        }
    };
    let scheme = if proxy.protocol == ProxyProtocol::Http {
        "http"
    } else {
        "socks5h"
    };
    let proxy_url = format!("{scheme}://{address}");
    #[cfg(windows)]
    let (binary, sink) = (
        std::path::PathBuf::from(
            std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()),
        )
        .join(r"System32\curl.exe"),
        "NUL",
    );
    #[cfg(target_os = "macos")]
    let (binary, sink) = (std::path::PathBuf::from("/usr/bin/curl"), "/dev/null");
    #[cfg(not(any(windows, target_os = "macos")))]
    let (binary, sink) = (std::path::PathBuf::from("curl"), "/dev/null");
    let mut command = Command::new(binary);
    command
        .args([
            "-q",
            "--silent",
            "--head",
            "--globoff",
            "--max-time",
            "10",
            "--noproxy",
            "",
            "--proxy",
            &proxy_url,
            "--output",
            sink,
            "--write-out",
            "%{http_code}",
            "--",
            target.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let Ok(mut child) = command.spawn() else {
        return Ok(LocalProbeResult {
            tcp_reachable: true,
            https: ProbeResult::new(ProbeOutcome::ToolUnavailable),
        });
    };
    let mut output = Vec::new();
    let mut stdout = child.stdout.take().expect("piped stdout").take(32);
    let read = async {
        stdout.read_to_end(&mut output).await?;
        child.wait().await
    };
    let https = tokio::select! {
        biased;
        _ = stop.cancelled() => {
            let _ = child.kill().await;
            return Err(cancelled());
        }
        result = timeout(Duration::from_secs(10), read) => match result {
            Ok(Ok(status)) => classify_curl(status.code().and_then(|code| u32::try_from(code).ok()), &output),
            Ok(Err(_)) => ProbeResult::new(ProbeOutcome::InvalidOutput),
            Err(_) => {
                let _ = child.kill().await;
                ProbeResult::new(ProbeOutcome::TimedOut)
            }
        }
    };
    Ok(LocalProbeResult {
        tcp_reachable: true,
        https,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticSource {
    Automatic,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticPhase {
    Queued,
    Running,
    Finished,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticSnapshot {
    pub run_id: RunId,
    #[serde(flatten)]
    pub context: HostKeyContext,
    pub source: DiagnosticSource,
    pub phase: DiagnosticPhase,
    pub target: String,
    pub elapsed_ms: Option<u64>,
    pub result: Option<ProbeResult>,
}

pub(crate) struct ProbeJob {
    pub context: HostKeyContext,
    pub target: DiagnosticTarget,
    pub stop: CancellationToken,
    started: Instant,
    state: watch::Sender<DiagnosticSnapshot>,
}

impl ProbeJob {
    pub fn id(&self) -> RunId {
        self.state.borrow().run_id
    }

    pub async fn wait(&self) -> ProbeResult {
        self.state
            .subscribe()
            .wait_for(|state| state.result.is_some())
            .await
            .expect("job retains sender")
            .result
            .expect("probe finished")
    }
}

pub(crate) struct Diagnostics {
    jobs: Mutex<VecDeque<Arc<ProbeJob>>>,
    events: broadcast::Sender<DiagnosticSnapshot>,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            jobs: Mutex::default(),
            events: broadcast::channel(128).0,
        }
    }
}

impl Diagnostics {
    pub fn start(
        &self,
        context: HostKeyContext,
        target: DiagnosticTarget,
        source: DiagnosticSource,
    ) -> AppResult<(Arc<ProbeJob>, bool)> {
        let mut jobs = self.jobs.lock().unwrap();
        if let Some(job) = jobs
            .iter()
            .find(|job| job.context == context && job.state.borrow().result.is_none())
        {
            return if job.target == target {
                Ok((job.clone(), false))
            } else {
                Err(AppError::new(
                    ErrorCode::DiagnosticBusy,
                    "Another diagnostic is running for this tunnel",
                ))
            };
        }
        let snapshot = DiagnosticSnapshot {
            run_id: Uuid::new_v4(),
            context,
            source,
            phase: DiagnosticPhase::Queued,
            target: target.public_label(),
            elapsed_ms: None,
            result: None,
        };
        let job = Arc::new(ProbeJob {
            context,
            target,
            stop: CancellationToken::new(),
            started: Instant::now(),
            state: watch::channel(snapshot.clone()).0,
        });
        jobs.push_back(job.clone());
        if jobs.len() > HISTORY_SIZE
            && let Some(index) = jobs
                .iter()
                .position(|candidate| candidate.state.borrow().result.is_some())
        {
            jobs.remove(index);
        }
        let _ = self.events.send(snapshot);
        Ok((job, true))
    }

    fn get(&self, id: RunId) -> AppResult<Arc<ProbeJob>> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .find(|job| job.id() == id)
            .cloned()
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "The diagnostic run was not found"))
    }

    pub fn snapshot(&self, id: RunId) -> AppResult<DiagnosticSnapshot> {
        Ok(self.get(id)?.state.borrow().clone())
    }

    pub fn recent(&self, server: crate::models::ServerId) -> Vec<DiagnosticSnapshot> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .rev()
            .filter(|job| job.context.server_id == server)
            .take(8)
            .map(|job| job.state.borrow().clone())
            .collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DiagnosticSnapshot> {
        self.events.subscribe()
    }

    pub fn cancel(&self, id: RunId) -> AppResult<()> {
        self.get(id)?.stop.cancel();
        Ok(())
    }

    pub fn finish(&self, job: &ProbeJob, result: ProbeResult) {
        job.state.send_if_modified(|state| {
            if state.result.is_some() {
                return false;
            }
            state.result = Some(result);
            state.phase = DiagnosticPhase::Finished;
            state.elapsed_ms = Some(
                job.started
                    .elapsed()
                    .as_millis()
                    .try_into()
                    .unwrap_or(u64::MAX),
            );
            let _ = self.events.send(state.clone());
            true
        });
    }

    pub fn mark_running(&self, job: &ProbeJob) {
        job.state.send_if_modified(|state| {
            if state.phase != DiagnosticPhase::Queued {
                return false;
            }
            state.phase = DiagnosticPhase::Running;
            let _ = self.events.send(state.clone());
            true
        });
    }

    pub fn cancel_context(&self, context: HostKeyContext) {
        for job in self
            .jobs
            .lock()
            .unwrap()
            .iter()
            .filter(|job| job.context == context)
        {
            job.stop.cancel();
            self.finish(job, ProbeResult::new(ProbeOutcome::Cancelled));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curl_outcomes_distinguish_http_response_from_transport_failure() {
        assert_eq!(
            classify_curl(Some(0), b"302").outcome,
            ProbeOutcome::Redirect
        );
        assert_eq!(
            classify_curl(Some(0), b"403").outcome,
            ProbeOutcome::TargetRejected
        );
        assert_eq!(
            classify_curl(Some(0), b"503").outcome,
            ProbeOutcome::TargetError
        );
        assert_eq!(
            classify_curl(Some(0), b"000").outcome,
            ProbeOutcome::InvalidOutput
        );
        assert_eq!(
            classify_curl(Some(60), b"200").outcome,
            ProbeOutcome::TlsFailure
        );
        assert_eq!(
            classify_curl(Some(127), b"").outcome,
            ProbeOutcome::ToolUnavailable
        );
    }

    #[tokio::test]
    async fn diagnostics_deduplicate_redact_and_cancel() {
        let diagnostics = Diagnostics::default();
        let ctx = HostKeyContext {
            server_id: Uuid::new_v4(),
            operation_id: Uuid::new_v4(),
            attempt_id: 1,
        };
        let target = DiagnosticTarget::parse("https://test.invalid/private?token=secret").unwrap();
        let (first, new) = diagnostics
            .start(ctx, target.clone(), DiagnosticSource::Automatic)
            .unwrap();
        assert!(new);
        let (second, new) = diagnostics
            .start(ctx, target, DiagnosticSource::Manual)
            .unwrap();
        assert!(!new);
        assert_eq!(first.id(), second.id());
        let other = DiagnosticTarget::parse("https://different.invalid/").unwrap();
        assert_eq!(
            diagnostics
                .start(ctx, other, DiagnosticSource::Manual)
                .err()
                .unwrap()
                .code,
            ErrorCode::DiagnosticBusy
        );
        assert_eq!(
            diagnostics.snapshot(first.id()).unwrap().target,
            "https://test.invalid"
        );
        diagnostics.cancel_context(ctx);
        assert_eq!(first.wait().await.outcome, ProbeOutcome::Cancelled);
        assert!(first.stop.is_cancelled());
    }
}
