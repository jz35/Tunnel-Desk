# TunnelDesk P3 开发计划：连接可靠性与代理诊断

状态：已实现，HTTP 和 SOCKS5 真机验收通过。

**目标**：让用户主动建立的 SSH 隧道在暂时断网后恢复，能区分隧道状态、代理链路和目标站点结果，并生成可复制到远端 Bash 或 Zsh 的代理命令。

**架构**：保留 P2 的 `ServerService` 和 `TunnelManager`。一次用户连接对应一个 operation，supervisor 在其内依次运行多个 attempt。每个 attempt 独占 SSH 会话、转发和诊断任务。健康状态与连接状态分别更新。

**依据**：[总体计划](v0.1-development-plan.md)和 [P2 开发计划](p2-development-plan.md)。P2 探针已在 `124.223.217.117:22` 验证 Ed25519 登录、HTTP 代理请求、重启后信任恢复及监听释放。该服务器另有通过 OpenSSH 启动的持续转发，最后验证使用远端 `127.0.0.1:17892` 和本机 `127.0.0.1:7892`。

## 范围与约束

- 使用现有服务器配置中的 `auto_reconnect` 和偏好设置中的 `diagnostic_url`，无需修改 SQLite schema。应用重启后等待用户主动连接。托盘、IPC 和前端交互沿用 P4/P5 的范围。
- 产品 SSH 会话保持 P2 的监听约束。只有确认远端监听为 `127.0.0.1` 才启用转发。监听检查无法完成时关闭该 attempt。远端 curl 缺失只影响诊断，已经通过监听校验的隧道仍可使用。
- 主机密钥重新验证发生在每次 SSH 认证前。后台重连遇到未知或变更密钥时停止，由用户重新发起连接并确认。仅本次信任限定在当前 operation，期间若持久化公钥被替换，以最新持久化记录为准。
- 所有等待都可取消。诊断和重连事件都带 `server_id`、`operation_id`、`attempt_id`，并按现有 `seq` 更新快照。旧 attempt 的结果和确认不能写入当前尝试。
- 密码、口令、诊断 URL 的查询参数及远端原始输出不上报。公开结果只给阶段、结果代码、耗时、HTTP 状态和经过脱敏的目标。保留 P2 的验收入口和 `verify_tunnel` 兼容行为。

## P3-1 重连策略与错误分类

**新增** `src-tauri/src/tunnel/retry.rs`。**修改** `src-tauri/src/tunnel/mod.rs`、`src-tauri/src/error.rs`、`src-tauri/src/ssh/client.rs`。

- [ ] 定义阶段 `LocalProxy`、`SshConnect`、`HostKey`、`Authenticate`、`OpenForward`、`VerifyListener`、`Transport`、`Cleanup`。`classify_failure(stage, code) -> RetryClass` 输出 `Transient`、`UserAction`、`Cancelled` 或 `Fatal`。仅已识别的暂时网络错误、本机 TCP 代理不可达、已建立会话丢失进入 `Transient`。身份不一致、凭据错误、认证方法不支持、明确转发拒绝、监听校验失败与本地清理未完成均停止。保留底层分类信息，避免把 SSH 协议不兼容和权限错误归并为可重试的网络错误。
- [ ] 实现 `retry_delay(retry_index, jitter) -> Duration`。基准依次为 2、5、10、30、60 秒，之后使用 60 秒基准。每次加入 ±20% 抖动，最终上限 60 秒。抖动来源可注入，测试使用固定值。连续 `Connected` 达到 60 秒后，下一次失败从首档重新计时，使用单调时钟。
- [ ] 覆盖退避下限和上限、短连接反复断开的退避累积，以及认证错误和转发拒绝不会被同一阶段的超时分类误判。运行 `cargo test --locked --lib retry`。

## P3-2 Supervisor 重连、凭据和事件隔离

**修改** `src-tauri/src/tunnel/manager.rs`、`supervisor.rs`、`src-tauri/src/events.rs`、`src-tauri/src/host_keys.rs`、`src-tauri/src/server_service.rs`、`src-tauri/tests/tunnel_lifecycle_tests.rs`。

- [ ] 将 `supervisor::run` 拆成 operation 循环和 `connect_once`。operation 保持同一个取消令牌和连接标识。每次开始 attempt 时递增编号并创建子令牌。使用固定的配置 revision。每次认证从 operation 内存按需生成认证材料，结束 operation 后释放临时秘密。继续由系统凭据库提供已保存秘密。
- [ ] 在 manager 的连接槽记录当前 attempt。增加 `WaitingRetry`、`retry_at` 和结构化错误阶段。退避开始时发布上一次失败和清理结果，下一次 attempt 开始时清除旧健康状态和待确认请求。注册下一次 attempt 后，所有状态、确认和诊断请求校验完整连接标识。
- [ ] 保留同服务器重复连接返回原 operation 的行为。`WaitingRetry` 仍是活动操作。主动断开、删除和应用退出取消 operation，并等待清理完成。若尝试失败但远端端口释放因断网无法验证，只在本地传输及子任务已结束后允许重试。下一次实际监听若被拒绝，按服务端拒绝处理。
- [ ] 用可控时钟和本地 SSH fixture 验证 `transient_failure_recovers_with_same_operation`、`cancel_during_backoff_prevents_next_attempt`、`late_attempt_event_is_ignored`、`auto_reconnect_off_stops_after_failure`、`changed_host_key_stops_unattended_retry`。运行 `cargo test --locked --test tunnel_lifecycle_tests`。

```text
run(operation, config):
    固定配置和本次凭据来源
    while operation 未取消:
        创建 attempt，绑定取消令牌、SSH 会话和诊断任务
        outcome = connect_once(attempt)
        取消并等待本次诊断与转发任务，关闭 SSH，记录清理结果
        若 operation 已取消、重连关闭、失败不可重试或本地清理未完成:
            发布最终快照并结束
        根据稳定连接时长和连续失败次数计算下一次时间
        发布 WaitingRetry，并等待退避或取消
```

## P3-3 安全的远端探测与分层诊断

**新增** `src-tauri/src/ssh/remote_exec.rs`、`src-tauri/src/diagnostics.rs`、`src-tauri/tests/diagnostics_tests.rs`。**修改** `src-tauri/src/ssh/client.rs`、`src-tauri/src/ssh/mod.rs`、`src-tauri/src/models.rs`、`src-tauri/src/lib.rs`。本机 HTTPS 探测需要新增客户端依赖时，同步修改 `src-tauri/Cargo.toml` 和 `Cargo.lock`，先验证 HTTP、SOCKS5 和 Windows GNU 构建。

- [ ] 提取 `RemoteProbe` 内部枚举与 `run_probe(probe, stop) -> Result<ExecOutput, ProbeError>`，覆盖监听检查、curl 可用性检查和代理 HTTPS 请求。复用 P2 的监听解析和探针兼容入口。每次使用无 PTY 的 SSH channel，统一 15 秒总期限，stdout 和 stderr 分别限 16 KiB。取消、超时或超限时关闭 channel，输出只用于内部分类。向上层提供明确的 exec 拒绝、工具缺失、超限和超时结果。
- [ ] 复用现有 HTTPS URL 校验，增加 `shell_quote(&str)`，拒绝 NUL 和换行，并转义单引号。远端 curl 将 `-q` 放在首个选项，禁用 URL globbing，显式指定 `--proxy` 和 `--noproxy ''`，保持 TLS 校验并禁用自动跟随重定向。代理地址固定为远端 `127.0.0.1`，端口来自配置，SOCKS5 使用 `socks5h`。使用固定参数位置传入 URL，禁止对外接受任意命令字符串。
- [ ] 实现 `test_local_proxy(proxy, target, stop) -> LocalProbeResult`。先做最长 3 秒的 loopback TCP 检查，再通过指定代理发出 HTTPS 请求，HTTP 阶段最长 10 秒。HTTP 客户端只配置显式代理，禁用环境代理、回退直连及自动重定向。HTTP、SOCKS5 按配置选择。仅记录响应头状态并关闭响应，避免下载响应体。底层无法区分代理协商与目标网络失败时使用组合错误。
- [ ] 定义 `ProbeOutcome`，分别表示代理不可达、网络或代理协商失败、TLS 失败、目标成功、重定向、目标拒绝、目标服务错误及未验证。2xx 为本次目标成功，3xx 记录重定向，4xx/5xx 记录目标已响应。curl 缺失和 exec 被拒标为未验证。用确定的退出码与 HTTP 状态组合分类，拒绝把 `000`、截断输出和任何 curl 失败当成成功。
- [ ] 用受控代理和目标 fixture 验证 HTTP/HTTPS 与 SOCKS5 行为、环境旁路被覆盖、代理失败时没有直连，并验证 403、证书失败、缺失 curl、输出超限、引用和控制字符。运行 `cargo test --locked --test diagnostics_tests`。

## P3-4 诊断服务、健康周期和取消

**修改** `src-tauri/src/diagnostics.rs`、`src-tauri/src/events.rs`、`src-tauri/src/server_service.rs`、`src-tauri/src/tunnel/manager.rs`、`supervisor.rs`、`src-tauri/tests/diagnostics_tests.rs`、`tunnel_lifecycle_tests.rs`。

- [ ] 暴露 `start_remote_diagnostic(server_id, operation_id) -> AppResult<RunId>`、`diagnostic_snapshot(run_id)`、`cancel_diagnostic(run_id)` 和 `subscribe_diagnostics()`。为每次运行记录连接标识、脱敏目标、来源、阶段、耗时和结果。每个连接 attempt 保存有限的最近结果，事件漏读后可从快照恢复。`verify_tunnel` 通过同一执行通道提交兼容探测。
- [ ] 手动及自动完整诊断共用同一个许可，运行中复用同一目标的 `run_id`，目标冲突时返回忙。提供独立的诊断取消令牌并等待 channel 收尾。SSH supervisor 继续监听会话结束，诊断不能占住连接循环。若诊断只能借用会话，使用可并发的 channel 入口和独立的 transport 完成通知。SSH 退出时取消并等待所有本次探测，再释放会话。
- [ ] `Connected` 后立即完整探测一次。每 30 秒执行轻量本机 TCP 检查，每 5 分钟完整探测。周期加入 ±20% 抖动，上一检查未结束时跳过该轮。完整检查使用启动时取得的 `diagnostic_url` 快照。健康状态增加 `Checking`、`Healthy`、`Degraded`，保留 `Unknown` 和 `Unverified`。连接快照记录上一次验证时间与目标，完整成功超过 10 分钟后标为陈旧。轻量失败和目标拒绝分别记录原因，保留现有 SSH 会话。轻量恢复后以新的完整结果确认健康。
- [ ] 测试周期调度、手动与自动检查的去重、诊断取消后隧道可用、断开使诊断终止，以及旧 attempt 的完成结果不会覆盖当前健康状态。运行 `cargo test --locked --test diagnostics_tests --test tunnel_lifecycle_tests`。

## P3-5 代理命令与真实验收

**新增** `src-tauri/src/proxy_commands.rs`、`src-tauri/tests/proxy_commands_tests.rs`。**修改** `src-tauri/src/lib.rs`、`src-tauri/src/server_service.rs`、`src-tauri/examples/tunnel_probe.rs`。

- [ ] 实现 `generate(protocol, port) -> AppResult<ProxyCommandBundle>`。只使用校验后的端口和固定地址 `127.0.0.1`。HTTP 模式清理 `ALL_PROXY`/`all_proxy`，设置 HTTP/HTTPS 大小写变量，值均为 `http://127.0.0.1:<port>`。SOCKS5 清理 HTTP/HTTPS 变量，设置 `ALL_PROXY`/`all_proxy` 为 `socks5h://127.0.0.1:<port>`。两者设置 `NO_PROXY`/`no_proxy` 为 `localhost,127.0.0.1,::1`。
- [ ] 输出启用、清理和手动 HTTPS 检查命令及作用范围说明。命令只供复制到远端当前 Bash/Zsh 会话，由用户执行。清理命令会移除本工具管理的代理变量，说明先前自定义值需要用户自行恢复。用预设旧变量的隔离 shell 检查两协议切换、清理、端口边界及手动检查明确走指定代理。
- [ ] 用本地 fixture 验证断网或会话中断后恢复、退避中取消，以及目标返回 403 时隧道仍可转发。优先通过 fixture 模拟故障，保持现有会话可用。
- [ ] 用 `124.223.217.117:22` 做真实验收，默认使用单独的测试端口 `17893`，先确认该端口空闲并校验实际绑定。保留现有 `17892` 持续转发。用现有本机代理验证远端 HTTPS 请求、`ss` 检查和断开后测试端口释放。自动恢复通过中断本次测试会话验证。HTTP 与 SOCKS5 分别记录，只有本机端口实际支持的协议才记通过。
- [ ] 在 `src-tauri` 运行 `cargo fmt --all -- --check`、`cargo test --locked --all-targets`、`cargo build --locked --examples`。Windows 沙箱若限制 loopback fixture，则在允许本机 SSH 测试的环境运行。记录运行过的协议、故障矩阵和真实验收证据，向 P4 交付连接快照、诊断事件及命令生成接口。

## 实施与验收记录

- Windows GNU 格式检查、全部 targets 测试及 examples 构建通过。41 项通过，1 项需要写入 Windows 系统凭据库的可选测试沿用默认跳过。集成测试覆盖退避取消、重连关闭、主机密钥变更、诊断取消和 HTTP 403。
- 本机完整代理检查调用系统 curl 执行 HTTPS HEAD，仅收集状态码。Windows 使用系统目录的 `curl.exe`。系统工具缺失时返回未验证。远端诊断继续通过 SSH channel 执行 HTTPS 探测。
- 在 `124.223.217.117:22` 上以 Ed25519 认证，使用远端测试端口 `17893` 和本机代理 `7892`。HTTP 和 SOCKS5 分别验证了首次连接、重启后恢复主机信任、测试传输中断后同一 operation 的第二次 attempt 自动恢复。中断前后均返回 HTTP 200。
- 两轮结束均确认本地清理完成、远端 `17893` 已释放。复查原有 `17892` 持续转发仍绑定 `127.0.0.1`，代理请求仍返回 HTTP 200。中断测试使用独立的本机中继模拟连接丢失，实际系统休眠与唤醒留待桌面验收。
