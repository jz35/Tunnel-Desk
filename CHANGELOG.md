# Changelog

All notable changes to **TunnelDesk** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.5] - 2026-12-25

### Added
- **Remote Toolkit (Post-Connect On-Demand Tool Installer)**:
  - Added read-only remote environment inspection (`inspect_remote_tools`) detecting OS, CPU architecture, package manager (`apt`/`dnf`/`yum`/`apk`/`brew`), privilege level (`root` / passwordless `sudo`), and installation status/versions for 6 Tier-1 tools: **Git**, **tmux**, **Node.js (LTS v22)**, **Codex CLI (`@openai/codex`)**, **uv**, and **Miniconda**.
  - Added non-blocking streaming remote installer (`start_tool_install` / `cancel_tool_install` / `tool_install_updated`) with allowlisted Rust-generated scripts, automatic dependency resolution (auto-selecting `Node.js` when `Codex CLI` is chosen), proxy injection (`http_proxy`/`https_proxy` & `apt-get Acquire::*::Proxy`), `/usr/local/bin` symlinking for non-interactive SSH compatibility, command preview, and live terminal log output.

## [0.2.4] - 2026-12-21

### Added
- **Automatic `~/.ssh/known_hosts` Sync on SSH Key Setup**:
  - Syncs trusted host keys from TunnelDesk's `trusted_host_keys` store (for both target servers and `ProxyJump` bastion hosts) into OpenSSH's `~/.ssh/known_hosts` during one-click SSH key & config setup (`setup_ssh_key`), preventing `HOSTKEY_REJECTED` errors in non-interactive Remote IDEs (Antigravity / VS Code Remote / Cursor).
  - Handles standard port 22 and `[host]:port` entries idempotently, updates rotated host keys cleanly, and preserves sibling hosts on comma-separated `known_hosts` lines.

## [0.2.3] - 2026-12-17

### Fixed
- **One-Click `PermitUserEnvironment` & Manual Fix Command Quoting**:
  - Fixed a Rust string escaping bug (`'\''` → `'\\''`) in `RemoteProbe::EnablePermitUserEnvironment` and the generated `sshd_config` fix command that caused remote `/bin/sh` syntax errors before updating `/etc/ssh/sshd_config`.
  - Added explicit localized error messages (`zh-CN` / `en-US`) for `listenerExecUnavailable`, `listenerOutputInvalid`, `listenerCheckTimedOut`, and `sshTimeout` instead of falling back to a generic failure notice.

### Changed
- **Brand Identity & Visual Assets**:
  - Adopted the new **Encrypted Node Conduit** logo across the desktop app, platform icons (`.icns`, `.ico`, PNGs), favicon, interactive demo, and refreshed README screenshots/GIF.

## [0.2.2] - 2026-12-15

### Added
- **Remote IDE / Non-Interactive SSH Proxy Sync & One-Click `PermitUserEnvironment` Setup**:
  - Added per-server `syncRemoteEnv` option (SQLite `v6`) to write a managed proxy block to remote `~/.ssh/environment` on connect and automatically clean it up on disconnect/exit.
  - Added `inspect_remote_env` diagnostics for `~/.ssh/environment`, `sshd` `PermitUserEnvironment` / `UsePAM`, privilege detection (`canConfigureSshd`), and fresh-session proxy verification (opening a short-lived SSH check so newly written/reloaded settings are verified accurately).
  - Added one-click **Enable `PermitUserEnvironment`** (`enable_permit_user_environment`) with `/etc/ssh/sshd_config.bak.tunneldesk` backup, `sshd -t` validation (auto-rollback on error), and container-safe reload (`systemctl` / `service` / `launchctl` / pidfile `kill -HUP` / `pkill -HUP -x sshd`), plus prominent warning banners and Remote IDE window reload reminders.
  - Added a **Remote IDE** tab in Proxy Commands with copyable `~/.ssh/environment` snippets and a root/container-safe `sshd_config` command (auto-detecting `id -u` instead of hardcoding `sudo`).
- **Automated & One-Click Passwordless SSH Setup**:
  - Added `ssh_keys` local Ed25519 keypair provisioning (reusing existing keys without overwriting encrypted keys), idempotent remote `~/.ssh/authorized_keys` installation, and atomic `~/.ssh/config` upsert with `.bak.tunneldesk` backup and `RemoteForward` port-conflict detection.
  - Supports both automatic post-login setup (`autoSetupSshKey`) and on-demand one-click setup while connected, promoting password profiles to private-key auth automatically.
- **Minimal Linux Server & Container Fallbacks**:
  - Added `/proc/net/tcp` (+ `/proc/net/tcp6`) fallback for remote listener verification when `ss` and `netstat` are unavailable, and a zero-dependency `python3` stdlib fallback for remote HTTPS proxy checks when `curl` is missing.
- **Cross-Platform Hardening (Windows / macOS / Linux)**:
  - Handled macOS Dock reopen when closed to tray, atomic `0o600` permissions for Unix SSH keys/configs, cross-platform `~` key path expansion, portable POSIX `sshd_config` command generation, and explicit platform bundle targets in `.github/workflows/release.yml`.

## [0.2.1] - 2026-12-13

### Added
- **ProxyJump / Bastion tunneling**: Connect through an SSH jump host (`direct-tcpip` channel) with independent TOFU host-key verification and `ssh-agent` or private-key authentication, plus UI configuration and `ProxyJump` resolution in `~/.ssh/config` import.
- **System `ssh-agent` authentication**: Passwordless authentication via `SSH_AUTH_SOCK` (macOS/Linux) and Windows OpenSSH named pipe (`\\.\pipe\openssh-ssh-agent`).
- **One-click `~/.ssh/config` import**: Safe OpenSSH config parser (`Host`, `HostName`, `Port`, `User`, `IdentityFile`, `ProxyJump`, recursive `Include` with depth/cycle guards) and batch import modal.
- **Live tunnel traffic observability**: Zero-inspection atomic upload/download byte counters and active channel tracking pushed every 1s with an inline SVG throughput sparkline.
- **Local proxy port auto-detection**: Fast loopback probing for common proxy ports (Clash/Mihomo, v2rayN, Surge, Shadowsocks) during server setup and settings configuration.
- **Expanded proxy templates & `NO_PROXY`**: Custom `NO_PROXY` bypass list persisted in SQLite (`v3`) plus Fish shell, Git, pip, Docker, and HuggingFace command snippets.
- **Public roadmap & contributor docs**: Added `docs/good-first-issues.md` and roadmap links in READMEs.

## [0.2.0] - 2026-12-11

### Added
- Open-source repository standards: `LICENSE` (MIT), `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, GitHub Issue/PR templates, and automated GitHub Pages deployment for `demo/`.
- Full desktop UI and native system tray internationalization (`zh-CN` / `en-US`) with automatic system language detection, sidebar quick toggle, and persistent preference in Settings.
- Linux native credential store support via Freedesktop Secret Service (`dbus-secret-service-keyring-store` with `crypto-rust`), plus graceful tray fallback when a status notifier daemon is unavailable.
- Cross-platform CI (`ubuntu-22.04`, `macos-latest`, `windows-latest`) and unified release workflow producing macOS universal `.dmg`, Windows NSIS/MSI/portable `.zip`, Linux `.AppImage`/`.deb`, and `SHA256SUMS.txt`.
- Ready-to-publish Homebrew Cask (`packaging/homebrew/tunneldesk.rb`), Scoop manifest (`packaging/scoop/tunneldesk.json`), and maintainer guide (`docs/release-and-packaging.md`).

## [0.1.0] - 2026-12-09

### Added
- Initial Tauri 2 + React 19 + Rust (`russh` + Tokio) desktop release for macOS and Windows.
- Multi-server SSH reverse tunnel management (`127.0.0.1` loopback-only binding and `GatewayPorts` check).
- Explicit HTTP / SOCKS5 local proxy configuration and end-to-end local & remote diagnostics.
- TOFU SHA-256 host key verification, native OS credential storage (macOS Keychain & Windows Credential Manager), and `zeroize` secret cleanup.
- One-click Bash/Zsh proxy command snippets, auto-reconnect backoff, SQLite storage with optimistic locking, and close-to-tray lifecycle.
