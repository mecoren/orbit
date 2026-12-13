# 18ad GPUI 第 29 轮对标收口（2026-12-13 → 12-14）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与发版
> 流程看齐 Tauri、先出分阶段计划、每个大步骤提交主分支、交付可运行可投产版本」。
>
> 与前序关系：18ac 已收口第 28 轮的交互/功能/发布链残余，并把「对齐度校验机制」固化
> 成 `scripts/parity-report.mjs`（9 项）。本轮从 18ac §2.2/§2.3 的登记项里挑出仍可
> 在本机闭环的项，新增 Argus 标题栏第 4 钮与分段控件两处 1:1 缺口，其余 P2 逐项复核。
> 口径不变：信息架构与功能面取本仓 Tauri 桌面版；组件几何/材质/动效/交互语义取
> Argus 源码逻辑值；上游版本仍锁 gpui-kit `=0.12.0` / vendor gpui-pre `0.3.15` / Rust 1.100。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check` / `check --all-targets`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 106 |
| D-O3 | 新增交互有真机取证 | `scripts/pin-probe.ps1` 输出 `PIN_PROBE_OK`；分段 tooltip 截图目检 |
| D-O4 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O5 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `parity-report` 退出码 0 |
| D-O6 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；截图 63/63 |
| D-O7 | 文档/Git 收口 | 18ad/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-13，HEAD `c46feb91`）

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `pure_logic` | **106 passed / 0 failed** |
| `clippy --lib -- -D warnings` | 退出码 0 |
| `cargo fmt --check`（包级） | 退出码 0 |
| `gpui-parity` | 两侧共 130 项；Tauri 独有 31（白名单 31）；GPUI 独有 13（白名单 13）；`GPUI_PARITY_OK` |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |

## 2. 三路审计与本轮处置

### 2.1 Argus 原语 / 布局 / 交互

| # | 档 | 差距 | 处置 |
| --- | --- | --- | --- |
| A29-1 | P1 | 标题栏缺 Argus 第 4 钮「窗口置顶」（18ac A-P2-8 曾登记为 gpui-pre 无公开 API） | ✅ 本轮关闭：`window_pin.rs` 直接走既有 `windows-sys` 的 `SetWindowPos(HWND_TOPMOST/NOTOPMOST)`，与 Argus `activation.rs::keep_on_top` 同路径；`shell::caption_pin` 46×32、pin 图标、开启转强调色、`role=Button`/`aria_toggled`/`accessibility_id("caption-on-top")`；`settings.always_on_top` 落盘并在启动恢复；非 Windows 宿主不画钮。 |
| A29-2 | P2 | 分段控件纯图标项无 tooltip；离开页面期间改选中后回页会从旧位置滑入（18ac A-P2-9） | ✅ 本轮关闭：图标项按自身无障碍标签挂 500ms 提示（`trigger_styled`，wrapper `flex_shrink_0` 不改几何）；新增 `segments_at_epoch`，视图模式分段接 `page_seq`，换页首帧直接落位，页内切换仍 250ms 滑动。 |

审计另核（不新增改动）：

- 18ac A-P2-10（Toggle 未吞冒泡、开/关文案硬编码）：现调用点均无「可点击父行 + Toggle」
  组合，开/关文案在产品中文单语下与 Argus 本地化结果一致；重构 API 会改变「点整行
  文案也切换」的既有行为，按「不做超需求抽象」保持现形，新增调用点若落在可点击行内
  需自行 `stop_propagation`。
- 18ac A-P2-13（不定量进度条）/ A-P2-15（Select 变体）：仍无消费方，不新增死原语。
- 18ac A-P2-14（表格列对话框）：Tauri 亦无，信息架构取 Tauri，不算 GPUI 缺口。

### 2.2 Argus 复查新增项（18 项，本轮修 11 / 登记 7）

| # | 档 | 差距（Argus 取证 → 本壳） | 处置 |
| --- | --- | --- | --- |
| A29-3 | P2 | 输入框/搜索框聚焦 2px 强调底线挂在带 border 的框内，下半截被描边盖住只剩 1px（Argus `widgets.rs:875-879`、`layout.rs:1013-1019` 挂在无 border 外层 `bottom_0`） | ✅ `5f5b308a`：`field::field` 与搜索框改「带边框面 + 外层底线」两层结构。 |
| A29-4 | P2 | 页签「⋯」是无面 ghost 钮，菜单按按钮左下展开（Argus `layout.rs:1286` 用 `tool_face`，`:1392/1426-1429` 用 `Side::Below` 贴右下） | ✅ `5f5b308a`：改 `toolbar_icon_button`（32 方形/control 面/描边/底缘）；`MenuAnchor::BoundsBelowRight` + `trigger_anchor_below_right`，右键 SHUT_CLICK 同源判定。 |
| A29-5 | P2 | 侧导航 icon-label gap 与水平内边距 8，Argus 为 12（`layout.rs:267-269/449`） | ✅ `5f5b308a`：两处改 `SPACE_LG`。 |
| A29-6 | P2 | 设置行图标 16px muted，Argus 20px ink（`pages/settings/cards.rs:14-18`） | ✅ `5f5b308a`。 |
| A29-7 | P2 | 表格每行 `tab_index(0)`，Tab 会逐行走；Argus 行非 Tab 停靠、选择键在表级（`tables/body.rs:472-483`、`tables/view.rs:86-91`） | 登记：本壳行内已有 Enter/Space 行级键盘动作，直接去掉 tab_index 会失去键盘可达性；需先做「表级 roving focus」再移除，避免半改破坏 a11y。 |
| A29-8 | P2 | 对话框/下拉未播完入场即关闭时从 100% 重新收场（Argus `dialogs/presence.rs:44-55` 以「入场已播时长 − 离场时长」求当前姿态） | 登记：需给确认/选择弹层补「离场起点姿态」字段；关闭发生在 250ms 入场窗内的概率低，单独批次做避免回归。 |
| A29-9 | P3 | 菜单未在窗口失焦/改尺寸时关闭（Argus `menus.rs:810-827`） | 登记。 |
| A29-10 | P3 | 子菜单不跟随父菜单滚动（Argus `menus.rs:75-103/1148-1161`） | 登记。 |
| A29-11 | P3 | 选择浮层把焦点移到宿主，触发钮丢失焦点环（Argus 保持触发钮焦点） | 登记：现实现为键盘可用性（Esc/↑↓）服务，改动需同步重做键盘路径。 |
| A29-12 | P3 | 状态栏固定 31px，不随字号档增长（Argus `layout.rs:1701-1708`） | ✅ 30 轮（G30-4）：`status_height()` 默认 31、放大档按 12×1.4 增长。 |
| A29-13 | P3 | 进度线轨道 stroke + 胶囊圆角（Argus `dialogs.rs:943-951` accent 16% + r2） | ✅ `e1fd1abd`。 |
| A29-14 | P3 | 可排序表头 hover 把文字染 ink（Argus `tables/delegate.rs:580-631` 只换底） | ✅ `e1fd1abd`。 |
| A29-15 | P3 | 遮罩退场 100ms 且从满不透明重启（Argus `dialogs/scrim.rs` 167ms 双向、从当前值反向） | 部分登记：时长/反向属同一 presence 批次（A29-8），不单独改。 |
| A29-16 | P3 | 提示卡贴指针 1px（Argus 组件 `m_3` = 12px） | ✅ `57ff0cb7`：可见卡面 +12px，翻转同步；截图目检「列表」提示。 |
| A29-17 | P3 | 侧导航项目间距 2、无滚动条让位（Argus `layout.rs:679` gap4、`:668-680` 滚动时 pr） | ✅ gap 改 4（`57ff0cb7`）；滚动条让位登记（本壳侧栏走自绘拇指，需量 max_offset 后再让位）。 |
| A29-18 | P3 | 品牌字 14 semibold、左距 12（Argus `layout.rs:853-868` 常规字重、标题行 12 + 块 4） | ✅ `5f5b308a`。 |
| A29-19 | P3 | 输入框底预乘卡片层（Argus `widgets.rs:858` 直接吃半透明 `control_face`） | ✅ `e1fd1abd`。 |
| A29-20 | P3 | 所有控件都有 3px 焦点光晕（Argus 只有手绘字段/裸框有焦点环） | 登记：属整体焦点视觉决策，改前需确认键盘导航可发现性。 |

### 2.3 Tauri 功能面（用户可见入口复查，无 P1）

| # | 档 | 差距（Tauri 取证 → 本壳） | 处置 |
| --- | --- | --- | --- |
| T29-1 | P2 | 云端孤儿附件：Tauri 可逐项勾选/全选后删子集（`cloud-unused-attachments-dialog.tsx:195,251`）；GPUI 只显示数量并全删（`settings.rs:6829,6888`、`clean_cloud_unused:1904`） | 登记：需把扫描结果做成多选清单 + 二次确认；数据破坏面大，单独批次实现并补 UI 用例。 |
| T29-2 | P2 | 启用/清除主密码后 Tauri 有「立即重启」（`security-section.tsx:242,163`）；GPUI 只提示「请重启」（`settings.rs:3426,3460`），迁移后连接池已关，需手动重启 | 登记：需 detached relaunch（等旧进程释放单实例互斥量再起新进程），本轮不引入进程级舞蹈。 |
| T29-3 | P3 | DEV 测试数据播种/清空无 Tauri 的两段危险确认（`test-data-section.tsx:261`） | 登记（仅 debug 构建）。 |
| T29-4 | P3 | 托盘「快速添加」Tauri 聚焦行内快加条（`tray.rs:38`），GPUI 打开新建抽屉（`tray.rs:116`） | 登记：涉及跨页焦点定位。 |
| T29-5 | P3 | 月/周日历无滚轮翻页（Tauri `calendar-view.tsx:735,838`） | ✅ 30 轮（G30-1）：三视图统一 24px 累积 + 150ms 前后沿节流。 |
| T29-6 | P3 | 统计热力图格子无日期/完成数悬停提示（Tauri `heatmap-calendar.tsx:257`） | ✅ 30 轮复核：`views/stats.rs` 已逐格 `tooltip::trigger`（登记过时）。 |
| T29-7 | P3 | 描述悬浮预览只在列表行图标（`task_row.rs:218`），详情面板无（Tauri `task-detail-drawer.tsx:1367`） | ✅ 30 轮复核：详情描述全量内联渲染、无 max-h 截断前提，登记为不采纳。 |
| T29-8 | P3 | 节假日缓存只显示年计数，无逐日清单/抓取范围进度（Tauri `calendar-section.tsx:318,357`） | ✅ 30 轮（G30-5/G30-6）：逐日清单 + 四阶段进度/取消/收起。 |
| T29-9 | P3 | 项目回顾节奏缺「每天」档（Tauri `project-review.ts:11`） | ✅ 30 轮（G30-2）：五档横排实测未溢出，回顾中心快捷档同步。 |
| T29-10 | P3 | 保存 `http://` 同步地址无凭据明文警告（Tauri `sync-section.tsx:240`） | ✅ 30 轮（G30-3）：保存后危险色警告行，https/断开清除。 |
| T29-11 | P3 | 首次关闭到托盘无一次性提示（`tray_hint_shown` 字段已在，无 UI 路径） | ✅ 30 轮复核：`main.rs` 已落盘并 `notify_tray_hint()`（登记过时）。 |
| T29-12 | P3 | 托盘退出时 Tauri 显示阻塞同步遮罩（`App.tsx:81`），GPUI 只有 transient notice | 登记。 |

### 2.4 发版 / CI / 安装 / 更新链

复跑 `scripts/parity-report.mjs` **9/9**（版本单一源、CI 双平台 job、三平台资产 +
`latest-gpui.json`、NSIS 语义、独立更新清单/同值公钥、文档链、平台键、跨壳能力、
UI 入口）。本轮未改发布链，无新增缺口；18ac §2.1 的 P0/P1 修复与 §6 宿主边界继续有效。

## 3. 阶段计划

| 阶段 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 基线+审计 | 复跑 5 项门禁、两路只读审计定档 | 本文档 §1/§2 入库 | 0.5h |
| S1 置顶钮 | Win32 置顶 + 持久化 + 原语/标题栏接线 | check/clippy/fmt 0；`PIN_PROBE_OK` | 1h |
| S2 分段控件 | 图标 tooltip + epoch 复位 | 截图目检；pure_logic 不降 | 0.5h |
| S3 审计整改 | §2.2/§2.3 的 P0/P1 按批次落地 | 每批独立 commit，门禁 0 | 1–2h |
| S4 终验 | release + 截图 + 几何 ×2 + pure_logic ×2 + 性能 + 探针 | D-O1–D-O6 全绿 | 1.5h |
| S5 收口 | 18ad/CHANGELOG/AGENTS/账本 | D-O7 | 0.5h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S1 | `e360b71c` | 标题栏第 4 钮 + Win32 置顶 + settings 持久化 | check 0 / clippy 0 / fmt 0 / pure_logic 106 |
| S2 | `26ad3dec` | 分段图标 tooltip + 换页 epoch 复位 | check 0 / clippy 0 / fmt 0 / pure_logic 106 / 截图目检 |
| S1 证据 | `cee1db29` | `caption-on-top` UIA 锚点 + `scripts/pin-probe.ps1` | 168 DPI 实测 `PIN_PROBE_OK` |
| S3 原语 | `5f5b308a` | 导航 12 / 设置图标 20 ink / 字段底线外层 / 更多钮 tool_face + Side::Below | check 0 / clippy 0 / fmt 0 / pure_logic 106 / 截图目检 |
| S3 间距 | `57ff0cb7` | 提示卡 12px 指针距 + 侧栏 4px 行距 | check 0 / fmt 0 |
| S3 视觉 | `e1fd1abd` | 进度线 16% accent+r2 / 输入框底 raw control / 表头 hover 不染字 | check 0 / fmt 0 |
| S1 探针 | `74ef2d4b` | 置顶探针参数化 + 直投点击/重启等待加固 | 本机复跑 `PIN_PROBE_OK` |

## 5. 终验证据

终验 HEAD 为上表 7 个提交之后的文档提交；release 构建于 2026-12-14 00:44。

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（末次 7.8s 增量） |
| `clippy --lib -- -D warnings` | 退出码 0（末次 7.1s 增量） |
| `cargo fmt --check`（包级） | 退出码 0 |
| `pure_logic` ×2 | **106 passed / 0 failed**（1.04s / 1.42s） |
| `ui_behavior --features ui-test` | **4 passed / 0 failed**（菜单 Esc/键盘导航/子菜单/按钮激活；`MenuAnchor::BoundsBelowRight` 改动后复跑） |
| `geometry` ×2 | OK：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | 两侧共 130 项；Tauri 独有 31（白名单 31）；GPUI 独有 13（白名单 13）；`GPUI_PARITY_OK` |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（设置 13 类 → 13 分区；顶层路由 5；共享键 20） |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `gpui-gate --gate` | `GPUI_GATE_OK（12 项）`：20k 275ms/92.8MB、50k 312.5ms/119.2MB、100k 155MB/0.4ms、p95 0.53ms、隐藏 91.8MB/46ms、exe 57.9MB/installer 13.6MB（存储基线） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `pin-probe`（release exe） | `PIN_PROBE_OK`：启动非置顶 → 点击 `WS_EX_TOPMOST` + `always_on_top=true` → 重启恢复 → 再点取消 + false |
| release | `target/release/orbit-gpui.exe` **60,920,832 B**（sha256 前 16 `116219f3858a66f5`），`build --release --locked` 7m39s |
| 截图 | **63/63 ok** → `docs/screenshots/gpui/2026-12-14-round29`（2264×1468，168 DPI） |
| 安装包 | `Orbit-GPUI_0.1.4_x64-setup.exe` **14,303,173 B**（`INSTALLER_OK`，压缩率 23.4%） |
| 20k 性能（gpui20k fixture，6 runs） | 首帧 288–406ms（中位 **307**）；WS 105.1–120.1MB（中位 **120.05**）；ws_late 104–116MB；空闲 CPU 0–0.48s/5s；滚动 CPU 1.14–2.44s |

性能口径说明：本机 `target/tmp/perf-20k`（18ac §7 使用的 20k fixture）已不在工作区；本轮
测量使用截图同款 `target/tmp/gpui20k`（20,000 任务 / 6 标签 / 853 评论 / 272KB 描述，
DB 20.7MB）。18ac 的 20k 92.8MB 与 18z 的 104MB 是另一份 fixture，**不可直接横比**。

同 fixture A/B（`c46feb91` 旧源构建 60,911,104 B vs 本轮 60,920,832 B，各 3 runs）：

| 指标 | 基线 `c46feb91` | 本轮 | 结论 |
| --- | --- | --- | --- |
| 首帧 | 372 / 428 / 320 ms（run1 启动 2727ms 为 Defender 扫新 exe 离群） | 288 / 292 / 406 ms（复测 306 / 308 / 318 / 288） | 同档 |
| WS 6s | 120.2 / 120.1 / 105.0 MB | 120.1 / 120.1 / 105.1 MB（复测 120/120.1/108.7） | 逐 run 持平 |
| ws_late 12s | 119.4 / 115.3 / 100.1 MB | 115.2 / 115.3 / 100.0 MB（复测 115.5/116.6/104.1） | 持平 |
| 滚动 CPU | 2.297 / 2.297 / 2.375 s | 2.328 / 2.438 / 2.438 s（复测 1.25/1.141/1.344） | 同档 |

结论：本轮 UI 代码对 20k 稳态内存/首帧无可归因回归；120MB 档为 `gpui20k` fixture 的
固有水位（旧源同值），低于 gpui-gate 的 50k 119.2MB 口径但高于其 20k 110MB 存储基线，
属 fixture 差异而非代码回归。`gpui-gate --gate` 仍按存储基线全绿（12 项）。

