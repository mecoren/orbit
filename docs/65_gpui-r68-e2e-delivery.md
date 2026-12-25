# 65 GPUI R68 端到端交付：功能对齐 / UI 优化 / 性能优化（2026-12-25）

> 目标：按「功能对齐 → UI 优化 → 性能优化」三阶段推进 `apps/desktop-gpui`，每阶段独立分支、逐节点验证，完成后立即 `--no-ff` 合并 `main` 并推送，保持主分支始终可运行。
> 基准：功能以 `apps/desktop-tauri` 为唯一基准；UI 保持 GPUI 现有核心设计语言与几何基线；性能以 `perf-metrics/gpui-scorecard.mjs` / `gpui-gate.mjs` 与真机探针为证据。
> 依赖基线：`gpui =0.3.0`、`gpui-kit =1.1.0`（2026-12-25 查 crates.io 稀疏索引均为最新发布版本，无预发布/更新版本可用）。

## 0. 基线（2026-12-25）

- 远端 `main` 已同步（`fd3b38a4`），无其它本地/远端分支可合并，工作区干净。
- `cargo check --bins --examples --offline` 0；`pure_logic` **190 passed**。
- 静态门禁：`gpui-style-audit` 108/108、`gpui-parity` 138 共享 / 23·15 白名单、`ui-entry-parity`、`parity-report` 14/14、`gpui-scorecard --self-test`、`gpui-gate --gate` 14 项全绿。

## 阶段一 · 功能对齐（Tauri 唯一基准）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| F1 | 今日条提示与容量语义对齐 Tauri `today-strip.tsx`：新增纯函数 `logic::capacity_tooltip(load, budget)`（over「已超出每日容量，考虑顺延部分任务或延长预算」/ tight「接近每日容量上限」/ 其余「今日排程量按未完成任务的预计时长合计（未设时长不计）」）；`today_strip` 为「今日已达成」与容量提示接 `ui::tooltip::trigger`（今日已达成 →「今天完成的任务数（本地日界）」）；今日达成数字按 `done > 0` 取 `ok` 成功色；预算输入补 `aria_label("每日容量预算（分钟）")` | 三条 tooltip 与 Tauri 逐字同文；纯函数单测覆盖 unknown/ok/tight/over | `pure_logic` 新增用例；check/clippy/fmt 0；`gpui-style-audit` 绿 | 40min |
| F2 | Tauri↔GPUI 功能面深度复核：自动提取 Tauri 桌面待办用户可见中文文案与 GPUI 源码做差集，逐条归因（已覆盖/等价变体/文案差异/缺口）；复核设置 14 分区、详情 8 区块、日历五档、看板五档、批量条、回收站、同步/备份/更新 | 差集 88 条逐条归因表落本文件；发现缺口当场补齐；无未处置功能缺口 | `gpui-parity` / `ui-entry-parity` / `parity-report` 全绿；审计表落盘 | 40min |

## 阶段二 · UI 优化（核心设计语言内）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| U1 | 月历日格圆点/溢出计数自适应：新增纯函数 `logic::calendar_day_dots_plan(total)`（≤4 全点；5–99 2 点 + `+N`；100–999 1 点 + `+N`；≥1000 只显 `+N`），`calendar_day_dots` 按计划渲染且 `+N` 不收缩 | 修复高密度日（20k 夹具每日 2000 条）`+1996` 被日格裁成 `+19` 并与相邻日叠压的缺陷；溢出计数始终完整 | `pure_logic` 新增用例；check/clippy/fmt 0；`check-geometry` OK；`visual-baseline` 6/6 | 45min |
| U2 | 侧栏「未分组」行操作钮零占位：分诊按钮由行内常驻（20px + gap）改为绝对定位悬浮（hover 显现，点击 `stop_propagation` 保留），不再挤压标题 | 默认态完整显示「未分组」而非「未…」；悬停分诊可用、aria 不变 | 目检截图；`visual-baseline` 6/6；`ui_behavior` 回归 | 30min |
| U3 | 卡头完成计数与进度线对齐 Tauri `task-panel.tsx`：可见已完成行 = 0 时不再显示「已完成 0」噪声；完成进度线悬停提示「已完成 X / Y」 | 与 Tauri 语义一致；完成视图仍显示「共 N 条」；进度线提示可达且有 aria | check/clippy/fmt 0；截图目检；`visual-baseline` 6/6 | 30min |

## 阶段三 · 性能优化（本壳可控热路径）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| P1 | 搜索索引槽位化压缩：`TaskSearchIndex` posting 由 `Vec<i64>` 改 `Vec<u32>` 槽位，索引内部维护 `slot_for_index` / `index_for_slot` / 空闲槽；`build` / `insert_task` / `remove_task` / `replace_task` 及 `swap_remove` 搬移全量维护；`matching_indices` 直接经槽位映射快照下标并排序，结果与全量扫描同序；`approx_bytes` 同步口径；构建期复用 grams 临时缓冲 | 100k `searchIndexBytes` 18.49MB → ~10MB 级、`searchIndexBuildMs` 下降；`searchIndexSpeedup` 保持 ≥1000× 门禁 | `pure_logic` 语义 + 本地增删改/搬移对拍；`workflow` 对拍；`gpui-scorecard --check --gate`；源码守卫绿 | 70min |
| P2 | 性能复采与门禁回写：release `examples/scorecard` 1000/20k/100k；静态/到屏复验；`gpui-scorecard-baselines.json` 回写 measured | 全部性能门禁绿、读数落盘 | `gpui-scorecard --record` + `--gate`；`gpui-gate --gate` | 40min |

## 验证门禁（每阶段与终验）

```bash
cmd //c "build_gpui.bat check --bins --examples --offline"
cmd //c "build_gpui.bat clippy --lib --offline -- -D warnings"
cmd //c "build_gpui.bat test --offline --test pure_logic --test workflow"
node ../../perf-metrics/gpui-parity.mjs && node ../../perf-metrics/gpui-style-audit.mjs
node ../../perf-metrics/gpui-scorecard.mjs --self-test && node ../../perf-metrics/gpui-scorecard.mjs --gate
node scripts/parity-report.mjs
```

到屏（Windows 本机 GUI 会话）：`scripts/check-geometry.mjs`、`scripts/visual-baseline.ps1`、`scripts/e2e-smoke.ps1`。

## 提交与合并策略

- 阶段一分支 `gpui/r68-phase1-parity` → 校验后 `--no-ff` 合并 `main` → 推送。
- 阶段二分支 `gpui/r68-phase2-ui` → 校验后合并 `main` → 推送。
- 阶段三分支 `gpui/r68-phase3-perf` → 校验后合并 `main` → 推送。
- 收口文档、CHANGELOG、docs 索引与终验读数单独提交并推送。

## 阶段一 · 落地与审计（2026-12-25）

### F1 今日条提示与容量语义（已落地）

- `logic::capacity_tooltip(load, budget)` 纯函数：over →「已超出每日容量，考虑顺延部分任务或延长预算」、tight →「接近每日容量上限」、其余（unknown/ok）→「今日排程量按未完成任务的预计时长合计（未设时长不计）」，与 Tauri `today-strip.tsx` 三段 TooltipContent 逐字同文。
- `app/todo_page.rs::today_strip`：「今日已达成」整段挂 `ui::tooltip::trigger`（「今天完成的任务数（本地日界）」），数字在 `done > 0` 时取 `p.ok` 成功色并加粗（Tauri 同行口径）；容量提示挂三段动态 tooltip；预算输入补 `accessibility_id("capacity-input")` + `aria_label("每日容量预算（分钟）")`（placeholder `480` 既有）。
- 调用点 `card_header` 与 `calendar_card` 同步传入 `cx`；日期/清单/看板/矩阵/日历五档共用同一今日条。
- 验证：`pure_logic` **190 passed**（`capacity_hint_matches_tauri_wording` 扩展 5 条 tooltip 断言）；check / clippy / fmt 0；`gpui-style-audit` 108/108、`gpui-parity` 138/23/15、`ui-entry-parity`、`parity-report` 14/14。

### F2 Tauri↔GPUI 功能面深度复核

方法：提取 `apps/desktop-tauri/src/features/todo/desktop/*.tsx` 中全部含中文的用户可见字符串，与 `apps/desktop-gpui/src/**/*.rs` 做差集（88 条），逐条在 GPUI 源码定位等价实现并归因：

| 域 | Tauri 差异条目（代表） | GPUI 现状 | 结论 |
| --- | --- | --- | --- |
| 今日条 | 「接近每日容量上限」「每日容量预算（分钟）」 | 本阶段 F1 补 tooltip 三段 + aria_label | ✅ 本轮补齐 |
| 日历/年视图 | 拖改期 toast 描述（原时刻已保留/开始时刻与时长已更新/原为截止倒推块）、节假日已更新、`M月d日 EEEE` 格式串、休/班 aria 后缀 | `calendar_view.rs` 拖拽提交同时写 start/due/duration 并提示；节假日徽标与 2026 年视图在位；`format` 串为 date-fns 语法 | ✅ 等价 |
| 看板/表格/列表 | 「Ctrl+Z 可撤销」、批量失败前缀、表格批量条「设为高优先级/改期…/移入未分组」、顺延逾期失败/无可顺延 | `app/cards.rs` 共享批量条含优先级/改期（今天/明天/下周一/清除）/移动项目/标签/复制；`app.rs::rollover_overdue` 同句「没有逾期任务可顺延」与逐条容错 | ✅ 等价 |
| 任务面板 | 「正在加载更多…」「向下滚动加载更多/更早」 | GPUI 全量快照 + 虚拟窗，无分页加载条（架构等价） | ✅ 等价 |
| 详情/新建/子任务 | 描述占位「补充背景、验收标准或参考链接…」、重复间隔天数/末个、提到顶层/转独立任务/删除子任务、持续提醒开关、评论/附件/同步提示、新建标签占位 | `views/detail.rs` 全 8 区块 + 活动/附件/持续提醒/子任务 lift·promote·delete；`views/repeat_editor.rs` 日间隔与月第 N 个/末个；`views/create.rs` 描述双态 5000 上限与标签回车创建 | ✅ 等价（文案变体） |
| 分诊/周回顾/规划/回顾/筛选/标签 | 排期与清除、归入其他项目、本轮汇总、周回顾三组处置、作息字段、暂缓一周/周期、筛选占位/提示、标签占位 | `views/triage.rs`（1-9 项目 / T/M/N/P/D / Backspace 撤销 / 汇总）、`weekly_review.rs`（顺延/排期/动一动）、`plan_day.rs`（作息/粒度/兜底）、`review.rs`（暂缓 7 天/周期）、`saved_filter.rs`、`label_manager.rs` | ✅ 等价（文案变体） |
| 统计/侧栏/外壳/回收站/工具栏 | 近 7 天完成、只有空格、侧栏导航、顶层（不分组）、全部状态/全部优先级/排序与筛选、保留期说明、5 秒撤销 | `views/stats.rs` 含近 7 天与今日状态；`sidebar.rs` 顶层项目树；`chrome.rs` 状态/优先级筛选菜单；`trash_view.rs`/`writes.rs` 保留期与 5 秒撤销 | ✅ 等价 |
| 快速添加/项目 | 创建任务失败、任务已创建但提醒设置失败 | `app.rs::submit_quick_add` 同句 toast、在途锁、标签/提醒独立失败不回滚 | ✅ 已覆盖 |

结论：差集内无整块功能域缺失；唯一实质差异（今日条悬停说明与 aria）已由 F1 补齐。复核同时确认设置 14 分区 / 顶层 5 路由 / 详情 8 区块 / 日历五档 / 看板五档 / 批量条 / 回收站 / 同步备份更新齐备，`ui-entry-parity` 与 `gpui-parity` 全绿。

## 阶段二 · 落地与验证（2026-12-26）

### U1 月历日格圆点/溢出计数自适应（已落地）

- `logic::calendar_day_dots_plan(total)` 纯函数：0 → 0 点；1–4 → 全点；5–99 → 2 点 + `+N`；100–999 → 1 点 + `+N`；≥1000 → 仅 `+N`。
- `calendar_day_dots` 按方案渲染，`+N` 补 `flex_shrink_0 + whitespace_nowrap`，修复高密度日（20k 夹具单日 2000 条）`+1996` 被日格裁成 `+19` 并与相邻日叠压。
- 测试：`pure_logic::calendar_day_dots_plan_degrades_dots_so_overflow_label_fits` 覆盖分档边界与「圆点数 + 溢出数 = 总数」不变量。

### U2 侧栏「未分组」行操作钮零占位（已落地）

- 分诊按钮改为绝对定位悬浮（行悬停显形、计数让位淡出、`stop_propagation` 保留），默认态完整显示「未分组」不再被 20px 按钮 + gap 挤成「未…」；补 Tauri 同款提示「分诊未分组（逐条决定归属）」与 `aria_label("分诊未分组")`。

### U3 卡头完成计数与进度线对齐 Tauri（已落地）

- 可见已完成行 = 0 时不再显示「已完成 0」噪声；已完成视图仍显示「共 N 条」。
- 完成进度线改 `tooltip::trigger_styled` 包裹，悬停提示「已完成 X / Y」并带 `aria_label`（与 Tauri `task-panel.tsx` 逐字同文）；「已完成 N」标签同步挂同文提示。

### U4 窄窗详情栏改右缘覆盖抽屉（已落地）

- `theme::details_overlay_mode(viewport_width, nav_width, details_width)`：内容区可用宽（视口 − 侧栏 − 外边距 12×2 − 列间距 10 − 详情宽）低于 `CONTENT_MIN_WIDTH_WITH_DETAILS = 620` 时返回 true；900 最小窗（侧栏展开/自动收起 rail 两种）下详情栏由内联挤压改为右缘覆盖抽屉，列表保持完整列宽（Tauri 窄窗 Sheet 同口径）；宽窗保持内联 348 栏。
- 回归：`pure_logic::details_overlay_mode_switches_to_drawer_below_min_content_width` 覆盖宽窗/临界（1186 内联、1185 覆盖）/900 最小窗/详情关闭；视觉基线经 `visual-baseline.ps1 -Record` 按脚本重录（900×600 两场景为预期布局变化，其余 4 场景 dHash 0–1）。

### 阶段二验证读数

- `cargo fmt --check` 0；`build_gpui.bat check --bins --examples --offline` 0；`clippy --lib -- -D warnings` 0。
- `pure_logic` **192 passed**、`workflow` **4 passed**、`ui_behavior`（`--features ui-test`）**6 passed**。
- `gpui-parity`、`gpui-style-audit` 108/108、`parity-report` 14/14、`gpui-scorecard --self-test` 全绿。
- 到屏：`check-geometry.mjs` OK ×2；`visual-baseline.ps1` **6/6**（重录后复验全 0 距离）；`e2e-smoke.ps1` **21/21**。

## 阶段三 · 落地与验证（2026-12-26）

### P1 搜索索引槽位化压缩（已落地）

- `TaskSearchIndex` posting 由 `Vec<i64>`（task id）改 `Vec<u32>` 槽位，索引内部维护 `slot_for_index`（快照下标 → 槽位）/ `index_for_slot`（槽位 → 快照下标）/ `free_slots`（空闲槽复用）/ `NO_INDEX` 占位。
- 全量维护：`build` 建立线性映射；`insert_task` 复用空闲槽或追加槽位；`remove_task(task, snapshot_index)` 按 `swap_remove` 语义摘除并把末行槽位只改映射不重写 posting；`replace_task(old, new, snapshot_index)` 原地换文本（同文本零开销跳过）；`service.rs` 三处本地写路径传快照下标接线。
- `matching_indices(tasks, query)` 去掉 `task_by_id` 哈希查找，经 `index_for_slot` 直接映射快照下标并按升序返回（与全量扫描同序）；`build_list_projection_indexed` / `queries.rs` / `scorecard.rs` / `workflow.rs` 调用面同步收口。
- `approx_bytes` 同步计入 u32 posting + 双向映射 + 空闲槽容量；构建期 `task_grams_into` 复用 `lower` / `grams` 临时缓冲，避免 10 万条任务逐条分配。
- 测试：`pure_logic` 193（原增量用例改 `swap_remove` 对拍 + 新增 `search_index_slot_compaction_tracks_swap_remove_reuse_and_order` 覆盖搬移/尾删/空槽复用/原地替换/连续增删改全量对拍与升序断言）；`workflow` 4（本地补丁↔整快照索引查询对拍）；`gpui-scorecard.mjs` 源码守卫新增 `HashMap<u64, Vec<u32>>` / `slot_for_index` / `index_for_slot` / `free_slots` / `task_grams_into` 必需项并禁止 `Vec<i64>` 回流。

### P2 性能复采与门禁回写（已落地）

- release `examples/scorecard` 实测 1000 / 20000 / 100000 三档并 `--check --gate` 通过，`--record` 回写 `perf-metrics/gpui-scorecard-baselines.json`（新增 `$r68Phase3` 备注）。
- 对比基线（R67 记录 → R68 实测）：

| 指标 | 1000 | 20000 | 100000 |
| --- | --- | --- | --- |
| `searchIndexBytes` | 201,600 → **114,488**（−43.2%） | 3,828,648 → **2,076,972**（−45.8%） | 19,389,688 → **10,484,692**（−45.9%） |
| `searchIndexBuildMs` | 1.996 → **1.191** | 36.86 → **17.309** | 196.224 → **101.441** |
| `searchIndexQueryMs` | 0.00057 → 0.00056 | 0.000569 → 0.000583 | 0.000535 → 0.000718 |
| `searchIndexSpeedup`（查询 vs 全量扫描） | 161× | **3,053×**（门槛 ≥1000×） | **19,345×**（门槛 ≥1000×） |

- 其余写路径/视图门禁保持通过：`viewBindSpeedup` 20k 723,300× / 100k 6,513,200×、`localCreate` / `localDelete` / `statsAfterToggle` / `summaryAfterWrite` 均 ≥1000×；`searchIndexQueryAllocBytes` 恒 40B。
- 工具链复查（2026-12-26）：crates.io 稀疏索引 `gpui` 最新发布 `0.3.0`（2026-12-09）、`gpui-kit` 最新发布 `1.1.0`（2026-12-21），无更新预发布版本；`Cargo.toml` 锁定 `=0.3.0` / `=1.1.0` 为当前互联网最新版（Arke 使用的 `gpui-pre 0.3.14` 为独立预发布快照包，与 `gpui-kit 1.1.0` 依赖的官方 `gpui 0.3.0` 不兼容，按 `docs/20` 上游维护策略继续锁定官方最新发布版；Argus 几何/材质/动效基线沿用并保持校验）。

### 阶段三验证读数（终验）

- `cargo fmt --check` 0；`build_gpui.bat check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0。
- `pure_logic` **193 passed**、`workflow` **4 passed**、`ui_behavior`（`--features ui-test`）**6 passed**。
- `gpui-parity`、`gpui-style-audit` **108/108**、`parity-report` **14/14**、`ui-entry-parity`、`gpui-gate --gate`（14 项）、`gpui-scorecard --self-test` / `--gate`、`audit-unbounded --gate`（0 违规）全绿。
- 到屏（release 重打后）：`check-geometry.mjs` OK；`visual-baseline.ps1` **6/6**（全 0 距离）；`e2e-smoke.ps1` **21/21**。

## 提交与合并记录

- 阶段一：`e82734e1`（`gpui/r68-phase1-parity`）→ `93e2e304` 合并 main。
- 阶段二：`01e47895`（`gpui/r68-phase2-ui`）→ `b8e16f3e` 合并 main；并入 `origin/main` 并发提交后推送 `87648ea4`。
- 阶段三：`gpui/r68-phase3-perf`（P1 + P2 实测回写）→ 提交后 `--no-ff` 合并 main 并推送。
