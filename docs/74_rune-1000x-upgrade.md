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
| 单任务详情 patch `localPatchMs`（增量计数） | 0.003325ms | 0.003395ms | 100k **1,840.7×**（基线 6.2492ms；20k 181.3×） |
| 本地删除 `localDeleteMs`（swap_remove + 增量） | 0.003345ms | 0.003513ms | 100k **7,216.5×**（基线 25.352ms；20k 1,158×） |
| 写后摘要刷新 `summaryDeltaMs` | 0.000020ms | 0.000022ms | 48,275× / 298,127×（对全表 `recompute_counts` 0.9655 / 6.5588ms） |
| 视图基线行单行刷新 `taskRefRefreshMs` | 0.000039ms | 0.000048ms | 3,152,862× / 12,869,729×（对整表 `build_task_refs` 122.96 / 617.75ms） |
| 单行刷新分配 `taskRefRefreshAllocBytes` | 0B | 0B | 7,359,492× / 36,621,228×（对整表 7.36MB / 36.62MB） |

- **门禁**：`node perf-metrics/rune-scorecard.mjs --gate` → `RUNE_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` → `RUNE_SCORECARD_SELFTEST_OK`。硬门禁：`summaryAfterWriteSpeedup ≥1000×`（20k/100k）、`taskRefRefreshSpeedup` 与 `taskRefRefreshAllocRatio ≥1000×`（20k/100k）、`localPatchSpeedup ≥1000×`（100k）、`localDeleteSpeedup ≥1000×`（100k）；源码守卫禁止写路径回退 `recompute_counts`/`retain`/整表 `build_task_refs` 并锁定增量接线。
- **边界**：`localPatch`/`localDelete` 的分配字节本身为常数（261→282B / 68B），相对基线不是 1000× 级；20k 的 `localDeleteSpeedup`/`localPatchSpeedup` 受常数开销占比影响（本轮 1,158× / 181×、前次并发负载轮 842× / 133×），仅 100k 进入 ≥1000× 硬门禁；全量兜底仍保留给首次 `counts_valid=false` 的手工快照与批量恢复/完成撤销路径。

## 3. 步骤二（运行时 B）：关键词倒排索引与统计写后增量

分支 `rune/1000x-step2-search-stats`。

- **关键词倒排索引**（新增 `src/search_index.rs`，对齐 GPUI 槽位化压缩口径）：title + description 小写字符二元组（`u64` 键、轻量 `GramHasher`）→ `u32` 槽位 posting；`slot_for_index` / `index_for_slot` 双向映射 + `free_slots` 复用；查询取最稀有二元组候选后用 `logic::contains_ci`（新增，零分配 ASCII 快路径 + 无大小写映射中文直查 + Unicode 兜底）精确校验，结果按快照下标升序；1 字符返回 `None` 回落全量扫描。
- **Snapshot 接入**（`service.rs`）：新增 `search_index: Option<Box<TaskSearchIndex>>` 懒构建（首次 ≥2 字符搜索才付费）；`search_matching_indices` 入口；`apply_detail_row` 以旧/新标题描述增量替换（`replace_task_texts`），`remove_tasks_tracked` 按同 `swap_remove` 语义 `remove_task` 维护槽位映射，首位插入（新建/恢复/批量 upsert）与 `retain` 摘除路径丢弃索引下次搜索懒重建。
- **列表投影接入**（`state.rs::rebuild_rows`）：≥2 字符关键词直接取索引候选下标构建 `task_refs`（与标签反查候选同路），不再整表 `description_keyword_hits` + 逐行 title contains；1 字符/空关键词仍走原全量扫描；`build_rows` 对索引候选传空关键词避免二次过滤（语义逐项等价）。
- **统计写后增量**（`service.rs` + `state.rs`）：新增 `service::stats_aggregate_with_index`（core `aggregate_with_index`）与 `State.stats_index`；`Msg::Stats` 携带 `(StatsAggregate, StatsIndex)`；所有本地任务写路径（单条/批量 patch、upsert、删除、完成合并/撤销）在变更前采集 `StatsTaskFact`、变更后生成 `StatsTaskChange`（附项目元数据）调用 `StatsIndex::apply_task_change`，成功后推进 `stats_gen` 让派生缓存失效；`apply_task_change` 返回 false（跨日/缺项目元数据/年份窗口不匹配）或项目域 patch 时丢弃统计缓存并在统计页打开状态下自动重拉；整快照替换时同步失效并在 `Msg::Snapshot` 自动补拉。
- **记分板与门禁**：`examples/scorecard.rs` 新增关键词全量扫描基线 vs 索引查询、索引构建耗时/内存、统计整库聚合 vs 增量写后应用；`rune-scorecard.mjs` 源码守卫扩展至 `search_index.rs` 槽位压缩实现、Snapshot 索引接线、State 关键词候选与统计增量接线；baseline 新增硬门禁。
- **实测读数（scorecard profile，1000/20000/100000 夹具）**：

| 指标 | 20000 | 100000 | 对全量基线倍率 |
| --- | ---: | ---: | --- |
| 关键词全量扫描 `searchScanMs`（title+desc 零分配） | 4.5372ms | 25.9258ms | — |
| 索引查询 `searchIndexQueryMs` | 0.001074ms | 0.000683ms | **4,224.6×** / **37,958.7×** |
| 索引构建 `searchIndexBuildMs`（一次性） | 35.23ms | 191.81ms | 上限阈值 100/500ms |
| 索引常驻 `searchIndexBytes` | 2,076,972B | 10,484,692B | 上限阈值 16/64MiB |
| 查询分配 `searchIndexQueryAllocBytes` | 40B | 40B | 上限阈值 64KiB |
| 统计整库聚合 `statsAggregateMs` | 20.315ms | 1,079.04ms | — |
| 统计写后增量 `statsAfterToggleMs` | 0.013153ms | 0.048595ms | **1,544.5×** / **22,204.7×** |
| 统计写后分配 `statsAfterToggleAllocBytes` | 0B | 0B | **2,083,858×** / **7,989,866×**（分配比，对聚合 2.08/7.99MB） |

- **门禁**：`rune-scorecard --gate` → `RUNE_SCORECARD_OK`；`--self-test` → `RUNE_SCORECARD_SELFTEST_OK`。硬门禁：`searchIndexSpeedup ≥1000×`（20k/100k）、`statsAfterToggleSpeedup` 与 `statsAfterToggleAllocRatio ≥1000×`（20k/100k）；构建耗时/常驻内存/查询分配均有 max 阈值。
- **测试**：`search_index::tests` 新增 2 例（全量语义等价 UniCode/大小写/跨字段、增量维护含 swap_remove 与重建对拍）；`service::tests` 新增 2 例（懒构建 + 标题/描述替换 + 删除增量维护；stats 增量聚合与整库重算 JSON 等价）；`cargo test --lib` **290 passed / 0 failed**；clippy `-D warnings` / rustfmt 0。
- **边界**：索引懒构建（未搜索会话零启动/内存成本）；1 字符关键词回落全量扫描；`apply_detail_row` 在索引已存在时复制旧标题/描述做 posting 回摘；统计增量只覆盖本地任务写路径，整快照重载/导入/同步与项目域变化走显式失效重拉。

## 4. 步骤三（UI 表现力）：弹簧/方向转场与完成反馈

分支 `rune/1000x-step3-motion`。

- **动效纯函数原语**（`theme.rs`，对齐 GPUI R67/R68）：`MotionDirection`（Forward/Backward + `from_ranks`）、`spring_progress`（ζ=0.72、ω=8 阻尼弹簧阶跃，过冲约 3.7% 有界，端点精确 0/1）、`spring_slide_offset` / `slide_only_offset`、`pop_scale`（1→约 1.13→1）、`flash_opacity`、`reveal_progress` / `reveal_running`；时长常量 `REVEAL_SECS=0.28` / `CALENDAR_REVEAL_SECS=0.18` / `COMPLETION_FLASH_SECS=0.22`。
- **视图切换方向感知揭示**：`State::set_view_mode` 统一入口按 `ViewMode::ALL` 序号计算方向并记录 `view_switch_dir/at`；`todo_page` 内容区按 `view_reveal_offset()` 施加 280ms 弹簧横移（`transform_matrix` 12px 方向滑入）；分段按钮、命令面板 `view_*`/`view_cycle`、`Ctrl+Tab` 循环全部改走该入口；`poll` 在揭示/完成窗口内续帧（结束后零开销）。
- **日历方向翻页**：新增 `State::calendar_nav(dir)`（月/周/年/议程偏移 + 方向记录），前后翻页按钮与 `calendar_wheel_step` 统一走该入口；`calendar-card` 按 `calendar_reveal_offset()` 180ms 弹簧横移；「今天」回跳清方向即时落位。
- **完成反馈**：`toggle_complete` 标记完成时记录 `recent_completion=(id, anim_t)`；列表行 220ms 浅底淡出（`completion_flash` → `flash_opacity` 叠加 accent 14%）+ 勾选框 `completion_pop_scale` 围绕中心弹跳（`transform_matrix` 中心校正）；取消完成清空；减弱动效下提示/缩放/揭示全部归零（`reduced_motion` 闸门贯穿 State 与 `poll`）。
- **测试与审计**：新增 `theme::motion_fn_tests::spring_direction_and_completion_primitives` 与 `state::state_cache_tests::motion_reveal_and_completion_feedback_primitives`；`rune-style-audit` 新增 8 项动效原语/接线守卫（弹簧参数、方向枚举、纯函数、入口统一、视图/日历揭示、完成反馈、poll 续帧），**129/129 → 137/137**。
- **验证**：`cargo test --lib` **292 passed / 0 failed**；clippy `-D warnings` / rustfmt 0；`RUNE_STYLE_AUDIT_OK（137/137）`。

## 5. 步骤四（功能覆盖）：视图选项浮层与键盘闭环

分支 `rune/1000x-step4-view-options`。

- **状态与键盘闭环**：新增 `VIEW_OPTIONS_FOCUS_COUNT = 10`（布局 5 + 密度 3 + 隐藏已完成 1 + 显示详情 1）与 `view_options_open/selected`；`State::{open_view_options, close_view_options, move_view_options, activate_view_option, activate_selected_view_option}` 实现循环上下移动与激活——布局档选后收起并走 `set_view_mode` 方向揭示，密度/隐藏已完成/显示详情保持展开便于连调；`on_key` 在浮层打开时截断其余快捷键，`Esc` 关闭、`Enter` 应用、`↑/↓` 循环、`Home/End` 首尾落位。
- **入口**：页头「更多」（`open_page_menu`）新增「视图选项…」项；全局快捷键 `Ctrl+Shift+V` 打开；`SHORTCUT_GROUPS` 快捷键手册补录条目。
- **浮层 UI**（`app.rs::view_options_modal` + `view_option_row`）：接入 `views::dialogs::modal_root` 居中卡片（360 宽、标题「视图选项」+ 键盘提示），分段标题「布局 / 界面密度 / 显示」；每行当前档主题色 MEDIUM + 行尾勾选，键盘选中行 `accent_soft` 底 + 1px accent 描边，支持鼠标点击与键盘同一状态路径；浮层作为模态层随 `s.view_options_open` 压入 `modal_layers`（共享 167ms 退场动效）。
- **审计与测试**：`rune-style-audit` 新增 4 项守卫（状态原语、键盘闭环、渲染入口、行样式），**137/137 → 141/141**；新增 `state::state_cache_tests::view_options_keyboard_closed_loop_primitives`（循环移动、聚焦当前布局档、密度/隐藏/详情保持展开、布局收起与方向揭示）。
- **验证**：`cargo test --lib` **293 passed / 0 failed**；clippy `-D warnings` / rustfmt 0；`RUNE_STYLE_AUDIT_OK（141/141）`。

## 6. 终验与门禁

### 6.1 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时 A：本地写路径 O(1)/增量 + 记分板 | `rune/1000x-step1-local-write` | `61cd3911` | `fea30fae` |
| 二 运行时 B：关键词倒排索引 + 统计写后增量 | `rune/1000x-step2-search-stats` | `77b0f776` | `fea60fc5` |
| 三 UI 表现力：弹簧方向转场 + 完成反馈 | `rune/1000x-step3-motion` | `d6ac9de3` | `e7fdbf83` |
| 四 功能覆盖：视图选项浮层 + 键盘闭环 | `rune/1000x-step4-view-options` | `5d098b59` | `ddde5b4f` |
| 五 收口：文档/索引/门禁/账本 + 测试 clippy 收口 | `main` | 见终验提交 | — |

> 并发会话提交 `8687c35e`（四壳 HyperOS 加载指示修复）与 `612297aa` / `89bb1bd0`（设置「关于」迁入独立关于页，含 Rune 设置 13 分区）经同一工作区先后进入提交链，随步骤四合并后 `main` 一并包含；并发未提交 WIP 全程未纳入本批提交。

### 6.2 终验证据（main @ 收口前）

- **格式 / 静态**：`cargo check --all-targets --features tooling --offline --config .cargo/local.toml` **EXIT=0**；`cargo clippy --all-targets --features tooling --offline --config .cargo/local.toml -- -D warnings` **0 警告/0 错误**；`rustfmt --edition 2024 --check` 覆盖本批改动文件全绿（全仓 `cargo fmt -- --check` 仅余并发 HyperOS 提交 `src/ui/widgets.rs` 一处排版差异，非本批引入、未擅自改写并发文件）。
- **单测**：`cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **293 passed / 0 failed ×2**（提交基线；工作区含并发新增 1 例时 294 passed；基线 281，新增 12 例：增量计数/单行刷新/时钟、搜索索引 2、统计增量、搜索索引接线、动效 2、视图选项 1）。
- **性能记分板（scorecard profile，1000/20000/100000 夹具）**：`node perf-metrics/rune-scorecard.mjs --gate` → `RUNE_SCORECARD_OK`；`--self-test` → `RUNE_SCORECARD_SELFTEST_OK`；`--check apps/desktop-rune/target/tmp/rune-scorecard.json --datasets 1000,20000,100000 --gate` → `RUNE_SCORECARD_OK`。最终冻结基线（20k / 100k）：`localPatchSpeedup` 1,840.7×（100k）、`localDeleteSpeedup` 7,216.5×（100k）、`summaryAfterWriteSpeedup` 48,275× / 298,127×、`taskRefRefreshSpeedup` 3,152,862× / 12,869,729×、`taskRefRefreshAllocRatio` 7,359,492× / 36,621,228×、`searchIndexSpeedup` 4,224.6× / 37,958.7×、`statsAfterToggleSpeedup` 1,544.5× / 22,204.7×、`statsAfterToggleAllocRatio` 2,083,858× / 7,989,866×。
- **静态/跨壳门禁**：`rune-style-audit` **141/141**；`rune-parity` **RUNE_PARITY_OK**（白名单登记 `stats_api::aggregate_with_index`）；`ui-entry-parity` **OK**（13/13/13，随并发设置关于迁出）；`cross-shell-geometry` **OK**；`audit-unbounded --gate` 0 命中；`rune-gate --gate` **20 项**；`oss-parity --gate` 通过；`bridge-parity` 通过。
- **边界（如实登记）**：未推送 `origin/main`（按用户要求完成本地提交并合入 `main`；本轮结束时 `main` 领先 `origin/main`）；未重采 Rune 真机截图/到屏几何（UI 表现力以纯函数/状态语义测试 + 风格审计 141 项 + 既有几何基线守卫验收）；未重打 release exe/NSIS（`[profile.scorecard]` 仅用于记分板，生产包体流程未改）；`searchIndexQueryMs` 在 1000 数据集为 337×、`statsAfterToggleSpeedup` 1000 数据集 357×，均低于 1000× 故不进入小数据集硬门禁（20k/100k 均 ≥1000×）。
