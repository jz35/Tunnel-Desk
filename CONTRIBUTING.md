# Contributing to TunnelDesk

Thank you for your interest in contributing to **TunnelDesk**!

## Development Prerequisites

- **Node.js** 20+ and **npm**
- **Rust** stable toolchain (`rustc` / `cargo`, Edition 2024)
- **Platform dependencies**:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Visual Studio Build Tools (Desktop development with C++) and WebView2
  - **Linux (Debian / Ubuntu)**:
    ```bash
    sudo apt-get update
    sudo apt-get install -y \
      libwebkit2gtk-4.1-dev build-essential curl wget file \
      libssl-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev
    ```

## Local Workflow

```bash
# 1. Install frontend dependencies
npm ci

# 2. Launch the Tauri desktop app in dev mode
npm run tauri:dev

# 3. Run frontend unit tests and typecheck/build
npm test
npm run build

# 4. Run Rust backend tests
cargo test --manifest-path src-tauri/Cargo.toml --features desktop
```

## Engineering Guidelines

1. **IPC & DTO contracts**: Keep Rust `serde` serialization (`camelCase`) aligned with `src/types/contracts.ts`. Pass `u64` counters/sequences as strings when crossing into JS.
2. **Secrets & security**: Never log secrets, private key contents, or proxy traffic payloads; never persist credentials in `localStorage` or plaintext SQLite columns.
3. **Bilingual UI (i18n)**: All user-facing strings live in `src/i18n/messages.ts`. Any UI text addition or change must update both `zh-CN` and `en-US` dictionaries (and tray labels in `src-tauri/src/desktop.rs` if applicable).
4. **Tests**: Include unit/component tests (Vitest + Testing Library) or Rust integration tests (`src-tauri/tests/`) for behavioral changes.

## Pull Request Process

1. Fork the repository and create a topic branch from `main`.
2. Ensure `npm test`, `npm run build`, and `cargo test --manifest-path src-tauri/Cargo.toml --features desktop` pass.
3. Fill out the pull request template clearly describing what changed and why.
