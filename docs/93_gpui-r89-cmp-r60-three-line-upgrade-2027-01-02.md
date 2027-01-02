# 93 GPUI R89 / CMP 第六十轮：Logbook 过滤与规划今天 1000× 缓存、快捷视图命令与任务行/徽标动效（2027-01-02）

> 目标：先同步 `main`；随后对 `apps/desktop-gpui` 与 `apps/mobile-cmp` 按「运行时性能 / 功能覆盖 / UI 表现力」
> 三线继续推进。每个独立阶段从 `main` 开分支、验证通过后立即提交并 `--no-ff` 合入 `main` 并推送。
> 「1000×」口径沿用 docs/63/64/72/91：只对可复算的运行时路径设 ≥1000× 硬门禁（耗时比 + 源码守卫）；
> UI 表现力与功能覆盖用纯逻辑/功能用例、交互回归与静态门禁验收。

## 1. 基线与流程

- 主线同步：`git fetch origin` 后 origin 无新提交，本地 `main` 领先 9 个提交（R88/第五十九轮收口），
  已 `git push origin main` 同步至 `d3662de`；工作区干净。
- 基线（改动前）：GPUI `pure_logic` 247 / `workflow` 4 / `clippy --lib -D warnings` 0 / `gpui-style-audit` 174/174 /
  `gpui-scorecard --gate` 绿；CMP 定向测试与静态门禁全绿，`cmp-scorecard` 自检 35 项、`CommandId` 36 条。
- 构建口径：Windows 11；GPUI 目录级 Rust 1.100 + 显式注入 MSVC / Windows SDK（`INCLUDE`/`LIB`/`RC_PATH`）
  与 `TEMP/TMP` 指向项目内 `target/tmp`；CMP 使用 JDK 25 运行 `./gradlew.bat :composeApp:desktopTest`。

## 2. 提交链（均合入 `main` 并推送）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 一 GPUI 运行时 · Logbook 过滤单槽缓存 + 到期回顾缓存键前置 | `gpui/r89-runtime` | `25fba25` | `7249578` |
| 二 GPUI 功能/UI · 快捷视图 8 档命令 + 侧栏计数徽标淡入 | `gpui/r89-feature-ui` | `9324154` | `4b7d45b` |
| 三 CMP 运行时 · 规划今天预览单槽 memo + 1000× 门禁 | `cmp/r60-runtime` | `b17646e` | `81dc869` |
| 四 CMP 功能/UI · 快捷视图/隐藏已完成命令 + 任务行颜色过渡与卡片路径缓存 | `cmp/r60-feature-ui` | `812d197` | `7e1c253` |
| 五 收口 | `docs/r89-r60-closeout` | 本文档 / PLAN / CHANGELOG / 索引 / 账本 | 见终验合并提交 |

## 3. GPUI R89

### 3.1 运行时性能——Logbook 过滤单槽缓存与到期回顾缓存键前置

- **Logbook 过滤缓存**（`src/logic.rs` 新增 `LogbookFilterCache`）：键 =（快照代次, 本地今日零点,
  `LogbookRange`, `LogbookProject`），命中直接复用 `Rc<Vec<usize>>` 共享只读下标（O(1)），未命中走既有
  `filter_logbook` 全表扫描（含逐完成任务本地日换算）并回填。
- **投影候选集接入**（`src/app/queries.rs::visible_rows`）：Logbook 过滤激活时把缓存下标作为
  `extra_candidates` 交给 `build_list_projection_indexed`，与标签/项目候选集取较短一路；关键词、折叠集、
  工具栏筛选变化触发新行构建时不再重扫全表（`prefilter` 仍保留精确谓词兜底）。
- **到期回顾缓存键前置**（`src/app/queries.rs::review_due_projects`）：缓存键由「今天 day index」改为
  「本地今日零点」，先查缓存命中直接返回，只在未命中时做 chrono 日序号换算——侧栏逐行调用不再每行
  跑一次 `Local.timestamp_millis_opt(...).num_epoch_days`。
- **记分板与门禁**（`examples/scorecard.rs` + `perf-metrics/gpui-scorecard.mjs` +
  `perf-metrics/gpui-scorecard-baselines.json`）：
  - 新增 `logbookFilterScanMs`（`logic::filter_logbook` 全表扫描基线）与 `logbookFilterCachedMs`
    （同键缓存命中 5000 次均摊），断言近 7 天夹具非空且缓存结果与扫描逐项一致；
  - 新增倍率门禁 `logbookFilterSpeedup ≥1000×`（20k/100k）与阈值上限（scan 20/80/300ms、cached 0.01ms）；
  - 源码守卫：`logic.rs` 必须含 `LogbookFilterCache` / `self.key == Some(key)` / 回填路径；`queries.rs` 必须
    接入 `logbook_filter_cache.borrow_mut().get(`；`review_due_projects` 缓存命中判断必须在 chrono 换算之前；
  - `$r89Phase1` 注记本机 dev profile 实测倍率（20k **141,846×** / 100k **992,521×**），其余既有指标沿用 release 基线。
- **用例**：`tests/pure_logic.rs` 新增 `logbook_filter_cache_matches_scan_and_reuses_hit`：初始 Days7/All、
  同键 Rc 指针复用、扩范围、项目筛选、跨日、快照代次变更逐项对拍 `filter_logbook`；`pure_logic` 247→**248**。

### 3.2 功能覆盖 + UI 表现力——快捷视图命令与侧栏计数徽标淡入

- **命令面板快捷视图 8 档**（`src/views/command_palette.rs`）：新增 `QuickViewMyDay/Today/Week/Planned/All/Undone/Done/Favorite`，
  `ALL` 41→**49**，统一归入「视图」分组，补齐中英文检索词（`my day` / `favorite` / `快捷视图` 等）。
- **共用切换入口**（`src/app/navigation.rs`）：抽出 `OrbitApp::select_quick_view`（设置 `QuickView`、持久化选中、
  清保存筛选器、回待办页、收详情、同步视图），命令派发与侧栏快捷行共用，避免两套状态切换逻辑漂移。
- **UI 表现力**（`src/ui/shell.rs` + `src/app/sidebar.rs`）：侧栏快捷视图行与项目行计数徽标在数值变化时
  以 `with_animation` + `ElementId::Name("nav-count-…")` / `"project-count-…"` 播 160ms 淡入
  （`motion::duration` 随减弱动效落 0，终态像素与几何不变）。
- **守卫与用例**：`tests/pure_logic.rs` 命令数断言 41→49 并新增 `my day` / `全部任务` / `favorite` 检索命中；
  `perf-metrics/gpui-style-audit.mjs` 新增 R89 两项守卫、命令数守卫同步 49，**174→176/176**。

## 4. CMP 第六十轮

### 4.1 运行时性能——规划今天预览单槽 memo

- **单槽 memo**（`data/OrbitRepository.kt`）：`dayPlanPreview` 按 `(tasksRevision, 作息偏好, 基准日, 当分钟)`
  构造 `DayPlanKey`，命中 `@Volatile dayPlanMemo` 直接返回；未命中委托新拆出的
  `dayPlanPreviewComputed`（全表 `activeTasks` 扫描 + `planDaySlots` 投影，作为记分板未缓存基线）并回填；
  `restore(snapshot)` 同步清槽。此前每次打开「规划今天」都全表扫 `activeTasks` 且重跑排程投影。
- **记分板与门禁**（`CmpScorecardTest.kt` + `perf-metrics/cmp-scorecard.mjs` + `cmp-scorecard-baselines.json`）：
  - 新增 `planDayScanMs` / `planDayCachedMs` / `planDaySpeedup` 并断言预览结果与未缓存路径逐项一致；
  - 新增门禁 `20000/100000.planDaySpeedup ≥1000×`、`20000/100000.planDayCachedMs ≤0.05ms`；
  - 自检新增 2 项负向断言（20k/100k 倍率不足），35→**37** 项；源码守卫锁定 `DayPlanMemo` / `DayPlanKey` /
    `dayPlanPreviewComputed` 与 `restore` 清槽；基线回写实测（20k **57,702×** / 100k **36,524×**）。
- **用例**：新增 `Round60RuntimeTest`：空库、建任务、加入/移出我的一天、改截止/清截止、改预计时长、完成/
  取消、软删恢复、关闭逾期偏好、改粒度/兜底时长、同分钟推进、跨日、快照回滚逐项对拍。

### 4.2 功能覆盖 + UI 表现力——快捷视图/隐藏已完成命令与任务行/卡片优化

- **命令面板扩展**（`navigation/CommandPalette.kt` + `ui/components/OrbitCommandPalette.kt`）：`CommandId`
  36→**46**，新增 9 档快捷视图直达（我的一天/今天/计划内/近7天/全部任务/未完成/已完成/收藏/无日期）与
  「切换隐藏已完成」；`OrbitAppState` 新增 `openQuickView(view)` 与 `toggleHideCompleted()`，
  侧栏快捷行与命令派发共用（完成档 `showCompletedDefault=true` 语义保持一致）。
- **UI 表现力**：
  - `ui/components/OrbitTaskRow.kt`：截止标签三态色（主题蓝/逾期红/完成灰）与提醒四态色（普通/已触发/完成灰）
    接入 `animateColorAsState` + `orbitTransition(OrbitMotion.fast, OrbitMotion.standard)`（减弱动效直落终态）；
    提醒排序比较器上收为顶层 `REMINDER_ORDER`，行内重组不再逐行组装 comparator。
  - `ui/components/OrbitCardSegment.kt`：由 `drawBehind` 每帧新建 `Path`/`Rect` 改为 `drawWithCache`，
    按 `(size, edge, radius)` 缓存圆角路径与 divider 参数，滚动/重组重绘零路径分配。
- **用例与锚点**：新增 `Round60FeatureTest`（目录登记完整性/检索命中/`openQuickView` spec 语义/隐藏已完成
  开关切换）；`scripts/parity-check.mjs` 增第六十轮锚点；`ktlint-baseline.xml` 随行位移重建。

## 5. 验证结果（2027-01-02）

| 检查 | 结果 |
| --- | --- |
| GPUI `cargo fmt -- --check` | 0 |
| GPUI `cargo check --offline --lib` / `clippy --lib -D warnings` | 通过 / 0 告警 |
| GPUI `pure_logic` / `workflow` | **248 passed** / **4 passed**（×2） |
| GPUI `gpui-style-audit` / `gpui-scorecard --gate` / `--self-test` | **176/176** / `GPUI_SCORECARD_OK` / `GPUI_SCORECARD_SELFTEST_OK` |
| CMP 定向 `desktopTest`（Round60Runtime + Round60Feature + Round58Runtime + Round58Feature + CmpScorecard） | `BUILD SUCCESSFUL`（×2） |
| CMP UI 回归（Round54HoverFocusUiTest + OrbitUiSmokeTest + Round53InteractionUiTest） | `BUILD SUCCESSFUL` |
| CMP `cmp-scorecard --gate` / `--self-test` | `SCORECARD_OK` / `SELF_TEST_OK`（37 项） |
| CMP 静态门禁 | `PARITY_OK`、style-check 通过、`KTLINT_OK`、token-parity 85/85、parity-report 14/14、release-readiness / release-log-check / deps-check 13/13 |
| main 同步 | 四阶段分支提交 `--no-ff` 合入后均推送 `origin/main`，终验工作区干净 |

### 记分板读数（本机实测）

| 指标 | 1000 | 20000 | 100000 |
| --- | ---: | ---: | ---: |
| GPUI `logbookFilterScanMs` | 0.3987 | 6.0001 | 32.7532 |
| GPUI `logbookFilterCachedMs` | 0.000042 | 0.0000423 | 0.000033 |
| GPUI `logbookFilterSpeedup`（门禁 ≥1000×） | 9,493× | **141,846×** | **992,521×** |
| CMP `planDayScanMs` | 1.147 | 11.448 | 7.824 |
| CMP `planDayCachedMs` | 0.000677 | 0.000198 | 0.000214 |
| CMP `planDaySpeedup`（门禁 ≥1000×） | 1,694× | **57,702×** | **36,524×** |

- GPUI 新指标为本机 dev profile 实测（相对倍率不依赖构建档位）；CMP 记分板为 JDK 25 desktopTest 实测。
- 注：CMP 100k `planDayScanMs` 低于 20k 为 JIT 预热/GC 抖动；100k 倍率仍远超 1000× 门禁。

## 6. 边界（如实登记）

- GPUI 本轮完成 `fmt` / `check --lib` / `clippy --lib -D warnings` / `pure_logic` / `workflow` / scorecard 示例（dev profile）
  与全部静态门禁；**未重跑** `ui_behavior`（`--features ui-test`）、release 构建/安装包/真窗几何/逐帧录屏，
  未在 macOS / Linux 验收；侧栏计数徽标淡入与命令面板新增项由纯逻辑 + 样式审计锁定，未做逐帧录屏。
- CMP 本轮为 JDK 25 桌面 JVM Skiko Compose UI 测试与定向套件实测；**未在 Android / iOS 真机验收**，未跑完整
  500+ `desktopTest` 全量套件，未重跑三端打包产物；`OrbitCardSegment` 路径缓存未做真机帧耗时采样。
- 运行时缓存均为单槽 O(1) 命中语义（首次未命中仍执行原全表路径）；缓存键含快照代次/修订号，本地写/重载/
  restore 后自动失效，`pure_logic`/`Round60RuntimeTest` 已覆盖跨日、偏好变化、快照回滚等失效路径。
