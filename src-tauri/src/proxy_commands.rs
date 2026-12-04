use serde::Serialize;

use crate::{
    diagnostics::DiagnosticTarget,
    error::AppResult,
    models::{AppSettings, ProxyProtocol, validate_port},
    ssh,
};

const HTTP_VARIABLES: &str = "http_proxy https_proxy HTTP_PROXY HTTPS_PROXY";
const SOCKS_VARIABLES: &str = "all_proxy ALL_PROXY";
const BYPASS: &str = "localhost,127.0.0.1,::1";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyCommandBundle {
    pub enable: String,
    pub clear: String,
    pub check: String,
    pub scope: &'static str,
}

pub fn generate(protocol: ProxyProtocol, port: u16) -> AppResult<ProxyCommandBundle> {
    generate_with_target(protocol, port, &AppSettings::default().diagnostic_url)
}

pub fn generate_with_target(
    protocol: ProxyProtocol,
    port: u16,
    target: &str,
) -> AppResult<ProxyCommandBundle> {
    let port = validate_port(u32::from(port), "remotePort", 1024)?;
    let target = DiagnosticTarget::parse(target)?;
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
    let mut enable = format!("unset {clear_old}");
    for variable in variables.split_ascii_whitespace() {
        enable.push_str(&format!(
            "\nexport {variable}='{scheme}://127.0.0.1:{port}'"
        ));
    }
    enable.push_str(&format!(
        "\nexport no_proxy='{BYPASS}'\nexport NO_PROXY='{BYPASS}'"
    ));
    Ok(ProxyCommandBundle {
        enable,
        clear: format!("unset {HTTP_VARIABLES} {SOCKS_VARIABLES} no_proxy NO_PROXY"),
        check: ssh::curl_command(ssh_protocol, port, &target),
        scope: "Run in the remote Bash or Zsh session. Changes affect that shell and its child processes. Clear removes these variables. Restore previous custom values separately.",
    })
}
