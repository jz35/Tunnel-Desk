<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="TunnelDesk 图标" />

# TunnelDesk

**通过 SSH 反向隧道，将本机代理安全共享给远端 Linux / GPU 服务器 —— 服务端零安装，基于 Rust 与 Tauri 2 构建。**

[![Release](https://img.shields.io/github/v/release/jz35/Tunnel-Desk?style=flat-square&color=16a34a&label=Release)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/jz35/Tunnel-Desk/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/jz35/Tunnel-Desk/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-1e293b?style=flat-square)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black)](https://react.dev/)

[English](README.md) | **简体中文** · [**在线交互演示 (Live Demo)**](https://jz35.github.io/Tunnel-Desk/) · [**下载 v0.2.1**](https://github.com/jz35/Tunnel-Desk/releases/latest) · [**更新日志**](CHANGELOG.md)

<br />

<img src="docs/assets/demo.gif" width="880" alt="TunnelDesk 交互工作流演示" />

<br />

<sub>免安装直接体验全新 <b>v0.2.1 深色交互式在线演示</b>：<a href="https://jz35.github.io/Tunnel-Desk/"><b>jz35.github.io/Tunnel-Desk</b></a> —— 在浏览器里直接体验 ProxyJump 跳板机、ssh-agent、~/.ssh/config 导入、实时流量折线图与多 Shell 代理模板。</sub>

</div>

---

## 为什么选择 TunnelDesk？

在远程 Linux GPU 集群、云服务器或企业内网开发机上拉取代码、下载依赖（`git`、`pip`、`uv`、`cargo`、`npm`、`docker`、Hugging Face 模型权重等）时，经常遇到网络受限或下载龟速；而你手边的 Mac / Windows 电脑上通常已经运行着高速稳定的本机代理。

手写 `ssh -R` 命令不仅断线无感知、容易因 `GatewayPorts` 误配把代理暴露到公网，遇到堡垒机多跳和不同 Shell 还得反复折腾命令。**TunnelDesk** 将这套高频开发工作流封装成开箱即用、安全优先的跨平台桌面工作台：

| 对比维度 | 手动 `ssh -R` 命令行 | TunnelDesk v0.2.1 |
| :--- | :--- | :--- |
| **服务端部署成本** | 无 | **零安装、零侵入** —— 任意标准 `sshd` 开箱即用 |
| **内网跳板机 / 堡垒机** | 手动拼接 `-J` 与转发链 | **原生 `ProxyJump`**（`direct-tcpip`），跳板机与目标机独立 TOFU 校验 |
| **SSH 身份认证** | 反复输入私钥口令 / 依赖外部 `ssh` | **系统 `ssh-agent`**（Unix & Windows）、私钥文件、系统钥匙串安全托管 |
| **上手与配置迁移** | 逐台手动录入 IP 与端口 | **一键导入 `~/.ssh/config`**（支持 `Include`）+ **自动探测本机代理端口** |
| **连接可观测性** | 黑盒连接、断线无察觉 | **实时上传/下载速率与折线图**、活跃通道数、端到端 HTTPS 链路诊断 |
| **代理命令模板** | 每次手敲 `export http_proxy=...` | **Bash/Zsh、Fish、Git、pip、Docker、HuggingFace** 一键复制 + 自定义 `NO_PROXY` |
| **安全与清理机制** | 易误开 `0.0.0.0` 或残留占用端口 | **强制 `127.0.0.1` 回环监听**、`GatewayPorts` 越权检测、退出自动释放端口 |

---

## 工作原理

```mermaid
flowchart LR
    A["远端 Linux / GPU 终端\n(git · pip · uv · huggingface · docker)"] -->|"HTTP 或 SOCKS5\n127.0.0.1:17892"| B["远端 sshd\n(仅回环监听)"]
    B <-->|"可选 ProxyJump\n(direct-tcpip)"| J["跳板机 / 堡垒机\n(独立 TOFU 校验)"]
    J <-->|"SSH 加密反向隧道"| C["TunnelDesk\n(纯 Rust · russh + Tokio)"]
    C -->|"本机回环地址\n127.0.0.1:7897 / 10808"| D["本机 VPN / 代理\n(Clash · v2rayN · Surge)"]
    D --> E["外部网络\n(Internet)"]
```

---

## v0.2.1 核心特性

### SSH 生态无缝接入
- **`ProxyJump` 跳板机支持**：基于 `russh` `direct-tcpip` 通道直连高校集群与企业内网堡垒机；跳板机与目标机各自独立执行 TOFU 指纹核验，断连时完整关闭两层会话句柄。
- **系统 `ssh-agent` 免密认证**：原生对接 macOS / Linux 的 `SSH_AUTH_SOCK` 与 Windows OpenSSH Agent 命名管道（`\\.\pipe\openssh-ssh-agent`），同时兼容私钥文件（含加密私钥口令）与密码登录。
- **`~/.ssh/config` 一键批量导入**：安全解析 `Host`、`HostName`、`Port`、`User`、`IdentityFile`、`ProxyJump` 以及递归 `Include`（内置深度与循环引用保护、1 MiB 上限），勾选后自动递增分配远端端口。

### 实时可观测性与端到端诊断
- **实时流量速率与折线图**：在 Rust 转发泵中通过原子计数器统计上传/下载速率、累计字节与当前活跃通道数，每秒聚合推送并绘制轻量 SVG 折线图 —— **绝不解析、不记录任何业务流量内容**。
- **端到端链路诊断**：支持单独测试本机代理（TCP + HTTPS），或在隧道就绪后执行完整远端探测（`远端回环 → SSH 隧道 → 本机代理 → 目标 HTTPS`），直观展示 HTTP 状态码与延迟。
- **自动重连与优雅清理**：网络瞬断时按指数退避自动重连；手动断开或退出应用时自动取消转发任务并核验远端监听端口已释放。

### 零门槛代理体验与多场景模板
- **本机代理自动探测**：一键并发扫描常见回环代理端口（**Clash / Mihomo** `7890`/`7897`、**v2rayN** `10808`/`10809`、**Surge** `6152`、**Shadowsocks** `1080`），点击建议标签即可自动填充。
- **多 Shell / 工具命令模板与自定义 `NO_PROXY`**：除 **Bash / Zsh** 外内置 **Fish**（`set -gx`）、**Git**（`git -c http.proxy=...`）、**pip**、**Docker**、**HuggingFace** 快捷模板，全面注入你自定义的内网 `NO_PROXY` 白名单。
- **中英双语与托盘驻留**：原生 `简体中文` / `English` 双语界面（跟随系统自动识别、侧边栏随时切换），支持最小化到系统托盘后台运行，本地 SQLite 持久化并带乐观锁保护。

---

## 在线演示与界面预览

> **想先试用再下载？** 直接打开 [**在线交互演示 (Live Demo)**](https://jz35.github.io/Tunnel-Desk/) —— 无需安装，在浏览器中即可体验 `ProxyJump` 拓扑展示、实时流量折线图、`~/.ssh/config` 批量导入、本机代理自动探测与多 Shell 代理模板（支持中英切换）。

<p align="center">
  <img src="docs/assets/screenshot-main.png" width="840" alt="TunnelDesk 主界面" />
  <br />
  <sub><b>主工作区</b> —— 多服务器侧边栏、可视化连接路径、代理健康状态、会话信息与实时活动日志</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-proxy-commands.png" alt="远端代理命令弹窗" />
      <br />
      <sub><b>多工具代理命令模板</b> —— 一键复制 Bash/Zsh、Fish、Git、pip、Docker 与 HuggingFace 命令</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-diagnostics.png" alt="远端代理诊断弹窗" />
      <br />
      <sub><b>端到端远端诊断</b> —— 从远端回环端口发起 HTTPS 探测并展示状态码与耗时</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-server-editor.png" alt="添加与编辑服务器弹窗" />
      <br />
      <sub><b>服务器配置</b> —— 支持 <code>ssh-agent</code> / 私钥 / 密码、ProxyJump 跳板机与本机代理自动探测</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-host-key.png" alt="主机指纹确认弹窗" />
      <br />
      <sub><b>TOFU 主机指纹确认</b> —— 提交任何凭据前先核对 SHA-256 主机公钥指纹</sub>
    </td>
  </tr>
</table>

---

## 快速上手

### 1. 下载安装

前往 [**GitHub Releases**](https://github.com/jz35/Tunnel-Desk/releases/latest) 获取对应平台的预编译安装包（均附带 `SHA256SUMS.txt` 校验文件）：

| 平台 | 发布包格式 | 安装说明 |
| :--- | :--- | :--- |
| **Windows（x64）** | `.exe` (NSIS)、`.msi`、`-portable.zip` | 运行安装包，或解压便携版直接运行。Scoop 清单见 [`packaging/scoop`](packaging/scoop/tunneldesk.json)。 |
| **macOS（Universal）** | `_universal.dmg`（Apple Silicon + Intel） | 拖入 Applications 即可。开源未公证构建首次启动若提示无法验证开发者，执行 `xattr -cr /Applications/TunnelDesk.app`。Homebrew Cask 见 [`packaging/homebrew`](packaging/homebrew/tunneldesk.rb)。 |
| **Linux（x64）** | `.AppImage`、`.deb` | `sudo apt install ./TunnelDesk_*.deb` 或 `chmod +x TunnelDesk_*.AppImage`。原生支持 Freedesktop Secret Service 凭据库。 |

### 2. 30 秒建立第一条隧道

1. **导入或新建服务器**：点击侧边栏 **导入 `~/.ssh/config`** 批量导入已有主机（自动识别 `ProxyJump` 跳板机），或点击 **+ 添加服务器** 选择 **系统 SSH Agent** / **SSH 私钥** / **密码**。
2. **确认本机代理**：点击 **自动探测本机代理** 一键填入 Clash / Mihomo / v2rayN / Surge 端口，或手动指定回环地址（`127.0.0.1`、`::1`、`localhost`）。
3. **连接并核验指纹**：点击 **连接服务器**，首次连接核对 SHA-256 主机指纹；连通后即可查看实时上传/下载速率与通道状态。
4. **在远端终端启用代理**：点击 **代理命令** 复制对应模板，粘贴到远端 Linux 终端执行：
   ```bash
   # Bash / Zsh（以 HTTP 代理为例）
   unset all_proxy ALL_PROXY
   export http_proxy='http://127.0.0.1:17892'
   export https_proxy='http://127.0.0.1:17892'
   export HTTP_PROXY='http://127.0.0.1:17892'
   export HTTPS_PROXY='http://127.0.0.1:17892'
   export no_proxy='localhost,127.0.0.1,::1'
   export NO_PROXY='localhost,127.0.0.1,::1'
   ```
   > 如需 Fish、单次 `git -c`、`pip`、`docker` 或 `huggingface-cli` 用法，直接在 **代理命令** 弹窗内切换标签页复制即可。

---

## 安全设计

- **严格回环限制与越权拦截**：本机代理仅允许 loopback 地址（`127.0.0.1`、`::1`、`localhost`）；远端固定申请绑定 `127.0.0.1:<端口>`，并通过远端 `ss`/`netstat` 核验 `sshd`（`GatewayPorts`）未越权暴露至 `0.0.0.0` 或 `::`。
- **双跳独立 TOFU 主机指纹信任**：在服务器主机公钥未通过本地信任库校验或人工显式确认前，绝不发送任何登录凭据（启用 `ProxyJump` 时对跳板机与目标机分别校验）；指纹异常变更会立即阻断自动重连。
- **三大系统原生凭据库 + `zeroize`**：保存的密码/私钥口令仅存于 **macOS 钥匙串**、**Windows 凭据管理器** 或 **Linux Secret Service**（`keyring-core`），SQLite 仅存不透明 UUID 引用，内存中敏感数据通过 `zeroize` 自动清零。
- **零内容窥探**：流量监控仅在转发层做原子字节计数，不解析、不存储任何 URL、HTTP 头或业务载荷。
- **远端零残留**：绝不修改远端 `.bashrc`/`.zshrc`，不在服务器上安装任何常驻程序。

---

## 从源码构建

### 环境要求

- **Node.js** 20+ 与 **npm**
- **Rust** 工具链（`rustc` / `cargo`，Edition 2024）
- **macOS**：Xcode Command Line Tools（`xcode-select --install`）
- **Windows**：Visual Studio Build Tools（C++ 桌面开发）与 WebView2
- **Linux（Debian / Ubuntu）**：`libwebkit2gtk-4.1-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`libdbus-1-dev`、`libssl-dev`、`build-essential`

```bash
# 1. 克隆仓库并安装前端依赖
git clone https://github.com/jz35/Tunnel-Desk.git
cd Tunnel-Desk
npm ci

# 2. 启动桌面开发模式
npm run tauri:dev

# 3. 运行全量测试（Vitest 前端 + Rust 单元与集成测试）
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 4. 打包正式安装包
npm run tauri:build
```

---

## 技术栈

| 层级 | 技术选型 |
| :--- | :--- |
| **桌面宿主** | [Tauri 2](https://tauri.app/)（强类型 IPC、系统托盘、原生对话框、剪贴板、三端打包） |
| **前端界面** | [React 19](https://react.dev/) + TypeScript 5.9 + [Vite 7](https://vite.dev/) |
| **后端运行时** | Rust（Edition 2024）+ [Tokio](https://tokio.rs/) 异步引擎 |
| **SSH 引擎** | [`russh`](https://github.com/Eugeny/russh)（纯 Rust SSH 客户端、`direct-tcpip` 跳板机、`ssh-agent` 与反向转发） |
| **本地存储** | SQLite（[`rusqlite`](https://github.com/rusqlite/rusqlite) 内置编译、`001`–`005` 版本化迁移、独立工作线程） |
| **凭据存储** | `keyring-core` + `apple-native-keyring-store` / `windows-native-keyring-store` / `dbus-secret-service-keyring-store` |
| **测试与 CI** | Vitest + React Testing Library + Rust 集成测试 + GitHub Actions（macOS / Windows / Linux） |

---

## 演进路线与参与贡献

- **v0.2（已完成）**：开源规范、完整中英双语、三端自动 CI/Release、`~/.ssh/config` 导入、`ssh-agent`、`ProxyJump` 跳板机、实时流量折线图、本机代理自动探测与多工具模板 / `NO_PROXY`。详见 [v0.2 开源演进路线图](docs/v0.2-open-source-roadmap.md)。
- **v0.3+（规划中）**：正向端口转发（`-L`，一键映射远端 TensorBoard / Jupyter / vLLM WebUI）、脱敏配置导入导出、开机自启与按需自动连接。
- **欢迎参与共建**：查看 [新手友好任务清单 (Good First Issues)](docs/good-first-issues.md)、[参与贡献指南 (CONTRIBUTING)](CONTRIBUTING.md)、[安全策略 (SECURITY)](SECURITY.md) 与 [发布与包管理指南](docs/release-and-packaging.md)。

---

## 目录结构

```text
Tunnel-Desk/
├── src/                    # React 19 + TypeScript 桌面端界面与双语国际化
│   ├── api/                # 强类型 Tauri IPC 客户端封装
│   ├── components/         # 侧边栏、连接面板、SSH 配置导入弹窗、设置与各类对话框
│   ├── i18n/               # zh-CN / en-US 文案表与键值一致性测试
│   └── state/              # 全局状态、实时流量序列与 Tauri 事件桥接
├── src-tauri/              # Rust 后端与 Tauri 配置
│   ├── migrations/         # SQLite 版本化数据库迁移脚本（001–005）
│   ├── src/
│   │   ├── ssh/            # russh 客户端（直连与 ProxyJump）、认证（agent/私钥/密码）与转发泵
│   │   ├── tunnel/         # 隧道管理器、1s 流量推送循环、状态机与退避重连
│   │   ├── ssh_config.rs   # OpenSSH 配置与 Include 安全解析器（含 ProxyJump 解析）
│   │   ├── diagnostics.rs  # 本机代理自动探测与端到端远端 HTTPS 诊断
│   │   ├── credentials.rs  # macOS Keychain / Windows 凭据管理器 / Linux Secret Service 适配
│   │   ├── host_keys.rs    # TOFU 主机公钥信任库
│   │   ├── storage.rs      # SQLite 持久化与乐观锁
│   │   └── proxy_commands.rs
│   └── tests/              # Rust 生命周期、存储、ssh_config、诊断与契约测试
├── demo/                   # 独立深色交互演示站（自动部署至 GitHub Pages）
├── packaging/              # Homebrew Cask 与 Scoop 清单
├── docs/                   # 路线图、开发方案文档与视觉素材
└── .github/workflows/      # 三端 CI、Release 自动构建发布与 GitHub Pages 部署
```

---

## 开源协议

基于 [MIT License](LICENSE) 开源。如果 TunnelDesk 帮你顺畅解决了远程开发网络问题，欢迎在 GitHub 点一个 ⭐ Star 支持！
