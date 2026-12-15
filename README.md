<div align="center">

<img src="docs/assets/hero-banner.jpg" width="880" alt="TunnelDesk — Share your local proxy with remote Linux and GPU servers over SSH reverse tunnels" />

<br />

# TunnelDesk

**Share your laptop's proxy with remote Linux & GPU servers over SSH reverse tunnels — nothing to install on the server.**

[![Release](https://img.shields.io/github/v/release/jz35/Tunnel-Desk?style=flat-square&color=16a34a&label=Release)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/jz35/Tunnel-Desk/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/jz35/Tunnel-Desk/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-1e293b?style=flat-square)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)

**English** | [简体中文](README.zh-CN.md) · [🌐 Live Interactive Demo](https://jz35.github.io/Tunnel-Desk/) · [📦 Download v0.2.2](https://github.com/jz35/Tunnel-Desk/releases/latest) · [📝 Changelog](CHANGELOG.md)

<br />

<img src="docs/assets/demo.gif" width="880" alt="TunnelDesk v0.2.2 Interactive Demo" />

<sub>Want to click around first? Open the <a href="https://jz35.github.io/Tunnel-Desk/"><b>v0.2.2 Live Browser Sandbox</b></a> — test one-click <code>PermitUserEnvironment</code> for Remote IDEs, ProxyJump bastions, live throughput sparklines, <code>~/.ssh/config</code> import, and proxy templates with zero install.</sub>

</div>

---

## 🤔 Why TunnelDesk?

If you work on lab GPU containers, cloud VMs, or internal build boxes, you've probably hit these exact annoyances:

- `git clone`, `pip` / `uv`, `docker pull`, and Hugging Face downloads crawl or time out — even though your laptop already has a fast local proxy (Clash, Mihomo, v2rayN, Surge) running on `127.0.0.1`.
- **Antigravity, VS Code Remote, or Cursor** connects to the server over SSH, but Google sign-in and extensions time out because non-interactive SSH sessions never read `~/.bashrc`.
- Hand-typed `ssh -R` commands drop silently, get messy with bastion jump hosts, and risk exposing your proxy on `0.0.0.0` if `GatewayPorts` is misconfigured.

**TunnelDesk** wraps all of this into a native Rust (`russh` + Tokio) and Tauri 2 desktop app. No server agent, no `.bashrc` edits — just click connect.

| Workflow | Raw `ssh -R` CLI | TunnelDesk v0.2.2 |
| :--- | :--- | :--- |
| **Server-side install** | None | **Zero** — works with any standard `sshd` |
| **Antigravity / VS Code Remote** | Skips `~/.bashrc`, OAuth & APIs time out | **Auto-syncs `~/.ssh/environment`** + **one-click `PermitUserEnvironment`**, auto-cleaned on disconnect |
| **Minimal GPU containers** | Breaks without `sudo`, `ss`, or `curl` | **Falls back to `/proc/net/tcp` & `python3`**, detects `root` without needing `sudo` |
| **Passwordless SSH setup** | Manual `ssh-keygen`, copy key, edit config | **One-click Ed25519 keygen/reuse**, remote `authorized_keys`, atomic `~/.ssh/config` upsert |
| **Bastion / Jump hosts** | Manual `-J` chaining | **Built-in `ProxyJump`** (`direct-tcpip`) with independent TOFU verification per hop |
| **Observability** | Silent drops, blind TCP pipe | **1s throughput sparkline**, end-to-end HTTPS probe, fresh-session env verification |
| **Safety & cleanup** | Easy to leak `0.0.0.0` or leave stale ports | **Strict `127.0.0.1` check**, `GatewayPorts` guard, automatic listener release on exit |

---

## ⚙️ How It Works

```mermaid
flowchart LR
    A["Remote Shell / Remote IDE\n(git · pip · uv · huggingface · Antigravity)"] -->|"HTTP or SOCKS5\n127.0.0.1:17892"| B["Remote sshd\n(Loopback Only)"]
    B <-->|"Optional ProxyJump\n(direct-tcpip)"| J["Bastion Host\n(Independent TOFU)"]
    J <-->|"Encrypted SSH\nReverse Tunnel"| C["TunnelDesk\n(Rust · russh + Tokio)"]
    C -->|"Local Loopback\n127.0.0.1:7897 / 10808"| D["Local Proxy\n(Clash · v2rayN · Surge)"]
    D --> E["External Internet"]
```

---

## ✨ What's New & Built-In (v0.2.2)

### 🔌 Remote IDE Proxy Sync & One-Click `PermitUserEnvironment`
- **Managed `~/.ssh/environment`**: When enabled, TunnelDesk writes a marked proxy block on connect and removes it on disconnect or exit — no stale dead ports left behind.
- **One-click `sshd_config` fix**: When `PermitUserEnvironment` is disabled (or omitted, since OpenSSH defaults to `no`), TunnelDesk shows a clear warning banner. If you have `root` or passwordless `sudo`, one click backs up `/etc/ssh/sshd_config`, writes `PermitUserEnvironment yes`, validates with `sshd -t` (auto-rolling back on error), reloads `sshd`, and **verifies the proxy in a fresh SSH session**.
- **Container-friendly**: Auto-detects `id -u` instead of hardcoding `sudo`, and supports reload chains from `systemctl` / `service` / `launchctl` down to pidfile `kill -HUP` and `pkill -HUP -x sshd`.

### 🔑 One-Click Passwordless SSH & Ecosystem Fit
- **Key & `~/.ssh/config` provisioning**: Generate or reuse an Ed25519 key (without touching encrypted keys), install it idempotently into `~/.ssh/authorized_keys`, update `~/.ssh/config` atomically (with `.bak.tunneldesk` backup and `RemoteForward` conflict detection), and promote the server to private-key auth.
- **Native `ProxyJump` & `ssh-agent`**: Tunnel through lab or corporate jump hosts with separate TOFU verification per hop, and authenticate via `SSH_AUTH_SOCK` (macOS/Linux) or the Windows OpenSSH Agent pipe.
- **Batch `~/.ssh/config` import**: Parses `Host`, `HostName`, `Port`, `User`, `IdentityFile`, `ProxyJump`, and recursive `Include` (with cycle/depth guards) and assigns sequential remote ports.

### 🐳 Minimal Container Fallbacks & Live Metrics
- **Works on stripped-down Docker images**: Missing `ss`/`netstat`? Falls back to `/proc/net/tcp(6)`. Missing `curl`? Falls back to a zero-dependency `python3` stdlib probe.
- **Live throughput & multi-tool templates**: Atomic byte counters stream upload/download rates and active channels every second without inspecting payload contents. Auto-detects local proxy ports (Clash / Mihomo / v2rayN / Surge) and generates **Bash/Zsh, Fish, Git, pip, Docker, HuggingFace, and Remote IDE** snippets with custom `NO_PROXY`.

---

## 🖼️ Screenshots

> 👉 Try it right in your browser: [**Live Interactive Demo**](https://jz35.github.io/Tunnel-Desk/) (standalone sandbox, English & Chinese).

<p align="center">
  <img src="docs/assets/screenshot-main.png" width="840" alt="TunnelDesk v0.2.2 Main Workspace" />
  <br />
  <sub><b>Main Workspace</b> — Multi-server sidebar, tunnel route, Remote IDE env status, live throughput sparkline, and activity log</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-proxy-commands.png" alt="Proxy Commands Dialog with Remote IDE tab" />
      <br />
      <sub><b>Proxy & Remote IDE Templates</b> — Bash/Zsh, Fish, Git, pip, Docker, HuggingFace & container-safe <code>sshd_config</code> snippets</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-diagnostics.png" alt="Remote Diagnostics with one-click PermitUserEnvironment" />
      <br />
      <sub><b>End-to-End Diagnostics</b> — Checks <code>PermitUserEnvironment</code> & fresh-session proxy with one-click Enable & Verify</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-server-editor.png" alt="Server Editor Dialog" />
      <br />
      <sub><b>Server Editor</b> — <code>ssh-agent</code> / private key / password auth and <code>ProxyJump</code> bastion config</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-host-key.png" alt="TOFU Host Key Verification Dialog" />
      <br />
      <sub><b>TOFU Host Key Verification</b> — Confirm SHA-256 fingerprints before sending any credentials</sub>
    </td>
  </tr>
</table>

---

## 🚀 Quick Start

### 1. Download & Install

Grab the pre-built binary for your OS from [**GitHub Releases**](https://github.com/jz35/Tunnel-Desk/releases/latest) (built by GitHub Actions with `SHA256SUMS.txt`):

| Platform | Artifacts | Notes |
| :--- | :--- | :--- |
| **Windows (x64)** | `.exe` (NSIS), `.msi`, `-portable.zip` | Run installer or extract portable zip. Scoop manifest in [`packaging/scoop`](packaging/scoop/tunneldesk.json). |
| **macOS (Universal)** | `_universal.dmg` (M1–M4 & Intel) | Drag `TunnelDesk.app` to Applications. For unsigned open-source builds, run `xattr -cr /Applications/TunnelDesk.app` on first launch. Homebrew Cask in [`packaging/homebrew`](packaging/homebrew/tunneldesk.rb). |
| **Linux (x64)** | `.AppImage`, `.deb` | `sudo apt install ./TunnelDesk_*.deb` or `chmod +x TunnelDesk_*.AppImage`. Uses Freedesktop Secret Service keyring. |

### 2. First Tunnel in 30 Seconds

1. **Import or Add a Server**: Click **Import `~/.ssh/config`** to batch-import hosts, or click **+ Add Server** (turn on **Sync `~/.ssh/environment`** if you use Antigravity / VS Code Remote).
2. **Pick Your Local Proxy**: Click **Auto-Detect Local Proxy** to fill Clash / Mihomo / v2rayN / Surge automatically, or enter a loopback host/port.
3. **Connect & Verify**: Click **Connect** and confirm the SHA-256 host key fingerprint. If TunnelDesk warns that `PermitUserEnvironment` is disabled, click **Enable PermitUserEnvironment** and reload your Remote IDE window.
4. **Use in Any Terminal**: Click **Proxy Commands** and paste into your remote shell:
   ```bash
   # Bash / Zsh example
   unset all_proxy ALL_PROXY
   export http_proxy='http://127.0.0.1:17892'
   export https_proxy='http://127.0.0.1:17892'
   export HTTP_PROXY='http://127.0.0.1:17892'
   export HTTPS_PROXY='http://127.0.0.1:17892'
   export no_proxy='localhost,127.0.0.1,::1'
   export NO_PROXY='localhost,127.0.0.1,::1'
   ```

---

## 🛡️ Security Design

- **Loopback-Only Enforcement**: Local proxy targets must resolve to loopback (`127.0.0.1`, `::1`, `localhost`). Remote listeners always request `127.0.0.1:<port>` and verify via `ss`, `netstat`, or `/proc/net/tcp(6)` that `GatewayPorts` hasn't exposed `0.0.0.0` or `::`.
- **Independent TOFU Per Hop**: Credentials are never transmitted until host keys match the local trust store or are explicitly confirmed (separately for bastion and target). Unexpected key changes halt automatic reconnects.
- **OS-Native Credential Vaults + `zeroize`**: Saved secrets live in macOS Keychain, Windows Credential Manager, or Linux Secret Service (`keyring-core`), referenced by opaque UUIDs in SQLite and wiped from memory via `zeroize`.
- **Zero Payload Inspection**: Traffic counters only tally atomic bytes at the forwarding pump — no URLs, headers, or request bodies are parsed or logged.
- **Reversible Remote Changes**: Never touches `.bashrc`/`.zshrc`; managed `~/.ssh/environment` blocks are cleaned on disconnect; `sshd_config` updates always back up first and roll back if `sshd -t` fails.

---

## 🛠️ Build from Source

### Prerequisites

- **Node.js** 20+ & **npm**
- **Rust** toolchain (Edition 2024)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Windows**: Visual Studio Build Tools (C++ workload) & WebView2
- **Linux (Debian / Ubuntu)**: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libdbus-1-dev`, `libssl-dev`, `build-essential`

```bash
git clone https://github.com/jz35/Tunnel-Desk.git
cd Tunnel-Desk
npm ci

# Run in dev mode
npm run tauri:dev

# Run full frontend & Rust test suites
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# Build production installers
npm run tauri:build
```

---

## 💻 Tech Stack & Layout

| Layer | Choice |
| :--- | :--- |
| **Desktop Shell** | [Tauri 2](https://tauri.app/) (typed IPC, system tray, native dialogs, 3-OS bundler) |
| **Frontend** | [React 19](https://react.dev/) + TypeScript 5.9 + [Vite 7](https://vite.dev/) |
| **Backend** | Rust (Edition 2024) + [Tokio](https://tokio.rs/) + [`russh`](https://github.com/Eugeny/russh) |
| **Storage & Vault** | SQLite (`rusqlite` bundled, migrations `001`–`006`) + `keyring-core` native stores |

```text
Tunnel-Desk/
├── src/                    # React 19 + TypeScript UI & zh-CN / en-US i18n
├── src-tauri/              # Rust backend & Tauri config
│   ├── migrations/         # Versioned SQLite migrations (001–006)
│   ├── src/
│   │   ├── ssh/            # russh direct + ProxyJump, auth, forwarding & remote probes
│   │   ├── tunnel/         # Tunnel supervisor, 1s traffic ticker, backoff & fresh-session env check
│   │   ├── ssh_config.rs   # OpenSSH config parser & atomic upsert
│   │   ├── ssh_keys.rs     # Ed25519 key provisioning & authorized_keys install
│   │   ├── diagnostics.rs  # Local proxy auto-detect & end-to-end HTTPS probes
│   │   ├── credentials.rs  # macOS / Windows / Linux native keyring stores
│   │   ├── host_keys.rs    # TOFU host key trust store
│   │   └── proxy_commands.rs
│   └── tests/              # Lifecycle, storage, ssh_config, diagnostics & contract tests
├── demo/                   # Standalone interactive web sandbox (GitHub Pages)
├── packaging/              # Homebrew Cask & Scoop manifests
└── .github/workflows/      # Cross-platform CI, 3-OS Release pipeline & Pages deploy
```

---

## 🗺️ Roadmap & Contributing

- **v0.2.x (Shipped)**: Cross-platform CI/Releases, bilingual UI, `ProxyJump`, `ssh-agent`, `~/.ssh/config` import, live throughput sparkline, Remote IDE `~/.ssh/environment` sync & one-click `PermitUserEnvironment`, one-click SSH key setup, and minimal-container fallbacks. See [v0.2 Roadmap](docs/v0.2-open-source-roadmap.md).
- **v0.3+ (Planned)**: Local port forwarding (`-L`) for TensorBoard / Jupyter / vLLM WebUI, sanitized config export/import, and launch-at-login auto-connect.
- **Contributions welcome**: Check [Good First Issues](docs/good-first-issues.md), [Contributing Guide](CONTRIBUTING.md), and [Security Policy](SECURITY.md).

---

## 📄 License

[MIT License](LICENSE). If TunnelDesk saved you from fighting remote server proxies, feel free to drop a ⭐ on GitHub!
