# Release & Packaging Guide

This guide covers automated cross-platform releases, GitHub Pages Live Demo deployment, Homebrew/Scoop packaging, and enabling signed in-app auto-updates.

---

## 1. Automated Cross-Platform Releases

[`.github/workflows/release.yml`](../.github/workflows/release.yml) builds and publishes assets for all three desktop platforms when pushing a `v*` tag (or running `workflow_dispatch`):

| Platform | Artifacts Produced |
| :--- | :--- |
| **macOS** (`universal-apple-darwin`) | `.dmg` |
| **Windows** (`x64`) | NSIS `.exe` installer, `.msi` installer, `TunnelDesk-windows-x64-portable.zip` |
| **Linux** (`ubuntu-22.04`, `x64`) | `.deb`, `.AppImage` |
| **Verification** | `SHA256SUMS.txt` |

### Creating a Release

```bash
# 1. Update version in package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json, and CHANGELOG.md
# 2. Commit changes, then create and push an annotated tag:
git tag -a v0.2.0 -m "Release v0.2.0"
git push origin v0.2.0
```

---

## 2. GitHub Pages Live Demo

[`.github/workflows/pages-demo.yml`](../.github/workflows/pages-demo.yml) deploys `demo/` automatically on pushes to `main`.

**One-time repository setup**:
1. Open **Settings → Pages** on GitHub.
2. Under **Build and deployment → Source**, select **GitHub Actions**.
3. Trigger the workflow once (or push a change under `demo/`), then verify the live site at `https://jz35.github.io/Tunnel-Desk/`.

---

## 3. Package Managers

### Homebrew Cask (macOS)

A starter cask formula is provided at [`packaging/homebrew/tunneldesk.rb`](../packaging/homebrew/tunneldesk.rb).

1. Create a tap repository named `jz35/homebrew-tap` and copy `tunneldesk.rb` into `Casks/tunneldesk.rb`.
2. Update `version` and `sha256` from the release `SHA256SUMS.txt`.
3. Users can then install via:
   ```bash
   brew install --cask jz35/tap/tunneldesk
   ```

### Scoop (Windows)

A starter manifest is provided at [`packaging/scoop/tunneldesk.json`](../packaging/scoop/tunneldesk.json).

1. Create a Scoop bucket repository (e.g., `jz35/scoop-bucket`) and copy `tunneldesk.json` into `bucket/tunneldesk.json`.
2. Fill in `version` and `hash` from `SHA256SUMS.txt`.
3. Users can then install via:
   ```powershell
   scoop bucket add tunneldesk https://github.com/jz35/scoop-bucket
   scoop install tunneldesk
   ```

---

## 4. Enabling In-App Auto-Updater (`tauri-plugin-updater`)

In-app updates require a minisign keypair so unsigned releases do not fail verification. Once ready to enable signing:

1. Generate a signing keypair locally (never commit the private key):
   ```bash
   npx tauri signer generate -w ~/.tauri/tunneldesk.key
   ```
2. Add `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if encrypted) to GitHub **Repository Secrets**.
3. Add `tauri-plugin-updater` to `src-tauri/Cargo.toml`, `@tauri-apps/plugin-updater` to `package.json`, and configure `src-tauri/tauri.conf.json`:
   ```json
   {
     "bundle": {
       "createUpdaterArtifacts": true
     },
     "plugins": {
       "updater": {
         "pubkey": "PASTE_PUBLIC_KEY_STRING_HERE",
         "endpoints": [
           "https://github.com/jz35/Tunnel-Desk/releases/latest/download/latest.json"
         ]
       }
     }
   }
   ```
4. Grant `"updater:default"` in `src-tauri/capabilities/main.json` and pass `TAURI_SIGNING_PRIVATE_KEY` in `.github/workflows/release.yml` so `latest.json` and `.sig` files are generated automatically.
