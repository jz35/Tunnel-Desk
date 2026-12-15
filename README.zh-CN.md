<div align="center">

<img src="docs/assets/hero-banner.jpg" width="880" alt="TunnelDesk — 将本机代理通过 SSH 反向隧道共享给远端 Linux 与 GPU 服务器" />

<br />

# TunnelDesk

**把你电脑上的代理，通过 SSH 反向隧道安全借给远端 Linux / GPU 服务器 —— 服务端什么都不用装。**

[![Release](https://img.shields.io/github/v/release/jz35/Tunnel-Desk?style=flat-square&color=16a34a&label=Release)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/jz35/Tunnel-Desk/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/jz35/Tunnel-Desk/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-1e293b?style=flat-square)](https://github.com/jz35/Tunnel-Desk/releases/latest)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)

[English](README.md) | **简体中文** · [🌐 在线交互演示](https://jz35.github.io/Tunnel-Desk/) · [📦 下载 v0.2.2](https://github.com/jz35/Tunnel-Desk/releases/latest) · [📝 更新日志](CHANGELOG.md)

<br />

<img src="docs/assets/demo.gif" width="880" alt="TunnelDesk v0.2.2 交互演示" />

<sub>不想先安装？直接点开 <a href="https://jz35.github.io/Tunnel-Desk/"><b>jz35.github.io/Tunnel-Desk</b></a>，在浏览器里直接试玩 v0.2.2：Remote IDE 一键开启 <code>PermitUserEnvironment</code>、ProxyJump 跳板机、实时流量曲线、<code>~/.ssh/config</code> 导入与多工具命令模板。</sub>

</div>

---

## 🤔 为什么写这个工具？

在实验室 GPU 容器、算力集群或内网开发机上干活时，这几个场景你大概率都踩过坑：

- `git clone`、`pip` / `uv`、`docker pull`、下载 Hugging Face 权重慢到怀疑人生，而自己电脑上明明开着 Clash / v2rayN / Surge；
- 用 **Antigravity / VS Code Remote / Cursor** 连上服务器后，代码能打开，但远端服务因为走非交互式 SSH 读不到 `~/.bashrc`，登录 Google 或拉插件直接超时；
- 手敲 `ssh -R 17892:127.0.0.1:7897 ...` 凑合用，结果网络一抖断了毫无提示、换台机器又要重配跳板机、忘了关端口或者 `GatewayPorts` 没检查还可能把代理暴露到公网。

**TunnelDesk** 用纯 Rust（`russh` + Tokio）和 Tauri 2 把这些琐碎又容易踩雷的步骤做成了一个轻量桌面客户端：服务端零安装、不碰 `.bashrc`，点一下连上就能用。

| 场景 | 手敲 `ssh -R` | TunnelDesk v0.2.2 |
| :--- | :--- | :--- |
| **服务端安装** | 无 | **零安装**，标准 `sshd` 直接连 |
| **Antigravity / VS Code Remote** | 读不到 `~/.bashrc`，经常登录超时 | **自动同步 `~/.ssh/environment`** + **一键开启 `PermitUserEnvironment`**，断开自动清理 |
| **精简 GPU 容器** | 没 `sudo`、没 `ss`、没 `curl` 到处报错 | **无 `ss` 切 `/proc/net/tcp`**、**无 `curl` 切 `python3`**、无 `sudo` 自动识别 `root` |
| **免密登录配置** | 手动 `ssh-keygen` + 拷公钥 + 改 config | **一键生成/复用 Ed25519**、写远端 `authorized_keys`、自动维护 `~/.ssh/config` |
| **堡垒机 / 跳板机** | 手拼 `-J` 参数 | **原生 `ProxyJump`**（`direct-tcpip`），跳板机与目标机独立核验指纹 |
| **排障与监控** | 断线没提示、不知道走没走通 | **1s 实时速率折线图** + **端到端 HTTPS 探测** + **新会话环境实测** |
| **安全性** | 容易误绑 `0.0.0.0` 或残留死端口 | **强制 `127.0.0.1` 回环** + `GatewayPorts` 越权拦截 + 退出自动释放 |

---

## ⚙️ 工作原理

```mermaid
flowchart LR
    A["远端终端 / Remote IDE\n(git · pip · uv · huggingface · Antigravity)"] -->|"HTTP 或 SOCKS5\n127.0.0.1:17892"| B["远端 sshd\n(仅回环监听)"]
    B <-->|"可选 ProxyJump\n(direct-tcpip)"| J["跳板机 / 堡垒机\n(独立 TOFU 校验)"]
    J <-->|"SSH 加密反向隧道"| C["TunnelDesk\n(Rust · russh + Tokio)"]
    C -->|"本机回环代理\n127.0.0.1:7897 / 10808"| D["本机代理\n(Clash · v2rayN · Surge)"]
    D --> E["外网目标站点"]
```

---

## ✨ v0.2.2 新特性与核心能力

### 🔌 Remote IDE 代理同步 & 一键开启 `PermitUserEnvironment`
- **连接即同步，断开即清理**：开启 `同步 ~/.ssh/environment` 后，建连时自动写入带标记的代理块，断连或退出时自动清除，不会给服务器留下失效死端口。
- **一键修复 `sshd_config`**：检测到远端 `sshd` 未开启 `PermitUserEnvironment yes`（包括注释/省略默认关闭的情况）时，主面板直接弹出醒目提醒。有 `root` 或免密 `sudo` 权限时，点一下按钮自动完成：**备份配置 -> 写入 -> `sshd -t` 校验（失败自动回滚）-> 热重载 `sshd` -> 另起新 SSH 会话实测代理生效**，并提醒重载远端 IDE 窗口。
- **容器友好**：修复命令和一键操作均自动判断 `id -u`，在没有 `sudo`、`systemd` 或 pidfile 的 Docker / K8s GPU 容器里也能顺利重载 `sshd`。

### 🔑 一键免密私钥 & SSH 生态接入
- **自动配置免密登录**：连接后点一下即可自动生成/复用本地 Ed25519 密钥（绝不覆盖已有的加密私钥）、幂等写入远端 `~/.ssh/authorized_keys`，并原子更新本机 `~/.ssh/config`（自动备份 `.bak.tunneldesk`、检测同端口 `RemoteForward` 冲突），随后自动切换为私钥登录。
- **原生 `ProxyJump` 与 `ssh-agent`**：支持多跳堡垒机（跳板机与目标机各自独立 TOFU 指纹校验）；支持 macOS/Linux `SSH_AUTH_SOCK` 和 Windows OpenSSH Agent 命名管道。
- **`~/.ssh/config` 批量导入**：自动解析 `Host`、`HostName`、`Port`、`User`、`IdentityFile`、`ProxyJump` 和递归 `Include`（带循环引用保护），勾选导入并顺次分配远端端口。

### 🐳 精简容器兜底 + 实时可观测性
- **精简镜像不掉链子**：很多 PyTorch / CUDA 镜像既没 `ss`、`netstat` 也没 `curl`。TunnelDesk 会自动回退到读取 `/proc/net/tcp(6)` 验证回环监听，并用 `python3` 标准库完成端到端 HTTPS 代理探测。
- **实时速率曲线 & 多工具模板**：转发层用原子计数器每秒推送上传/下载速率与活跃通道数（绝不解析任何流量内容）；内置本机代理端口自动探测（Clash / Mihomo / v2rayN / Surge）以及 **Bash/Zsh、Fish、Git、pip、Docker、HuggingFace、Remote IDE** 命令模板与自定义 `NO_PROXY`。

---

## 🖼️ 界面预览

> 👉 想先点点看？直接打开 [**在线交互演示 (Live Demo)**](https://jz35.github.io/Tunnel-Desk/)（纯前端沙盒，支持中英切换）。

<p align="center">
  <img src="docs/assets/screenshot-main.png" width="840" alt="TunnelDesk v0.2.2 主界面" />
  <br />
  <sub><b>主工作区</b> —— 多服务器侧边栏、拓扑路径、Remote IDE 环境状态、实时流量曲线与活动日志</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-proxy-commands.png" alt="代理命令模板弹窗（含 Remote IDE 标签）" />
      <br />
      <sub><b>多工具 & Remote IDE 模板</b> —— Bash/Zsh、Fish、Git、pip、Docker、HuggingFace 与容器兼容 <code>sshd_config</code> 命令</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-diagnostics.png" alt="远端诊断与一键开启 PermitUserEnvironment" />
      <br />
      <sub><b>远端诊断 & 一键修复</b> —— 检测 <code>PermitUserEnvironment</code> 与新会话代理，支持一键开启并验证</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-server-editor.png" alt="服务器配置弹窗" />
      <br />
      <sub><b>服务器配置</b> —— 支持 <code>ssh-agent</code> / 私钥 / 密码与 <code>ProxyJump</code> 跳板机</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-host-key.png" alt="TOFU 主机指纹确认弹窗" />
      <br />
      <sub><b>TOFU 指纹确认</b> —— 发送任何凭据前先核对 SHA-256 主机公钥指纹</sub>
    </td>
  </tr>
</table>

---

## 🚀 快速上手

### 1. 下载安装

前往 [**GitHub Releases**](https://github.com/jz35/Tunnel-Desk/releases/latest) 下载对应平台安装包（所有包均由 GitHub Actions 自动构建并附带 `SHA256SUMS.txt`）：

| 平台 | 安装包 | 说明 |
| :--- | :--- | :--- |
| **Windows (x64)** | `.exe` (NSIS)、`.msi`、`-portable.zip` | 直接安装或解压便携版运行。Scoop 清单见 [`packaging/scoop`](packaging/scoop/tunneldesk.json)。 |
| **macOS (Universal)** | `_universal.dmg` (M1–M4 & Intel) | 拖入 Applications 即可。开源未公证构建首次打开若拦截，运行 `xattr -cr /Applications/TunnelDesk.app`。Homebrew Cask 见 [`packaging/homebrew`](packaging/homebrew/tunneldesk.rb)。 |
| **Linux (x64)** | `.AppImage`、`.deb` | `sudo apt install ./TunnelDesk_*.deb` 或 `chmod +x TunnelDesk_*.AppImage`，支持 Freedesktop Secret Service 凭据库。 |

### 2. 半分钟跑通第一条隧道

1. **导入或新建服务器**：点侧边栏 **导入 `~/.ssh/config`** 批量导入，或点 **+ 添加服务器** 填入地址和认证方式（推荐勾选「同步 `~/.ssh/environment`」以直接支持 Remote IDE）。
2. **填好本机代理**：点 **自动探测本机代理** 一键识别 Clash / Mihomo / v2rayN / Surge，或手动填写回环地址。
3. **连接并核验指纹**：点 **连接服务器**，首次核对 SHA-256 指纹；如果提示 `PermitUserEnvironment` 未开启，直接点弹窗/横幅上的 **一键开启**（修改后重载一下 Remote IDE 窗口即可）。
4. **终端临时使用**：点 **代理命令** 复制对应 Shell 或工具（`git` / `pip` / `docker` / `huggingface-cli`）片段直接粘贴执行：
   ```bash
   # Bash / Zsh 示例
   unset all_proxy ALL_PROXY
   export http_proxy='http://127.0.0.1:17892'
   export https_proxy='http://127.0.0.1:17892'
   export HTTP_PROXY='http://127.0.0.1:17892'
   export HTTPS_PROXY='http://127.0.0.1:17892'
   export no_proxy='localhost,127.0.0.1,::1'
   export NO_PROXY='localhost,127.0.0.1,::1'
   ```

---

## 🛡️ 安全设计

- **只听回环，拒绝公网暴露**：本机代理严格限制为 loopback（`127.0.0.1`、`::1`、`localhost`）；远端固定申请 `127.0.0.1:<端口>`，并通过 `ss` / `netstat` / `/proc/net/tcp(6)` 复核，防止 `GatewayPorts` 误配把代理暴露到 `0.0.0.0` 或 `::`。
- **双跳独立 TOFU 校验**：主机公钥未通过本地信任库或人工确认前，绝不发送任何凭据；指纹异常变更立即阻断自动重连。
- **系统原生凭据库 + `zeroize`**：密码与私钥口令仅存于 macOS 钥匙串、Windows 凭据管理器或 Linux Secret Service（`keyring-core`），SQLite 只存 UUID 引用，内存敏感数据用 `zeroize` 清零。
- **零内容窥探**：流量统计仅在转发层做原子字节计数，不看、不存任何 URL、Header 或载荷。
- **可逆修改**：绝不改动远端 `.bashrc`/`.zshrc`；受控写入的 `~/.ssh/environment` 会在断开时自动清理；修改 `sshd_config` 前强制备份并在 `sshd -t` 失败时自动回滚。

---

## 🛠️ 从源码构建

### 环境依赖

- **Node.js** 20+ & **npm**
- **Rust** 工具链（Edition 2024）
- **macOS**：Xcode Command Line Tools（`xcode-select --install`）
- **Windows**：Visual Studio Build Tools（C++ 桌面开发）与 WebView2
- **Linux (Debian / Ubuntu)**：`libwebkit2gtk-4.1-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`libdbus-1-dev`、`libssl-dev`、`build-essential`

```bash
git clone https://github.com/jz35/Tunnel-Desk.git
cd Tunnel-Desk
npm ci

# 启动开发模式
npm run tauri:dev

# 运行前后端全量测试
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 打包本地安装包
npm run tauri:build
```

---

## 💻 技术栈与目录结构

| 层级 | 选型 |
| :--- | :--- |
| **桌面宿主** | [Tauri 2](https://tauri.app/)（强类型 IPC、系统托盘、原生对话框、三端打包） |
| **前端** | [React 19](https://react.dev/) + TypeScript 5.9 + [Vite 7](https://vite.dev/) |
| **后端** | Rust（Edition 2024）+ [Tokio](https://tokio.rs/) + [`russh`](https://github.com/Eugeny/russh) |
| **存储与凭据** | SQLite（`rusqlite` 内置编译，`001`–`006` 迁移）+ `keyring-core` 三端原生凭据库 |

```text
Tunnel-Desk/
├── src/                    # React 19 + TypeScript 界面与 zh-CN / en-US 双语
├── src-tauri/              # Rust 后端与 Tauri 配置
│   ├── migrations/         # SQLite 版本化迁移（001–006）
│   ├── src/
│   │   ├── ssh/            # russh 直连 & ProxyJump、认证、转发泵与远端探针
│   │   ├── tunnel/         # 隧道状态机、1s 流量推送、退避重连与新会话环境校验
│   │   ├── ssh_config.rs   # OpenSSH 配置解析与原子更新
│   │   ├── ssh_keys.rs     # Ed25519 密钥自动配置与 authorized_keys 安装
│   │   ├── diagnostics.rs  # 本机代理探测与端到端远端 HTTPS 诊断
│   │   ├── credentials.rs  # 三端原生系统凭据库适配
│   │   ├── host_keys.rs    # TOFU 主机指纹信任库
│   │   └── proxy_commands.rs
│   └── tests/              # 生命周期、存储、ssh_config、诊断与契约测试
├── demo/                   # 浏览器交互演示站（自动部署至 GitHub Pages）
├── packaging/              # Homebrew Cask & Scoop 清单
└── .github/workflows/      # 三端 CI、Release 自动构建与 GitHub Pages 部署
```

---

## 🗺️ 路线图与贡献

- **v0.2.x（已发布）**：三端自动构建与双语支持、`ProxyJump`、`ssh-agent`、`~/.ssh/config` 导入、实时流量曲线、Remote IDE 代理同步与一键 `PermitUserEnvironment`、一键免密私钥配置、精简容器回退。详见 [v0.2 路线图](docs/v0.2-open-source-roadmap.md)。
- **v0.3+（计划中）**：正向端口转发（`-L`，一键映射远端 TensorBoard / Jupyter / vLLM WebUI）、脱敏配置导入导出、开机自启与按需自动连接。
- **欢迎提 PR / Issue**：看看 [Good First Issues](docs/good-first-issues.md)、[贡献指南](CONTRIBUTING.md) 和 [安全策略](SECURITY.md)。

---

## 📄 开源协议

[MIT License](LICENSE)。如果 TunnelDesk 帮你省下了折腾服务器代理的时间，欢迎点个 ⭐ Star！
