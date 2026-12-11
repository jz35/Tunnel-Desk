# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `0.2.x` | Yes |
| `0.1.x` | Security fixes only |

## Security Architecture & Boundaries

TunnelDesk is designed around strict least-privilege defaults for sharing a local loopback proxy over SSH reverse tunnels:

- **Loopback-only proxy & listener binding**: Local proxies are restricted to loopback addresses (`127.0.0.1`, `::1`, or `localhost`). Remote `tcpip-forward` listeners bind strictly to `127.0.0.1:<remotePort>` (`1024–65535`), and TunnelDesk verifies the bound remote address via `ss` / `netstat` after forwarding opens—aborting the tunnel immediately if server `GatewayPorts` exposes a wildcard (`0.0.0.0` / `::`) listener.
- **TOFU host key verification before authentication**: Server SHA-256 public key fingerprints are verified against the local trust store (or interactively confirmed by the user) before any credentials are transmitted. Unexpected key changes block connection until explicitly replaced.
- **Native OS credential storage & memory hygiene**: Saved passwords and private key passphrases are stored in the platform's native credential store (**macOS Keychain**, **Windows Credential Manager**, or **Linux Secret Service** via D-Bus). SQLite stores only opaque UUID references, and in-memory secrets are wrapped with `zeroize` and cleared when operations end. User private key files are never copied into application directories.
- **Zero remote persistence & no payload logging**: TunnelDesk does not install daemons or modify `~/.bashrc` / `~/.zshrc` on remote servers, and forwards raw TCP bytes without inspecting or logging proxy traffic payloads.

## Reporting a Vulnerability

Please **do not** open a public GitHub Issue for unpatched security vulnerabilities.

Instead, report vulnerabilities privately through GitHub Security Advisories:

- https://github.com/jz35/Tunnel-Desk/security/advisories/new

Please include:
1. A description of the vulnerability and its potential impact.
2. Steps to reproduce or a minimal proof of concept.
3. Affected TunnelDesk version(s) and operating system(s).

We aim to acknowledge reports within 72 hours and coordinate a fix and disclosure timeline with you.
