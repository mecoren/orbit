# 18m GPUI 生产就绪收口计划（M1–M5）

> 触发：2026-12-07 用户再次要求「全面采用 GPUI + GPUI Kit，1:1 复刻 Argus（组件/样式/交互/动效/性能），
> 布局以本仓 Tauri 版为准，按阶段计划施工、每个大步骤提交并进主分支，交付可直接投产版本」。
>
> 口径沿用 18d/18h/18i/18j/18k/18l，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、材质、
> 动效与性能口径取 Argus 源码逻辑值**。18l 已关闭 R1–R15；本轮只做「18l 之后仍能被用户看见、
> 摸到、测到」的剩余差距，不重复施工已验收项。唯一状态源：本文件。

## 1. 基线（2026-12-07 12:00 本地实测，非台账转述）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `build_gpui.bat test --test pure_logic` | **60 passed / 0 failed**（1.66s） |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0 |
| `build_gpui.bat fmt --check` | 退出码 0 |
| `node scripts/check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| git | `main == origin/main == 4d0f696`（18l 长尾两提交已推送） |
| release exe | `target/release/orbit-gpui.exe` 54,470,144 B（2026-12-07 11:24） |
| 20k 性能（本机实测 2 样本） | 启动 536/671ms、首帧 577/722ms、WS 117.3/112.4MB、私有过 107.1/102.7MB、滚动 render p50 0.40/0.44ms、p95 0.87/0.78ms、max 32.0/6.5ms |
| 稳态空闲 CPU（窗口后 12s 起测 10s） | **0.188s/10s**（≈0.094s/5s，与 18l 0.047–0.125s/5s 同档）；现有探针 6s 即测到 0.67–0.80s/5s，是启动尾活未排空 |
| 截图 | `docs/screenshots/gpui/2026-12-07-18l-r4r15/` 48 + 4 张 |

> 性能口径修正（本轮内置）：`perf-probe.ps1` 的 idle 窗口紧贴首帧（SettleMs 6s），量到的是启动尾活；
> 本轮把稳态空闲改为「首帧后 12s 起测 5s」，并在证据表同时保留 6s 口径旧值，避免与 18l 台账断链。

## 2. 差距表（三路审计回填，2026-12-07 12:40）

> 审计口径：Argus `src-gpui/src` 源码；Tauri `apps/desktop-tauri/src`；GPUI 现状 `apps/desktop-gpui/src`。
> 只列**真实可验证**差距，已验收项不重复。

### 2.1 Argus 共享组件/动效

| # | 缺口 | Argus 证据 | orbit 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| A1 | 图标悬停动效缺失：指针进入控件时图标播一次（齿轮转 60°、刷新转 360°、箭头轻推、眼睛眨、换图标弹入），减少动效时不动 | `frontend/icon_motion.rs:1-300` | 全部图标静态 | P1 | ✅ M1（`ui/icon_motion.rs`，接入 `icon_button`/`toolbar_icon_button`） |
| A2 | 通用 FLIP 原语缺失：Argus `Flips` 支持中断续播；表格/列表共用 | `frontend/flip.rs:1-220` | R4 一次性 `HashMap` 近似，二次拖拽跳位 | P1 | ✅ M1（`ui/flip.rs`，任务行 + 项目行接入） |
| A3 | **表格列宽拖拽/持久化**（含列重排/列选择器） | `tables/tracks.rs:499,588,659`、`tables/widths.rs:1-20`、`tables/header.rs:15-111` | 固定列宽，表头仅点击排序 | P1 | ✅ 18n（拖宽/列选择器/重排 + 落盘） |
| A4 | 设置行/设置卡共享原语 | `pages/settings/cards.rs:57-363` | 设置页各卡自行拼装 | P1 | ✅ 18n（ui/settings.rs 原语层） |
| A5 | 共享模态 DialogFrame：动态高度/堆叠/焦点圈定/96% 缩放入场 | `dialogs/frame.rs:161-376`、`dialogs/presence.rs:1-12` | 确认卡仅遮罩淡入、固定 420、无缩放 | P2 | ✅ M4 |
| A6 | Spinner/忙态指示 | `widgets.rs:1098-1148` | 加载态只有「加载中…」文本 | P2 | ✅ M4 |
| A7 | 键帽一键一框（按 + 拆分） | `widgets.rs:1059-1090` | 单框整串 "Ctrl+F" | P2 | ✅ M4 |
| A8 | 侧栏折叠/调宽动画（250ms 宽度过渡、拖拽、键盘） | `layout.rs:133-235` | 宽/窄轨二选一硬切换 | P2 | ✅ 18n（250ms 宽度过渡 + 拖拽/键盘 + 落盘） |
| A9 | 共享 select 下拉（compact/superseded/键盘/滚动入视） | `widgets.rs:1188-1540` | ghost button + menu 临时拼 | P2 | ✅ 18n（ui/select.rs + 表格排序接入） |
| A10 | 图表 sparkline/时间序列 | `charts.rs:392`、`charts/sprites.rs:305` | 统计页自绘热力图/条形 | P2 | ✅ 18n（统计页迷你柱/星期分布/热力图已覆盖；不引图表库） |

### 2.2 Tauri 功能面（11 P1 + 23 P2）

| # | 缺口 | Tauri 证据 | GPUI 现状 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| F1 | 批量动作无撤销（Tauri 全部 pushUndo + toast 承诺 Ctrl+Z） | `shared/batch-actions.ts:74-356` | `batch_patch`/`delete_selected` 无 undo | P1 | ✅ M3 |
| F2 | 项目回顾「开始回顾」向导缺失 | `review-center.tsx:213` | 只有已回顾/暂缓/周期 | P1 | ✅ M3 |
| F3 | 危险确认两段 + 3/5s 时停（回收站清理/清空、备份恢复、重加密） | `trash-page.tsx:273-319`、`sync-section.tsx:2019-2070` | 单次或内联确认 | P1 | ✅ M3 |
| F4 | 看板列满 60 条无出口 | `kanban-view.tsx:670-678` | 只显示「60 / N」 | P1 | ✅ M3 |
| F5 | 矩阵每格硬截 40 条、无滚动/出口 | `matrix-view.tsx:175-200` | 每格前 40 | P1 | ✅ M3 |
| F6 | 分诊键盘流（1-9/T/M/N/P/D/Backspace/Enter/S） | `triage-dialog.tsx:250-292` | 仅 Esc | P1 | ✅ M3 |
| F7 | 新建/详情标签弹层不能新建标签 | `task-create-drawer.tsx:1096-1107`、`task-detail-drawer.tsx:1790-1803` | 只能勾选已有 | P1 | ✅ M3 |
| F8 | 设置-日历缺手工更新/年份范围/进度取消/缓存明细 | `calendar-section.tsx:241-410` | 仅自动开关 + 元数据 | P1 | ✅ M3 |
| F9 | 今日容量预算输入与超载/偏紧提示 | `today-strip.tsx:96-140` | 只显示已排分钟 | P1 | ✅ M3 |
| F10 | 规划今天缺午休/粒度/无时长兜底/纳入逾期 | `plan-day-dialog.tsx:271-307` | 仅工作起止 | P1 | ✅ M3 |
| F11 | 同步密钥不匹配无提示/自动恢复入口 | `sync-status-button.tsx:120-125` | 后台失败只激活窗口 | P1 | ✅ M3 |
| F12 | 表格缺标签/时长列；多选态勾选框不切换 | `task-table-view.tsx:125-132,620-650` | 固定 8 列、多选仍显示完成框 | P2 | ✅ M4 |
| F13 | 列表行缺我的一天快捷钮/提醒/关联/子任务徽标/全部标签 | `task-list-view.tsx:1205-1295` | 主标签 + 截止/优先级/项目 | P2 | ✅ M4 |
| F14 | 日历右栏行缺元信息、空态无新建 | `calendar-view.tsx:1465-1520,1015-1025` | 标题 + 勾选 | P2 | ✅ M4 |
| F15 | 周/时间轴/年视图滚轮翻页 | `calendar-view.tsx:522-560` | 仅月视图 | P2 | ✅ 18n（周/年滚轮已接；时间轴横向滚轮翻页，纵向留给 24h 滚动） |
| F16 | 月格 +N 可展开当日全部任务 | `calendar-view.tsx:1043-1080` | 静态「3 条 +N」 | P2 | ✅ M4 |
| F17 | 侧栏回顾入口/折叠条入口/项目回顾点可点 | `project-sidebar.tsx:486-552,1221-1228` | 均缺 | P2 | ✅ M4 |
| F18 | 筛选器损坏条目保留/另存预填/侧栏行内管理 | `task-panel.tsx:712-812`、`project-sidebar.tsx:684-699` | 损坏项被丢弃 | P2 | ✅ 18n（侧栏右键应用/管理/另存/删除 + 行内确认） |
| F19 | 状态筛选多选（待办+进行中=未完成） | `toolbar-menus.tsx:244-278` | 单档循环 | P2 | ✅ M3（状态多位掩码已在代码中，此行原为漏更新） |
| F20 | 冲突记录「待处理/全部」筛选与未处理角标 | `sync-conflict-section.tsx:204-205` | 无筛选无角标 | P2 | ✅ M4 |
| F21 | 同步账本/孤儿桶回收/单向诊断/Mica 读数 | `sync-section.tsx:1157-1234`、`diagnostics-section.tsx:307-410` | 均无 | P2 | ✅ 18n（账本卡 + 孤儿桶 GC + 单向诊断 + Mica 读数） |
| F22 | 自定义主题新增/编辑/删除（深浅双色板） | `theme-section.tsx:280-350` | 仅预设强调色 | P2 | ✅ 18n（自定义主题 CRUD，单 accent + 明暗基底） |
| F23 | 开源组件筛选/排序/详情/链接 | `about/components-section.tsx:36-120` | 静态平铺 | P2 | ✅ 18n（详情展开 + 打开主页/复制链接） |
| F24 | 更新失败复制 Release 链接/上次检查时间 | `updater-section.tsx:36-75,140-150` | 仅错误文案 | P2 | ✅ M4 |
| F25 | CSV 导入行级进度 + 取消 | `sync-section.tsx:2451-2465` | 预览可取消、导入无进度 | P2 | ✅ 18n（core 任务轮询 + 进度条 + 取消） |
| F26 | 关闭隐藏到托盘 + 首次提示 | `app-shell.tsx:70-85` | 仅最小化任务栏 | P2 | ✅ M4 |
| F27 | 右键菜单 Shift+F10/菜单键唤起 + 顶部快捷日期/优先级图标行 | `context-menu.tsx:70-80`、`task-context-menu.tsx:228-284` | 仅鼠标右键 | P2 | ✅ 18n（图标行原语 + 日期/优先级两行） |
| F28 | 详情子任务添加子级/移动 | `task-detail-drawer.tsx:1577-1612` | 只有提升/转独立 | P2 | ✅ 18n（补齐提到顶层） |
| F29 | 详情活动前后值/显示更多/附件缩略图 | `task-detail-drawer.tsx:2570-2705` | 动作名 + 固定 30 条 | P2 | ✅ 18n（30→100 + 图片缩略图） |
| F30 | 详情标题/描述 Esc 取消还原 | `task-detail-drawer.tsx:1289-1302` | 仅失焦保存 | P2 | ✅ 18n（Esc 还原标题/描述） |
| F31 | 列表/看板/日历右栏空态带新建 | `task-list-view.tsx:545-560` 等 | 无按钮 | P2 | ✅ M4 |
| F32 | 回收站单条恢复/标签删除确认 | `trash-page.tsx:214-250`、`label-manager.tsx:185-210` | 直接执行 | P2 | ✅ M4 |
| F33 | 设置-待办每日摘要实时预览（今日截止/逾期/已完成） | `todo-section.tsx:300-348` | 仅开关与时刻 | P2 | ✅ M4 |
| F34 | 工具栏独立「模板」下拉 | `task-panel.tsx:826-845` | 藏在「更多」菜单 | P2 | ✅ M4 |

### 2.3 性能架构

| # | 缺口 | Argus 证据 | orbit 现状 | 预估收益 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P1 | 稳态空闲口径失真（探针 6s 即测，混入启动尾活） | — | 6s 口径 0.67–0.80s/5s vs 12s 后 0.094s/5s | 口径修正 | ✅ M2 |
| P2 | **写后整快照 reload 双跑**：写路径显式 reload + 事件泵 250ms 再 reload | `backend.rs:80-130,412-476`（按命令合并） | `app.rs:1814-1839` + `:1227-1243`，单飞不去重串行两次 | 每次写省 20–60ms 后台 + 10–20ms UI | ✅ M2 |
| P3 | overview 每轮 5 次、core 每次两次全表聚合 | 派生自单份快照 | `service.rs:278-290`、core `generic_repo.rs:513-548` | 5–15ms/次 | ✅ M2 |
| P4 | UI 线程建行/析构 + 每 60s 整份缓存重建 | `backend.rs:412-476`、`tables/rows.rs:201-209` | `app.rs:3912-4063`、`logic.rs:358-363` | 10–25ms UI 停顿 | ✅ M2 |
| P5 | 首帧前 eager 建设置页/搜索浮层（25+ 输入）、同步托盘/AUMID 写盘 | `frontend.rs:405,886-896` | `app.rs:714-733`、`views/settings.rs:443-529`、`aumid.rs:30-35` | 5–20ms 首帧 | ✅ M2 |
| P6 | 空闲无条件 3s 窗口落盘 + 托盘 100ms 轮询 | `window_state.rs:124-139`、`shell/tray.rs:1-6` | `main.rs:140-158`、`tray.rs:128-131` | 0.01–0.02s/5s + 20 次/分磁盘写 | ✅ M2 |
| P7 | 50k 全量装载（core 已有分页/看板窗口化通道未接） | `backend.rs:782-820` | `service.rs:294-306` 固定 page_size=50_000 | WS -5~10MB、reload -10~30ms | ✅ 18o（50k 全量实测通过，登记为支持上限） |

## 3. 阶段计划（每阶段一个 commit，T0 = 2026-12-07 12:00）

| 阶段 | 任务 | 交付标准 | 时间节点 |
| --- | --- | --- | --- |
| **M0 计划** | 本文件入库；账本开轮；基线冻结 | 文档 + 账本提交 | ✅ 12:20（`6b1df97`） |
| **M1 Argus 动效原语** | ① `ui/icon_motion`（映射/注册表/pose/减少动效/512 上限）+ 接入图标钮；② `ui/flip::Flips`（中断续播）+ 任务行/项目行接入；③ 单测 | check/clippy/fmt 0；`pure_logic` 62 passed | ✅ 12:45 |
| **M2 性能** ✅ | ① perf 探针稳态口径；② 写代次去重（P2）；③ overview 单遍聚合（P3）；④ 首帧 eager 后移（P5）；⑤ 窗口落盘按变化/托盘轮询（P6）；⑥ 复测 20k | 首帧/WS/稳态空闲/滚动四指标有对照；无回归 | T0 + 4h（16:00） |
| **M3 Tauri P1** ✅ | F1–F11 + F19 逐条关闭（批量撤销、回顾向导、危险确认、看板/矩阵出口、分诊键位、新建标签、日历缓存、容量预算、规划参数、密钥不匹配、状态多选） | 每条有截图/手工证据；写库字段核对 | T0 + 9h（21:00） |
| **M4 Tauri P2 + Argus 组件** ✅ | A3–A9、F12–F18、F20–F34 逐条关闭 | 同上 | T0 + 14h（02:00） |
| **M5 终验** ✅ | release 重建；`pure_logic` ×2；clippy/fmt；geometry ×2；48 + 新增场景截图；20k 性能 ×3；文档/CHANGELOG/账本回填；推送 main | O1–O7 全证据；main == origin/main | T0 + 16h（04:00） |

## 4. 实现约束

- 一律 `build_gpui.bat`（VS 环境、Strawberry perl、仓库内 `CARGO_TARGET_DIR`）；不直接 `cargo test`。
- 写库一律走 `service.rs` → `orbit-core`；GPUI 壳不写业务规则。
- 动效一律走 `ui/motion` 与 `AppMotion` 档位；`reduced_motion()` 下所有新动效直接落位（`Motion` 不启动、`Flips` 不插值）。
- 图标动效注册表必须**有界**：Argus 以 512 项上限整体清空（控件名随通知/对话框无限增长）；照搬并在注释标注 `// bounded: ...`。
- 新动效不得引入常驻逐帧渲染：`moving_icon` 只在一次播放期内挂 `with_animation`，播完回到静态元素。
- 每个阶段先 `check`，再 `pure_logic`，最后 `clippy` + `fmt`；提交前逐文件 `git add`，核对 `git diff --cached --name-only`。
- 视觉/交互改动必须用 `capture-screens.ps1` 起真窗口目检；几何默认档不得漂移（`check-geometry.mjs`）。

## 5. 完成判据（Oracle）

- **O1** `build_gpui.bat check` 退出码 0。
- **O2** `build_gpui.bat test --test pure_logic` ≥ 62 passed / 0 failed（后续批次新增纯函数继续累加），连跑两遍。
- **O3** `build_gpui.bat clippy --lib -- -D warnings`、`fmt --check` 退出码 0。
- **O4** `node scripts/check-geometry.mjs` 退出码 0 ×2。
- **O5** `cargo build --release` 成功；48 + 新增场景截图批采全过（0 失败）。
- **O6** 20k 性能：稳态空闲 ≤0.2s/5s、WS ≤110MB、滚动 render p95 ≤2ms、首帧有对照记录（目标 ≤350ms）。
- **O7** `rg "TODO|unimplemented!|todo!"` 无未实现分支（命名误命中除外）；文档/CHANGELOG/账本回填；`main == origin/main`。

## 6. 终验证据（2026-12-07 18:00）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` / `clippy --lib -- -D warnings` / `fmt --check` | 退出码 0（M4 后复跑；clippy 34.07s） |
| `build_gpui.bat test --test pure_logic` ×2 | **63 passed / 0 failed**（两次均 1.6s） |
| `node scripts/check-geometry.mjs` ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release 构建 | 退出码 0，`Finished release profile in 8m 54s`（55,186,944 B） |
| 48 场景截图 | `docs/screenshots/gpui/2026-12-07-18m-final/` **48/48**，1942×1259（150% DPI 物理像素） |
| 20k 性能（安静窗口 6 样本） | 首帧 **447/461/520ms**（批 A）与 **508/582/630ms**（批 B），中位约 514ms（环境负载 83%，属 WARN）；WS **86.4–99.9MB**（≤110 ✓）；稳态空闲 **0.078–0.156s/5s**（≤0.2 ✓）；滚动 render p95 **0.78–1.02ms**（≤2 ✓）；render max 4.8–7.3ms |
| 环境说明 | 15:00 起显示器切到 **150% 缩放**（2560×1600 物理 / 1707×1067 逻辑）；截图/性能脚本已补 Per-Monitor V2 感知，否则 PrintWindow 只截左上 1/3。性能复测时会话内有并发 rustc（16 进程、负载 100%）时数字不可用，另记安静窗口样本。 |

> 截图与几何：几何探针读应用日志的逻辑像素，与 DPI 无关；截图脚本此前 DPI-unaware，
> 150% 下 `GetWindowRect` 返回虚拟化 1295×839、`PrintWindow` 只覆盖物理窗口左上角。
> 修复后 48 张均为完整窗口（1942×1259）。

## 7. 长尾补收（18n，2026-12-07 晚）

M5 后仍登记的 12 项（F21/F22/F25/F27/F28/F29/F30/K12 + A3/A4/A8/A9）已由
[`18n-gpui-longtail-close.md`](18n-gpui-longtail-close.md) 全部关闭：

- 门禁：check / clippy / fmt 0；`pure_logic` **65 passed**；geometry ×2；release 2m52s（56,638,464 B）。
- 截图：`docs/screenshots/gpui/2026-12-07-18n-final/` **53/53**（新增 49 主题编辑器 / 50 同步账本 / 51 表格自定义列 / 52 诊断 Mica / 53 组件详情）。
- 20k 性能（安静窗口 3 样本）：首帧 **310/315/390ms（中位 315，≤350）**；WS **87.0–88.0MB**；稳态空闲 **0.094–0.141s/5s**；滚动 p95 **0.707–0.810ms**。
  系统高负载复测 3 样本：首帧 520/578/608ms（中位 578，环境 WARN，与本文件 §6 的 447–630ms 同档）；WS 100MB（§6 观测区间 86–100MB）；滚动 p95 0.681–0.928ms。
- 补批：F15（时间轴横向滚轮翻页）、F18（侧栏筛选器右键管理 + 行内删除）、F23（组件详情展开 + 打开主页/复制链接）、A10（统计页迷你柱/星期分布/热力图覆盖）也已关闭；check/clippy/fmt 0、65 tests、release 5m38s、截图补 53。
- F19 行漏更新已修正为 ✅ M3（状态多位掩码在 M3 即已实现）。
- P7 已由 [18o](18o-gpui-final-parity-plan.md) §2.1/§6.3 以 50k 全量实测关闭（首帧 385/387/391ms、WS 112.2MB、滚动 p95 0.835–0.845ms；50k 登记为受支持上限，不做分页下推）。
