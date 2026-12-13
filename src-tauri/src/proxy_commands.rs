use serde::Serialize;

use crate::{
    diagnostics::DiagnosticTarget,
    error::AppResult,
    models::{AppSettings, DEFAULT_NO_PROXY, ProxyProtocol, normalize_no_proxy, validate_port},
    ssh,
};

const HTTP_VARIABLES: &str = "http_proxy https_proxy HTTP_PROXY HTTPS_PROXY";
const SOCKS_VARIABLES: &str = "all_proxy ALL_PROXY";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyCommandBundle {
    pub enable: String,
    pub clear: String,
    pub check: String,
    pub scope: &'static str,
    pub no_proxy: String,
    pub fish_enable: String,
    pub fish_clear: String,
    pub git_command: String,
    pub pip_command: String,
    pub docker_hint: String,
    pub huggingface_hint: String,
}

pub fn generate(protocol: ProxyProtocol, port: u16) -> AppResult<ProxyCommandBundle> {
    generate_with_options(
        protocol,
        port,
        &AppSettings::default().diagnostic_url,
        DEFAULT_NO_PROXY,
    )
}

pub fn generate_with_target(
    protocol: ProxyProtocol,
    port: u16,
    target: &str,
) -> AppResult<ProxyCommandBundle> {
    generate_with_options(protocol, port, target, DEFAULT_NO_PROXY)
}

pub fn generate_with_options(
    protocol: ProxyProtocol,
    port: u16,
    target: &str,
    no_proxy: &str,
) -> AppResult<ProxyCommandBundle> {
    let port = validate_port(u32::from(port), "remotePort", 1024)?;
    let target = DiagnosticTarget::parse(target)?;
    let no_proxy = normalize_no_proxy(no_proxy)?;
    let (clear_old, variables, scheme, ssh_protocol) = match protocol {
        ProxyProtocol::Http => (
            SOCKS_VARIABLES,
            HTTP_VARIABLES,
            "http",
            ssh::ProxyProtocol::Http,
        ),
        ProxyProtocol::Socks5 => (
            HTTP_VARIABLES,
            SOCKS_VARIABLES,
            "socks5h",
            ssh::ProxyProtocol::Socks5,
        ),
    };
    let proxy_url = format!("{scheme}://127.0.0.1:{port}");
    let mut enable = format!("unset {clear_old}");
    let mut fish_enable = format!("set -e {clear_old}");
    for variable in variables.split_ascii_whitespace() {
        enable.push_str(&format!("\nexport {variable}='{proxy_url}'"));
        fish_enable.push_str(&format!("\nset -gx {variable} '{proxy_url}'"));
    }
    enable.push_str(&format!(
        "\nexport no_proxy='{no_proxy}'\nexport NO_PROXY='{no_proxy}'"
    ));
    fish_enable.push_str(&format!(
        "\nset -gx no_proxy '{no_proxy}'\nset -gx NO_PROXY '{no_proxy}'"
    ));

    let pip_command = match protocol {
        ProxyProtocol::Http => format!("pip install --proxy '{proxy_url}' <package>"),
        ProxyProtocol::Socks5 => {
            format!("ALL_PROXY='{proxy_url}' pip install <package>")
        }
    };

    Ok(ProxyCommandBundle {
        enable,
        clear: format!("unset {HTTP_VARIABLES} {SOCKS_VARIABLES} no_proxy NO_PROXY"),
        check: ssh::curl_command(ssh_protocol, port, &target),
        scope: "Run in the remote shell session. Changes affect that shell and its child processes. Clear removes these variables. Restore previous custom values separately.",
        no_proxy: no_proxy.clone(),
        fish_enable,
        fish_clear: format!("set -e {HTTP_VARIABLES} {SOCKS_VARIABLES} no_proxy NO_PROXY"),
        git_command: format!("git -c http.proxy='{proxy_url}' -c https.proxy='{proxy_url}' <command>"),
        pip_command,
        docker_hint: format!(
            "docker build --network=host --build-arg http_proxy='{proxy_url}' --build-arg https_proxy='{proxy_url}' --build-arg no_proxy='{no_proxy}' ."
        ),
        huggingface_hint: format!(
            "https_proxy='{proxy_url}' all_proxy='{proxy_url}' huggingface-cli download <repo>"
        ),
    })
}
