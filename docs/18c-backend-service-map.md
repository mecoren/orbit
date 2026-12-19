# 18c 后端服务映射手册（Tauri 2 壳 → 纯 Rust GPUI 直连）

> 面向「迁移到 GPUI + GPUI Kit」的后端资料：把 `orbit-core` 的业务能力、`apps/desktop-tauri/src-tauri` 的壳层编排、运行期状态、事件与持久化，逐项映射成 GPUI 服务层可直接消费的清单。本手册只做资料与设计建议，**不含代码改动**。
>
> 证据口径：所有 `文件:行号` 相对仓库根 `C:\Develop\project\00_AI\orbit`，行号按当前 HEAD 实测；命令注册清单以 `apps/desktop-tauri/src-tauri/src/lib.rs:479-718` 的 `invoke_handler` 为唯一真相源。类型名默认是 `orbit_core` 侧 `Serialize` 结构体（`Vec<T>` 简写为 `[T]`、`Option<T>` 简写为 `Opt<T>`）。

## 0. 结论速览

| 指标 | 实测值 | 证据 |
| --- | --- | --- |
| 注册的 Tauri 命令 | **186**（任务卡写的「约 139」是旧数，见 §10 未确认点 1） | `lib.rs:479-718` |
| 命令源文件 | 46 个 `.rs` | `apps/desktop-tauri/src-tauri/src/commands/` |
| 前端 IPC 封装 | 185 个 export，`invoke("...")` 字符串去重 181 | `apps/desktop-tauri/src/lib/tauri.ts`（2033 行） |
| 注册但无前端封装的命令 | 5：`ping`、`crypto_sha256`、`crypto_random_hex`、`csv_import_execute`、`attachments_gc` | 命令清单与 tauri.ts 交叉比对 |
| 同名 invoke 多封装 | `sync_crypto_status`×2、`holidays_list`×3、`day_plan_preview`×2 | `tauri.ts:808/830`、`:1376-1382`、`:1553-1594` |
| core api 模块 | **29** | `crates/orbit-core/src/api/*_api.rs` |
| core 公开函数 | **222** | 同左（`pub (async) fn`） |
| 运行期全局状态 | 2 个 Tauri managed state + 1 个全局加密存储注册表 + 9 组进程静态量 | 见 §2 |
| 桥接事件名 | 15 个（数据/同步/提醒/托盘/生命周期） | 见 §4 |
| 持久化面 | 1 个 SQLite/SQLCipher 库 + 6 个数据目录文件 + `cfg_kv` 本机配置 + 21 个 localStorage 键 | 见 §8 |

三条直连判定规则（§5/§6 逐条使用）：

- **R1 薄转发**：命令体只有 `core_api::fn(&pool, args).await.map_err(...)`，GPUI 服务层直接调 core，命令层整体删除（约 144 条）。
- **R2 壳层编排**：命令里还有钥匙串/密钥暂存/文件/事件/引擎单例/窗口动作，需上收为 `OrbitService` 方法（32 条）。
- **R3 平台替身**：Mica、托盘、窗口重建、日志插件、更新器、自启、单实例等，GPUI 侧换等价 crate 或直接删除（约 10 条：探针/加密工具/Mica/日志/窗口/启动）。

## 1. 现状分层与迁移处置

| 层 | 目录/文件 | 职责 | GPUI 迁移处置 |
| --- | --- | --- | --- |
| 业务核心 | `crates/orbit-core/src/api/*.rs`（29 模块 / 222 函数） | CRUD、重复规则、统计、同步/备份、导入导出、附件 | **原样复用**；服务层持有 `SqlitePool` 直接调 |
| 事件总线 | `crates/orbit-core/src/eventbus/`（`EVENT_BUS`） | 写路径统一广播 db-change | 事件泵改 broadcast 订阅 → 通知 GPUI entity |
| 桌面命令层 | `src-tauri/src/commands/*.rs`（46 个文件） | 薄转发 + 平台编排 | 薄转发删；编排（R2）上收 `OrbitService` |
| Tauri 宿主 | `src-tauri/src/lib.rs:322-478`（setup） | 插件/窗口/托盘/调度器启动 | 换 GPUI `Application`/`GPUI Kit`；调度器逻辑整段平移 |
| 前端 IPC | `apps/desktop-tauri/src/lib/tauri.ts`（2033 行） | 唯一 invoke 出口 + DTO 类型 | 整体删除；类型直接换 core 类型 |
| 前端缓存 | `lib/events.ts:45-147` + `lib/db-invalidation.ts:17-64` | db-change → React Query 失效 | 换 GPUI 实体字段更新/重拉策略（§9.4） |

关键观察：**壳层业务含量极低**。186 条命令里约 143 条是「一行转发」，真正的壳层知识只有四类：① DB 生命周期与密钥暂存；② 钥匙串（CEK/同步密码）；③ 事件泵与进度发送器；④ 平台窗口/托盘/通知。GPUI 迁移的实质是把 ①②③ 抽成一个常驻 service，④ 换成非 WebView 的等价实现。

## 2. 状态表：AppState / ManagedState / 进程静态量

`AppState` 本身极简——只有一个连接池：

| 名称 | 定义 | 内容 | 创建时机 | 证据 |
| --- | --- | --- | --- | --- |
| `AppState` | `pub struct AppState { pub pool: SqlitePool }` | 唯一业务状态：SQLite/SQLCipher 连接池 | `db_init_plaintext` / `db_init_encrypted` 成功后 `app.manage(...)` | `lib.rs:34-43`；`db_cmd.rs:43,79` |
| `SyncRuntime` | `Default` 构造，内含两个 `OnceLock` | `OnceLock<SyncCryptoService>` + `OnceLock<SyncEngine>`，懒初始化单例（引擎持同步进度发送器/取消令牌） | `setup` 阶段 manage，早于 DB | `lib.rs:437`；`sync_runtime.rs:51-55,63,75` |
| `PendingDbKey` | `pub struct PendingDbKey(Mutex<Option<String>>)` | 加密库 DB Key **hex 字符串**进程内暂存；主密码解锁/初始化时 `put`，开库时 `take`，密钥材料不经过 UI 层 | `setup` 阶段 manage | `lib.rs:440`；`crypto_cmd.rs:21-25`；`db_cmd.rs:57-75` |
| `EncryptedConfigStorage`（全局单例） | `config_enc::registry::GLOBAL_STORAGE: OnceLock<...>` | 同步配置/备份偏好加密读写；CEK 由系统钥匙串保管 | `setup` 中 `register_global_encrypted_storage` 注册 | `config_enc/registry.rs:14-30`；`sync_runtime.rs:182-194` |
| `EVENT_BUS` | core 内 `broadcast` 单播总线 | 所有写路径 emit `{table, op}`；壳层泵成 Tauri 事件 | 进程常量 | `db_cmd.rs:114-135` |
| 逻辑时钟 | `db/clock.rs` 的 `AtomicI64` + `cfg_kv` | 同步合并用的单调时钟，跨重启持久化 | 建池后 `load` | `db/clock.rs:24-40,109-130` |
| 调度器静态量 | 5 个调度器文件各自的 `AtomicBool` started + 退避/去重集合 | 同步退避（`NEXT_ATTEMPT_MS`/`CONSECUTIVE_FAILURES`）、提醒去重 `BTreeSet<(id, remind_at)>`、备份 `RUNNING` 等 | 进程级，线程常驻 | `sync_scheduler.rs:36-52`；`notification_scheduler.rs:66-80`；`backup_scheduler.rs` 同类 |
| 窗口/托盘静态量 | `window_recycler.rs` | `RECYCLE_SCHEDULED`、`PENDING_QUICK_ADD`、`QUITTING`、`HIDDEN_BY_USER_CLOSE` | 进程级 | `window_recycler.rs`（模块文档 + 函数） |
| 钥匙串条目 | 系统凭据库（非内存） | service=`orbit.sync-crypto`：account `config-cek`（32B CEK，首次自动生成）、`sync-password`（同步密码缓存，支持启动静默恢复） | 首次使用时 | `sync_runtime.rs:35-43,198-250` |

补一句边界：**当前任务/选中态/界面通知不属于 Rust 侧状态**（React Query + zustand + localStorage 承担，GPUI 需自建 entity 状态）；更新器也没有进程状态——前端按需 `import("@tauri-apps/plugin-updater")` 手动 `check()`（`updater-section.tsx:52`），不常驻监听。

### 2.1 数据库打开时序（前端启动流程，GPUI 需原样保留状态机）

`db_cmd.rs:1-11` 明确的三步协议：

1. `master_auth_has()` → 是否设置过主密码（`crypto_cmd.rs:82`）。
2. 分支 A（未设置）：`db_init_plaintext()` → 解析数据目录 → `db::lifecycle::db_path` → `init_pool_unencrypted` → `migrate` → `app.manage(AppState)` → `start_event_forwarding`（`db_cmd.rs:27-45`）。
3. 分支 B（已设置）：`master_auth_unlock(pw)` 解出 DB Key 存入 `PendingDbKey`（`crypto_cmd.rs:119-141`）→ `db_init_encrypted(pending.take())` → `init_pool(&path, Some(pragma_key))` → `manage` → 事件泵（`db_cmd.rs:57-80`）。
4. 所有依赖 `State<AppState>` 的命令在 DB 就绪前会失败；调度器统一用 `app.try_state::<AppState>()` 判就绪并静默跳过（`notification_scheduler.rs` tick、`sync_scheduler.rs` tick 等）。

GPUI 侧应把它建成显式的 `DbState` 枚举（`Uninitialized | Plaintext | KeyPending | Ready`）放进 service，而不是沿用「注册/未注册」的隐式判据；`db_migrate_to_*` 会 `close + unmanage` 再重开（`db_cmd.rs:81-82` 注释），状态机必须允许 `Ready → Uninitialized`。

### 2.2 setup 阶段初始化顺序（`lib.rs:322-478`）

1. 运行时注册日志插件（stdout + LogDir，4MB×5 轮转）——失败只丢日志，不否决启动：`lib.rs:336-357`。
2. 托盘 `setup_tray`：`lib.rs:363`。
3. `--hidden` 自启：降 WebView2 档位 + 排程超时回收：`lib.rs:372-375`。
4. 8s 冷启动 `show` 兜底线程：`lib.rs:389-406`。
5. Windows Mica（DWM）：`lib.rs:412-414`；Windows AUMID 注册 + 清计划通知（后台线程）：`lib.rs:423-429`。
6. 提醒轮询守护 20s：`lib.rs:431-432`。
7. `manage(SyncRuntime)` + `manage(PendingDbKey)` + 注册加密配置存储：`lib.rs:437-444`。
8. 同步守护 60s + 改后立即同步 watcher：`lib.rs:447-449`。
9. 节假日守护 60s + 范围补写进度泵：`lib.rs:451-454`。
10. 回收站 TTL 守护 60s：`lib.rs:456`。
11. DB 空闲维护（延迟 15s）：`lib.rs:461`。
12. 每日摘要守护 60s：`lib.rs:464`。
13. 定时备份守护 60s（desktop only）：`lib.rs:470`。
14. `single_instance_guard::mark_ready()` + 主线程无响应留痕：`lib.rs:474-475`。

关闭路径（GPUI 需重新设计，因为无 WebView 可驻留）：
- 主窗 `CloseRequested`：托盘不可用 → `mark_quitting` 真退出；否则 emit `tray-close-hint` → `mark_user_close` → `hide()` → WebView2 降档 → `schedule_recycle_on_hide` → `prevent_close`（`lib.rs:297-321`）。
- `RunEvent::ExitRequested` 未 `mark_quitting` 一律 `prevent_exit`，保证守护进程存活（`lib.rs:733-739`）。
- 真退出走托盘 `quit_app`：先 emit `sync-exit-start`，最多阻塞 15s 做退出同步，再 emit `sync-exit-done`（`tray.rs:75-90`，常量 `EXIT_SYNC_TIMEOUT_SECS` 见 `tray.rs:49`）。

## 3. 命令层与前端封装的对应关系

- 注册清单是**唯一真相源**：`lib.rs:479-718`。命令与文件一一对应（`模块::函数`），文件内 `#[tauri::command]` 签名决定参数与返回。
- 前端封装名可能不同：如命令 `todo_tasks_page` ↔ 封装 `todoTasksPage`；命令 `sync_crypto_status` 被 `syncCryptoStatus` 与 `syncErrorTag` 两个封装共用；`holidays_list` 被三个封装共用（按年份/范围/单日语义在 TS 侧拆开）。
- `tauri.ts` 的封装几乎全是 `invoke` + 类型断言；GPUI 迁移后这层直接消失，调用点改成 service 方法（参数/返回类型不变，因为 core 结构体已 `Serialize` 且壳层命令返回的就是它们）。
- 交叉校验价值：186 条命令里只有 5 条无前端封装（§0），说明前端覆盖完整；反过来 185 个封装里有 4 个是别名/组合，不是遗漏。

## 4. 事件表：db-change / 同步 / 提醒 / 托盘 / 生命周期

壳层向 UI 只发事件、不传整行数据（A3 起 `db-change` 只带表名），所以 GPUI 的失效策略应沿用「事件 → 重拉」，不要试图在事件里取增量行。

| # | 事件名 | emit 点（文件:行） | payload | 触发时机 | 现前端消费 | GPUI 落点 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `db-change` | `db_cmd.rs:125`（普通）、`:129`（lagged 哨兵） | `{table, op?, kind?}`；`table:"*"` 表示事件落后/全量恢复，`kind:"lagged"` 仅诊断 | 任意写路径 `EVENT_BUS` 广播 | `events.ts:45-101`：150ms 尾随合并，`db-invalidation.ts:17-64` 按 table 精确失效，未知表/`*` 全量 | service 订阅 `EVENT_BUS` → 合并后 `cx.update_entity`；保留「未知表回退全量」语义 |
| 2 | `sync-finished` | `cloud_sync_cmd.rs:76,157,241` | `SyncFinishedEvent{pushed_modules,pulled_modules,downloaded_attachments?,duration_ms,skipped,changed_tables?}`（`events.ts:33-43`） | 任何同步结束（手动/自动/初启同步） | `events.ts:113-147`：按 `changed_tables` 失效；无附件表时单独判 `downloaded_attachments` | service 同步结束回调；`changed_tables` 可直接复用 |
| 3 | `sync-progress` | `sync_runtime.rs:103-115`（`TauriProgressSender`） | tagged `SyncProgress`（serde 内部标签） | 同步分片/上传下载进度 | 设置页同步卡、状态按钮 | service 内部进度通道 → entity 字段 |
| 4 | `sync-config-changed` | `sync_cmd.rs:228`；`cloud_sync_cmd.rs:283` | `()` | 保存同步配置、断开云同步 | 设置页重拉配置 | entity 刷新 |
| 5 | `sync-key-mismatch` | `sync_scheduler.rs:150,256` | `()` | 自动同步发现同步密码与云端不匹配 | `sync-status-button.tsx:122` 导航到恢复页 | service 状态位（GPUI 直接切恢复视图） |
| 6 | `todo_reminder:due` | `notification_scheduler.rs:216` | `ReminderDueEvent{id,task_id,title,remind_at,…}` | 20s 轮询命中到期提醒（同时发系统通知） | `use-todo-reminder-listener.tsx:113` 常驻 toast + 推迟按钮 | service → 视图通知条；系统通知换 `notify-rust` |
| 7 | `todo_reminder:open` | `notification_scheduler.rs:345` | `{task_id,title}`（延迟 2s 发，等窗口唤起） | 点击系统通知正文 | `use-todo-reminder-listener.tsx:174` 打开任务详情抽屉 | 直接路由到任务详情 |
| 8 | `todo_reminder:completed` | `notification_scheduler.rs:388` | `{reminder_id,task_id,title}` | 系统通知「完成」按钮（持续提醒专属） | 关对应 toast + 失效详情 | 同 |
| 9 | `todo_reminder:snoozed` | `notification_scheduler.rs:454` | `{reminder_id,task_id,remind_at,title}` | 系统通知/前端口 toast 推迟 | 关 toast + 失效详情缓存 | 同 |
| 10 | `holiday-progress` | `holiday_scheduler.rs:76`（进度泵，`subscribe_holiday_progress`） | 节假日进度（phase tagged；`tauri.ts:1355`） | 按年/范围补写节假日 | `use-holiday-progress.ts:23` | service 进度通道 |
| 11 | `auto-backup-finished` | `backup_scheduler.rs:145`（成功）、`:164`（失败） | `json!{ok,local_path,local_error,cloud_uploaded,cloud_error,error}` | 定时备份结束 | `sync-section.tsx:1350,1738` 刷新备份列表/提示 | service 回调（不弹窗，设置页自读） |
| 12 | `tray-quick-add` | `tray.rs:21`（常量）、`:253`（emit） | `TrayQuickAddPayload{}` | 托盘菜单「快速新建任务」 | `app-shell.tsx:93` bump 快速输入意图 | GPUI 托盘菜单 → 聚焦快速添加 |
| 13 | `tray-close-hint` | `lib.rs:313` | `()` | 首次关窗驻留（localStorage 记忆只提示一次） | `app-shell.tsx:101` | GPUI 无驻留窗口概念，可删或改「最小化到托盘」一次性提示 |
| 14 | `sync-exit-start` / `sync-exit-done` | `tray.rs:79` / `:84`（常量 `tray.rs:20-24`，`use-exit-sync.ts:19-20`） | `()` / `()` | 托盘「退出」前同步（最长 15s） | `App.tsx:72` 退出遮罩 | GPUI 退出流程等价：先同步再退出，或直接删（若 GPUI 不做退出同步） |

补充：更新链路**不走进程事件**——前端手动 `import("@tauri-apps/plugin-updater")` 后调 `check()`（`components/settings/updater-section.tsx:52`），不 `listen` 任何事件；GPUI 需以 `self_update`/updater crate 重写这段，无事件契约要复刻。系统通知历史（`notification_log_*`）是 DB 读，不是事件。

补充：`db-change` 的前端实现还带「写后先 patch 缓存提前 paint」的优化（`lib/query-patch.ts`，只改已存在行字段）；GPUI 若采用「entity 重拉」可先不做这层，事件链仍是真值收敛者。

## 5. 命令总表（186 条，按 invoke_handler 注册顺序）

列说明：
- **命令**：`#[tauri::command]` 函数名，即前端 `invoke("...")` 字符串。
- **前端封装**：`apps/desktop-tauri/src/lib/tauri.ts` 的 export 名与行号；`—` 表示前端无封装（仅 5 条，见 §0）。
- **参数 → 返回**：省略 `State<AppState>`/`AppHandle` 等宿主注入参数；`()` 表示无返回值。
- **core 直连**：命令体实际调用到的 `orbit-core::api` 函数；`—` 表示不调 core（纯壳层编排，逐组说明见 §6）。
- **定义**：命令原文件与 `#[tauri::command]` 行号。
- **GPUI 判定**：`R1 直调` = 服务层直接调 core，可删命令层；`R2 服务化` = 需上收为 `OrbitService` 方法（编排见 §6）；`R3 替换` = GPUI 侧换等价实现或删除。服务层方法名建议与命令同名（去掉 `todo_` 前缀可选），故不再单列。

按业务域分组（命令编号即注册顺序，细粒度边界见表后附注）：

| 业务域 | 命令编号 | 条数 |
| --- | --- | --- |
| 探针 / 认证 / 通用加密 / DB 生命周期 / Mica | 1–16、81–83 | 19 |
| 项目（含归档与项目回顾） | 17–27 | 11 |
| 任务 / 子任务 | 28–41 | 14 |
| 标签 / 任务-标签 / 评论 / 关联 / 提醒 / 计数 | 42–63 | 22 |
| 元数据 / 复杂查询 / 列表投影聚合 | 64–80 | 17 |
| 同步加密 / 同步配置 | 84–97 | 14 |
| 节假日 | 98–105 | 8 |
| 云同步执行 / 历史 / 状态 / 冲突副本 | 106–120 | 15 |
| 全量备份 / 明文导出 / ICS 导出 | 121–131 | 11 |
| 通知历史 / CSV 导入 / 备份偏好 | 132–143 | 12 |
| 回收站 / 每日摘要 / 统计 / 排程 / 筛选器 / 模板 | 144–166 | 23 |
| 附件与云端清理 | 167–178 | 12 |
| 运维 / 诊断 / 日志 / 测试数据 / 窗口 / 启动 | 179–186 | 8 |

分组边界（注册顺序）：1 探针；2–7 主密码；8–9 通用加密；10–16 DB 生命周期；17–23 项目；24–27 项目回顾；28–36 任务；37–41 子任务；42–46 标签；47–50 任务-标签；51–54 评论；55–58 任务关联；59–62 提醒；63 计数；64 更新日志；65 开源清单；66–74 复杂查询；75–80 列表投影聚合；81–83 Mica；84–94 同步加密；95–97 同步配置；98–105 节假日；106–108 云同步执行；109–110 取消/强制同步；111–115 同步历史/状态/rekey/断开；116–120 冲突副本；121–128 全量备份；129–130 明文导出；131 ICS 导出；132–134 通知历史；135–141 CSV 导入；142–143 备份偏好；144–150 回收站；151–153 每日摘要；154 统计；155–158 日排程；159–162 保存筛选器；163–166 任务模板；167–175 附件；176–177 云端孤儿附件；178 孤儿分桶；179 DB 维护；180 诊断；181 日志；182–183 测试数据；184 主窗唤起；185 首屏标记；186 启动形态。


| # | 命令 | 前端封装 | 参数 → 返回 | core 直连 | 定义 | GPUI 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `ping` | — | — → String | — | crypto_cmd.rs:56 | R3 替换 |
| 2 | `master_auth_has` | masterAuthHas:193 | — → bool | — | crypto_cmd.rs:82 | R2 服务化 |
| 3 | `master_auth_init` | masterAuthInit:206 | password: String, pending: PendingDbKey → () | — | crypto_cmd.rs:93 | R2 服务化 |
| 4 | `master_auth_unlock` | masterAuthUnlock:218 | password: String, pending: PendingDbKey → () | — | crypto_cmd.rs:119 | R2 服务化 |
| 5 | `master_auth_verify` | masterAuthVerify:227 | password: String → bool | — | crypto_cmd.rs:147 | R2 服务化 |
| 6 | `master_auth_change_password` | masterAuthChangePassword:237 | old_password: String, new_password: String → () | — | crypto_cmd.rs:162 | R2 服务化 |
| 7 | `master_auth_clear` | masterAuthClear:253 | — → () | — | crypto_cmd.rs:186 | R2 服务化 |
| 8 | `crypto_sha256` | — | input: String → String | — | crypto_cmd.rs:64 | R3 替换 |
| 9 | `crypto_random_hex` | — | len: usize → String | — | crypto_cmd.rs:71 | R3 替换 |
| 10 | `db_init_plaintext` | dbInitPlaintext:264 | — → () | — | db_cmd.rs:26 | R2 服务化 |
| 11 | `db_init_encrypted` | dbInitEncrypted:274 | pending: PendingDbKey → () | — | db_cmd.rs:56 | R2 服务化 |
| 12 | `db_is_ready` | dbIsReady:283 | — → bool | — | db_cmd.rs:88 | R2 服务化 |
| 13 | `db_migrate_to_plaintext` | dbMigrateToPlaintext:294 | — → () | — | db_cmd.rs:164 | R2 服务化 |
| 14 | `db_migrate_to_encrypted` | dbMigrateToEncrypted:289 | pending: PendingDbKey → () | — | db_cmd.rs:225 | R2 服务化 |
| 15 | `db_set_device_id` | dbSetDeviceId:299 | device_id: String → () | — | db_cmd.rs:206 | R2 服务化 |
| 16 | `db_get_device_id` | dbGetDeviceId:310 | — → String | — | db_cmd.rs:212 | R2 服务化 |
| 17 | `todo_projects_list` | todoProjectList:371 | filter: ListFilter → [TodoProject] | business_api::list_todo_projects | business_cmd.rs:17 | R1 直调 |
| 18 | `todo_projects_get` | todoProjectGet:372 | id: i64 → TodoProject | business_api::get_todo_project | business_cmd.rs:26 | R1 直调 |
| 19 | `todo_projects_create` | todoProjectCreate:373 | input: TodoProjectCreateInput → TodoProject | business_api::create_todo_project | business_cmd.rs:38 | R1 直调 |
| 20 | `todo_projects_update` | todoProjectUpdate:374 | id: i64, input: TodoProjectUpdateInput → TodoProject | business_api::update_todo_project | business_cmd.rs:47 | R1 直调 |
| 21 | `todo_projects_list_archived` | todoProjectListArchived:379 | — → [TodoProject] | business_api::list_archived_todo_projects | business_cmd.rs:58 | R1 直调 |
| 22 | `todo_projects_delete` | todoProjectDelete:375 | id: i64 → () | business_api::delete_todo_project | business_cmd.rs:32 | R1 直调 |
| 23 | `todo_projects_get_by_uuid` | todoProjectGetByUuid:376 | uuid: String → Option<TodoProject> | business_api::get_todo_project_by_uuid | business_cmd.rs:467（宏生成） | R1 直调 |
| 24 | `todo_projects_due_for_review` | todoProjectsDueForReview:381 | now_ms: i64 → [ProjectReviewStatus] | project_review_api::list_projects_due_for_review | business_cmd.rs:69 | R1 直调 |
| 25 | `todo_project_mark_reviewed` | todoProjectMarkReviewed:383 | project_id: i64 → TodoProject | project_review_api::mark_project_reviewed | business_cmd.rs:79 | R1 直调 |
| 26 | `todo_project_set_review_interval` | todoProjectSetReviewInterval:385 | project_id: i64, days: Option<i64> → TodoProject | project_review_api::set_project_review_interval | business_cmd.rs:89 | R1 直调 |
| 27 | `todo_project_snooze_review` | todoProjectSnoozeReview:387 | project_id: i64, days: i64, now_ms: i64 → TodoProject | project_review_api::snooze_project_review | business_cmd.rs:100 | R1 直调 |
| 28 | `todo_tasks_list` | todoTaskList:501 | filter: ListFilter → [TodoTaskListItem] | business_api::list_todo_tasks | business_cmd.rs:115 | R1 直调 |
| 29 | `todo_tasks_page` | todoTaskPage:510 | filter: ListFilter, cursor: Option<ListCursor>, limit: u32 → TodoTaskPage | business_api::list_todo_tasks_page | business_cmd.rs:127 | R1 直调 |
| 30 | `todo_task_overview` | todoTaskOverview:517 | filter: ListFilter → TodoTaskOverview | business_api::todo_task_overview | business_cmd.rs:140 | R1 直调 |
| 31 | `todo_tasks_board` | todoTaskBoard:542 | filter: ListFilter, group_by: BoardGroupBy, limit_per_group: u32, day_start: i64, day_end: i64 → TodoTaskBoard | business_api::list_todo_tasks_board | business_cmd.rs:153 | R1 直调 |
| 32 | `todo_tasks_get` | todoTaskGet:556 | id: i64 → TodoTask | business_api::get_todo_task | business_cmd.rs:174 | R1 直调 |
| 33 | `todo_tasks_create` | todoTaskCreate:557 | input: TodoTaskCreateInput → TodoTask | business_api::create_todo_task | business_cmd.rs:186 | R1 直调 |
| 34 | `todo_tasks_update` | todoTaskUpdate:558 | id: i64, input: TodoTaskUpdateInput → TodoTask | business_api::update_todo_task | business_cmd.rs:195 | R1 直调 |
| 35 | `todo_tasks_delete` | todoTaskDelete:559 | id: i64 → () | business_api::delete_todo_task | business_cmd.rs:180 | R1 直调 |
| 36 | `todo_tasks_get_by_uuid` | todoTaskGetByUuid:560 | uuid: String → Option<TodoTask> | business_api::get_todo_task_by_uuid | business_cmd.rs:472（宏生成） | R1 直调 |
| 37 | `todo_subtasks_list` | todoSubtaskList:602 | filter: ListFilter → [TodoSubtask] | business_api::list_todo_subtasks | business_cmd.rs:207 | R1 直调 |
| 38 | `todo_subtasks_get` | todoSubtaskGet:603 | id: i64 → TodoSubtask | business_api::get_todo_subtask | business_cmd.rs:216 | R1 直调 |
| 39 | `todo_subtasks_create` | todoSubtaskCreate:604 | input: TodoSubtaskCreateInput → TodoSubtask | business_api::create_todo_subtask | business_cmd.rs:228 | R1 直调 |
| 40 | `todo_subtasks_update` | todoSubtaskUpdate:605 | id: i64, input: TodoSubtaskUpdateInput → TodoSubtask | business_api::update_todo_subtask | business_cmd.rs:237 | R1 直调 |
| 41 | `todo_subtasks_delete` | todoSubtaskDelete:606 | id: i64 → () | business_api::delete_todo_subtask | business_cmd.rs:222 | R1 直调 |
| 42 | `todo_labels_list` | todoLabelList:631 | filter: ListFilter → [TodoLabel] | business_api::list_todo_labels | business_cmd.rs:249 | R1 直调 |
| 43 | `todo_labels_get` | todoLabelGet:632 | id: i64 → TodoLabel | business_api::get_todo_label | business_cmd.rs:258 | R1 直调 |
| 44 | `todo_labels_create` | todoLabelCreate:633 | input: TodoLabelCreateInput → TodoLabel | business_api::create_todo_label | business_cmd.rs:270 | R1 直调 |
| 45 | `todo_labels_update` | todoLabelUpdate:634 | id: i64, input: TodoLabelUpdateInput → TodoLabel | business_api::update_todo_label | business_cmd.rs:279 | R1 直调 |
| 46 | `todo_labels_delete` | todoLabelDelete:635 | id: i64 → () | business_api::delete_todo_label | business_cmd.rs:264 | R1 直调 |
| 47 | `todo_task_labels_list` | todoTaskLabelList:653 | filter: ListFilter → [TodoTaskLabel] | business_api::list_todo_task_labels | business_cmd.rs:291 | R1 直调 |
| 48 | `todo_task_labels_get` | todoTaskLabelGet:654 | id: i64 → TodoTaskLabel | business_api::get_todo_task_label | business_cmd.rs:300 | R1 直调 |
| 49 | `todo_task_labels_create` | todoTaskLabelCreate:655 | input: TodoTaskLabelCreateInput → TodoTaskLabel | business_api::create_todo_task_label | business_cmd.rs:315 | R1 直调 |
| 50 | `todo_task_labels_delete` | todoTaskLabelDelete:656 | id: i64 → () | business_api::delete_todo_task_label | business_cmd.rs:309 | R1 直调 |
| 51 | `todo_comments_list` | todoCommentList:674 | filter: ListFilter → [TodoComment] | business_api::list_todo_comments | business_cmd.rs:326 | R1 直调 |
| 52 | `todo_comments_get` | todoCommentGet:675 | id: i64 → TodoComment | business_api::get_todo_comment | business_cmd.rs:335 | R1 直调 |
| 53 | `todo_comments_create` | todoCommentCreate:676 | input: TodoCommentCreateInput → TodoComment | business_api::create_todo_comment | business_cmd.rs:347 | R1 直调 |
| 54 | `todo_comments_delete` | todoCommentDelete:677 | id: i64 → () | business_api::delete_todo_comment | business_cmd.rs:341 | R1 直调 |
| 55 | `todo_task_relations_list` | todoTaskRelationList:713 | filter: ListFilter → [TodoTaskRelation] | business_api::list_todo_task_relations | business_cmd.rs:358 | R1 直调 |
| 56 | `todo_task_relations_get` | todoTaskRelationGet:714 | id: i64 → TodoTaskRelation | business_api::get_todo_task_relation | business_cmd.rs:367 | R1 直调 |
| 57 | `todo_task_relations_create` | todoTaskRelationCreate:715 | input: TodoTaskRelationCreateInput → TodoTaskRelation | business_api::create_todo_task_relation | business_cmd.rs:382 | R1 直调 |
| 58 | `todo_task_relations_delete` | todoTaskRelationDelete:716 | id: i64 → () | business_api::delete_todo_task_relation | business_cmd.rs:376 | R1 直调 |
| 59 | `todo_reminders_list` | todoReminderList:742 | filter: ListFilter → [TodoReminder] | business_api::list_todo_reminders | business_cmd.rs:393 | R1 直调 |
| 60 | `todo_reminders_get` | todoReminderGet:743 | id: i64 → TodoReminder | business_api::get_todo_reminder | business_cmd.rs:402 | R1 直调 |
| 61 | `todo_reminders_create` | todoReminderCreate:744 | input: TodoReminderCreateInput → TodoReminder | business_api::create_todo_reminder | business_cmd.rs:417 | R1 直调 |
| 62 | `todo_reminders_delete` | todoReminderDelete:745 | id: i64 → () | business_api::delete_todo_reminder | business_cmd.rs:411 | R1 直调 |
| 63 | `business_count` | businessCount:180 | table: String → i64 | business_api::business_count | business_cmd.rs:431 | R1 直调 |
| 64 | `changelog_versions` | changelogVersions:2012 | — → [ChangelogVersion] | changelog_api::changelog_versions | changelog_cmd.rs:10 | R1 直调 |
| 65 | `oss_components` | ossComponents:2032 | — → [OssComponent] | oss_components_api::oss_components | oss_components_cmd.rs:10 | R1 直调 |
| 66 | `todo_tasks_get_detail` | todoTaskGetDetail:758 | id: i64 → TodoTaskDetail | todo_api::get_todo_task_detail | todo_cmd.rs:17 | R1 直调 |
| 67 | `todo_subtasks_toggle_done` | todoSubtaskToggleDone:607 | subtask_id: i64, done: bool → () | todo_api::toggle_todo_subtask_done | todo_cmd.rs:28 | R1 直调 |
| 68 | `todo_subtasks_promote` | todoSubtaskPromote:609 | subtask_id: i64 → TodoTask | todo_api::promote_todo_subtask | todo_cmd.rs:40 | R1 直调 |
| 69 | `todo_tasks_update_position` | todoTaskUpdatePosition:561 | id: i64, position: f64 → () | todo_api::update_todo_task_position | todo_cmd.rs:51 | R1 直调 |
| 70 | `todo_projects_update_sort_order` | todoProjectUpdateSortOrder:377 | id: i64, sort_order: f64 → () | todo_api::update_todo_project_sort_order | todo_cmd.rs:85 | R1 直调 |
| 71 | `todo_tasks_recalc_percent` | todoTaskRecalcPercent:759 | task_id: i64 → () | todo_api::recalc_task_percent_done | todo_cmd.rs:97 | R1 直调 |
| 72 | `todo_tasks_complete` | todoTaskComplete:568 | id: i64 → CompleteTaskResult | todo_api::complete_todo_task | todo_cmd.rs:63 | R1 直调 |
| 73 | `todo_tasks_duplicate` | todoTaskDuplicate:1621 | id: i64 → TodoTask | todo_api::duplicate_todo_task | todo_cmd.rs:74 | R1 直调 |
| 74 | `global_search` | globalSearch:692 | keyword: String, limit: Option<i32> → GlobalSearchResult | business_api::search_all | todo_cmd.rs:108 | R1 直调 |
| 75 | `task_labels_projection` | taskLabelsProjection:791 | — → [TaskLabelsProjection] | todo_api::task_labels_projection | todo_cmd.rs:127 | R1 直调 |
| 76 | `task_reminders_projection` | taskRemindersProjection:792 | — → [TaskRemindersProjection] | todo_api::task_reminders_projection | todo_cmd.rs:137 | R1 直调 |
| 77 | `task_dependency_flags` | taskDependencyFlags:793 | — → [TaskDependencyFlags] | todo_api::task_dependency_flags | todo_cmd.rs:147 | R1 直调 |
| 78 | `task_attachment_flags` | taskAttachmentFlags:794 | — → [TaskExistenceFlag] | todo_api::task_attachment_flags | todo_cmd.rs:157 | R1 直调 |
| 79 | `task_open_subtask_flags` | taskOpenSubtaskFlags:795 | — → [TaskExistenceFlag] | todo_api::task_open_subtask_flags | todo_cmd.rs:167 | R1 直调 |
| 80 | `task_description_flags` | taskDescriptionFlags:797 | — → [TaskDescriptionFlag] | todo_api::task_description_flags | todo_cmd.rs:177 | R1 直调 |
| 81 | `apply_mica` | micaApply:1954 | — → () | — | mica_cmd.rs:261 | R3 替换 |
| 82 | `disable_mica` | micaDisable:1955 | — → () | — | mica_cmd.rs:277 | R3 替换 |
| 83 | `mica_diagnostics` | micaDiagnostics:1952 | — → MicaDiagnostics | — | mica_cmd.rs:204 | R3 替换 |
| 84 | `sync_crypto_status` | syncCryptoStatus:830 | — → SyncCryptoStatus | — | sync_crypto_cmd.rs:34 | R2 服务化 |
| 85 | `sync_crypto_meta_version` | syncCryptoMetaVersion:832 | — → SyncCryptoVersion | — | sync_crypto_cmd.rs:51 | R2 服务化 |
| 86 | `sync_crypto_init` | syncCryptoInit:834 | password: String, remember: bool → () | — | sync_crypto_cmd.rs:61 | R2 服务化 |
| 87 | `sync_crypto_unlock` | syncCryptoUnlock:836 | password: String, remember: bool → () | — | sync_crypto_cmd.rs:77 | R2 服务化 |
| 88 | `sync_crypto_lock` | syncCryptoLock:838 | — → () | — | sync_crypto_cmd.rs:93 | R2 服务化 |
| 89 | `sync_crypto_change_password` | syncCryptoChangePassword:840 | old_password: String, new_password: String → () | cloud_sync_api::rekey_cloud | sync_crypto_cmd.rs:110 | R1 直调 |
| 90 | `sync_crypto_export_bundle` | syncCryptoExportBundle:844 | — → SyncCryptoMeta | — | sync_crypto_cmd.rs:245 | R2 服务化 |
| 91 | `sync_crypto_import_bundle` | syncCryptoImportBundle:846 | bundle: SyncCryptoMeta, password: String, force: bool → String | — | sync_crypto_cmd.rs:255 | R2 服务化 |
| 92 | `sync_crypto_restore_session` | syncCryptoRestoreSession:849 | — → bool | — | sync_crypto_cmd.rs:273 | R2 服务化 |
| 93 | `sync_crypto_forget_session` | syncCryptoForgetSession:850 | — → () | — | sync_crypto_cmd.rs:298 | R2 服务化 |
| 94 | `sync_crypto_upgrade_v2` | syncCryptoUpgradeV2:852 | sync_password: String → () | cloud_sync_api::rekey_cloud | sync_crypto_cmd.rs:193 | R1 直调 |
| 95 | `sync_config_get` | syncConfigGet:897 | — → Opt<SyncConfigView> | — | sync_cmd.rs:115 | R2 服务化 |
| 96 | `sync_config_save` | syncConfigSave:898 | input: SyncConfigInput → SyncConfigView | — | sync_cmd.rs:138 | R2 服务化 |
| 97 | `sync_test_connection` | syncTestConnection:901 | input: SyncConfigInput → u32 | — | sync_cmd.rs:304 | R2 服务化 |
| 98 | `holidays_list` | holidaysList:1382 | — → [HolidayInfo] | holiday_api::list_holidays | holiday_cmd.rs:22 | R1 直调 |
| 99 | `holiday_is_on` | holidayIsOn:1385 | date: String → Opt<bool> | holiday_api::is_holiday_on | holiday_cmd.rs:32 | R1 直调 |
| 100 | `holidays_update` | holidaysUpdate:1389 | — → HolidayMeta | holiday_api::update_holidays | holiday_cmd.rs:43 | R1 直调 |
| 101 | `holiday_meta` | holidayMeta:1392 | — → HolidayMeta | holiday_api::holiday_meta | holiday_cmd.rs:53 | R1 直调 |
| 102 | `holiday_fetch_year` | holidayFetchYear:1395 | year: i32 → HolidayYearOutcome | holiday_api::fetch_holiday_year | holiday_cmd.rs:63 | R1 直调 |
| 103 | `holiday_fetch_range` | holidayFetchRange:1399 | start: i32, end: i32 → HolidayRangeSummary | holiday_api::fetch_holiday_range | holiday_cmd.rs:74 | R1 直调 |
| 104 | `holiday_cancel_fetch` | holidayCancelFetch:1403 | — → () | holiday_api::cancel_holiday_range_fetch | holiday_cmd.rs:86 | R1 直调 |
| 105 | `holiday_set_auto_enabled` | holidaySetAutoEnabled:1406 | enabled: bool → () | holiday_api::set_holiday_auto_enabled | holiday_cmd.rs:93 | R1 直调 |
| 106 | `cloud_sync_now` | cloudSyncNow:938 | origin: String → String | — | cloud_sync_cmd.rs:83 | R2 服务化 |
| 107 | `cloud_sync_push_only` | cloudSyncPushOnly:940 | origin: String → String | — | cloud_sync_cmd.rs:89 | R2 服务化 |
| 108 | `cloud_sync_pull_then_push` | cloudSyncPullThenPush:942 | origin: String → String | — | cloud_sync_cmd.rs:111 | R2 服务化 |
| 109 | `cloud_sync_cancel` | cloudSyncCancel:1002 | — → bool | — | cloud_sync_cmd.rs:101 | R2 服务化 |
| 110 | `cloud_sync_force` | cloudSyncForce:984 | origin: String, wait_for_idle_ms: u64 → String | cloud_sync_api::force_sync, cloud_sync_api::result_to_json | cloud_sync_cmd.rs:121 | R1 直调 |
| 111 | `cloud_sync_history` | cloudSyncHistory:1028 | scope: String, limit: i64 → [SyncHistory] | cloud_sync_api::incremental_history | cloud_sync_cmd.rs:191 | R1 直调 |
| 112 | `cloud_sync_get_state` | cloudSyncGetState:965 | — → String | cloud_sync_api::get_state, cloud_sync_api::state_to_json | cloud_sync_cmd.rs:247 | R1 直调 |
| 113 | `cloud_sync_is_running` | cloudSyncIsRunning:993 | — → bool | cloud_sync_api::is_running | cloud_sync_cmd.rs:255 | R1 直调 |
| 114 | `cloud_sync_rekey` | cloudSyncRekey:1007 | — → String | cloud_sync_api::rekey_cloud, cloud_sync_api::result_to_json | cloud_sync_cmd.rs:211 | R1 直调 |
| 115 | `sync_disconnect` | syncDisconnect:1009 | — → () | — | cloud_sync_cmd.rs:264 | R2 服务化 |
| 116 | `sync_conflict_list` | syncConflictList:1055 | resolution: Option<String>, limit: i64, offset: i64 → [SyncConflict] | sync_conflict_api::list_conflicts | sync_conflict_cmd.rs:23 | R1 直调 |
| 117 | `sync_conflict_count` | syncConflictCount:1062 | resolution: Option<String> → i64 | sync_conflict_api::count_conflicts | sync_conflict_cmd.rs:37 | R1 直调 |
| 118 | `sync_conflict_restore` | syncConflictRestore:1065 | id: i64 → i64 | sync_conflict_api::restore_conflict | sync_conflict_cmd.rs:49 | R1 直调 |
| 119 | `sync_conflict_dismiss` | syncConflictDismiss:1068 | id: i64 → () | sync_conflict_api::dismiss_conflict | sync_conflict_cmd.rs:58 | R1 直调 |
| 120 | `sync_conflict_clear` | syncConflictClear:1070 | resolution: Option<String> → u64 | sync_conflict_api::clear_conflicts | sync_conflict_cmd.rs:67 | R1 直调 |
| 121 | `full_backup_export` | fullBackupExport:1098 | upload_cloud: bool → ExportResult | full_sync_backup_api::get_active_cloud_config_from_db, full_sync_backup_api::export_full_sync_backup | full_sync_cmd.rs:32 | R1 直调 |
| 122 | `full_backup_import` | fullBackupImport:1100 | path: String, ignore_schema_mismatch: bool → ImportResult | full_sync_backup_api::import_full_sync_backup | full_sync_cmd.rs:74 | R1 直调 |
| 123 | `full_backup_list_local` | fullBackupListLocal:1105 | — → [BackupEntryView] | — | full_sync_cmd.rs:242 | R2 服务化 |
| 124 | `full_backup_list_cloud` | fullBackupListCloud:1115 | — → [CloudBackupEntryView] | full_sync_backup_api::get_active_cloud_config_from_db, full_sync_backup_api::list_cloud_backups | full_sync_cmd.rs:111 | R1 直调 |
| 125 | `full_backup_restore_cloud` | fullBackupRestoreCloud:1116 | cloud_path: String, ignore_schema_mismatch: bool → ImportResult | full_sync_backup_api::get_active_cloud_config_from_db, full_sync_backup_api::download_cloud_backup… | full_sync_cmd.rs:152 | R1 直调 |
| 126 | `full_backup_peek_local` | fullBackupPeekLocal:1162 | path: String → BackupPreview | full_sync_backup_api::peek_backup_preview | full_sync_cmd.rs:191 | R1 直调 |
| 127 | `full_backup_peek_cloud` | fullBackupPeekCloud:1164 | cloud_path: String → BackupPreview | full_sync_backup_api::get_active_cloud_config_from_db, full_sync_backup_api::download_cloud_backup… | full_sync_cmd.rs:213 | R1 直调 |
| 128 | `full_backup_device_info` | fullBackupDeviceInfo:1171 | — → DeviceInfo | — | full_sync_cmd.rs:267 | R2 服务化 |
| 129 | `plaintext_export_json` | plaintextExportJson:1231 | exclude_deleted: Option<bool> → PlaintextExportView | plaintext_export_api::export_plaintext_json | plaintext_export_cmd.rs:33 | R1 直调 |
| 130 | `plaintext_export_csv` | plaintextExportCsv:1235 | exclude_deleted: Option<bool> → PlaintextExportView | plaintext_export_api::export_plaintext_csv | plaintext_export_cmd.rs:51 | R1 直调 |
| 131 | `ics_export` | icsExport:1818 | — → IcsExportView | ics_export_api::export_ics | ics_export_cmd.rs:23 | R1 直调 |
| 132 | `task_activity_list` | taskActivityList:1845 | task_id: i64, limit: Option<i64> → [ActivityLogRow] | activity_log_api::list_task_activity | activity_log_cmd.rs:12 | R1 直调 |
| 133 | `notification_log_list` | notificationLogList:1830 | kind: Option<String>, limit: Option<i64> → [NotificationLogRow] | notification_log_api::list_notification_log | notification_log_cmd.rs:19 | R1 直调 |
| 134 | `notification_log_clear` | notificationLogClear:1832 | — → u64 | notification_log_api::clear_notification_log | notification_log_cmd.rs:32 | R1 直调 |
| 135 | `csv_import_preview` | csvImportPreview:1274 | content: String, preset: String, preview_limit: Option<usize> → CsvImportPreview | csv_import_api::preview_csv_import | csv_import_cmd.rs:31 | R1 直调 |
| 136 | `csv_import_execute` | — | content: String, preset: String → CsvImportStats | csv_import_api::execute_csv_import | csv_import_cmd.rs:47 | R1 直调 |
| 137 | `csv_import_limits` | csvImportLimits:1287 | — → ImportLimits | csv_import_api::import_limits | csv_import_cmd.rs:25 | R1 直调 |
| 138 | `csv_import_job_start` | csvImportJobStart:1303 | content: String, preset: String → String | csv_import_api::start_csv_import_job | csv_import_cmd.rs:65 | R1 直调 |
| 139 | `csv_import_job_status` | csvImportJobStatus:1307 | job_id: String → ImportJobStatus | csv_import_api::csv_import_job_status | csv_import_cmd.rs:77 | R1 直调 |
| 140 | `csv_import_job_cancel` | csvImportJobCancel:1311 | job_id: String → () | csv_import_api::csv_import_job_cancel | csv_import_cmd.rs:83 | R1 直调 |
| 141 | `csv_import_job_drop` | csvImportJobDrop:1315 | job_id: String → () | csv_import_api::csv_import_job_drop | csv_import_cmd.rs:89 | R1 直调 |
| 142 | `backup_prefs_get` | backupPrefsGet:1208 | — → BackupPrefs | full_sync_backup_api::get_backup_prefs | backup_scheduler.rs:178 | R1 直调 |
| 143 | `backup_prefs_save` | backupPrefsSave:1209 | prefs: BackupPrefs → BackupPrefs | full_sync_backup_api::save_backup_prefs | backup_scheduler.rs:191 | R1 直调 |
| 144 | `trash_tasks_list` | trashTasksList:1431 | — → [TodoTask] | trash_api::list_trashed_tasks | trash_cmd.rs:19 | R1 直调 |
| 145 | `trash_task_restore` | trashTaskRestore:1434 | id: i64 → TodoTask | trash_api::restore_todo_task | trash_cmd.rs:29 | R1 直调 |
| 146 | `trash_task_purge` | trashTaskPurge:1438 | id: i64 → () | trash_api::purge_todo_task | trash_cmd.rs:40 | R1 直调 |
| 147 | `trash_purge_all` | trashPurgeAll:1442 | — → u64 | trash_api::purge_all_trashed_tasks | trash_cmd.rs:48 | R1 直调 |
| 148 | `trash_purge_expired` | trashPurgeExpired:1445 | — → PurgeStats | trash_api::maybe_purge_expired | trash_cmd.rs:56 | R1 直调 |
| 149 | `trash_meta` | trashMeta:1449 | — → TrashMeta | trash_api::trash_meta | trash_cmd.rs:66 | R1 直调 |
| 150 | `trash_set_retention_days` | trashSetRetentionDays:1452 | days: i64 → () | trash_api::set_trash_retention_days | trash_cmd.rs:74 | R1 直调 |
| 151 | `digest_prefs` | digestPrefs:1475 | — → DigestPrefs | digest_api::digest_prefs | digest_cmd.rs:17 | R1 直调 |
| 152 | `digest_set_prefs` | digestSetPrefs:1478 | enabled: bool, hour: i64, minute: i64 → () | digest_api::set_digest_prefs | digest_cmd.rs:25 | R1 直调 |
| 153 | `digest_summary` | digestSummary:1482 | — → DigestSummary | digest_api::digest_summary | digest_cmd.rs:38 | R1 直调 |
| 154 | `stats_aggregate` | statsAggregate:1540 | year: Option<i64> → StatsAggregate | stats_api::aggregate | stats_cmd.rs:16 | R1 直调 |
| 155 | `day_plan_preview` | dayPlanPreview:1593 | prefs: DayPlanPrefs, now_ms: i64 → DayPlan | day_planner_api::plan_day | planner_cmd.rs:12 | R1 直调 |
| 156 | `day_plan_apply` | dayPlanApply:1612 | day_start_ms: i64, slots: Vec<ApplySlotInput> → ApplyResult | day_planner_api::apply_day_plan | planner_cmd.rs:44 | R1 直调 |
| 157 | `day_plan_prefs_get` | dayPlanPrefsGet:1615 | — → DayPlanPrefs | day_planner_api::get_day_plan_prefs | planner_cmd.rs:24 | R1 直调 |
| 158 | `day_plan_prefs_set` | dayPlanPrefsSet:1617 | prefs: DayPlanPrefs → DayPlanPrefs | day_planner_api::set_day_plan_prefs | planner_cmd.rs:32 | R1 直调 |
| 159 | `saved_filters_list` | savedFiltersList:1805 | — → [TodoSavedFilter] | saved_filter_api::list_saved_filters | saved_filter_cmd.rs:23 | R1 直调 |
| 160 | `saved_filter_create` | savedFilterCreate:1806 | input: TodoSavedFilterCreateInput → TodoSavedFilter | saved_filter_api::create_saved_filter | saved_filter_cmd.rs:34 | R1 直调 |
| 161 | `saved_filter_update` | savedFilterUpdate:1808 | id: i64, input: TodoSavedFilterUpdateInput → TodoSavedFilter | saved_filter_api::update_saved_filter | saved_filter_cmd.rs:46 | R1 直调 |
| 162 | `saved_filter_delete` | savedFilterDelete:1810 | id: i64 → () | saved_filter_api::delete_saved_filter | saved_filter_cmd.rs:59 | R1 直调 |
| 163 | `templates_list` | templatesList:1872 | — → [TodoTemplate] | template_api::list_templates | template_cmd.rs:23 | R1 直调 |
| 164 | `template_create` | templateCreate:1873 | input: TodoTemplateCreateInput → TodoTemplate | template_api::create_template | template_cmd.rs:32 | R1 直调 |
| 165 | `template_update` | templateUpdate:1875 | id: i64, input: TodoTemplateUpdateInput → TodoTemplate | template_api::update_template | template_cmd.rs:44 | R1 直调 |
| 166 | `template_delete` | templateDelete:1877 | id: i64 → () | template_api::delete_template | template_cmd.rs:57 | R1 直调 |
| 167 | `task_attachment_add` | taskAttachmentAdd:1635 | task_id: i64, file_name: String, mime_type: String, data: Vec<u8> → AttachmentView | asset_api::add_task_attachment | asset_cmd.rs:29 | R1 直调 |
| 168 | `task_attachment_add_from_path` | taskAttachmentAddFromPath:1648 | task_id: i64, file_name: String, mime_type: String, source_path: String → AttachmentView | asset_api::add_task_attachment_from_path | asset_cmd.rs:48 | R1 直调 |
| 169 | `task_attachments_list` | taskAttachmentsList:1660 | task_id: i64 → [AttachmentView] | asset_api::get_task_attachments | asset_cmd.rs:71 | R1 直调 |
| 170 | `task_attachment_read` | taskAttachmentRead:1662 | hash: String → [u8] | asset_api::read_task_attachment | asset_cmd.rs:83 | R1 直调 |
| 171 | `task_attachment_export` | taskAttachmentExport:1665 | hash: String, target_path: String → i64 | asset_api::export_task_attachment | asset_cmd.rs:99 | R1 直调 |
| 172 | `task_attachment_remove` | taskAttachmentRemove:1667 | link_id: i64 → () | asset_api::remove_task_attachment | asset_cmd.rs:113 | R1 直调 |
| 173 | `attachments_gc` | — | — → usize | asset_api::gc_local_attachments | asset_cmd.rs:125 | R1 直调 |
| 174 | `attachments_unused_list` | attachmentsUnusedList:1684 | — → [UnusedAttachmentView] | asset_api::list_unused_attachments | asset_cmd.rs:135 | R1 直调 |
| 175 | `attachments_unused_delete` | attachmentsUnusedDelete:1687 | hashes: Vec<String> → usize | asset_api::delete_unused_attachments | asset_cmd.rs:146 | R1 直调 |
| 176 | `cloud_unused_attachments_scan` | cloudUnusedAttachmentsScan:1730 | — → CloudUnusedScanResult | cloud_sync_api::cloud_unused_attachments_scan | cloud_sync_cmd.rs:323 | R1 直调 |
| 177 | `cloud_unused_attachments_delete` | cloudUnusedAttachmentsDelete:1734 | hashes: Vec<String>, expected_epoch: u64 → CloudUnusedDeleteResult | cloud_sync_api::cloud_unused_attachments_delete | cloud_sync_cmd.rs:341 | R1 直调 |
| 178 | `cloud_orphan_chunks_gc` | cloudOrphanChunksGc:1744 | — → OrphanChunkGcResult | cloud_sync_api::cloud_orphan_chunks_gc | cloud_sync_cmd.rs:332 | R1 直调 |
| 179 | `db_maintenance` | dbMaintenance:1763 | — → DbMaintenanceResult | db_maintenance_api::db_maintenance | db_maintenance_cmd.rs:68 | R1 直调 |
| 180 | `diagnostics_snapshot` | diagnosticsSnapshot:1903 | — → DiagnosticsSnapshot | diagnostics_api::diagnostics_snapshot | diagnostics_cmd.rs:14 | R1 直调 |
| 181 | `log_overview` | logOverview:1931 | — → LogOverview | — | log_cmd.rs:80 | R3 替换 |
| 182 | `dev_seed_demo_data` | devSeedDemoData:1986 | plan: DevSeedPlan → DevSeedResult | dev_seed_api::seed_demo_data | dev_cmd.rs:25 | R1 直调 |
| 183 | `dev_seed_clear` | devSeedClear:1989 | — → DevSeedClearResult | dev_seed_api::clear_demo_data | dev_cmd.rs:37 | R1 直调 |
| 184 | `show_main_window_cmd` | showMainWindow:1771 | — → () | — | window_recycler.rs:519 | R3 替换 |
| 185 | `perf_first_screen_mark` | perfFirstScreenMark:1881 | — → () | — | perf_cmd.rs:19 | R3 替换 |
| 186 | `startup_launched_hidden` | startupLaunchedHidden:1779 | — → bool | — | startup_cmd.rs:58 | R3 替换 |

## 6. 壳层编排命令（core 列为 `—` 的 42 条）

这 42 条不能「删命令层就完事」，它们承载 GPUI 仍需要的编排知识。按组给出迁移处置：

| 组（条数） | 命令 | 现状实现要点 | GPUI 处置 |
| --- | --- | --- | --- |
| 探针（1） | `ping` | 无依赖探针（`crypto_cmd.rs:56`） | 删除或改 service 健康检查 |
| 主密码认证（6） | `master_auth_has/_init/_unlock/_verify/_change_password/_clear` | 读写 `{data_dir}/master_auth.json`，调 `core::crypto::master_auth::*`；解出的 DB Key 只进 `PendingDbKey`，不返回前端 | R2：`OrbitService::master_auth_*`，内部沿用 core 函数 + 同一文件；`PendingDbKey` 并入 service 字段（`crypto_cmd.rs:1-25`） |
| 通用加密（2） | `crypto_sha256`、`crypto_random_hex` | 无状态工具 | R1（直接 core `crypto` 工具模块）或前端本地实现 |
| DB 生命周期（7） | `db_init_plaintext/_encrypted`、`db_is_ready`、`db_migrate_to_plaintext/_encrypted`、`db_set_device_id/_get_device_id` | 解析目录、`init_pool(_unencrypted)`、迁移、`manage(AppState)`、`start_event_forwarding`、`context::set_device_id`（`db_cmd.rs:27-45,57-80,196-214`） | R2：`OrbitService` 持 `DbState` 状态机 + 事件泵启动；device_id 写 core `context` 在开库后立即调 |
| 同步加密（9） | `sync_crypto_status/_meta_version/_init/_unlock/_lock/_export_bundle/_import_bundle/_restore_session/_forget_session` | `SyncRuntime::sync_crypto()` 懒建 `SyncCryptoService`；CEK/同步密码走钥匙串（`sync_runtime.rs:35-43,63-73,198-250`） | R2：service 持 `OnceLock<SyncCryptoService>`，钥匙串换直接 `keyring` 调用，其余逻辑等价 |
| 同步配置（3） | `sync_config_get/_save`、`sync_test_connection` | 双存储：DB `sync_configs`（激活互斥/记账）+ 加密 `sync_config.enc`（旧版降级 `sync_config.json`）；保存后 emit `sync-config-changed`（`sync_cmd.rs:1-8,137,228`） | R2：配置读写保留 core `SyncConfigRepo` + `EncryptedConfigStorage`；事件改 service 内回调 |
| 云同步执行（5） | `cloud_sync_now`、`_push_only`、`_pull_then_push`、`_cancel`、`sync_disconnect` | `SyncRuntime::sync_engine()` + `cloud_sync_api::{sync_now,push_only,pull_then_push,cancel,disconnect}`；`origin` 字符串映射 `SyncOrigin`；结束 emit `sync-finished`（`cloud_sync_cmd.rs:1-30,76,157,241`） | R2：整组收进 `SyncService`，事件改回调；`sync-progress` 换 `ProgressSender` trait 的 GPUI 实现 |
| 全量备份（2） | `full_backup_list_local`、`full_backup_device_info` | 文件系统扫描 backups 目录 / 从 `sync_config` 读设备名（`full_sync_cmd.rs:1-30`） | R2：service 方法；文件选择对话框换 GPUI/rfd |
| Mica（3） | `apply_mica`、`disable_mica`、`mica_diagnostics` | Windows DWM 直调；非 Windows 空实现（`mica_cmd.rs:261-288`） | R3：GPUI 原生窗口材质（Windows 11 `DWMWA_SYSTEMBACKDROP_TYPE`），删除命令 |
| 其它（4） | `log_overview`、`perf_first_screen_mark`、`startup_launched_hidden`、`show_main_window_cmd` | 日志目录读数、首屏标记、`--hidden` 探针、窗口唤起/重建（`log_cmd.rs:80`、`perf_cmd.rs:19`、`startup_cmd.rs:58`、`window_recycler.rs:519`） | R3/R2：日志目录读数保留；首屏/perf 可删；启动形态改 GPUI 启动参数；窗口唤起在 GPUI 无「重建 WebView」需求，退化为 `WindowHandle::activate` |

另注：`todo_projects_get_by_uuid` / `todo_tasks_get_by_uuid` 由 `impl_cmd_get_by_uuid!` 宏生成（`business_cmd.rs:455-476`），签名 `(state, uuid) → Result<Option<T>, String>`，core 直连 `business_api::get_todo_{project,task}_by_uuid`（`business_api.rs:916-926` 宏生成），属 R1 薄转发，已计入 §5 的 core 列。

## 7. core api 模块逐个清单（29 模块 / 222 公开函数）

约定：`pool: &SqlitePool` 是统一首参，表中省略；返回类型已去掉 `CoreResult<...>` 外壳（统一 `CoreError`）。「GPUI 判定」按模块给出。

#### 1. `business_api`（`crates/orbit-core/src/api/business_api.rs`，首个公开函数 :40，共 44 个公开函数）
语义：business_api — 业务编排层（Orbit MVP：todo 段 + cfg 必需段 + 备份辅助）；平移自 wait-home wait_core（02 文档 §四 A/B 类）。
- `list_todo_projects(filter: &ListFilter) → [TodoProject]` — 列出用户的 todo 项目，按 sort_order 升序（同序则按 id 升序作为稳定排序…
- `list_archived_todo_projects() → [TodoProject]` — 归档项目列表（is_archived=1，按归档时间倒序——最近归档在前）。 侧栏「已归档」…
- `get_todo_project(id: i64) → TodoProject`
- `create_todo_project(input: &TodoProjectCreateInput) → TodoProject`
- `update_todo_project(id: i64, input: &TodoProjectUpdateInput) → TodoProject`
- `delete_todo_project(id: i64) → ()`
- `list_todo_tasks(filter: &ListFilter) → [TodoTaskListItem]` — 列出任务（列表通道，返回瘦行 [TodoTaskListItem]）。 A2：10 个「列表…
- `list_todo_tasks_page(filter: &ListFilter, cursor: Option<&ListCursor>, limit: u32) → TodoTaskPage` — 任务键集分页（P1 50k 规模档）：列表窗口化/增量加载的唯一读通道。 - `filter…
- `todo_task_overview(filter: &ListFilter) → TodoTaskOverview` — 任务总览（P1 窗口化配套）：总数 + 按项目的未完成计数。 侧栏角标不再依赖「壳层拉万行再…
- `list_todo_tasks_board(filter: &ListFilter, group_by: BoardGroupBy, limit_per_group: u32, day_start: i64, day_end: i64) → TodoTaskBoard` — 看板/四象限窗口化查询（P1）：每列前 `limit_per_group` 条 + 每列总数…
- `get_todo_task(id: i64) → TodoTask`
- `create_todo_task(input: &TodoTaskCreateInput) → TodoTask`
- `update_todo_task(id: i64, input: &TodoTaskUpdateInput) → TodoTask`
- `delete_todo_task(id: i64) → ()`
- `list_todo_subtasks(filter: &ListFilter) → [TodoSubtask]`
- `get_todo_subtask(id: i64) → TodoSubtask`
- `create_todo_subtask(input: &TodoSubtaskCreateInput) → TodoSubtask`
- `update_todo_subtask(id: i64, input: &TodoSubtaskUpdateInput) → TodoSubtask`
- `delete_todo_subtask(id: i64) → ()` — 软删整棵子树（M10）：目标行 + 全部后代（parent_uuid 上 BFS） 逐行软删…
- `list_todo_labels(filter: &ListFilter) → [TodoLabel]`
- `get_todo_label(id: i64) → TodoLabel`
- `create_todo_label(input: &TodoLabelCreateInput) → TodoLabel`
- `update_todo_label(id: i64, input: &TodoLabelUpdateInput) → TodoLabel`
- `delete_todo_label(id: i64) → ()`
- `list_todo_task_labels(filter: &ListFilter) → [TodoTaskLabel]`
- `get_todo_task_label(id: i64) → TodoTaskLabel`
- `create_todo_task_label(input: &TodoTaskLabelCreateInput) → TodoTaskLabel`
- `delete_todo_task_label(id: i64) → ()`
- `list_todo_comments(filter: &ListFilter) → [TodoComment]`
- `get_todo_comment(id: i64) → TodoComment`
- `create_todo_comment(input: &TodoCommentCreateInput) → TodoComment`
- `delete_todo_comment(id: i64) → ()`
- `list_todo_task_relations(filter: &ListFilter) → [TodoTaskRelation]`
- `get_todo_task_relation(id: i64) → TodoTaskRelation`
- `create_todo_task_relation(input: &TodoTaskRelationCreateInput) → TodoTaskRelation`
- `delete_todo_task_relation(id: i64) → ()`
- `list_todo_reminders(filter: &ListFilter) → [TodoReminder]`
- `get_todo_reminder(id: i64) → TodoReminder`
- `create_todo_reminder(input: &TodoReminderCreateInput) → TodoReminder`
- `delete_todo_reminder(id: i64) → ()`
- `list_records_as_json(table: &str) → String` — 通用查询：按表名拉取未删除记录的 JSON 字符串（导出用） 表名经白名单校验后拼入 SQL…
- `create_record_void(table: &str, fields: &serde_json::Map<String, serde_json::Value>) → ()` — 通用创建（无返回值）：逐条导入时使用，单条失败不阻塞整体流程 内部调用 generic_re…
- `business_count(table: &str) → i64` — 通用业务表记录数查询（列表页计数角标；仅适用于有 is_deleted 列的表）
- `search_all(keyword: &str, limit: i32) → GlobalSearchResult` — 全局搜索（2026-09-12 批7 FTS 升级）： - 主路径：查询词 ≥3 字符（tr…
#### 2. `todo_api`（`crates/orbit-core/src/api/todo_api.rs`，首个公开函数 :52，共 21 个公开函数）
语义：待办模块复杂查询 API（Vikunja 化重构）；- 任务详情（含子任务/标签/评论/关系/提醒）
- `get_todo_task_detail(id: i64) → TodoTaskDetail`
- `task_labels_projection() → [TaskLabelsProjection]`
- `task_reminders_projection() → [TaskRemindersProjection]`
- `task_dependency_flags() → [TaskDependencyFlags]`
- `task_description_flags() → [TaskDescriptionFlag]`
- `task_attachment_flags() → [TaskExistenceFlag]`
- `task_open_subtask_flags() → [TaskExistenceFlag]`
- `toggle_todo_subtask_done(subtask_id: i64, done: bool) → ()` — 子任务完成状态切换 + 自动重算父任务 percent_done
- `promote_todo_subtask(subtask_id: i64) → TodoTask` — 子任务转独立任务（单事务；MS To Do Steps→Task 同款语义）： 软删原子任务…
- `recalc_task_percent_done(task_id: i64) → ()` — 重算任务进度（已完成子任务数 / 总子任务数 * 100）
- `update_todo_task_position(id: i64, position: f64) → ()` — 更新任务排序位置（拖拽排序）
- `update_todo_project_sort_order(id: i64, sort_order: f64) → ()` — 更新项目排序位置（拖拽排序）
- `weekday_bit(d: &chrono::DateTime<chrono::Local>) → u32` — 星期几位掩码：bit0=周一 … bit6=周日（chrono weekday() 周一=0…
- `next_repeat_at(base_ms: i64, mode: i32, after: i64, from_ms: i64) → Opt<i64>` — base 的下一次发生时间（> from）；无规则或快进超限（>5000 步）返回 None…
- `?` — next_repeat_at 扩展版（#34 重复规则升级，#72 加每月第 N 个星期 X…
- `plan_next_recurring_instance(task: &TodoTask, now_ms: i64) → Opt<NextInstancePlan>` — 计算下一实例；无规则、无 due 或快进超限返回 None 语义（与桌面端 repeat-t…
- `subtasks_to_clone(subtasks: &[TodoSubtask]) → [(String, String, f64, Opt<String>)]` — 待克隆到新实例的子任务：过滤软删、按「深度 → position」拓扑序（父先于子， M10…
- `complete_todo_task(id: i64) → CompleteTaskResult`
- `duplicate_todo_task(id: i64) → TodoTask` — 复制任务：克隆标题/描述/项目/优先级/状态/截止/开始/收藏/重复规则/子任务（标题+顺序…
- `list_due_reminders(now_ms: i64, window_ms: i64, limit: i64) → [DueReminderRow]` — 到期提醒行（轮询扫描口径统一提取）： `is_deleted=0 AND remind_at…
- `advance_fired_reminder(reminder: &DueReminderRow) → bool` — 到期后的提醒处置（原桌面端前端 JS 续排逻辑下沉引擎，窗口隐藏也照常）： - 持续提醒（G…
#### 3. `project_review_api`（`crates/orbit-core/src/api/project_review_api.rs`，首个公开函数 :46，共 5 个公开函数）
语义：project_review_api — 项目回顾节奏（F1，对标 OmniFocus Review，docs/13 §五 F1）；- **日界**：到期/逾期按本地时区日序号（days since epoch，复用
- `review_due_day_index(project: &TodoProject, today_index: i64) → Opt<i64>` — 计算项目的回顾到期日序号；`None` = 回顾关闭。 纯函数（整数日域，不触库不触「现在」…
- `list_projects_due_for_review(now_ms: i64) → [ProjectReviewStatus]` — 待回顾项目清单：未软删、未归档、周期开启且已到期（到期日 ≤ 今天）， 按逾期天数降序（最久…
- `mark_project_reviewed(project_id: i64) → TodoProject` — 标记项目已回顾：`review_last_at = now`（HLC），并清空暂缓—— 下次…
- `set_project_review_interval(project_id: i64, days: Option<i64>) → TodoProject` — 设置项目回顾周期：`days` 缺失或 ≤0 = 关闭。 - **开启时若从未回顾过**，顺…
- `snooze_project_review(project_id: i64, days: i64, now_ms: i64) → TodoProject` — 暂缓项目回顾：到期推到「今天 + `days` 天」（暂缓日本地零点毫秒落库）。 只推迟不重…
#### 4. `holiday_api`（`crates/orbit-core/src/api/holiday_api.rs`，首个公开函数 :74，共 14 个公开函数）
语义：holiday_api — 中国法定节假日数据层（用户需求：日历视图联网更新节假日）；数据源：timor.tech 免费公益 API `https://timor.tech/api/holiday/year/{y}`，
- `holiday_fetch_year_max(now_year: i32) → i32` — 按年补写的可选上界 = 明年（与 [years_to_fetch] 的 12 月跨年口径一致…
- `subscribe_holiday_progress() → broadcast::Receiver<HolidayProgress>` — 订阅范围补写进度（桌面 emit 泵 / 移动 StreamSink 各订阅一次）
- `?` — 请求取消当前范围补写（幂等；无进行中操作时置位无害，下轮开始即清零）
- `builtin_holidays() → [HolidayInfo]` — 预置节假日（无网络/首装冷启动时日历仍可正确标注的兜底表）。 来源：timor.tech `…
- `builtin_holiday_by_date() → std::collections::HashMap<String, HolidayInfo>` — 预置节假日按 date 索引（未覆盖年份的查询兜底）
- `list_holidays() → [HolidayInfo]`
- `is_holiday_on(date: &str) → Opt<bool>` — 判定某日期是否放假（返回 `Some(true)` 放假 / `Some(false)` 调…
- `holiday_meta() → HolidayMeta` — 读取更新记账
- `should_update_now(last_update_ms: i64, clock: &C) → bool` — 是否应执行自动更新（**每月一次**口径，定时 + 补更判定的唯一口径，纯函数） - `la…
- `update_holidays() → HolidayMeta` — 手动更新：强制拉取（无视记账；网络失败时旧缓存保留并记账失败）
- `auto_update_holidays() → bool` — 调度入口：按 [should_update_now] 判定是否需要更新 返回 `Ok(tru…
- `fetch_holiday_year(year: i32) → HolidayYearOutcome` — 按单年联网补写（设置页「按年份获取」/「更新该年」，AC-E1/E3）。 与 [update…
- `fetch_holiday_range(start: i32, end: i32) → HolidayRangeSummary` — 按年份范围联网补写（设置页「按年份范围获取」）。 两阶段流水线： 1. **分片并发拉取**…
- `set_holiday_auto_enabled(enabled: bool) → ()` — 设置自动更新总开关（关闭后调度器不再联网，仅保留手动与按年补写）
#### 5. `cloud_sync_api`（`crates/orbit-core/src/api/cloud_sync_api.rs`，首个公开函数 :263，共 15 个公开函数）
语义：cloud_sync_api — 云端增量同步高阶 API；在 `cloud_sync::SyncEngine` 之上提供薄壳封装：
- `create_engine(db_pool: SqlitePool, crypto: SyncCryptoService, app_data_dir: &Path, progress_sender: Arc<dyn ProgressSender>) → SyncEngine` — 创建 SyncEngine 实例（使用自定义进度发送器） 桥接层应在应用启动时调用一次，将返…
- `create_engine_noop(db_pool: SqlitePool, crypto: SyncCryptoService, app_data_dir: &Path) → SyncEngine` — 创建 SyncEngine 实例（使用 NoopProgressSender，用于无进度通知…
- `sync_now(engine: &SyncEngine, config: &SyncConfig, origin: SyncOrigin, device_id: &str, attachments_dir: &str) → Result<SyncResult, CloudSyncError>` — 执行完整同步（Push + Pull + 附件） 适用于定时同步场景。若已有同步在运行，返回…
- `push_only(engine: &SyncEngine, config: &SyncConfig, origin: SyncOrigin, device_id: &str, attachments_dir: &str) → Result<SyncResult, CloudSyncError>` — 仅 Push（修改后立即同步场景） 仅推送本地变更到云端，不拉取远端数据。适用于"修改后立即…
- `pull_then_push(engine: &SyncEngine, config: &SyncConfig, origin: SyncOrigin, device_id: &str, attachments_dir: &str) → Result<SyncResult, CloudSyncError>` — 先 Pull 再 Push（启动页场景） 先拉取远端变更合并到本地，再推送本地变更到远端。 …
- `force_sync(engine: &SyncEngine, config: &SyncConfig, origin: SyncOrigin, device_id: &str, attachments_dir: &str, wait_for_idle_ms: u64) → Result<SyncResult, CloudSyncError>` — 强制同步：进入应用与退出应用时使用 ## 与 `sync_now` / `pull_then…
- `cloud_unused_attachments_scan(engine: &SyncEngine, config: &SyncConfig) → Result<CloudUnusedScanResult, String>` — 只读扫描云端孤儿附件 不写库、不 emit 事件（`sys_attachments` 不在同…
- `cloud_orphan_chunks_gc(engine: &SyncEngine, config: &SyncConfig) → Result<OrphanChunkGcResult, String>` — 回收「清单已无引用 + mtime 早于 24h」的孤儿数据分桶（手动触发） 对应 `clo…
- `cloud_unused_attachments_delete(engine: &SyncEngine, config: &SyncConfig, attachments_dir: &str, hashes: Vec<String>, expected_epoch: u64) → Result<CloudUnusedDeleteResult, String>` — 删除云端孤儿附件（整包 + 分片），成功后收尾本地账本 `expected_epoch` 来…
- `get_state(engine: &SyncEngine) → Result<SyncState, CloudSyncError>` — 获取本地同步状态（sync_state.json 内容）
- `is_running(engine: &SyncEngine) → bool` — 检查同步是否正在运行（S5：同步探测，不再阻塞等待锁）
- `rekey_cloud(engine: &SyncEngine, config: &SyncConfig, origin: SyncOrigin, device_id: &str, attachments_dir: &str) → Result<SyncResult, CloudSyncError>` — 用引擎当前内存中的 Data Key 重加密覆盖云端全部数据 调用前置：`crypto` 已…
- `result_to_json(result: &SyncResult) → Result<String, CloudSyncError>` — 将 SyncResult 序列化为 JSON 字符串（供 FRB/Tauri 桥接返回）
- `state_to_json(state: &SyncState) → Result<String, CloudSyncError>` — 将 SyncState 序列化为 JSON 字符串
- `incremental_history(scope: &str, limit: i64) → Result<[crate::models::business::SyncHistory>, CloudSyncError>` — 查询增量同步历史（P1-17 展示面） `scope` 口径： - "incremental…
#### 6. `full_sync_backup_api`（`crates/orbit-core/src/api/full_sync_backup_api.rs`，首个公开函数 :97，共 21 个公开函数）
语义：full_sync_backup_api — 全量同步备份业务编排层；桥接 `full_sync_backup` 核心模块与 `business_api` / `sync_crypto` 服务，
- `export_full_sync_backup(app_data_dir: &Path, svc: &SyncCryptoService, origin: BackupOrigin, cloud_config: Option<EngineSyncConfig>, upload_cloud: bool) → FullSyncBackupResult<ExportResult>` — 导出全量同步备份（融合后的唯一入口） 融合自动备份与手动全量备份： - `origin=Au…
- `engine_config_from_record(record: &SyncConfigRecord) → Opt<EngineSyncConfig>` — 将数据库中的同步配置记录转换为同步引擎配置 - `protocol` 为 `local` 时…
- `get_active_cloud_config_from_db() → FullSyncBackupResult<Opt<EngineSyncConfig>>` — 从数据库读取激活同步配置，并转换为云端备份所需的引擎配置 未配置或仅配置本地同步时返回 `N…
- `upload_backup_bytes(adapter: &dyn SyncAdapter, base_path: &str, bytes: &[u8], filename: &str) → FullSyncBackupResult<String>` — 将备份字节直接上传到云端 云端路径为 `{base_path}/backups/{filen…
- `upload_backup_file(adapter: &dyn SyncAdapter, base_path: &str, local_path: &std::path::Path, total_len: u64, filename: &str) → FullSyncBackupResult<String>` — 从本地文件流式上传备份（M1 云端流式化：不再把整包读进内存） 与 [`upload_bac…
- `list_cloud_backups(adapter: &dyn SyncAdapter, base_path: &str) → FullSyncBackupResult<[RemoteFile>>` — v7: 列出云端备份目录下所有 `.orfullsync` 文件（兼容遗留 `.waitfu…
- `download_cloud_backup(adapter: &dyn SyncAdapter, cloud_path: &str) → FullSyncBackupResult<[u8>>` — v7: 从云端下载指定备份文件 `cloud_path` 为云端完整对象路径（如 `{bas…
- `import_full_sync_backup(svc: &SyncCryptoService, bytes: &[u8], ignore_schema_mismatch: bool) → FullSyncBackupResult<ImportResult>` — 从 `.orfullsync` 文件全量覆盖恢复（兼容遗留 `.waitfullsync`）…
- `peek_full_sync_manifest(svc: &SyncCryptoService, bytes: &[u8]) → FullSyncBackupResult<BackupManifest>` — 读取备份清单（不解密整个 ZIP，仅用于预览） 注意：当前实现仍调用 decode_back…
- `peek_backup_preview(svc: &SyncCryptoService, bytes: &[u8]) → FullSyncBackupResult<BackupPreview>` — 读取备份恢复预览（解密 + 抽样，不写库） 失败场景与 import 一致：未解锁 / 密码…
- `import_full_sync_backup_from_path(svc: &SyncCryptoService, path: &std::path::Path, ignore_schema_mismatch: bool) → FullSyncBackupResult<ImportResult>` — 从**文件路径**导入备份（移动端按路径过桥；v2 全程流式，v1 仍需整包） 与 [`im…
- `peek_backup_preview_from_path(svc: &SyncCryptoService, path: &std::path::Path) → FullSyncBackupResult<BackupPreview>` — 从**文件路径**读取备份恢复预览（移动端按路径过桥） v2 只解预览需要的两张表；v1 仍…
- `peek_full_sync_manifest_from_path(svc: &SyncCryptoService, path: &std::path::Path) → FullSyncBackupResult<BackupManifest>` — 读取备份清单（按路径版；v2 只读 header + 首帧）
- `list_backups(app_data_dir: &Path) → FullSyncBackupResult<[BackupEntry>>` — 列出备份目录下的所有 `.orfullsync` 文件（兼容遗留扩展名）
- `delete_backup(file_path: &Path) → FullSyncBackupResult<()>` — 删除指定备份文件
- `keep_latest_backup(app_data_dir: &Path, keep_file: &Path) → FullSyncBackupResult<[PathBuf>>` — 仅保留最新备份：删除 keep_file 之外的所有备份
- `get_backup_prefs(app_data_dir: &Path) → FullSyncBackupResult<BackupPrefs>` — 读取备份偏好设置
- `save_backup_prefs(app_data_dir: &Path, prefs: &BackupPrefs) → FullSyncBackupResult<()>` — 保存备份偏好设置（含 v4 调度字段） 保存前自动校验调度配置有效性
- `calculate_next_backup(now_ts: i64, prefs: &BackupPrefs) → i64` — 计算下一次备份时间戳（v4 调度器核心入口） 桌面端 Tauri managed state…
- `update_scheduler_state_after_trigger(app_data_dir: &Path, triggered_at: i64) → FullSyncBackupResult<BackupPrefs>` — 更新调度器状态：触发后调用，更新 last_backup_at 与 next_backup_…
- `query_schema_version() → FullSyncBackupResult<i64>` — 查询当前数据库 schema 版本 sqlx::migrate! 在 SQLite 中维护 …
#### 7. `full_sync_backup_v2_api`（`crates/orbit-core/src/api/full_sync_backup_v2_api.rs`，首个公开函数 :35，共 10 个公开函数）
语义：v2_api — 备份 v2 流式导出/导入的编排层；与 v1（`encoder`/`decoder` 全内存整包）并列存在：
- `is_v2_backup(bytes: &[u8]) → bool` — 判断备份字节流是否为 v2（读侧分流用）
- `export_v2_to_file(target: &Path, sync_password: &str, device_id: &str, device_name: Option<String>) → FullSyncBackupResult<(u64, BTreeMap<String, usize>)>` — v2 导出：流式写临时文件后原子重命名 返回 `(文件大小, 各表行数)`。临时文件与目标同…
- `peek_v2_meta(bytes: &[u8], sync_password: &str) → FullSyncBackupResult<V2Meta>` — v2 peek：只读 header + 首帧元数据，不碰正文
- `import_v2_bytes(bytes: &[u8], sync_password: &str, ignore_schema_mismatch: bool) → FullSyncBackupResult<crate::api::full_sync_backup_api::ImportResult>` — v2 导入：逐帧解密 → 逐条写库（同一事务内先 DELETE 再 INSERT） 内存只保…
- `peek_v2_tables(bytes: &[u8], sync_password: &str, wanted: &[&str]) → FullSyncBackupResult<(V2Meta, BTreeMap<String, String>)>` — v2 预览：只解出预览需要的表（默认 tasks + projects），不做整包解压 与 …
- `import_v2_from_path(path: &Path, sync_password: &str, ignore_schema_mismatch: bool) → FullSyncBackupResult<crate::api::full_sync_backup_api::ImportResult>` — v2 从**文件路径**导入（移动端按路径过桥：不再把整包字节跨 FFI 搬运） 与 [`i…
- `is_v2_backup_path(path: &Path) → FullSyncBackupResult<bool>` — 判断文件是否为 v2 容器（只读前 4 字节，不加载整份文件）
- `peek_v2_meta_from_path(path: &Path, sync_password: &str) → FullSyncBackupResult<V2Meta>` — v2 从**文件路径**预览（移动端按路径过桥）
- `peek_v2_tables_from_path(path: &Path, sync_password: &str, wanted: &[&str]) → FullSyncBackupResult<(V2Meta, BTreeMap<String, String>)>` — v2 从**文件路径**预览两张表（移动端恢复确认框用）
- `?` — 确保临时文件在异常路径也被清理（供调用方在 panic/提前 return 时用）
#### 8. `sync_conflict_api`（`crates/orbit-core/src/api/sync_conflict_api.rs`，首个公开函数 :93，共 9 个公开函数）
语义：sync_conflict_api — 冲突败方副本的留档、查看与恢复；LWW 裁决只会留下一个「冲突数」，败方的字段被静默覆盖丢弃：用户既看不到
- `record_title_of(obj: &serde_json::Map<String, serde_json::Value>) → String` — 从整行 JSON 里取一个可读标题（不同表标题列不同：title / name / cont…
- `payload_json_of(obj: &serde_json::Map<String, serde_json::Value>) → String` — 构造整行快照 JSON 字符串（排除 `id` 与 `_table` 路由字段）
- `insert_conflict_in_tx(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, snapshot: &ConflictSnapshot) → Result<(), sqlx::Error>` — 在同一事务内留档一条冲突副本（与合并结果原子；失败不阻断合并，仅记日志）
- `prune_in_tx(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>) → Result<(), sqlx::Error>` — 裁剪超限的最旧记录（同一事务内调用，保证留档上限）
- `list_conflicts(resolution: Option<String>, limit: i64, offset: i64) → [SyncConflict]` — 列出冲突记录（`resolution` 为 None 时不过滤；按时间倒序）
- `count_conflicts(resolution: Option<String>) → i64` — 统计冲突记录数（`resolution` 为 None 时统计全部）——设置页角标用
- `restore_conflict(id: i64) → i64` — 恢复某条冲突的败方内容（发起一次新的本地写入，返回被写回的原行 id）
- `dismiss_conflict(id: i64) → ()` — 忽略某条冲突（不改业务数据，仅标记已处置）
- `clear_conflicts(resolution: Option<String>) → u64` — 清空冲突记录（`resolution` 为 None 时清全部），返回删除条数
#### 9. `csv_import_api`（`crates/orbit-core/src/api/csv_import_api.rs`，首个公开函数 :69，共 12 个公开函数）
语义：CSV 导入 API —— 07 报告「导入迁移路径」的落地；与明文导出（plaintext_export_api）对称的**导入方向**：支持三档预设
- `check_import_bytes(len: usize) → crate::error::CoreResult<()>` — 导入前的字节数预检（桥层在读文件前先拦，省一次整份读入）
- `import_limits() → ImportLimits` — 取当前导入限额（单一来源在 core，双端 UI 不各自硬编码）
- `parse_csv(content: &str) → [[String>]` — 解析 CSV 文本为行列矩阵（去 BOM、跳过空行）。 保留为测试与外部便利入口：内部导入路…
- `map_csv_rows(content: &str, preset: CsvImportPreset) → [CsvImportRow]` — 解析 CSV 内容 → 待导入行（含跳过标记） 头一行必须存在且为表头。Todoist 的非…
- `stream_csv_rows(content: &str, preset: CsvImportPreset, mut on_row: F) → CoreResult<()> where F: FnMut(CsvImportRow) -> CoreResult<()>,` — 逐行映射 CSV / ICS 内容（流式，导入的真实路径）。 与 [`map_csv_row…
- `csv_import_rows(content: &'a str, preset: CsvImportPreset) → CsvImportRows<'a>` — CSV 内容 → 待导入行迭代器（表头已定型的流式入口）。 与 [`stream_csv_r…
- `preview_csv_import(content: &str, preset_key: &str, preview_limit: usize) → CsvImportPreview` — 解析并预览（不写库）：返回全部映射行中的前 `preview_limit` 条 + 全量统计…
- `start_csv_import_job(pool: SqlitePool, content: String, preset_key: String) → String` — 启动一次可取消的导入（后台执行，调用方轮询 [`csv_import_job_status`…
- `csv_import_job_status(job_id: &str) → ImportJobStatus` — 轮询任务状态
- `csv_import_job_cancel(job_id: &str) → ()` — 请求取消任务（行边界生效；已写入的行保留，不做整批回滚）
- `?` — 释放任务条目（调用方在拿到终态后调用，避免任务表滞留）
- `execute_csv_import(content: &str, preset_key: &str) → CsvImportStats` — 执行导入：逐行写入（每行独立成败），项目标题不存在时自动创建 流式实现：解析与写库**交错*…
#### 10. `import_api`（`crates/orbit-core/src/api/import_api.rs`，首个公开函数 :66，共 2 个公开函数）
语义：import_api — 数据导入业务编排；提供 `bulk_import_records` 通用批量导入能力，替代 Dart 侧
- `bulk_import_records(table_name: &str, records_json: String, strategy: &str) → String` — 批量导入记录（通用 upsert + 冲突路由） 在单次调用内遍历所有记录，按 UUID 冲…
- `bulk_import_records_from_values(table_name: &str, records: Vec<Value>, strategy: &str) → String` — 批量导入记录（接受已解析的 Vec<Value>，避免 JSON 字符串序列化/反序列化往返…
#### 11. `ics_import_api`（`crates/orbit-core/src/api/ics_import_api.rs`，首个公开函数 :36，共 3 个公开函数）
语义：ICS 文件导入 API —— D6（只吃 VTODO）；与 ICS 导出（ics_export_api）对称的**导入方向**：把别处（或自家导出）的
- `unfold_ics(content: &str) → [String]` — 行展开：CRLF（容忍裸 LF）后紧跟空格/TAB 的续行拼回上一行。
- `unescape_ics_text(s: &str) → String` — TEXT 反转义（`ics_export_api::escape_ics_text` 的精确…
- `map_ics_rows(content: &str) → [CsvImportRow]` — ICS 内容 → 待导入行（只收 VTODO；VEVENT 等其余组件整块忽略）。
#### 12. `ics_export_api`（`crates/orbit-core/src/api/ics_export_api.rs`，首个公开函数 :86，共 1 个公开函数）
语义：ICS 日历导出 API —— #4 高价值缺口（「数据主权」叙事的输出通道）；local-first 用户的任务常要"输出"到系统日历/其他日历软件订阅：
- `export_ics() → sqlx::Result<IcsExportResult>`
#### 13. `plaintext_export_api`（`crates/orbit-core/src/api/plaintext_export_api.rs`，首个公开函数 :76，共 3 个公开函数）
语义：明文数据导出 API —— 07 报告 #15「数据主权」叙事的落地；与 `.orsync` 加密备份（全量覆盖语义）并列的**明文**导出通道：
- `export_plaintext_json(exclude_deleted: bool) → sqlx::Result<PlaintextExportResult>` — 导出结构化 JSON（全部 8 张业务表；默认排除墓碑行）
- `csv_escape(field: &str) → String` — RFC 4180 CSV 字段转义：含分隔符/引号/换行时加引号并双写引号
- `export_plaintext_csv(exclude_deleted: bool) → sqlx::Result<PlaintextExportResult>`
#### 14. `asset_api`（`crates/orbit-core/src/api/asset_api.rs`，首个公开函数 :68，共 10 个公开函数）
语义：asset_api — 任务附件业务 API（07 排查报告后续批次：附件功能）；附件以 sha256 内容寻址：文件字节写 `{attachments_dir}/{hash}`，元数据入
- `add_task_attachment(attachments_dir: &str, task_id: i64, file_name: &str, mime_type: &str, data: &[u8]) → TaskAttachmentView` — 上传并挂载附件到任务（字节入参：剪贴板/拖放等已在内存里的内容） 幂等：同任务重复挂同 ha…
- `add_task_attachment_from_path(attachments_dir: &str, task_id: i64, file_name: &str, mime_type: &str, source_path: &std::path::Path) → TaskAttachmentView` — 从本地文件流式上传并挂载附件（UI 选文件→挂载的主路径，M3/T1.1） 与 [`add_…
- `get_task_attachments(task_id: i64) → [TaskAttachmentView]`
- `read_task_attachment(attachments_dir: &str, hash: &str) → [u8]` — 读取附件本地文件字节 `is_local_cached = 0`（云端有但本机未拉回）时返回…
- `export_task_attachment(attachments_dir: &str, hash: &str, target_path: &std::path::Path) → i64` — 流式导出附件到指定路径（大文件预览/交给系统程序打开，M3/T1.1） 与 [`read_t…
- `remove_task_attachment(link_id: i64) → ()` — 卸下任务附件（软删关联行） 不直接删二进制与账本：其他任务可能引用同 hash，且本机删除与…
- `enforce_attachment_cache_limit(attachments_dir: &str) → usize` — 磁盘缓存上限执行：超出 MAX_ATTACHMENT_CACHE_BYTES 时 LRU 逐…
- `gc_local_attachments(attachments_dir: &str) → usize`
- `list_unused_attachments() → [UnusedAttachmentView]`
- `delete_unused_attachments(attachments_dir: &str, hashes: &[String]) → usize` — 按 hash 物理删除未使用附件（本地文件 + 账本行；云端对象不删） **执行时复核**：…
#### 15. `trash_api`（`crates/orbit-core/src/api/trash_api.rs`，首个公开函数 :111，共 10 个公开函数）
语义：trash_api — 回收站（用户需求：删除的任务进回收站，保留时间可配，可恢复）；数据层基础：删除 = 软删墓碑行（`generic_repo::soft_delete_by_id` 写
- `get_trash_retention_days() → i64` — 读取保留天数（非法/缺省值回落 DEFAULT_RETENTION_DAYS）
- `set_trash_retention_days(days: i64) → ()` — 设置保留天数（仅接受合法档位：7/30/90/0=永久）
- `trash_meta() → TrashMeta` — 回收站元数据（设置页展示 + 调度判定共用）
- `list_trashed_tasks() → [TodoTask]` — 列出回收站任务（is_deleted=1 且 deleted_at 非空，最近删除的排最前）…
- `restore_todo_task(id: i64) → TodoTask` — 恢复任务：翻转墓碑行回存活态 - 前置校验：行存在且 is_deleted=1（已在回收站）…
- `purge_todo_task(id: i64) → ()` — 彻底删除单个任务（物理 DELETE，含子任务/标签关联/评论/关系/提醒/附件关联一并物理…
- `purge_all_trashed_tasks() → u64` — 清空回收站（物理删除墓碑任务；含各自的子表行） 返回删除的任务数。无墓碑时直接返回 0（不 …
- `should_purge_now(now_ms: i64, last_purge_ms: i64) → bool` — 是否应执行 TTL 清理（每日记账判定的唯一口径，纯函数便于两端复用） - `last_pu…
- `maybe_purge_expired() → PurgeStats` — TTL 清理一次（60s tick 调用；每日最多实际执行一次，见 [should_purg…
- `purge_todo_tasks_before(cutoff_ms: i64) → (u64, u64)` — 物理删除 `deleted_at < cutoff` 的墓碑任务（连带子表行），返回 (清理…
#### 16. `digest_api`（`crates/orbit-core/src/api/digest_api.rs`，首个公开函数 :149，共 7 个公开函数）
语义：digest_api — 每日摘要提醒（对标 TickTick Daily Reminder）；用户需求：每天固定时刻一条汇总提示——「今日 N 项 / 逾期 M 项」。
- `parse_hhmm(raw: &str) → Opt<(i64, i64)>` — 解析 "HH:mm"；非法（格式/越界）返回 None
- `format_hhmm(hour: i64, minute: i64) → String` — 规范化为 "HH:mm"（补零）
- `digest_prefs() → DigestPrefs` — 读取摘要偏好（非法/缺省值逐项回落默认）
- `set_digest_prefs(enabled: bool, hour: i64, minute: i64) → ()` — 设置摘要偏好（hour 0–23 / minute 0–59，越界报错；开关与时刻一次性落库…
- `digest_summary(now_ms: i64) → DigestSummary` — 摘要计数（今日截止 / 逾期 / 今日完成；口径见模块头「日界口径」）
- `summary_body(s: &DigestSummary) → String` — 摘要通知文案（双端共用单一真相源，避免两端各写一份措辞） - 今日与逾期皆 0 → 鼓励语（…
- `take_due_digest(now_ms: i64) → Opt<DigestSummary>` — 到点则取走今日摘要（幂等：同一天最多返回一次 Some） 判定与记账见模块头「每日一次判定」…
#### 17. `day_planner_api`（`crates/orbit-core/src/api/day_planner_api.rs`，首个公开函数 :148，共 5 个公开函数）
语义：day_planner_api — 本地启发式日排程（F3，docs/13 §五 F3，对标 Motion/Reclaim 的；本地可解释替代，ADR 0013）
- `plan_day_slots(tasks: &[PlannerTask], prefs: &DayPlanPrefs, now_minute: i64) → ([PlanSlot>, [UnscheduledTask>)` — 排程纯函数：候选任务 → (已排时段, 未排入)。 排序（docs/13：逾期 → 今日截止…
- `plan_day(prefs: &DayPlanPrefs, now_ms: i64) → DayPlan` — 日排程预览（只读聚合）：从库内归集候选任务 → 分钟域投影 → [plan_day_slot…
- `apply_day_plan(day_start_ms: i64, slots: &[ApplySlotInput]) → ApplyResult` — 阶段二·应用排程（docs/13 F3 方案第 3 条）：把勾选的槽位写入任务—— `my_…
- `get_day_plan_prefs() → DayPlanPrefs` — 读取排程偏好（缺键回落默认；非法 JSON 备份原始值后回落默认） 非法 JSON 不阻断预…
- `set_day_plan_prefs(input: &DayPlanPrefs) → DayPlanPrefs` — 保存排程偏好：逐字段校验钳制后落库，返回**存后生效值**（UI 以此回显）。 - 工作窗：…
#### 18. `stats_api`（`crates/orbit-core/src/api/stats_api.rs`，首个公开函数 :147，共 2 个公开函数）
语义：stats_api — 统计仪表盘（只读聚合，无新增表、不进同步白名单）；口径：以 `done_at`（完成时刻）为唯一事实来源，只统计存活任务
- `aggregate(year: Option<i64>) → StatsAggregate` — 一次性聚合入口（UI 单次调用拿到全部卡片；year 为热力图年份，None = 当前年）
- `stats_overview() → StatsOverview` — 单任务行最小投影（仅供本模块测试构造，功能代码走一次性聚合）
#### 19. `saved_filter_api`（`crates/orbit-core/src/api/saved_filter_api.rs`，首个公开函数 :77，共 4 个公开函数）
语义：saved_filter_api — 保存的筛选器（07 竞品矩阵批次 #35）；对标 Apple Smart List / Tasks.org 可保存过滤器 / Obsidian Presets：
- `list_saved_filters() → [TodoSavedFilter]`
- `create_saved_filter(input: &TodoSavedFilterCreateInput) → TodoSavedFilter` — 创建保存的筛选器
- `update_saved_filter(id: i64, input: &TodoSavedFilterUpdateInput) → TodoSavedFilter` — 更新保存的筛选器
- `delete_saved_filter(id: i64) → ()` — 删除保存的筛选器（软删，随同步白名单走墓碑）
#### 20. `template_api`（`crates/orbit-core/src/api/template_api.rs`，首个公开函数 :65，共 4 个公开函数）
语义：template_api — 任务模板（竞品矩阵高价值缺口；对标 Vikunja Templates /；MS To Do 步骤列表可复用）
- `list_templates() → [TodoTemplate]`
- `create_template(input: &TodoTemplateCreateInput) → TodoTemplate` — 创建模板
- `update_template(id: i64, input: &TodoTemplateUpdateInput) → TodoTemplate` — 更新模板
- `delete_template(id: i64) → ()` — 删除模板（软删，随同步白名单走墓碑）
#### 21. `notification_log_api`（`crates/orbit-core/src/api/notification_log_api.rs`，首个公开函数 :35，共 4 个公开函数）
语义：notification_log_api — 通知历史中心（#5 高价值缺口）；桌面 Windows Toast、退出前注册系统调度，一旦错过或清掉就无处回看；
- `log_notification(kind: &str, task_id: Option<i64>, task_title: &str, reminder_id: Option<i64>, payload: &str) → ()` — 记录一条通知轨迹（kind 见行注释；高频写不 emit 事件）
- `list_notification_log(kind: Option<String>, limit: Option<i64>) → [NotificationLogRow]` — 查询通知历史（created_at 倒序；limit 默认 50 上限 200；kind 可…
- `clear_notification_log() → u64` — 清空通知历史（物理 DELETE；用户主动操作）
- `prune_old(keep_days: i64) → u64` — TTL 清理：删除超过 N 天的日志（30 天口径；boot/低频调用均可）
#### 22. `activity_log_api`（`crates/orbit-core/src/api/activity_log_api.rs`，首个公开函数 :43，共 3 个公开函数）
语义：activity_log_api — 任务操作活动日志（2026-09-12 F6）；对标 Todoist Activity log（免费版仅 1 周、Pro 完整——本地免费提供是差异化）
- `log_activity(task_id: i64, task_title: &str, action: &str, detail_json: &str) → ()` — 记录一条任务操作轨迹（写路径埋点统一入口） INSERT 落库**后**才 emit `to…
- `list_task_activity(task_id: i64, limit: Option<i64>) → [ActivityLogRow]` — 查询单任务活动历史（created_at 倒序；limit 默认 30 上限 100—— 详…
- `prune_old(keep_days: i64) → u64` — TTL 清理（物理 DELETE——本表无软删语义；预留给 db_maintenance 接…
#### 23. `db_maintenance_api`（`crates/orbit-core/src/api/db_maintenance_api.rs`，首个公开函数 :97，共 4 个公开函数）
语义：db_maintenance_api — 数据库维护 API（性能批次：磁盘维护 + 碎片整理）；只读维护路径：不 emit db-change 事件（前端缓存无需失效）、不进同步
- `analyze_plan_stats() → ()` — 全量 `ANALYZE`：把 `sqlite_stat1` 从无到有（或从旧到新）地建起来 …
- `maybe_analyze_plan_stats(min_rows: i64) → bool` — 空闲时补一次查询计划统计：只在「从来没有统计 + 数据已到规模」时真跑 调用时机由壳层决定（…
- `db_maintenance(attachments_dir: &str) → DbMaintenanceResult` — 执行全套数据库维护（设置页「立即维护」入口） 各步独立容错：附件 GC 失败（如目录不可达）…
- `db_maintenance_routine(attachments_dir: &str) → DbMaintenanceResult` — 启动用的轻维护：全套步骤减去 `VACUUM` **为什么启动不做 VACUUM**（P5 …
#### 24. `diagnostics_api`（`crates/orbit-core/src/api/diagnostics_api.rs`，首个公开函数 :55，共 1 个公开函数）
语义：diagnostics — 应用内诊断读数（只读聚合）；内存/性能门禁（`perf-metrics/`）只在仓库侧可用：用户报障时我们没法让他装
- `diagnostics_snapshot(attachments_dir: &str) → DiagnosticsSnapshot` — 采集诊断快照 `attachments_dir` 为空串表示不统计附件缓存（取不到应用数据目…
#### 25. `changelog_api`（`crates/orbit-core/src/api/changelog_api.rs`，首个公开函数 :11，共 1 个公开函数）
语义：changelog — 应用内更新日志只读 API（双端唯一数据源）；- 数据内联在 `models::changelog::data`（编译期静态，**零 DB / 零网络 / 不 emit 事件**），
- `changelog_versions() → [ChangelogVersion]` — 全部已发布版本的更新日志（新版本在前；只读静态数据）
#### 26. `oss_components_api`（`crates/orbit-core/src/api/oss_components_api.rs`，首个公开函数 :11，共 1 个公开函数）
语义：oss_components — 开源组件引用清单只读 API（双端唯一数据源）；- 数据内联在 `models::oss_components::data`（编译期静态，**零 DB / 零网络 / 不 emit 事件**），
- `oss_components() → [OssComponent]` — 全部开源组件（只读静态数据；默认顺序 = 前端 → Rust → Flutter）
#### 27. `update_api`（`crates/orbit-core/src/api/update_api.rs`，首个公开函数 :29，共 2 个公开函数）
语义：应用内「检查更新」只读能力（#107，移动端补齐）；- **只在用户点「检查更新」时发一次请求**——不轮询、不后台定时、不上报设备标识，
- `apk_download_url(version: &str) → String` — 由清单版本号拼 Android APK 直链（纯函数；容忍 `v` 前缀与首尾空白）
- `check_latest_release() → Result<LatestReleaseInfo, String>` — 拉取最新版本清单（只读网络调用，无 DB 写入、不 emit 事件） 不复用 `sync_a…
#### 28. `widget_api`（`crates/orbit-core/src/api/widget_api.rs`，首个公开函数 :44，共 2 个公开函数）
语义：widget_api — Android 桌面小组件数据口（#3 存在感链条）；小组件不进 app 勾任务的两条通道：
- `widget_todo_query(limit: i64) → [WidgetTodoItem]` — 拉小组件快照：今天截止或已逾期的未完成任务（优先级降序、截止升序、id 兜底） 与 B6 角…
- `widget_todo_toggle(id: i64, done: i32) → ()` — 小组件勾选切换：done=0 → 完成全语义；done=1 → 取消复位
#### 29. `dev_seed_api`（`crates/orbit-core/src/api/dev_seed_api.rs`，首个公开函数 :123，共 2 个公开函数）
语义：dev_seed — 测试数据生成（仅测试环境可用）；`pnpm tauri dev` 起来后，手工点几十条任务只够看首屏：翻页续拉、看板列总数、
- `seed_demo_data(plan: &DevSeedPlan) → DevSeedResult` — 生成一份样本库（先清上一批，再写入）。 单事务：任何一步失败都回滚，不留半份数据。
- `clear_demo_data() → DevSeedClearResult` — 只清除测试数据（按 uuid 前缀），不写新数据。


## 8. 持久化布局

### 8.1 数据目录与数据库

| 数据 | 路径/存储 | 证据 | 说明 |
| --- | --- | --- | --- |
| 数据目录（唯一权威） | release：`dirs::data_dir()/cn.wait.orbit`；debug：`cn.wait.orbit.dev`；可被 `data_dir_override.json` 覆盖 | `data_dir.rs:19,24,106-142` | GPUI 启动第一步必须调同一解析函数；开发/发布目录不同 |
| SQLite 库 | `{data_dir}/orbit.db`（SQLCipher 加密或明文） | `db/lifecycle.rs:9-28`（`DB_FILE_NAME`、`db_path`） | 只能经 `init_pool` / `init_pool_unencrypted` 打开；不要自建连接 |
| 主密码元数据 | `{data_dir}/master_auth.json`（salt/hash/加密后的 DB Key） | `db/lifecycle.rs:33`（`master_auth_path`）；`crypto/master_auth.rs:46` | 首次成功解锁会把 v1 升级为 v2（`master_auth.rs:16`） |
| 逻辑时钟 | `cfg_kv` 表（键 `sync_clock_ms`） | `db/clock.rs:24-40,109-130` | 跨重启单调；开库后 `clock::load` 一次 |
| 同步配置（激活态） | DB `sync_configs` 表 | `sync_cmd.rs:1-8`；`cloud_sync_api` | 激活互斥 + `last_synced_at` 记账 |
| 同步配置（松耦合文件） | `{data_dir}/sync_config.enc`（AES-GCM，CEK 来自钥匙串）；旧版明文 `sync_config.json` 只读降级 | `config_enc/storage.rs:11,30-57`；`full_sync_backup_api.rs:509-521` | 备份命名等只读方走这里 |
| 同步密码加密元数据 | `{data_dir}/sync_crypto_meta.json` | `sync_crypto/meta_store.rs:1-21` | 丢失=同步密码需重设 |
| 同步水位 | `{data_dir}/sync_state.json` | `cloud_sync/engine.rs:1037-1101`；`fs_util.rs:3-7` | rekey 会清空强制全量重传；损坏写回退处理 |
| 备份偏好 | `{data_dir}/full_sync_backup_prefs.json` | `full_sync_backup/backup_prefs.rs:1-12` | local_path/keep_latest/调度字段/next_backup_at |
| 备份目录 | 默认 `{data_dir}/backups/`，可被 prefs.local_path 覆盖 | `full_sync_backup/backup_repository.rs:14,32-44` | 文件 `*.orfullsync` |
| 附件内容寻址 | `{data_dir}/attachments/{sha256}`；暂存 `{data_dir}/attachments/incoming` | `asset_cmd.rs:10-26`；`asset_api.rs:3-6,89,190`；`sync_runtime.rs:302` | 写入先落 incoming 再 CAS 迁移；GC 见 §5 附件命令组 |
| 日志 | Windows/Linux：`data_local_dir()/cn.wait.orbit/logs`；macOS：`~/Library/Logs/cn.wait.orbit`；`app_log.log`（4MB×5）+ `crash.log`（1MB 轮转 `.1`） | `lib.rs:50-64`；崩溃日志 `lib.rs:66-116` | GPUI 需自带日志落盘，否则 core 的 `log::info!` 无出口 |
| 窗口状态 | `{data_dir}/.window-state.json` | `data_dir.rs:91-94,129-136` | Tauri 插件产物；GPUI 换自有窗口状态文件 |
| 导入导出临时文件 | 附件 incoming、备份导出临时目录（core 内部原子写）、明文导出/CSV 导入由文件对话框给路径 | `asset_api.rs`、`plaintext_export_api`、`csv_import_api` | GPUI 换 `rfd` 选路径，core 接口不变 |

### 8.2 密钥与主密码

| 材料 | 存储 | 证据 |
| --- | --- | --- |
| 主密码 | **不落盘**；只存 `master_auth.json` 的 salt+hash 与用主密码派生的 DB Key 密文 | `crypto/master_auth.rs:46,137,260`；`crypto_cmd.rs:93-141` |
| DB Key（SQLCipher） | 解锁后仅进程内 `PendingDbKey`（hex），开库 `take` 后丢弃 | `crypto_cmd.rs:21-25,93-141`；`db_cmd.rs:57-75` |
| CEK（配置加密 32B） | 系统钥匙串：`service=orbit.sync-crypto`、`account=config-cek`；缺失时首次自动生成 | `sync_runtime.rs:35-43,123-180` |
| 同步密码缓存 | 钥匙串：`service=orbit.sync-crypto`、`account=sync-password`；`cache/read/clear` 三函数 | `sync_runtime.rs:198-250` |
| 同步 Data Key | 由同步密码经 PBKDF2（600k）派生，核心管理；`sync_crypto_upgrade_v2` 迁移 v2 格式 | `sync_crypto/service.rs`；`sync_crypto_cmd.rs` |

### 8.3 设置存储分工

- **SQLite `cfg_kv`（本机偏好，不同步）**：`day_plan_prefs`、`digest_enabled`/`digest_time`/`digest_last_day`、`holiday_auto_enabled`/`holiday_last_update_ms`/`holiday_failure_count`/`holiday_last_attempt_ms`、`trash_retention_days`/`trash_last_purge_ms`、`sync_clock_ms`（`day_planner_api.rs:439-470`、`digest_api.rs:9`、`holiday_api`、`trash_api`、`db/clock.rs:40`）。
- **数据目录 JSON**：备份偏好（§8.1）、窗口状态。
- **localStorage（纯前端视图态，21 键）**：`theme_mode`、`color_palette`、`custom_palette_accent`、`custom_themes`、`current_custom_theme_id`、`font_family`、`font_size_level`、`font_weight_level`、`todo_view_mode`、`todo_sidebar_ungrouped_after`、`todo_sort_key`、`todo_sort_dir`、`todo_hide_done`、`todo_calendar_date_field`、`todo_capacity_budget_minutes`、`todo_constant_interval_default`、`todo_desc_preview_enabled`、`todo_desc_preview_delay`、`todo_planned_collapsed`、`todo_section_collapsed`、`orbit.sidebar.manualCollapsed`、`orbit.tray.closeHinted`（`apps/desktop-tauri/src` 全仓 grep）。
- GPUI 迁移：这些键**没有进入 core**，需要新建 `UiPrefsStore`（推荐 `{data_dir}/ui_prefs.json`，原子写 + 版本号），否则换壳即丢用户视图态；`orbit.tray.closeHinted` 可随托盘提示一起删。

## 9. GPUI 服务层设计建议

### 9.1 模块划分（建议 crate 路径）

```text
apps/desktop-gpui/src/
├── main.rs                 // GPUI Application 装配：窗口、托盘、全局快捷键、主题
├── service/
│   ├── mod.rs              // OrbitService：唯一业务门面（Arc<Self>）
│   ├── db.rs               // DbState 状态机 + pool 生命周期 + 事件泵
│   ├── auth.rs             // 主密码 / PendingDbKey / 钥匙串（CEK、同步密码）
│   ├── sync.rs             // SyncService：引擎单例、执行、进度、事件
│   ├── backup.rs           // 备份/恢复/偏好（含后台调度）
│   ├── events.rs           // EventBus → broadcast → GPUI 前台派发
│   └── prefs.rs            // cfg_kv 偏好 + ui_prefs.json
├── jobs/                   // 5 个调度器（tokio interval，逻辑从 src-tauri 平移）
├── ui/                     // GPUI Kit 组件/视图（消费 service，不直接触 pool）
└── platform/               // 托盘、通知、自启、单实例、窗口材质
```

`OrbitService` 的公开面直接对应 §5 命令表（一个方法一条命令），返回 core 类型；视图层禁止拿 `SqlitePool`。这样 §5 的 186 条映射可以逐条机械替换为 `service.xxx(...)`。

**共享 crate 抽取建议**：上表 `service/` 建议先落在桌面 GPUI 壳内（`apps/desktop-gpui`），但按下面的边界切成两类——纯编排（DB 生命周期、钥匙串、同步引擎单例、事件泵、5 个调度器）与 core 之间没有 WebView 依赖，可以抽成独立 crate（如 `crates/orbit-runtime`），供桌面 GPUI 与移动 FRB 共用；平台相关部分（托盘、通知、窗口、自启、文件对话框）留在各壳。是否现在抽，取决于移动端是否也要换掉 FRB 壳内重复的调度器/钥匙串代码：双端目前各写一份（移动端 `OrbitBridge` 背后有同类逻辑），抽取收益在第二次实现时最大；若 GPUI 迁移期间移动端不动，先留在桌面壳内、保持模块边界清晰即可。

### 9.2 线程 / 执行器模型（关键决策）

约束：`orbit-core` 全部是 `async fn` 且内部用 `sqlx`（要求 **tokio reactor**），而 GPUI 自带的 `background_executor` 是 smol 系执行器，**不能**直接跑 sqlx（缺 tokio IO/time driver，`SqlitePool` 的 connect/acquire 会 panic 或挂起）。推荐：

1. **单一 tokio 多线程 Runtime**（`tokio::runtime::Builder::new_multi_thread()`，2–4 worker）由 `OrbitService` 持有；`SqlitePool` 只在该 runtime 内创建和使用。
2. **GPUI 前台单线程**只做渲染与状态消费；需要数据时调用 `service.method()`，service 内部 `runtime.spawn(async move { core::api::fn(&pool, ...).await })`，把结果通过 **`async_channel`/`oneshot`** 送回；这类 channel 的 future 与执行器无关，可安全地在 `cx.spawn`/`cx.background_executor().spawn` 中 await。
3. 禁止在 GPUI 前台线程 `block_on` tokio（会与窗口事件循环互等；Tauri 侧 `single_instance_guard` 记录的卡死就是同类死锁的教训，见 `single_instance_guard.rs:1-30`）。
4. 批量/长任务（同步、备份、CSV 导入、附件 GC）只在 tokio 侧跑，进度经 `ProgressSender` trait 的实现发到 channel，前台按 30–60Hz 合并刷新。
5. 定时器用 `tokio::time::interval` 替代 Tauri `async_runtime::spawn + sleep`，逐字平移 5 个调度器的 tick 体；「DB 未就绪静默跳过」改为读 `DbState`（`notification_scheduler.rs` tick、`sync_scheduler.rs:51-60` 同款语义）。

代码骨架（设计示意，不是实现）：

```rust
// service 内：tokio runtime + pool
let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;

// 视图层调用：返回可被 GPUI 执行器 await 的 future
pub async fn todo_tasks_list(&self, filter: ListFilter) -> Result<Vec<TodoTaskListItem>, CoreError> {
    let pool = self.pool().await?;                 // DbState::Ready 才给 pool
    let (tx, rx) = futures::channel::oneshot::channel();
    self.rt.spawn(async move { let _ = tx.send(todo_api::list_todo_tasks(&pool, &filter).await); });
    rx.await.unwrap()
}
```

### 9.3 事件泵替代

- 现状：`EVENT_BUS` → `db_cmd.rs:114-135` 的独立 task → `emit("db-change", lite_change)`；前端 150ms 合并（`events.ts:50-101`）。
- GPUI：`OrbitService::start_event_pump(cx)` 订阅 `EVENT_BUS`，把 `{table, op}` 推进 `async_channel`；前台 task 用 `smol::Timer::after(150ms)` 做同样合并后 `cx.update_entity`。`table:"*"` 哨兵必须保留（备份恢复/`Lagged` 全量失效）。
- 同步事件：`sync-finished`/`sync-progress`/`sync-config-changed`/`sync-key-mismatch` 从「Tauri emit」改为 service 内部 `tokio::sync::broadcast` 或回调注册；GPUI 视图订阅后自更新。`ProgressSender` 是 core 定义的 trait（`sync_runtime.rs:103-115` 是其 Tauri 实现），GPUI 只需另写一个实现，core 不用改。
- 提醒/备份/节假日守卫：事件 + 系统通知双通道原样保留；`todo_reminder:open` 的「延迟 2s 等窗口出现」在 GPUI 可直接 `WindowHandle::activate` 后路由。

### 9.4 平台能力替代表

| 现状（Tauri 插件/代码） | 证据 | GPUI 侧建议 |
| --- | --- | --- |
| 托盘 + 菜单（`tray-icon` 底层） | `tray.rs:218-260` | `tray-icon` + `muda`（同一底层 crate）；菜单动作仍走 service 回调 |
| 系统通知（notify-rust 直发 + action 按钮） | `notification_scheduler.rs:1-45` | 保留 `notify-rust`（已是直接依赖，支持三平台 action） |
| 全局快捷键 | `lib.rs:263` | `global-hotkey` crate，或 GPUI 自带 action 绑定（需确认 GPUI Kit 版本能力） |
| Mica 材质 | `mica_cmd.rs:261-288` | Windows 11 `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)`；GPUI 窗口句柄可取 HWND |
| 窗口回收（隐藏 5 分钟销毁 WebView） | `window_recycler.rs:1-40` | **可整体删除**：GPUI 无 WebView 内存，隐藏窗口的常驻成本极低；保留托盘驻留语义即可 |
| WebView2 降档 | `webview_low_power.rs:1-25` | 删除 |
| 单实例 + 启动看门狗 | `single_instance_guard.rs:1-30` | `single-instance` crate（同名底层）；看门狗可简化 |
| 自启（`--hidden`） | `lib.rs:283-287` | `auto-launch` crate；`startup_launched_hidden` 探针删除 |
| 更新器 | `lib.rs:271` | 保留 Tauri updater crate 或换 `self_update`；更新 UI 属 GPUI 视图 |
| 文件对话框 | `lib.rs:247`（tauri-plugin-dialog） | `rfd`（与 GPUI 同生态） |
| 日志插件 | `lib.rs:336-357` | `tracing`/`log` + `tracing-appender`，输出目录同上 |
| 崩溃留痕 | `lib.rs:66-116` | 保留同一 `crash.log` 轮转实现（纯 std） |

### 9.5 迁移分期建议

- **P0（可跑）**：`OrbitService` + DbState 状态机 + 事件泵 + 主密码/钥匙串 + 项目/任务/标签/子任务 CRUD（§5 的 R1 大头）。
- **P1（可用）**：统计、筛选器、模板、回收站、附件、CSV/明文导出、任务提醒（先只做前端口 toast，系统通知随后）。
- **P2（同步域）**：SyncCrypto + SyncService + 云同步 + 全量备份 + 冲突副本 + 调度器（这部分逻辑最重，建议后置，按 §6 整组平移）。
- **P3（平台与体验）**：托盘、全局快捷键、更新器、节假日联网、摘要通知、perf 标记。
- 验收口径：每阶段用同一份 186 条命令映射做覆盖勾选（§5 表格可当 checklist），core 侧 `cargo test` 不动。

## 10. 未确认点（≤5）

1. **命令数 139 vs 186**：任务卡写「约 139 个 `commands::` 引用」，实测 `invoke_handler` 注册 186 条（`lib.rs:479-718`，其中 2 条宏生成）。本手册按 186 写；若 139 指某个旧版本或去重后的逻辑命令数，需要产品确认以哪个为准。
2. **两条宏生成命令的签名**：`business_cmd.rs` 的 `impl_cmd_get_by_uuid!` 生成的 `todo_projects_get_by_uuid` / `todo_tasks_get_by_uuid` 没有独立 `#[tauri::command]` 行，参数/返回按宏展开推断（UUID 字符串 → 实体），GPUI 落地时需以宏定义为准复核。
3. **`sync-progress` payload 字段**：壳层注释只说是 tagged `SyncProgress`（`sync_runtime.rs:103-115`），未逐一与 `tauri.ts` 的类型核对；GPUI 若要做进度条需读 `cloud_sync/progress.rs` 定义。
4. **备份偏好加密降级路径**：`full_sync_backup_api` 读偏好时优先全局加密存储、失败回落明文 JSON（`full_sync_backup_api.rs:509-521`）；GPUI 必须在启动最早期注册 `EncryptedConfigStorage`（`config_enc/registry.rs:14-30`），否则会把旧加密偏好当不存在并生成新默认值。此顺序约束建议在迁移首日就写进启动清单。
5. **RBI/调度器线程模型的细节**：本手册建议用 tokio 多线程 runtime，但 GPUI Kit 版本是否已暴露 `background_executor` 绑定 tokio 的扩展、以及 `notify-rust` 阻塞线程与 GPUI 退出流程的配合，需要在目标 GPUI 版本上实测后定稿。

---

统计：186 条命令 / 29 个 core api 模块 / 222 个公开函数 / 15 个桥接事件 / 42 条壳层编排命令；证据全部来自当前 HEAD 的 `grep -n`/`sed -n` 实测。
