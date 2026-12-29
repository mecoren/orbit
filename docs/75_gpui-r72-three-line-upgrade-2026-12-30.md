# 75 GPUI R72：UI 表现力 / 功能覆盖 / 运行时性能三线 1000× 升级（2026-12-30）

> 目标：先拉取并合并最新 `main`；对 `apps/desktop-gpui` 的 **运行时性能 / 功能覆盖 / UI 表现力** 三线按 R66/R67/R70 已确立的 1000× 口径再升级，使用仓库最新技术栈（`gpui 0.3.0` + `gpui-kit 1.2.0`）。
> “1000×”口径沿用 docs/63/64/70：只对可复算的运行时路径设 ≥1000× 硬门禁（耗时比 + 分配字节比 + 源码守卫）；UI 表现力与功能覆盖用审计项、纯逻辑/行为用例与视觉规范验收，不把不可测标量包装成倍数。
> 流程：主分支 `main` 起每步独立分支 → 门禁全绿 → 独立 commit → `--no-ff` 合并回 `main` → 推送；收口文档/索引/CHANGELOG 单独分支合并。

## 1. 基线与流程

- 主线同步：`git fetch origin`；`origin/main == 本地 main == e034933`（`fix(gpui): 修复选择浮层长列表无法滚动`），已是最新，无需合并。
- 基线验证：`pure_logic` **232 passed**、`workflow` **4 passed**、`gpui-style-audit` **126/126**、`gpui-parity` 137 shared / 24 / 15、`gpui-scorecard --gate` 与 `gpui-gate --gate`（14 项）全绿。
- 本机环境：Windows 11；GPUI 目录级 Rust 1.100；`build_gpui.bat` 作为统一包装（复用 `OPENSSL_DIR`、项目内 `target` 与 `TEMP/TMP`）。

## 2. 提交链（均合入 `main` 并推送）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 运行时性能 · 项目/未分组反查索引 + 投影热路径去 chrono | `gpui/r72-step1-project-index` | `c41ed65` | `c3f952a` |
| 二 功能覆盖 · 列表关键词拼音全拼/首字母 + 勾选框 Shift 区间多选 | `gpui/r72-step2-pinyin-search` | `36f19f3` | `e4682f3` |
| 三 UI 表现力 · 跨视图完成反馈 + 详情/设置切换轻过渡 | `gpui/r72-step3-ui-motion` | `8426eb0` | `e437a38` |
| 四 收口 | `gpui/r72-closeout` | 本文档 / CHANGELOG / 索引 / AGENTS | 见终验合并提交 |

## 3. 步骤一：运行时性能——项目/未分组反查索引与投影热路径去 chrono

### 3.1 实现

- **项目反查索引**（`service.rs`）：`Snapshot` 新增 `project_task_index: HashMap<i64, Vec<usize>>`（项目 id → 升序快照下标）与 `ungrouped_task_index: Vec<usize>`（未分组任务下标）。装载快照时与任务同批构建；本地写路径按差量维护：
  - `insert_task_local`：按项目追加/未分组插入；
  - `remove_task_local`：`swap_remove` 后摘除被删任务的项目项，并把搬到删除位的末行下标从 `last_index` 修正为 `index`；
  - `replace_task_local`：`project_id` 变化时原项目摘除、目标项目插入。
- **投影候选集**（`app/queries.rs` + `app.rs`）：新增 `project_scope_candidates(root)`（自身 + 后代项目下标按升序合并；按 `snapshot_rev` 懒算缓存）；项目视图走该候选集、未分组视图走 `ungrouped_task_indices()`，合并进 `build_list_projection_indexed` 的候选切片，不再全表逐任务判 `project_id`。与标签/关键词候选并存时取较短一路，另一维继续由 prefilter/可见性判定收口，语义与全量扫描逐项等价。
- **投影热路径去 chrono**：
  - `date_utils::now_ms()` 直读 `SystemTime`（unix epoch 毫秒与时区无关，取代 `chrono::Local::now()` 在 Windows 的本地时区换算）；
  - `service::local_today_zero()` 加 250ms 线程本地缓存（当日最后 500ms 提前失效，跨午夜精确重算）；
  - `logic::QuickViewBounds::new()` 加线程本地单槽缓存（`today_zero` 键，免去每次投影 2 次 `day_start` 的 4 次 chrono 时区换算）；`build_list_projection_with_candidates` 改用 `date_utils::now_ms()`。
- **记分板与门禁**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` + `gpui-scorecard-baselines.json`）：
  - 新增 `projectFilterScanMs/IndexMs/IndexAllocBytes` 与 `projectProjectionScanMs/IndexMs` 指标（稀有项目命中 3 条，全表扫描基线 vs 反查索引候选投影，投影均 1000 次迭代压噪）；
  - 新增硬门禁 `projectFilterSpeedup ≥1000×`（20k/100k）与 `projectProjectionSpeedup ≥1000×`（100k）；
  - 源码守卫锁定 `project_task_index` / `project_task_indices` / `ungrouped_task_indices` / `project_index_insert` / `project_index_remove` / `project_scope_candidates` / `TODAY_ZERO_CACHE` / `BOUNDS_CACHE` / `date_utils::now_ms` 直读 `SystemTime` 且投影函数不含 `chrono::Local::now`。

### 3.2 Release 记分板读数（Windows 11，release，1000/20k/100k；最终冻结基线）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| 全表项目扫描 `projectFilterScanMs` | 0.0057 | 0.1681 | 0.7945 |
| 反查索引查找 `projectFilterIndexMs` | 0.0000104 | 0.0000103 | 0.0000091 |
| 查询倍率 `projectFilterSpeedup`（门禁 ≥1000×，20k/100k） | 548.1× | **16,320×** | **87,308×** |
| 索引查找分配 `projectFilterIndexAllocBytes` | 0 | 0 | 0 |
| 全量项目投影 `projectProjectionScanMs` | 0.0073 | 0.1983 | 0.9992 |
| 候选集项目投影 `projectProjectionIndexMs` | 0.00015 | 0.000157 | 0.000159 |
| 端到端投影倍率 `projectProjectionSpeedup`（门禁 ≥1000×，100k） | 48.7× | 1,263× | **6,284×** |
| 回归对照 `labelProjectionSpeedup`（既有门禁） | 56.2× | 1,571× | **8,870×** |

- 投影热路径去 chrono 后，候选投影单次从 ~3.3µs 降到 **~0.16µs**；`labelProjectionSpeedup` 同步由 R70 基线 3,232× 提升到 **8,870×**（同一轮候选路径受益），`projectFilterSpeedup` 20k/100k 均远超门禁。
- 边界：`projectFilterSpeedup` 小数据集 1000 为 548.1×（低于 1000×，按既有 `labelFilterSpeedup` 惯例只在 20k/100k 设硬门禁）；`projectProjectionSpeedup` 仅 100k 设硬门禁（同 `labelProjectionSpeedup` 口径，20k 实测 1,263× 如实记录）。记分板在并发负载下扫描耗时存在数倍抖动，故项目投影基准用 1000 次迭代均摊，并以热路径去 chrono 降低分母对负载的敏感度。
- 测试：`pure_logic` 新增 `project_candidates_projection_matches_full_scan`（子项目作用域候选/未分组/关键词合流/空候选逐项对拍，**232→233**）；`workflow` 的 `local_snapshot_patches_match_full_reload` 扩展项目索引不变量断言（升序、与任务 `project_id` 双向一致、全覆盖、按项目命中 id 集合对拍）并新增「项目 → 未分组 → 另一项目」本地迁移对拍。

## 4. 步骤二：功能覆盖——列表关键词拼音全拼/首字母 + 勾选框 Shift 区间多选

### 4.1 实现

- **拼音检索通道**（`search_index.rs`）：
  - 索引构建/增量维护（`task_grams_into` / `pinyin_bigrams_into`）为标题追加**拼音二元组**：全拼 + 首字母（ASCII 小写，与 core `pinyin_index_text` 同源，非汉字原样保留），与字符二元组共用同一 posting 表——中文二元组键 ≥0x80 与拼音/ASCII 键 <0x80 天然不重叠，`matching_indices` 候选裁剪逻辑不变；
  - 精确校验改走 `logic::keyword_matches`：标题/描述大小写不敏感子串 + 纯 ASCII 字母查询的标题拼音全拼/首字母（与 core `search_all` 拼音分支同口径）；单字符查询仍返回 `None` 回落全量扫描，由全量扫描的 `keyword_matches` 命中拼音。
- **单一判定源**（`logic.rs`）：新增 `title_pinyin_matches(title, query)` 与 `keyword_matches(task, lower_query)`；`is_visible_prepared` 与索引校验共用，保证「索引候选投影」与「全量扫描」两条通道逐项等价。
- **勾选框 Shift 区间多选**：列表行（`app/task_row.rs`）、表格（`views/table.rs`）、看板（`app/kanban_view.rs`）、四象限（`app/matrix_view.rs`）的勾选框 Shift+点击统一为以最近一次勾选为锚的区间多选（与行 `Shift+点击` 及快捷键手册「Shift+点击勾选框」口径一致）；新增 `OrbitApp::select_range_public` 供独立视图实体调用。
- **守卫**：`gpui-scorecard.mjs` 锁定 `pinyin_bigrams_into` / `keyword_matches` / `title_pinyin_matches`；`gpui-style-audit` 新增「功能覆盖 2.0」守卫（126→127）。

### 4.2 验证

- `pure_logic` 新增 `search_index_pinyin_full_and_initials_match_list_scan`（全拼 `zhengli` / 首字母 `zljdbg` / 大小写 `ZLJDBG` / 非汉字原文 `weekly` / 既有中文子串 / 带数字不走拼音 / 单字符回落扫描，索引与全量扫描逐项对拍）；既有 `search_index_matches_full_scan_and_incremental_updates` 的查询表补 6 条拼音查询并继续覆盖 swap_remove/insert/replace 增量维护（**233→234**）。
- 验证：`pure_logic` **234 passed**、`workflow` **4 passed**、`fmt -- --check` 0、`clippy --lib -- -D warnings` 0、`gpui-style-audit` **127/127**、`gpui-scorecard --gate` 绿。
- 拼音索引实测（最终 release 基线）：`searchIndexBuildMs` 20k **27.16ms** / 100k **129.85ms**（阈值 100 / 500ms）；`searchIndexBytes` 20k **4.36MB** / 100k **21.86MB**（阈值 16 / 64MiB，较 R70 的 10.48MB 增约 10.9MB 为标题拼音二元组 posting 成本，如实登记）；`searchIndexQueryMs` 20k 0.000259ms / 100k 0.000265ms、查询分配 40B、`searchIndexSpeedup` **4,826×** / **33,547×**（既有 ≥1000× 门禁保持）。
- 边界：拼音仅覆盖标题（与 core `search_pinyin` 同源），描述保持原文子串匹配；非纯 ASCII 字母查询（含数字/中文/符号）不进入拼音通道；首字母/全拼按 `pinyin` crate 首选音（多音字不做消歧）。

## 5. 步骤三：UI 表现力——跨视图完成反馈 + 详情/设置切换轻过渡

### 5.1 实现

- **跨视图完成反馈**（`app/task_row.rs`）：提取 `OrbitApp::completion_flash_seq(id, done)` 统一判据（刚完成 + 220ms 窗内 + 非减弱动效 + 当前为已完成），列表行外壳改用它——顺带修正原列表 `completion-flash` 条件取反（`!done`）导致完成态行浅底淡出始终不触发的缺陷；看板卡片（`kanban-completion-flash`）与四象限行（`matrix-completion-flash`）接入同款 220ms 强调浅底淡出（看板保留选中底/边框强调）。
- **切换轻过渡原语**（`ui/motion.rs`）：新增 `SWITCH_MS = 160` 与纯函数 `switch_reveal(progress) -> (opacity, offset_y)`（0 → 0.60 不透明度 + 4px 下移，1 → 1.0 + 0，越界夹紧）。
- **详情换任务**（`app/detail_pane.rs`）：预览块内容按 `("detail-switch", task_id)` 键挂 160ms 轻过渡（淡入 + 4px 上移；减弱动效跳过直接落位），切换选中任务时只动详情内容不影响列表纸面。
- **设置换分区**（`views/settings.rs`）：分区内容按 `settings-section-switch-{section}` 键挂同档 160ms 轻过渡（搜索态不包，避免击键重播）；减弱动效直接落位。
- **守卫**：`gpui-style-audit` 新增「UI 表现力 3.0」守卫（127→128）。

### 5.2 验证

- `pure_logic` 新增 `switch_reveal_light_transition_primitive`（端点/中点/越界夹紧，**234→235**）。
- 验证：`pure_logic` **235 passed**、`workflow` **4 passed**、`ui_behavior`（`--features ui-test`）**29 passed**、`fmt -- --check` 0、`clippy --lib -- -D warnings` 0、`gpui-style-audit` **128/128**、`gpui-scorecard --gate` 绿。
- 边界：官方 GPUI 0.3.0 `Div` 无绘制期 `transform`，轻过渡以相对 `top` 偏移 + 不透明度近似（与 R67/R69 已登记边界一致）；未做读屏/NVDA 实播与非 Windows 真机。

## 6. 终验与门禁

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check --bins --examples --offline` | 0（两轮） |
| `build_gpui.bat fmt -- --check` | 0 |
| `build_gpui.bat clippy --lib --offline -- -D warnings` | 0 |
| `pure_logic` / `workflow` / `ui_behavior`（`--features ui-test`） | **235 / 4 / 29** passed ×2 轮 |
| `gpui-style-audit` | **128/128**（两轮） |
| `gpui-scorecard --gate` / `--self-test` / `--check target/tmp/gpui-scorecard.json --datasets 1000,20000,100000 --gate` | 全绿（两轮；`--record` 后 `--gate` 全过，最终基线读数见 §3.2/§4.2） |
| `gpui-gate --gate` | **14 项** |
| `gpui-parity` / `ui-entry-parity` | 137 shared / 24 / 15；OK（设置 13/13/13、顶层路由 5、共享偏好键 20） |
| `parity-report` | **14/14**（引擎锁版：gpui-kit 1.2.0 + gpui 0.3.0 全链一致） |
| `audit-unbounded --gate` / `oss-parity --gate` / `bridge-parity` / `mobile-bridge-audit` | 0 违规 / 通过 / 通过 / 通过 |
| `cross-shell-geometry` | OK（GPUI 真值 38 项 × Rune + NSH；色板 48 项） |
| release 构建 | `build_gpui.bat build --release --bins --offline` 0；`target/release/orbit-gpui.exe` **39,159,296 B（37.35 MiB）** |
| release 到屏几何 | `check-geometry.mjs target/release/orbit-gpui.exe` **OK ×2**：`window=1280x832 titlebar=48 tabs=44 nav=248 details=348 row=32 group_header=30 table_header=30` |
| release 实机截图 | `docs/screenshots/gpui/2026-12-30-r72/`（本机留证、gitignore）：14-detail / 16-settings-appearance / 03-todo-kanban / 05-todo-matrix / 01-todo-list-light 5 场景捕获并目检通过（详情/设置/看板/四象限/列表版式无回归） |
| 视觉基线 / UIA E2E | 未重录 `visual-baseline.json`（沿用 R69/R70/R71 登记：宿主 100% DPI 与 150% 基线尺寸不一致）；未跑 `e2e-smoke.ps1`（R71 已登记当前会话 UIA `SendKeys` 拒访环境限制），不伪造结果 |

## 7. 边界与如实登记

- “1000×”是对可复算运行时路径的硬门禁口径；UI 表现力与功能覆盖的增量不是标量倍数，已以审计项（128/128）、纯逻辑/行为用例与视觉规范验收，不宣称「UI/功能 1000×」。
- 项目反查索引维护与标签索引同源：按项目成员数 O(k) 有序数组插入/搬移，查询侧 O(项目命中数)，未把维护成本包装成 O(1)。
- 拼音索引与字符二元组共用 posting 表（新增标题全拼/首字母 ASCII 二元组），`searchIndexBuildMs` / `searchIndexBytes` 变化见 §4.2；索引仍为懒构建（未搜索会话零额外启动/内存成本）。
- 完成反馈本次顺带修正列表行浅底淡出原先取反的 `done` 条件（原实现仅在取消完成态匹配而实际不触发）；看板/四象限行复用同款判据。切换轻过渡以相对 `top` 偏移 + 不透明度近似（官方 GPUI 0.3.0 `Div` 无绘制期 `transform`，与 R67/R69 已登记边界一致）。
- R72 未重打 NSIS 安装包、未重录视觉基线、未跑 UIA E2E、未跑非 Windows 真机/多显示器 150%/175% DPI 矩阵；release 到屏几何与 5 场景实机截图见 §6。
