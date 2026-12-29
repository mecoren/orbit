# 73 GPUI R71：依赖追新 / 功能对齐审计 / UI 优化 / 渲染热路径性能（2026-12-29）

> 目标：按「拉取主线 → 最新技术栈 → 功能对齐 Tauri → UI 优化 → 性能优化 → 收口」端到端完成 GPUI 桌面壳 R71 交付。
> 技术栈追新要求：`gpui` 与 `gpui-kit` 必须使用互联网最新版本（含测试/预发布），不得用旧版替代。本日 crates.io 实测：`gpui` 最新 `0.3.0`（2026-12-09 发布，无更新预发布线）、`gpui-kit` 最新 `1.2.0`（2026-12-28 发布）；仓库原锁 `gpui-kit =1.1.0`，本轮升到 `=1.2.0`。
> 流程：每阶段独立分支 → 校验 → `--no-ff` 合并 `main` → 推送；收口文档与索引单独提交。

## 一、实施计划（发布前制定，按序执行）

| 节点 | 内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| 0-1 | 主线同步 + 分支清点；`gpui-kit 1.1.0 → 1.2.0`，全链版本登记同步（about_data/OSS/docs20/parity-report/Cargo.lock） | 主干最新；`gpui-kit =1.2.0` + `gpui =0.3.0` 全链一致；1.2 行为变更影响面逐条核对 | `parity-report` 引擎项 PASS；`check/clippy/fmt` 0；纯逻辑/工作流/UI 行为用例不减且全绿 | 20min |
| 0-2 | 修复主线已红的 `gpui-style-audit`（撤除状态栏后仍校验 `STATUS_HEIGHT`）与陈旧 DPI 注释 | style audit 全绿，几何守卫与现行设计一致 | `GPUI_STYLE_AUDIT_OK` | 10min |
| 1-1 | Tauri↔GPUI 用户可见功能面复核（设置 14 分区 / 详情 9 区块 / 列表·看板·表格·日历·矩阵 / 快加 NLP / 模板·筛选器·回顾·分诊·同步备份·诊断·更新） | 差集逐项归因；核心 API 对齐 138/23/15；无遗漏功能点 | `gpui-parity` / `ui-entry-parity` / 审计表落盘 | 20min |
| 1-2 | 修复审计发现的真实功能缺陷：缓存标题栏/动作行丢原生 `WindowControlArea` 命中；列表隐藏行尾快捷钮进 Tab 顺序 | 原生拖动/窗控命中恢复；隐藏快捷钮不落隐形焦点；回归测试与守卫 | `pure_logic` 含 `window_control_chrome_is_not_cached`；style audit 新守卫 | 30min |
| 2-1 | UI 优化（Arke 语言内）：列表元信息收缩、表格默认列宽、详情窄面板标题、Logbook 标签宽度、行焦点环 | 实机/截图目检无明显截断/错位；保持 Arke 双色板与几何基线 | debug 实机 10 场景截图目检；`check-geometry` OK ×2；`pure_logic` / `clippy` / `fmt` 0 | 35min |
| 3-1 | 渲染热路径性能：项目/标签共享映射改 `SharedString`，每行只取前 2 标签 | 可见行渲染不再每帧克隆项目/标签文本；`+N` 语义与全视图一致 | 源码守卫 + 全量测试/静态门禁全绿；记分板/探针门禁不回归 | 30min |
| 4 | 收口：docs/73 + CHANGELOG + docs/README + AGENTS + 全量门禁 + release 构建与到屏验证 | 主线可运行；HEAD==origin/main、工作区干净；边界如实登记 | 全部检查通过（或环境边界如实记录） | 25min |

## 二、提交链（均合入 `main`）

| 步骤 | 分支 | 功能提交 | 合并提交 |
| --- | --- | --- | --- |
| 阶段 0 技术栈追新与基线修复 | `gpui/r71-phase0-stack` | `a68d4db` | `89e3f2a` |
| 阶段 1 功能对齐审计与原生命中/焦点修复 | `gpui/r71-phase1-parity` | `17d064a` | `e1bfc45` |
| 阶段 2 UI 优化 | `gpui/r71-phase2-ui` | `30866f9` | `6621a37` |
| 阶段 3 渲染热路径性能 | `gpui/r71-phase3-perf` | `cd76c03` | `2234736` |
| 阶段 4 收口 | `gpui/r71-closeout` | 本文档 / CHANGELOG / 索引 / AGENTS | 见终验提交 |

## 三、阶段 0：技术栈追新与基线修复

### 3.1 `gpui-kit 1.1.0 → 1.2.0`（`gpui 0.3.0` 维持最新）

- crates.io 查询：`gpui` 最新 `0.3.0`（无更新版本/预发布）；`gpui-kit` 最新 `1.2.0`（2026-12-28T06:48Z 发布）。
- `apps/desktop-gpui/Cargo.toml` 精确锁 `gpui-kit = "=1.2.0"`；`cargo update -p gpui-kit --precise 1.2.0` 同步 lock：`gpui-base` / `gpui-component` / `gpui-component-macros` / `gpui-kit-assets` 1.1.0 → **1.2.0**，传递 `gpui-fast*` 0.1.24 → **0.1.25**（官方 `gpui` 0.3.0 后端不编译 gpui-fast）。
- 全链版本登记同步：`about_data.rs` `ENGINE_LABEL` / `TECH_STACK_LABEL` / `COMPONENTS`、`crates/orbit-core/src/models/oss_components/data.rs`、`docs/20` 锁版表与升级评估、`scripts/parity-report.mjs` 引擎项（含 lock/about/oss/docs20 校验，`PARITY_REPORT_OK 14/14`）。
- 1.2 行为变更逐条核对（release notes「Upgrading from 1.1」）：`AlertDialog` Primary 聚焦（本壳确认弹层为自绘 `Role::AlertDialog`，未接库内 AlertDialog）、`ToggleGroup` 单 tab stop（自绘开关/分段）、`AppMenuBar` Alt/F10（未接）、菜单打开高亮已选项（自绘 `ui::menu`）、滚动条常显（Windows 无此分支）、`NumberInput` 步进（未用库组件）、`TextView` 跳过 title/style/script（自绘 Markdown 预览）、`overflow_x_scroll` 顺序（未叠用）。结论：**无 API 删除/签名变更，无需迁移调用点**。
- 升级后首次全量编译受并发会话争用约 38 分钟，增量检查/测试恢复正常。

### 3.2 基线风格守卫修复

- 主线 `950875e` 已撤除底部 24px 状态栏并删除 `STATUS_HEIGHT`，但 `perf-metrics/gpui-style-audit.mjs` 仍校验该常量，基线 124/125 红。删除陈旧「状态行 24」几何项，并清理 `scripts/dpi-matrix-probe.mjs` 注释中的状态行残留；`GPUI_STYLE_AUDIT_OK（124/124）`。
- 验证：`cargo fmt --check` 0；`check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0；`pure_logic` **220**、`workflow` **4**、`ui_behavior` **11** 全通过；`gpui-parity` 138 / Tauri 独有 23 / GPUI 独有 15；`gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 违规。

## 四、阶段 1：功能对齐（Tauri 为唯一基准）

### 4.1 Tauri↔GPUI 用户可见功能审计

按模块核对（`gpui-parity` 138 共享核心 API 已全绿，下列为 UI/行为级复核）：

| 维度 | Tauri 参考 | GPUI 现状 | 结论 |
| --- | --- | --- | --- |
| 顶层与设置 | 待办/回收站/统计/回顾/设置/关于；13 类设置（含测试数据 DEV） | 5 路由 + 14 分区（含独立备份/测试数据/关于） | 对齐（多出备份分区） |
| 详情 9 区块 | 属性网格 / 描述 / 子任务 / 标签 / 提醒 / 关联 / 评论 / 附件 / 历史 | 全部实现；含粘贴截图、拖放附件、图片预览、子任务上提/升级、关联搜索、活动分页 | 对齐 |
| 视图 | 列表 / 看板 / 表格 / 日历五档 / 四象限 / Logbook / 回顾中心 | 全部实现；列表 56 双行留白、Logbook 账本、日历五档、矩阵/看板/表格 | 对齐 |
| 快加与编辑 | NLP v2、四弹层、模板预填、新建抽屉完整字段 | `quick_add.rs` NLP 移植 + 快捷弹层 + 模板按钮/预填 + `views/create.rs` | 对齐 |
| 流程面板 | 规划今天（作息）、分诊、周回顾、项目回顾、保存筛选器、标签管理 | `plan_day` / `triage` / `weekly_review` / `review` / `saved_filter` / `label_manager` | 对齐 |
| 同步/备份/更新 | WebDAV/S3、E2E 两代密码、冲突 diff 恢复、全量/云备份、更新检查与下载、诊断/孤儿附件/分桶 GC | 全部接通 core 对应 API；独立 `latest-gpui.json` 更新链 | 对齐 |
| 桌面系统集成 | 托盘/关闭驻留/首次提示、开机自启、全局热键、单实例、通知历史、计划通知 | 托盘菜单（显示/隐藏/新建/退出）、`--hidden` 自启、热键、单实例、通知历史与计划通知 | 对齐 |
| 主题/外观 | 预设色板 + 自定义强调色 + 自定义主题 UI | **Arke 双色板（浅色飞书/深色 Linear）+ 字体/字号/字重/密度/减弱动效**；预设/强调色 UI 为 R69 Arke 收口刻意撤除，`style-audit` 已守「无预设/强调色 UI 入口」 | 按「现有 UI 为准」保留，不作功能缺口回退 |

结论：功能模块与业务能力无遗漏；核心 API 对齐 138 项；Tauri 独有的 23 项均已在白名单写明由 GPUI 本地快照/聚合覆盖。

### 4.2 修复一：缓存标题栏/页面动作行丢原生 `WindowControlArea` 命中

- **根因**：官方 `gpui 0.3.0` 的 `ViewElement::cached` 复用帧调用 `window.reuse_paint`，不重放子树 `paint`；标题栏与页面动作行的 `WindowControlArea::Drag` / 窗控三键热区在 `div.paint` 时调用 `insert_window_control_hitbox` 写入 `next_frame`，而 `window_control_hitboxes` 每帧 `draw` 先 `clear()` —— 缓存命中帧会丢拖动空白区与最小化/最大化/关闭的系统命中（此前 `0423bc1` 修过又被 `116a1a6` revert）。
- **修复**：`app.rs` 移除 `toolbar_view` / `page_bar_view` 缓存字段，标题栏与待办页动作行改回根视图每帧绘制；`chrome.rs` 移除 `ChromeKind::Toolbar` / `PageBar` 分支；恢复 `pure_logic::window_control_chrome_is_not_cached` 回归测试。
- 保留缓存：待办页内容 / 列表主体继续独立 `.cached`（不含原生 WindowControlArea，滚动收益不变）。

### 4.3 修复二：列表隐藏态行尾快捷钮不再进入 Tab 隐形焦点

- **根因**：新双行列表行的行尾「我的一天 / 收藏」在未悬停、未激活、未选中时容器 `opacity(0)`，但 `widgets::icon_button` 仍 `tab_index(0)`；键盘 Tab 会落到不可见按钮上。
- **修复**：`task_quick_actions` 增加 `tabbable` 参数；普通列表行按 `trailing_always = my_day_today || favorite || selected` 传入，隐藏态对两枚按钮调用 `tab_stop(false)`（鼠标悬停整行仍显现并可点；激活/选中/表格与 Logbook 行保持可 Tab）。
- 门禁：`gpui-style-audit` 新增「标题栏/动作行不挂缓存 + 列表隐藏快捷钮跳过 Tab」源码守卫；`pure_logic` **221**（含恢复测试）、`ui_behavior` **11**；`GPUI_STYLE_AUDIT_OK（125/125）`。

## 五、阶段 2：UI 优化（严格保持 Arke 设计语言）

基于 debug 实机（隔离数据目录 120 条种子任务）10 场景截图目检发现并收口：

- **列表行元信息溢出**：`task_row.rs` 标签胶囊与项目名此前 `flex_shrink_0`，窄窗/多标签时右侧提醒/截止被裁；改标签 `flex_shrink_1 + min_w 36`、项目 `flex_shrink_1 + min_w 48`，优先收缩装饰性文本，保留硬信息。
- **表格默认列宽**：项目 96→**120**、标签 104→**140**、开始/截止 96→**120**、时长 58→**52**；完整显示「【示例】生活」类中文项目名与「大约 3 小时内」相对日期，不再初开表即多处半截省略号。
- **详情窄面板标题**：348 宽度下头部 5 枚动作钮占宽后单行仅剩约 4 字；改 `line_clamp(3)`（最多三行再省略），常见中文标题完整可见且不无限撑高头部。
- **Logbook 标签列**：固定 `max_w 64` 导致单标签也被截成「【示例...」；按标签枚数自适应 156 / 78 / 56（含 `+N` 让位），单/双标签完整显示。
- **键盘焦点环**：列表/表格任务行 `focus_visible` 在 `accent_soft` 底上补 2px 内描边 `motion::focus_ring`，与按钮/开关焦点环同档。
- 截图留证（本机 `docs/screenshots/gpui/2026-12-29-r71/`，gitignore）：01 列表亮 / 02 列表暗 / 03 看板 / 04 表格 / 06 日历月 / 10 议程 / 14 详情 / 16 外观 / 29 Logbook / 30 已归档 / 54 外观暗，共 10 场景目检通过（表格列宽/详情标题/Logbook 标签按修正后重拍）。
- 验证：`cargo fmt --check` 0；`check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0；`pure_logic` **221**；`check-geometry.mjs` debug exe **OK ×2**（titlebar=48 tabs=44 nav=248 details=348 row=32 group_header=30 table_header=30）。

## 六、阶段 3：运行时性能（渲染热路径）

- **改动**：
  - `app.rs` 的 `ProjectMapCache` / `LabelMapCache` 与 `queries.rs` 的 `project_map` / `project_map_shared` / `label_map_shared` 值类型 `(String, Hsla)` → **`(SharedString, Hsla)`**：映射按 `snapshot_rev` 构建一次，行渲染按 id 取用只增引用计数，不再每帧克隆项目/标签字符串。
  - 新增 `OrbitApp::task_labels_shared(task_id)`：单趟遍历标签索引，最多收集前 2 枚 `SharedString` 并返回已解析总数；列表二行行、表格/Logbook 行、日历右栏/议程行、四象限卡片共 5 处渲染热路径改用它，`+N` 计数与展示顺序不变。
  - `gpui-style-audit` 新增「渲染热路径共享项目/标签文本（SharedString 映射 + 每行只取前 2 标签）」源码守卫，总项 **126/126**。
- **边界**：描述悬浮预览的 `SharedString` 仍在启用预览且行有描述时构造（避免为 10 万条描述常驻共享副本）；本优化针对可见行渲染，不改变快照/投影/搜索记分板口径。
- **验证**：`cargo fmt --check` 0；`check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0；`pure_logic` **221**、`workflow` **4**、`ui_behavior` **11**；`gpui-style-audit` **126/126**；`gpui-parity` 138/23/15；`ui-entry-parity` OK；`parity-report` **14/14**；`gpui-scorecard --self-test` 与 `--gate` 全绿（全部既有 ≥1000× 门禁保持）；`gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 违规。

## 七、终验与门禁

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `build_gpui.bat check --bins --examples --offline` | 0 |
| `build_gpui.bat clippy --lib --offline -- -D warnings` | 0 |
| `pure_logic` / `workflow` / `ui_behavior` | **221 / 4 / 11** 全通过 |
| `gpui-style-audit` | **126/126** |
| `gpui-parity` / `ui-entry-parity` | 138 shared · Tauri 23（白名单 23）· GPUI 15（白名单 15） / OK |
| `parity-report` | **14/14**（引擎项：gpui-kit 1.2.0 + gpui 0.3.0 全链一致） |
| `gpui-scorecard --self-test` / `--gate` | 全绿（1000/20000/100000 全部既有比值门禁保持） |
| `gpui-gate --gate` | **14 项** |
| `audit-unbounded --gate` | 0 违规 |
| `check-geometry.mjs`（release exe，隔离数据目录） | **OK ×2**：`window=1280x832 titlebar=48 tabs=44 nav=248 details=348 row=32 group_header=30 table_header=30` |
| 实机截图（debug exe，隔离数据目录 120 任务） | 10 场景目检通过（`docs/screenshots/gpui/2026-12-29-r71/`，gitignore） |
| release 构建 | `build_gpui.bat build --release --bins --offline` 0；`target/release/orbit-gpui.exe` **39,112,704 B（37.30 MiB）**（全新 release 依赖树 32m18s） |
| release 20k `perf-probe.ps1 -Runs 3 -IdleSettleMs 12000`（本机 sanity，未改基线） | `first_frame_ms` 378/362/376 → 中位 **376ms**；`ws_late_mb` 83.2/85.7/86.1 → 中位 **85.7MB**；`idle_cpu_s` 0.094/0.031/0.062 → 中位 **0.062s/5s（1.24%）**；单次实验读取，不覆盖既有冻结基线（`baselines.json#gpui` 仍为 674ms/96.7MB/0.62%，阈值未放宽） |
| 跨壳关联门禁 | `cross-shell-geometry` OK（38+48 项）、`rune-style-audit` 129/129、`nsh-style-audit` 76/76、`bridge-parity` / `mobile-bridge-audit` / `oss-parity` / `rune-parity` / `nsh-parity` 全通过 |
| UIA E2E | 当前会话 `SendKeys` 被拒（环境边界，见 §八）；未伪造 21/21 |

## 八、到屏与发布构建终验（如实登记）

- **release 构建**：`build_gpui.bat build --release --bins --offline` 退出码 0（`.cargo/targets/orbit-gpui-942bf6ab/release` 全新依赖树 + gpui-kit 1.2.0 全量重编 32m18s）；产物 `apps/desktop-gpui/target/release/orbit-gpui.exe` **39,112,704 B（37.30 MiB）**。升级前 R70 release exe 38,423,040 B，增量 +689,664 B（gpui-kit 1.2.0 / gpui-base / component 体积变化，如实登记）。
- **release 到屏**：`check-geometry.mjs target/release/orbit-gpui.exe` **OK ×2**（`window=1280x832 titlebar=48 tabs=44 nav=248 details=348 row=32 group_header=30 table_header=30`）；`perf-probe.ps1 -Runs 3` 读数见 §七（20k 首帧中位 376ms / WS 85.7MB / idle 0.062s/5s；不覆盖冻结基线）。
- **UIA E2E**：`scripts/e2e-smoke.ps1` 分别以 debug exe 与 release exe 运行，均在「快速添加任务 A 落到列表」失败，随后 `System.Windows.Forms.SendKeys.SendWait("{ENTER}")` 抛 `拒绝访问`（Win32Exception）——当前会话无法向 GUI 窗口注入键盘（环境性前台/权限限制），非应用行为；同一 release exe 的几何探针 ×2、debug 实机 10 场景截图、`ui_behavior` 11、`pure_logic` 221 均通过。未用其他手段伪造 21/21，如实登记为环境边界。
- **视觉基线 / DPI**：本轮未重录 `visual-baseline.json`；截图宿主 100% DPI（1296×840），与既有 150% DPI 基线尺寸不一致，属环境差异（R69/R70 已登记），本轮不修改基线避免污染。
- **代码遗留提醒（未删除）**：`apps/desktop-gpui/src/views/kanban.rs`、`views/matrix.rs` 为旧版遗留视图模块（现代码走 `app/kanban_view.rs` / `app/matrix_view.rs`），按「不擅自删除既有死代码」仅在此登记。

## 九、终态 Oracle（R71）

- 技术栈：`gpui-kit =1.2.0` + `gpui =0.3.0` 全链一致（`Cargo.toml` / `Cargo.lock` / about_data / OSS / docs20 / parity-report）。
- 功能对齐：Tauri 用户可见功能面复核无遗漏；原生标题栏/动作行拖动与窗控命中修复 + 回归测试；列表隐藏快捷钮不落隐形 Tab 焦点。
- UI：列表元信息收缩、表格列宽、详情标题、Logbook 标签、行焦点环完成并经 debug 实机截图目检与几何探针 OK ×2。
- 性能：渲染热路径项目/标签文本 `SharedString` 共享 + 每行只取前 2 标签；全部既有性能门禁与静态门禁保持通过。
- 流程：阶段 0–3 均独立提交、`--no-ff` 合入 `main` 并推送；最终 HEAD == origin/main 且工作区干净（收口提交后核对）。
