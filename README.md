<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="TunnelDesk Icon" />

# TunnelDesk

**Share your local proxy with remote Linux & GPU servers over SSH reverse tunnels — zero server setup, built with Rust & Tauri 2.**

[![Release](https://img.shields.io/github/v/release/jz35/Tunnel-Desk?style=flat-square&color=16a34a&label=Release)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/jz35/Tunnel-Desk/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/jz35/Tunnel-Desk/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-1e293b?style=flat-square)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black)](https://react.dev/)

**English** | [简体中文](README.zh-CN.md) · [**Live Interactive Demo**](https://jz35.github.io/Tunnel-Desk/) · [**Download v0.2.1**](https://github.com/jz35/Tunnel-Desk/releases/latest) · [**Changelog**](CHANGELOG.md)

<br />

<img src="docs/assets/demo.gif" width="880" alt="TunnelDesk Interactive Workflow Demo" />

<br />

<sub>Try the brand-new <b>v0.2.1 Interactive Browser Demo</b> (no install required) at <a href="https://jz35.github.io/Tunnel-Desk/"><b>jz35.github.io/Tunnel-Desk</b></a> — test ProxyJump, ssh-agent, ~/.ssh/config import, live traffic sparklines, and multi-shell templates right in your browser.</sub>

</div>

---

## Why TunnelDesk?

When training models on remote GPU clusters, building on cloud VMs, or working behind corporate bastions, fetching packages (`git`, `pip`, `uv`, `cargo`, `npm`, `docker`, Hugging Face weights) is often slow or blocked — while your laptop already has a fast local VPN/proxy running on `127.0.0.1`.

Raw `ssh -R` one-liners break silently, leak ports when `GatewayPorts` is misconfigured, forget bastion hops, and force you to rewrite `export http_proxy=...` on every shell. **TunnelDesk** replaces brittle scripts with a native, security-first desktop workbench:

| Capability | Raw `ssh -R` CLI | TunnelDesk v0.2.1 |
| :--- | :--- | :--- |
| **Server-side installation** | None | **Zero** — works with any standard `sshd` |
| **Bastion / Jump Hosts** | Manual `-J` flags & chained sockets | **Built-in `ProxyJump`** (`direct-tcpip`) with independent TOFU per hop |
| **SSH Authentication** | Re-typing passphrases / external binary | **System `ssh-agent`** (Unix & Windows), private keys, or OS Keychain |
| **Onboarding** | Manual copy-paste of hosts & ports | **One-click `~/.ssh/config` batch import** (`Include`-aware) + **local proxy auto-detect** |
| **Live Observability** | Blind TCP pipe | **1s upload/download sparkline**, active channels, & end-to-end HTTPS probe |
| **Proxy Snippets** | Hand-typed `export` statements | **Bash/Zsh, Fish, Git, pip, Docker, HuggingFace** + custom `NO_PROXY` |
| **Safety & Cleanup** | Easy to expose `0.0.0.0` or leave stale listeners | **Strict `127.0.0.1` verification**, `GatewayPorts` guard, & automatic release on exit |

---

## How It Works

```mermaid
flowchart LR
    A["Remote Linux / GPU Shell\n(git · pip · uv · huggingface · docker)"] -->|"HTTP or SOCKS5\n127.0.0.1:17892"| B["Remote sshd\n(Loopback Only)"]
    B <-->|"Optional ProxyJump\n(direct-tcpip)"| J["Bastion Host\n(Independent TOFU)"]
    J <-->|"Encrypted SSH\nReverse Tunnel"| C["TunnelDesk\n(Pure Rust · russh + Tokio)"]
    C -->|"Local Loopback\n127.0.0.1:7897 / 10808"| D["Local VPN / Proxy\n(Clash · v2rayN · Surge)"]
    D --> E["External Network\n(Internet)"]
```

---

## What's Inside v0.2.1

### SSH Ecosystem Integration
- **`ProxyJump` / Bastion Support**: Tunnel through university clusters or corporate jump hosts via `russh` `direct-tcpip` channels. Both the bastion and target host are independently verified via TOFU, and disconnecting tears down both handles cleanly.
- **System `ssh-agent` Authentication**: Passwordless login via `SSH_AUTH_SOCK` on macOS/Linux and Windows OpenSSH Agent named pipe (`\\.\pipe\openssh-ssh-agent`) — alongside private key files (with optional passphrase) and password auth.
- **One-Click `~/.ssh/config` Import**: Safely parses `Host`, `HostName`, `Port`, `User`, `IdentityFile`, `ProxyJump`, and recursive `Include` directives (with depth/cycle guards and 1 MiB cap) for batch importing with automatic port assignment.

### Real-Time Observability & Diagnostics
- **Live Traffic Sparkline**: Atomic byte counters in the Rust forwarding pump track upload/download throughput, cumulative bytes, and active channels every 1s — **without ever inspecting or logging payload contents**.
- **End-to-End Diagnostics**: Probe your local proxy (TCP + HTTPS) or run a full remote path check (`remote loopback → SSH → local proxy → target HTTPS URL`) with HTTP status and latency reporting.
- **Auto-Reconnect & Clean Shutdown**: Exponential-backoff recovery for transient drops; clean listener cancellation and remote release verification on disconnect or app exit.

### Zero-Friction Proxy Workflow
- **Local Proxy Auto-Detection**: Quickly scans common loopback proxy ports (**Clash / Mihomo** `7890`/`7897`, **v2rayN** `10808`/`10809`, **Surge** `6152`, **Shadowsocks** `1080`) and fills host/port/protocol in one click.
- **Multi-Shell & Tool Templates + Custom `NO_PROXY`**: One-click snippets for **Bash / Zsh**, **Fish** (`set -gx`), **Git** (`git -c http.proxy=...`), **pip**, **Docker**, and **HuggingFace**, honoring your custom `NO_PROXY` bypass list.
- **Bilingual UI & System Tray**: Native **English** / **简体中文** interface (auto-detected, instant toggle) with close-to-tray background operation and optimistic-locked local SQLite storage.

---

## Interactive Demo & Screenshots

> **Want to explore before downloading?** Open the [**Live Interactive Demo**](https://jz35.github.io/Tunnel-Desk/) — a standalone browser sandbox showcasing `ProxyJump` topology, live traffic sparklines, `~/.ssh/config` import, local proxy auto-detect, and multi-shell proxy templates in both English and Chinese.

<p align="center">
  <img src="docs/assets/screenshot-main.png" width="840" alt="TunnelDesk Main Dashboard" />
  <br />
  <sub><b>Main Workspace</b> — Multi-server sidebar, visual tunnel route, health status, session details, and live activity log</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-proxy-commands.png" alt="Proxy Commands Dialog" />
      <br />
      <sub><b>Proxy Command Templates</b> — Bash/Zsh, Fish, Git, pip, Docker & HuggingFace with custom <code>NO_PROXY</code></sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-diagnostics.png" alt="Remote Diagnostics Dialog" />
      <br />
      <sub><b>End-to-End Diagnostics</b> — Verify full remote-to-Internet connectivity, status code, and latency</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-server-editor.png" alt="Server Editor Dialog" />
      <br />
      <sub><b>Server Configuration</b> — SSH auth (<code>ssh-agent</code> / key / password), ProxyJump, auto-detect & remote port</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-host-key.png" alt="Host Key Verification Dialog" />
      <br />
      <sub><b>TOFU Host Key Verification</b> — Inspect SHA-256 fingerprints before transmitting any credentials</sub>
    </td>
  </tr>
</table>

---

## Quick Start

### 1. Download & Install

Grab the pre-built binary for your OS from [**GitHub Releases**](https://github.com/jz35/Tunnel-Desk/releases/latest) (all artifacts include `SHA256SUMS.txt`):

| Platform | Artifacts | Install Notes |
| :--- | :--- | :--- |
| **Windows (x64)** | `.exe` (NSIS), `.msi`, `-portable.zip` | Run installer or extract portable zip directly. Scoop manifest available in [`packaging/scoop`](packaging/scoop/tunneldesk.json). |
| **macOS (Universal)** | `_universal.dmg` (Apple Silicon + Intel) | Drag `TunnelDesk.app` to Applications. For unsigned open-source builds, run `xattr -cr /Applications/TunnelDesk.app` on first launch. Homebrew Cask in [`packaging/homebrew`](packaging/homebrew/tunneldesk.rb). |
| **Linux (x64)** | `.AppImage`, `.deb` | `sudo apt install ./TunnelDesk_*.deb` or `chmod +x TunnelDesk_*.AppImage`. Uses Freedesktop Secret Service keyring. |

### 2. Connect in 30 Seconds

1. **Add or Import Servers**: Click **Import `~/.ssh/config`** to batch-import existing hosts (including `ProxyJump` bastions), or click **+ Add Server** and choose **System SSH Agent**, **SSH Private Key**, or **Password**.
2. **Pick Your Local Proxy**: Click **Auto-Detect Local Proxy** to fill your running Clash / Mihomo / v2rayN / Surge port, or enter a custom loopback address (`127.0.0.1`, `::1`, `localhost`).
3. **Connect & Verify**: Click **Connect**, confirm the SHA-256 host key fingerprint(s) on first connection, and watch live throughput appear once connected.
4. **Enable Proxy in Remote Shell**: Click **Proxy Commands** and paste into your remote terminal:
   ```bash
   # Bash / Zsh (HTTP proxy example)
   unset all_proxy ALL_PROXY
   export http_proxy='http://127.0.0.1:17892'
   export https_proxy='http://127.0.0.1:17892'
   export HTTP_PROXY='http://127.0.0.1:17892'
   export HTTPS_PROXY='http://127.0.0.1:17892'
   export no_proxy='localhost,127.0.0.1,::1'
   export NO_PROXY='localhost,127.0.0.1,::1'
   ```
   > Need Fish, one-off `git -c`, `pip`, `docker`, or `huggingface-cli`? Switch tabs inside the **Proxy Commands** dialog.

---

## Security Architecture

- **Loopback-Only Enforcement**: Local proxy targets are strictly limited to loopback addresses (`127.0.0.1`, `::1`, `localhost`). Remote forwarding always requests `127.0.0.1:<port>` and runs a remote listener check (`ss` / `netstat`) to abort if `sshd` (`GatewayPorts`) exposes `0.0.0.0` or `::`.
- **Independent TOFU Host Key Trust**: Credentials are never sent before verifying the SHA-256 host key against the local trust store (for both bastion and target when `ProxyJump` is enabled). Unexpected key changes block unattended reconnects.
- **OS-Native Credential Vaults + `zeroize`**: Saved secrets live exclusively in **macOS Keychain**, **Windows Credential Manager**, or **Linux Secret Service** (`keyring-core`), referenced by opaque UUIDs in SQLite and wiped from memory via `zeroize`.
- **Zero Payload Inspection**: Traffic counters only increment atomic byte counts on the forwarding pump — no URLs, headers, or request payloads are parsed or stored.
- **Zero Remote Footprint**: TunnelDesk never edits remote `.bashrc`/`.zshrc` files and never installs server-side agents.

---

## Build from Source

### Prerequisites

- **Node.js** 20+ & **npm**
- **Rust** toolchain (`rustc` / `cargo`, Edition 2024)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Windows**: Visual Studio Build Tools (C++ workload) & WebView2
- **Linux (Debian / Ubuntu)**: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libdbus-1-dev`, `libssl-dev`, `build-essential`

```bash
# 1. Clone & install frontend dependencies
git clone https://github.com/jz35/Tunnel-Desk.git
cd Tunnel-Desk
npm ci

# 2. Run desktop app in development mode
npm run tauri:dev

# 3. Run full test suites (Vitest + Rust unit & integration tests)
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 4. Build production installers
npm run tauri:build
```

---

## Tech Stack

| Layer | Technology |
| :--- | :--- |
| **Desktop Shell** | [Tauri 2](https://tauri.app/) (Typed IPC, System Tray, Native Dialogs, Clipboard, Cross-Platform Bundler) |
| **Frontend** | [React 19](https://react.dev/) + TypeScript 5.9 + [Vite 7](https://vite.dev/) |
| **Backend Runtime** | Rust (Edition 2024) + [Tokio](https://tokio.rs/) async runtime |
| **SSH Engine** | [`russh`](https://github.com/Eugeny/russh) (pure-Rust SSH client, `direct-tcpip` ProxyJump, `ssh-agent`, reverse forwarding) |
| **Persistence** | SQLite via [`rusqlite`](https://github.com/rusqlite/rusqlite) (bundled, versioned migrations `001`–`005`, dedicated worker thread) |
| **Credential Store** | `keyring-core` + `apple-native-keyring-store` / `windows-native-keyring-store` / `dbus-secret-service-keyring-store` |
| **Testing & CI** | Vitest + React Testing Library + Rust integration tests + GitHub Actions (macOS / Windows / Linux) |

---

## Roadmap & Contributing

- **v0.2 (Completed)**: Open-source governance, full `zh-CN`/`en-US` i18n, cross-platform CI/Releases, `~/.ssh/config` import, `ssh-agent`, `ProxyJump`, live traffic sparkline, local proxy auto-detect, and multi-shell/tool templates with `NO_PROXY`. See [v0.2 Open-Source Roadmap](docs/v0.2-open-source-roadmap.md).
- **v0.3+ (Planned)**: Local port forwarding (`-L`) for TensorBoard/Jupyter/vLLM WebUI, sanitized config export/import, and launch-at-login auto-connect.
- **Want to contribute?** Check out [Good First Issues](docs/good-first-issues.md), [Contributing Guide](CONTRIBUTING.md), [Security Policy](SECURITY.md), and [Release & Packaging Guide](docs/release-and-packaging.md).

---

## Repository Structure

```text
Tunnel-Desk/
├── src/                    # React 19 + TypeScript desktop UI & i18n
│   ├── api/                # Typed Tauri IPC client
│   ├── components/         # Sidebar, ConnectionPanel, SshConfigImportDialog, Settings, Modals
│   ├── i18n/               # zh-CN & en-US message catalogs + parity tests
│   └── state/              # Store, live traffic series & Tauri event bridge
├── src-tauri/              # Rust backend & Tauri configuration
│   ├── migrations/         # Versioned SQLite schema migrations (001–005)
│   ├── src/
│   │   ├── ssh/            # russh client (direct + ProxyJump), auth (agent/key/pass), forwarding
│   │   ├── tunnel/         # Tunnel supervisor, 1s traffic ticker, lifecycle & retry backoff
│   │   ├── ssh_config.rs   # Safe OpenSSH config & Include parser with ProxyJump resolution
│   │   ├── diagnostics.rs  # Local proxy auto-detect & end-to-end remote HTTPS probes
│   │   ├── credentials.rs  # macOS Keychain, Windows Credential Manager & Linux Secret Service
│   │   ├── host_keys.rs    # TOFU host key trust store
│   │   ├── storage.rs      # SQLite worker & optimistic locking
│   │   └── proxy_commands.rs
│   └── tests/              # Rust lifecycle, storage, ssh_config, diagnostics & contract tests
├── demo/                   # Standalone OLED interactive web demo (deployed to GitHub Pages)
├── packaging/              # Homebrew Cask & Scoop manifests
├── docs/                   # Roadmap, architecture docs & visual assets
└── .github/workflows/      # Cross-platform CI, 3-OS Release pipeline & GitHub Pages deploy
```

---

## License

Released under the [MIT License](LICENSE). If TunnelDesk helps your remote workflow, consider giving it a ⭐ on GitHub!
