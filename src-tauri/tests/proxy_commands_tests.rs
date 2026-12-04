use tunneldesk::{
    models::ProxyProtocol,
    proxy_commands::{generate, generate_with_target},
};

#[test]
fn protocols_replace_incompatible_variables() {
    let http = generate(ProxyProtocol::Http, 17893).unwrap();
    assert!(http.enable.starts_with("unset all_proxy ALL_PROXY\n"));
    assert!(
        http.enable
            .contains("export HTTPS_PROXY='http://127.0.0.1:17893'")
    );
    assert!(
        http.enable
            .contains("export NO_PROXY='localhost,127.0.0.1,::1'")
    );
    let socks = generate(ProxyProtocol::Socks5, 17893).unwrap();
    assert!(
        socks
            .enable
            .starts_with("unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY\n")
    );
    assert!(
        socks
            .enable
            .contains("export ALL_PROXY='socks5h://127.0.0.1:17893'")
    );
    assert!(
        socks
            .check
            .contains("--noproxy '' --proxy socks5h://127.0.0.1:17893")
    );
    assert_eq!(
        socks.clear,
        "unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY no_proxy NO_PROXY"
    );
}

#[test]
fn validates_port_and_quotes_target() {
    assert!(generate(ProxyProtocol::Http, 1023).is_err());
    assert!(generate(ProxyProtocol::Http, 1024).is_ok());
    assert!(
        generate_with_target(ProxyProtocol::Http, 17893, "https://test.invalid/\nprintf").is_err()
    );
    let command =
        generate_with_target(ProxyProtocol::Http, 17893, "https://test.invalid/a';id").unwrap();
    assert!(
        command
            .check
            .ends_with("-- 'https://test.invalid/a'\\'';id'")
    );
}
