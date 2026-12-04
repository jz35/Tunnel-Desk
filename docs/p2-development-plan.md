# TunnelDesk P2 开发计划：SSH 连接闭环

日期：2026-12-04。状态：待实施。

**目标**：从 P1 已保存的服务器配置发起 SSH 连接，在确认主机身份后认证并建立反向隧道，支持取消、断开、多服务器并发及退出清理。

**架构**：`ServerService` 协调配置和连接入口，`TunnelManager` 管理连接槽和快照，单次连接任务独占 SSH 会话。`HostKeyService` 管理主机确认，复用 P1 的 SQLite worker。验收探针通过同一业务入口运行。

**技术与依据**：Rust、Tokio、russh、rusqlite、现有系统凭据适配器。对照[总体计划](v0.1-development-plan.md)及 [P1 开发计划](p1-development-plan.md)。

## 范围与约束

- P2 每次手动连接只尝试一次。自动重连、持续诊断和代理命令生成进入 P3，Tauri IPC 与正式界面进入 P4。
- 正式配置沿用 P1 固定远端端口 `1024–65535`，监听请求固定为 `127.0.0.1`。本机代理仅使用已验证的 loopback 地址，解析 `localhost` 时检查全部结果，转发复用已验证的地址。
- P0 适配器当前在确认远端监听严格绑定 `127.0.0.1` 后才接收转发通道。P2 保留这一行为作为默认方案。`ss` 缺失、检查失败或结果不明确时关闭隧道，并返回“无法验证监听范围”。这比总体计划里允许显示“未验证”的方案更严格。
- SSH 握手网络等待和认证各限 15 秒，人工确认另计 120 秒。本机 TCP 检查限 3 秒，每个 SSH 会话最多 64 路转发通道。实现时验证网络计时不会在等待用户确认时提前终止。
- 公开快照、事件和错误只包含允许展示的字段。密码、私钥口令、密钥内容及系统凭据引用留在后端。临时凭据只属于当前操作，结束后释放。
- 复用锁定的 SSH 依赖、P1 配置模型及凭据恢复流程。按任务验证，代码实施前按项目约定确认文件与伪代码范围。

## P2-1 连接状态和事件

**修改** `src-tauri/src/models.rs`、`error.rs`、`lib.rs`。**新增** `src-tauri/src/events.rs`、`src-tauri/tests/connection_event_tests.rs`。

- [ ] 定义 `ConnectionSnapshot`，包含 `server_id`、`operation_id`、`attempt_id`、`seq`、`state`、`health`、`connected_at`、`last_error`。P2 实际尝试使用 `attempt_id=1`，无运行记录时返回默认 `Disconnected` 快照。同一服务器用单调递增的 `seq` 排序，进程重启后重新读取快照。
- [ ] 定义状态转换。正常路径为 `CheckingProxy → Connecting → [AwaitingHostKey] → Authenticating → OpeningForward → Connected`。主动取消进入 `Disconnecting`，各结束路径共用 `CleaningUp`。清理后主动断开进入 `Disconnected`，失败进入 `Failed`。独立保存清理结果，避免覆盖主错误。
- [ ] 定义 `EventHub::subscribe() -> broadcast::Receiver<ConnectionEvent>` 和内部发布接口。由管理器在同一短锁内更新快照、分配序号并发布事件。接收者发现事件丢失时重新读取快照。状态事件只接受当前操作的写入。
- [ ] 增加稳定错误码，区分本机代理不可达、凭据缺失、身份拒绝或变更、认证失败、网络超时、转发拒绝、监听检查失败、清理异常。服务端的通用拒绝保留为“转发请求被拒绝”。
- [ ] 验证 `stale_operation_cannot_publish`、`lagged_receiver_can_reload_snapshot`、`public_connection_data_omits_secrets`。运行 `cargo test --test connection_event_tests`。

## P2-2 主机信任与迁移

**新增** `src-tauri/migrations/002_host_keys.sql`、`src-tauri/src/host_keys.rs`、`src-tauri/tests/host_key_tests.rs`。**修改** `src-tauri/src/storage.rs`、`lib.rs` 和 `src-tauri/tests/storage_tests.rs`。

- [ ] 将迁移版本推进到 2。空库依次应用 `001` 和 `002`，已有 v1 库先备份再执行 `002`，每次升级的表变更、版本记录和 `user_version` 同事务提交。保留已有配置、设置及凭据清理队列。
- [ ] 以规范化 `(host, ssh_port)` 为主键存储算法、公钥编码、SHA256 指纹和信任时间。增加 `find_host_key(endpoint)` 和 `compare_and_set_host_key(endpoint, expected, new)`。比较完整公钥记录，以事务阻止两个确认请求相互覆盖。
- [ ] 实现 `HostKeyService::verify(context, public_key) -> AppResult<()>`、`confirm(context, request_id, decision) -> AppResult<()>` 与 `cancel_pending(operation_id)`。`context` 包含 `server_id`、`operation_id`、`attempt_id`。先登记一次性请求，再将待确认信息放入可查询快照并发布事件。
- [ ] 未知主机允许拒绝、仅本次信任或保存信任。已保存公钥变化时默认阻断，只接受显式替换决策，提交前比较旧公钥。取消、过期、错位或重复的请求不能开启认证。若持久化已在确认后提交，随后的取消仍须阻断认证，不撤回已完成的显式信任更新。
- [ ] 验证 `migration_preserves_v1_data`、`trusted_key_survives_reopen`、`stale_confirmation_is_rejected`、`changed_key_requires_explicit_replace`、`concurrent_replace_has_one_winner`。用可控时钟或注入期限验证超时。运行 `cargo test --test storage_tests --test host_key_tests`。

## P2-3 单服务器连接与转发

**新增** `src-tauri/src/tunnel/mod.rs`、`manager.rs`、`supervisor.rs`、`src-tauri/tests/forwarding_tests.rs`。**修改** `src-tauri/src/ssh/client.rs`、`handler.rs`、`auth.rs`、`forwarding.rs`、`lib.rs`，按需调整 SSH 模块导出。

- [ ] 将 P0 客户端的主机校验拆成可注入接口，保留 `ssh_probe` 使用的固定指纹入口。产品连接在 SSH 握手的公钥回调完成验证，认证阶段才使用密码或私钥。通过取消令牌和分段超时覆盖 TCP、SSH 握手、人工确认及认证。
- [ ] 定义 `TunnelManager::snapshot(server_id) -> ConnectionSnapshot`、`subscribe()` 及内部连接注册与结束接口。由 `supervisor` 独占一次操作的 SSH 会话、转发通道和待确认请求，快照更新携带当前连接标识。
- [ ] 优先使用本次用户输入，其次使用 P1 保存的凭据。密码缺失直接返回提示。未提供口令时仍尝试加载未加密私钥，只有确定是加密密钥且缺少口令时才提示输入。沿用密钥文件类型和大小约束，底层错误映射成固定公开文案。
- [ ] 本机代理预检成功后发起 SSH 连接。服务端接受转发后记录监听申请，再验证实际绑定。验证通过才启用转发并进入 `Connected`，初始代理健康状态为 `Unverified`。检测到 SSH 会话结束后进入清理；P2 不重试。
- [ ] 清理顺序为禁止新通道、取消待确认和桥接任务、尝试撤销远端监听、关闭 SSH、等待子任务。对转发请求已发出但响应未知的情况，仍关闭会话。各步骤有界，前一步失败也继续执行后续步骤。断网时单独记录远端释放无法确认。
- [ ] 验证 `auth_starts_only_after_host_trust`、`unverified_binding_never_enables_forwarding`、`cancel_pending_forward_closes_transport`、`active_bridges_drain_on_cancel` 和双向半关闭。使用可控测试传输覆盖时序，并由 P2-5 补真实 SSH 验证。运行 `cargo test --test forwarding_tests`。

## P2-4 配置与应用生命周期

**修改** `src-tauri/src/server_service.rs`、`app_state.rs`、`tunnel/manager.rs`、`src-tauri/tests/server_service_tests.rs`、`lifecycle_tests.rs`。**新增** `src-tauri/tests/tunnel_lifecycle_tests.rs`。

- [ ] 通过 `ServerService` 暴露 `connect(id, supplied_secret) -> AppResult<OperationId>`、`disconnect(id, operation_id) -> AppResult<DisconnectReport>`、`connection_snapshot(id)`、`subscribe_connections()` 和 `confirm_host_key(context, request_id, decision)`。`connect` 只等待配置与操作登记，网络结果由快照和事件报告。重复请求返回当前操作标识。
- [ ] 用每服务器锁协调连接、编辑、删除和忘记凭据。固定锁顺序为每服务器锁、P1 全局写锁。SSH 任务及其清理不反向获取这两把锁。等待网络或清理时释放全局写锁及快照短锁。读配置与凭据解析使用固定配置记录，避免连接以不同 revision 的身份和凭据组合启动。
- [ ] 活动期间允许名称修改，拒绝连接相关字段修改及凭据替换或遗忘。删除先核对 revision，再封住本服务器连接入口，取消并等待当前操作释放本地资源，然后使用 P1 删除事务。远端监听释放未确认时单独报告。等待本地任务退出超时时保留配置和连接槽供重试。
- [ ] 退出先禁止新连接和新配置变更，并发取消全部活动操作，等待各操作完成后关闭 P1 worker。关闭期限内仍有任务时报告未清理项，保持必要资源供清理继续，防止启动第二个实例抢占同一数据目录。
- [ ] 验证 `duplicate_connect_reuses_operation`、`old_disconnect_cannot_stop_new_operation`、`delete_blocks_concurrent_connect`、`active_connection_rejects_credential_updates`、`one_server_does_not_block_another` 和 `shutdown_cleans_tunnels_before_workers`。并发断言用 barrier 或 channel 控制时序。运行 `cargo test --test tunnel_lifecycle_tests --test server_service_tests --test lifecycle_tests`。

```text
connect(id, secret):
    在每服务器锁内读取配置并检查应用状态
    当前存在活动操作 → 返回当前 operation_id
    注册固定配置、取消令牌和初始快照
    启动受管连接任务并返回 operation_id

连接任务:
    检查本机代理 → SSH 握手并确认主机身份 → 认证
    申请远端监听 → 验证绑定 → 启用转发
    等待取消或 SSH 断开
    汇总清理结果 → 发布最终快照 → 结束任务

删除(id, revision):
    持有每服务器锁，校验 revision
    取消并等待当前任务退出
    进入 P1 事务，删除配置并登记凭据清理
```

## P2-5 验收与交接

**新增** `src-tauri/examples/tunnel_probe.rs`。如需要增加本地测试夹具，实施前明确文件范围。保留 P0 `ssh_probe` 和 P1 `data_probe` 的用法。

- [ ] 探针要求显式指定专用测试数据目录、测试服务器和临时远端端口，调用正常 `AppState` 与 `ServerService`，秘密通过无回显输入。首次确认前，将显示的指纹与独立来源核对。
- [ ] 真实正向验收：从 Windows 对已授权的 Linux OpenSSH 建立隧道，由远端通过 `127.0.0.1:<测试端口>` 经本机代理请求指定测试目标。确认请求经过本次隧道，随后主动断开，检查本地任务退出和远端监听释放。重新打开专用数据目录后验证已保存主机公钥仍有效。
- [ ] 取消矩阵覆盖本机检查、DNS/TCP、握手、待确认、认证、等待转发响应及活跃通道。故障矩阵覆盖错误凭据、指纹变化、端口占用或服务端禁止转发、监听检查失败与 SSH 意外断开。分别记录最终状态、本地任务结束和远端释放证据。
- [ ] 在测试账号或测试实例补齐文档尚未记录通过的密码、RSA、加密私钥、20 路并发和半关闭验证。认证方式分别记录通过结果，避免用一种登录组合代替其他组合。测试过程不修改现有生产 SSH 配置。
- [ ] 在 `src-tauri` 运行 `cargo fmt --all -- --check`、`cargo test --locked --all-targets`、`cargo build --locked --examples`。保留真实验收的脱敏记录，列出实际通过的认证方式、监听检查结果及未能验证的场景。

P2 完成后，P3 可以在现有管理器和单次连接任务上接入重试，通过新的 `attempt_id` 隔离每次尝试，再扩展诊断与代理命令生成。P4 可复用快照订阅和主机确认入口接入界面。
