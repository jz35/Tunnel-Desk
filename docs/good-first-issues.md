# Good First Issues & Contributor Starter Guide

Welcome! Below are well-scoped, self-contained tasks ideal for first-time contributors to **TunnelDesk**. Each task has clear boundaries, exact file pointers, and straightforward verification criteria.

Before starting, please read [CONTRIBUTING.md](../CONTRIBUTING.md).

---

## 1. PowerShell & Nushell Proxy Command Snippets
- **Labels**: `good first issue`, `enhancement`
- **Scope**: Add PowerShell (`$env:HTTP_PROXY = ...`) and/or Nushell (`$env.HTTP_PROXY = ...`) command generation alongside Bash/Zsh/Fish in the proxy commands bundle.
- **Files to touch**:
  - `src-tauri/src/proxy_commands.rs`
  - `src-tauri/tests/proxy_commands_tests.rs`
  - `src/types/contracts.ts`
  - `src/components/ProxyCommandsDialog.tsx`
  - `src/i18n/messages.ts`
- **Acceptance criteria**:
  - Ports and URLs remain strictly validated/quoted with zero injection risk.
  - Both `zh-CN` and `en-US` UI labels are added.
  - Unit tests cover generated syntax and `unset` / `Remove-Item Env:` cleanup.

---

## 2. Click-to-Copy Server Endpoint Pill
- **Labels**: `good first issue`, `ui`
- **Scope**: Allow clicking the `user@host:port` endpoint badge in the server header to copy it to the clipboard with a subtle "Copied" feedback state.
- **Files to touch**:
  - `src/components/ConnectionPanel.tsx`
  - `src/api/desktop.ts`
  - `src/i18n/messages.ts`
  - `src/styles/app.css`
- **Acceptance criteria**:
  - Uses `desktop.copy(...)` safely with graceful error handling outside Tauri.
  - Accessible `aria-label` and keyboard focus style preserved.

---

## 3. Additional Local Proxy Client Presets
- **Labels**: `good first issue`, `enhancement`
- **Scope**: Expand the local proxy auto-detection candidate table with additional common developer proxy ports (e.g., Privoxy `8118`, Polipo `8123`, Shadowsocks `1086`).
- **Files to touch**:
  - `src-tauri/src/diagnostics.rs`
  - `src-tauri/tests/diagnostics_tests.rs`
- **Acceptance criteria**:
  - Ports remain deduplicated and bound strictly to `127.0.0.1` loopback probing with bounded timeout.

---

## 4. Export Sanitized Activity Log
- **Labels**: `good first issue`, `enhancement`
- **Scope**: Add a "Copy / Export" action on the Activity Log panel that formats recent state changes and probe results into sanitized plain text for bug reports.
- **Files to touch**:
  - `src/components/ActivityLog.tsx`
  - `src/i18n/messages.ts`
  - `src/utils/format.ts`
- **Acceptance criteria**:
  - Never includes passwords, private key contents, or raw filesystem key paths.
  - Works in both `zh-CN` and `en-US`.

---

## 5. Keyboard Shortcuts for Common Actions
- **Labels**: `good first issue`, `ux`
- **Scope**: Add keyboard shortcuts in the main workspace (e.g., `Ctrl/Cmd+N` to add server, `Ctrl/Cmd+,` to open Settings, `Up/Down` arrows to switch servers when sidebar is focused).
- **Files to touch**:
  - `src/App.tsx`
  - `src/components/ServerSidebar.tsx`
- **Acceptance criteria**:
  - Shortcuts do not hijack typing inside `<input>`, `<select>`, or open `<dialog>` elements.
  - Covered by Vitest + React Testing Library tests.

---

## 6. Community UI Translations (Additional Locales)
- **Labels**: `good first issue`, `i18n`
- **Scope**: Add community translations (e.g., `ja-JP`, `ko-KR`, `de-DE`, or `fr-FR`) using the typed `Messages` interface in `src/i18n/messages.ts`.
- **Files to touch**:
  - `src/i18n/messages.ts`
  - `src/i18n/index.tsx`
  - `src/components/SettingsDialog.tsx`
  - `src/i18n/i18n.test.tsx`
- **Acceptance criteria**:
  - TypeScript enforces 100% key parity with `Messages`.
  - Key parity test passes in Vitest.
