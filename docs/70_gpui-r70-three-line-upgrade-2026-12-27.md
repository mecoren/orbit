# 70 GPUI R70：UI 表现力 / 功能覆盖 / 运行时性能三线再升级（2026-12-27）

> 目标：在 `apps/desktop-gpui` 延续 R64–R69 的三线升级口径——功能覆盖先补齐搜索 2.0，再把搜索/命令浮层表现力推进一档，最后以标签反查索引把标签筛选从全表扫描降为索引候选集。
> “1000×”口径沿用 R66/R67：只对可复算的运行时路径设 ≥1000× 硬门禁（耗时比 + 源码守卫 + 记分板）；UI 表现力与功能覆盖用审计项、纯逻辑测试与到屏验证验收，不把不可测标量包装成倍数。
> 流程：每个独立大步骤独立 commit → `--no-ff` 合并 `main` → 推送；收口文档/CHANGELOG/索引/AGENTS/账本单独提交。

## 1. 提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 功能覆盖 · 搜索 2.0 | `gpui/r70-search-2` | `91c341c` | `648a5ae` |
| 二 UI 表现力 · 浮层表现力 2.0 | `gpui/r70-phase2-ui` | `27460cc` | `b14c396` |
| 三 运行时性能 · 标签反查索引 | `gpui/r70-phase3-perf` | `94a66ce` | `9b0193e` |
| 四 收口 | 收口提交 | 本文档 / CHANGELOG / 索引 / AGENTS | 见终验合并提交 |

## 2. 功能覆盖（阶段一）：全局搜索 2.0

接管工作区遗留的搜索 2.0 WIP（修正 `FontWeight::SEMIBOLD` 语法错误、未使用 `window` 警告并 `rustfmt`），收口为三条用户可见能力：

- **结果分类过滤**：`SearchFilter::{All, Task, Project, Comment, Label}` + `filter_indices` / `filter_count`（保持原始分组顺序）；搜索卡片新增分类标签行，Ctrl+1–5 或点击切换（`aria-selected`），过滤后计数在底部展示「N / M 个结果」；切换分类高亮复位到首行并回滚到顶部。
- **跨会话最近搜索**：`Settings::recent_searches: Vec<String>`（最多 8 条，`sanitize_recent_searches` 去空白/去重/截断，`remember_search` 置顶）；空输入时展示最近历史列表（时钟图标 + 选中指示条 + 清空按钮），点击或 Enter 直接写回输入框重搜；激活结果/「在列表查看全部」时记录历史并 `save_debounced` 落盘；旧版 `settings.json` 缺字段按 serde 默认回落空表。
- **在列表中查看全部**：结果区底部增加入口（`Ctrl+Enter` 同语义），发 `SearchEvent::ShowAll(keyword)`；壳层切回待办-全部-列表视图、清空工具栏/保存筛选状态、写回列表关键词并同步行缓存/派生视图，复用既有搜索索引投影。
- **验证**：`pure_logic` **201 passed**（新增分类过滤/计数顺序与最近搜索清洗/上限/settings 回环 2 例）；`workflow` **4 passed**、`ui_behavior` **6 passed**；check / clippy / fmt 0；`gpui-parity` / `gpui-style-audit` 121/121。
- **边界**：历史仅在提交式动作（打开结果/在列表查看/Enter 重搜）时记录，不记录每次击键；搜索历史为本机 `settings.json` 字段，不进 20 个共享偏好键；分类过滤作用于当前查询已返回的三类核心命中 + 标签补充命中（各组既有截断保持不变）。

## 3. UI 表现力（阶段二）：浮层表现力 2.0

- **浮起投影**：搜索卡片与命令面板补 `ui::motion::popover_shadow(p.dark)`（Arke `elev_3` 档），与遮罩形成清晰层级，不改卡面圆角/描边/几何。
- **搜索加载骨架**：`render_loading` 以 `ui::skeleton` 拼「分组头 + 三行图标块/标题条」占位，整体一条循环脉冲，读屏标「加载中」；减弱动效下退化为静态占位。
- **规范空态**：搜索（无历史 / 无结果 / 分类无结果 / 搜索失败）与命令面板（无匹配命令）统一换成 `widgets::empty_state`（32px subtle 图标 + 15 muted 标题 + 12 subtle 说明），替代原纯文本占位行。
- **分类滑块动效**：分类标签行选中底改为绝对定位滑块 + 宽度/位置双 keyed transition（180ms `transition_slow`，减弱动效归零落位）；新增纯函数 `filter_pill_rect(widths, selected, gap)` 计算 `(x, width)`，越界夹紧/空表/负宽兜底；标签宽度经 `theme::text_width` 实测，保留 `Role::Tab` / `aria_label` / `aria_selected`。
- **验证**：`pure_logic` **202 passed**（新增 `search_filter_pill_rect_tracks_selection_and_widths`）；check / clippy / fmt 0；`gpui-style-audit` **122/122**（新增浮层表现力 2.0 守卫：投影/骨架/空态/滑块/过渡/纯函数）。
- **边界**：全部在现有 Arke 双色板与既有圆角/字阶 token 内，无新颜色/新档位；搜索卡片仍为 560 宽、结果行 40 高、底部提示 32 高。

## 4. 运行时性能（阶段三）：标签反查索引

### 4.1 实现

- `service::Snapshot` 新增 `label_task_index: HashMap<i64, Vec<usize>>`（标签 id → 快照任务下标，**升序**；与 `task_label_index` 同批装载构建），新增只读入口 `label_task_indices(label_id) -> &[usize]`。
- 本地增量维护：
  - `insert_task_local` 按去重后的标签列表向反查索引按序插入；
  - `remove_task_local` 在 `swap_remove` 后同步摘除被删任务的反查项，并把搬到删除位的末行任务在所属标签里的下标从 `last_index` 改为 `index`（保持升序）；
  - `attach_label_local` / `detach_label_local` 原地增删；
  - 标签删除 5 秒撤销窗的即时隐藏（`writes.rs` 与 `app.rs` reload 掩码）统一收口到 `remove_label_local`，同时移除反查索引键，避免漏维护。
- `logic::build_list_projection_indexed` 增加 `extra_candidates: Option<&[usize]>`：关键词倒排索引与标签候选集同时存在时取较短一路裁剪扫描范围，另一维继续由 `prefilter`/可见性判定收口；两路候选集均升序且稳定排序兜底不变，保证结果与全量扫描逐项同序。
- `app/queries.rs` 的工具栏标签筛选从「逐任务扫 `task_label_index`」改为 `snapshot.label_task_indices(label_id)` 候选集。
- **测试**：`pure_logic` 新增 `label_candidates_projection_matches_full_scan`（全量 vs 候选对拍、空候选、与关键词合流；**202→203**）；`workflow.rs` 的 `local_snapshot_patches_match_full_reload` 新增反查索引三组断言（升序不变量、与 `task_label_index` 双向一致、与整快照 reload 的标签命中任务 id 集合等价）；scorecard 源码守卫锁定 `label_task_index` / `label_task_indices` / `label_index_insert` / `label_index_remove` / `extra_candidates` / queries 候选路径。
- **边界**：任务本体删除仍为 `swap_remove` O(1)；反查索引是按标签成员数 O(k) 的有序数组维护（改造点很小），查询侧为 O(标签命中数 + 候选裁剪)；标签筛选新增候选路径仅在快捷视图工具栏筛选语义下启用，保存筛选器/项目作用域/关键词等继续由既有谓词与索引共同收口，语义逐项等价。

### 4.2 Release 记分板读数（Windows 11，release，1000/20k/100k）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 全表标签扫描 `labelFilterScanMs` | 0.0073 | 0.9438 | 7.3462 |
| 反查索引查找 `labelFilterIndexMs` | 0.0000171 | 0.00002 | 0.0000237 |
| 查询倍率 `labelFilterSpeedup`（门禁 ≥1000×，20k/100k） | 426.9× | **47,190×** | **309,966×** |
| 索引查找分配 `labelFilterIndexAllocBytes` | 0 | 0 | 0 |
| 全量标签投影 `labelProjectionScanMs` | 0.019 | 1.9889 | 19.3997 |
| 候选集标签投影 `labelProjectionIndexMs` | 0.004318 | 0.005273 | 0.006003 |
| 端到端投影倍率 `labelProjectionSpeedup`（门禁 ≥1000×，100k） | 4.4× | 377.2× | **3,232×** |
| 本地删除 `localDeleteMs` / 倍率（既有门禁） | 0.0022 / — | 0.0034 / 25,573× | 0.0060 / 103,900× |
| 快照驻留 `snapshotRetainedBytes` | 405,358 | 10,326,878 | 44,753,986 |

- 对比 R69 基线：100k `snapshotRetainedBytes` 44,104,452 → **44,753,986**（+649,534B ≈ +0.65MB / +1.5%，标签反查索引的常驻成本，如实登记）；`localDeleteMs` 0.003 → 0.006ms（有序反查索引 O(k) 搬移的代价，仍远低于 50ms 阈值且倍率 103,900×）。
- 对照全表扫描基线：`labelFilterScanMs` vs `labelFilterIndexMs` 20k **47,190×** / 100k **309,966×**（硬门禁 ≥1000×）；端到端 `labelProjectionSpeedup` 100k **3,232×**（硬门禁 ≥1000×；20k 实测 377× 未设门禁，如实记录）。
- `gpui-scorecard --check --gate` → `GPUI_SCORECARD_OK`；`--record` 回写 `perf-metrics/gpui-scorecard-baselines.json`（只更新 measured，阈值/既有门禁不放宽）；`--self-test` 全过；既有 ≥1000× 门禁全部保持通过：`viewBindSpeedup` 20k 3,185,100× / 100k 29,574,750×、`searchIndexSpeedup` 6,661× / 28,335×、`localCreateSpeedup` 27,172× / 144,977×、`localDeleteSpeedup` 25,574× / 103,900×、`statsAfterToggleSpeedup` 2,477× / 61,402×、`summaryAfterWriteSpeedup` 13,000× / 108,946×。

### 4.3 阶段三验证

- `cargo fmt -- --check` 0；`build_gpui.bat check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0。
- `pure_logic` **203 passed**、`workflow` **4 passed**、`ui_behavior`（`--features ui-test`）**6 passed**。
- `gpui-scorecard --self-test` / `--check target/tmp/gpui-scorecard.json --datasets 1000,20000,100000 --gate` / `--gate` 全绿（新增 `labelFilterSpeedup` 20k 47,190× / 100k 309,966×与 `labelProjectionSpeedup` 100k 3,232× 硬门禁；源码守卫锁定反查索引与候选集路径）。
- `gpui-parity`（138/23/15）、`gpui-style-audit` **122/122**、`parity-report` **14/14**、`gpui-gate --gate` **14 项**、`audit-unbounded --gate` **0 违规**全绿。

## 5. 终验与门禁

- **构建与测试**：`cargo fmt --check` 0；`check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0；`pure_logic` **203 passed**、`workflow` **4 passed**、`ui_behavior`（`--features ui-test`）**6 passed**；release 二进制 `apps/desktop-gpui/target/release/orbit-gpui.exe` **38,423,040 B（36.64 MiB）**（版本仍 0.1.5，未重打 NSIS）。
- **静态与性能门禁**：`gpui-style-audit` **122/122**；`gpui-parity` 138 shared / 23 / 15；`ui-entry-parity` OK；`parity-report` **14/14**；`gpui-scorecard --self-test` / `--gate` 全绿（12 项倍率门禁全过，含新增标签筛选 47,190× / 309,966× 与 100k 投影 3,232×）；`gpui-gate --gate` **14 项**；`audit-unbounded --gate` **0 违规**。
- **到屏复验（Windows 11 本机 release）**：`check-geometry.mjs` **OK ×2**（`window=1280x832 titlebar=48 tabs=44 status=24 nav=248 details=348 row=32 group_header=30 table_header=30`）；`e2e-smoke.ps1` **21/21**（`E2E_SMOKE_OK steps=21 task=E2E-30036`）；命令面板截图 `docs/screenshots/gpui/2026-12-27-r70/63-command-palette.png`（本机留存、gitignore）目检确认浮起投影与层级正常。
- **视觉基线如实登记**：`visual-baseline.ps1` 本机运行 6 场景捕获尺寸均为 1296×840 / 916×608（当前宿主 100% DPI），而基线文件记录的是 150% DPI 尺寸 2264×1468 / 1599×1062，尺寸不匹配致 6/6 判 FAIL（dHash 因缩放差异亦偏移）；属宿主 DPI 环境差异而非本轮 UI 回归，**未重录基线**以免污染 150% DPI 基线；几何探针与到屏三步/截图均通过。
- **未做/边界**：未重打 NSIS 安装包、未跑多显示器 150%/175% DPI 矩阵与非 Windows 真机；视觉基线需在 150% DPI 宿主按脚本复验（或由维护者确认后重录）。

## 6. 终态 Oracle（R70）

- **一 功能覆盖**：搜索 2.0 分类过滤/跨会话最近搜索/在列表中查看全部落地；`pure_logic` 201、`workflow` 4、`ui_behavior` 6，合并提交 `648a5ae`。
- **二 UI 表现力**：搜索/命令浮层投影、加载骨架、规范空态、分类滑块动效；`pure_logic` 202、`gpui-style-audit` 122/122，合并提交 `b14c396`。
- **三 运行时性能**：标签反查索引 + 候选集投影；`labelFilterSpeedup` 20k **47,190×** / 100k **309,966×**、`labelProjectionSpeedup` 100k **3,232×**（硬门禁 ≥1000×）；`pure_logic` 203 / `workflow` 4；check/clippy/fmt 0、`gpui-scorecard --gate`、`gpui-gate --gate` 14 项；合并提交 `9b0193e`。
- **收口**：CHANGELOG、docs/README、AGENTS、本文件与本账本回填；三步均独立提交并 `--no-ff` 合入 `main`，最终 `HEAD == origin/main` 且工作区干净。

## 7. 边界与如实登记

- “1000×”是对可复算运行时路径的硬门禁口径；UI 表现力与功能覆盖的增量不是标量倍数，已以审计项（122/122）、纯逻辑/工作流用例与浮层视觉规范验收，不宣称「UI/功能 1000×」。
- 标签反查索引维护为有序数组 O(k) 插入/搬移（k = 该标签成员数），保证了候选集升序与稳定排序等价；本机 20k/100k 文档门禁实测见 §4.2，未把维护成本包装成 O(1)。
- 搜索 2.0 的历史记录与分类过滤为壳层本机增强，不改变 core 搜索 API、云同步载荷或 Tauri 侧行为；命令面板本次仅做空态/投影视觉升级，未新增命令。
