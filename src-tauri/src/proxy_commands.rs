use serde::Serialize;

use crate::{
    diagnostics::DiagnosticTarget,
    error::AppResult,
    models::{AppSettings, DEFAULT_NO_PROXY, ProxyProtocol, normalize_no_proxy, validate_port},
    ssh,
};

const HTTP_VARIABLES: &str = "http_proxy https_proxy HTTP_PROXY HTTPS_PROXY";
const SOCKS_VARIABLES: &str = "all_proxy ALL_PROXY";
pub(crate) const REMOTE_ENV_BEGIN: &str = "# >>> TunnelDesk managed >>>";
pub(crate) const REMOTE_ENV_END: &str = "# <<< TunnelDesk managed <<<";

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
    pub ssh_env_enable: String,
    pub ssh_env_clear: String,
    pub sshd_permit_env_command: String,
}

pub fn remote_env_lines(protocol: ProxyProtocol, port: u16, no_proxy: &str) -> Vec<String> {
    let (scheme, vars) = match protocol {
        ProxyProtocol::Http => ("http", HTTP_VARIABLES),
        ProxyProtocol::Socks5 => ("socks5h", SOCKS_VARIABLES),
    };
    let proxy_url = format!("{scheme}://127.0.0.1:{port}");
    let mut lines = Vec::with_capacity(8);
    lines.push(REMOTE_ENV_BEGIN.to_owned());
    for variable in vars.split_ascii_whitespace() {
        lines.push(format!("{variable}={proxy_url}"));
    }
    lines.push(format!("no_proxy={no_proxy}"));
    lines.push(format!("NO_PROXY={no_proxy}"));
    lines.push(REMOTE_ENV_END.to_owned());
    lines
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

    let env_lines = remote_env_lines(protocol, port, &no_proxy).join("\n");
    let ssh_env_enable = format!(
        "mkdir -p ~/.ssh && chmod 700 ~/.ssh && \\\n\
         {{ [ -f ~/.ssh/environment ] && awk '/^{REMOTE_ENV_BEGIN}$/{{skip=1;next}} /^{REMOTE_ENV_END}$/{{skip=0;next}} !skip' ~/.ssh/environment || true; }} > ~/.ssh/environment.tmp && \\\n\
         cat <<'EOF' >> ~/.ssh/environment.tmp\n{env_lines}\nEOF\n\
         chmod 600 ~/.ssh/environment.tmp && mv -f ~/.ssh/environment.tmp ~/.ssh/environment"
    );
    let ssh_env_clear = format!(
        "if [ -f ~/.ssh/environment ]; then\n\
           awk '/^{REMOTE_ENV_BEGIN}$/{{skip=1;next}} /^{REMOTE_ENV_END}$/{{skip=0;next}} !skip' ~/.ssh/environment > ~/.ssh/environment.tmp\n\
           if [ -s ~/.ssh/environment.tmp ]; then chmod 600 ~/.ssh/environment.tmp && mv -f ~/.ssh/environment.tmp ~/.ssh/environment; else rm -f ~/.ssh/environment.tmp ~/.ssh/environment; fi\n\
         fi"
    );
    let sshd_permit_env_command = String::from(
        "S=\"\"; [ \"$(id -u)\" -ne 0 ] && S=\"sudo\"; \\\n\
         ([ -f /etc/ssh/sshd_config.bak.tunneldesk ] || $S cp /etc/ssh/sshd_config /etc/ssh/sshd_config.bak.tunneldesk) && \\\n\
         $S sh -c 'awk '\\''BEGIN{done=0} /^[[:space:]]*#?[[:space:]]*PermitUserEnvironment([[:space:]]|$)/ && !done {print \"PermitUserEnvironment yes\"; done=1; next} {print} END{if(!done) print \"PermitUserEnvironment yes\"}'\\'' /etc/ssh/sshd_config > /etc/ssh/sshd_config.tunneldesk.tmp && chmod 600 /etc/ssh/sshd_config.tunneldesk.tmp && mv -f /etc/ssh/sshd_config.tunneldesk.tmp /etc/ssh/sshd_config' && \\\n\
         $S sshd -t && \\\n\
         ($S systemctl reload sshd 2>/dev/null || $S systemctl reload ssh 2>/dev/null || $S service ssh reload 2>/dev/null || $S launchctl kickstart -k system/com.openssh.sshd 2>/dev/null || { P=\"$(cat /run/sshd.pid /var/run/sshd.pid 2>/dev/null | head -n 1)\"; [ -n \"$P\" ] && $S kill -HUP \"$P\"; } || $S pkill -HUP -x sshd)"
    );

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
        ssh_env_enable,
        ssh_env_clear,
        sshd_permit_env_command,
    })
}
