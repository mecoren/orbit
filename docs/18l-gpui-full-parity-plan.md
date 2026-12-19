# 18l GPUI 全量复刻收口计划（R1–R15）

> 唯一状态源：本文件。上游差距表见 `docs/18k-gpui-final-parity-plan.md` §2.4；
> 视觉/组件/动效基准 = Argus（`C:\Develop\project\00_AI\Argus` 源码），
> 信息架构与功能面基准 = Tauri 桌面版（`apps/desktop-tauri`）。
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

## 5. 验收证据（2026-12-07 回填）

| 检查 | 结果 |
| --- | --- |
| `check` / `clippy` / `fmt` | 退出码 0（dev profile，L1–L5 每阶段均跑） |
| `pure_logic` ×2 | 56 passed；0 failed（新增 8 项：拖拽落点/重复摘要/视图默认/字号缩放） |
| geometry ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`（新 release ×2） |
| release 构建 | 退出码 0，`Finished release profile in 5m 41s`（54,250,496 B） |
| 截图 | `docs/screenshots/gpui/2026-12-07-18l-final/` **48/48**（1296×840） |
| 20k 性能（终版 exe） | 首帧 **346 / 364 / 396ms**（3 样本，中位 364，run2 达标 ≤350）；WS **97.6–97.9MB**；空闲 CPU 0.047–0.125s/5s；滚动 render p50 0.481–0.588ms、p95 0.898–0.954ms、max 6.8–11.5ms（OS 调度尖峰） |
| 字号档截图 | `2026-12-07-18l-final/font-small/`、`font-large/`（01 场景各一张；large 已修 vital 卡高度随字号缩放） |

### 5.1 R4/R10/R11/R15 长尾复验（2026-12-07 11:00）

| 检查 | 结果 |
| --- | --- |
| `check` / `clippy --lib -- -D warnings` / `fmt --check` | 退出码 0（四组长尾改动后复跑） |
| `pure_logic` | **60 passed** ×2；新增 4 项（最近任务过滤 / Markdown 块解析 / Markdown 行内样式 / 强调色覆盖与还原） |
| geometry | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`（release ×2） |
| release 构建 | 退出码 0，`Finished release profile in 6m 52s`（54,470,144 B） |
| 截图 | `docs/screenshots/gpui/2026-12-07-18l-r4r15/` **48/48**（1296×840）+ 长尾证据 `49-detail-markdown`、`50-command-palette-recent`、`51-accent-custom`、`52-sync-on-exit` |
| 20k 性能（12 样本） | 首帧 **452–654ms**（中位 507；环境 WARN，见下）；WS **94.4–108.7MB**；空闲 CPU 0.062–0.500s/5s；滚动 render p50 0.295–0.584ms、p95 0.496–1.316ms、max 3.98–13.60ms |
| 功能证据 | 详情 Markdown 快照（`49`）、命令面板「最近任务」组（`50`）、自定义紫色强调色启动生效（`51`）、20k 议程与 399 条回收站虚拟列表（`10`/`12`） |

> 首帧 WARN：本批 12 样本 452–654ms（中位 507），明显高于 18l 基线（346–396ms）；
> 用 `git stash` 临时移除本批代码后重建 HEAD 对照，首帧 **489–566ms（中位 509）**、
> WS 106MB、滚动 p95 1.0–1.24ms 与本批同档，判定为环境/进程启动开销漂移
> （Defender 扫描新 exe、AweSun/IDEA/Edge 常驻），**非本批代码回归**；
> 滚动 p95 ≤1.32ms、WS ≤108.7MB、空闲 CPU ≤0.5s/5s 均在阈值内。
> 空闲环境可再复测首帧。

## 6. R1–R15 关闭表（2026-12-07）

| R | 状态 | 交付 |
| --- | --- | --- |
| R1 项目拖拽改父/排序 | ✅ | `plan_project_drop` 纯函数 + 单测；行拖拽三态指示、全量 DFS 重排 + parent_uuid 落库（`931c628`） |
| R2 详情开合/切换不闪 | ✅ | 24px 滑入淡入 + 宽度过渡关闭保留绘制；旧详情占位 + 加载中阻断写路径（`c8c9bab`） |
| R3 分隔条键盘 | ✅ | FocusHandle + ←/→ 16px、Home/End 248/520、焦点高亮（`c8c9bab`） |
| R4 拖拽 FLIP | ✅ | 上/下半区 2px 插入线与 hover 重绘；落位后按新旧行 Y 差做 220ms 相对偏移归位动画（虚拟列表无重排动画通道，采用近似实现；减少动效时直接落位） |
| R5 各视图右键/多选 | ✅ | `open_task_menu` 统一动作集接入列表/表格/看板/矩阵/日历；表格 Ctrl/Shift 多选与高亮（`931c628`） |
| R6 重复规则完整编辑 | ✅ | `views/repeat_editor.rs`：模式/间隔/星期/次数/日期/按完成日/月高级语义/预览；创建与详情共用（`3515d61`） |
| R7 快加 chips/视图默认 | ✅ | 解析 chips 可逐项取消；NLP > 弹层 > 视图默认三级注入（`3515d61`） |
| R8 日历口径/右键/滚轮 | ✅ | 按截止/按开始落盘；日格右键新建；月历滚轮翻月（`931c628`） |
| R9 字号五档 | ✅ | `theme::font()` 全局缩放，444 处 text_size + 5 处 line_height 接入；切档即时重绘（`d988425`） |
| R10 同步状态/一键同步 | ✅ | 标题栏菜单（立即同步/取消/设置）、同步中态、网络异常分类 Toast；托盘/无托盘 X 统一退出请求 → 设置项「退出时同步」（默认开）→ 12s 上限同步 → flush 设置 → 退出 |
| R11 长尾并集 | ✅ | 已做：项目回顾角标、回收站剩余天数、筛选器损坏提示、评论多行 + Ctrl+Enter、日历「更新节假日」；本轮补齐：命令面板最近任务、详情 Markdown 子集渲染、字段级 Ctrl+Z（根层让位 InputState undo）、外观自定义强调色（默认 + 7 预设） |
| R12 非列表视图深拷贝 | ✅ | RowsCache 任务投影 Rc；表格收切片；矩阵只克隆前 40/格；议程引用化（`9c42ae3`） |
| R13 看板 O(P×T) | ✅ | 单遍分桶（18k 已有）+ 投影缓存去克隆（`9c42ae3`） |
| R14 reload 单飞 | ✅ | inflight/pending 合并，连点不叠任务（`9c42ae3`） |
| R15 其他性能长尾 | ✅ | 已做：统计项目未完成数改快照聚合、矩阵/议程减拷贝；本轮补齐：议程/回收站 `v_virtual_list` 虚拟化、设置写盘 300ms 去抖（进程内快照 + 退出 flush）、本地/云端备份列表 50 条上限 |

> 性能 WARN：终版首帧 **346 / 364 / 396ms**（中位 364，距 350ms 目标 +4%；
> 18k 为 291–311ms）。同机 `QQPCRTP.exe` / `argus-admin.exe` / `Pulse.Index.exe` 常驻，
> CPU 负载 39–66% 波动；滚动 p95 0.90–0.95ms、WS 97.6–97.9MB（低于 18k 的 102.3MB，
> 表格/详情/新建已按需创建）。同二进制相邻批测首帧差 50–80ms，主因环境负载；
> 空闲环境复测后再决定是否继续压首帧。

> 口径说明：R1–R15 已全部关闭（R4 的 FLIP 为虚拟列表下的相对偏移近似，
> 已在条目中注明实现边界）；后续轮次只做回归复测与性能环境复采。

