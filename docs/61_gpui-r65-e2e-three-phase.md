# 61 GPUI R65 端到端交付：功能对齐 / UI 优化 / 性能优化（2026-12-25）

> 目标：按「功能对齐 → UI 优化 → 性能优化」三阶段继续推进 `apps/desktop-gpui`，每阶段独立分支、逐节点验证、完成后立即提交合并 `main` 并推送。
> 基准：功能以 `apps/desktop-tauri`（Tauri 桌面参考壳）为唯一功能基准；UI 以当前 GPUI 核心设计语言为准（不改视觉基线几何）；性能以 `perf-metrics/gpui-scorecard.mjs` / `gpui-gate.mjs` 与无窗口/到屏实测为证据。
> 依赖基线：`gpui =0.3.0`、`gpui-kit =1.1.0`（2026-12-25 查 crates.io 索引均为最新发布版本，无更新版本可用）。

## 0. 基线（2026-12-25 本机）

- 远端 `main` 已合并 CMP 第三十九轮（`2bab3ce8`），工作区干净。
- `cargo check --bins --examples --offline` 退出码 0。
- `build_gpui.bat test --test pure_logic` → **178 passed**。
- `gpui-parity`：两侧共享 138 项；Tauri 独有 23（白名单 23）；GPUI 独有 14（白名单 14）。
- `gpui-style-audit` 100/100、`gpui-gate --gate` 14 项、`gpui-scorecard --gate`、`ui-entry-parity`、`cross-shell-geometry`、`parity-report` 14/14 全绿。

## 阶段一 · 功能对齐（Tauri 基准收口）| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| F1 | 回收站保留期与彻底删除语义对齐 Tauri：`logic::trash_expires_label` 纯函数（永久→`删除于 YYYY-MM-DD`；有档位→`N 天后自动清除` / `即将自动清除`）；行尾接入；单条/批量/清空确认文案改为「5 秒内可撤销」，移除与延迟提交实现矛盾的「无法恢复」 | 纯函数 + 行尾 + 确认文案三处同口径；与 `arm_purge_undo` 延迟提交一致 | `pure_logic` 新增用例覆盖四档；check/clippy/fmt 0；`gpui-style-audit` 绿 | 40min |
| F2 | 统计页连续完成卡补齐 Tauri「今天已完成 ✅ / 今天还没完成任何任务」状态（`logic::streak_today_hint` 纯函数 + 单测；vitals 卡说明行接入） | 文案与 Tauri `stats-page.tsx` 一致；`done_today` 口径来自 core `StreakData` | `pure_logic` 新增用例；check/clippy/fmt 0；统计页布局无回归 | 30min |
| F3 | Tauri↔GPUI 功能面逐项复核（设置 13 类/14 分区、快捷键三组、详情八区块、日历五档、看板五档分组、批量动作、回收站、计划/回顾/分诊/筛选器/模板/标签/附件/ICS/CSV、同步/备份/更新）并回填本文件审计表 | 审计表逐项给出结论与证据；发现遗漏即在本阶段补齐 | `gpui-parity` / `ui-entry-parity` / `parity-report` 全绿；审计表落盘 | 30min |

## 阶段二 · UI 优化（核心设计语言内）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| U1 | 自定义可点击控件焦点环补齐：新建描述占位/预览、日期选择器日期格、详情提醒时间与持续提醒、重复规则选项、保存筛选器条件行等 15 处 `tab_index(0)` 控件补 `focus_visible`（强调色描边/浅底，统一原语口径） | 键盘 Tab 聚焦时焦点可见，与既有 `focus_visible` 控件观感一致 | check/clippy/fmt 0；`check-geometry` OK；`visual-baseline` 6/6；e2e 21/21 | 40min |
| U2 | 空态对齐 Tauri 文案与引导：Planned（暂无计划任务 + 分组提示）、看板空态、矩阵空态、规划今天无可排任务、时间轴当日/本周无可排时段、统计空态引导语 | 六个空态与 Tauri 的引导语义一致，不改变数据态布局 | check/clippy/fmt 0；`check-geometry` OK；`visual-baseline` 6/6 | 35min |
| U3 | 回收站行信息层次：删除时刻与保留期倒计时分列展示（删除日期 muted + 保留期徽标，即将清除/已过期用 danger 强调），与 Tauri `expiresLabel` 语义一致 | 行高 44 / 列宽几何不变；过期态视觉醒目 | check/clippy/fmt 0；`check-geometry` OK；目检截图 | 30min |

## 阶段三 · 性能优化（本地增量补丁 + 聚合单遍 + 缓存）

| 节点 | 实施内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| P1 | 重复任务完成（单条 `toggle_task` + 批量 `complete_selected`）本地增量补丁：利用 `CompleteTaskResult.next_instance` + 新实例提醒/子任务投影（service 轻量查询），本地更新本行、转移提醒投影、插入下一期；登记 `gpui-scorecard` 源码守卫 | 写后不再整快照 `reload`；20k/100k 完成重复任务从整快照刷新降为本地补丁 | `workflow` 新增本地补丁↔全新快照逐字段对拍；源码守卫通过；check/clippy 0 | 60min |
| P2 | 复制任务 / 项目归档与编辑本地增量补丁：service 返回 `TodoTask`/`TodoProject`，本地插入/移动项目；源码守卫登记 `duplicate_task`、`archive_project` | 成功路径零 `reload`；失败路径仍真值 reload 回滚 | `workflow` 对拍；源码守卫通过；check/clippy 0 | 45min |
| P3 | 统计聚合单遍化 + 结果缓存：core `stats_api::aggregate` 对完成行一次性预计算（本地日/星期/年），消除 5 次重复 chrono 本地换算；GPUI `StatsPage` 以 `(snapshot_rev, year)` 缓存聚合结果，离页不再丢失、切年回退命中缓存 | 100k `statsAggregateMs` 显著下降（scorecard 复采对比）；切页/切年重复读取不重算 | orbit-core 单测全绿；scorecard `--gate` 通过；GPUI check/clippy 0 | 60min |
| P4 | 列表任务拖拽重排本地收敛：`drop_task_row` 成功后本地更新快照 position 并走 `after_local_snapshot_change`（保留 FLIP），不再整快照 `reload`；失败路径 reload | 拖拽落位零整快照 reload；FLIP 动画保持 | `workflow` 对拍/拖拽 position 单测；源码守卫登记；check/clippy 0 | 30min |

## 阶段一 · 落地与审计（2026-12-25）

- **F1 已落地**：`logic::trash_expires_label`（永久 `删除于 YYYY-MM-DD` / `N 天后自动清除` / `即将自动清除`，`Math.ceil` 同口径）接入回收站行尾；单条/批量彻底删除确认改为「5 秒内可撤销」，与 `arm_purge_undo` 延迟提交一致。
- **F2 已落地**：`logic::streak_today_hint`（`今天已完成 ✅` / `今天还没完成任何任务`）接入统计页连续完成卡（vitals 与待办摘要卡两处）。
- **验证**：`pure_logic` **179 passed**（新增 1 例含 F1/F2 五组断言）；check / clippy / fmt 0；`gpui-parity` 138 shared / 23 / 14 白名单全绿；`ui-entry-parity` OK；`parity-report` 14/14。

### F3 Tauri↔GPUI 功能面对面表

| 域 | Tauri 基准 | GPUI 现状 | 结论 |
| --- | --- | --- | --- |
| 跨壳 core 能力 | `gpui-parity.mjs` 扫描命令体 | 共享 138 项；Tauri 独有 23 全部白名单注明由 GPUI 本地投影/快照覆盖；GPUI 独有 14 白名单 | ✅ 对齐 |
| 设置分区 | 13 类（通用/安全/主题/待办/日历/同步与备份/冲突记录/快捷键/任务模板/通知历史/诊断/关于与更新/测试数据） | 14 分区（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/测试数据/关于），`ui-entry-parity` 校验 | ✅ 对齐 |
| 快捷键 | `shortcut-help.ts` 三组 13 条 | `logic::SHORTCUT_GROUPS` 逐条同文（`?` 帮助面板与设置分区同源） | ✅ 对齐 |
| 侧栏/任务列表 | 快捷视图、项目树/归档、标签/筛选器、搜索、视图切换 | 见 `app/sidebar.rs` / `app/todo_page.rs` / `app/chrome.rs` | ✅ 对齐 |
| 任务详情 | 标题/属性/描述/子任务/标签/提醒/关联/评论 8 区块（+活动、附件） | `views/detail.rs` 全 8 区块 + 活动流 + 附件预览/下载 + 重复规则编辑器 | ✅ 对齐（并超出附件/活动） |
| 日历五档 | 月/周/时间轴/年/议程 | `app/calendar_view.rs` 五档 + 农历/节气/节假日/拖拽改期 | ✅ 对齐 |
| 看板分组 | 项目/状态/优先级/标签/截止日期五档 + 跨列拖拽 | `app/kanban_view.rs` + `kanban_group.rs` 五档与跨列改写 | ✅ 对齐 |
| 批量动作 | 完成/状态/优先级/我的一天/收藏/改期/移动项目/删除/退出多选 + 撤销 | `app/cards.rs` 批量条与 `batch_*` 写路径逐项对应 | ✅ 对齐 |
| 回收站 | 恢复/彻底删除/清空/清理过期/多选/保留期四档/5 秒撤销 | 功能齐备；本轮 F1 对齐保留期文案与撤销确认语义 | ✅ 对齐 |
| 计划今天/周回顾/项目回顾/分诊 | 作息/粒度/逾期纳入、三档问题清单、周期回顾、数字键分诊 | `views/plan_day.rs` / `weekly_review.rs` / `review.rs` / `triage.rs` | ✅ 对齐 |
| 筛选器/模板/标签 | 14 键筛选器、模板填充、标签管理 | `views/saved_filter.rs` / `logic::SavedFilterConditions` / `views/create.rs` / `label_manager.rs` | ✅ 对齐 |
| 导入导出 | CSV 预检+导入、明文导出、ICS VTODO | `service.rs` 同 core API 接入，设置页入口齐备 | ✅ 对齐 |
| 同步/备份/更新 | WebDAV/S3/OSS、备份列表/预览/恢复、冲突记录、应用内更新 | `views/settings.rs` 同步/备份/冲突分区 + `updater.rs` + `latest-gpui.json` | ✅ 对齐 |
| 系统集成 | 托盘/单实例/全局热键/自启/通知动作（完成+三档推迟）/主密码 | `tray.rs` / `single_instance.rs` / `hotkey.rs` / `autostart.rs` / `reminder.rs` / `scheduled_toast.rs` | ✅ 对齐 |
| 统计 | 总览/连续/热力图/项目/优先级/星期分布 | `views/stats.rs`（本轮 F2 补齐今日完成状态） | ✅ 对齐 |

> 审计方法：`gpui-parity.mjs` 能力差集 + `ui-entry-parity.mjs` 入口差集 + 逐视图对照 Tauri 组件与 GPUI 实现；逐文件中文文案差集仅用于定位差异点，均人工复核为文案变体或已对齐。本轮未发现除 F1/F2 外的新功能缺口。

### 阶段一补丁 · 审计发现的功能缺口收口（2026-12-25）

逐视图深度审计（Tauri 参考实现 ↔ GPUI 实现）确认无整块功能域缺失，另发现 10 项边界行为差异，已全部收口：

| # | 缺口 | 收口实现 | 验证 |
| --- | --- | --- | --- |
| 1 | 快速添加连按 Enter 重复建任务（P1） | `OrbitApp.quick_add_inflight` 在途锁：Enter/提交入口拦截、成功/失败回调复位（Tauri `submitLock` 同口径） | 读代码路径确认；e2e 快速添加步骤回归 |
| 2 | 多层子任务层级/顺序错误 | `logic::flatten_subtask_tree`（DFS + depth，父缺失/自引用/成环回落顶层）；`detail.rs` 按深度缩进 `depth*14+4` | `pure_logic` 新增用例（含三层/断链/自引用/环/空白父） |
| 3 | 日历行/时间轴块仅鼠标可操作 | 行与块补 `role=Button` / `tab_index` / `aria_label`（带完成态或时段）/ `focus_visible` / Enter·Space 打开详情 | check/clippy 0 |
| 4 | 键盘 Tab 聚焦行时 `x` 无效 | 列表/表格/看板行 `x` 直接切换该行多选，行内 `Esc` 清空多选；表格走 `toggle_selected_public` / `clear_selection_public` | check/clippy 0 |
| 5 | 行无障碍名缺完成态 / 无 live region | 列表/表格/看板/日历行统一 `"{已完成|未完成}任务：{title}"`（Tauri 同文）；GPUI 0.3 的 div 无 `aria_live` API（已在边界登记） | check/clippy 0 |
| 6 | 快速添加解析 chips 不可键盘取消 | 每枚 chip 补 `role=Button` / `tab_index` / `aria_label("取消：…")` / Enter·Space 取消 / 焦点环 | check/clippy 0 |
| 7 | 评论输入框 Esc 直接关详情 | 评论撰写态 `comment_composing`：默认折叠「添加评论」入口，展开态 Esc/取消/提交收起并归还根焦点（`focus_root`），Ctrl+Enter 提交 | check/clippy 0 |
| 8 | 命令面板不识别 Tauri 英文别名 | `Command::keywords()` 补 `new task` / `theme` / `kanban` / `list` / `dark` 等别名并参与过滤 | `pure_logic` 新增用例 |
| 9 | 分诊连按快捷键双写/跳卡 | `TriageDialog.busy` 在途锁：所有写路径串行化，回调复位；在途时键盘除 Esc 外拦截 | check/clippy 0 |
| 10 | 输入长度上限未生效 | `logic::TASK_TITLE_MAX_CHARS=200` / `PROJECT_TITLE_MAX_CHARS=50` / `clamp_chars`；新建标题与项目编辑实时钳回 + 落库防御截断 | `pure_logic` 新增用例 |

> 阶段一补丁验证：`pure_logic` **182 passed**；`workflow` **4 passed**；check / clippy / fmt 0。

### 阶段二落地（UI 优化，2026-12-25）

- **U1 焦点环补齐**：新建描述占位/预览、日期选择器月/年触发钮与月/年格、详情提醒时间/编辑提醒/持续提醒徽标、重复规则结束日/取消/应用/chip、保存筛选器日期触发与清除共 15 处自定义可点击控件补 `focus_visible`（强调色描边或悬停底同源）；全仓 `tab_index(0)` 控件缺焦点环扫描归零。
- **U2 空态对齐 + 时间轴空态**：
  - 列表：计划内空态「暂无计划任务」+「给任务加上截止日期后，会按先前 / 今天 / 明天 / 稍后归到这里」；默认空态「暂无任务」；
  - 看板空态补 Tauri 引导「新建第一条任务后，可按项目、优先级或状态分列查看」；
  - 矩阵空态「暂无任务」+「在顶部「添加任务」栏快速记录，四象限帮你排好先后」；
  - 规划今天无任何可规划任务时整块空态「没有可规划的任务」+ 截止/我的一天/预计时长提示；
  - **时间轴无时段任务时显示 Tauri 空态**（「当天/本周没有可排时段的任务」+ 预计时长与时刻提示），不再绘制 24h 空网格；
  - 统计空态引导改为「创建并完成一些任务后，这里会展示你的完成情况」。
- **U3 回收站保留期标签**：由阶段一 F1 落地 Tauri `expiresLabel` 口径（永久「删除于 YYYY-MM-DD」/ 有档位「N 天后自动清除」/ 到期「即将自动清除」，过期/即将清除用 danger 色），行高 44 几何不变。
- **验证**：check / clippy / fmt 0；`pure_logic` **182 passed**；`workflow` 4 passed；`check-geometry` OK（1280×832 全项）；到屏 e2e 与视觉基线见收口节。

### 阶段三落地（性能优化，2026-12-25）

- **P1 重复任务完成本地增量补丁**：
  - `service::complete_task` 返回 `CompletedTaskLocal`（完成行 + 可选 `NextInstanceLocal`：派生任务、平移后的提醒投影、克隆子任务存在性；均为按 task_id 的个位数/十行级查询）；
  - `Snapshot::apply_completed_local` 一次收敛：完成行替换（`replace_task_local` 按旧/新差量维护计数与逾期边界）、旧实例提醒投影清空、下一期本地插入 + 提醒/子任务标记；
  - `toggle_task`（单条）与 `complete_selected`（批量）成功后不再整快照 reload；失败路径经 `rollback_after_write_error` 回滚真值。
- **P2 复制任务 / 项目归档与编辑本地补丁**：
  - `service::duplicate_task` 返回 `(TodoTask, has_open_subtasks)`，`apply_local_task_duplicated` 本地插入并标记克隆子任务；
  - `service::update_project` / 新增 `service::edit_project` 返回落库后的 `TodoProject`，`Snapshot::update_project_local` 按真值排序规则插回活跃（`sort_order ASC, id ASC`）或归档（`updated_at DESC, id DESC`）列表；
  - `duplicate_task` / `archive_project` / `save_project_edit` 成功路径零 reload。
- **P3 统计聚合单遍化 + 结果缓存**：
  - core `stats_api::aggregate` 新增 `DoneDayInfo` 单遍预计算（日序号/星期/年份一次产出，供 overview/heatmap/streak/weekday/years 五路复用），并用「UTC 日三点偏移一致则整日复用」的本地偏移缓存把每行一次 chrono 本地换算降为每日 3 次（夏令时切换日回落逐行精确换算）；
  - GPUI `StatsPage` 新增 `(snapshot_rev, year)` 聚合缓存（`bounded: 同代次最多 8 个年份，超出清空；代次变化清空`），离页重进与切年回退命中缓存不再扫全表。
  - 100k 档无窗口探针复采（debug，同夹具）：拆分前 `rows=25ms / project+priority SQL=550–1359ms / total 969–1466ms` → 原始句柄四列直读 + Rust 同遍分桶后 `rows=164–191ms / conv=23–29ms / impl=39–49ms / project_meta=0.3ms / total 238–268ms`（**约 4.7× 中位提速**；release 复采见收口节）。
- **P4 列表拖拽重排本地收敛**：
  - `service::update_task_position` 返回落库后的 `TodoTask`（position + updated_at 同步）；`drop_task_row` 成功后 `replace_task_local` + `after_local_snapshot_change` + `prepare_flip`，不整快照 reload；失败路径回滚。
- **门禁收紧**：`perf-metrics/gpui-scorecard.mjs` 源码守卫新增 `toggle_task` / `complete_selected` / `duplicate_task` / `archive_project` / `save_project_edit` / `drop_task_row` 六项（成功后禁止 `reload()`）。
- **验证**：`workflow` 对拍测试扩展 4 步（重复任务完成后逐字段/投影等价、复制任务、项目归档→编辑→恢复、拖拽 position），**4 passed**；`pure_logic` **182 passed**；`orbit-core --lib` 全量见收口节；`gpui-scorecard --gate` / `audit-unbounded --gate` / `gpui-style-audit` 全绿；check / clippy / fmt 0。

## 4. 验证门禁（每阶段与终验）

```bash
cd apps/desktop-gpui
cmd //c "build_gpui.bat check --bins --examples --offline"
cmd //c "build_gpui.bat clippy --lib --offline -- -D warnings"
cmd //c "build_gpui.bat test --offline --test pure_logic"
cmd //c "build_gpui.bat test --offline --test workflow"
node ../../perf-metrics/gpui-parity.mjs
node ../../perf-metrics/gpui-style-audit.mjs
node ../../perf-metrics/gpui-scorecard.mjs --gate
node scripts/parity-report.mjs
```

到屏：debug 构建 `scripts/e2e-smoke.ps1`、`scripts/check-geometry.mjs`、`scripts/visual-baseline.ps1`（视本机 GUI 会话可用性）。

## 5. 提交与合并策略

- 阶段一分支 `gpui/r65-phase1-parity` → 合并 `main`（`--no-ff`）→ 推送。
- 阶段二分支 `gpui/r65-phase2-ui` → 合并 `main` → 推送。
- 阶段三分支 `gpui/r65-phase3-perf` → 合并 `main` → 推送。
- 收口文档与终验读数单独提交并推送。

## 6. 终验与提交链（2026-12-25）

### 提交链（均在 `main`，已推送）

| 阶段 | 功能提交 | 合并提交 |
| --- | --- | --- |
| 计划 | `270dc68a` R65 端到端三阶段实施计划 | — |
| 一 功能对齐 | `bab161af` 回收站/统计语义 + 功能面对照审计 | `504cff9f` |
| 一 补丁 | `78217f6c` 审计十项功能边界缺口收口 | `feb14dc8` |
| 二 UI 优化 | `4782cc99` 空态/时间轴空态/焦点环补齐 | `c6acfa16`（合入远端 `82fdc00d`） |
| 三 性能优化 | `ecab7e41` 本地增量补丁 + 统计聚合单遍化/直读/缓存 | `8cca7a49`（合入远端 `8d0e608d`） |
| 收口 | 本文档 / CHANGELOG / docs 索引 | 收口提交见 `git log` |

### 终验读数

- **依赖基线**：`gpui =0.3.0`、`gpui-kit =1.1.0`（2026-12-25 crates.io 索引最新版本，无更新可用），全链锁版不变。
- **构建**：debug `cargo check --bins --examples` / `build` 0；release `build_gpui.bat build --release --offline` 0；`orbit-gpui.exe` **38,402,048 B**（sha256 前缀 `95dff397ab2c05a2`）。
- **测试**：`pure_logic` **182 passed**；`workflow` **4 passed**（含本地补丁↔整快照对拍 4 步）；`ui_behavior` **6 passed**；`orbit-core --lib` **1000 passed**（`TEMP/TMP` 指到仓库内目录避免宿主权限假红；`stats_api` 9 + `snapshot_fast` 4 全绿）。
- **到屏**：debug 与 release 均 `check-geometry` OK（1280×832 全项）、`e2e-smoke` **21/21 `E2E_SMOKE_OK`**、`visual-baseline` **6/6 `VISUAL_BASELINE_OK maxDistance=6`**（dHash 0/0/0/0/1/0）。
- **静态门禁**：`gpui-style-audit` **100/100**；`gpui-scorecard --gate` OK（源码守卫覆盖全部本地补丁写路径）；`gpui-parity` 138 shared / 23 / 14；`ui-entry-parity` OK；`cross-shell-geometry` OK；`audit-unbounded --gate` 0 命中；`parity-report` **14/14**。
- **性能复采**：100k 统计聚合（同夹具 debug 探针）969–1466ms → **238–268ms**；release scorecard `statsAggregateMs` = **512.7ms**（同轮宿主 `snapshotLoadMs` 724.66ms，R64 记录为 1280–1452ms；`gpui-scorecard --check --datasets 100000 --gate` → `GPUI_SCORECARD_OK datasets=100000`）；原始 sqlite 句柄四列直读 + 项目/优先级同遍分桶。
- **已知边界**：GPUI 0.3 的 div 无 `aria_live` API，行级/多选实时播报仅做到无障碍名带完成态（live region 未实现）；`generic_repo.rs` / `csv_import_api.rs` 在本机 clippy 1.96 下存在 2 处既有 lint（非本批改动文件，未触碰）；NSIS 安装包未重打（版本仍 0.1.5）。
