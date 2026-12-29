# 74 Rune 三线 1000× 升级（2026-12-29）

> 目标：先拉取并合并最新 `main`；对 `apps/desktop-rune` 的 **UI 表现力 / 功能覆盖 / 运行时性能** 三线按 GPUI R66/R67 已确立口径升级；
> 每个独立大步骤从 `main` 开分支、门禁通过后立即提交并 `--no-ff` 合并回 `main`。
> “1000×”口径沿用 docs/63/64：对可复算的写后派生路径设 ≥1000× 硬门禁（耗时比 + 分配字节比 + 源码守卫）；UI 表现力与功能覆盖用覆盖清单、静态审计、测试与到屏基线验收，不把不可测标量包装成倍数。

## 1. 基线与流程

- 主线同步：`git fetch origin --prune`；`origin/main` 为本地 `main` 的祖先（本地领先 1 篇文档提交），`git pull --ff-only origin main` 报告 `Already up to date`，无冲突可合并。
- 基线测试：`cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **281 passed / 0 failed**（17.39s）。
- 本机构建环境：Windows 复用 `apps/desktop-gpui/target/debug/build/openssl-sys/.../install`（`OPENSSL_DIR` + `OPENSSL_NO_VENDOR=1` + `OPENSSL_STATIC=1`）与仓库内 `target/tmp` 作为 `TEMP/TMP`。
- 并发会话 WIP（GPUI/Tauri/Rune spinner 主题、`ui/widgets.rs` 等）全程保留不纳入本批提交；本批只动 `apps/desktop-rune/{logic,service,state}.rs`、`examples/scorecard.rs`、`perf-metrics/rune-scorecard*`、文档与 CHANGELOG。

## 2. 步骤一（运行时 A）：本地写路径 O(1) 化与增量派生

分支 `rune/1000x-step1-local-write`。

- **增量计数/今日条原语**（`logic.rs`）：新增 `TaskCountFact` / `TaskCountDelta` / `task_count_delta`（旧值扣减、新值累加，零堆分配，覆盖 done/undone/today/week/favorite/myday/planned/ungrouped/project_undone 与今日条 `done_today`/`load_minutes`）与 `refresh_task_ref`（单行刷新 `TaskRef`，标题/状态/截止未变复用既有 `Arc`，字段不变零分配）。
- **Snapshot 写路径**（`service.rs`）：
  - `recompute_counts` 保留为全量兜底并在装载时初始化 `counts_valid` + `today_load`；`apply_count_delta` 按差量 O(1) 维护计数与今日条（`project_undone` 归零即摘除，与全量口径逐字段一致）。
  - `patch_from_detail` / `patch_tasks_from_details` / `patch_and_upsert_details` / `patch_and_remove_details` / `upsert_from_detail` 全部改为增量计数，不再每次写后全表 `recompute_counts`。
  - 新增/批量恢复/批量标签等走全量重建，保留正确性兜底；`remove_tasks` 改为 `remove_tasks_tracked`：`task_by_id` O(1) 定位 + `tasks.swap_remove` + 搬移行下标修正 + 增量计数，返回被摘除旧下标序列供壳层派生缓存同步（删除不再 `retain` 全表搬移/重建 `task_by_id`）。
  - `Snapshot` 新增 `counts_valid` / `today_load` 字段：装载时一次初始化，写路径差量维护；`recompute_counts` 作为首次/手工快照兜底并同步今日条。
- **State 派生层**（`state.rs`）：
  - 新增 `base_dirty_ids` / `base_needs_full` / `count_dirty` 三个队列：`apply_detail_patch` / `apply_details_patch` 只登记脏任务 id，`rebuild_rows` 用 `refresh_task_ref` 原地刷新脏行（先释放 `task_refs` 对 `base_refs` 的共享引用，`Rc::make_mut` 不整表克隆）；`apply_detail_remove` 按 `remove_tasks_tracked` 返回的下标序列在 `base_refs` 上做同序 `swap_remove` 并同步下标；新增/批量恢复/跨日/重载自动回落全量重建；项目域 patch 直接同步 `base_gen`（TaskRef 只存 project id，不重扫 100k）。
  - `task_mut` 乐观字段写前记录旧 `TaskCountFact`，`rebuild_rows` 入口 `flush_count_dirty` 统一按差量结算计数与今日条；`today_load_cache` 直接取 `Snapshot.today_load`，不再每次重建全表扫 `logic::today_load`。
- **时钟快路径**（`logic.rs`）：`now_ms` 改直读 `SystemTime`（不再经 `chrono::Local::now()`）；`local_today_zero` 增加 250ms 线程本地缓存并在当日最后 500ms 主动失效（跨午夜精确重算），消除 Windows 本地时区解析的固定开销。
- **记分板与门禁**：新增 `apps/desktop-rune/examples/scorecard.rs`（无窗口、自定义 `GlobalAlloc`、`dev_seed_api` 夹具、A/B 均摊消除时间片抖动）、`perf-metrics/rune-scorecard.mjs`（`--gate/--self-test/--check/--record` + 源码守卫）与 `perf-metrics/rune-scorecard-baselines.json`；`Cargo.toml` 新增 `[profile.scorecard]`（继承 release 但关闭 LTO/放开并行 codegen，增量重编译约 13s）；CI `perf-gate` 增挂 Rune 记分板门禁与自检。
- **实测读数（scorecard profile，Windows 11，1000/20000/100000 夹具）**：

| 指标 | 20000 | 100000 | 对冻结基线倍率 |
| --- | ---: | ---: | --- |
| 单任务详情 patch `localPatchMs`（增量计数） | 0.003413ms | 0.003356ms | 100k **1,710.8×**（基线 5.7414ms；20k 132.6×） |
| 本地删除 `localDeleteMs`（swap_remove + 增量） | 0.003297ms | 0.003893ms | 100k **5,637.3×**（基线 21.946ms；20k 842×） |
| 写后摘要刷新 `summaryDeltaMs` | 0.000021ms | 0.000021ms | 42,228× / 275,376×（对全表 `recompute_counts` 0.8868 / 5.7829ms） |
| 视图基线行单行刷新 `taskRefRefreshMs` | 0.000034ms | 0.000037ms | 2,619,155× / 11,479,562×（对整表 `build_task_refs` 89.05 / 424.74ms） |
| 单行刷新分配 `taskRefRefreshAllocBytes` | 0B | 0B | 7,359,492× / 36,621,228×（对整表 7.36MB / 36.62MB） |

- **门禁**：`node perf-metrics/rune-scorecard.mjs --gate` → `RUNE_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` → `RUNE_SCORECARD_SELFTEST_OK`。硬门禁：`summaryAfterWriteSpeedup ≥1000×`（20k/100k）、`taskRefRefreshSpeedup` 与 `taskRefRefreshAllocRatio ≥1000×`（20k/100k）、`localPatchSpeedup ≥1000×`（100k）、`localDeleteSpeedup ≥1000×`（100k）；源码守卫禁止写路径回退 `recompute_counts`/`retain`/整表 `build_task_refs` 并锁定增量接线。
- **边界**：`localPatch`/`localDelete` 的分配字节本身为常数（261→282B / 68B），相对基线不是 1000× 级；20k 的 `localDeleteSpeedup` 842×、`localPatchSpeedup` 133×（常数开销占比高于 100k），仅 100k 进入 ≥1000× 硬门禁；全量兜底仍保留给首次 `counts_valid=false` 的手工快照与批量恢复/完成撤销路径。

## 3. 步骤二（运行时 B）：关键词倒排索引与统计写后增量

（待回填）

## 4. 步骤三（UI 表现力）：弹簧/方向转场与完成反馈

（待回填）

## 5. 步骤四（功能覆盖）：对齐 GPUI 最新能力面

（待回填）

## 6. 终验与门禁

（待回填）
