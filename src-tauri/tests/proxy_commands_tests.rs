use tunneldesk::{
    models::ProxyProtocol,
    proxy_commands::{generate, generate_with_options, generate_with_target, remote_env_lines},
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

#[test]
fn generates_fish_and_tool_templates_with_custom_no_proxy() {
    let bundle = generate_with_options(
        ProxyProtocol::Http,
        17893,
        "https://example.com/",
        " localhost , *.internal.net, 10.0.0.0/8 ",
    )
    .unwrap();
    assert_eq!(bundle.no_proxy, "localhost,*.internal.net,10.0.0.0/8");
    assert!(
        bundle
            .enable
            .contains("export NO_PROXY='localhost,*.internal.net,10.0.0.0/8'")
    );
    assert!(bundle.fish_enable.starts_with("set -e all_proxy ALL_PROXY\n"));
    assert!(
        bundle
            .fish_enable
            .contains("set -gx HTTPS_PROXY 'http://127.0.0.1:17893'")
    );
    assert!(
        bundle
            .fish_enable
            .contains("set -gx no_proxy 'localhost,*.internal.net,10.0.0.0/8'")
    );
    assert_eq!(
        bundle.fish_clear,
        "set -e http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY no_proxy NO_PROXY"
    );
    assert!(
        bundle
            .git_command
            .contains("git -c http.proxy='http://127.0.0.1:17893'")
    );
    assert!(
        bundle
            .pip_command
            .contains("--proxy 'http://127.0.0.1:17893'")
    );
    assert!(bundle.docker_hint.contains("--build-arg no_proxy='localhost,*.internal.net,10.0.0.0/8'"));
    assert!(bundle.huggingface_hint.contains("https_proxy='http://127.0.0.1:17893'"));
    assert!(bundle.ssh_env_enable.contains("HTTPS_PROXY=http://127.0.0.1:17893"));
    assert!(bundle.ssh_env_enable.contains("chmod 600 ~/.ssh/environment.tmp"));
    assert!(bundle.ssh_env_clear.contains("# >>> TunnelDesk managed >>>"));
    assert!(bundle.sshd_permit_env_command.contains("PermitUserEnvironment yes"));
    assert!(bundle.sshd_permit_env_command.contains("awk '\\''BEGIN{done=0}"));
    assert!(!bundle.sshd_permit_env_command.contains("'''"));
    assert!(bundle.sshd_permit_env_command.contains("sshd -t"));

    let env_lines = remote_env_lines(ProxyProtocol::Socks5, 17893, "localhost,127.0.0.1,::1");
    assert_eq!(env_lines[0], "# >>> TunnelDesk managed >>>");
    assert!(env_lines.contains(&"all_proxy=socks5h://127.0.0.1:17893".to_owned()));
    assert!(env_lines.contains(&"ALL_PROXY=socks5h://127.0.0.1:17893".to_owned()));
    assert_eq!(env_lines.last().unwrap(), "# <<< TunnelDesk managed <<<");

    assert!(
        generate_with_options(
            ProxyProtocol::Http,
            17893,
            "https://example.com/",
            "localhost;rm -rf /",
        )
        .is_err()
    );
    assert!(
        generate_with_options(
            ProxyProtocol::Http,
            17893,
            "https://example.com/",
            "localhost'bad",
        )
        .is_err()
    );
}
