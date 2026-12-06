# 18l GPUI 全量复刻收口计划（R1–R15）

> 唯一状态源：本文件。上游差距表见 `docs/18k-gpui-final-parity-plan.md` §2.4；
> 视觉/组件/动效基准 = Argus（`C:\Develop\project\00_AI\Argus` 源码），
> 信息架构与功能面基准 = Tauri 桌面版（`apps/desktop`）。
> 立项：2026-12-07。基线 HEAD `f422239`（18k 已推 main）。

## 1. 基线与目标

| 项 | 基线（2026-12-07 09:00） |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（2.92s，dev profile） |
| `test --test pure_logic` | 48 passed（18k 终验 ×2） |
| geometry | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release 20k 热启动 | 首帧 291–311ms、WS 102.3MB、空闲 0.094s/5s、滚动 p95 0.864–0.938ms |
| 截图 | 48/48（`docs/screenshots/gpui/2026-12-07-18k-final/`） |

本轮目标：把 18k §2.4 登记的 **R1–R15 全部关闭或给出可验收的等价实现**，交付一个
可直接运行、无死入口的 GPUI 桌面壳。完成条件（Oracle）：

- **O1** `build_gpui.bat check` 退出码 0。
- **O2** `build_gpui.bat test --test pure_logic` 全绿，且新增纯函数（项目拖拽落点、重复规则摘要、字号缩放）均有单测。
- **O3** `build_gpui.bat clippy --lib -- -D warnings` 与 `fmt --check` 退出码 0。
- **O4** `node scripts/check-geometry.mjs` 退出码 0（默认字号档几何不变）。
- **O5** release 构建成功；48 场景截图批采全过，并新增 R1/R2/R6/R9 证据图。
- **O6** 20k 性能探针：热启动首帧 ≤350ms、WS ≤110MB、滚动 render p95 ≤2ms、空闲 CPU ≤0.2s/5s。
- **O7** `rg "TODO|unimplemented!|todo!"` 无未实现分支（仅命名误命中）。
- **O8** 文档同步：本文件 §5 证据表、CHANGELOG、`.goal-loop-ledger.md` 回填。

## 2. 范围（R1–R15 映射）

| R | 内容 | 阶段 | 验收方式 |
| --- | --- | --- | --- |
| R1 | 项目拖拽改父/排序（Tauri `planProjectDrop` 语义：横移 ≥ 阈值嵌套/提升，否则同级重排） | L1 | 纯函数单测 + 手工拖拽 + 截图 |
| R5 | 表格/看板/矩阵/日历右键菜单、多选、键盘光标可见 | L1 | 各视图右键打开同一菜单；多选条动作可用 |
| R8 | 日历开始/截止口径切换、右键新建、滚轮切月 | L1 | 切换后分桶与逾期基准正确；截图 |
| R2 | 详情 24px 滑入/淡入、关闭保留绘制、切换任务不闪 loading | L2 | 动画探针 + 截图 |
| R3 | 详情分隔条键盘可调（←/→/Home/End） | L2 | 键盘事件单测/手工 |
| R4 | 列表拖拽插入线/占位（FLIP 按 GPUI 能力近似） | L2 | 截图 + 手工 |
| R6 | 重复规则完整编辑（结束次数/日期/高级月规则/预览），创建 + 详情同源 | L3 | 写库字段核对 + 截图 |
| R7 | 快加 NLP chips 预览/逐项取消、新建继承当前视图默认值 | L3 | 纯函数单测 + 截图 |
| R11 | 长尾并集：回顾角标、回收站剩余天数/两段确认、命令面板最近任务、筛选器预填/损坏提示、行元信息、详情 Markdown/活动/关联/评论多行/字段撤销、节假日手动更新、外观自定义 | L3 | 逐项截图/手工 |
| R9 | 字号 5 档接 `FONT_SCALE`（约 400 处 `text_size`） | L4 | 5 档截图 + geometry 默认档不变 |
| R10 | 同步状态进度/一键同步/退出前同步/离线提示 | L4 | 手工 + 日志 |
| R12 | 非列表视图每帧 `visible_tasks()` 深拷贝 | L5 | perf 探针 + 代码审阅 |
| R13 | 看板每帧 O(项目×任务) | L5 | perf 探针 |
| R14 | reload 无 in-flight 合并/代次守卫 | L5 | 单元/手工连点 |
| R15 | rows_cache 分钟桶、stats 多遍、agenda/回收站非虚拟化、settings 同步写盘、备份列表无界 | L5 | 逐项优化与 perf 证据 |

## 3. 阶段计划（每阶段一个 commit，T0 = 2026-12-07 09:00）

| 阶段 | 任务 | 交付标准 | 时间节点（预计） |
| --- | --- | --- | --- |
| **L0 计划** | 本文件入库；账本开轮 | 文档入库 + commit | T0 + 0.5h |
| **L1 操作路径** | ① `project_tree::plan_project_drop` 纯函数（移植 Tauri）+ 单测；② 项目行 `on_drag/on_drag_move/on_drop`，落点三态视觉（嵌套/提升/重排）；③ 写 `sort_order` 全序 + `parent_uuid`，失败 Toast + 重拉；④ 抽出 `open_task_menu` 供列表/表格/看板/矩阵/日历复用；⑤ 表格 Ctrl/Shift 多选与键盘光标可见；⑥ 日历口径切换 + 右键新建 + 滚轮切月 | check + tests + clippy；R1 单测覆盖 nest/outdent/reorder/环；三视图右键可开；日历口径切换生效 | T0 + 6h（2026-12-07 15:00） |
| **L2 详情/拖拽** | ① 详情开合 250ms 位移+淡入，关闭延迟卸载；② 切换任务保留旧内容直至新数据到达；③ 分隔条 FocusHandle + ←/→/Home/End；④ 列表拖拽插入线（上/下半区 2px accent）+ 放下后 220ms 行归位近似；⑤ 详情分隔条 hover grip | check + tests；开合/分隔条/拖拽截图；无可感知闪白 | T0 + 13h（2026-12-07 22:00） |
| **L3 功能补齐** | ① `RepeatEditor` 共享组件（创建/详情双入口）：模式/间隔/星期/结束方式（永不/次数/日期）/月模式/从完成日；② 快加 chips：解析结果预览、× 逐项取消、视图默认值继承；③ R11 长尾逐项（见 §2） | check + tests + clippy；重复字段全链写库；chips 可取消；长尾每项可操作 | T0 + 29h（2026-12-08 14:00） |
| **L4 字号/同步** | ① `theme::font()` + 全局 `FONT_SCALE`，`text_size(px(...))` 全量替换；设置页改档即时生效；② 同步按钮进度/一键同步/菜单；退出前同步偏好；离线提示 | 5 档截图字号递增、布局不溢出；默认档 geometry 不变；同步状态可见 | T0 + 35h（2026-12-08 20:00） |
| **L5 性能** | ① `visible_tasks` 返回 `Rc` 缓存；② 看板分组缓存；③ reload 单飞 + pending 合并；④ agenda/回收站虚拟化、stats 单遍、settings 写盘去抖、备份列表上限 | 20k perf 探针不劣于基线；代码审查确认无每帧 O(n) 全量克隆 | T0 + 39h（2026-12-09 00:00） |
| **L6 终验** | release 重建、pure_logic ×2、clippy/fmt、geometry ×2、48+ 截图、20k perf ×3、文档回填、推送 main | O1–O8 全部有证据；main 与 origin 同步 | T0 + 44h（2026-12-09 05:00） |

## 4. 实现约束

- 一律 `build_gpui.bat`（VS 环境、Strawberry perl、仓库内 `CARGO_TARGET_DIR`）；不直接 `cargo test`。
- 全部写库走 `service.rs` → `orbit-core`；GPUI 壳不写业务规则。`sort_order` 批量写复用
  `business_api::update_todo_project`。
- 项目拖拽判定移植 Tauri `shared/project-tree.ts::planProjectDrop`，阈值 `DRAG_REPARENT_PX = 48`
  由 Argus/Tauri 同档；纯函数放 `project_tree.rs` 并配 `#[cfg(test)]`。
- 右键菜单必须复用 `app.rs` 已有点击动作（打开详情/完成/收藏/我的一天/项目/标签/优先级/删除），
  不另造一套动作集。
- 字号缩放只改 `text_size`；几何常量（行高、间距、宽度）不随字号缩，避免几何断言漂移。
- 动效统一走 `ui::motion` / `AppMotion` 档位；`set_reduce_motion` 下直接落位。
- 每阶段先 `check`，再 `pure_logic`，最后 `clippy`；提交前逐文件 `git add`，核对
  `git diff --cached --name-only`。

## 5. 验收证据（收尾回填）

| 检查 | 结果 |
| --- | --- |
| `check` / `clippy` / `fmt` | 待回填 |
| `pure_logic` ×2 | 待回填 |
| geometry ×2 | 待回填 |
| release 构建 | 待回填 |
| 截图 | 待回填 |
| 20k 性能 ×3 | 待回填 |
| R1–R15 关闭表 | 待回填 |
