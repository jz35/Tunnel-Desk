use std::time::Duration;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpSocket},
    time::timeout,
};
use tokio_util::sync::CancellationToken;
use tunneldesk::{
    diagnostics::{ProbeOutcome, detect_local_proxies_on, test_local_proxy},
    models::{ProxyConfig, ProxyProtocol},
};

#[tokio::test]
async fn local_probe_uses_http_connect_and_reports_proxy_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (_tcp_check, _) = listener.accept().await.unwrap();
        let (mut curl, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            request.push(curl.read_u8().await.unwrap());
            assert!(request.len() < 4096);
        }
        assert!(request.starts_with(b"CONNECT probe.invalid:443 HTTP/"));
        curl.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
    });
    let result = test_local_proxy(
        &ProxyConfig {
            port,
            ..ProxyConfig::default()
        },
        "https://probe.invalid/",
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(result.tcp_reachable);
    assert_eq!(result.https.outcome, ProbeOutcome::NetworkOrProxy);
    assert_eq!(result.https.http_status, None);
    timeout(Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn local_socks_probe_resolves_target_on_proxy() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (_tcp_check, _) = listener.accept().await.unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        assert_eq!(stream.read_u8().await.unwrap(), 5);
        let method_count = stream.read_u8().await.unwrap();
        let mut methods = vec![0; usize::from(method_count)];
        stream.read_exact(&mut methods).await.unwrap();
        assert!(methods.contains(&0));
        stream.write_all(&[5, 0]).await.unwrap();
        let mut header = [0; 5];
        stream.read_exact(&mut header).await.unwrap();
        assert_eq!(&header[..4], &[5, 1, 0, 3]);
        let mut host = vec![0; usize::from(header[4])];
        stream.read_exact(&mut host).await.unwrap();
        assert_eq!(host, b"probe.invalid");
        assert_eq!(stream.read_u16().await.unwrap(), 443);
        stream
            .write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0])
            .await
            .unwrap();
    });
    let result = test_local_proxy(
        &ProxyConfig {
            port,
            protocol: ProxyProtocol::Socks5,
            ..ProxyConfig::default()
        },
        "https://probe.invalid/",
        &CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(result.tcp_reachable);
    assert_eq!(result.https.outcome, ProbeOutcome::NetworkOrProxy);
    timeout(Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn detect_local_proxies_finds_open_loopback_ports_and_skips_closed() {
    let open = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let open_port = open.local_addr().unwrap().port();
    // Reserve an ephemeral TCP port without listening so parallel tests or OS
    // services cannot reuse it while still rejecting incoming connections.
    let closed_reservation = TcpSocket::new_v4().unwrap();
    closed_reservation
        .bind("127.0.0.1:0".parse().unwrap())
        .unwrap();
    let closed_port = closed_reservation.local_addr().unwrap().port();

    let detected = detect_local_proxies_on(
        "127.0.0.1",
        &[
            ("Closed Proxy", closed_port, ProxyProtocol::Http),
            ("Open Clash", open_port, ProxyProtocol::Http),
            ("Duplicate Port", open_port, ProxyProtocol::Socks5),
        ],
        &CancellationToken::new(),
    )
    .await
    .unwrap();

    drop(closed_reservation);

    assert_eq!(detected.len(), 1);
    assert_eq!(detected[0].label, "Open Clash");
    assert_eq!(detected[0].port, open_port);
    assert_eq!(detected[0].protocol, ProxyProtocol::Http);
    assert_eq!(detected[0].loopback_host, "127.0.0.1");
}
