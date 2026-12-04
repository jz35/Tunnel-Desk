# TunnelDesk P4 开发计划：正式桌面界面与 Tauri IPC

日期：2026-12-04。状态：已实现，Windows GNU 桌面真机验收通过。

**目标**：交付可启动的 Windows 桌面应用。用户可以管理服务器、通过密码或私钥发起 SSH 隧道、确认主机指纹、查看代理诊断并复制远端代理命令。每个连接状态均来自 P1–P3 后端。

**架构**：Tauri 2 承载 React、TypeScript 和 Vite 界面。IPC 层只负责调用校验、DTO 和事件转发。配置、凭据、SSH 任务与诊断继续由 `AppState`、`ServerService` 及现有模块管理。复用 `demo/` 的蓝灰配色、服务器侧栏和连接路径布局。

**依据**：[总体计划](v0.1-development-plan.md)、[P3 验收记录](p3-development-plan.md#实施与验收记录)。基线为 `codex/v0.1-p3` 的 `3bc8aed`。现有仓库包含独立 Rust 核心和静态 Demo，Tauri 窗口及 React 入口将在本阶段建立。

## 范围与约束

- P4 包含开发模式桌面窗口、正式界面、IPC、原生私钥路径选择、剪贴板及应用退出清理。托盘驻留、应用级单实例、安装包和系统休眠唤醒验收留给 P5。P4 关闭主窗口即退出并清理连接。尚未生效的托盘设置可保留在数据库中，P4 界面不提供切换入口。
- 保留 `demo/` 作为独立演示。正式窗口的空库展示空状态。活动区显示当前进程中真实的连接和诊断事件，保留有限条目。清空只影响显示，滚动日志文件留待交付阶段实现。
- 沿用 P3 对远端 loopback、指纹确认、配置 revision、活动操作互斥及凭据处理的规则。密码和口令只在表单及 IPC 入参中短暂存在。界面、日志、快照和前端持久化均无秘密。服务器仍使用现有受控诊断命令。
- 真机验收继续用 `124.223.217.117:22` 和独立远端端口 `17893`，使用前确认空闲，结束后核实释放。`17892` 的现有转发继续运行。密码、RSA 或加密私钥按可用测试账号与样本分别记录结果。

## P4-1 搭建可启动的桌面应用

**新增** 根目录 `package.json`、`package-lock.json`、`tsconfig.json`、`vite.config.ts`、`index.html`，`src/main.tsx`、`src/App.tsx`，以及 `src-tauri/build.rs`、`tauri.conf.json`、`capabilities/main.json`、`src/main.rs`、`src/desktop.rs`（以上最后两个位于 `src-tauri/` 下的 `src/`）。**修改** `src-tauri/Cargo.toml`、`Cargo.lock`、`src/lib.rs` 和根目录 `.gitignore`。开发窗口如需图标，在 `src-tauri/icons/` 加入最少的资源。

- [ ] 先检查 Windows Node、Rust MSVC 链接器与 WebView2。锁定经过构建验证的依赖。用 `desktop` Cargo feature 隔离 Tauri 依赖、构建步骤和二进制入口，保留现有 GNU 环境下的独立核心测试。配置 `npm run tauri:dev` 启用该 feature，Vite 仅监听 loopback 并使用固定开发端口。
- [ ] 使用 Tauri 应用数据目录建立 `AppPaths`，初始化一次 `AppState`。启动时显示加载页。数据库或目录锁错误显示明确的启动失败，系统凭据库不可用时仍允许查看和编辑非敏感配置。
- [ ] 管理唯一的应用退出流程。首次退出请求拦截后启动 `AppState::shutdown`，等待隧道和 worker 清理，再结束窗口进程。连续退出请求复用同一次清理。处理超时或失败时展示清理结果，避免退出请求递归触发。
- [ ] 最小权限只授予本地 `main` 窗口所需的事件监听、文件选择和剪贴板写入。前端开发时也使用同一个本地窗口。验收要求 `npm run tauri:dev` 打开空状态窗口，退出后数据目录锁可重新取得，现有核心测试入口保持可用。

## P4-2 IPC 契约、快照和事件恢复

**新增** `src-tauri/src/commands.rs`、`src-tauri/tests/desktop_contract_tests.rs`、`src/types/contracts.ts`、`src/api/desktop.ts`、`src/state/store.ts`、`src/state/useDesktopEvents.ts`、`src/state/store.test.ts`。**修改** `src-tauri/src/desktop.rs`、`server_service.rs`（位于 `src-tauri/src/`）和 `src-tauri/src/lib.rs`。

| IPC 命令 | 入参和返回约定 |
| --- | --- |
| `bootstrap`、`list_servers` | 首次加载和恢复。返回启动报告、服务器配置、每台连接快照和最近诊断。`bootstrap` 同时返回偏好和事件版本信息 |
| `save_server`、`delete_server`、`forget_credentials` | 传 `serverId` 和 `expectedRevision`。新建省略二者。保存支持 `keep`、`replace`、`forget`，返回 P1 的提交结果和 `cleanupPending` |
| `connect_server`、`disconnect_server`、`disconnect_all` | 连接返回 `operationId`，断开传当前 `operationId`。全部断开时统一标记当前操作取消，再聚合每台清理结果，给随后发起的新连接保留通道 |
| `get_connection_snapshot`、`confirm_host_key` | 确认传 `serverId`、`operationId`、`attemptId`、`requestId` 与明确决策。服务器重新连接后旧确认立即失效 |
| `test_local_proxy`、`diagnose_server`、`get_diagnostic_snapshot`、`cancel_diagnostic` | 本机检查返回 TCP 与 HTTPS 结果。远端诊断传当前 `operationId` 并返回 `runId`，取消以 `runId` 定位 |
| `get_proxy_commands`、`get_settings`、`save_settings` | 从已保存配置生成命令。偏好保存使用现有 settings revision |

- [ ] 只向 `main` 注册并发送桌面业务事件。命令入口验证调用窗口、ID、端口、当前操作和凭据决策。沿用 camelCase、UUID 字符串和公开错误码。对 `u64` 连接序号使用十进制字符串传给 JS，并通过测试核对 Rust 和 TS 契约。保存及连接使用只反序列化的秘密入参，立即转为 `SecretString`。`ServerView` 保持现有扁平配置结构。
- [ ] 转发 `connection_changed`、`diagnostic_updated` 和 `servers_changed`。连接快照内的 `pendingHostKey` 驱动确认弹窗，避免两套状态来源。配置事件在修改成功后通知重读，诊断按 `runId` 及 `queued → running → finished` 合并。桥接器遇到 Rust broadcast `Lagged` 时发出 `sync_required`，前端重新获取快照。
- [ ] 为配置变更维护进程内世代号。后端生成列表时在读取前后核对世代号，遇到并发写入则重新读取。前端拒绝覆盖较新世代的旧响应。连接事件只更新服务器集合中的成员。启动或刷新期间可缓冲未知成员事件，待同一轮配置快照确认该 ID 后再应用。删除后迟到的状态不能恢复服务器条目。诊断结果只有连接标识匹配才影响当前健康显示。
- [ ] 在 `ServerService` 中返回活动删除实际获得的断开报告，并在移除运行槽之前保留该结果。没有活动连接时报告为空。配置删除结果与凭据清理状态仍按现有事务约定返回。
- [ ] 验收覆盖监听注册后的启动竞态、新旧 operation 的事件交错、重载时恢复待确认指纹、删除后迟到事件、Rust 广播落后后恢复、重复订阅释放及秘密字段不出现在响应和事件。运行 `npm run test` 和 desktop feature 对应的 Rust 契约测试。

```text
初始化窗口:
    注册连接、诊断、配置变更和重同步监听
    缓冲初始化期间到达的事件
    拉取 bootstrap，并按配置世代号、连接 seq 和诊断阶段合并
    仅在事件比已知状态新且服务器仍存在时应用
    监听落后或窗口重新加载时重新同步
    重载或卸载时释放所有订阅
```

## P4-3 服务器管理、连接与安全对话框

**新增** `src/components/ServerSidebar.tsx`、`ServerEditor.tsx`、`ConnectionPanel.tsx`、`CredentialDialog.tsx`、`HostKeyDialog.tsx`、`src/utils/validation.ts`、`format.ts`、`src/styles/tokens.css`、`app.css`，以及 `src/components/ServerEditor.test.tsx`、`ConnectionPanel.test.tsx`。**修改** `src/App.tsx`、`src/api/desktop.ts` 和 `src/state/store.ts`。

- [ ] 迁移 Demo 视觉到正式组件，覆盖首屏加载、空库、选择服务器和启动失败。表单绑定名称、主机、SSH 端口、用户、认证方式、原生私钥路径、本机代理协议和端口、远端端口及自动重连。新建按偏好取默认代理。认证方式切换时清空不适用字段。文件选择只返回路径，后端按 P2 规则读取。
- [ ] 编辑和删除时传配置 revision。过期时读取新记录，保留当前输入供用户决定。后端拒绝活动配置变更时显示具体原因。删除活动服务器先提示将断开隧道，并在删除后单独展示凭据清理待处理或监听释放无法确认的结果。
- [ ] 连接按钮按真实状态显示连接、取消连接、取消重连或断开。取得 `operationId` 后等待快照推进。连接持续时间随 attempt 重置。隧道连接、代理健康和诊断陈旧分别显示。网络状态由后端事件驱动，重连倒计时基于 `retryAt` 展示。
- [ ] 未提供密码或密钥口令时，按后端 `CredentialMissing` 弹出输入，用户提交后以新操作重试。明确区分仅本次使用、保存及遗忘。若请求同时保存并连接，先完成显式保存，再发起连接。清空提交后或关闭弹窗时的秘密输入。
- [ ] 主机指纹弹窗显示主机、算法、SHA256 指纹及过期时间。初次支持拒绝、仅本次信任和保存信任。变更时显示旧指纹，只有明确替换操作才能允许连接。窗口刷新后从快照恢复弹窗。弹窗支持键盘、焦点恢复及可访问标签。
- [ ] 验收覆盖新增与编辑、revision 冲突、活动删除、凭据缺失、尝试期间取消、主机密钥变更、重连状态，以及 `Connected + Unverified` 不显示“代理可用”。运行 `npm run test`。

## P4-4 诊断、代理命令与偏好设置

**新增** `src/components/DiagnosticsDialog.tsx`、`ProxyCommandsDialog.tsx`、`SettingsDialog.tsx`、`ActivityLog.tsx` 和 `DiagnosticsDialog.test.tsx`。**修改** `src/App.tsx`、`api/desktop.ts`、`state/store.ts` 和 `styles/app.css`（均位于 `src/`）。

- [ ] 本机诊断展示 TCP 与 HTTPS 两段。远端诊断展示 `runId` 对应的排队、运行、完成和分类结果。支持取消当前诊断，按 P3 支持的分类展示 TLS 失败、缺少工具、目标拒绝和未验证。切换服务器或新操作后旧结果只保留为历史活动。诊断目标只展示脱敏来源。
- [ ] 根据已保存配置调用后端生成启用、清理及手动检查命令，通过原生剪贴板复制。界面显示 Bash/Zsh 的作用范围，复制成功以剪贴板返回为准。复制前可检查服务器配置是否已保存。
- [ ] 支持默认本机代理、诊断目标和现有可用设置。设置保存后刷新对应值，已连接尝试继续使用自己的连接配置。最近活动来自有界事件列表，检查失败有清楚的恢复操作。
- [ ] 验收覆盖诊断取消后隧道仍显示 Connected、HTTP 403 显示目标拒绝、剪贴板失败反馈，以及快捷键和键盘可达性。运行 `npm run test`、`npm run build`。

## P4-5 Windows 真机验收与 P5 交接

**修改** `docs/p4-development-plan.md`，记录运行过的检查、环境与未覆盖项。端到端验收沿用 `src-tauri/examples/tunnel_probe.rs` 辅助比对后端行为。

- [ ] 在 Windows 开发窗口完成空库启动、新建服务器、指纹确认、连接、代理诊断、命令复制和退出。使用临时应用数据目录和 `17893`。HTTP 与 SOCKS5 分别验证，确认 `17892` 不受影响。
- [ ] 验证应用重启后的配置及主机信任恢复、已有配置切换、退避时取消、断开全部、诊断中退出，以及 `17893` 监听释放。用本地受控 SSH fixture 验证密码错误、主机公钥变更及断线恢复，避免干扰持续运行的服务器会话。
- [ ] 运行 `npm ci`、`npm run test`、`npm run build`、`cargo fmt --all -- --check`、核心 `cargo test --locked --all-targets` 和 MSVC 环境下的桌面编译。把真实通过的认证方式与工具链前提写入验收记录。P5 据此增加托盘驻留、单实例唤醒、安装包及系统休眠恢复验收。

## 实施与验收记录

- 使用 `npm ci` 安装锁定依赖，运行 `npm run tauri:dev` 启动桌面开发窗口。桌面入口先构建前端，再从回环地址加载构建后的页面。本机 WebView2 在 Vite 按需编译模式下出现空白页，加载构建后的页面可稳定渲染。
- 通过 8 项前端测试和 Vite 生产构建。Rust 格式检查通过，核心回归含桌面序列化契约共 42 项通过，1 项会写入 Windows 系统凭据库的可选测试按默认配置跳过。
- Windows GNU 的桌面构建和 WebView2 实测通过。当前机器没有完整的 MSVC C++ 工具链，MSVC 构建留待相应环境验证。
- 在 Windows 应用窗口通过 Ed25519 登录 `124.223.217.117:22`，使用测试端口 `17893`。验证空库启动、新增服务器、页面重载恢复待确认指纹、HTTP 与 SOCKS5 两种远端诊断均返回 HTTP 200，以及原生剪贴板复制。密码登录通过本地 SSH fixture 覆盖。本轮未在指定服务器验收密码、RSA 或加密私钥登录。
- 重启后恢复服务器配置和已信任主机密钥，两次在连接期间关闭窗口均正常退出，确认 `17893` 已释放。WebView2 在关闭时输出窗口类别注销提示，未影响进程退出或端口释放。验收前确认 `17892` 已无监听，本轮未使用该端口。
