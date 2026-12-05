# 18f GPUI 复刻功能覆盖缺口审计（2026-12-03）

> 只读审计报告：不修改源码、不跑 cargo。仓库根 `C:\Develop\project\00_AI\orbit`，下文路径均相对该根，绝对路径 = 根 + 相对路径。
> 读入文档：`docs/18a-1-ui-parity-inventory-shell.md`（688 行）、`docs/18a-2-ui-parity-inventory-content.md`（569 行）、`docs/18a-3-ui-parity-inventory-settings.md`（727 行）、`docs/18d-argus-ui-plan.md`、`docs/18-gpui-full-plan.md`、`docs/18e-argus-parity-report.md`。**`docs/18g-mvp-scope.md` 不存在**（`docs/18*` 仅 8 份：18 / 18a-1 / 18a-2 / 18a-3 / 18b / 18c / 18d / 18e）。
> 状态图例：✅ 已实现（可操作、真实数据）；🟡 部分（只读/缺关键能力/几何未达）；⬜ 未实现；🔌 视图已实现但未接线（`src/views/*.rs` 内容比 `app.rs` 内联版完整，但**未参与编译**）。
> 证据行号约定：`app.rs:123` = `apps/desktop-gpui/src/app.rs:123`；`detail.rs:123` = `apps/desktop-gpui/src/views/detail.rs:123`。

---

## ⚠️ 状态复核修正（2026-12-03 晚，以代码为准）

本报告写于 2026-12-03 05:5x（`app.rs` 在 05:21 的 Argus 重写之后、后续批次接线之前）。
**下列「未实现」结论已被后续批次推翻，不要再据此判断现状**：

| 本报告的结论 | 代码现状（证据） |
|---|---|
| 任务右键菜单缺失（P0-6） | 已接：`app.rs` `context_menu` + `PopupMenu`（打开详情/完成/收藏/我的一天/日期/优先级/项目/标签/删除） |
| 列表虚拟化缺失（P0-7） | 已接：`app.rs` `v_virtual_list` |
| 键盘导航缺失（P0-8） | 已接：`app.rs` `keyboard_nav_key`（j/k/↑↓/Enter/Space/x/Delete） |
| 撤销 toast 缺失（P0-9） | 已接：`app.rs` `arm_undo` + `undo_last_delete`（5 秒撤销条） |
| 详情抽屉未接线（P0-2~4） | 已接：`views/detail.rs`（1380+ 行，内联 348 模式），`ensure_task_views` 创建 |
| 新建抽屉未接线（P0-5） | 已接：`open_create`（Ctrl+N + 页签「新建」） |
| 统计热力图/streak 缺失（P0-19） | 已接：`views/stats.rs` 热力图 + streak + 年份切换；本轮另补「年概览 12 迷你月历」 |
| 设置页只有 3 卡（P0-13） | 已接：12 个分区；本轮把 5 个占位卡（日历/快捷键/模板/通知/诊断）全部接通 core |
| 规划今天/周回顾/分诊/保存筛选器/标签管理全缺 | 已接：`views/{plan_day,review,triage,saved_filter,label_manager}.rs`（本轮新增） |
| 命令面板缺失（P0-21） | 已接：`views/command_palette.rs`（22 条命令 + 过滤 + 最近使用，Ctrl+K/Ctrl+P） |
| 项目右键菜单/归档/删除保护缺失（P0-12） | 已接：`archive_project` / `request_delete_project` / `delete_project_confirmed`（有未完成任务时只提示不删） |

**仍然成立的缺口**（2026-12-04 复核后）：

- ~~快捷键帮助面板、AccessKit 语义、焦点链逐项实测~~ → 2026-12-05 关闭：`?` 帮助面板已接；按钮原语统一 `Role::Button` + aria_label；详情 Esc 分层回退；AX 树 59 元素 / 14 条任务行可读
- ~~逐像素几何断言集~~ → 2026-12-05 关闭：`scripts/check-geometry.mjs` 自动断言 48/32/24/184/348/36/30 并退出码 0

**第二批已补齐（2026-12-04 晚）**：
- ✅ 日历五档密度：周 / 时间轴 / 年 / 议程（`app.rs calendar_sub_mode` + `ORBIT_START_CAL_MODE` 验收变量）
- ✅ 日历日期拖拽改期：月/周格圆点拖动 → `logic::reschedule_due`（4 单测；保留原时分/零点归 18:00/同日不写库）
- ✅ 更新下载/验签/安装：`src/updater.rs`（minisign 公钥与 tauri.conf 同值 + trusted comment 版本校验 +
  NSIS `/UPDATE`）
- ✅ 开机自启（`src/autostart.rs`，HKCU Run + `--hidden`）、全局热键（`src/hotkey.rs`）、
  提醒轮询 + 系统通知（`src/reminder.rs`）、60s 调度器（`src/scheduler.rs`：节假日/回收站 TTL/
  日志 TTL/摘要/定时备份/定时云同步 + 随改同步）
- ✅ 重绘空转根因：不是 `Input` prepaint 自触发，而是 `OrbitApp` 整树重绘对 39k 任务全量过滤+排序
  ~770ms；已加 `rows_cache` → ~18ms，弹层打开 CPU ~100% → ~4%

**本轮已补齐（2026-12-04）**：
- ✅ 看板五档分组切换：`src/kanban_group.rs`（移植 React `shared/kanban-group.ts`，8 单测）+ `app.rs kanban_card`
  接入「按项目/状态/优先级/标签/截止日期」轮换，每列 60 张封顶；截图见 `docs/18 §9.2`
- ✅ 关于页更新日志：`core models::changelog` 全量 5 版 + 逐版展开；`Snapshot` 补 `task_primary_label`
  支撑看板标签列
- ✅ 像素级截图：computer-use 可取真实像素（`PrintWindow` 在 DirectComposition 下仍空白，但已绕开）
- ✅ 计数口径修正（全部任务=未完成+已完成、完成率、侧栏六档 overview 真值、10k→50k 装载上限）
- ✅ 新建抽屉 `hover style already set` 崩溃（gpui-component Button 双层 hover）


## 0. 审计基线（三条硬事实，决定后续所有判断）

1. **`src/views/` 是死代码**：`apps/desktop-gpui/src/main.rs:13-23` 的 `mod` 清单没有 `mod views`，`app.rs` 的 `use` 也没有 `crate::views`。`src/views/mod.rs` 仅 5 行 `pub mod`。因此 `detail.rs`(1974 行) / `create.rs`(1234) / `table.rs`(492) / `kanban.rs`(392) / `matrix.rs`(389) 共 4481 行**从未被编译**，其中的漂移与编译错误不会暴露。
2. **views 依赖的宿主 API 不存在**：`app.rs` 全文件只有 2 个 `pub fn`——`pub fn new`(:168)、`pub fn start_boot`(:288)。views 却调用 `app.toggle_task_public`（`table.rs:164`、`kanban.rs:303`、`matrix.rs:293`）、`app.set_favorite_public`（`table.rs:264`）、`app.open_detail`（`table.rs:289`）、`app.request_reload`（`detail.rs:435`），且 `table.rs:68` 注释假设已有 `OrbitApp::sync_views`（`app.rs` 中不存在）。**接线前必须先补这 5 个入口。**
3. **`app.rs` 是 Argus 视觉重写后的内联实现，且已覆盖先前进度**：`docs/18-gpui-full-plan.md:289-291` 的 M2/M3 台账自称已交付「虚拟列表（行 57/段头 33）/ 任务右键菜单 / 详情抽屉 / 底部完成进度线 / 8 个快捷视图」，但当前 `app.rs` 中：`Virtual|uniform_list` 命中 0（全量 `children` 渲染，`list_card:1806`）、`context_menu|on_secondary` 命中 0、无进度线、侧栏只有 6 个快捷视图（`sidebar:1225-1411`）。`app.rs` mtime 2026-12-03 05:21:14 晚于该台账内容，**结论：Argus 重写把上述能力回退了**，台账不可作为现状依据。

## 1. 总表（模块 | 功能点 | React 源文件 | GPUI 状态 | 缺口一句话）

| 模块 | 功能点 | React 源文件 | GPUI 状态 | 缺口一句话 |
| --- | --- | --- | --- | --- |
| 壳 | 窗口 1280×832 / min 900×600 / Mica / 自绘标题栏 | —（Tauri 配置） | ✅ | `main.rs:38-64`，`ORBIT_OPAQUE_WINDOW=1` 可退 Opaque |
| 壳 | 标题栏拖拽/双击最大化/三键 hover | `src-tauri` 窗口装饰 | ✅ | 拖拽 `WindowControlArea::Drag`（`app.rs:1099,1107,1211`）；三键系统命中 + 自绘 hover |
| 壳 | 品牌区 + 居中搜索框 + 动作钮 + 三键 | `todo-shell.tsx` | 🟡 | 品牌/搜索/三键已做（`app.rs:1040-1096`）；动作钮只有主题与侧栏开关，无「列表动作/通知/账户」 |
| 壳 | 5 页签（待办/统计/回收站/设置/关于） | `todo-shell.tsx` + 路由 | ✅ | `Page` 枚举（`app.rs:44-74`）+ `page_bar:1124-1223`；React 的「日历/回顾」是独立路由，此处并入视图钮 |
| 壳 | 页签右侧视图控件（视图/排序/隐藏完成/详情开关） | `toolbar-menus.tsx` | 🟡 | 4 个视图钮而非「视图单钮 + 菜单」，无「手动排序」下拉、无视图角标 |
| 壳 | 状态栏（版本/计数/通知/主题/同步/GPU） | `index.css`/`todo-shell.tsx` | 🟡 | `app.rs:1460-1518`：缺同步状态、主题分组、GPU/渲染信息、通知入口 |
| 壳 | 启动门控（检查→解锁→失败→就绪） | `boot-gate` 相关 | ✅ | `start_boot:288`、`checking_view:3649`、`unlock_view:3676`、`boot_failed_view:3736` |
| 壳 | 事件泵（db-change 失效链） | `db-change` 转发器 | ✅ | `start_event_pump:363` → `reload` |
| 壳 | 系统托盘 / 关闭到托盘 / 单实例 / 自启 / 全局热键 | `src-tauri/src/lib.rs` | ⬜ | `main.rs` 完全没有；计划 M6 |
| 壳 | 窗口状态持久化（尺寸/位置/最大化） | `src-tauri` | ⬜ | `settings.rs` 仅外观/视图偏好 |
| 壳 | 应用菜单 / 快捷键帮助 `?` | `shortcut-help.ts` | ⬜ | 无菜单栏 |
| 侧栏 | 6 快捷视图 + 真实计数 | `project-sidebar.tsx` | 🟡 | `sidebar:1225-1411`；React 8 个（含回收站/统计/回顾），回收站、统计改为页签 |
| 侧栏 | 项目列表（颜色/计数/选中态） | `project-sidebar.tsx` | ✅ | `sidebar:1225-1411` |
| 侧栏 | 未分组虚拟项目 + 计数 | `project-sidebar.tsx` | ✅ | `snapshot.ungrouped_undone`（`app.rs:1330`） |
| 侧栏 | 新建项目内联输入 | `project-sidebar.tsx` | ✅ | `create_project:600` |
| 侧栏 | 折叠/展开 | `sidebar-collapsed.ts` | 🟡 | `sidebar_rail:1413-1458`；仅手动，无窗口宽度自动阈值 |
| 侧栏 | 项目树嵌套（parent_uuid / 防环 / 孤儿回落） | `project-tree.ts` | ⬜ | GPUI 扁平列表，无层级 |
| 侧栏 | 项目拖拽改父（250ms 长按 / 20px 阈值） | `project-sidebar.tsx` | ⬜ | 无拖拽 |
| 侧栏 | 项目右键菜单（编辑颜色/父/归档/删除保护） | `project-sidebar.tsx` | ⬜ | 无任何项目操作，仅「选中」 |
| 侧栏 | 归档区 / 筛选器区 / 标签管理入口 / 模板入口 | `project-sidebar.tsx` | ⬜ | 全缺 |
| 中栏 | 搜索框 + Ctrl+F 聚焦 + 清空 | `todo-shell.tsx` | 🟡 | `app.rs:1040-1070`、`3935`；无 300ms 防抖（React `use-debounced-value.ts`） |
| 中栏 | 搜索命中数 / 关键词 pill | `task-list-view.tsx` | 🟡 | 有关键词 pill，无命中计数 |
| 中栏 | 视图切换（单钮 + 菜单） | `toolbar-menus.tsx` | 🟡 | `page_bar` 4 个视图钮；矩阵无独立入口钮 |
| 中栏 | 排序六档 + 方向 | `toolbar-menus.tsx` | 🟡 | `cycle_sort:802` 循环单钮；无下拉选择、无方向箭头、无手动拖拽排序 |
| 中栏 | 分组按钮 / 组头折叠动画 | `task-list-view.tsx` | 🟡 | 固定四桶（`group_header:1942-1998`），有折叠无动画 |
| 中栏 | 更多菜单（隐藏完成/保存筛选/标签管理/周回顾/分诊/规划今天） | `toolbar-menus.tsx` | 🟡 | 仅「隐藏已完成」钮（`app.rs:814`） |
| 中栏 | 上限条幅 / 窗口化判据 / 无限滚动 / 触底预取 | `task-list-view.tsx` | ⬜ | 全量渲染，无窗口化/分页 |
| 中栏 | 骨架 / 空 / 错误态 | `task-list-view.tsx` | 🟡 | 仅 `empty_state`；无骨架与错误态 |
| 中栏 | 快速添加栏（NLP 输入 + Enter） | `quick-add-bar.tsx` | ✅ | `app.rs:1713-1790` + `submit_quick_add:506` |
| 中栏 | 底部完成进度线 / 今日条 | `today-strip.tsx` | ⬜ | 无 |
| 列表 | 行高/单元格视觉 | `task-list-view.tsx` | ✅ | 36 高（`task_row:2000-2148`），Argus 口径 |
| 列表 | 优先级描边 / 选中左 3px 标记 | `task-list-view.tsx` | 🟡 | 仅选中底色 `accent_soft`，无左描边 |
| 列表 | 行元信息（标签 chips/提醒/进度/时长/描述图标） | `label-chips.tsx`、`reminder-chip.tsx` | ⬜ | 行只有标题/截止/优先级/项目 |
| 列表 | 逾期/今天/计划/无日期四桶组头 | `task-list-view.tsx` | ✅ | `logic::build_list_rows` + `group_header`，逾期红色 |
| 列表 | 完成沉尾 / 隐藏已完成 | `task-list-view.tsx` | ✅ | `toggle_hide_done:814` + `logic::is_visible` |
| 列表 | 虚拟化（overscan 8） | `task-list-view.tsx` | ⬜ | 无 `VirtualList`（grep 命中 0），1200+ 任务全量建 Element |
| 列表 | 键盘 j/k/Enter/Space/x/Esc | `list-keyboard.ts` | ⬜ | 根 `on_key_down:3932-3956` 仅 Ctrl+F/N/R 与 Esc |
| 列表 | 拖拽排序（position 中点） | `position.ts` | ⬜ | 无行拖拽（只有窗口拖动 `WindowControlArea::Drag`） |
| 列表 | 多选 Shift 区间 + 批量工具条 | `batch-actions.ts` | ⬜ | 无多选模型 |
| 列表 | 单击选中 / 双击进详情 | `task-list-view.tsx` | 🟡 | 单击同时选中并开详情（`task_row:2000`） |
| 列表 | 勾选完成 / 星标 / 我的一天 | `task-list-view.tsx` | ✅ | `toggle_task:428`、`set_favorite:456`、`set_my_day:730` |
| 列表 | 任务右键菜单（15 项） | `task-context-menu.tsx` | ⬜ | grep `context_menu|on_secondary` 命中 0 |
| 表格 | TableView（虚拟列表 8 列） | `task-table-view.tsx` | 🔌 | `views/table.rs` 已实现 `VirtualListScrollHandle`(:75)；未接线 |
| 表格 | 列头四列排序 | `task-table-view.tsx` | ⬜ | `views/table.rs` 无排序；`app.rs` 列头只画文字(:1905-1940) |
| 表格 | 列宽拖拽 / 多选 | `task-table-view.tsx` | ⬜ | 无 |
| 表格 | 表格行勾选/星标/进详情 | `task-table-view.tsx` | 🔌 | `table.rs:162/264/289` 调用宿主公开方法（不存在） |
| 看板 | KanbanView（status 三列） | `kanban-view.tsx` | 🔌 | `views/kanban.rs` 392 行，列头计数/空列已做；未接线 |
| 看板 | 五档分组切换（status/priority/project/label/due） | `kanban-group.ts` | ⬜ | `views/kanban.rs:162-170` 固定 status |
| 看板 | 拖拽跨列改值 | `kanban-view.tsx` | ⬜ | 无拖拽 |
| 看板 | 列内虚拟化 | `kanban-view.tsx` | ⬜ | 三列全量渲染 |
| 看板 | app 内联看板（按 due 五桶） | `kanban-view.tsx` | 🟡 | `kanban_card:2152-2288` 与 `views/kanban.rs` 两套语义，需择一 |
| 矩阵 | 2×2（重要 priority>=3 / 紧急 due<=今天 24:00） | `matrix-view.tsx` | ✅ | `matrix_card:2485-2603`，判定正确 |
| 矩阵 | 每格虚拟化 / 平铺空态 | `matrix-view.tsx` | 🟡 | 每格截断 40 行，空态无 |
| 矩阵 | 点击开详情 | `matrix-view.tsx` | ✅ | `matrix_card` 点击 → 详情 |
| 日历 | 月历 6×7 / 格内 3 条 + N / 今天 / 选中 | `calendar-view.tsx` | ✅ | `calendar_card:2290-2483`（Argus 视觉版） |
| 日历 | 左右分栏（月历 + 当日列表） | `calendar-view.tsx` | ✅ | `calendar_day_panel` 右栏当日清单（月/周/时间轴/年/议程五档共用） |
| 日历 | due/start 双口径范围查询 | `calendar-view.tsx` | 🟡 | 仅按 `due_date` 落格；`start_date` 只在详情只读（`app.rs:1016`） |
| 日历 | 四档密度（月/周/时间轴/议程） | `MonthCalendar`、`timeline-panel.tsx` | ✅ | `CalendarSubMode` 月/周/时间轴/年/议程五档 + 密度切换条；截图 `docs/screenshots/gpui/2026-12-04-calendar/` |
| 日历 | 年档 / 年份切换 / 年概览 | `year-overview.tsx` | ✅ | `calendar_year_card` 12 迷你月历 3×4 + 跨年切换 + 点日回月档 |
| 日历 | 日期拖拽改期 | `reschedule-due.ts` | ✅ | `CalendarDrag` + `logic::reschedule_due`（4 单测；保留原时分/零点归 18:00/同日不写库） |
| 日历 | 节假日 / 农历 / 休班调休 | `lunar.ts`、`holiday-meta.ts` | ⬜ | 无（`date_utils.rs` 不含农历） |
| 日历 | 当日弹层 | `calendar-view.tsx` | ⬜ | 无 |
| 详情 | 348 宽面板接入 `todo_page` | `task-detail-drawer.tsx` | 🔌 | `views/detail.rs` 1974 行待接；`app.rs` `details_pane:2607-2891` 只读简版 |
| 详情 | 属性网格 12 项（只读） | `task-detail-drawer.tsx` | 🟡 | 只读 9 项 + 3 个动作；缺进度编辑、完成时间、重复规则编辑 |
| 详情 | 标题行内编辑 | `task-detail-drawer.tsx` | 🔌 | `detail.rs:580-603` |
| 详情 | 描述编辑 | `task-detail-drawer.tsx` | 🔌 | `detail.rs:625-653`；React 有 markdown-lite 预览 |
| 详情 | 优先级/状态/项目/截止/开始/时长编辑 | `task-detail-drawer.tsx` | 🔌 | `detail.rs:499-529`；重复规则只有只读 `repeat_summary:151` |
| 详情 | 子任务树（嵌套/上提/删除） | `subtask-tree.ts` | 🔌 | `detail.rs:678-702` 仅新增+勾选，无树/上提/删除 |
| 详情 | 标签挂卸 / 内联新建 | `label-chips.tsx` | 🔌 | `detail.rs:710-723` 挂卸有，无内联新建 |
| 详情 | 提醒（多条/持续提醒/贪睡） | `reminder-constant-fields.tsx` | ⬜ | `detail.rs:1754-1805` 明确占位 |
| 详情 | 关联任务（300ms 搜索挂卸） | `task-detail-drawer.tsx` | ⬜ | `detail.rs:1792` 只读「N 项」 |
| 详情 | 评论（新增/删除） | `activity-format.ts` | ⬜ | `detail.rs:1805-1824` 空态/只读 |
| 详情 | 附件（上传/下载/预览） | `task-detail-drawer.tsx` | ⬜ | 无 |
| 详情 | 活动流 | `activity-format.ts` | ⬜ | 无 |
| 详情 | 标题动作（完成/我的一天/收藏/复制/删除+5s 撤销） | `task-detail-drawer.tsx` | 🔌 | `detail.rs:731-763` 有复制/删除，无撤销 |
| 详情 | 切换任务保持编辑态 / 关闭草稿提示 | `task-detail-drawer.tsx` | 🟡 | 简版无编辑态可保 |
| 新建 | CreateDrawer 接线 | `task-create-drawer.tsx` | 🔌 | `views/create.rs` 1234 行；当前只有项目内联输入 |
| 新建 | 字段集（标题/描述/项目/优先级/状态/截止/开始/时长/标签） | `task-create-drawer.tsx` | 🔌 | `create.rs:148-157` |
| 新建 | 重复规则 / 提醒 / 子任务草稿 | `task-create-drawer.tsx` | ⬜ | `create.rs` 无三字段 |
| 新建 | 模板默认值 / 脏草稿确认 / 提交顺序 | `template-apply.ts` | 🔌 | `create.rs:259` 有脏确认，无模板 |
| 新建 | Ctrl+N 打开新建 | `todo-shell.tsx` | 🟡 | `app.rs:3939` 的 Ctrl+N 聚焦快加，不是新建抽屉 |
| 快加 | NLP 解析（日期/时刻/时长/重复/!优先级/#项目/@标签） | `parse-quick-input.ts` | ✅ | `quick_add.rs:8-34` 全量移植 + `app.rs:506-597` 接线写库 |
| 快加 | 快加弹层（日期/提醒/优先级/标签/项目/更多） | `quick-add-bar.tsx` | ⬜ | 仅单行输入 |
| 快加 | 金标向量回归 | `parse-quick-input.test.ts` | ✅ | `quick_add.rs` 54 组向量单测 |
| 搜索 | 全局搜索浮层（跨项目/标签/任务） | `todo-shell.tsx` | ⬜ | 只有列表内关键词过滤 |
| 搜索 | 命令面板 Ctrl+K / Ctrl+P | 18 计划:156 | ⬜ | 无 |
| 统计 | 4 metric 卡 | `stats-page.tsx` | ✅ | `stats_page:2895-2941`；缺「未完成/近 7 天/近 30 天」 |
| 统计 | 近 7 天完成柱状图 | `stats-page.tsx` | ✅ | `app.rs:2943-3003` |
| 统计 | 项目进度条 | `stats-page.tsx` | ✅ | `app.rs:3005-3076` |
| 统计 | 优先级分布 | `stats-page.tsx` | 🟡 | `app.rs:3078-3136`；无「星期分布」 |
| 统计 | 热力图（按年/年份切换/4 档色阶/图例） | `heatmap-calendar.tsx` | ⬜ | 无 |
| 统计 | streak（当前/最长/今日） | `stats-page.tsx` | ⬜ | 无 |
| 统计 | 统计范围切换（周/月/年） | `stats-page.tsx` | ⬜ | 固定近 7 天 |
| 统计 | 年概览 12 迷你月历 | `year-overview.tsx` | ⬜ | 无 |
| 回收站 | 列表（44 行/删除时间/恢复/彻底删除） | `trash-page.tsx` | ✅ | `trash_page:3161-3309` |
| 回收站 | 保留期文案 / 清空回收站 | `trash-page.tsx` | ✅ | `app.rs:3225-3273`，清空走 `PurgeAll` |
| 回收站 | 清理过期 / 过期高亮 | `trash-retention.test.ts` | ⬜ | 无清理入口 |
| 回收站 | 两段危险确认 / 行内确认 | `confirm-popover.tsx` | 🟡 | 只有中央确认浮层一种形态 |
| 回收站 | 多选批量恢复/删除 | `batch-actions.ts` | ⬜ | 无 |
| 设置 | 外观（主题/字号/字重） | `theme-section.tsx` | ✅ | `settings_page:3313-3434`；字号写库但提示「下次启动生效」 |
| 设置 | 数据（目录/统计/保留期） | `general-section.tsx` | 🟡 | 全只读，无迁移/备份/清理入口 |
| 设置 | 关于这个壳 | — | ✅ | `app.rs:3499-3520` |
| 设置 | 安全（主密码/改密/加密开关） | `security-section.tsx` | ⬜ | 解锁页有（`unlock_view:3676`），设置页无入口 |
| 设置 | 同步（WebDAV/S3/OSS/加密/冲突） | `sync-section.tsx` | ⬜ | orbit 核心能力在 GPUI 完全缺席 |
| 设置 | 云同步冲突处理 | `sync-conflict-section.tsx` | ⬜ | 无 |
| 设置 | 待办偏好（视图/排序/隐藏完成/容量/默认值） | `todo-section.tsx` | 🟡 | `settings.rs:18-52` 已有字段，无 UI |
| 设置 | 日历偏好（周起始/节假日/农历） | `calendar-section.tsx` | ⬜ | 无 |
| 设置 | 快捷键配置 | `shortcuts-section.tsx` | ⬜ | 无 |
| 设置 | 模板管理 | `templates-section.tsx` | ⬜ | 无 |
| 设置 | 通知历史 | `notification-history-section.tsx` | ⬜ | 无 |
| 设置 | 诊断 | `diagnostics-section.tsx` | ⬜ | 无 |
| 设置 | 更新检查 / 更新日志 | `updater-section.tsx` | ⬜ | 无 |
| 设置 | 测试数据（DEV） | `test-data-section.tsx` | ⬜ | 无 |
| 设置 | 分区导航 / 设置内搜索 | `pages/settings-page.tsx` | ⬜ | 只有 3 张卡纵向排列 |
| 关于 | 关于页（品牌/版本/特性） | `pages/settings-page.tsx` | 🟡 | `about_page:3537-3625`；缺更新日志/检查更新/许可证/链接 |
| 浮层 | 确认浮层（中央对话框） | `Dialog` | ✅ | `confirm_overlay:3772-3860` |
| 浮层 | Toast + 5s 撤销 | `undo-stack.ts`、`undo-toast` | 🟡 | `notice` 只在状态栏显示文案，无撤销动作 |
| 浮层 | 右键菜单原语 | `context-menu.tsx` | ⬜ | 无浮层框架 |
| 浮层 | Sheet/Dialog/Popover/Tooltip 原语 | `components/ui/*` | 🟡 | `ui/widgets.rs` 只有静态控件，无浮层/焦点陷阱 |
| 浮层 | 抽屉浮层承载 | `Sheet` | 🔌 | `views/create.rs`、`views/detail.rs` 内自带实现，未接线 |
| 弹层 | 规划今天 PlanDay | `plan-day-dialog.tsx` | ⬜ | 无 |
| 弹层 | 周回顾 WeeklyReview | `weekly-review-dialog.tsx` | ⬜ | 无 |
| 弹层 | 分诊 Triage | `triage-dialog.tsx` | ⬜ | 无 |
| 弹层 | 保存筛选器 | `saved-filter-dialog.tsx` | ⬜ | 无 |
| 弹层 | 标签管理 | `label-manager.tsx` | ⬜ | 无 |
| 弹层 | 回顾中心 | `review-center.tsx` | ⬜ | 无 |
| 弹层 | 日志查询 | `logbook-view.tsx` | ⬜ | 无 |
| 数据 | 真实数据直连 orbit-core | `lib/tauri.ts` | ✅ | `service.rs`（590 行）pool/snapshot/写库 |
| 数据 | 事件驱动刷新 | `query` 失效链 | ✅ | `start_event_pump:363` |
| 数据 | 视图态持久化 | localStorage 键 | ✅ | `settings.rs:18-52`（JSON 文件，非 localStorage，差异 D2） |
| 数据 | 撤销栈（undoable fields） | `undo-stack.ts` | ⬜ | 无 |
| 数据 | 崩溃/错误恢复 | — | 🟡 | 仅 `boot_failed` 重试 |

## 2. 按优先级分组

### P0（不做就不像 / 不可用）——22 条

| # | 缺口 | 判据 | 证据 |
| --- | --- | --- | --- |
| P0-1 | `views/` 纳入编译 + 补齐宿主入口 | 4481 行独立视图是死代码；接线前置 | `main.rs:13-23` 无 `mod views`；`app.rs` 仅 2 个 `pub fn`；views 调用 5 个不存在的方法 |
| P0-2 | 详情面板接 348（`DetailDrawer` 替换只读简版） | 详情是任务编辑主入口，只读＝不可用 | `details_pane:2607` vs `detail.rs`；18e 也记「详情 348 宽但内容占位」 |
| P0-3 | 详情属性编辑（优先级/状态/项目/截止/开始/时长）+ 重复规则编辑 | A3 全字段编辑 | `detail.rs:499-529` 已有 6 项，重复规则仅只读(`:151`) |
| P0-4 | 详情描述编辑 + 子任务树/上提/删除 + 标签内联新建 | 详情核心内容区 | `detail.rs:625/678/710`；`subtask-tree.ts` |
| P0-5 | 新建任务抽屉接线（Ctrl+N 或页签「新建」） | 当前只能靠快加创建，完整字段无法录入 | `views/create.rs` 1234 行未接线；`app.rs:3939` Ctrl+N 只聚焦快加 |
| P0-6 | 任务右键菜单（完成/收藏/我的一天/复制/删除/日期/优先级/项目/标签/多选） | React 主要操作入口，缺＝操作路径断裂 | `task-context-menu.tsx`；`app.rs` grep 0；18 计划 M3 台账记「已接」与代码不符 |
| P0-7 | 列表虚拟化（`VirtualList`，overscan 8） | 真实 dev 库 1200 任务全量渲染，滚动卡顿 | `list_card:1806` `children(rows)`；grep `Virtual`=0 |
| P0-8 | 列表键盘导航 j/k/Enter/Space/x/Esc + 多选 Shift 区间 | 桌面效率核心 | `list-keyboard.ts`、`batch-actions.ts`；`on_key_down:3932` |
| P0-9 | 撤销 Toast（删除/批量删除 5s 撤销） | 现在删除无救回（`undo-stack.ts`） | `notice` 无 action；`undo-delete.ts` |
| P0-10 | TableView 接线（虚拟列表 + 8 列 + 勾选/星标/进详情） | 已交付视图不接＝白做 | `views/table.rs`；`ViewMode::Table` 目前走内联 `table_card:1872` |
| P0-11 | KanbanView 接线 + 五档分组切换 | 内联版只有 due 五桶，React 分组可切 | `kanban_card:2152` vs `views/kanban.rs:162` |
| P0-12 | 侧栏项目树 / 项目右键编辑 / 归档区 | 项目只能扁平选中，无法管理 | `project-sidebar.tsx` vs `sidebar:1225` |
| P0-13 | 设置页分区骨架（安全/同步/待办/日历/快捷键/模板/通知/诊断/更新） | 3 卡 vs React 30 section | `settings_page:3313-3535`；18a-3 §2 |
| P0-14 | 安全设置（主密码/改密/加密开关） | 解锁页有锁，却无改密/关闭加密入口 | `security-section.tsx`；`unlock_view:3676` |
| P0-15 | 同步设置链路（WebDAV/S3/OSS/加密/冲突） | orbit 核心功能在 GPUI 完全缺席 | 18a-3 §2.6；`settings_page` 无同步 |
| P0-16 | 关于页更新日志 + 检查更新 | 版本升级链路断裂（`data.rs ALL_VERSIONS` 已有） | `about_page:3537`；`updater-section.tsx` |
| P0-17 | 回收站清理过期 + 两段危险确认 + 多选批量 | 保留期只是文案，无清理动作 | `trash_page:3225`；`confirm-popover.tsx` |
| P0-18 | 日历当日列表/左右分栏 + 四档密度（月/周/时间轴/议程） | ✅ 已补齐（2026-12-04 第二批）：五档密度 + 右栏当日清单 + 拖拽改期 | `calendar_card` / `calendar_day_panel` |
| P0-19 | 统计热力图 + streak + 范围切换 | 统计页「像不像 React」的判据（18e 记未做） | `heatmap-calendar.tsx`；`stats_page:2895` |
| P0-20 | 状态栏补同步/主题/GPU；标题栏动作钮 tooltip | 壳层完成度最后一段（18e 差异 #3/#5） | `status_bar:1460`；`toolbar:1030` |
| P0-21 | 搜索 300ms 防抖 + 全局搜索浮层 + 命令面板 Ctrl+K | 桌面壳导航骨架（18 计划 M2 已列快捷键） | `use-debounced-value.ts`；18 计划:156 |
| P0-22 | 行内确认 + 危险操作两段式确认 | 现在所有确认都是同一中央浮层，归档/删除语义不分（AGENTS.md 口径） | `confirm_overlay:3772`；`confirm-popover.tsx`、`DangerousConfirmDialog` |

### P1（核心体验）——24 条

视图菜单化（排序下拉/视图单钮/分组菜单）、视图角标与上限条幅、无限滚动/触底预取、列表行元信息（标签 chips/提醒/进度/描述图标）、拖拽排序（行 position 中点）、看板拖拽跨列、看板列内虚拟化、矩阵每格虚拟化、~~日历拖拽改期~~（✅ 2026-12-04）、due/start 双口径落格、节假日/农历/休班、~~年档/年概览~~（✅ 2026-12-04）、规划今天 PlanDay、周回顾 WeeklyReview、分诊 Triage、保存筛选器、标签管理、回顾中心、日志查询、今日条、模板管理、通知历史、诊断、快捷键配置。

### P2（长尾）——12 条

命令面板高级动作、附件上传/下载/预览、云端孤儿附件清理页、测试数据（DEV）、更新通道切换（稳定/预发布）、多语言（i18n.rs 仅 2 函数）、拖拽/动画手感打磨（167/250ms 曲线）、自绘滚动条（差异 D3）、窗口状态持久化、系统托盘/单实例/自启/全局热键（M6）、Markdown 描述预览（markdown-lite）、a11y/焦点顺序。

## 3. 「app.rs 内联实现 vs views/ 独立实现」重复模块处置

| 模块 | app.rs 内联 | views 独立 | 建议 |
| --- | --- | --- | --- |
| 详情面板 | `details_pane:2607-2891`（只读 284 行） | `views/detail.rs`（1974 行，可编辑） | **保留 views**，接线 `DetailDrawer`；内联版降级为「加载中/错误」占位或直接删除。编辑态与宿主写库回调按下方接口补 |
| 表格 | `table_card:1872-1903` + `task_row`（无虚拟化） | `views/table.rs`（VirtualList，8 列） | **保留 views**，`ViewMode::Table` 分支改挂 `TableView`；内联 `table_card`/`column_header` 删除 |
| 看板 | `kanban_card:2152-2288`（按 due 五桶） | `views/kanban.rs`（按 status 三列） | **保留 views 并补分组五档**（due 桶作为其中一档）；内联版删除。注意两者语义不同，不能简单替换：React 分组是「status/priority/project/label/due」可切换，`views/kanban.rs:162-170` 写死 status |
| 矩阵 | `matrix_card:2485-2603`（判定正确、Argus 视觉） | `views/matrix.rs`（389 行，同判定） | **保留内联**，`views/matrix.rs` 暂不接（避免两套判定漂移）；若后续要虚拟化再迁移 |
| 日历 | `calendar_card:2290-2483`（月档） | 无 | 保留内联，扩档位时新建 `views/calendar.rs` |
| 新建 | 无（仅项目内联输入） | `views/create.rs`（1234 行） | **直接接 views**，无重复 |
| 列表行 | `task_row:2000-2148` | `views/table.rs` 自带行渲染 | 可共享：把「勾选/标题/截止/优先级/项目/星标」抽 `src/ui/task_row.rs`，两处引用；否则 table 接线后行观感会与列表分叉 |

**接线统一接口（在 `app.rs` 增补，均为 `pub`）**：

- `pub fn reload_request(&mut self, cx)` / `request_reload`——views 写库后请求刷新（`detail.rs:435` 依赖）。
- `pub fn open_detail(&mut self, task_id: i64, window, cx)`——表格/看板/矩阵行点击。
- `pub fn toggle_task_public(&mut self, task_id, done, cx)`、`pub fn set_favorite_public(&mut self, task_id, fav, cx)`——`table.rs:164/264`、`kanban.rs:303`、`matrix.rs:293` 依赖，内部复用现有私有 `toggle_task:428` / `set_favorite:456`。
- `pub fn sync_views(&mut self, cx)`——把 `snapshot.tasks/projects/labels` 推给当前挂载的 `TableView::set_data` / `KanbanView::set_data` / `MatrixView::set_data` / `DetailDrawer`（`table.rs:68` 注释假设存在）。
- 挂载方式：`Option<Entity<TableView>>` 等字段，切到对应 `ViewMode` 时 `cx.new(...)` 一次并复用；`views` 用 `WeakEntity<OrbitApp>` 回调，避免 `Context` 借用冲突。

## 4. 下一批建议（每批 ≤6 项）

| 批次 | 内容（≤6） | 新增文件 | 改 app.rs |
| --- | --- | --- | --- |
| B1 基础设施（P0-1） | ①`main.rs` 加 `mod views`；②`app.rs` 补 5 个公开入口 + `sync_views`；③`views/*` 编译修复（detail/kanban 各 1-2 处）；④`cargo check` 只读验证（等并发编译结束后） | 无（改 `main.rs`） | 是（入口 + 字段） |
| B2 详情接线（P0-2~4） | ①`todo_page` 挂 `DetailDrawer`；②`details_pane` 降级/删除；③补重复规则编辑；④标签内联新建；⑤子任务树/上提/删除 | `src/views/detail/*.rs`（拆分可选） | 是 |
| B3 新建 + 菜单 + 撤销（P0-5/6/9） | ①接 `CreateDrawer`（Ctrl+N/页签「新建」）；②任务右键菜单；③行内确认原语；④undo toast（删除/批量） | `src/ui/context_menu.rs`、`src/ui/undo.rs` | 是 |
| B4 视图族 + 虚拟化（P0-7/10/11） | ①`TableView` 接线（含列头排序/列宽）；②`KanbanView` 接线 + 五档分组；③`ui/virtual_list.rs` 统一虚拟列表；④`task_row` 抽公共行 | `src/ui/virtual_list.rs`、`src/ui/task_row.rs` | 是 |
| B5 键盘 + 多选 + 拖拽（P0-8） | ①j/k/Enter/Space/x/Esc；②Shift 区间多选 + 批量条；③行拖拽排序（position 中点）；④看板拖拽跨列 | `src/ui/list_keyboard.rs`、`src/ui/drag.rs` | 是 |
| B6 日历/统计/回收站（P0-17/18/19） | ①日历四档 + 当日列表 + 节假日；②统计热力图 + streak + 范围切换；③回收站清理过期/多选/两段确认 | `src/ui/heatmap.rs`、`src/views/calendar.rs` | 是 |
| B7 搜索 + 设置（P0-13~16/20/21） | ①搜索防抖 + 全局搜索浮层；②命令面板 Ctrl+K；③设置分区骨架（10 区）；④安全/同步/更新检查；⑤状态栏补齐 | `src/ui/command_palette.rs`、`src/pages/settings/*.rs` | 是 |
| B8 系统集成（P2/M6） | ①托盘 + 关闭到托盘；②单实例；③自启；④全局热键；⑤窗口状态持久化 | `src/platform/tray.rs`、`src/platform/single_instance.rs` | 改 `main.rs`（+Cargo 依赖） |

## 5. 风险：并发执行者可能仍在改 `app.rs` 的证据

1. **整目录未纳入版本管理**：`git status --short` 显示 `?? apps/desktop-gpui/`（整目录 untracked，HEAD 329e5de）。目录内任何文件的并发改写都没有 git 冲突探测与回滚点；本报告与后续批次改动会直接覆盖对方 WIP。
2. **mtime 聚集在同一分钟**：`app.rs` 2026-12-03 05:21:14、`views/create.rs` 05:21:51、`ui/shell.rs` 05:21:57、`main.rs` 05:18:07。05:18–05:21 有一次跨文件批量编辑（即 Argus 重写那一轮）。审计开始时刻 05:51，`app.rs` 已「静置」约 30 分钟，但仍在 1 小时内，不能视为收工。
3. **审计期间有编译在跑**：05:59:55 `.tmp/build.log` 与 `.tmp/cargo/` 新建；`cargo`（pid 45740，05:59:57 启动）+ 16 个 `rustc` 子进程（06:00:04–06:01:13）在跑。任务本身就提示「当前有并发编译」，因此任何 `cargo` 动作必须等这批结束，且编译产物可能对应旧源码。
4. **有常驻实例在验收**：`orbit-gpui` 进程 pid 45584 自 05:27:59 常驻（截图/点击脚本 `scripts/gpui_*.ps1`、`scripts/gpui_shot.sh` 等未跟踪文件佐证），说明并行会话正在同一二进制上目检——改 `app.rs` 会与其交互验证撞车。
5. **18 计划台账与代码不一致**：`docs/18-gpui-full-plan.md:289-291` 记 M2「虚拟任务列表」、M3「右键菜单/详情抽屉已交付」均不存在于当前 `app.rs`。这不是笔误，而是「先交付→被视觉重写覆盖」的证据；**任何「已完成」判断都不能只看台账，必须看代码**。
6. **文档也在被并发改**：`git status` 有 `M docs/README.md`（+6 行 18/18a/18b/18c 索引，未提交）。若并发者同时创建 `docs/18f-*.md`，会与本报告撞名；提交前先 `ls docs/18f*` 并 grep README 索引。
7. **建议（不属本报告动作范围）**：由 lead 决定是否先把 `apps/desktop-gpui/` `git add` 纳入版本管理（当前 untracked 是最大风险）；任何批次开工前重新读 `app.rs` 并核对 mtime，避免基于旧快照施工。另：本次审计未运行任何 cargo，`cargo check` 结论需等并发编译结束后由下一批执行者验证。
