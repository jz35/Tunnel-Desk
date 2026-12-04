mod support;

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use russh::{
    Channel, ChannelId,
    keys::{PrivateKey, ssh_key::private::Ed25519Keypair},
    server,
};
use support::{TestContext, new_server, replace};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::broadcast,
    time::timeout,
};
use tunneldesk::{
    diagnostics::ProbeOutcome,
    error::ErrorCode,
    events::{ConnectionEvent, ConnectionState},
    host_keys::HostKeyDecision,
    models::{CredentialUpdate, SaveServerInput},
};

struct SshFixture {
    authenticated: Arc<AtomicUsize>,
    forwarded: tokio::sync::mpsc::UnboundedSender<server::Handle>,
    port: Option<u32>,
    public_binding: bool,
    diagnostic_status: u16,
    stalled_probe: Option<tokio::sync::oneshot::Sender<()>>,
}

impl server::Handler for SshFixture {
    type Error = russh::Error;

    async fn auth_password(&mut self, _: &str, secret: &str) -> Result<server::Auth, Self::Error> {
        self.authenticated.fetch_add(1, Ordering::SeqCst);
        Ok(if secret == "fixture-password" {
            server::Auth::Accept
        } else {
            server::Auth::Reject {
                proceed_with_methods: None,
                partial_success: false,
            }
        })
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        command: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        if command.starts_with(b"command -v curl ") {
            if let Some(stalled) = self.stalled_probe.take() {
                let _ = stalled.send(());
                return Ok(());
            }
            session.data(channel, self.diagnostic_status.to_string().into_bytes())?;
        } else if let Some(port) = self.port {
            assert!(command.starts_with(b"LC_ALL=C ss -nltH "));
            let address = if self.public_binding {
                "0.0.0.0"
            } else {
                "127.0.0.1"
            };
            session.data(
                channel,
                format!("LISTEN 0 128 {address}:{port} 0.0.0.0:*\n").into_bytes(),
            )?;
        }
        session.exit_status_request(channel, 0)?;
        session.eof(channel)?;
        session.close(channel)?;
        Ok(())
    }

    async fn tcpip_forward(
        &mut self,
        address: &str,
        port: &mut u32,
        session: &mut server::Session,
    ) -> Result<bool, Self::Error> {
        assert_eq!(address, "127.0.0.1");
        self.port = Some(*port);
        let _ = self.forwarded.send(session.handle());
        Ok(true)
    }

    async fn cancel_tcpip_forward(
        &mut self,
        address: &str,
        port: u32,
        _: &mut server::Session,
    ) -> Result<bool, Self::Error> {
        assert_eq!(address, "127.0.0.1");
        Ok(self.port.take() == Some(port))
    }
}

async fn next(
    events: &mut broadcast::Receiver<ConnectionEvent>,
    state: ConnectionState,
) -> ConnectionEvent {
    timeout(Duration::from_secs(8), async {
        loop {
            let event = events.recv().await.unwrap();
            if event.state == state {
                return event;
            }
            assert_ne!(event.state, ConnectionState::Failed, "{event:?}");
        }
    })
    .await
    .expect("expected connection state")
}

#[tokio::test]
async fn authenticates_after_confirmation_and_bridges_until_disconnect() {
    exercise_tunnel(false).await;
}

#[tokio::test]
async fn public_listener_is_rejected_and_cancelled() {
    exercise_tunnel(true).await;
}

#[tokio::test]
async fn reconnect_recovers_with_same_operation_and_new_attempt() {
    exercise_reconnect(true, false, false, false).await;
}

#[tokio::test]
async fn cancelling_backoff_prevents_a_second_attempt() {
    exercise_reconnect(true, true, false, false).await;
}

#[tokio::test]
async fn disabling_reconnect_stops_after_transport_failure() {
    exercise_reconnect(false, false, false, false).await;
}

#[tokio::test]
async fn changed_host_key_stops_unattended_reconnect() {
    exercise_reconnect(true, false, true, false).await;
}

#[tokio::test]
async fn cancelling_the_remote_probe_leaves_the_tunnel_usable() {
    exercise_reconnect(false, false, false, true).await;
}

async fn exercise_reconnect(
    reconnect: bool,
    cancel: bool,
    change_key: bool,
    cancel_diagnostic: bool,
) {
    let fixture = TestContext::new();
    let app = fixture.open().await;
    let service = app.service();
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut input = new_server(replace("fixture-password"));
    input.draft.auto_reconnect = reconnect;
    input.draft.host = "127.0.0.1".into();
    input.draft.ssh_port = listener.local_addr().unwrap().port();
    input.draft.proxy.port = proxy.local_addr().unwrap().port();
    let server = service.save(input).await.unwrap().value;
    let signed_in = Arc::new(AtomicUsize::new(0));
    let (forwarded, mut channel_ready) = tokio::sync::mpsc::unbounded_channel();
    let auth_count = signed_in.clone();
    let (probe_started, started) = tokio::sync::oneshot::channel();
    let server_task = tokio::spawn(async move {
        let mut stalled_probe = cancel_diagnostic.then_some(probe_started);
        for attempt in 0..2 {
            let (socket, _) = listener.accept().await.unwrap();
            let seed = if change_key && attempt == 1 { 43 } else { 42 };
            let keys = vec![PrivateKey::from(Ed25519Keypair::from_seed(&[seed; 32]))];
            let handler = SshFixture {
                authenticated: auth_count.clone(),
                forwarded: forwarded.clone(),
                port: None,
                public_binding: false,
                diagnostic_status: 403,
                stalled_probe: stalled_probe.take(),
            };
            let _ = server::run_stream(
                Arc::new(server::Config {
                    keys,
                    ..Default::default()
                }),
                socket,
                handler,
            )
            .await
            .unwrap()
            .await;
        }
    });
    let mut events = service.subscribe_connections();
    let id = service.connect(server.id, None).await.unwrap();
    let pending = next(&mut events, ConnectionState::AwaitingHostKey)
        .await
        .pending_host_key
        .unwrap();
    service
        .confirm_host_key(
            pending.context,
            pending.request_id,
            HostKeyDecision::AcceptOnce,
        )
        .unwrap();
    let first = next(&mut events, ConnectionState::Connected).await;
    assert_eq!(first.attempt_id, 1);
    let mut diagnostics = service.subscribe_diagnostics();
    let mut run_id = service
        .start_remote_diagnostic(server.id, id)
        .await
        .unwrap();
    if cancel_diagnostic {
        timeout(Duration::from_secs(4), started)
            .await
            .unwrap()
            .unwrap();
        service.cancel_diagnostic(run_id).unwrap();
        timeout(Duration::from_secs(4), async {
            loop {
                if let Some(result) = service.diagnostic_snapshot(run_id).unwrap().result {
                    assert_eq!(result.outcome, ProbeOutcome::Cancelled);
                    break;
                }
                diagnostics.recv().await.unwrap();
            }
        })
        .await
        .unwrap();
        assert_eq!(
            service.connection_snapshot(server.id).state,
            ConnectionState::Connected
        );
        run_id = service
            .start_remote_diagnostic(server.id, id)
            .await
            .unwrap();
    }
    let result = timeout(Duration::from_secs(4), async {
        loop {
            let run = service.diagnostic_snapshot(run_id).unwrap();
            if let Some(result) = run.result {
                break result;
            }
            diagnostics.recv().await.unwrap();
        }
    })
    .await
    .unwrap();
    assert_eq!(result.outcome, ProbeOutcome::TargetRejected);
    assert_eq!(result.http_status, Some(403));
    assert_eq!(
        service.connection_snapshot(server.id).state,
        ConnectionState::Connected
    );
    assert_eq!(
        service
            .verify_tunnel(server.id, id, tunneldesk::ssh::ProbeTarget::Example)
            .await
            .unwrap(),
        403
    );
    let handle = channel_ready.recv().await.unwrap();
    handle
        .disconnect(
            russh::Disconnect::ByApplication,
            "Test session interruption".into(),
            "en".into(),
        )
        .await
        .unwrap();
    if !reconnect {
        let failed = next(&mut events, ConnectionState::Failed).await;
        assert_eq!(failed.attempt_id, 1);
        assert_eq!(failed.last_error, Some(ErrorCode::TransportLost));
    } else {
        let waiting = next(&mut events, ConnectionState::WaitingRetry).await;
        assert_eq!(waiting.operation_id, Some(id));
        assert!(waiting.retry_at.is_some());
        if cancel {
            service.disconnect(server.id, id).await.unwrap();
            assert_eq!(
                service.connection_snapshot(server.id).state,
                ConnectionState::Disconnected
            );
            assert_eq!(service.connection_snapshot(server.id).attempt_id, 1);
        } else if change_key {
            let failed = next(&mut events, ConnectionState::Failed).await;
            assert_eq!(failed.last_error, Some(ErrorCode::HostKeyChanged));
            assert_eq!(failed.attempt_id, 2);
            assert_eq!(signed_in.load(Ordering::SeqCst), 1);
        } else {
            let second = next(&mut events, ConnectionState::Connected).await;
            assert_eq!(second.operation_id, Some(id));
            assert_eq!(second.attempt_id, 2);
            let report = service.disconnect(server.id, id).await.unwrap();
            assert_eq!(report.remote_listener_release_confirmed, Some(true));
            assert_eq!(signed_in.load(Ordering::SeqCst), 2);
        }
    }
    app.shutdown().await.unwrap();
    server_task.abort();
}

async fn exercise_tunnel(public_binding: bool) {
    let fixture = TestContext::new();
    let app = fixture.open().await;
    let service = app.service();
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ssh_addr = listener.local_addr().unwrap();
    let authenticated = Arc::new(AtomicUsize::new(0));
    let (forwarded, mut channel_ready) = tokio::sync::mpsc::unbounded_channel();
    let handler = SshFixture {
        authenticated: authenticated.clone(),
        forwarded,
        port: None,
        public_binding,
        diagnostic_status: 200,
        stalled_probe: None,
    };
    let server_task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let key = PrivateKey::from(Ed25519Keypair::from_seed(&[42; 32]));
        let config = Arc::new(server::Config {
            keys: vec![key],
            ..Default::default()
        });
        let _ = server::run_stream(config, socket, handler)
            .await
            .unwrap()
            .await;
    });

    let mut input = new_server(replace("fixture-password"));
    input.draft.host = "127.0.0.1".into();
    input.draft.ssh_port = ssh_addr.port();
    input.draft.proxy.port = proxy.local_addr().unwrap().port();
    let server = service.save(input).await.unwrap().value;
    let mut events = service.subscribe_connections();
    let operation = service.connect(server.id, None).await.unwrap();
    let confirmation = next(&mut events, ConnectionState::AwaitingHostKey).await;
    assert_eq!(authenticated.load(Ordering::SeqCst), 0);
    assert_eq!(service.connect(server.id, None).await.unwrap(), operation);
    let mut edited = server.draft.clone();
    edited.remote_port += 1;
    let error = service
        .save(SaveServerInput {
            id: Some(server.id),
            expected_revision: Some(server.revision),
            draft: edited,
            credential_update: CredentialUpdate::Keep,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::ConnectionActive);
    let pending = confirmation.pending_host_key.unwrap();
    let mut stale = pending.context;
    stale.operation_id = uuid::Uuid::new_v4();
    assert_eq!(
        service
            .confirm_host_key(stale, pending.request_id, HostKeyDecision::AcceptOnce)
            .unwrap_err()
            .code,
        ErrorCode::StaleOperation
    );
    service
        .confirm_host_key(
            pending.context,
            pending.request_id,
            HostKeyDecision::AcceptAndRemember,
        )
        .unwrap();
    assert_eq!(
        service
            .confirm_host_key(
                pending.context,
                pending.request_id,
                HostKeyDecision::AcceptOnce
            )
            .unwrap_err()
            .code,
        ErrorCode::StaleOperation
    );
    if public_binding {
        let done = timeout(Duration::from_secs(8), async {
            loop {
                let event = events.recv().await.unwrap();
                assert_ne!(event.state, ConnectionState::Connected);
                if event.state == ConnectionState::Failed {
                    return event;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(done.last_error, Some(ErrorCode::ListenerUnverified));
        assert_eq!(
            done.cleanup.unwrap().remote_listener_release_confirmed,
            Some(true)
        );
    } else {
        next(&mut events, ConnectionState::Connected).await;
        assert_eq!(authenticated.load(Ordering::SeqCst), 1);
        let handle = channel_ready.recv().await.unwrap();
        const BRIDGES: usize = 20;
        let echo = tokio::spawn(async move {
            let (mut check, _) = proxy.accept().await.unwrap();
            assert_eq!(
                check.read_u8().await.unwrap_err().kind(),
                std::io::ErrorKind::UnexpectedEof
            );
            let mut tasks = tokio::task::JoinSet::new();
            for _ in 0..BRIDGES {
                let (mut connection, _) = proxy.accept().await.unwrap();
                tasks.spawn(async move {
                    let mut body = Vec::new();
                    connection.read_to_end(&mut body).await.unwrap();
                    assert_eq!(body, b"request");
                    connection.write_all(b"response").await.unwrap();
                    connection.shutdown().await.unwrap();
                });
            }
            while let Some(result) = tasks.join_next().await {
                result.unwrap();
            }
        });
        let mut clients = tokio::task::JoinSet::new();
        for _ in 0..BRIDGES {
            let handle = handle.clone();
            let port = u32::from(server.draft.remote_port);
            clients.spawn(async move {
                let mut channel = handle
                    .channel_open_forwarded_tcpip("127.0.0.1", port, "127.0.0.1", 1)
                    .await
                    .unwrap()
                    .into_stream();
                channel.write_all(b"request").await.unwrap();
                channel.shutdown().await.unwrap();
                let mut response = Vec::new();
                channel.read_to_end(&mut response).await.unwrap();
                assert_eq!(response, b"response");
            });
        }
        timeout(Duration::from_secs(8), async {
            while let Some(result) = clients.join_next().await {
                result.unwrap();
            }
            echo.await.unwrap();
        })
        .await
        .unwrap();
        let report = service.disconnect(server.id, operation).await.unwrap();
        assert!(report.local_cleanup_complete);
        assert_eq!(report.remote_listener_release_confirmed, Some(true));
    }
    timeout(Duration::from_secs(5), server_task)
        .await
        .unwrap()
        .unwrap();
    app.shutdown().await.unwrap();
    let app = fixture.open().await;
    let db = rusqlite::Connection::open(fixture.paths.database_path()).unwrap();
    let fingerprint: String = db
        .query_row("SELECT fingerprint FROM trusted_host_keys", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fingerprint, pending.fingerprint);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn shutdown_cancels_a_stalled_ssh_handshake() {
    let fixture = TestContext::new();
    let app = fixture.open().await;
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut input = new_server(CredentialUpdate::Keep);
    input.draft.host = "127.0.0.1".into();
    input.draft.ssh_port = listener.local_addr().unwrap().port();
    input.draft.proxy.port = proxy.local_addr().unwrap().port();
    let service = app.service().clone();
    let server = service.save(input).await.unwrap().value;
    let op = service
        .connect(server.id, Some(support::secret("transient")))
        .await
        .unwrap();
    let (socket, _) = timeout(Duration::from_secs(5), listener.accept())
        .await
        .unwrap()
        .unwrap();
    timeout(Duration::from_secs(5), app.shutdown())
        .await
        .unwrap()
        .unwrap();
    let report = service.disconnect(server.id, op).await.unwrap();
    assert!(report.local_cleanup_complete);
    let mut socket: TcpStream = socket;
    let mut banner = Vec::new();
    timeout(Duration::from_secs(5), socket.read_to_end(&mut banner))
        .await
        .unwrap()
        .unwrap();
    assert!(
        !serde_json::to_string(&service.connection_snapshot(server.id))
            .unwrap()
            .contains("transient")
    );
}
