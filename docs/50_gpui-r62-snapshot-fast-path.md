# 50 GPUI R62 首屏快照高速只读通道——池连接原始句柄 + 定长列序解码（2026-12-24）

> **范围**：`crates/orbit-core`（`db/snapshot_fast.rs`、`api/business_api.rs`、`api/todo_api.rs`）与
> `apps/desktop-gpui`（`service.rs` 快照装配）。目标：压掉启动/刷新的快照查询与任务投影耗时，
> 延续 R61「以可复算指标逼近数量级提升、不虚报」口径（不宣称字面 1000×）。

## 一、审计与根因

R61 启动 trace（release，20k 夹具 `perf-20k-fresh`，同机同夹具单跑基线）：

| 分点 | 耗时 |
| --- | --- |
| `snapshot_queries_start` 754 → `snapshot_queries_done` 1062 | **308ms** |
| `boot_enter` 727 → `snapshot_ready` 1066 / `phase_ready` 1068 | **341ms** |
| 数据到达后首帧 render | 10,523µs |

分项探针（临时 `examples/probe_snapshot`，已清理）实测 19,601 条任务：

| 路径 | 耗时 |
| --- | --- |
| `list_todo_tasks_with_description`（`sqlx::query_as` + `FromRow` 逐列按名查找） | **149.6–241.1ms** |
| `sqlx::query(...).fetch_all` 19 列后用下标 `try_get` 重解码 | 153.8–155.9ms |
| 仅 `SELECT id` 标量 | 44.8ms |
| `libsqlite3-sys` 原始 FFI（固定列序 + 直接读取） | 57.3–86.5ms（debug 示例档） |
| `task_labels_projection`（6,534 组） | **39.7–51.7ms** |

根因不是 SQLite 执行（同库 SQL `count(*)` 包裹 3ms），而是 sqlx 逐行通道 + 逐列按名解码/克隆的固定成本；
标签投影同源。`sqlx::sqlite::SqliteConnection::lock_handle()` 提供官方支持的安全直连入口：借出连接池中
**已认证**（明文/SQLCipher 均复用池连接密钥与 PRAGMA）的 `sqlite3*` 句柄，持锁期间工作线程不再发起 FFI。

## 二、实现

- **新增 `crates/orbit-core/src/db/snapshot_fast.rs`**：
  - `list_tasks_snapshot_default(pool, limit)`：与 `list_with_description` 默认过滤逐字同形 SQL
    （`is_deleted = 0` + 归档项目排除 + `ORDER BY updated_at DESC LIMIT ? OFFSET 0`），
    经 `pool.acquire()` → `lock_handle()` → `as_raw_handle()` 直接 `sqlite3_prepare_v2/step/column_*`，
    按 `LIST_COLUMNS_TASKS` 固定列序 0..18 解码 `TodoTaskListItem`；语句 RAII `finalize`；
    任何 prepare/bind/step/UTF-8 错误返回 `Err`（调用方回落通用通道）。
  - `read_task_labels_projection(pool)`：同法读取 `todo_task_labels ⋈ todo_labels` 投影（4 列定长解码 + 单遍分组）。
  - 3 个单测：`fast_snapshot_matches_generic_query`（1/2/10/100 上限逐行 JSON 等价，覆盖全部可空列、
    归档项目排除、软删行、Unicode 标题/描述、同 `updated_at` 并列）、`fast_snapshot_keeps_connection_usable`
    （借出归还后 sqlx 语句缓存与查询正常）、`fast_labels_match_generic_query`（含软删关联过滤 + 多标签顺序）。
- **`business_api::list_todo_tasks_snapshot_fast(pool, limit)`**：对外入口；`gpui-parity` 的 `GPUI_ONLY`
  登记第 14 项（GPUI 首屏/刷新快照专用，失败回落 `list_todo_tasks_with_description` → 138/23/**14**）。
- **`todo_api::task_labels_projection`**：先走高速通道，失败记告警并回落 `task_labels_projection_generic`（原实现保留为基准与兜底）。
- **GPUI `service::load_snapshot`**：任务主查询走 `list_todo_tasks_snapshot_fast`（`tokio::spawn` 独立任务，
  避免同步解码阻塞同轮 `tokio::join!` 的辅助查询发射）；任何 `Err` / join 失败回落原查询，不静默丢行。

## 三、复测结果

### 3.1 debug 分项探针（`target/debug/examples/probe_snapshot`，已清理，同机同夹具）

| 指标 | 改动前 | 改动后 | 倍数 |
| --- | --- | --- | --- |
| `boot_dir`（建池 + 12 路查询 + 后处理） | 413.8ms | **88.9ms** | **约 4.65×** |
| 任务查询（通用 `query_as` vs 快通道） | 149.6–169.2ms | **26.3–27.1ms** | **约 5.6×** |
| `load_snapshot`（含标签投影） | 259.9–287.8ms | **61.7–65.3ms** | **约 4.2×** |

### 3.2 release 启动 trace（新 exe，`ORBIT_STARTUP_TRACE=1`，3 跑）

| 分点 | R61 基线（旧 exe 单跑） | 本轮新 exe（3 跑） |
| --- | --- | --- |
| `snapshot_queries_start → done` | 308ms | **52–65ms**（713→775 / 607→660 / 727→792） |
| `boot_enter → phase_ready` | 341ms | **66–80ms** |
| 数据到达后首帧 render | 10,523µs | **2,099–2,776µs** |

> 说明：旧 exe 基线为当日早先同条件单跑（`docs/49` 之前记录）；新 exe 为 3 跑范围。`first_frame`
> 是窗口出现时刻（数据异步装载），本次消除的是数据就绪/首屏可交互前的等待，不冒充 `first_frame` 下降。

### 3.3 产物

- release `orbit-gpui.exe` **38,113,792 B** sha256 `93e8271aa48e676104e3f76c134bc71c5865f739256e4573926bd85a648f71bc`
  （构建于 `rustfmt` 重排之前，语义等价；NSIS 未重打，沿用 R61 包体）。

## 四、验证

- `cargo test -p orbit-core --lib`（`TEMP/TMP` 指到仓库 `target/tmp`，本机 `%TEMP%` 对测试子进程拒写的既有环境边界）：
  **999 passed / 0 failed**（含新增 3 例）。
- GPUI：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0；
  `pure_logic` **171**；`workflow` **3**；`ui_behavior` **6**。
- 到屏：release `e2e-smoke` **21/21** `E2E_SMOKE_OK`。
- 静态门禁：`gpui-parity` 138/23/**14**；`gpui-style-audit` **100/100**；`parity-report` **14/14**；
  `gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 命中。
- 复跑命令：
  - `cargo test --offline -p orbit-core --lib`（本机需先设 `TEMP/TMP` 到仓库 `target/tmp`）
  - `cmd //c "apps\\desktop-gpui\\build_gpui.bat test --test pure_logic --test workflow --offline"`
  - `cmd //c "apps\\desktop-gpui\\build_gpui.bat test --features ui-test --test ui_behavior --offline"`
  - `cd apps/desktop-gpui && powershell -File scripts/e2e-smoke.ps1`
  - 启动 trace：`ORBIT_DATA_DIR=<20k 夹具> ORBIT_STARTUP_TRACE=1 ORBIT_FRAME_TRACE=1 ORBIT_OPAQUE_WINDOW=1 target/release/orbit-gpui.exe`

## 五、遗留与边界

1. NSIS 安装包未重打（本轮只改数据读取路径；下一次发版/打包流程统一重打并回填指纹）。
2. 其他快照查询（`task_open_subtask_flags` 约 11ms、`task_reminders_projection` 约 3ms）未走快通道；当前 `load_snapshot` 总耗时已降至 62ms 级。
3. `first_frame`（窗口出现）由 gpui 平台初始化主导（`gpui_init_done` 约 342ms），不在本轮范围；数据就绪已从约 1.07s 提前至约 0.78s。
4. 既有机型边界沿用（非 Windows 真机、读屏/多屏、签名升级链等）。
