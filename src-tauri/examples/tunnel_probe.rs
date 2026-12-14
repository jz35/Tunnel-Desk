use std::{path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use tokio::{
    io::copy_bidirectional,
    net::{TcpListener, TcpStream},
    sync::watch,
};
use tokio_util::task::AbortOnDropHandle;
use tunneldesk::{
    app_state::{AppPaths, AppState},
    events::{ConnectionState, OperationId},
    host_keys::HostKeyDecision,
    models::{
        AuthMethod, CredentialUpdate, ProxyConfig, ProxyProtocol, SaveServerInput, SecretString,
        ServerDraft, ServerId,
    },
    server_service::ServerService,
    ssh::ProbeTarget,
};

#[derive(Parser)]
#[command(about = "Test the reverse tunnel on an authorized Linux SSH server")]
struct Args {
    #[arg(long)]
    data_dir: PathBuf,
    #[arg(long)]
    host: String,
    #[arg(long, default_value_t = 22)]
    ssh_port: u16,
    #[arg(long)]
    user: String,
    #[arg(long)]
    remote_port: u16,
    #[arg(long, default_value_t = 7892)]
    proxy_port: u16,
    #[arg(long)]
    socks5: bool,
    #[arg(
        long,
        conflicts_with = "password",
        required_unless_present = "password"
    )]
    key: Option<PathBuf>,
    #[arg(long)]
    password: bool,
    #[arg(long, requires = "key")]
    key_passphrase: bool,
    #[arg(long)]
    fingerprint: String,
    #[arg(
        long,
        help = "Interrupt only this probe's transport and verify automatic reconnection"
    )]
    verify_reconnect: bool,
}

struct TestRelay {
    port: u16,
    cut: watch::Sender<u64>,
    _task: AbortOnDropHandle<()>,
}

impl TestRelay {
    async fn start(host: String, port: u16) -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let local_port = listener.local_addr()?.port();
        let (cut, mut cuts) = watch::channel(0);
        let task = tokio::spawn(async move {
            while let Ok((mut local, _)) = listener.accept().await {
                cuts.borrow_and_update();
                tokio::select! {
                    biased;
                    _ = cuts.changed() => {},
                    _ = async {
                        if let Ok(mut remote) = TcpStream::connect((host.as_str(), port)).await {
                            let _ = copy_bidirectional(&mut local, &mut remote).await;
                        }
                    } => {},
                }
            }
        });
        Ok(Self {
            port: local_port,
            cut,
            _task: AbortOnDropHandle::new(task),
        })
    }

    fn interrupt(&self) {
        self.cut.send_modify(|counter| *counter += 1);
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(
        args.data_dir.is_absolute(),
        "Use an absolute parent path for test data"
    );
    ensure!(
        args.fingerprint.starts_with("SHA256:"),
        "Supply an independently verified SHA256 host fingerprint"
    );
    let parent = AppPaths::from_directory(&args.data_dir)?;
    let directory = tempfile::Builder::new()
        .prefix("tunneldesk-probe-")
        .tempdir_in(
            parent
                .database_path()
                .parent()
                .context("Missing data directory")?,
        )?;
    let paths = AppPaths::from_directory(directory.path())?;
    let app = AppState::initialize(paths.clone()).await?;
    let relay = if args.verify_reconnect {
        Some(TestRelay::start(args.host.clone(), args.ssh_port).await?)
    } else {
        None
    };
    let config = app
        .service()
        .save(SaveServerInput {
            id: None,
            expected_revision: None,
            draft: ServerDraft {
                name: "TunnelDesk tunnel probe".into(),
                host: relay
                    .as_ref()
                    .map_or_else(|| args.host.clone(), |_| "127.0.0.1".into()),
                ssh_port: relay.as_ref().map_or(args.ssh_port, |relay| relay.port),
                username: args.user.clone(),
                auth_method: if args.password {
                    AuthMethod::Password
                } else {
                    AuthMethod::PrivateKey
                },
                key_path: args.key.clone(),
                jump_host: None,
                proxy: ProxyConfig {
                    port: args.proxy_port,
                    protocol: if args.socks5 {
                        ProxyProtocol::Socks5
                    } else {
                        ProxyProtocol::Http
                    },
                    ..ProxyConfig::default()
                },
                remote_port: args.remote_port,
                auto_reconnect: args.verify_reconnect,
                sync_remote_env: false,
                auto_setup_ssh_key: false,
            },
            credential_update: CredentialUpdate::Keep,
        })
        .await?
        .value;
    let result = run_once(app.service(), config.id, &args, true, None).await;
    let shutdown = app.shutdown().await;
    result?;
    shutdown?;
    let reopened = AppState::initialize(paths).await?;
    let result = run_once(reopened.service(), config.id, &args, false, relay.as_ref()).await;
    let shutdown = reopened.shutdown().await;
    result?;
    shutdown?;
    println!("Tunnel verified, including persisted host trust and remote listener release");
    Ok(())
}

async fn run_once(
    service: &std::sync::Arc<ServerService>,
    id: ServerId,
    args: &Args,
    first: bool,
    relay: Option<&TestRelay>,
) -> Result<()> {
    let supplied = if args.password || args.key_passphrase {
        Some(SecretString::new(rpassword::prompt_password(
            "SSH password or key passphrase: ",
        )?)?)
    } else {
        None
    };
    let mut events = service.subscribe_connections();
    let op = service.connect(id, supplied).await?;
    let verification = async {
        wait_connected(service, id, op, args, first, 1, &mut events).await?;
        if let Some(relay) = relay {
            relay.interrupt();
            wait_connected(service, id, op, args, false, 2, &mut events).await?;
            println!("Automatic reconnect verified on attempt 2 of the same operation");
        }
        Ok(())
    };
    let result: Result<()> = tokio::select! {
        result = tokio::time::timeout(Duration::from_secs(45), verification) => result.context("Tunnel verification timed out").and_then(|result| result),
        _ = tokio::signal::ctrl_c() => Err(anyhow::anyhow!("Probe cancelled")),
    };
    let cleanup = service.disconnect(id, op).await;
    if let Ok(report) = &cleanup {
        println!("Cleanup: {report:?}");
    }
    result?;
    let cleanup = cleanup?;
    ensure!(
        cleanup.local_cleanup_complete && cleanup.remote_listener_release_confirmed == Some(true),
        "Tunnel listener release was not confirmed"
    );
    Ok(())
}

async fn wait_connected(
    service: &ServerService,
    id: ServerId,
    op: OperationId,
    args: &Args,
    first: bool,
    attempt: u32,
    events: &mut tokio::sync::broadcast::Receiver<tunneldesk::events::ConnectionEvent>,
) -> Result<()> {
    let mut confirmed = None;
    loop {
        let snapshot = service.connection_snapshot(id);
        if let Some(pending) = snapshot.pending_host_key
            && Some(pending.request_id) != confirmed
        {
            ensure!(
                first
                    && pending.old_fingerprint.is_none()
                    && pending.fingerprint == args.fingerprint,
                "Unexpected SSH host key: {}",
                pending.fingerprint
            );
            println!(
                "Host: {}:{}  Fingerprint: {}",
                pending.host, pending.port, pending.fingerprint
            );
            service.confirm_host_key(
                pending.context,
                pending.request_id,
                HostKeyDecision::AcceptAndRemember,
            )?;
            confirmed = Some(pending.request_id);
        }
        match snapshot.state {
            ConnectionState::Connected
                if snapshot.operation_id == Some(op) && snapshot.attempt_id >= attempt =>
            {
                let status = service.verify_tunnel(id, op, ProbeTarget::Example).await?;
                println!(
                    "Attempt {} remote HTTPS response through tunnel: HTTP {status}",
                    snapshot.attempt_id
                );
                ensure!(
                    (200..400).contains(&status),
                    "The test target did not return a successful HTTP status"
                );
                return Ok(());
            }
            ConnectionState::Failed | ConnectionState::Disconnected => {
                bail!("Tunnel did not connect: {:?}", snapshot.last_error)
            }
            _ => match events.recv().await {
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(error) => return Err(error.into()),
            },
        }
    }
}
