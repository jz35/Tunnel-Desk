<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="TunnelDesk 图标" />

# TunnelDesk

**通过 SSH 反向隧道，将本机代理安全分享给远端 Linux 服务器 —— 服务端零安装、零侵入。**

[![Release](https://img.shields.io/github/v/release/jz35/Tunnel-Desk?style=flat-square&color=20586b&label=Release)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-172f42?style=flat-square)](https://github.com/jz35/Tunnel-Desk/releases)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black)](https://react.dev/)

[English](README.md) | **简体中文**

<br />

<img src="docs/assets/demo.gif" width="880" alt="TunnelDesk 交互演示" />

</div>

---

## 为什么选择 TunnelDesk？

在远程 Linux GPU 集群、云服务器或内网开发机上拉取代码、安装依赖（`pip`、`npm`、`cargo`、`git`、`docker`、Hugging Face 模型权重等）时，经常遇到网络受限或下载极慢的问题；而你手边的 Mac / Windows 电脑上通常已经运行着可用的 VPN 或本地代理（例如 `127.0.0.1:7892`）。

**TunnelDesk** 将繁琐的 `ssh -R` 反向端口转发封装为简洁、可靠、安全优先的桌面应用：

- **服务端零安装** —— 无需在服务器上部署任何服务端程序，无需 `root` 权限，也不修改服务器配置文件；只要标准 `sshd` 允许转发即可开箱即用。
- **原生 Rust SSH 引擎** —— 基于 [`russh`](https://github.com/Eugeny/russh) 与 Tokio 异步运行时实现，不依赖外部 `ssh` 命令行，支持精细取消、断线重连与资源彻底清理。
- **仅回环监听，安全可控** —— 远端监听端口严格绑定在 `127.0.0.1:<远端端口>`（范围 `1024–65535`），并在建立转发后校验监听范围，避免本机代理意外暴露到公网。

---

## 工作原理

```mermaid
flowchart LR
    A["远端 Linux 终端\n(git / pip / curl / cargo)"] -->|"HTTP 或 SOCKS5\n127.0.0.1:17892"| B["远端 sshd\n(forwarded-tcpip)"]
    B <-->|"SSH 加密反向隧道"| C["TunnelDesk\n(Rust + Tokio)"]
    C -->|"本机回环地址\n127.0.0.1:7892"| D["本机 VPN / 代理"]
    D --> E["外部网络\n(Internet)"]
```

---

## 核心特性

| 功能 | 说明 |
| :--- | :--- |
| **多服务器并发管理** | 同时管理多台 Linux 服务器，每台服务器拥有独立的连接状态机、实时连接时长计时，支持一键**断开全部**。 |
| **HTTP / SOCKS5 代理** | 显式选择本机 `HTTP` 或 `SOCKS5` 回环代理（支持 `127.0.0.1`、`::1`、`localhost`），自定义远端监听端口（`1024–65535`）。 |
| **SSH 认证与系统钥匙串** | 支持 SSH 私钥（含加密私钥口令）与密码登录。保存的密码/口令严格存入 **macOS 钥匙串（Keychain）** 或 **Windows 凭据管理器**，绝不明文落盘，且不复制用户私钥文件。 |
| **主机指纹校验（TOFU）** | 首次连接弹窗展示 SHA-256 指纹供人工核对，后续自动比对已信任记录；若服务器指纹异常变更立即阻断连接，防止中间人攻击。 |
| **一键生成代理命令** | 自动生成适配 `Bash` / `Zsh` 的环境变量脚本，一键复制**启用代理**、**curl 测试**与**清理变量**命令，不污染远端 shell 配置文件。 |
| **端到端链路诊断** | 既可单独检测**本机代理**（TCP 连通性 + HTTPS 请求），也可在隧道建立后发起**远端完整链路诊断**，直观反馈 HTTP 状态码与耗时。 |
| **自动重连与优雅退出** | 网络瞬断时按退避策略自动重连；手动断开或退出应用时自动取消活跃任务、关闭会话并释放远端监听端口。 |
| **托盘驻留与本地存储** | 支持关闭窗口最小化到系统托盘保持后台转发；服务器配置与主机信任记录持久化于本地 SQLite，并具备乐观锁版本校验。 |

---

## 界面预览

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
      <sub><b>一键代理命令</b> —— 生成并复制 Bash/Zsh 启用、校验与清理命令</sub>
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
      <sub><b>服务器配置</b> —— 灵活配置 SSH 认证、本机代理协议、远端监听端口与自动重连</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-host-key.png" alt="主机指纹确认弹窗" />
      <br />
      <sub><b>主机指纹确认</b> —— 提交凭据前先核对 SHA-256 主机公钥指纹</sub>
    </td>
  </tr>
</table>

---

## 快速上手

### 1. 下载安装（macOS）

1. 前往 [**GitHub Releases**](https://github.com/jz35/Tunnel-Desk/releases/latest) 下载最新的 `.dmg` 安装包。
2. 打开 `.dmg`，将 **TunnelDesk.app** 拖入 **应用程序（Applications）** 文件夹。
3. 由于开源构建未经过 Apple 公证，首次打开若 macOS 提示“无法验证开发者”，可右键点击应用选择 **打开**，或在终端执行一次：
   ```bash
   xattr -cr /Applications/TunnelDesk.app
   ```

### 2. 建立隧道并使用

1. 点击左下角 **+ 添加服务器**，填写 Linux 服务器的 SSH 地址、端口、用户名以及认证方式（SSH 私钥或密码）。
2. 确认本机代理配置（默认 `127.0.0.1:7892`，支持 HTTP / SOCKS5）与远端监听端口（默认 `17892`）。
3. 点击 **连接服务器**，首次连接时核对并确认服务器主机指纹，等待状态变为绿色的 **隧道已连接 · 代理可用**。
4. 点击 **代理命令** 复制启用命令，在远端 Linux 终端中粘贴执行：
   ```bash
   unset all_proxy ALL_PROXY
   export http_proxy='http://127.0.0.1:17892'
   export https_proxy='http://127.0.0.1:17892'
   export HTTP_PROXY='http://127.0.0.1:17892'
   export HTTPS_PROXY='http://127.0.0.1:17892'
   export no_proxy='localhost,127.0.0.1,::1'
   export NO_PROXY='localhost,127.0.0.1,::1'
   ```
   > 当前终端及其子进程（`git`、`pip`、`curl`、`uv`、`cargo` 等）即可立即通过本机代理访问外网！

---

## 安全设计

- **严格限制回环地址**：本机代理仅允许 loopback 地址（`127.0.0.1`、`::1`、`localhost`）；远端固定向 `sshd` 申请绑定 `127.0.0.1:<端口>`，并在转发建立后检测服务端 `GatewayPorts` 策略，若检测到暴露至 `0.0.0.0` 或 `::` 会主动中止。
- **系统原生凭据管理**：密码与私钥口令存储于 **macOS Keychain**（`apple-native-keyring-store`）或 **Windows Credential Manager**（`windows-native-keyring-store`），数据库中仅保存不透明引用，内存中的敏感数据使用 `zeroize` 自动清零。
- **先验指纹、后传凭据**：在主机公钥未通过本地信任库校验或用户显式确认前，绝不向远端发送任何登录凭据。
- **远端零残留**：不修改远端 `.bashrc` / `.zshrc`，不在服务器安装任何常驻程序。

---

## 从源码构建

### 环境要求

- **Node.js** 20+ 与 **npm**
- **Rust** 工具链（`rustc` / `cargo`，Edition 2024）
- **macOS**：Xcode Command Line Tools（`xcode-select --install`）
- **Windows**：Visual Studio Build Tools（C++ 桌面开发）与 WebView2

### 开发与打包命令

```bash
# 1. 克隆仓库
git clone https://github.com/jz35/Tunnel-Desk.git
cd Tunnel-Desk

# 2. 安装前端依赖
npm ci

# 3. 启动桌面开发模式
npm run tauri:dev

# 4. 运行测试（前端 + Rust 后端）
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 5. 构建正式安装包（macOS 将同时生成 .app 与 .dmg）
npm run tauri:build
```

macOS 构建产物位于：
- `src-tauri/target/release/bundle/macos/TunnelDesk.app`
- `src-tauri/target/release/bundle/dmg/TunnelDesk_*.dmg`

---

## 技术栈

| 层级 | 技术选型 |
| :--- | :--- |
| **桌面宿主** | [Tauri 2](https://tauri.app/)（IPC、系统托盘、原生对话框、剪贴板、应用打包） |
| **前端界面** | [React 19](https://react.dev/) + TypeScript 5.9 + [Vite 7](https://vite.dev/) |
| **后端运行时** | Rust（Edition 2024）+ [Tokio](https://tokio.rs/) 异步引擎 |
| **SSH 引擎** | [`russh`](https://github.com/Eugeny/russh)（纯 Rust SSH 客户端与反向端口转发） |
| **本地存储** | SQLite（[`rusqlite`](https://github.com/rusqlite/rusqlite) 内置编译，独立阻塞工作线程） |
| **凭据存储** | `keyring-core` + `apple-native-keyring-store` / `windows-native-keyring-store` |
| **测试框架** | Vitest + React Testing Library + Rust 集成测试套件 |

---

## 目录结构

```text
Tunnel-Desk/
├── src/                    # React + TypeScript 桌面端界面
│   ├── api/                # 强类型 Tauri IPC 封装
│   ├── components/         # 侧边栏、连接面板、弹窗组件与活动日志
│   ├── state/              # 状态管理与实时事件订阅
│   └── styles/             # 主题样式与设计 Token
├── src-tauri/              # Rust 后端与 Tauri 配置
│   ├── src/
│   │   ├── ssh/            # russh 客户端、认证、端口转发与远端执行
│   │   ├── tunnel/         # 隧道管理器、生命周期状态机与重连策略
│   │   ├── diagnostics.rs  # 本机与远端端到端代理诊断
│   │   ├── credentials.rs  # macOS 钥匙串与 Windows 凭据管理器适配
│   │   ├── host_keys.rs    # TOFU 主机公钥信任库
│   │   ├── storage.rs      # SQLite 持久化与数据库迁移
│   │   └── proxy_commands.rs
│   └── tests/              # Rust 生命周期、存储、凭据与契约测试
├── docs/                   # 开发方案文档与 README 视觉素材
└── demo/                   # 独立静态交互原型
```
