# TunnelDesk P1 开发计划

日期为 2026-12-03。本文用于批准后续实现的文件范围、接口和验收方式，当前状态为待实现。

总体方案见 [v0.1 开发方案](v0.1-development-plan.md)。代码基线为 `codex/v0.1-p0` 分支的 `b5d47dd`。本文的函数签名均为应用接口设计，具体第三方依赖版本在实施时锁定并编译验证。

## 1. P1 交付目标与阶段衔接

P1 完成服务器和偏好设置的持久化，以及密码、私钥口令的系统凭据库保存和清理。用户重启应用后仍能读取已保存的配置，凭据存储失败或操作中断后有确定的恢复路径。

交付入口包括可复用 Rust 服务层和 `data_probe` 验收程序。Tauri setup 后续使用同一个 AppState 初始化接口。正式窗口、托盘、连接状态机与自动重连分别在 P2–P5 接入。

这是对总体方案 P1 启动范围的细化。P1 先实现独立于 Tauri 的初始化和关闭，避免把尚未实现的 TunnelManager、EventHub 或托盘作为假对象塞进 AppState。P2 再把连接生命周期协调加入 ServerService，P4 接入 IPC。

### 1.1 已有基础与实测边界

上一轮在指定 Linux 服务器上，用 Windows Rust 探针和已有 Ed25519 密钥完成了以下验证。

| 项目 | 已有结果 |
| --- | --- |
| 主机身份 | 读取已信任指纹进行固定校验，错误指纹被拒绝 |
| 基础转发 | 服务器收到本机回环测试服务的唯一响应 |
| HTTP/SOCKS5 | 经本机 7892 访问 HTTPS 目标均返回 200 |
| OpenAI API | 未发送 API 凭据的请求返回 401，确认接口可达 |
| 清理 | 临时端口在独立 SSH 会话中确认已释放 |
| 凭据库 | Windows 临时条目的写入、读取、删除通过 |
| 构建 | Rust GNU 临时工具链下完成编译和现有单元测试 |

这些结果来自前序实际执行记录，本次编写文档未重新运行网络测试。P0 密码登录、RSA、加密私钥、20 路并发、半关闭和各阶段取消矩阵仍需补齐。当前 root 登录只提供 publickey，密码登录应使用支持密码认证的独立测试账号。P1 的数据工作可以继续，P0 未验证项继续作为相关连接能力发布前的验收条件。

### 1.2 P1 完成条件

1. 新建、修改、查询、删除服务器，重开数据库后结果一致。
2. 配置默认值和端口校验有明确行为，旧 revision 更新返回冲突。
3. 数据库、序列化输出和错误信息均不出现秘密明文。
4. 记住、替换、忘记密码和私钥口令均有可验证结果。
5. 系统凭据操作与数据库提交之间失败时，可以恢复到一致状态。
6. 正常关闭等待已接收操作结束，数据库锁与工作线程释放。
7. 临时测试目录、测试凭据均能清理，清理失败会明确报告。

## 2. 文件变更清单

所有路径相对仓库根目录。下面的实现变更需要后续开发确认，本文只列计划。

| 文件 | 操作 | 职责 |
| --- | --- | --- |
| `src-tauri/Cargo.toml` | 修改 | 加入 SQLite、序列化、URL、错误与路径依赖，提升凭据库依赖为生产依赖 |
| `src-tauri/Cargo.lock` | 修改 | 由 Cargo 生成锁定结果 |
| `src-tauri/src/lib.rs` | 修改 | 导出 P1 服务模块，继续导出现有 ssh 模块 |
| `src-tauri/src/models.rs` | 新增 | 配置、编辑请求、视图和结果类型 |
| `src-tauri/src/error.rs` | 新增 | 稳定错误码及安全公共错误 |
| `src-tauri/src/storage.rs` | 新增 | SQLite worker、迁移和事务 |
| `src-tauri/migrations/001_initial.sql` | 新增 | 表、索引、字段检查约束 |
| `src-tauri/src/credentials.rs` | 新增 | 系统凭据适配器及独立 worker |
| `src-tauri/src/server_service.rs` | 新增 | 配置与凭据跨存储协调 |
| `src-tauri/src/app_state.rs` | 新增 | 应用路径、初始化、恢复和关闭 |
| `src-tauri/examples/data_probe.rs` | 新增 | 可复现的 P1 验收入口 |
| `src-tauri/tests/storage_tests.rs` | 新增 | 迁移、revision、事务、重启测试 |
| `src-tauri/tests/credential_tests.rs` | 新增 | 系统存储适配和错误分类测试 |
| `src-tauri/tests/server_service_tests.rs` | 新增 | 保存、删除与故障恢复流程测试 |
| `src-tauri/tests/lifecycle_tests.rs` | 新增 | 多实例目录锁、取消、关闭测试 |
| `src-tauri/tests/support/mod.rs` | 新增 | 临时目录、可故障注入的凭据存储 |
| `.gitignore` | 新增 | 排除 target、运行数据库及测试临时产物 |

P1 新增依赖候选为 `serde`、`serde_json`、`thiserror`、`rusqlite`、`url`、`directories`、`fs2` 和 `uuid`，测试用 `tempfile`。优先评估 bundled SQLite，确保最终用户不需要安装 SQLite。现有便携 C 工具链是否能编译该组合，需要在第一个实施任务验证。

`keyring-core` 和 `windows-native-keyring-store` 从 Windows dev-dependencies 移至 Windows dependencies。非 Windows 构建使用明确的 PlatformUnsupported 结果，macOS 原生存储待后续适配。`uuid` 用于服务器 ID、操作 ID 和凭据引用，移为正常依赖。现有 P0 probes 保留可编译性。

## 3. 数据契约

### 3.1 配置与返回视图

| 类型 | 字段及含义 |
| --- | --- |
| `ServerId` | 后端生成 UUID，字符串传输 |
| `Revision` | u32，从 1 开始，更新加 1，溢出返回明确错误 |
| `ServerDraft` | name、host、sshPort、username、authMethod、keyPath、proxy、remotePort、autoReconnect |
| `ServerRecord` | ServerDraft 加 id、revision、credentialRef、createdAt、updatedAt，只在后端使用 |
| `ServerView` | 返回非敏感配置、revision、hasSavedCredential，不暴露秘密值或凭据内部引用 |
| `ProxyConfig` | loopbackHost、port、protocol，默认 127.0.0.1、7892、HTTP |
| `AuthMethod` | Password 或 PrivateKey，后一项必须有 keyPath |
| `SaveServerInput` | id?、expectedRevision?、draft、credentialUpdate |
| `CredentialUpdate` | Keep、Replace(SecretString)、Forget |
| `AppSettings` | revision、closeToTray、defaultProxy、diagnosticUrl |
| `MutationResult<T>` | 已提交结果 T、cleanupPending 和 warningCode? |
| `StartupReport` | storageReady、credentialAvailability、pendingCleanupCount |

`SecretString` 在 P1 中定义为 `Zeroizing<String>` 的薄封装，手写 Debug 仅输出 `[REDACTED]`，不派生 Serialize。密码从持久化请求单独输入，不放进 ServerDraft。当前会话临时密码留给 P2 的连接请求设计。

`Keep` 的含义是保持现有引用。新建服务器时相当于无保存凭据。更换用户名、host、SSH 端口、认证方式或私钥路径时，如果原来有凭据，Keep 返回 CredentialDecisionRequired，要求明确 Replace 或 Forget，避免把旧秘密用于新身份。

P0 的 `ssh::ProxyProtocol` 暂时作为传输层类型保留。P1 配置使用可序列化的 `ProxyProtocol`，P2 接入连接时集中转换，避免为存储需求改动已验证的传输实现。

### 3.2 校验细则

- 名称 trim 后长度 1–80 字符，拒绝控制字符。
- host 支持 ASCII DNS、IPv4、无方括号的 IPv6。规范化 DNS 为小写，IP 使用标准表示。拒绝 URI、用户信息、换行和空白。
- username 长度 1–64，只允许字母、数字、下划线、点和短横线。
- SSH 和本机代理端口为 1–65535，远端固定端口为 1024–65535。P0 的自动分配端口用于探针，P1 保存配置使用固定端口。
- 本机代理允许 loopback IP 和 localhost。localhost 在连接时再次验证解析结果，数据库校验不做 DNS 请求。
- PrivateKey 要求非空绝对路径，UI 后续通过文件选择器产生路径。保存时允许文件暂时不存在，连接时给出文件错误，适配可移动磁盘等情况。
- diagnosticUrl 只允许 HTTPS、无用户名密码、无 fragment、无控制字符，长度上限 2048。
- 秘密限制为 4096 UTF-8 字节，超限返回输入错误。空密码不持久化，未加密私钥使用 Forget 表达无需保存口令。
- JSON 字段 camelCase，时间统一 UTC RFC3339，日志及显示转换在外层处理。

## 4. 数据库设计

数据库放在应用数据目录下的 `tunneldesk.sqlite3`。测试通过显式注入临时目录隔离。SQL 全部使用绑定参数。

### `001_initial.sql`

| 表 | 主要字段 | 约束 |
| --- | --- | --- |
| `servers` | id、revision、name、host、ssh_port、username、auth_method、key_path、proxy_host、proxy_port、proxy_protocol、remote_port、auto_reconnect、credential_ref、created_at、updated_at | id 主键，端口范围、认证方式及 key_path 组合 CHECK，credential_ref 非空时唯一 |
| `settings` | singleton_id、revision、close_to_tray、default_proxy_host/port/protocol、diagnostic_url | singleton_id=1 |
| `credential_cleanup_jobs` | credential_ref、state、operation_id、attempt_count、last_error_code、created_at | 引用主键，state 为 Staged 或 Ready |
| `schema_migrations` | version、applied_at | version 唯一 |

主机公钥信任表在 P2 与 HostKeyService 一起迁移，避免 P1 暴露无人使用的主机信任接口。数据库运行态、明文秘密和传输日志均不入这些表。

SQLite 初始采用单连接、DELETE journal、foreign_keys=ON、busy_timeout=3000ms、synchronous=FULL。P1 操作量较小，暂不引入 WAL 清理复杂度。升级备份使用 SQLite backup API，确保后续即使改成 WAL 也能得到一致副本。

## 5. 逐文件函数设计

### 5.1 `models.rs`

| 函数 | 输入与输出 | 实现步骤 |
| --- | --- | --- |
| `ServerDraft::validate(self)` | Draft → ValidatedServerDraft | 校验字段，规范化 host 和 name，返回新值 |
| `validate_port(value, kind)` | u32 → u16 | 先判断范围，再做类型转换，避免截断 |
| `normalize_host(value)` | str → String | 优先 parse IP，再验证 DNS 标签长度与字符规则 |
| `ProxyConfig::validate(self)` | Config → Config | 接受 loopback IP 或 localhost，校验端口、协议 |
| `AppSettings::defaults()` | 无 → Settings | 生成固定默认值，不访问环境变量 |
| `AppSettings::validate(self)` | Settings → Settings | 校验默认代理与 HTTPS URL |
| `ServerRecord::to_view()` | Record → View | 显式映射允许输出的字段，hasSavedCredential 来自引用存在性 |
| `identity_changed(old,new)` | 两个配置 → bool | 比较认证相关身份字段，驱动 Keep 的决策检查 |

`hasSavedCredential` 只说明配置有凭据引用，实际读取可能返回 Missing。查询列表不逐项访问系统凭据库。

### 5.2 `error.rs`

定义 `AppError`、`ErrorCode`、`PublicError` 和 `AppResult<T>`。

- `invalid_field(field,reason)` 创建有限字段名和固定原因码。
- `from_storage(error)` 区分 Busy、Migration、Conflict、Corrupt、Closed，不把 SQL 或行数据拼进公共文案。
- `from_credential(error)` 区分 Missing、Unavailable、AccessDenied、Other。Missing 在 delete 中转换为幂等成功，在 get 中保持为缺少凭据。
- `to_public()` 返回 code、message、field?、retryable，只输出白名单内容。

错误码至少包含 Validation、NotFound、RevisionConflict、CredentialDecisionRequired、CredentialMissing、CredentialUnavailable、CleanupPending、DatabaseBusy、DatabaseCorrupt、SchemaTooNew、AppClosing、DataDirectoryInUse、OperationPending、PlatformUnsupported。

业务提交成功、旧凭据删除失败时，返回成功结果附 cleanupPending，而不是把已经保存的配置描述成保存失败。

### 5.3 `storage.rs`

`Storage` 由一个专用线程拥有 SQLite Connection，外层提供异步请求方法。有界队列初值 64，每个请求通过 oneshot 返回结果。worker 不执行凭据库调用。

| 函数 | 伪代码思路 |
| --- | --- |
| `Storage::open(path)` | 创建线程和队列，线程打开连接并迁移，通过 ready 通道通知初始化结果 |
| `configure(conn)` | 设置 PRAGMA，验证实际结果，配置错误终止启动 |
| `migrate(conn,path)` | 读 schema 版本，拒绝更高版本，升级前 backup，事务执行待执行 migration，再提交版本 |
| `list_servers()` | SELECT 按创建时间和 ID 稳定排序，映射 Record |
| `get_server(id)` | 绑定 ID 查询，零行返回 NotFound |
| `save_server_tx(input,new_ref)` | 事务内校验 expectedRevision、写配置、处理新旧引用清理标记，一次提交 |
| `delete_server_tx(id,expected_revision)` | 校验版本，登记旧引用 Ready，再删除配置，返回删除结果 |
| `load_settings()` | 读取单例，初次迁移已插入默认记录 |
| `save_settings(value,expected_revision)` | UPDATE WHERE revision=expected，受影响行数不为 1 时返回冲突 |
| `stage_credential(ref,operation_id)` | 写 Staged 记录，成功后才允许系统凭据写入 |
| `mark_cleanup_ready(ref)` | 系统写入或配置提交失败后，把 Staged 变 Ready |
| `list_ready_cleanup(limit)` | 有界读取 Ready，最多 20 条一批 |
| `is_credential_referenced(ref)` | 检查 servers 引用，作为删除前的最终保护 |
| `record_cleanup_failure(ref,code)` | 更新有限错误码与尝试次数，保留任务 |
| `complete_cleanup(ref)` | 仅移除对应清理条目，重复调用成功 |
| `recover_staged_jobs()` | 启动持有目录独占锁后，把未被配置引用的 Staged 转 Ready，已引用条目清除异常标记 |
| `close()` | 序列化关闭队列入口，送入 Shutdown 屏障，处理之前已接受请求，关闭连接并 join |

revision 在 SQL 事务内二次校验，不能只在读取旧记录后依赖内存判断。应用生成新服务器 ID，新增碰撞时返回错误。删除时客户端携带 revision，可防止误删刚被另一操作更新的记录。

`save_server_tx` 在同一事务里完成新引用成为正式引用、删除该引用的 Staged 记录、旧引用成为 Ready。事务失败后原配置仍有效。

### 5.4 `credentials.rs`

`CredentialStore` 是同步 trait，包含 `put(ref, secret)`、`get(ref)`、`delete(ref)`。系统实现由一个专用 credential worker 独占，所有系统调用通过该线程串行执行，避免操作系统库在不同线程间的可见性问题。

- `WindowsCredentialStore::new()` 创建显式 Windows native store，使用 `Entry::new_in_store`，避免修改进程全局默认 store。
- `entry(ref)` 校验内部生成 UUID，组合固定应用 service 和 ref，用户不能传任意凭据库目标。
- `put(ref,secret)` 创建或写入条目，返回类型化错误。
- `get(ref)` 返回 SecretString，不返回给列表、日志或公共配置 DTO。
- `delete(ref)` 删除条目，NoEntry 视为成功。
- `CredentialWorker::start(store)` 建立有界队列和线程。
- `CredentialWorker::put/get/delete` 将请求投递给 worker 并等待结果，移动秘密所有权，避免不必要复制。
- `CredentialWorker::close()` 等待已接收请求完成，清理内存后 join。

暂时不可用的系统凭据库允许配置查询及无凭据保存，但 Replace 和读取保存凭据会返回明确错误。系统库内部副本与 Windows 存储的擦除保证由系统负责，SecretString 只管理本程序拥有的缓冲区。

### 5.5 `server_service.rs`

P1 采用一个全局 mutation gate 串行执行低频配置写入和清理操作，查询仍可并发。这个选择简化跨存储事务。未来存在性能证据时再拆分成每服务器锁。

客户端请求一旦被服务接受，后端把操作放入受管任务，即使调用者丢弃等待 future，也继续把事务完成或转为可恢复状态。禁止用取消 future 的方式中断系统秘密写入。

| 函数 | 伪代码思路 |
| --- | --- |
| `ServerService::new(storage,credentials)` | 创建 mutation gate、关闭标志、操作任务集合 |
| `list()` / `get(id)` | 查询 Record，返回安全 View |
| `save(input)` | 校验输入，登记受管操作，gate 内检查版本和身份，执行 Keep/Replace/Forget，返回 MutationResult |
| `save_inner(validated)` | 根据旧状态决定新引用，串联第 6 节状态流程 |
| `delete(id,revision)` | gate 内验证，事务删除并排队清理，尝试清理，返回已删除及 cleanupPending |
| `forget_credentials(id,revision)` | 事务把引用设空、递增 revision、旧引用排队清理，返回更新后的 View |
| `get_settings()` / `save_settings(input)` | 从 Storage 查询或在 gate 内校验并保存 |
| `load_saved_secret(id)` | 仅 Rust 内部可调用，读取配置引用后取秘密，返回 SecretString 或 CredentialMissing |
| `recover_pending_cleanup()` | gate 内执行 Staged 恢复，随后处理 Ready，一批最多 20 个 |
| `drain_cleanup(limit)` | 逐个确认当前无引用，再 delete；成功删清理任务，失败记错误 |
| `shutdown()` | 关闭新写入口，等待已接受受管操作，停止主动清理调度，通知 AppState 可关闭 worker |

P1 中服务自身不创建 SSH 会话。P2 加入连接管理后，save/delete/forget 的同一协调边界必须检查活动连接并等待断开，才能进入 P1 的持久化事务。此时 P0 探针仍是独立程序，P1 不用伪造“所有服务器都已断开”的运行状态。

### 5.6 `app_state.rs` 与 `lib.rs`

- `AppPaths::resolve_default()` 使用平台应用数据目录，统一应用标识 `TunnelDesk`，返回 databasePath 和 lockPath。
- `AppPaths::from_directory(path)` 用于测试和开发者探针，要求显式路径，校验创建目录后的实际路径。
- `DataDirectoryLock::acquire(path)` 打开固定 lock 文件并获取操作系统排他文件锁，锁失败返回 DataDirectoryInUse。依靠文件锁状态判断，不靠 lock 文件是否存在。崩溃后操作系统会释放锁。
- `AppState::initialize(paths)` 获取目录锁，启动 Storage，再启动 credential worker，创建服务并恢复清理任务。数据库失败终止启动，凭据库失败记录降级可用性。
- `ensure_running()` 检查正在关闭标志，防止新请求进入。
- `shutdown()` 关闭服务入口，等待受管修改，关闭凭据 worker，关闭 SQLite worker，最后释放目录锁。
- `lib.rs` 导出 models/error/storage/credentials/server_service/app_state 和原 ssh 模块。

初始化中途失败应按创建顺序逆序回收资源。系统凭据调用属于阻塞调用，第一版不宣称可强制取消其内部执行。正常关闭等待完成，外层 UI 可在超过软期限时显示“仍在清理”；超时不启动新的清理任务与未完成操作竞态。

## 6. 保存、删除与恢复的准确顺序

### 6.1 新增或替换保存凭据

```text
取得 mutation gate
校验记录版本和 CredentialUpdate
生成全新的 credential_ref 和 operation_id
事务写入 Staged 清理记录
向系统凭据库写入秘密
  失败 → 把 Staged 转 Ready → 尝试删除可能存在的半成品 → 返回写入失败
事务提交服务器配置
  新 credential_ref 成为配置引用
  删除新引用的 Staged 记录
  旧引用登记 Ready
  事务失败 → 新引用转 Ready → 原配置继续有效 → 返回提交失败
清理 Ready 中的旧引用
返回已提交配置及 cleanupPending
释放 mutation gate
```

清理 worker 与保存操作共享 gate，运行中不删除 Staged。新秘密刚写完而配置尚未提交时，后台清理不能抢先删掉该秘密。

### 6.2 崩溃恢复表

| 中断位置 | 重启时的状态 | 恢复动作 |
| --- | --- | --- |
| 写 Staged 之前 | 配置未改变 | 无需恢复 |
| Staged 已写，系统秘密尚未写 | 未引用的 Staged | 转 Ready，delete 的 NoEntry 视为成功 |
| 系统秘密已写，配置未提交 | 未引用的 Staged | 删除孤立秘密 |
| 配置事务失败 | 旧配置有效，新引用 Staged/Ready | 回收新引用 |
| 配置已提交，旧秘密未删 | 新配置有效，旧引用 Ready | 重试删除旧秘密 |
| 系统秘密已删，清理记录未删 | Ready 仍在 | 再 delete 得 NoEntry，删除清理记录 |

每次处理 Ready 前都检查其是否仍被配置引用。发现引用时停止删除并报告数据异常，防止恢复流程破坏有效配置。

### 6.3 删除与忘记

```text
读取旧配置并校验 expectedRevision
事务更新配置
  删除服务器，或将 credential_ref 置空
  同时把旧引用登记 Ready
提交后尝试删除系统凭据
  成功 → 删除 Ready
  失败 → 返回操作已提交、清理待完成
```

P1 采用三个明确的清理触发点，即启动恢复、写操作后清理、探针显式重试。凭据库持续不可用时保留任务，下次触发继续处理，避免空转重试。

## 7. 验收入口和测试函数

### 7.1 `examples/data_probe.rs`

- `main()` 解析 `--data-dir`、`--windows-credentials`、`--cleanup-only`，运行测试后输出每项结果和失败退出码。
- `run_storage_probe(dir)` 创建带随机名称的测试服务器，读回、修改、验证 revision 冲突，关闭 AppState 再打开，检查数据持久化。
- `run_credential_probe(state)` 使用随机测试秘密，执行保存、读回校验、替换、Forget 和 Delete。只输出是否匹配，不输出秘密或密钥内容。
- `run_recovery_probe(dir)` 在测试存储中制造 Staged/Ready 场景，重开服务，检查清理结果。
- `cleanup_fixture(state,ids)` 仅删除本次创建的服务器及对应条目，最后验证无遗留。出错保留清理所需引用并输出清理入口。

探针必须显式传入专用测试目录，防止误操作未来正式应用数据库。Windows 集成测试使用独立 service namespace `TunnelDesk.P1.Test`。普通运行使用 `TunnelDesk`。临时目录由代码掌握所有权后清理。

### 7.2 测试文件

| 文件 | 函数 | 验证重点 |
| --- | --- | --- |
| `storage_tests.rs` | `migration_is_repeatable` | 重开不会重复建表或重置数据 |
| 同上 | `newer_schema_is_rejected` | 更高版本数据库不被修改 |
| 同上 | `revision_conflict_preserves_record` | 陈旧 revision 不覆盖新数据 |
| 同上 | `config_survives_reopen` | 真实关闭连接再重开仍正确 |
| 同上 | `delete_and_cleanup_job_are_atomic` | 注入事务失败不出现只删配置未登记清理 |
| `credential_tests.rs` | `no_entry_is_distinct_from_unavailable` | 删除幂等与权限错误区分 |
| 同上 | `secret_debug_is_redacted` | Debug 和 PublicError 均无秘密 |
| 同上 | `windows_roundtrip` | opt-in 下使用真实 Windows store 验证 |
| `server_service_tests.rs` | `replacement_keeps_old_secret_on_commit_failure` | 失败后旧引用有效，新秘密可回收 |
| 同上 | `cleanup_does_not_delete_staged_secret` | 阻塞系统写入时触发清理，不破坏进行中保存 |
| 同上 | `cleanup_rechecks_live_references` | 异常 Ready 引用有效配置时停止删除 |
| 同上 | `restart_recovers_every_failure_boundary` | 覆盖第 6 节中断位置 |
| 同上 | `concurrent_updates_have_one_winner` | 同 revision 竞争只有一次提交成功 |
| 同上 | `dropped_caller_does_not_interrupt_commit` | 调用方取消等待后，后台仍完成或登记恢复 |
| 同上 | `identity_change_requires_credential_decision` | host/user/auth/key 改变时 Keep 不复用旧秘密 |
| 同上 | `persisted_files_have_no_secret` | 扫描测试 DB、journal 及序列化结果，找不到固定测试秘密 |
| `lifecycle_tests.rs` | `second_process_cannot_open_data_directory` | 子进程真实竞争文件锁 |
| 同上 | `shutdown_drains_accepted_work` | 关闭后无法提交新写入，已有写入完成 |
| 同上 | `partial_initialization_releases_lock` | 初始化失败后可重新打开 |

`tests/support/mod.rs` 提供 `TestContext::new()`、`FaultingCredentialStore::fail_next(operation)`、`pause_put()`、`resume_put()`、`assert_no_secret_bytes()` 和 `assert_no_pending_cleanup()`。故障通过 barrier/channel 注入，不靠不稳定的 sleep。

数据库事务故障通过测试数据库约束或可控事务提交前钩子触发。测试钩子局限测试构建，生产 API 不暴露任意 SQL 或任意故障命令。

## 8. 实施任务与提交建议

| 顺序 | 任务 | 文件范围 | 完成证据 |
| --- | --- | --- | --- |
| P1-1 | 建立模型、错误与依赖 | Cargo、models、error、lib、gitignore | 全部 targets 可编译，模型边界校验通过 |
| P1-2 | 数据库线程与迁移 | storage、migration、storage_tests | CRUD、版本冲突、重开和迁移测试通过 |
| P1-3 | 系统凭据适配 | credentials、credential_tests | mock 错误测试和 Windows 实测通过 |
| P1-4 | 跨存储协调 | server_service、server_service_tests | 替换、删除、取消等待和恢复测试通过 |
| P1-5 | 初始化、关闭和验收入口 | app_state、data_probe、lifecycle_tests | 重启、目录锁、关闭、故障恢复完整验收 |

每项完成后形成可审查变更，Git 提交遵循当次用户授权。建议后续实现分支使用 `codex/v0.1-p1`。本文编写期间分支仍是 `codex/v0.1-p0`。

实现阶段先执行 fmt、test --all-targets、examples build。涉及凭据存储时再运行真实 Windows probe。P1 不改变 SSH 传输时不反复访问服务器；若依赖升级或接入代码改变 SSH 行为，则复跑指定服务器上的临时隧道和释放检查。

## 9. 需要保持明确的工程边界

- Windows GNU 工具链已用于 P0，Tauri Windows 桌面打包的 MSVC 环境仍待配置。P1 数据层验证沿用可用环境，桌面构建前单独验收 MSVC。
- 选择 SQLite bundled 后需要检查 native 编译与锁文件差异，不能为解决依赖冲突无说明地升级 russh。
- 数据目录独占锁解决多进程恢复竞争，mutation gate 解决同进程写入和清理竞争，revision 解决陈旧编辑覆盖。三个机制分别针对不同问题。
- 系统凭据库和 SQLite 没有共同事务，恢复记录必须先于秘密创建。配置提交后清理旧秘密可以延期，但需要向调用方报告。
- 本阶段的默认值应通过模型和 migration 的一致性测试维护，后续前端从后端读取默认值。
- P0 密码/RSA/加密私钥验证补齐前，第一版发布说明只列实际验收过的认证组合。

实施记录暂为空，P1 函数和测试均为本计划提出的待开发内容。
