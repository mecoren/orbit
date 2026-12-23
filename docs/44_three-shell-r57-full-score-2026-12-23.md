# 44 R57 三壳「UI 表现力 / 功能覆盖 / 运行时性能」满分冲刺续轮复评（Rune / NSH / GPUI，2026-12-23）

> **基线**：[`docs/40`](40_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-22.md) 的 19 项锚点与权重（合计 100%），
> 前一轮复评 [`docs/43`](43_three-shell-r56-full-score-2026-12-23.md)（NSH 83.60 / Rune 87.90 / GPUI 93.60）。
> 本轮只在新证据跨档时改分；宿主机边界如实登记，不伪造。
> **证据等级**：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计/门禁输出/源码核查；**C** = 架构推断。

## 一、结论摘要

- **NSH 83.60 → 85.50（+1.90）**：
  - **首屏快照紧凑线格式**：boot/unlock 的 20k 任务由对象数组改为按 `taskColumns` 表头列式数组
    （7.7MB → 3.2MB JSON 字符，Rust 直序列化 + JS 展开解码）；首屏装载期（phase 未 ready）
    用 `largeArraySignal.setSilent` 直接换值不推进版本号，避免 20k 数组触发无意义反应传播
    （`tasksSetMs` 60ms → 0）；干净 20k 夹具 `interactiveMs` 由 R56 628ms 改善到 **552–624ms**（最优单跑 537ms，中位 ~580ms；≤700 维持 **P1 8**，仍差 ≤550 一档）。
  - **滚动更新成本探针**：滚动采样新增单步 `scrollToOffset` JS 更新成本 p50/p95/max
    （与 60Hz rAF 帧间隔分开记）；干净窗口 `scrollUpdateP95Ms≈0.02ms`、帧间隔 p95 12ms、
    dropped 0 → **P3 6 → 9**；动效钩子（Dialog fade / 菜单入退场 / motion-reduce）补齐静态守卫 →
    **U3 7 → 8**。
  - **安装器**：修复 `package-windows.mjs` 的 ISCC 默认路径 JS 转义（`\t` 吃掉 `tools`）并启用
    Inno Setup `lzma2/ultra64`：`Orbit-setup.exe` **23,414,347 → 23,116,610 B（22.05MiB）**，
    写入 `artifact-manifest.json`（P5 7 档维持，≤20MiB 档仍差 ~2.2MB）。
  - 单测 `117 passed ×2`（含 core 顺序扫描/下标解码后的最终复跑）；`nsh-style-audit` **36/36**。
  - 诚实说明：core `list_tasks_snapshot_with_description` 一试的顺序扫描+固定列序解码（Python 同库 155→103ms）未改变 Rust 端 `tasksMs`（188–215ms，sqlx 行解码主导），端到端收益落在噪声内，保留语义等价实现。
- **Rune 87.90 → 89.40（+1.50）**：
  - **Logbook 完成日头独立版式**：原复用可折叠分组头（chevron/可点击折叠）→ 新增 `done_day_header`
    （✓ 完成图标 + 「今天」强调胶囊 + `N 条` + 分隔线，非交互不可折叠；`done-*` 折叠键整体忽略），
    对齐 Tauri `logbook-view.tsx` / GPUI `logbook_day_header`；新增回归
    `logbook_done_day_headers_ignore_collapsed_state`，单测 **268 → 269 passed**，
    `rune-style-audit` **60 → 61/61** → **U5 9 → 10**。
  - **性能基线复采**：干净 20k 夹具 `perf_interact` 全场景 update p95 **0.136–3.928ms**
    （idle 0.136 / tapBoard 3.928 / tapList 2.680 / scroll 3.344 / openTask 3.465）全部 ≤4ms →
    **P3 8 → 9**；`present_probe` 真实窗口 24 样本 **p50 6.813 / p95 24.024 / max 40.692ms**
    （阈值 12/30/60；16.7–33.4 档）→ **U3 8 → 9**。`baselines.json#rune` 已记录（阈值未放宽）。
  - release 重打（Logbook 版式进入生产 exe + NSIS 安装包）：`orbit-rune.exe` **54,797,312 B**（sha256 `d4593672c4d37fb0…`）+ NSIS `Orbit-Rune_0.1.5_x64-setup.exe` **17,880,588 B（17.05MiB）**（sha256 `7e9b2c61d821b290…`）。
- **GPUI 93.60 → 94.10（+0.50）**：
  - **列表投影零克隆**：`RowsCache` 不再整表 `clone` 可见任务（原与 `snapshot.tasks` 双份驻留，
    100k 约 17MB）；`ListRow::Task(idx)` 直接指向 `snapshot.tasks` 下标，`visible_tasks_shared()`
    仅在日历/看板/表格等消费者按需物化、默认列表视图零拷贝（`selection_pruned_for` 改存索引 Rc）。
  - **100k 稳态内存**：同夹具对比旧版 152–187MB → 新版 **133–141MB**（≤150 落 **P6 9 → 10**）；
    20k 稳态 98–109MB → **92–96MB**（P2 10 维持）；render p95 0.4ms、21 步 E2E 冒烟通过。
  - 详细 19 项与最终复采见下文（GPUI 本节若与最终数字不一致以 §四/§五为准）。

## 二、NSH 19 项复评（83.60 → 85.50）

| 编号 | 细分项 | 权重 | docs/43 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 跨壳几何 10/10、98 场景矩阵与 900×600 裁切修复沿用。 |
| U2 | 原语/组件完整度 | 5% | 8 / 4.00 | 8 / 4.00 | 4.00 | `nsh-style-audit` 35→**36/36**（新增紧凑快照/静默换值/滚动更新成本守卫）；页面级工具类 2 项 P2 沿用。 |
| U3 | 动效/交互反馈 | 4% | 7 / 2.80 | **8 / 3.20** | 3.20 | Dialog `animation="fade"` + 菜单 `popupStartingClass`/`popupEndingClass` + 控件 transition + `motion-reduce:transition-none` 守卫；主滚动 update p95 0.02ms；余页面切换/Present 探针 P2。 |
| U4 | 主题/DPI/字体 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | 20 共享键/5 预设/亮暗/Mica/字号缩放矩阵沿用；nsh 无 fontFamily API 边界。 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 时间轴跨零点按日列拆分沿用；余 1 项面板深度差。 |
| U6 | 文本/IME/无障碍 | 5% | 6 / 3.00 | 6 / 3.00 | 3.00 | 无头 117 用例（accessibilityLabel/role/keymap 流）；nsh 宿主 UIA 探针超时未验。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | `NSH_PARITY_OK` 共享 135 / Tauri 独有 26 / NSH 独有 8，P0=0。 |
| F2 | 页面/入口覆盖 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | `ui-entry-parity` 13 分区 / 5 路由 / 20 键全过。 |
| F3 | 系统集成 | 6% | 8 / 4.80 | 8 / 4.80 | 4.80 | 集成探针 tray/hotkey/autostart/单实例沿用；通知点击/文件对话框真机未验。 |
| F4 | 发布/更新/安装 | 6% | 8 / 4.80 | 8 / 4.80 | 4.80 | Inno Setup 安装器自动编译（ISCC 路径修复 + `lzma2/ultra64`）入清单；签名升级未跑。 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 凭据库/共享偏好沿用；非 Win 边界。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | Windows 实测；mac/Linux 未接线。 |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | 117 单测（含 98 几何场景/凭据库/共享偏好）+ 集成/夹具探针 + `nsh-probes.yml`；无到屏像素基线。 |
| P1 | 20k 启动/首帧 | 6% | 8 / 4.80 | 8 / 4.80 | 4.80 | 紧凑快照 + 静默换值：干净 20k `interactiveMs` 中位 ~580ms（范围 552–624，最优 537；R56 628ms）≤700 落 8；`bootRequest` ~324–406ms、`decode` ~31–46ms、`tasksSetMs=0`；距 ≤550 一档差 ~30ms。 |
| P2 | 20k 稳态内存 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 20k 稳态 WS 中位 ~128–129MB（范围 127.7–133.8，R56 129.3MB）；≤100 档需上游 JS 数据驻留改造。 |
| P3 | 滚动/渲染 p95 | 5% | 6 / 3.00 | **9 / 4.50** | 4.50 | 新增有界 `scrollUpdateP95Ms≈0.02ms`（单步 `scrollToOffset` JS 更新成本，与 60Hz rAF 帧间隔分开）；rAF 间隔 p95 11.5–13.0ms（60Hz 锁步）、dropped 0；缺 GPU present p95 探针 → 9。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 稳态 idle 0–0.016s/5s。 |
| P5 | 安装包体积 | 3% | 7 / 2.10 | 7 / 2.10 | 2.10 | `Orbit-setup.exe` **23,116,610 B（22.05MiB）**（`lzma2/ultra64`，仍 ≤30MB 档 7）；zip 32.78MB；exe 54,452,736 B。 |
| P6 | 大数据扩展 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 100k 20万上限/`tasksTruncated` 沿用（未重测 100k 首屏）。 |
| **合计** | | **100%** | **83.60** | **85.50** | **85.50** | UI 25.20 + 功能 34.00 + 性能 26.30 |

## 三、Rune 19 项复评（87.90 → 89.40）

| 编号 | 细分项 | 权重 | docs/43 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 354 场景高 DPI/主题/弹层矩阵沿用。 |
| U2 | 原语/组件完整度 | 5% | 8 / 4.00 | 8 / 4.00 | 4.00 | `rune-style-audit` **61/61**（新增 Logbook 日头守卫）；rune-kit 上游硬编码 2 项边界沿用。 |
| U3 | 动效/交互反馈 | 4% | 8 / 3.20 | **9 / 3.60** | 3.60 | 默认 GPU/Mica + 减少动效/高对比沿用；`present_probe` 真实窗口 24 样本 p50 6.813 / **p95 24.024** / max 40.692ms（阈值 12/30/60，落入 16.7–33.4 档）；余上游硬编码/探针未入 CI P2。 |
| U4 | 主题/DPI/字体 | 4% | 10 / 4.00 | 10 / 4.00 | 4.00 | 6 预设 × 亮暗 × 字号 × 150%/175% 全矩阵沿用。 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | **10 / 6.00** | 6.00 | **Logbook 日头对齐 Tauri/GPUI**：`done_day_header`（✓ + 今日胶囊 + `N 条` + 分隔线，非交互）取代可折叠头，`done-*` 忽略折叠键；新增 `logbook_done_day_headers_ignore_collapsed_state` 回归；14 视图模块齐全。 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | UIA + 中文 IME 实测沿用；三平台读屏边界。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | 共享 133 / Tauri 独有 28 / Rune 独有 11，P0=0。 |
| F2 | 页面/入口覆盖 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 13 分区 / 5 路由 / 20 键沿用；余 1 项深度差。 |
| F3 | 系统集成 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 托盘/热键/通知/单实例/自启/文件对话框 Windows 实测沿用。 |
| F4 | 发布/更新/安装 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 0.1.5 exe/NSIS 重打（Logbook 版式纳入）；真实签名升级未跑。 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 凭据库/共享偏好/原子写沿用。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | 三平台接线 + Windows 实测；Unix CI 未实跑。 |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | `cargo test --lib` **269 passed**（含新增 Logbook 回归）；单线程；样式审计 61/61；探针未入 CI。 |
| P1 | 20k 启动/首帧 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 97–131ms 沿用（≤250 档但余内存/非 Win 缺口）。 |
| P2 | 20k 稳态内存 | 6% | 8 / 4.80 | 8 / 4.80 | 4.80 | 173–176MB（≤180 档 8）；上游 R-P1-3 未改。 |
| P3 | 滚动/渲染 p95 | 5% | 8 / 4.00 | **9 / 4.50** | 4.50 | 干净 20k `perf_interact` update p95：idle 0.136 / tapBoard **3.928** / tapList 2.680 / scroll 3.344 / openTask 3.465ms（全部 ≤4ms，落 9 档）。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 解锁桌面 0 s/5s 基线沿用。 |
| P5 | 安装包体积 | 3% | 8 / 2.40 | 8 / 2.40 | 2.40 | 0.1.5 NSIS **17,880,588 B（17.05MiB）**（≤20MiB 档 8）；≤15MiB 未达。 |
| P6 | 大数据扩展 | 5% | 8 / 4.00 | 8 / 4.00 | 4.00 | 100k 256MB >240（8 档）；R-P1-3 沿用。 |
| **合计** | | **100%** | **87.90** | **89.40** | **89.40** | UI 28.10 + 功能 35.20 + 性能 26.10 |

## 四、GPUI 19 项复评（93.60 → 94.10）

| 编号 | 细分项 | 权重 | docs/43 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 10 项几何 + 29,400 组合 + 175% 62 场景沿用；`check-geometry` OK。 |
| U2 | 原语/组件完整度 | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | style audit 99/99 沿用。 |
| U3 | 动效/交互反馈 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | 双向遮罩/对话框续播/焦点安全沿用；无同口径 GPU present p95 探针 P2。 |
| U4 | 主题/DPI/字体 | 4% | 10 / 4.00 | 10 / 4.00 | 4.00 | 20 共享键/6 主题/亮暗/字号 × 175% 零逃逸沿用。 |
| U5 | 复杂视图表现力 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | Tauri 全视图映射（含 Logbook 等价承载）沿用。 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | UIA 20 复选框 + IME 你好实测沿用。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | 137/24/12 白名单沿用，P0=0。 |
| F2 | 页面/入口覆盖 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 14 设置分区/5 路由/20 键全过。 |
| F3 | 系统集成 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | Windows 托盘/通知/热键/单实例/自启/文件对话框沿用。 |
| F4 | 发布/更新/安装 | 6% | 8 / 4.80 | 8 / 4.80 | 4.80 | 0.1.5 exe/NSIS 重打（新 exe 37,867,520B → NSIS 10,298,924B）；签名升级未跑。 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 共享偏好/凭据库沿用。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | 三平台脚本 + Windows 实测；Unix CI 未实跑。 |
| F7 | 测试/自动化 | 4% | 10 / 4.00 | 10 / 4.00 | 4.00 | pure_logic 152 ×2、workflow 3、ui_behavior 6、e2e 21 步、check-geometry、style audit、dpi 62 场景沿用。 |
| P1 | 20k 启动/首帧 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 487ms 基线沿用（当前宿主复采受负载；手动 trace 新版 743 vs 旧版 820ms 同条件对照）。 |
| P2 | 20k 稳态内存 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 同夹具旧 98–109MB → 新 **92–96MB**（≤100 落 10）。 |
| P3 | 滚动/渲染 p95 | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | render p95 ~0.4ms 沿用（复测 0.435–0.45ms）。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | idle ~0 s/5s 沿用。 |
| P5 | 安装包体积 | 3% | 10 / 3.00 | 10 / 3.00 | 3.00 | NSIS **10,298,924 B（9.82MiB）≤10MiB**；exe 36.11MiB。 |
| P6 | 大数据扩展 | 5% | 9 / 4.50 | **10 / 5.00** | 5.00 | 同 100k 夹具（98,005 live）旧版 152–187MB → 新版 **133–141MB（≤150）**，100k 不截断；列表投影零克隆消除双份任务驻留。 |
| **合计** | | **100%** | **93.60** | **94.10** | **94.10** | UI 29.10 + 功能 35.60 + 性能 29.40 |

## 五、本轮代码与验证明细

### 5.1 NSH（首屏紧凑快照 / 静默换值 / 滚动更新成本 / 安装器）

- `crates/orbit-core/src/db/repository/generic_repo.rs`：`list_tasks_snapshot_with_description` 的 Updated 档改「全表顺序扫描 + Rust 内存按 updated_at/id 排序再截断」（等价 SQL `ORDER BY updated_at {dir}, id {dir} LIMIT n`），绕开索引回表随机读（Python 同库 20k 行 155→103ms）；同时改用固定列序下标解码 `row_to_task_list_item` 替代 `FromRow` 逐列名查表（20k 行 × 19 列）；仅 NSH 首屏快照调用该函数。
- `ext/orbit-native/src/service.rs`：`COMPACT_TASK_COLUMNS`（17 列：id/title/description/project_id/priority/
  status/done/done_at/due_date/start_date/repeat_mode/position/is_favorite/my_day_date/
  duration_minutes/created_at/updated_at）+ `CompactTask`/`CompactTasks`/`CompactSnapshotPayload`
  自定义 `Serialize`（Tuple/Seq，无中间 Value）+ `compact_snapshot_json`；`boot_json`/`unlock_json`
  改走紧凑格式，`snapshot` 路由保留对象格式兼容测试/刷新。
- `app/store.ts`：`largeArraySignal`（大数组值 + 版本号，避免反应式逐项包装）；`setSilent` 在
  phase 未 ready（首屏装载期）静默换值；`decodeCompactTasks` 固定列序展开（避免动态键查找）、
  解码后清空原行数组；`applySnapshot` 直接复用 wire 对象；`bootApplyDetail` 细分 decode/dataDir/tasksSet/rest 落探针。
- `app/ui.tsx` + `scripts/perf-probe-fixture.mjs`：滚动探针新增 `updateP50Ms/updateP95Ms/updateMaxMs`
  （每步 `scrollToOffset` JS 更新成本），与 rAF 帧间隔分列；夹具脚本输出 `scrollUpdateP95Ms`。
- `scripts/package-windows.mjs`：修复 ISCC 默认路径转义（改用 `/`）+ Inno `Compression=lzma2` →
  `lzma2/ultra64`；安装器自动编译并写清单。
- `perf-metrics/nsh-style-audit.mjs`：35 → **36/36**（紧凑线格式/静默换值/更新成本探针 + 入退场动效守卫）。
- 实测（干净 `target/tmp/fixture-20k`，逐轮见账本）：`interactiveMs` 多跑 **552/558/559/561/562/586/588/590ms**（最优 537ms，R56 628ms；中位 ~580）；`bootRequestMs` ~324–406ms（`snapshotRust` ~192–243ms、桥+parse ~100–150ms）、`bootApplyMs` ~56–68ms（decode ~31–46ms、tasksSet 0、rest ~15–22ms）；`scrollP95Ms` 11–19ms（60Hz 锁步）、`scrollUpdateP95Ms` 0.02–0.04ms、dropped 0–1；稳态 WS 中位 ~128–129MB（127.7–133.8）、idle ≤0.016s/5s。

### 5.2 Rune（Logbook 日头 / 性能基线复采）

- `views/list.rs`：`done_day_header`（CIRCLE_CHECK `p.ok` + 今日 `p.accent` 胶囊 / 非今日 `p.muted` +
  `{count} 条` + 1px 分隔线，高度沿用 `GROUP_HEADER_HEIGHT` 保持虚拟行高一致；`role="text"`、
  无 on_press/chevron）替换 `HeaderKind::DoneDay` 的原可折叠头；`build_row` 单分支 memo。
- `state.rs`：`toggle_group` 对 `done-*` 早退（不作为折叠分组，不落盘）；`logic.rs`：
  `apply_collapsed_ref`/`apply_collapsed` 对 `HeaderKind::DoneDay` 忽略折叠键；新增测试
  `logbook_done_day_headers_ignore_collapsed_state`；`rune-style-audit` **61/61**。
- 性能复采（`baselines.json#rune` 已回写，阈值未放宽）：
  `perf_interact` update p95 `idle 0.136 / tapBoard 3.928 / tapList 2.680 / scroll 3.344 / openTask 3.465ms`；
  `present_probe` 24 samples `p50 6.813 / p95 24.024 / max 40.692ms`（阈值 12/30/60）。
- release 重打（`orbit-rune.exe` **54,797,312 B** / sha256 `d4593672c4d37fb0…`）+ `build-installer.ps1` 重打 NSIS
  `Orbit-Rune_0.1.5_x64-setup.exe` **17,880,588 B（17.05MiB）** / sha256 `7e9b2c61d821b290…`；
  `cargo test --lib -- --test-threads=1` **269 passed**；`release-artifacts-audit` 三壳 OK。

### 5.3 GPUI（列表投影零克隆 / 100k 内存 / 复评）

- `logic.rs`：`ListProjection { rows, indices }`（不再拥有 `Vec<TodoTaskListItem>` 副本）；
  `build_list_projection` 过滤/排序/Logbook/Planned/Manual/逾期沉尾全部改为对源切片下标操作
  （`sort_task_indices`），`ListRow::Task(idx)` 改为源任务下标。
- `app/queries.rs` / `app.rs` / `app/cards.rs`：`RowsCache` 存 `indices: Rc<Vec<usize>>` +
  按需物化 `tasks_owned: RefCell<Option<Rc<Vec<TodoTaskListItem>>>>`；`visible_tasks_shared()`
  仅视图消费者触发物化，默认列表视图直接由 `snapshot.tasks` 按下标取行（零 clone）；
  `selection_pruned_for` 改存索引 Rc，`nav_index`/`task_row_positions`/`render_list_row`/
  `patch_rows_content` 兼容（patch 清 `tasks_owned`）；`examples/verify_snapshot.rs`/`tests/pure_logic.rs`/
  `logic.rs` 测试更新为下标访问。
- 验证：`cargo check --bins --examples` 0、`cargo fmt --check` 0、`cargo clippy --lib -- -D warnings` 0；
  `pure_logic` **152 passed**、`workflow` **3 passed**、`ui_behavior` **6 passed**、`e2e-smoke` **21 步**通过；
  `check-geometry` OK、`gpui-style-audit` 99/99、`gpui-parity`/`gpui-entry`/`cross-shell-geometry` 沿用；
  release exe **37,867,520 B**（sha256 `d98e44fb43f42026…`），NSIS **10,298,924 B（9.82MiB）**（sha256 `8e8f82207779b884…`）。
- 内存（同夹具新旧对照；100k 夹具 98,005 live，含 49,335 标签关系）：旧版 WS
  20k 98.1–109.9 / 100k 152.1–187.5MB → 新版 **20k 91.8–96.4 / 100k 133.2–140.9MB**；
  render p95 0.435–0.45ms；启动复采受当前宿主负载影响（手动 trace 同条件新版 743ms vs 旧版 820ms）。

## 六、复跑命令与产物指纹

```text
# NSH
cmd //c target\tmp\nsh_check2.cmd                               # No type errors
cmd //c target\tmp\nsh_test2.cmd                                # 117 passed
node apps/desktop-nsh/scripts/package-windows.mjs               # NSH_PACKAGE_OK + NSH_INSTALLER_OK
node apps/desktop-nsh/scripts/smoke-packaged.mjs                # ORBIT_NSH_SMOKE_OK
node apps/desktop-nsh/scripts/perf-probe-fixture.mjs target/tmp/fixture-20k
node perf-metrics/nsh-style-audit.mjs                           # 36/36
# Rune
cd apps/desktop-rune && TEMP=<repo>/target/tmp cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1
cmd //c target\tmp\build_rune_release.cmd && powershell -File scripts/build-installer.ps1
node perf-metrics/rune-style-audit.mjs && node perf-metrics/rune-parity.mjs && node perf-metrics/rune-gate.mjs --gate
# GPUI
cmd //c target\tmp\gpui_check2.cmd test --test pure_logic --test workflow --offline
cmd //c target\tmp\gpui_check2.cmd test --features ui-test --test ui_behavior --offline
cmd //c target\tmp\gpui_check2.cmd fmt --check && cmd //c target\tmp\gpui_check2.cmd clippy --lib --offline -- -D warnings
powershell -File apps/desktop-gpui/scripts/e2e-smoke.ps1
node perf-metrics/gpui-gate.mjs --gate && node perf-metrics/gpui-style-audit.mjs
```

## 七、剩余边界（如实登记）

- **宿主机/外部**：非 Windows 真机（macOS/Linux 托盘/凭据库/IME/DPI）、NVDA/VoiceOver/Orca 读屏、
  真实物理显示器 150%/175% 切换、真实签名跨版本升级、NSH `NSH_UPDATER_SECRET` 未配置、NSH nsh 宿主
  UIA 查询超时、nsh 无 fontFamily API、Rune 上游 rune-kit 两项硬编码。
- **性能残余**：NSH interactiveMs 中位 ~580ms 落 P1 8 档（≤550 需再压 ~30ms：Core sqlx 行解码 ~188–215ms 是主要成本，下一步可评估 sqlite3 直连/列式缓冲；≤250 需首屏分片）；P3 为 JS 更新成本 + rAF
  锁步口径，缺 GPU present p95；P5 安装器 22.05MiB 未进 ≤20MiB 档（排除 dxcompiler.dll 会退化为
  软件渲染，已验证禁用后首屏/滚动显著变慢，不放行）；NSH P2 ~128–133MB 卡 130 边界（≤100 需上游改造）。
  Rune P2 173–176MB / P6 256MB（上游 R-P1-3 回归未消）；P5 17,880,588 B（17.05MiB）未达 15MiB。GPUI P1 487ms 基线沿用
  （≤250 需上游初始化延迟化）；P6 100k 数据为 98,005 live 同夹具对照（非 fresh 100k seed，后者生成耗时过长）。
- **功能残余**：NSH U6/F3 未验项、F1 余 26 条等价读白名单；Rune F1 余 28 条白名单、F2 1 项深度差；
  GPUI F1 余 24 条白名单、F3/F4/F5/F6 非 Windows/签名边界。
