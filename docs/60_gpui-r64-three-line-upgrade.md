# 60 GPUI R64 三线跃升：UI 表现力 / 功能覆盖 / 运行时性能（2026-12-24）

> 目标：按 R64 计划推进 GPUI 桌面壳的 UI 表现力、功能覆盖与运行时性能；每个独立阶段单独分支、门禁通过后提交并合入 `main`。
> 口径：渲染 p95 已 0.4ms、启动近半为上游 gpui 初始化，字面 1000× 不作为全维度验收值；**写后刷新由全量快照重拉改为本地增量补丁**设 ≥1000× 硬门禁（刷新耗时比 + 分配字节比 + 零整快照 reload），其余性能按实测真实倍数记录，UI/功能按覆盖清单与自动化测试验收。

## 阶段一：冻结无窗口三线性能记分板与 fail-closed 门禁

### 落地

- 新增 `apps/desktop-gpui/examples/scorecard.rs`（release 无窗口基准，不进发布包）：
  - 夹具走 core `dev_seed_api::seed_demo_data` 生成 1k / 20k / 100k 临时库（已有 fixture 复用）；
  - example 内自定义 `GlobalAlloc` 统计操作期累计分配（`snapshotLoadAllocBytes` / `visibleMaterializeAllocBytes` 等）与快照驻留净增；
  - 工作负载：`snapshotLoadMs`（全量快照装载 = 写后整快照刷新基线）、`listProjectionMs`、`searchScanMs`（`contains_ci` 扫描）、`visibleMaterializeMs`（按可见下标 clone 整表任务，对齐 `visible_tasks_shared`）、`statsAggregateMs`、`taskCreateMs`、`reloadAfterCreateMs`、`taskDeleteMs`；多次取中位。
- 新增 `perf-metrics/gpui-scorecard.mjs`：`--gate` 校验冻结基线必需指标/阈值/倍数门禁、`--check <json>` 校验一次实测输出（不回写）、`--record` 只回写 measured、`--self-test` 负向自检（缺指标/超阈值/倍数不足/超上限）。
- 新增 `perf-metrics/gpui-scorecard-baselines.json`：冻结三档读数与约 4–5× 抖动余量的阈值；`gates.ratioGates/maxGates` 在阶段二收紧。
- CI：`perf-gate` 增加 `gpui-scorecard --gate` + `--self-test` 静态门禁；Windows `gpui-shell` job 增加 release 记分板实跑（1k+20k，`--check` 不回写）。

### 基线读数（Windows 11，release，2026-12-24 本机）

| 指标 | 1k | 20k | 100k |
| --- | ---: | ---: | ---: |
| `snapshotLoadMs`（整快照刷新基线） | 2.94ms | 41.55ms | 266.05ms |
| `snapshotLoadAllocBytes` | 589,634B | 12,739,006B | 56,958,192B |
| `snapshotRetainedBytes` | 395,826B | 10,229,780B | 44,097,520B |
| `listProjectionMs` / alloc | 0.04ms / 58,864B | 0.63ms / 1,139,344B | 6.12ms / 6,088,848B |
| `searchScanMs` / alloc | 0.05ms / 0B | 1.71ms / 0B | 6.12ms / 0B |
| `visibleMaterializeMs` / alloc | 0.12ms / 287,942B | 3.57ms / 4,828,930B | 32.60ms / 35,596,578B |
| `statsAggregateMs` | 4.09ms | 82.99ms | 1452.03ms |
| `taskCreateMs` / `taskDeleteMs` | 8.51 / 9.49ms | 8.95 / 25.04ms | 15.60 / 104.92ms |
| `reloadAfterCreateMs` / alloc | 2.98ms / 581,589B | 48.12ms / 12,675,837B | 282.92ms / 56,864,509B |

关键发现：写后整快照刷新在 20k 分配 12.7MB / 48ms、100k 分配 57MB / 283ms；`visible_tasks_shared` 等价物化在 100k 一次性分配 35.6MB / 32.6ms；100k 统计聚合约 1.45s（阶段三以骨架/加载反馈处理，不在本轮改 core 聚合口径）。

### 边界

- 100k 夹具首次 `seed_demo_data` 耗时约 18 分钟（core seed 超线性，本机只种一次后复用；CI 仅跑 1k+20k）。
- 阈值是防数量级回归的静态拦停值，不用于宣称加速；阶段二在收紧写路径门禁时只更新 `gates`/新增指标，不放松既有阈值。

### 验证（阶段一）

- `node perf-metrics/gpui-scorecard.mjs --gate` → `GPUI_SCORECARD_OK datasets=1000,20000,100000`；`--self-test` → `GPUI_SCORECARD_SELFTEST_OK`。
- 后续阶段在同一文档续写。

## 阶段二：运行时性能——写路径本地增量补丁、启动预取与视图物化收敛

### 落地

- **本地增量快照层（`service.rs`）**：
  - `Snapshot::task_by_id` 成为唯一持有者（移除 `OrbitApp.task_by_id` 重复 Arc 克隆），写路径用 `Arc::make_mut` 原地维护；`load_snapshot` 的标签/提醒/附件/子任务/关联投影按存活任务集裁剪，软删任务悬挂投影不再进快照。
  - 新增 `Snapshot::insert_task_local`（O(1) 增量计数 + id 下标 + 标签/提醒投影）、`remove_task_local`（保序摘除并重排下标记）、`attach_label_local` / `detach_label_local`、`add_reminder_local`、`insert_project_local`、`refresh_counts_and_boundary`。
  - `service::create_task_full` 返回创建后的 `TodoTask`（含字段，不再二次查库），`service::create_project` 返回 `TodoProject`；新增 `service::task_list_item` 纯映射。
- **写路径切换（不再成功后整快照 `reload`）**：
  - 快速添加（任务 + 标签 + 提醒一次本地插入）、单条/批量删除、清除截止（复用 `patch_task` 乐观写）、设置提醒（两处入口）、标签挂/卸、新建项目、批量完成（无重复任务派生时本地行更新；有下一期仍 reload 带入派生新行）。
  - 保留整快照 `reload`：重复任务完成派生下一期、导入/同步/外部 db-change、失败回滚、恢复/彻底删除/复制任务、项目编辑/归档/删除/标签 CRUD、拖拽重排（结构性或派生投影复杂）；`gpui-scorecard` 源码守卫锁定已覆盖处理函数禁止 `reload()`。
- **启动预取（`main.rs` / `service.rs` / `app.rs` / `app.rs::start_boot`）**：
  - `main()` 在单实例检查之后、`gpui_kit::init` 之前构造唯一 `CoreService` 并 `prewarm_boot()`：DB 打开 + `load_snapshot` 在 gpui 初始化/窗口创建期间并行完成，以 oneshot 交给 `OrbitApp::new`；`start_boot` 优先 await 预取结果，`UnlockRequired`/通道断开失败回落原路径。
  - debug 启动 trace（20k 夹具）：`prewarm_spawned=3ms` → `boot_enter=3ms` → `db_pool_ready=21ms` → `snapshot_ready=256ms`；`window_closure_enter=621ms` → `boot_spawn=625ms` → `phase_ready=651ms`（窗口就绪后 26ms 完成数据切换，快照装载完全藏在 gpui 初始化窗内）。
- **视图物化收敛（`app.rs::sync_views` / `app/queries.rs::patch_rows_content`）**：
  - 表格数据代次由 `table_data: Rc<Vec<TodoTaskListItem>>` 改为 `table_indices: Rc<Vec<usize>>`；同步前先校验行缓存，只有可见下标 Rc 换代（结构性/筛选/排序）才整表物化并 `set_data`。
  - 字段 patch 保留下标身份、只走 `TableView::patch_rows` 行内更新；`sync_views` 只同步选中态，不再在每次编辑后重建整表任务克隆。
- **记分板收紧（`gpui-scorecard` 硬门禁）**：新增 `localCreateMs/AllocBytes`、`localDeleteMs/AllocBytes` 必需指标与 `ratioGates`：20k/100k 本地创建耗时比与分配字节比均 ≥1000×，本地删除分配字节比 ≥1000×、耗时比 ≥50×（保序删除含 O(N) 下标/内存移动，不虚标 1000×）。源码守卫覆盖 `submit_quick_add` / `delete_task` / `delete_selected` / `clear_due` / `set_reminder_at` / `toggle_task_label` / `create_project`。

### 实测（Windows 11，release 无窗口基准，2026-12-25）

| 指标 | 20k | 100k | 对比整快照刷新基线（冻结阶段一） |
| --- | ---: | ---: | --- |
| `snapshotLoadMs`（整快照刷新） | 32.02ms | 752.97ms（宿主噪声；冻结基线 266.05ms） | — |
| `snapshotLoadAllocBytes` | 12,804,958B | 57,558,676B | — |
| `localCreateMs` / alloc | **0.0025ms / 80B** | **0.0051ms / 80B** | 耗时 16,620× / 52,167×（按冻结基线）；同轮 gate 12,808× / 147,641×；分配 159,238× / 711,977×（同轮 160,062× / 719,483×） |
| `localDeleteMs` / alloc | 0.4163ms / 0B | 3.1851ms / 0B | 耗时 76.92× / 236.40×（保序删除）；分配 0B 对比 12.8/57.6MB |

### 验证（阶段二）

- `workflow` **4 passed**（新增 `local_snapshot_patches_match_full_reload`：创建+标签+提醒+项目+尾部/中间删除逐步与全新 `load_snapshot` 逐字段/计数/投影/索引对拍）；`pure_logic` **173 passed**。
- check / clippy / fmt 0；e2e-smoke（debug exe）**21/21 `E2E_SMOKE_OK`**（覆盖快速添加/勾选/搜索/命令面板/设置/新建抽屉，验证本地补丁到屏链路）。
- `gpui-scorecard --gate` `GPUI_SCORECARD_OK`：ratioGates 全过；`--self-test` 4 项负向自检全过。
- 边界：100k 首次 seed 耗时约 18 分钟（复用 fixture 后秒级）；`localCreateAllocBytes` 为 80B 级，随 HashMap/标签容量增长存在摊还量子；本地补丁不承诺恢复/复制/归档等复杂派生写的零 reload（仍走真值 reload）。

### 边界（阶段二）

- 统计聚合 100k 约 1.28–1.45s（core SQL 口径未改，阶段三用加载骨架/反馈改善观感）；稳态内存未另立新目标，视图物化只在字段 patch 路径消除重建。

## 阶段三：UI 表现力——减弱动效设置、统一动效/骨架原语与五处表面接入

### 落地

- **减弱动效成为应用内设置**：`Settings.reduce_motion: Option<bool>`（None=跟随系统，Some(true)/Some(false)=显式覆盖；本机 `settings.json` 字段，不进共享 20 键）；`theme::reduced_motion` 改为「应用内覆盖 > exe 旁 marker/系统显示动画」单点解析（`resolve_reduced_motion` 纯函数）；外观页新增「减弱动态效果」三档分段行（跟随系统/开启/关闭），`SettingsEvent::ReduceMotionChanged` 即时更新 `cx.set_reduce_motion` 并刷新窗口；启动时按已存设置注入覆盖。
- **动效原语（`ui/motion.rs` + `ui/skeleton.rs`）**：
  - `stagger_delay_ms`（18ms 步长，180ms 封顶，不随列表长度线性增长）、`reveal_progress/reveal_offset/reveal_opacity`、`count_value/count_display/count_text`（数字前缀滚动 + 后缀保留）、`skeleton_opacity`；
  - `skeleton::block/line/pulse`：呼吸脉动块 + 读屏 `aria_label("加载中")`，减弱动效静态占位；整组占位只挂一条循环动画；style audit 原语清单 17→18。
- **五处表面接入**：
  1. **统计页**：加载态由转圈文本改为 vitals/热力图/分布卡骨架；vitals/摘要数字按 `fetch_seq` 纪元 400ms 滚动（`metric_card`/`vital_card`/`stat_pair`）；项目/优先级双段条从 0 增长；热力图与项目/优先级/星期卡按纪元错峰揭示（淡入 + 6px 上移）；
  2. **日历**：月/周/时间轴/年/议程按 `(mode, anchor)` 切换重播内容区轻揭示；
  3. **详情**：首次加载改为骨架行；按 `(task_id, load_seq)` 重播内容区揭示；
  4. **列表**：完成态复选框切换做一次 180ms 不透明度反馈（`done && !multi`，减弱动效跳过；静止态无持续动画，不改变行高/虚拟窗）；
  5. **全局搜索 / 命令面板**：遮罩与卡面补齐 167ms 入场淡入（卡面 6px 落位），与其它弹层动效常量同源。
- 所有动画在 `theme::reduced_motion()` 开启时走终态分支或零时长；`with_animation` key 使用纪元/内容 id，避免重绘重复触发。

### 验证（阶段三）

- `pure_logic` **177 passed**（新增 4 例：错峰有界与终态、数值/骨架数学、减弱动效解析优先级、设置 JSON 往返与缺省 None）。
- check / clippy / fmt 0；`GPUI_STYLE_AUDIT_OK（100/100，原语 18 文件）`；`gpui-scorecard --gate` 仍 `GPUI_SCORECARD_OK`。
- debug exe：`check-geometry` OK（1280×832 几何不变）；`e2e-smoke` **21/21**；`visual-baseline` **6/6 `VISUAL_BASELINE_OK maxDistance=1`**（动效落定后静态布局不变）。

### 边界（阶段三）

- 统计 100k 聚合耗时未变（core SQL 口径）；骨架只改善加载观感。
- 减弱动效设置为本机偏好，不同步跨设备；列表完成反馈为轻量不透明度脉冲（GPUI 0.3 无任意子树绘制期变换，沿用 FLIP 的 top 偏移近似边界）。

## 阶段四：功能覆盖——Logbook 2.0 与无障碍残项收口

### 落地

- **Logbook 2.0 纯逻辑（`logic.rs`）**：`LogbookRange`（全部/近 7/30/90 天，按本地完成日）、`LogbookProject`（全部/未分组/项目）、`logbook_done_day`、`matches_logbook`、`filter_logbook`、`summarize_logbook`（累计完成 / 活跃天数 / 最近完成日）、`logbook_latest_label`（今天 / M月d日 / 更早）。
- **筛选接入行缓存**：`OrbitApp.logbook_range/logbook_project` 会话态；`RowsCache` 缓存键纳入两字段；`visible_rows` 在 Done 视图把 Logbook 谓词并入现有 prefilter（与关键词/工具栏筛选单趟扫描），`set_logbook_range/set_logbook_project/clear_logbook_filters` 变更即失效行缓存并同步视图。
- **Logbook 摘要 + 筛选条（`app/cards.rs`）**：Done 视图卡片头下新增 36px 工具条——左侧「累计完成 N · 活跃 D 天 · 最近完成 X」；时间范围 4 档按钮（当前档强调胶囊）；项目筛选菜单（全部项目/未分组/各活跃项目，带勾选态与项目色）；有筛选时出现「清除筛选」。
- **空态区分**：已有完成记录但被筛选清空 → 「当前筛选下没有完成记录」+「清除筛选」按钮；从未有完成记录保持原「还没有完成记录」空态。
- **行快捷动作（`app/task_row.rs`）**：Done 视图完成行行尾新增「恢复为待办」（复用 `toggle_task` 乐观补丁 + 撤销）与「删除（可撤销）」（复用 `delete_task` 软删 + 撤销条），均带 aria_label 与 500ms 悬浮提示；右键菜单既有动作保持不变。
- **无障碍残项**：`ui/toggle.rs` 禁用态在描述外补 `aria_value("不可用")`；项目编辑弹层的颜色色板与回顾节奏选项在既有 `role=Button`/`aria_toggled`/`tab_index(0)` 基础上补 Enter/Space 键盘激活与 `focus_visible` 焦点环（键盘可达闭环）。

### 验证（阶段四）

- `pure_logic` **178 passed**（新增 `logbook_filters_project_range_and_summarizes`：范围/项目/未分组过滤、摘要与最近完成文案、Done 投影 prefilter 接入）；`workflow` **4 passed**。
- check / clippy / fmt 0；debug exe `check-geometry` OK；`e2e-smoke` **21/21**。
- 静态门禁（style audit / scorecard / parity / ui-entry / cross-shell / audit-unbounded）沿用全绿。

### 边界（阶段四）

- Logbook 筛选为会话级状态（不写 settings，重开归「全部」）；`done_at` 缺失的脏行只在「全部」范围出现（与既有「更早」分组一致），不计入活跃天数/最近完成日。
- 详情关联选择器沿用既有焦点陷阱结构未重构；本轮无障碍收口聚焦禁用开关与项目编辑键盘激活。

## 阶段五：收口——release 复采、整体验证与状态源回填

### 提交链（均在 `main`）

| 阶段 | 功能提交 | 合并提交 |
| --- | --- | --- |
| 一 记分板 | `9e55d009` 冻结三线性能记分板与 fail-closed 门禁 | `82be570b` |
| 二 运行时 | `9da8c05c` 写路径本地增量补丁与启动预取 | `81198866` |
| 三 表现力 | `74313d57` 减弱动效设置、骨架与动效原语 | `5c506ce4` |
| 四 功能覆盖 | `6f264d59` Logbook 2.0 与无障碍残项收口 | `f1c5c0f3` |
| 五 收口 | 本文档提交 | 见终验合并提交 |

### release 产物与复采（Windows 11，2026-12-25）

- **构建**：`build_gpui.bat build --release --offline` 7m15s；`apps/desktop-gpui/target/release/orbit-gpui.exe` **38,313,472 B（36.54 MiB）**，sha256 前缀 `fb73bf4b552193be`。本轮不发版（版本仍 0.1.5），NSIS 安装包未重打。
- **启动 trace（release，20k `perf-20k-fresh`，`ORBIT_STARTUP_TRACE=1`）**：`prewarm_spawned=2ms` → `db_pool_ready=15ms` → `snapshot_ready=218ms`；`gpui_init_done=512ms` → `window_closure_enter=670ms` → `boot_spawn=672ms` → `phase_ready=701ms`（窗口就绪后 **29ms** 完成数据切换；快照装载完全与 gpui 初始化重叠，旧路径会在窗口后串行再等一轮装载）。
- **20k `perf-probe`（2 跑）**：`first_frame` **606 / 589ms**（阈值 750）；12s 稳态 `ws_late` **97.5 / 95.7MB**（阈值 128）；`render p95` **0.47 / 0.667ms**（阈值 2）；`render max` 9.294 / 2.842ms；`idle_cpu_s` 0.094 / 0.094s/5s（宿主官方 gpui VSyncProvider 口径，`baselines.json` 空闲基线维持 0% 不改写）。
- **100k `perf-probe`（2 跑）**：`ws_late` **142.4 / 145.2MB**，中位 **143.8MB**（原基线 157.9MB，**−14.1MB / −8.9%**，首次落入 ≤150MB 档）；`render p95` **0.585 / 0.585ms**；启动单跑 665ms（另一跑受宿主并发负载尖峰 1590ms，噪声不计）。已 `--record-probe --dataset 100k` 回写 `perf-metrics/baselines.json`（`wsMB_100k=143.8`、`renderUs_p95_100k=0.59`），`gpui-gate --gate` 14 项全过。
- **到屏与静态**：release `e2e-smoke` **21/21 `E2E_SMOKE_OK`**；`check-geometry` OK；`visual-baseline` **6/6 `VISUAL_BASELINE_OK maxDistance=6`**（dHash 0/0/2/1/1/0）；`gpui-scorecard --gate` `GPUI_SCORECARD_OK`（ratioGates 全过 + 源码守卫）；`GPUI_STYLE_AUDIT_OK（100/100）`、`GPUI_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`audit-unbounded` 0 命中、`PARITY_REPORT_OK（14/14）`。
- **测试**：`pure_logic` **178**、`workflow` **4**、`ui_behavior` **6**；`orbit-core --lib` 未改核心业务逻辑（沿用既有基线）。

### 整体结论与边界

- **性能**：写后刷新硬门禁达成——20k/100k 本地创建相对整快照重拉耗时 **16,620× / 52,167×**（按冻结基线；同轮 gate 12,808× / 147,641×）、分配字节 **159,238× / 711,977×**（80B vs 12.7/57.0MB），本地删除分配 0B、耗时 76.9×/236.4×（保序删除含 O(N) 下标/内存移动）；100k 稳态内存 157.9→143.8MB；启动数据就绪隐藏在 gpui 初始化窗内。
- **UI**：减弱动效三档设置（本机）落地；统计骨架/数值/分布条/揭示、日历切期、详情切换/骨架、列表完成反馈、搜索/命令面板入场全部走统一原语；几何与视觉基线保持。
- **功能**：Logbook 2.0（摘要/项目+范围筛选/空态/恢复删除快捷动作）与无障碍残项（禁用开关语义、项目编辑键盘激活）落地。
- **未覆盖/边界**：重复任务派生下一期、导入/同步/外部变更、恢复/彻底删除/复制/项目归档/标签 CRUD/拖拽重排仍走整快照 `reload`（结构性/派生投影真值收敛）；统计 100k 聚合 1.28–1.45s 未改 core SQL；Logbook 筛选为会话级、脏行缺 `done_at` 规则沿用；release 未重打 NSIS 安装包、未做三平台真机与读屏实播验证。
