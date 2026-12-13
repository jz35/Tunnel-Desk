<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="TunnelDesk Icon" />

# TunnelDesk

**Share your local proxy with remote Linux servers over SSH reverse tunnels — zero server-side installation required.**

[![Release](https://img.shields.io/github/v/release/jz35/Tunnel-Desk?style=flat-square&color=20586b&label=Release)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-172f42?style=flat-square)](https://github.com/jz35/Tunnel-Desk/releases)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black)](https://react.dev/)

**English** | [简体中文](README.zh-CN.md) · [**Live Interactive Demo**](https://jz35.github.io/Tunnel-Desk/)

<br />

<img src="docs/assets/demo.gif" width="880" alt="TunnelDesk Interactive Workflow Demo" />

</div>

---

## Why TunnelDesk?

When working on remote Linux GPU clusters, cloud VMs, or internal dev machines, downloading packages (`pip`, `npm`, `cargo`, `git`, `docker`, Hugging Face weights, etc.) is often slow or blocked — while your local Mac or Windows machine already has a working VPN / proxy (e.g., `127.0.0.1:7892`).

**TunnelDesk** turns `ssh -R` reverse port forwarding into a clean, reliable, security-first desktop experience:

- **Zero Server Setup** — No daemon, no root privileges, and no remote config edits. Any Linux server with standard `sshd` forwarding works out of the box.
- **Built-in Native Rust SSH** — Powered by [`russh`](https://github.com/Eugeny/russh) + Tokio; no external `ssh` binary dependency, full cancellation & cleanup control, and automatic keepalive / reconnection.
- **Loopback-Only Safety** — Remote listeners bind strictly to `127.0.0.1:<remote_port>` (ports `1024–65535`) and verify binding scope so your proxy is never accidentally exposed to the public internet.

---

## How It Works

```mermaid
flowchart LR
    A["Remote Linux Shell\n(git / pip / curl / cargo)"] -->|"HTTP or SOCKS5\n127.0.0.1:17892"| B["Remote sshd\n(forwarded-tcpip)"]
    B <-->|"Encrypted SSH\nReverse Tunnel"| C["TunnelDesk\n(Rust + Tokio)"]
    C -->|"Local Loopback\n127.0.0.1:7892"| D["Local VPN / Proxy"]
    D --> E["External Network\n(Internet)"]
```

---

## Key Features

| Feature | Description |
| :--- | :--- |
| **Multi-Server Management** | Manage multiple Linux servers concurrently with independent connection lifecycles, live uptime counters, and one-click **Disconnect All**. |
| **HTTP & SOCKS5 Proxies** | Explicitly configure local `HTTP` or `SOCKS5` loopback proxies (`127.0.0.1`, `::1`, `localhost`), with customizable remote listening ports (`1024–65535`). |
| **SSH Auth & Native Keychain** | Supports SSH private keys (with optional encrypted passphrase) and password authentication. Saved secrets live strictly in **macOS Keychain**, **Windows Credential Manager**, or **Linux Secret Service** — never written to plaintext files, and private keys are never copied. |
| **TOFU Host Key Verification** | Interactive SHA-256 host key confirmation on first connect, automatic verification against trusted keys, and hard blocking on unexpected fingerprint changes. |
| **One-Click Proxy Commands** | Generates ready-to-paste `Bash` / `Zsh` snippets to enable proxy env vars (`http_proxy` / `https_proxy` / `all_proxy` / `no_proxy`), test with `curl`, or cleanly `unset` them. |
| **End-to-End Diagnostics** | Test both your **local proxy** (TCP + HTTPS) and the **full remote tunnel path** (remote loopback → SSH → local proxy → target HTTPS URL) with latency & status reporting. |
| **Auto-Reconnect & Clean Shutdown** | Automatic exponential-backoff reconnection for transient drops; gracefully cancels tunnels and releases remote listeners on disconnect or app exit. |
| **Bilingual UI & System Tray** | Native `English` / `简体中文` UI (auto-detected from system locale, toggleable anytime) and minimize-to-tray background operation backed by local SQLite with optimistic revision locking. |

---

## Screenshots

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
      <sub><b>One-Click Proxy Commands</b> — Copy Bash/Zsh enable, check, and unset commands</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-diagnostics.png" alt="Remote Diagnostics Dialog" />
      <br />
      <sub><b>End-to-End Diagnostics</b> — Verify full remote-to-Internet connectivity and latency</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-server-editor.png" alt="Server Editor Dialog" />
      <br />
      <sub><b>Server Configuration</b> — SSH auth, loopback proxy protocol, remote port & auto-reconnect</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-host-key.png" alt="Host Key Verification Dialog" />
      <br />
      <sub><b>Host Key Verification</b> — Inspect SHA-256 fingerprints before sending credentials</sub>
    </td>
  </tr>
</table>

---

## Quick Start

### 1. Download & Install

Download the latest package for your OS from [**GitHub Releases**](https://github.com/jz35/Tunnel-Desk/releases/latest):

- **macOS (Universal)**: Open the `.dmg` and drag **TunnelDesk.app** into **Applications**. If macOS Gatekeeper warns on first launch (unsigned open-source build), right-click → **Open** or run:
  ```bash
  xattr -cr /Applications/TunnelDesk.app
  ```
- **Windows (x64)**: Run the NSIS `.exe` / `.msi` installer, or extract `TunnelDesk-windows-x64-portable.zip` to run directly.
- **Linux (x64)**: Install the `.deb` package (`sudo apt install ./TunnelDesk_*.deb`) or mark the `.AppImage` executable (`chmod +x TunnelDesk_*.AppImage`).

### 2. Connect & Forward

1. Click **Add Server** (`+ 添加服务器`) and enter your Linux server's SSH host, port, username, and authentication method (SSH private key or password).
2. Confirm your local proxy address (default `127.0.0.1:7892`, HTTP or SOCKS5) and desired remote port (default `17892`).
3. Click **Connect** (`连接服务器`), verify the SSH host fingerprint on first connection, and wait for the green **Connected · Proxy Healthy** indicator.
4. Click **Proxy Commands** (`代理命令`), copy the snippet, and run it in your remote Linux terminal:
   ```bash
   unset all_proxy ALL_PROXY
   export http_proxy='http://127.0.0.1:17892'
   export https_proxy='http://127.0.0.1:17892'
   export HTTP_PROXY='http://127.0.0.1:17892'
   export HTTPS_PROXY='http://127.0.0.1:17892'
   export no_proxy='localhost,127.0.0.1,::1'
   export NO_PROXY='localhost,127.0.0.1,::1'
   ```
   > Your remote shell and its child processes (`git`, `pip`, `curl`, `uv`, `cargo`, etc.) will now route traffic through your local proxy!

---

## Security Architecture

- **Loopback-Only Enforcement**: Local proxy targets are restricted to loopback addresses (`127.0.0.1`, `::1`, `localhost`). Remote forwarding always requests `127.0.0.1:<port>` and verifies via remote inspection that `sshd` (`GatewayPorts`) has not bound to `0.0.0.0` or `::`.
- **OS-Native Secret Storage**: Passwords and encrypted key passphrases are stored via **macOS Keychain** (`apple-native-keyring-store`), **Windows Credential Manager** (`windows-native-keyring-store`), or **Linux Secret Service** (`dbus-secret-service-keyring-store`), referenced only by opaque IDs in SQLite and zeroized in memory (`zeroize`).
- **Strict Host Key Trust**: Credentials are never transmitted until the server's SSH host key is verified against the local trust store or explicitly confirmed by the user.
- **No Remote Footprint**: TunnelDesk never modifies remote shell profiles (`.bashrc` / `.zshrc`) and never installs background agents on your servers.

---

## Build from Source

### Prerequisites

- **Node.js** 20+ & **npm**
- **Rust** toolchain (`rustc` / `cargo`, edition 2024)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Windows**: Visual Studio Build Tools (C++ workload) & WebView2
- **Linux (Debian / Ubuntu)**: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libdbus-1-dev`, `libssl-dev`, `build-essential`

### Development & Production Build

```bash
# 1. Clone the repository
git clone https://github.com/jz35/Tunnel-Desk.git
cd Tunnel-Desk

# 2. Install frontend dependencies
npm ci

# 3. Run in desktop development mode
npm run tauri:dev

# 4. Run tests (frontend + Rust backend)
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 5. Build production desktop installer (.app & .dmg on macOS)
npm run tauri:build
```

Built macOS bundles are output to:
- `src-tauri/target/release/bundle/macos/TunnelDesk.app`
- `src-tauri/target/release/bundle/dmg/TunnelDesk_*.dmg`

---

## Tech Stack

| Layer | Technology |
| :--- | :--- |
| **Desktop Shell** | [Tauri 2](https://tauri.app/) (IPC, System Tray, Dialogs, Clipboard, Bundler) |
| **Frontend** | [React 19](https://react.dev/) + TypeScript 5.9 + [Vite 7](https://vite.dev/) |
| **Backend Runtime** | Rust (Edition 2024) + [Tokio](https://tokio.rs/) async runtime |
| **SSH Engine** | [`russh`](https://github.com/Eugeny/russh) (pure-Rust SSH client & reverse TCP forwarding) |
| **Persistence** | SQLite via [`rusqlite`](https://github.com/rusqlite/rusqlite) (bundled, dedicated worker thread) |
| **Credential Store** | `keyring-core` + `apple-native-keyring-store` / `windows-native-keyring-store` / `dbus-secret-service-keyring-store` |
| **Testing** | Vitest + React Testing Library + Rust integration test suite |

---

## Roadmap & Contributing

- [v0.2 Open-Source Roadmap](docs/v0.2-open-source-roadmap.md) — Upcoming milestones (`~/.ssh/config` import, `ssh-agent`, `ProxyJump`, live traffic metrics, and v0.3 local/remote forwarding)
- [Good First Issues](docs/good-first-issues.md) — Curated starter tasks for new contributors

---

## Contributing, Security & License

- [Contributing Guide](CONTRIBUTING.md)
- [Security Policy](SECURITY.md)
- [Changelog](CHANGELOG.md)
- [MIT License](LICENSE)

---

## Repository Structure

```text
Tunnel-Desk/
├── src/                    # React + TypeScript desktop UI
│   ├── api/                # Typed Tauri IPC client
│   ├── components/         # Sidebar, ConnectionPanel, Dialogs, ActivityLog
│   ├── state/              # Store & real-time Tauri event subscription
│   └── styles/             # Design tokens & stylesheets
├── src-tauri/              # Rust backend & Tauri configuration
│   ├── src/
│   │   ├── ssh/            # russh client, auth, forwarding & remote exec
│   │   ├── tunnel/         # Tunnel supervisor, lifecycle & retry logic
│   │   ├── diagnostics.rs  # Local & end-to-end remote proxy probes
│   │   ├── credentials.rs  # macOS Keychain & Windows Credential Manager
│   │   ├── host_keys.rs    # TOFU host key trust store
│   │   ├── storage.rs      # SQLite persistence & migrations
│   │   └── proxy_commands.rs
│   └── tests/              # Rust lifecycle, storage, credential & contract tests
├── docs/                   # Design docs & README visual assets
└── demo/                   # Standalone static UI preview
```
