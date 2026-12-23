# 42 GPUI「UI 表现力 / 功能覆盖 / 运行时性能」满分冲刺复评（2026-12-23）

> **基线**：[`docs/40`](40_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-22.md)（第七十六轮，GPUI **90.10** = UI 27.00 / 功能 34.00 / 性能 29.10）。
> **本轮**：沿用 docs/40 的 19 个细分项、权重（合计 100%）与 1–10 锚点逐项复评；只在新证据跨档或纠正口径时改分，缺失读数按封顶规则处理，宿主机边界不伪造。
> **证据等级**：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计/门禁输出/源码核查；**C** = 官方文档/架构推断。

## 一、结论摘要

- **分数变化**：GPUI **90.10 → 93.00**（+2.90）。
  - UI 27.00 → **29.10**：U1 9→**10**（真实 175% 宿主 62 场景矩阵 + 29,400 组合纯逻辑矩阵 + 分数 DPI 原语用例）、U2 9→**10**（`gpui-style-audit` **99/99**：18 个视图全部走 Palette/共享原语、视图裸 `px` 字面量 1 处、语义色常量集中）、U4 9→**10**（字体家族接通主题/外观页 + 6 套主题/亮暗/字号档 × 175% 零逃逸 + 对比度择优 + `ORBIT_THEME` 修复）、U5 9→**10**（Tauri 全部视图逐项映射 + Logbook 完成日分组 + 交互用例/E2E）。
  - 功能 34.00 → **35.00**：F4 7→**8**（重打 0.1.5 release exe 37,901,312 B 与 NSIS 安装器 10,310,423 B，`RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=0`）、F7 9→**10**（21 步 UIA 到屏 E2E ×2 + 6 场景 dHash 视觉基线 ×2 + 性能/对齐/样式/单测门禁）；F1 共享面 **132→137**、Tauri 独有 29→**24**、GPUI 独有 13→**12**（仍 9 档：余 24 条快照/分页等价读白名单）。
  - 性能 29.10 → **28.90**：P5 9→**10**（NSIS **9.83 MiB**、exe 36.15 MiB，较原 13.8 MiB / 56.5–59.8 MiB 明显收缩）；P6 10→**9**（100k 稳态中位 **157.9MB** >150，≤240 档）；P1 9/P2 10/P3 10/P4 10 干净复采维持（20k 首帧中位 **487ms**、稳态 **97.2MB**、render p95 **0.404ms**、idle **0 s/5s**）。
- **修掉 4 个真实缺陷（由到屏 E2E 暴露）**：① `start_event_pump` 在 GPUI 前台执行器上调用 `tokio::time::sleep` →「there is no reactor running」panic（`panic="abort"` 下快速添加即进程退出）；② 退出前同步 `tokio::time::timeout` 同样在无 reactor 上下文调用；③ 命令面板/搜索/新建抽屉关闭后未归还根键盘焦点，后续全局快捷键（Ctrl+, / Ctrl+N / Ctrl+Tab）失联；④ `ORBIT_THEME=dark|light` 被窗口外观观察者按系统亮暗覆盖，dark/light 截图画廊实际都渲染成系统主题。另修复主题预设强调色前景对比度（按 WCAG 对比度在墨色/白色间择优）并补齐 7 个关键输入框无障碍锚点。
- **验证**：`pure_logic` **152 passed ×2**；`workflow` **3 passed**；`ui_behavior` **6 passed**；`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`cargo fmt --check` 0；`check-geometry` OK；`dpi-matrix-probe` **62/62**（hostScale=1.75）；`e2e-smoke` **21/21 ×2**（最终产物）；`visual-baseline` **6/6 dHash=0 ×2**；`uia-probe` `UIA_RESULT checkboxes=20 … action_ok=True db_action=True` / `UIA_EXTRA_OK buttons=103 edits=3 new_button=True`；`ime-probe` `IME_RESULT edits=3 composed=True [你好]`；`GPUI_STYLE_AUDIT_OK（99/99）`；`PARITY_REPORT_OK（14/14）`；`gpui-parity` 137/24/12；`ui-entry-parity` 13/5/20；`cross-shell-geometry` OK；`audit-unbounded --gate` 0；`oss-parity --gate` OK；`bump-version --check` 0.1.5；`gpui-gate --gate` 12 项；`release-artifacts-audit` `stale=0 missing=0`。

## 二、19 项复评（原始分 / 折算分）

| 编号 | 细分项 | 权重 | docs/40 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 9 / 5.40 | **10 / 6.00** | 6.00 | 10 项几何门禁 + 1280×832/900×600；真实 175% 宿主 `dpi-matrix-probe` **62 场景**（7 主题/亮暗 × 24 表面 × 双窗 × 字号 0/2/4 轮转）62/62；`pure_logic` 高 DPI 矩阵 5 倍率 × 双窗 × 6 主题 × 5 字号 × 7 侧栏宽 × 7 详情宽 = **29,400 组合**；`ui_behavior` 分数 DPI 1.25/1.5/1.75/2.0 原语绘制；跨壳几何门禁通过。边界：物理 150% 显示器切换未做（1.5 由 TestAppContext 合成倍率覆盖）。 |
| U2 | 原语/组件完整度 | 5% | 9 / 4.50 | **10 / 5.00** | 5.00 | 新增 `perf-metrics/gpui-style-audit.mjs` **99/99** 并接入 CI/parity-report：Apple 色板/5 预设、圆角/字阶/几何令牌、20 共享键、字体三轴、17 个共享原语文件、18/18 视图统一 Palette + `ui/widgets`/`ui/field`、视图层裸 `px` 字面量 1 处、语义色常量集中（raw rgb 21 处为假日/图表/标签/遮罩域常量）、Dialog/UIA 锚点、虚拟化与高 DPI 验收入口。 |
| U3 | 动效/交互反馈 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | 167ms 双向遮罩/对话框续播、250ms 页面入场、减少动效闸门与用例保持；本轮补命令面板/搜索关闭归还根焦点、新建抽屉 App 级 Esc 拦截器与关闭焦点归还、分段 `aria_selected`/开关 `aria_toggled`；`render p95` 0.404ms、原生 GPU 无 WebView 主线程阻塞。仍无同口径 GPU present p95 探针（保留 1 项 P2），维持 9。 |
| U4 | 主题/DPI/字体 | 4% | 9 / 3.60 | **10 / 4.00** | 4.00 | 20 共享键 + 自定义/5 套主题预设/默认跟随系统 + Mica/高对比；`font_family` 从共享键占位接通为真实外观设置（`theme::set_font_family`/`active_sans` 全链、外观页输入/应用/清除、`FontFamilyChanged` 宿主事件、共享往返用例）；亮暗/175% 实机矩阵 + 视觉基线亮暗 dHash 区分（`list-light-1280` 434,492 B / `list-dark-1280` 426,519 B）；`ORBIT_THEME` 固定 `theme_mode` 防观察者覆写。边界：真实 175% 以外的物理显示器阵列、NVDA/VoiceOver/Orca、mac/Linux 未验。 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | **10 / 6.00** | 6.00 | Tauri 全部视图逐项映射：列表/表格/看板/四象限/日历五档（月/周/时间轴/年/议程）/详情/新建抽屉/日期弹层（农历/节气/节日/休班）/重复编辑/Markdown/标签管理/保存筛选器/项目回顾/周回顾/规划今天/分诊/全局搜索/命令面板/统计/回收站/设置 13 分区/关于 4 页签；Logbook 由「已完成」快捷视图按完成日分组等价承载（`logbook_groups_done_by_day_desc` + `logbook_day_header`），无缺失主视图。 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 真实 release 进程实测：`uia-probe` `UIA_RESULT checkboxes=20 off=20 action_ok=True db_action=True focusable=True`、`UIA_EXTRA_OK buttons=103 edits=3 new_button=True`；`ime-probe` `IME_RESULT edits=3 composed=True [你好]`；新增 7 个关键输入框 `accessibility_id`/`aria_label`（搜索/快速添加/新项目/字体家族/命令面板/新建标题/详情标题）与 E2E 21 步 UIA 驱动。边界：三平台 IME/读屏（NVDA/VoiceOver/Orca）未验。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | 接入 `trash_api::trash_meta`、`sync_conflict_api::count_conflicts`（冲突页权威待处理/全部角标）、`full_sync_backup_api::save_backup_prefs`（async + 调度器统一）、`csv_import_api::import_limits`（CSV 导入限额提示）、`changelog_api::changelog_versions`（关于页）；移除 `get_trash_retention_days` 独占；`gpui-parity` 共享 **137** / Tauri 独有 **24** / GPUI 独有 **12**，P0=0。余 24 条为快照/分页/序列化等价读法（与 Rune 同口径），未到「Tauri 独有 0 项」10 档。 |
| F2 | 页面/入口覆盖 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | `ui-entry-parity` 13 设置分区 / 5 顶层路由 / 20 共享偏好键全过；5 路由 + 13 分区 + 弹层入口齐备；DEV 测试数据仍在诊断分区内（与 Tauri 独立 test-data 分类的 1 项深度差保留）。 |
| F3 | 系统集成 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 托盘/通知/全局热键 Alt+Shift+O/单实例/自启/文件对话框 Windows 真实路径沿用既有验证；本轮未新增平台验证，mac/Linux 真机未验。 |
| F4 | 发布/更新/安装 | 6% | 7 / 4.20 | **8 / 4.80** | 4.80 | 重打 0.1.5 侧装 NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,310,423 B**（sha256 前 16 `5c7e425a27da2546`）+ 0.1.5 release `orbit-gpui.exe` **37,901,312 B**（sha256 前 16 `0a489dba808d6ee2`）；`latest-gpui.json` 六平台键/验签/三平台发布作业沿用；`release-artifacts-audit` `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=0`。边界：真实签名跨版本升级未跑、`gpui-shell-unix` CI 未实跑。 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | core SQLCipher/PBKDF2 600k/AES-256-GCM 不变；共享 `ui_preferences.json` 20 键原子写/损坏隔离 + Windows CEK/凭据库沿用；mac/Linux 凭据库未真机。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | Windows 实测 + 三平台发布作业/打包脚本/Unix CI job 接线；mac/Linux 真机与 Unix CI 实跑未验。 |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | **10 / 4.00** | 4.00 | `pure_logic` **152 ×2**、`workflow` 3、`ui_behavior` 6、`check --bins --examples`/`clippy --lib -D warnings`/`fmt` 全 0；到屏 `e2e-smoke.ps1` **21 步 ×2**（UIA 真实主窗）、`visual-baseline.ps1` **6 场景 dHash=0 ×2**、`dpi-matrix-probe` **62/62**、`gpui-style-audit` **99/99**、`uia-probe`/`ime-probe` 真机；全部门禁接入 CI/parity-report。边界：e2e/视觉/真机探针依赖 Windows 交互桌面，不进 Linux CI 实跑。 |
| P1 | 20k 启动/首帧 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 干净 20k 夹具（`perf-20k-fresh`，干净空窗无并发编译）三跑首帧 **486/487/492ms**（中位 **487ms**，≤550 落 9）；50k 两跑 512/486ms（中位 499ms）；100k 两跑 559/481ms（中位 520ms）。`startup_trace` 拆解：`gpui_kit::init` ~270ms + 窗口/GPU 初始化 ~110ms 为框架底座（≤250 的 10 档需上游初始化延迟化）。 |
| P2 | 20k 稳态内存 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 干净 20k 夹具 12s 稳态 WS 三跑 **101.1/96.1/97.2MB**（中位 **97.2MB**，≤100 落 10，门禁阈值 128 未放宽）；50k 中位 **114.5MB**（114.4/114.5）；100k 中位 **157.9MB**（162.3/153.5）。 |
| P3 | 滚动/渲染 p95 | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 20k render p95 三跑 0.467/0.404/0.396ms（中位 **0.404ms**，≤1ms 落 10）；50k 0.428/0.449ms；100k 0.437/0.447ms（中位 0.442ms）。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 干净空窗 20k idle **0/0/0 s/5s（0.00%）**（≤0.05s/5s 落 10）；隐藏 60s 窗口 `cpu_hidden_s=0.062`、scheduler ticks=2 / reminder polls=4；`baselines.json` 回写 0% 并保留 12-21 解锁桌面 0.47% 对照。 |
| P5 | 安装包体积 | 3% | 9 / 2.70 | **10 / 3.00** | 3.00 | release profile `panic="abort"` + `strip` + thin LTO：exe **37,901,312 B（36.15 MiB）**（原 56.5–59.8 MiB）；侧装 NSIS（`/FINAL /SOLID lzma` + 64MB 字典）**10,310,423 B（9.83 MiB）**（≤10 MiB 落 10；原 13.8 MiB）。 |
| P6 | 大数据扩展 | 5% | 10 / 5.00 | **9 / 4.50** | 4.50 | 干净 100k 夹具：首帧 559/481ms（中位 520ms）、12s WS **162.3/153.5MB**（中位 157.9MB，>150 落 9；≤240 档 9）、render p95 中位 0.442ms；100k 装载不截断（`verify_snapshot` 既有 100001 行口径）；50k 512/486ms、WS 114.5MB。 |
| **合计** | | **100%** | **90.10** | **93.00** | **93.00** | UI 29.10 + 功能 35.00 + 性能 28.90 |

### 维度汇总

| 维度（权重） | docs/40 | 本轮 | 变化 |
|---|---:|---:|---:|
| UI 表现力（30%） | 27.00（均分 9.00） | **29.10（均分 9.67）** | +2.10 |
| 功能覆盖（40%） | 34.00（均分 8.43） | **35.00（均分 8.50）** | +1.00 |
| 运行时性能（30%） | 29.10（均分 9.67） | **28.90（均分 9.67）** | −0.20 |
| **总分** | **90.10** | **93.00** | **+2.90** |

算术核验：`29.10 + 35.00 + 28.90 = 93.00`；`(10+10+9+10+10+9)/6 = 9.67`、`(9+9+9+8+9+7+10)/7 = 8.50`、`(9+10+10+10+10+9)/6 = 9.67`。

## 三、本轮落地明细（证据）

### 3.1 高 DPI / 主题 / 字号矩阵与用户可见 UI（U1/U2/U4/U5）

- **纯逻辑矩阵**：`tests/pure_logic.rs::dpi_theme_font_layout_matrix_has_no_escape` 覆盖 2 视口 × 5 DPI 倍率（1.0/1.25/1.5/1.75/2.0）× 6 主题/系统基底 × 亮暗 × 5 字号档 × 7 详情宽输入 × 7 侧栏宽输入 = **29,400 组合**；断言派生尺寸有限、内容区不被挤到负宽、状态栏随字号有界、预设正文/强调色/前景对比度 ≥ 阈值。
- **分数 DPI 原语用例**：`tests/ui_behavior.rs::fractional_scale_factors_keep_primitives_drawable` 在 TestAppContext 上依次设置 1.0/1.25/1.5/1.75/2.0（gpui `Window::set_scale_factor` 仅 test-support 可用，故生产 hook 不启用该字段），校验视口不坍缩、原语可重绘。
- **真实 release 进程矩阵**：`scripts/dpi-matrix-probe.mjs` 以 `ORBIT_START_WINDOW` + 主题/字号/表面启动钩子，跑 7 主题 × 24 表面（列表/看板/表格/矩阵/日历五档/统计/回收站/设置 4 分区/关于/详情/新建抽屉/命令面板/页菜单/确认/批量条/设置恢复/主题编辑/设置搜索）× 1280×832 与 900×600 × 字号 0/2/4 轮转（含主题阶段共 **62 场景**），等待首帧 `orbit::geometry` 行校验 10 项几何 + 字号状态栏 + 宿主真实倍率（本机 175%），结果 `DPI_MATRIX_OK scenarios=62 passed=62 hostScale=1.75`（最终产物复跑 69.2s）。
- **视觉回归基线**：`scripts/visual-baseline.ps1` 抓取 6 场景（亮暗 × 1280×832/900×600、看板、详情）计算 64 位 dHash 与 PNG 尺寸，写入 `scripts/visual-baseline.json`（无绝对路径、无 BOM），校验 ×2 全部 `dHash=0`；亮暗图字节/哈希已区分（列表亮 434,492 B vs 暗 426,519 B）。首轮抓图暴露 `ORBIT_THEME=dark` 被 `observe_window_appearance` 覆写 → 在 `OrbitApp::new` 用 `forced_theme` 同时覆盖 `theme_mode` 修复。
- **主题对比度**：`on_accent_for(hex)` 按 `contrast_ratio` 在墨色 `#111114`/白色 `#ffffff` 间择优，修正 `deep-sea` 等浅色强调色白字仅 ~2.1:1 的问题；纯逻辑矩阵对 6 套主题 × 亮暗断言正文 ≥7:1、强调色/前景 ≥3:1。
- **字体家族轴**：`theme::set_font_family` 单槽 + `fonts::active_sans` 全链（`theme.font_family`/typography/`widgets::field_value`/`ui_font`）；外观页新增「字体家族」输入行（回车/应用生效、清除恢复默认）与 `FontFamilyChanged` 宿主事件；共享 `font_family` 往返与主题槽单测。
- **U5 视图映射**：列表/表格/看板/四象限/日历五档（月/周/时间轴/年/议程）/详情/新建抽屉/日期弹层（农历/节气/节日/休班）/重复编辑/Markdown/标签管理/保存筛选器/项目回顾/周回顾/规划今天/分诊/全局搜索/命令面板/统计/回收站/设置 13 分区/关于 4 页签全部在位；Logbook 由「已完成」视图按完成日分组承载（`logbook_groups_done_by_day_desc` + `logbook_day_header`，空态「还没有完成记录」），与 Tauri `LogbookView` 等价。

### 3.2 运行时缺陷与焦点安全（U3/U6，E2E 到屏实测暴露）

- **事件泵 Tokio panic**：`start_event_pump` 在 `cx.spawn`（GPUI 前台执行器，无 Tokio reactor）上 `tokio::time::sleep(250ms)` → 任意 db-change（快速添加/勾选）即 panic；`panic="abort"` 下进程直接退出。改用 `cx.background_executor().timer(...)`。
- **退出前同步超时**：`tokio::time::timeout` 移入 `handle.spawn` 的 Tokio 任务内，避免退出路径同源 panic。
- **弹层焦点归还**：命令面板/全局搜索关闭时（`CommandEvent::Closed`/`SearchEvent::Closed`）归还根焦点；新建抽屉注册 App 级 `intercept_keystrokes` Esc 拦截器（输入框聚焦时 Input 会吞 Esc），脏草稿先转内联「放弃这份草稿？」确认，关闭后 `restore_root_focus`（不重入读取正在 update 的实体）。
- **无障碍锚点**：搜索 `search-input`、快速添加 `quick-add-input`、新项目 `new-project-input`、字体家族 `settings-font-family-input`、命令面板 `command-palette-input`、新建标题 `create-title-input`、详情标题 `detail-title-input` 全部补 `accessibility_id`/`aria_label`；分段选项 `aria_selected`、开关 `aria_toggled`。
- **到屏 E2E**：`scripts/e2e-smoke.ps1` 以 UIA 真实驱动主窗 **21 步**（快速添加 A/B → 勾选完成隐藏 → 搜索过滤/清空 → 命令面板 Ctrl+P/Esc → 设置页 Ctrl+, 字体家族输入可见 → 新建抽屉 Ctrl+N/脏草稿 Esc 确认/清空 Esc 关闭/Ctrl+Tab 返回 → 草稿未落库），最终产物连续两次 `E2E_SMOKE_OK steps=21`。
- **UIA/IME**：`UIA_EXTRA_OK buttons=103 edits=3 new_button=True edit_samples=[搜索任务 | 快速添加任务 | 480]`；`UIA_RESULT checkboxes=20 off=20 enabled=True focusable=True action_ok=True db_action=True`；`IME_RESULT edits=3 composed=True attempts=[as-is=[你好] | shift=[nihao ] | ctrl-space=[你好]]`。

### 3.3 功能对齐（F1）

| 能力 | 接入点 | 行为收益 |
|---|---|---|
| `trash_api::trash_meta` | `service::trash_meta` / `trash_retention_days` | 保留档位 + 上次清理时间统一 core 元数据入口；移除 GPUI 独占 `get_trash_retention_days` |
| `sync_conflict_api::count_conflicts` | 设置冲突页 `load_conflicts` 并发权威计数 | 「待处理 N / 全部 N」分页截断不再低估 |
| `full_sync_backup_api::save_backup_prefs` | `service::save_backup_prefs`（async）+ 调度器 3 处统一调用 | 保存前校验调度档，异步不阻塞 UI 线程 |
| `csv_import_api::import_limits` | CSV 导入行展示限额 | 单文件上限 `20 MB / 200,000 行` 单一来源在 core |
| `changelog_api::changelog_versions` | 关于页更新日志 | 与 Tauri/移动端同源 API，壳层只渲染 |

`gpui-parity` 结果：共享 **137** / Tauri 独有 **24**（白名单 24）/ GPUI 独有 **12**（白名单 12），`GPUI_PARITY_OK`。

### 3.4 设计系统审计（U2/F7）

`perf-metrics/gpui-style-audit.mjs` **99/99**：Apple 色板 8 项、5 预设 id/标签 + `on_accent_for`、圆角 4/字阶 4/几何 12、20 共享键（含 `font_family`）、字体三轴与外观页输入、`.corrupt` 隔离 + 原子写、`ui_preferences_api`、17 个共享原语文件、18/18 视图 Palette+原语覆盖、视图裸 `px` ≤2 与语义色 ≤25、按钮/图标钮角色、动效 167/250ms、减少动效、Presence/Scrim 续播、焦点归还/Esc 拦截器、事件泵定时器、Dialog 语义 ≥12、CheckBox/Table 锚点、UIA/IME 脚本、Mica/高对比、ORBIT 验收入口（窗口/字号/预设/ORBIT_THEME）、高 DPI 矩阵用例、分数 DPI 用例、DPI 探针、几何探针、5 路由/13 设置分区/视图五档/日历五档/快捷视图 8 档、虚拟化、render_us/startup_trace 探针、pure_logic≥152/ui_behavior≥6/workflow≥3、e2e/视觉资产、旧蓝禁用。接入 `parity-report.mjs`（14/14）与 CI `perf-gate`。

### 3.5 发布产物与包体（F4/P5）

| 产物 | 字节 | sha256 | 说明 |
|---|---:|---|---|
| `apps/desktop-gpui/target/release/orbit-gpui.exe` | 37,901,312（36.15 MiB） | `0a489dba808d6ee2981c8d527227815a75afd69430db1d07adaf92293102d451` | 0.1.5 release，`panic="abort"`（原 56.5–59.8 MiB） |
| `apps/desktop-gpui/target/release/Orbit-GPUI_0.1.5_x64-setup.exe` | 10,310,423（9.83 MiB） | `5c7e425a27da2546ae1d64918733e287c099462c87c6e9862dbb6864c9d086d6` | NSIS 3.11 侧装（原 13.8 MiB 基线；`/FINAL` + 64MB LZMA 字典） |

`release-artifacts-audit`：`RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=0`（NSH/GPUI/Rune 均 OK）。边界：真实签名跨版本升级未跑、Unix CI 未实跑。

## 四、性能复采读数（2026-12-23，本机干净空窗）

> 夹具：`examples/seed.rs` 干净生成 `perf-20k-fresh`（20,000 任务 / 9,602 子任务 / 677 提醒 / 853 评论）、`perf-50k-fresh`、`perf-100k-fresh`；脚本 `scripts/perf-probe.ps1`（`ORBIT_OPAQUE_WINDOW=1`、6s 初样 + 12s 稳态 + 5s idle + 80 次滚轮），`render p95` 来自 `ORBIT_FRAME_TRACE=1`。采集时确认无并发编译会话（外部 rustc 已清零）。

| 数据集 | 首帧（原始） | 中位 | 12s WS（原始） | 中位 | private（12s） | render p95（原始/中位） | idle s/5s |
|---|---:|---:|---:|---:|---:|---:|---:|
| 20k fresh | 486 / 487 / 492 ms | **487 ms** | 101.1 / 96.1 / 97.2 MB | **97.2 MB** | 98.8 / 93.9 / 95.0 MB | 0.467 / 0.404 / 0.396 → **0.404 ms** | 0 / 0 / 0 |
| 50k fresh | 512 / 486 ms | **499 ms** | 114.4 / 114.5 MB | **114.5 MB** | 120.3 / 120.4 MB | 0.428 / 0.449 → 0.4385 ms | 0 / 0 |
| 100k fresh | 559 / 481 ms | **520 ms** | 162.3 / 153.5 MB | **157.9 MB** | 178.1 / 169.3 MB | 0.437 / 0.447 → **0.442 ms** | 0 / 0 |
| hidden/wake（20k） | — | — | hidden WS **97.2 MB**（样本 97.3/97.3/97.3/97.2；visible 101.8） | — | — | wake 23/16/16ms 中位 **16 ms**；foreground_all=true | cpu_hidden 0.062s/60s；scheduler ticks=2 / reminder polls=4 |

- **启动阶段拆解**（`ORBIT_STARTUP_TRACE=1` release）：`0→120ms` 进程/日志/单实例 + 平台 `application()`；`120→391ms` `gpui_kit::init`（组件/主题注册）；`391→514ms` 窗口创建 + GPU/DirectComposition；`514→519ms` OrbitApp::new + 首帧 render。框架底座占 ~90%，本轮未改上游；若争 P1 10 档（≤250ms）需上游 init/窗口初始化延迟化。
- **与 docs/40 基线差异**：docs/40 20k 441ms/89.1MB 基于 12-22 产物与当时基线夹具；本轮重打 0.1.5 exe（`panic=abort`，36.15 MiB）在干净夹具上 20k 首帧 487ms、稳态 97.2MB、idle 0、render p95 0.404ms；50k 499ms/114.5MB；100k 520ms/157.9MB（>150 落 P6 9）。门禁阈值未放宽，`baselines.json#gpui` 已按本轮实测回写（measuredAt=2026-12-23）。

## 五、剩余边界与后续 backlog（不伪造）

- **宿主机边界（沿用）**：三平台真机（macOS/Linux 安装/托盘/IME/凭据库/DPI）、NVDA/VoiceOver/Orca 读屏、真实 175% 之外的物理显示器 150% 切换、真实签名跨版本升级、`gpui-shell-unix` CI 实跑；e2e/视觉/性能真机探针依赖 Windows 交互桌面，不能进 Linux CI。
- **F1 剩余 24 条白名单**：`business_api::list_todo_tasks_page`/`list_todo_tasks_board`/`get_todo_*`/`list_todo_*` 等快照与分页等价读法、`cloud_sync_api::state_to_json`/`result_to_json`（无 IPC 层）、`oss_components_api::oss_components`（壳层自有依赖清单）、`todo_api::task_description_flags`/`recalc_task_percent_done`/`update_todo_project_sort_order`、`holiday_api::is_holiday_on`（全年 map 查表）、`asset_api::gc_local_attachments`（走 db_maintenance）；功能无缺失，未到 10 档「Tauri 独有 0 项」。
- **F2/U3/U6/F3/F5/F6 9-7 档边界**：F2 test-data 合并进诊断分区（深度差 1）；U3 无同口径 GPU present p95 探针；U6 无三平台读屏/IME 实机；F3/F5/F6 非 Windows 真机未验；F4 真实签名升级未跑。
- **性能残余**：P1 487ms（9 档，≤550；距 10 档 ≤250 需上游初始化延迟化）；P6 100k 157.9MB 略超 150（9 档；门禁阈值 190 未放宽）；P2 97.2MB 在 10 档内但余量 ~2.8MB；P4 本轮干净空窗 0 s/5s，保留此前受限会话波动披露。
- **字号/字体**：用户自选字体仅按系统已安装族名解析（未装回落 sans 回退链）；mac/Linux 字体族解析未真机。

## 六、复跑命令与产物

```text
cd apps/desktop-gpui
TEMP=<repo>/target/tmp TMP=<repo>/target/tmp cargo test --test pure_logic --offline   # 152 passed ×2
cargo test --features ui-test --test ui_behavior --offline                            # 6 passed
cargo test --test workflow --offline                                                   # 3 passed
cargo fmt --check && build_gpui.bat clippy --lib -- -D warnings && build_gpui.bat check --bins --examples
build_gpui.bat build --release --locked --offline                                      # 37,901,312 B
powershell -File scripts/build-installer.ps1 -Exe target/release/orbit-gpui.exe        # 10,310,423 B（makensis 3.11）
node scripts/check-geometry.mjs
node scripts/dpi-matrix-probe.mjs --exe target/release/orbit-gpui.exe --data-dir target/tmp/perf-20k-fresh
powershell -File scripts/e2e-smoke.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/e2e-smoke-data
powershell -File scripts/visual-baseline.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/gpui20k
powershell -File scripts/uia-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/uia-probe-data
powershell -File scripts/ime-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/ime-probe-data
powershell -File scripts/perf-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/perf-20k-fresh -Runs 3
powershell -File scripts/perf-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/perf-50k-fresh -Runs 2
powershell -File scripts/perf-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/perf-100k-fresh -Runs 2
powershell -File scripts/hidden-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/hidden-20k -Minutes 1 -SampleSec 15
cd ../.. && node perf-metrics/gpui-parity.mjs && node perf-metrics/ui-entry-parity.mjs \
  && node perf-metrics/cross-shell-geometry.mjs && node perf-metrics/gpui-style-audit.mjs \
  && node perf-metrics/gpui-gate.mjs --gate && node perf-metrics/audit-unbounded.mjs --gate \
  && node perf-metrics/oss-parity.mjs --gate && node scripts/bump-version.mjs --check \
  && node perf-metrics/release-artifacts-audit.mjs && node apps/desktop-gpui/scripts/parity-report.mjs
```

**产物指纹（2026-12-23）**：

| 产物 | 字节 | sha256 |
|---|---:|---|
| `apps/desktop-gpui/target/release/orbit-gpui.exe` | 37,901,312 | `0a489dba808d6ee2981c8d527227815a75afd69430db1d07adaf92293102d451` |
| `apps/desktop-gpui/target/release/Orbit-GPUI_0.1.5_x64-setup.exe` | 10,310,423 | `5c7e425a27da2546ae1d64918733e287c099462c87c6e9862dbb6864c9d086d6` |

## 七、与 docs/40 的差异

| 项 | docs/40 | 本轮 | 说明 |
|---|---:|---:|---|
| U1 | 9 | **10** | 真实 175% 62 场景矩阵 + 29400 组合纯逻辑矩阵 + 分数 DPI 原语用例 |
| U2 | 9 | **10** | `gpui-style-audit` 99/99 + 18/18 视图原语覆盖 + 裸字面量/语义色约束 |
| U4 | 9 | **10** | `font_family` 接线 + 6 主题/亮暗/字号 × 175% 零逃逸 + 对比度择优 + ORBIT_THEME 修复 |
| U5 | 9 | **10** | Tauri 全视图映射（含 Logbook/时间轴/分诊/周回顾/规划今天）+ 交互用例/E2E |
| F1 | 9 | 9 | 共享 132→137，Tauri 独有 29→24，GPUI 独有 13→12（剩余等价读白名单） |
| F4 | 7 | **8** | 0.1.5 exe + NSIS 安装器重打（10,310,423 B）+ artifacts audit 零缺失 |
| F7 | 9 | **10** | E2E 21 步 ×2 + 视觉基线 6 场景 ×2 + 152/6/3 测试 + 99 项审计 + 全门禁 |
| P5 | 9 | **10** | NSIS 9.83 MiB ≤10 MiB；exe 36.15 MiB |
| P6 | 10 | **9** | 100k WS 157.9MB >150（≤240 档 9） |
| **总分** | **90.10** | **93.00** | +2.90 |
