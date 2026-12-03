use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, ValueEnum};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_util::sync::CancellationToken;
use tunneldesk::ssh::{Authentication, ProbeTarget, ProxyProtocol, SshSession, load_private_key};
use zeroize::Zeroizing;

#[derive(Clone, Copy, ValueEnum)]
enum ProbeMode {
    Http,
    Socks5,
    Fixture,
}

#[derive(Parser)]
#[command(about = "Test a temporary SSH reverse tunnel against an authorized Linux server")]
struct Args {
    #[arg(long)]
    host: String,
    #[arg(long, default_value_t = 22)]
    ssh_port: u16,
    #[arg(long)]
    user: String,
    #[arg(long)]
    fingerprint: String,
    #[arg(
        long,
        conflicts_with = "password",
        required_unless_present = "password"
    )]
    key: Option<PathBuf>,
    #[arg(long, requires = "key")]
    key_passphrase: bool,
    #[arg(long)]
    password: bool,
    #[arg(
        long,
        default_value_t = 0,
        help = "Remote port, or 0 to ask sshd to allocate one"
    )]
    remote_port: u16,
    #[arg(long, default_value = "127.0.0.1:7892")]
    proxy: SocketAddr,
    #[arg(long, value_enum, default_value = "http")]
    mode: ProbeMode,
    #[arg(
        long,
        help = "Check OpenAI API reachability without sending API credentials"
    )]
    openai_api: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let stop = CancellationToken::new();
    let stop_on_signal = stop.clone();
    let signal = tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            stop_on_signal.cancel();
        }
    });
    let result = run_probe(args, stop).await;
    signal.abort();
    result
}

fn read_auth(args: &Args) -> Result<Authentication> {
    if args.password {
        let password = Zeroizing::new(rpassword::prompt_password("SSH password: ")?);
        return Ok(Authentication::Password(password));
    }
    let path = args.key.as_ref().context("A private key is required")?;
    let passphrase = args
        .key_passphrase
        .then(|| rpassword::prompt_password("Private key passphrase: "))
        .transpose()?
        .map(Zeroizing::new);
    load_private_key(path, passphrase.as_deref().map(String::as_str))
}

async fn run_probe(args: Args, stop: CancellationToken) -> Result<()> {
    ensure!(
        !args.openai_api || !matches!(args.mode, ProbeMode::Fixture),
        "The OpenAI API probe requires HTTP or SOCKS5 mode"
    );
    let auth = read_auth(&args)?;
    let fixture = match args.mode {
        ProbeMode::Fixture => Some(TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?),
        _ => None,
    };
    let target = match &fixture {
        Some(listener) => listener.local_addr()?,
        None => {
            ensure!(
                args.proxy.ip().is_loopback(),
                "Proxy address must be loopback"
            );
            timeout(Duration::from_secs(3), TcpStream::connect(args.proxy))
                .await
                .context("Local proxy connection timed out")?
                .context("Local proxy is not reachable")?;
            println!("PASS local proxy TCP check at {}", args.proxy);
            args.proxy
        }
    };

    let mut session = SshSession::connect(
        (&args.host, args.ssh_port),
        &args.user,
        args.fingerprint,
        auth,
        target,
        stop.clone(),
    )
    .await?;
    println!("PASS host fingerprint and SSH authentication");

    let test = async {
        let port = session.request_remote_forward(args.remote_port).await?;
        println!("PASS remote listener verified at 127.0.0.1:{port}");
        match (args.mode, fixture) {
            (ProbeMode::Fixture, Some(listener)) => {
                let marker = format!("tunneldesk-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos());
                tokio::select! {
                    _ = stop.cancelled() => bail!("Fixture probe cancelled"),
                    result = timeout(Duration::from_secs(15), async {
                        tokio::try_join!(serve_fixture(listener, &marker), session.verify_fixture(&marker))
                    }) => { result.context("Fixture probe timed out")??; }
                }
                println!("PASS verified request and unique response through the temporary tunnel");
            }
            (ProbeMode::Http | ProbeMode::Socks5, None) => {
                let protocol = if matches!(args.mode, ProbeMode::Http) { ProxyProtocol::Http } else { ProxyProtocol::Socks5 };
                let target = if args.openai_api { ProbeTarget::OpenAiApi } else { ProbeTarget::Example };
                let status = session.probe_https(protocol, target).await?;
                if args.openai_api && status == 401 {
                    println!("PASS OpenAI API reachable over HTTPS: HTTP 401 (no API credentials sent)");
                } else {
                    ensure!((200..300).contains(&status), "HTTPS target returned HTTP {status}");
                    println!("PASS HTTPS through the reverse tunnel and local proxy: HTTP {status}");
                }
            }
            _ => bail!("Invalid probe configuration"),
        }
        ensure!(session.accepted_channels() > 0, "No SSH forwarding channel carried the request");
        Ok(())
    }.await;

    let cleanup = session.close().await;
    match (test, cleanup) {
        (Ok(()), Ok(())) => {
            println!("PASS remote listener released, forwarding tasks stopped, SSH disconnected");
            Ok(())
        }
        (Err(test), Ok(())) => Err(test),
        (Ok(()), Err(cleanup)) => Err(cleanup),
        (Err(test), Err(cleanup)) => Err(test.context(format!("Cleanup also failed: {cleanup:#}"))),
    }
}

async fn serve_fixture(listener: TcpListener, marker: &str) -> Result<()> {
    let (mut connection, _) = listener.accept().await?;
    let mut headers = Vec::new();
    let mut chunk = [0; 256];
    loop {
        let bytes = connection.read(&mut chunk).await?;
        ensure!(
            bytes > 0,
            "Fixture connection closed before sending headers"
        );
        headers.extend_from_slice(&chunk[..bytes]);
        ensure!(headers.len() <= 4096, "Fixture received too much data");
        if headers.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
            break;
        }
    }
    ensure!(
        headers.starts_with(b"GET / HTTP/"),
        "Fixture received an unexpected request"
    );
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{marker}",
        marker.len()
    );
    connection.write_all(response.as_bytes()).await?;
    connection.shutdown().await?;
    Ok(())
}
