# 24 GPUI 第 36 轮：Argus/Tauri 剩余可本机闭环缺口收口（2026-12-16）

> 触发：用户要求执行完整的端到端 GPUI 开发任务：前端代码限定在 `apps/desktop-gpui`，
> 技术栈保持 GPUI + GPUI Kit，UI/交互以本地 Argus 为 1:1 基准，功能面与发版流程对齐 Tauri，
> 先出分阶段原子计划，每个大步骤独立提交并合并 `main`，最终交付可运行、可验证版本。
>
> 口径继承 `docs/18d`–`docs/18aj`、`docs/20`、`docs/22`、`docs/23`：信息架构与功能面取 Tauri，
> 共享组件几何/材质/动效/交互语义取 Argus；`docs/18o §2.3`、`docs/18ab §8` 登记的有意差异与
> 宿主边界不重复施工，只收口本机可验证的真实缺口。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| G36-1 | 编译/静态检查全绿 | `build_gpui.bat check --bins --examples`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| G36-2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 132 且新增用例全通过 |
| G36-3 | 无头交互不退化 | `build_gpui.bat test --features ui-test --test ui_behavior` 全绿 |
| G36-4 | 跨壳/入口/门禁/对齐全绿 | `gpui-parity`、`ui-entry-parity`、`audit-unbounded --gate`、`gpui-gate --gate`、`oss-parity --gate`、`parity-report` 退出码 0 |
| G36-5 | 视觉/几何不漂移 | release 构建成功后 `node scripts/check-geometry.mjs` 退出码 0（若本轮未重建 release 则明确记录边界，不伪造） |
| G36-6 | 文档/Git 收口 | 本文件落地记录/证据、CHANGELOG、`docs/22`、账本一致；每批独立 commit 并 `--no-ff` 合并 `main`，`main` 可运行 |

## 1. 基线（2026-12-16，HEAD `78cb3879`）

| 项 | 结果 |
| --- | --- |
| 工作区 | `main` 干净 |
| `pure_logic` | **132 passed / 0 failed** |
| `parity-report.mjs` | `PARITY_REPORT_OK（10/10）` |
| `gpui-parity.mjs` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30 / GPUI 独有 13 白名单 13） |
| `ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK`（设置 13 / 顶层路由 5 / 共享键 20） |
| `gpui-gate.mjs --gate` | `GPUI_GATE_OK（12 项）` |

## 2. 差距审计（本机可闭环项）

| # | 档 | 缺口 | Argus / Tauri 基准证据 | 处置 |
| --- | --- | --- | --- | --- |
| R36-1 | P1 | GPUI 自绘滚动条缺 Argus 的 RTL 镜像与 `frame_edge` 贴框轨道、`track_margin` 轨道内缩；纵向条在 RTL 下仍画在右侧，横向拇指不镜像；`frame_edge` 缺位导致「滚动器比容器宽/高时轨道随内容跑」无法按 Argus 口径处理（`ui/scrollbar.rs` vs Argus `frontend/scrollbar.rs:51-253`）。 | Argus `frontend/scrollbar.rs` 的 `Geometry::{reversed, along, start}`、`Scrollbar::{frame_edge, track, track_margin, at_frame_edge}`；Argus 单测 `a_wide_list_scrolls_past_a_fixed_vertical_track_above_the_rail` / `ordinary_tracks_stay_inside_their_scroller`。 | **本批修复**：移植 RTL/贴框/轨道内缩几何与构造器，保留 GPUI 既有 `content`/`rail_below`/`glide_key` 扩展；新增纯函数几何与单测。 |
| R36-2 | P1 | 设置页搜索只过滤左侧分区名（`views/settings.rs:10605`），不是 Argus `section_search` 的设置项级搜索：不能按条目/说明跨分区命中、无结果页、无点开定位高亮；Rune 已在 R21 按 Argus 补齐（`docs/19 §32`），GPUI 仍缺。 | Argus `pages/section_rail.rs` + `argus-view-logic::section_search`；GPUI 现状 `section_search` 仅 `section.label().contains(query)`。 | **本批修复**：在 `ui/settings.rs` 增加设置项目录与 Argus 同口径折叠/多 token 匹配纯函数；搜索非空时展示按分区分组的结果页，点击切分区并 1.8s 缓出定位高亮；`Esc` 清空搜索；补纯逻辑与无头/逻辑回归。 |
| R36-3 | P2 | `docs/22 §6` P1-4/P1-6 记录 GPUI 无主路径 e2e；`ui_behavior` 仅 5 条原语用例。 | Tauri Playwright 86 条、Rune workflow 用例；GPUI 侧仅纯逻辑。 | 本轮在不引 WebDriver 的前提下补设置搜索/滚动条几何等可无头验证路径；桌面主流程 WebDriver 仍登记为宿主边界。 |
| R36-4 | P2 | `parity-report` 10 项未覆盖本轮新增的 Argus 原语能力/设置搜索锚点，后续回归会静默丢失。 | `apps/desktop-gpui/scripts/parity-report.mjs`。 | 增加设置搜索与滚动条 Argus 能力静态护栏，门禁项 10 → 11/12。 |

> 不重复施工项：`docs/18o §2.3` 有意差异（设置页布局/侧栏宽/详情宽/Toast 方位/标题栏结构）、
> `docs/18ab §8` 宿主边界（签名 Release 真升级、mac/Linux 真机、读屏软件、官方 GPUI 0.3 无子树绘制期变换）、
> `docs/18aj §1` 已关闭项；发现新候选须先核对台账，不把已决事项改写成缺口。

## 3. 阶段计划（原子节点）

| 批次 | 节点 | 内容 | 交付标准 / 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| S0 | 基线 + 计划 + 审计入库 | 复验基线；本文件入库 | §0–§3 入库；独立 commit | 0.3h |
| S1 | 滚动条 Argus 能力补齐 | `ui/scrollbar.rs` 移植 RTL 镜像 / `frame_edge` / `track_margin` / `view` 构造器；抽出可测轨道/拇指几何；`tests/pure_logic.rs` 增补 Argus 同口径几何用例 | `check`/`clippy`/`fmt` 0；`pure_logic` ×2 新增用例通过；无消费点回归 | 1.0h |
| S2 | 设置项级搜索与定位 | `ui/settings.rs` 设置项目录 + `fold_search`/`parse_query`/`search_settings`（Argus `section_search` 同口径）；`views/settings.rs` 结果页、命中分组、点击定位 + 1.8s 缓出高亮、`Esc` 清空、导航过滤保留；`tests/pure_logic.rs` 搜索纯函数用例 | `pure_logic` ×2 全绿；手动/无头验证搜索结果页与定位链路；`check`/`clippy`/`fmt` 0 | 2.0h |
| S3 | 对齐门禁与文档 | `parity-report.mjs` 增加原语/搜索锚点校验；更新 `docs/24` 落地证据、`docs/22`、`CHANGELOG`、账本 | `parity-report` 全绿；文档链一致；独立 commit | 0.5h |
| S4 | 终验与合并 | `check --bins --examples`、`clippy --lib -- -D warnings`、`fmt --check`、`pure_logic` ×2、`ui_behavior`、全部门禁；按构建条件跑 geometry；每批 `--no-ff` 合并 `main` | G36-1–G36-6 全绿；证据回填 §4 | 1.5h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | 待填 | 基线 + 计划入库 | 基线 §1 全绿 |

## 5. 终验证据

待 S4 回填。

## 6. 宿主边界（不宣称完成）

沿用 `docs/18ab §8` 与 `docs/22 §6`：
- 真实签名 Release vN-1→vN 应用内升级：本机无 updater 私钥、GitHub Release 无 GPUI 资产，不伪造；
- macOS/Linux 安装/IME/读屏/托盘真机与 175% DPI 矩阵：本机无对应宿主；
- NVDA/VoiceOver/Orca 读屏软件实机：本机未安装；
- 官方 GPUI 0.3.0 无任意子树绘制期变换：对话框缩放仅保留 opacity，页面/行 FLIP 与列拖拽用相对偏移近似（已登记 `docs/20`）。
