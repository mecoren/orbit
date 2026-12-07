# 18o GPUI 最终交付对齐计划（P0–P5）

> 触发：2026-12-07 用户要求「全面采用 gpui + GPUI Kit」：以 Argus 为唯一参考基准 1:1 复刻
> 组件/样式/交互/动效/性能，布局以本仓 Tauri 桌面版为准；先出完整分阶段计划，再按计划施工，
> 每个大步骤提交进主分支，最终交付可直接运行、可直接投产的完整版本。
>
> 口径继承 18d/18j/18k/18l/18m/18n，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、
> 材质、动效、交互语义与性能架构取 Argus 源码逻辑值**。本文件是本轮唯一状态源。

## 0. 完成判据（Oracle）

本轮完成 = 下列全部同时成立，且证据回填 §6：

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且可复跑 | `test --test pure_logic` 两次，≥ 基线 65 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（基线 52 + 组件详情 53）全过并逐张目检 |
| O6 | 功能面无缺口 | Tauri 功能面逐项对照表 0 未决（见 §2.2） |
| O7 | 性能达标 | 20k/50k 实测：首帧、WS、稳态空闲、滚动 p95 有数字且不劣于 18n 基线档 |
| O8 | 文档收口 | 本文 §6 证据回填、CHANGELOG Unreleased、账本、main 已推送 |

## 1. 基线（本轮实测）

| 检查 | 结果 |
| --- | --- |
| HEAD | `a14d96c`（18n 补批：时间轴翻页/筛选器侧栏管理/组件详情） |
| `build_gpui.bat check` | 退出码 0 |
| `clippy --lib -- -D warnings` / `fmt --check` | 退出码 0 / 0 |
| `pure_logic` | **65 passed / 0 failed**（1.23s） |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release exe | 56,700,416 B（2026-12-07 22:52，含 a14d96c） |
| 20k 首轮基线 | 首帧 **372 / 378 / 375ms**；WS **89.1–90.4MB**；稳态空闲 **0.031–0.094s/5s**；滚动 p50 0.426–0.450ms、p95 **0.811–0.941ms** |
| 审计 | 三路只读：Argus 组件/动效/性能源码、orbit GPUI 现状、Tauri 功能面 |

## 2. 差距表（三路审计回填，2026-12-07 23:20）

### 2.1 已登记项处置

| # | 项 | 审计结论 | 本轮处置 |
| --- | --- | --- | --- |
| A10 | Argus sparkline/时间序列 | 全仓无 sparkline；Tauri 统计页亦无对应区域（热力图+条形/环形已覆盖趋势读数） | **关闭**（不引图表库，理由入 §6） |
| F15 | 周/年/时间轴滚轮翻页 | 月/周/年/时间轴均已接（`a14d96c`）；议程为普通滚动列表，滚轮归属滚动 | **关闭** |
| F18 | 筛选器损坏保留/另存预填/侧栏管理 | 损坏项常驻+行内删除确认+右键（应用/管理/另存/删除）已实现 | **关闭** |
| F23 | 开源组件筛选/排序/详情/链接 | 筛选+名称排序+展开详情+打开主页+复制链接已实现（`a14d96c` 补 53 号截图） | **关闭** |
| P7 | 50k 分页下推 | `service.rs:262` 仍 `page_size=50_000`；seed 上限 20k | 50k 实测后决策（§3 P4） |

### 2.2 本轮新审计项

| # | 缺口 | 证据 | 严重度 | 处置 |
| --- | --- | --- | --- | --- |
| N1 | 页面入场方向/距离与 Argus 侧导航口径不符：Argus 侧导航为 **24px 纵向**，当前为 32px 横向 | Argus `widgets.rs:1816-1821`；GPUI `theme::PAGE_ENTER_SHIFT=32` + `app.rs` left 偏移 | P1 | P1 修正 |
| N2 | Toast 默认停留 3s，Argus 默认 **5s**（长提示 10s；hover 冻结、移开 2.5s 已对齐） | Argus `dialogs/toasts.rs`；GPUI `ui/toast.rs` `remaining_ms=3000` | P2 | P1 修正 |
| N3 | 文档漂移：18m §2 F15/F18/F23 仍标 🟡、18n「未在本批范围」仍列四项 | `docs/18m` L66/69/74、`docs/18n` L27 | P2 | P1 修正 |
| N4 | 代码注释漂移：`app.rs` 头注释写状态栏 24/页签 32；`ui/shell.rs` 写导航行 30（实际 36）；`command_palette.rs` 写 Ctrl+K（实际 Ctrl+P）；`views/matrix.rs` 写每格 6 张（死视图）；`service.rs` 写「5 秒撤销留后续」（已实现） | 审计 3.7/4.6 | P3 | P1 文字修正（不删死代码） |
| N5 | 死代码（只提醒不删除，按仓库规范）：`views/kanban.rs`、`views/matrix.rs` 未被实例化；`shell::tab/status_dot/placeholder_page`、`settings::placeholder_card` 无调用；`service::create_task/execute_csv_import/sync_is_running` 无调用 | 审计 §3/§5 | P3 | 登记，不删除 |
| N6 | 18j F4 行「GPUI 无贪睡」已过时：`reminder.rs` 已有 snooze 10/30/60 | 审计 §7 | P3 | P1 文字修正 |
| N7 | `i18n.rs` 为占位（无英文）；Tauri 亦为中文单语，不属功能缺口 | 审计 §2 | — | 登记，不做 |
| N8 | 最近命令不跨会话持久化（最近任务已实现） | `command_palette.rs:9` | P3 | 登记，不做（与 Tauri 一致） |
| N9 | 非 Windows 开机自启未接（菜单诚实显示「未接入」） | `autostart.rs:5` | — | 保留边界 |
| N10 | 50k 规模未压测（seed 上限 20k） | `examples/seed.rs:19` | P1 | P4 实测并按结果决策 |

## 3. 阶段计划（T0 = 2026-12-07 23:20）

### P0 计划与基线冻结（T0 → T0+20min）

- 交付：本文件入库；基线 check/test/geometry 实测。
- 验证：`check` 0；`pure_logic` 65；`git status` 仅本文档。
- commit：`docs(gpui): 18o 最终交付对齐计划与基线冻结`

### P1 字面对齐与文档收口（T0+20min → T0+1h20min）

- 交付：N1 页面入场 24px 纵向；N2 Toast 默认 5s；N3/N4/N6 文档与注释漂移修正；N5 死代码清单入 §6。
- 验证：`check`/`clippy`/`fmt` 0；`pure_logic`；页面切换截图目检；`rg` 复核无旧 Ctrl+K / 24px 状态栏残留。
- commit：`fix(gpui): 18o 字面对齐——页面入场 24px 纵向、Toast 5s、文档漂移收口`

### P2 性能实测与 P7 决策（T0+1h20min → T0+2h30min）

- 交付：seed 支持 50k；20k 三样本 + 50k 三样本实测（首帧/WS/空闲/滚动）；P7 按数字决策（保持全量 or 加载上限+诚实提示）。
- 验证：`perf-probe.ps1` 数字进 §6；50k 下主路径可操作。
- commit：`perf(gpui): 18o 性能实测——50k 压测与 P7 收口`

### P3 视觉与交互复核（T0+2h30min → T0+3h30min）

- 交付：截图全集重采（53 场景）逐张目检；512 行 Argus 对照表抽查（菜单/滚动条/开关/键帽/Toast/对话框/表格行）无未决。
- 验证：截图全过；`check-geometry.mjs` 0；目检记录入 §6。
- commit：`test(gpui): 18o 视觉复核——53 场景截图与对照结论`

### P4 终验（T0+3h30min → T0+4h30min）

- 交付：check/clippy/fmt 0；pure_logic ×2；geometry ×2；release 重建；把 §6 证据表填满。
- 验证：O1–O7 全证据。
- commit：`docs(gpui): 18o 终验证据与交付收口`

### P5 交付（T0+4h30min → T0+5h）

- 交付：CHANGELOG Unreleased 条目；账本记录；推送 main。
- 验证：`git log origin/main..HEAD` 为空；O8 成立。
- commit：`docs(gpui): 18o CHANGELOG 与账本收口` + `git push`

## 4. 风险与对策

| 风险 | 对策 |
| --- | --- |
| 并发会话 WIP 与本文档批次冲突 | 以编译最小完整集逐文件提交；不覆盖对方文件；提交后核对 HEAD 归属 |
| cargo 包缓存/构建目录锁排队 | 一律走 `build_gpui.bat`（项目内 target/TEMP）；必要时错峰构建 |
| 20k/50k 性能采样受并行 rustc 干扰 | 安静窗口采 3 样本；高负载样本单独记录为环境 WARN |
| GPUI 0.3.14 能力边界（transform/阴影） | 沿用既有近似口径（18j/18l 已登记），不引入不可用 API |
| 50k 全量装载内存超预期 | 若 WS > 160MB 或首帧 > 1s，改「20k 加载上限 + 列表底部加载更多」并在 §6 记边界 |
