# 18a-2 桌面 UI 复刻内容清单（features/todo `desktop/` + `shared/` 逐视图台账）

> 上游：`docs/18a-1-ui-parity-inventory-overview.md`（总体路线）。本篇只做「内容清点」：把 Tauri + React 19 桌面待办域每个视图的行为、数据、几何、边界态逐行落成可施工清单，**不写代码、不改业务**。
> 目标：GPUI 复刻按本表逐行对照，视觉/功能 1:1；任何「顺手优化」都必须先在本表登记为差异候选（见 §21）。
>
> **路径简写（全文一致）**
> `desktop/` = `apps/desktop-tauri/src/features/todo/desktop/`；`shared/` = `apps/desktop-tauri/src/features/todo/shared/`；`biz/` = `apps/desktop-tauri/src/components/business/`；`ui/` = `apps/desktop-tauri/src/components/ui/`；`hooks/` = `apps/desktop-tauri/src/hooks/`；`lib/` = `apps/desktop-tauri/src/lib/`。
> 行号 = 当前 HEAD 实测（`grep -n` / `sed -n`），表格每行都给 `文件:行号`；跨段引用写作 `:起-止`。
>
> **覆盖统计**：`desktop/` 27 个源文件（另 1 个测试 `task-table-view.test.ts:1-36`）逐文件通读；`shared/` 104 个 ts/tsx（58 个非测试共 6713 行 + 46 个 `*.test.*`）全量导出清点、重点实现逐段读；`biz/` 7 个、`ui/` 32 个原语按调用面抽查。GPUI 侧当前仅 `apps/desktop-gpui/`（Cargo.toml + `src/main.rs`，无 view 模块），故「GPUI 落点」列是**建议模块名**，不是既有代码。

---

## §0 复刻前必须钉住的 8 条横切口径

| 口径 | 证据 | 内容 | GPUI 落点 |
| --- | --- | --- | --- |
| 选中态是壳层状态，不是路由参数 | `desktop/todo-shell.tsx:56`、`desktop/todo-shell.tsx:145` | 四选一互斥：`quickView` / `projectId` / `ungrouped` / `savedFilterId`；切面板不清高亮；trash/stats/review 激活时由侧栏内部清高亮（`desktop/project-sidebar.tsx:212`） | `shell::TodoShellState` |
| 详情抽屉由 store 驱动 | `features/todo/store.ts:11-17` | `selectedTaskId` + `setSelectedTaskId`；命令面板点任务写 id 并导航 `/todo`（store 头注释 :4） | `state::SelectedTask` |
| 查询键前缀是跨端契约 | `desktop/todo-shell.tsx:155`、`desktop/task-panel.tsx:245` | `["todo_tasks", …]` / `["todo-project","list"]` / `["todo-task-detail",id]` / `["todo-label","list"]` / `["saved-filters","list"]` / `["templates","list"]` / `["holidays",…]`；同域必须复用既有前缀（AGENTS.md 架构边界） | `data::QueryKeys` |
| 视图偏好落 localStorage | `shared/constants.ts:114-126`、`desktop/task-panel.tsx:95-97`、`desktop/task-list-view.tsx:162,170`、`shared/sidebar-collapsed.ts:23` | `todo_view_mode` / `todo_sort_key` / `todo_sort_dir` / `todo_hide_done`(默认开，`task-panel.tsx:101`) / `todo_section_collapsed` / `todo_planned_collapsed` / `todo_ungrouped_after` / `todo_capacity_budget_minutes`（`desktop/today-strip.tsx:29`）/ `orbit.sidebar.manualCollapsed` / `todo_calendar_date_field` / 描述预览两键（`shared/desc-preview-pref.ts:10-13`） | `state::Prefs` + 单一 `localStorage` 封装 |
| 撤销体系三件套 | `shared/undo-stack.ts:22-31`、`hooks/use-undo-stack.tsx:44`、`hooks/use-undoable-delete.tsx:1-10`、`shared/undo-delete.ts:22` | 单栈只撤不复、容量 30（`undo-stack.ts:31`）；Ctrl+Z 全局监听，焦点在输入控件时让位原生撤销（`use-undo-stack.tsx:96-108`）；删除走「延迟提交」5s（`undo-delete.ts:22-24`），窗口内退出=未删除 | `state::UndoStack`（VecDeque 上限 30） |
| 双强调色 | `shared/constants.ts:17`、`shared/constants.ts:20` | 待办模块色 `TODO_ACCENT=#3B82F6`（checkbox/选中/图表）vs 全局主题色 `#4E8CFF`（OrbitFab/Spinner，shadcn `primary`）；优先级六档 `PRIORITY_COLOR` 不可与状态色混用 | `theme::TodoAccent` / `theme::Primary` |
| 列表虚拟化只准 `top` 定位 | `desktop/task-list-view.tsx:1-22`（头注释） | transform 会成为 fixed 后代 containing block；行/组高度恒定（57/33），不 measureElement | `views::list` 手动虚拟窗 |
| 业务逻辑不进壳层 | AGENTS.md「必须在 orbit-core」 | 重复规则推进、提醒到期、回收站 TTL、统计聚合、拖拽落位后的 `position` 计算可留 UI（纯几何），但 `todoTaskUpdate` 之外的派生行（重复实例、rollover 批量）一律由 Rust 返回 | `core 桥 + 纯函数移植`（见 §20） |

---

## §1 壳层与导航（`desktop/todo-shell.tsx`，528 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 三栏骨架 | `desktop/todo-shell.tsx:1-18`、`:118`、`:454-525` | `/todo` → `TodoShell`：`flex h-full overflow-hidden`；左 `ProjectSidebar`，中间 `div role=region aria-label="任务面板" flex min-w-0 flex-1 flex-col overflow-hidden` + `<Outlet/>`，右侧抽屉/弹层；子路由 `index→TaskPanel`、`trash→TrashPanel`、`stats/review` 同级面板 | `views/shell.rs` | 必复刻 |
| 选中态四选一 | `desktop/todo-shell.tsx:56`、`:145-160` | `TodoShellContextValue` 暴露 `quickView/projectId/ungrouped/savedFilterId` 与 `onSelect*`；选中项目时 `activeProjectId` + `activeProjectIds`（含后代） | `state::SidebarSelection` | 必复刻 |
| 谓词映射（选中 → 查询） | `desktop/todo-shell.tsx:155-230` | `project_ids` / undone→`{done:false}` / done→`{done:true}` / favorite→`{favorite_only:true}` / my_day→`{my_day_today: todayZero}` / planned→`{done:false, has_due:true}` / 默认 `{}` | `data::TaskPredicate` | 必复刻 |
| 全量任务查询 | `desktop/todo-shell.tsx:155` | `["todo_tasks","",taskPredicate]`、`page_size=10000`、`gcTime=10s`、**无** placeholderData；`needsFullTasks`（导航路径或中栏要求）才启用 | `data::tasks::full` | 必复刻 |
| 计数聚合七路 | `desktop/todo-shell.tsx`（overview/`sidebar-counts`） | `["todo_tasks","overview"]` 与 `["todo_tasks","sidebar-counts",todayZero]`：undone / done / today(due≤今日末) / planned(has_due) / week(≤周末) / favorite / my_day；七路 `todoTaskOverview` 并发，`buildQuickViewCounts`（`shared/sidebar-counts.ts:25`）归一 | `data::counts` | 必复刻 |
| 侧栏数据三查 | `desktop/todo-shell.tsx:155-230` | `["todo-project","list"]` page_size 1000、`["saved-filters","list"]`、`["templates","list"]`、`["todo-label","list"]`；模板/筛选器/标签供快加栏与侧栏菜单 | `data::sidebar` | 必复刻 |
| 筛选器新建/编辑 | `desktop/todo-shell.tsx`（`savedFilterCreate/Update` 分支） | 保存成功关弹层并失效 `["saved-filters"]`；失败保留弹层 + toast；`createSavedFilterWith` 供「保存为筛选器」带入当前条件 | `views/sidebar/filter_dialog.rs` | 必复刻 |
| 抽屉挂载点 | `desktop/todo-shell.tsx:454-525` | `TaskDetailDrawer` / `TaskCreateDrawer` / `SavedFilterDialog` / `LabelManager` 常驻壳层（不随面板卸载）；`UndoableDeleteProvider` 包住整棵树（任务行虚拟滚动会卸载，撤销状态必须活得更久，见 `hooks/use-undoable-delete.tsx:4-8`） | `shell::Overlays` | 必复刻 |
| 面板内导航 | `desktop/todo-shell.tsx`（`selectInPanel`） | 停在 trash/stats/review 时点侧栏先 `navigate("/todo")` 再选中，避免高亮与内容脱节 | `shell::navigate_in_panel` | 必复刻 |
| 表单打开入口 | `desktop/todo-shell.tsx:122,149-160` | `taskFormIntent` 计数器消费 → `openCreateForm()`；带日期/字段的入口 `openCreateFormOnDate(date, field)`；模板入口 `openCreateFormFromTemplate`；弹层互斥（详建与详情不同时开） | `state::FormIntent` | 必复刻 |
| 撤销栈 Provider | `hooks/use-undo-stack.tsx:44-117` | `UndoStackProvider`：`push/undo/last/canUndo`；`isUndoShortcut`（`shared/undo-stack.ts:58`）判定 Ctrl/Cmd+Z 且非 Shift；成功后 `invalidateQueries()` 全量收敛 + `undoToastText`（`:68`）；`setUndoPusher` 暴露给非 React 模块（`shared/undo-bridge.ts:14-18`） | `state::UndoStack` | 必复刻 |

**边界态（壳层）**：`tasksError` 仅在无缓存数据时展示（`todo-shell.tsx` tasksError 分支）；项目/模板查询失败不阻塞主列表；`needsFullTasks` 为假时列表走窗口分页，侧栏计数仍独立。

---

## §2 中栏工具栏与数据装配（`desktop/task-panel.tsx`，1015 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 工具栏骨架 | `desktop/task-panel.tsx:1-7`（头注释）、`:128` | 根 `flex min-h-0 flex-1 flex-col overflow-hidden`；工具栏 `relative flex items-center justify-between gap-3 border-b px-4 py-3`；标题 `h1 text-lg font-semibold` + 计数 `text-sm text-muted-foreground` | `views/panel.rs` | 必复刻 |
| 搜索框 | `desktop/task-panel.tsx:175` | `Input h-8 w-40 pl-8` + `Search size-4` 绝对定位 left-2.5；输入 300ms 防抖进 `debouncedKeyword`（`shared/use-debounced-value.ts:10`），分页模式走服务端 keyword 通道，`queryKey=["todo_tasks",debouncedKeyword,taskPredicate]`、`gcTime=10s`、`placeholderData=(prev)=>prev` | `widgets::SearchInput` | 必复刻 |
| 视图切换（单钮） | `desktop/toolbar-menus.tsx:66`、`:313-360` | `VIEW_TABS` 五档；左键循环 `nextViewMode`（`shared/view-mode.ts:28`），右键弹五档单选；`VIEW_MODE_SHORT_LABEL`（`:19`）用于 tooltip「切换视图 · 列表 → 看板（右键选择）」；结果落 `todo_view_mode`（`task-panel.tsx:87`） | `widgets::ViewSwitch` | 必复刻 |
| 排序/分组菜单 | `desktop/toolbar-menus.tsx:74-90`、`:155-300` | `SORT_LABEL` 六档（manual/due/start/priority/title/created）；分组仅看板可用（project/status/priority/label/due，`shared/kanban-group.ts:36`）；顺序子项跟随 `BASE_SORT_DIR`（`shared/task-filters.ts:38`）；状态筛选 `TaskStatusFilterSet`（`:17`）、优先级筛选 `PriorityFilter`（`toolbar-menus.tsx:96`）；状态由 `task-panel` 持有，本文件纯 UI 转发（头注释 `:1-20`） | `widgets::SortMenu` | 必复刻 |
| 更多菜单 | `desktop/toolbar-menus.tsx:370-413` | 隐藏已完成（开关）/ 保存为筛选器 / 搜索或跳转（Command）/ 标签管理 / 周回顾 / 分诊未分组 / 规划今天；`DropdownMenuContent align=end min-w-48` | `widgets::MoreMenu` | 必复刻 |
| 新增与模板按钮 | `desktop/task-panel.tsx`（工具栏右侧） | `Button size=sm h-8`（`ListTodo size=14`）→ `openCreateForm()`；模板按钮 `variant=outline h-8`（`CopyPlus`）→ 打开模板菜单；快加栏常驻底部（见 §10） | `widgets::ToolbarActions` | 必复刻 |
| 完成进度线 | `desktop/task-panel.tsx:137`（`doneProgress`） | 工具栏底部 `absolute bottom-0 h-0.5 bg-primary`，宽度=已完成/总数，`transition-[width] duration-300`；tooltip「已完成 d / n」 | `widgets::ProgressHairline` | 可复刻 |
| 上限条幅 | `desktop/task-panel.tsx`（`listTruncated/countCapped`） | `bg-warning/10 text-warning text-xs px-4 py-1.5`：`TASK_LIST_PAGE_SIZE=10000`（`shared/constants.ts:47`）触顶时提示「仅显示前 N 条」并提供收窄筛选指引 | `widgets::Banner` | 必复刻 |
| 窗口化判据 | `desktop/task-panel.tsx:300` 附近 | `pagedMode = (list|table) && 非 logbook && sortKey!=="title"`；看板/矩阵/日历各自窗口；`sortKey==="title"` 回退万行全量（标题排序无法窗口化）；`listTotalQuery` `["todo_tasks","list-total",filter]` | `data::windowing` | 必复刻 |
| 分页查询（无限滚） | `desktop/task-panel.tsx:175-320` | `useInfiniteQuery(["todo_tasks","page",pageFilter])` + `todoTaskPage(…, TASK_PAGE_WINDOW=500)`（`shared/constants.ts:57`）；`buildPagedFilter`（`shared/task-filters.ts:396`）把列表条件下推 ListFilter（title 档退 manual、`excludeOverdueBefore` 等）；`pageFilter` 不就地改 width，配额由服务端 `page_size` 控制 | `data::tasks::paged` | 必复刻 |
| 逾期置顶段查询 | `desktop/task-panel.tsx`（`overdueQuery`） | `["todo_tasks","overdue",overdueFilter,nowTick]`，`OVERDUE_PAGE_LIMIT=200`（`shared/constants.ts:68`），`due_to = min(今日末, 视图上界)`；`nowTick` 每 60s 递增触发重算「已逾期」 | `data::tasks::overdue` | 必复刻 |
| 看板查询 | `desktop/task-panel.tsx:83` | `["todo_tasks","board",groupBy,filter,dayStart,dayEnd]` + `todoTaskBoard(…, BOARD_PAGE_LIMIT=60, dayStart, dayEnd)`；`dayStart/dayEnd` 供 due 分桶列做代表时间 | `data::tasks::board` | 必复刻 |
| 日志查询 | `desktop/task-panel.tsx:256` 附近 | `isLogbook = quickView==="done" && 列表档`；`["todo_tasks","logbook",filter,{done:true,sort:"done_at",dir:"desc"}]` | `data::tasks::logbook` | 必复刻 |
| 合并可见任务 | `desktop/task-panel.tsx`（`visibleTasks`） | board→boardTasks；logbook→logbookTasks；窗口模式：manual 档直接 `pagedTasks`，其余把「逾期 API 结果」置顶并按 id 去重；savedFilter→`applySavedFilter`（`shared/saved-filter.ts:54`）+`filterTasks`+`sortTasks`；默认三连；`sortable = sortKey==="manual" && !isPlanned`，`pinOverdue = !manual` | `data::tasks::merge` | 必复刻（纯函数 §20） |
| 触底预取 | `desktop/task-panel.tsx` + `desktop/task-list-view.tsx:193`（`onLoadMore/hasMore`） | 列表最后可见行 ≥ `rows.length - TASK_PREFETCH_ROWS(20)` 且无在途 `loadMoreLock` 时取下一页；`rows.length` 变化解锁 | `data::tasks::prefetch` | 必复刻 |
| 弹层挂载 | `desktop/task-panel.tsx`（尾部） | `WeeklyReviewDialog` / `TriageDialog` / `PlanDayDialog` / `SavedFilterDialog` 由中栏持开关；`WeeklyReviewDialog` 亦被回顾中心复用 | `views/panel/dialogs.rs` | 必复刻 |

**工具栏视觉细节**：计数 `text-sm text-muted-foreground`；进度线 `h-0.5`；上限条幅/进度线都贴在 `border-b` 之上不占布局高度（absolute）。空/加载/错误态见各视图节。

---

## §3 列表视图（`desktop/task-list-view.tsx`，1345 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 行几何 | `desktop/task-list-view.tsx:193`（props）、`:1040-1300`（TaskRow） | 行 `h-[57px] border-b border-border/30 px-4 gap-3 hover:bg-accent/30`；完成框 `h-5 w-5 rounded-[4px] border-2`（方角，与日历/看板圆形不一致，是刻意差异）；标题 `text-[15px] leading-5 truncate`；元信息 `text-xs`；行尾动作 16px 图标 | `views/list/row.rs` | 必复刻 |
| 未完成描边=优先级色 | `desktop/task-list-view.tsx`（TaskRow checkbox style）、`shared/constants.ts:20` | `!done && priority>0` → `borderColor: PRIORITY_COLOR[priority]`；完成态 `border/bg muted-foreground` + 白勾 `CheckSvg`（`:1333`，`size-3 stroke-3`） | `views/list/row.rs` | 必复刻 |
| 元信息行 | `desktop/task-list-view.tsx`（TaskRow meta） | 逾期整行 `OVERDUE_COLOR_CLASS`（`shared/constants.ts:41`）：`已逾期` 徽标 `rounded bg-destructive/10 px-1 py-0.5 text-[11px]`、`LabelChips`、关联 `Link2 size11`、项目名（`project.hex_color || TODO_ACCENT`）、`ReminderChip`、`Clock size11 + dueText`、`ListChecks + percent`、`Timer + duration` | `views/list/meta.rs` | 必复刻 |
| 日期文案 | `desktop/task-list-view.tsx:135-145` | `dueText`：±15 天内 `formatRelativeTime`（`shared/time.ts:13`），否则 `MM-dd`；与表格 `dateTextOf`（`task-table-view.tsx:160`）同口径 | `shared::time` | 必复刻 |
| 组段：逾期置顶 | `desktop/task-list-view.tsx:162-169`、`:193` | `groupOverdueFirst`（`shared/task-filters.ts:267`）产出 overdue + rest；段头 `h-[33px] bg-destructive/5`，整行是折叠开关（`TriangleAlert size13` + 「已逾期」+ 计数 + 右侧「顺延」下拉：今天/明天） | `views/list/sections.rs` | 必复刻 |
| 组段：计划四桶 | `desktop/task-list-view.tsx:170-193`、`shared/task-filters.ts:283-355` | `groupPlannedByDay` 四桶：先前/今天/明天/稍后；空桶不渲染；段头 `h-[33px] bg-muted/30` + `ChevronRight size-14 rotate-90` + 计数；可折叠（`Set<PlannedBucket>`）；不叠逾期条、不沉尾完成 | `views/list/sections.rs` | 必复刻 |
| 完成沉尾 | `desktop/task-list-view.tsx:1-22` | 默认档 `done` 一律沉到尾部（`filterTasks`+排序后追加），与逾期/计划分组互斥 | `views/list/order.rs` | 必复刻 |
| 虚拟化 | `desktop/task-list-view.tsx:193` 起 | 行 57 / 段头 33，`overscan 8`；绝对 `top` 定位（**禁 transform**，头注释 :1-22）；`getItemKey` 用 `rows[i].key`；行 ref 注册给键盘滚动用 | `views/list/virtual.rs` | 必复刻 |
| 强制滚动/聚焦 | `desktop/task-list-view.tsx`（键盘分支） | `j/k` → `listNavDirection`（`shared/list-keyboard.ts:10`）→ `scrollToIndex` + rAF 最多 5 帧重试 `focus()`；`Enter/Space` → `isListActivationKey`（`:16`）且 `target===currentTarget` 才开详情；`x` 切多选；`Esc` 退多选；行 `role=button tabIndex=0`，focus 时 `aria-live` 播报「第 N 项，共 M 项」 | `views/list/keyboard.rs` | 必复刻 |
| 拖拽排序 | `desktop/task-list-view.tsx:193` 起 | `PointerSensor distance 6`；落容器 `rows-container` 且 `hasMore` 直接 return（跨窗口不猜）；落行 → 插到 target 前，`midpoint(prev.position,target.position)`（`shared/position.ts:4`）；落空白 → `midpoint(last.position)` 尾部；先 `patchQueriesData(["todo_tasks"],{position})` 再 `todoTaskUpdatePosition`，尾 `invalidate ["todo_tasks"]` | `views/list/dnd.rs` | 必复刻 |
| 多选 | `desktop/task-list-view.tsx`（selected/anchorId） | 右键「多选」或 `x` 进入；行首框就地变多选框；Shift 按当前 `tasks` 索引闭区间选择（不并集）；`selected` 随 tasks 收敛；`allDoneSelected` 决定「标记完成/移回待办」文案 | `views/list/selection.rs` | 必复刻 |
| 批量工具条 | `desktop/task-list-view.tsx`（toolbar） | `absolute bottom-4 left-1/2 z-20 flex -translate-x-1/2 items-center gap-0.5 rounded-lg border bg-background px-2 py-1.5 shadow-lg`；计数/分隔；徽标按钮 h-8 w-8 icon size14：完成、状态（正当/进行中）、我的一天、收藏、优先级六档色点、批量改期（今天/明天/下周一/清除）、移动到项目、删除（红色，AlertDialog「删除 N 条任务」）、退出 | `views/list/batch_bar.rs` | 必复刻 |
| 批量写语义 | `shared/batch-actions.ts:25-362` | 先乐观 patch → 逐条失败精确回滚 + warning；`batchUpdateStatus` 完成走 `completeTask`（`:65`）；`batchSetDueDate` 用 `rescheduleDue` 后跳幂等（`:264`）；批量删除单笔 `undoableDelete`（`hideManyFromQueries` + `Promise.all(todoTaskDelete)`） | `core 桥` + `views/list/batch.rs` | 必复刻 |
| 行点击语义 | `desktop/task-list-view.tsx`（TaskRow onClick） | 有选中 → `toggleSelect(id)`；否则 `setSelectedTaskId(id)` 打开抽屉；行尾我的一天/星标 `hover/focus-within` 才显现 | `views/list/row.rs` | 必复刻 |
| 加载骨架 | `desktop/task-list-view.tsx`（loading） | 8 行 `h-[57px] px-4`：勾选框 `h-5 w-5 rounded-full`、标题 `h-4 w-2/5`、副行 `h-3 w-1/5`，均 `animate-pulse` | `views/list/skeleton.rs` | 必复刻 |
| 空态 | `desktop/task-list-view.tsx`（empty） | `EmptyState icon=Inbox`：默认「暂无任务」hint「用底部输入栏快速记录，或点击下方按钮」+ 按钮「新建任务」；计划档改「暂无计划任务」 | `views/list/empty.rs` | 必复刻 |
| 错误态 | `desktop/task-list-view.tsx`（error） | `ErrorState p-4`，文案取 error.message；不落空态 | `views/list/error.rs` | 必复刻 |
| 拖拽浮层 | `desktop/task-list-view.tsx`（DragOverlay） | `flex items-center gap-3 rounded-md border bg-background px-4 py-3 shadow-lg` + 空心圆 `h-5 w-5 border-2` + 标题 `max-w-[320px] truncate text-sm` | `views/list/dnd.rs` | 必复刻 |

**超长文本**：标题单行 `truncate`；元信息行 `min-w-0` + 各自 `truncate`；多选计数 `tabular-nums`。**权限**：无权限模型，破坏性操作全部二次确认 + 撤销窗。

---

## §4 表格视图（`desktop/task-table-view.tsx`，815 行；`desktop/task-table-view.test.ts:1-36`）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 七列定义 | `desktop/task-table-view.tsx:119-134` | `TABLE_COLUMNS`：完成 `0.6fr` / 标题 `minmax(10rem,2.4fr)` / 项目 `1fr` / 标签 `1fr` / 开始 `1fr` / 截止 `1fr` / 时长 `0.8fr`；动作列固定 `3rem`（`ACTIONS_COLUMN_WIDTH`）；网格模板 `gridTemplateOf`（`:144`） | `views/table/columns.rs` | 必复刻 |
| 行高与字号 | `desktop/task-table-view.tsx:1-25`（`ROW_HEIGHT=57`） | 行高 57（与表头同）；完成框 `h-4 w-4 rounded-[4px]`；标题 `text-[15px]`；其余列 `text-xs text-muted-foreground`；星标/我的一天收在动作列 | `views/table/row.rs` | 必复刻 |
| 列头排序 | `desktop/task-table-view.tsx:112`（`COLUMN_SORT_KEY`）、`:136` | 只有四列可点：完成(升序=priority)/标题/开始/截止；标签名 `sortLabelOf`（完成列显示「优先级」）；点击在 asc/desc 间切换并回写 `LS_SORT_KEY/LS_SORT_DIR`（`task-panel.tsx:95-97`）；标题档回退全量万行（`task-panel.tsx` 窗口化判据） | `views/table/header.rs` | 必复刻 |
| 优先级不单列 | `desktop/task-table-view.tsx:1-25`（头注释） | 完成框描边即优先级色；开始列不参与逾期判定（逾期取 due）；`dateTextOf`（`:160`）±15d 相对/`MM-dd` | `views/table/row.rs` | 必复刻 |
| 多选 | `desktop/task-table-view.tsx`（同列表语义） | 行首完成框多选态、Shift 区间、批量条同列表；`manual` 档不可拖（列头排序优先） | `views/table/selection.rs` | 必复刻 |
| 虚拟化 | `desktop/task-table-view.tsx:1-25` | 仅纵向虚拟化（列宽固定），行高 57，`overscan` 同列表 | `views/table/virtual.rs` | 必复刻 |
| 空/加载 | `desktop/task-table-view.tsx` | 空态 `EmptyState`「暂无任务」；加载骨架行同列表 | `views/table/empty.rs` | 必复刻 |

**验收点**：七列在 1280/1440 宽下不出现横向滚动条（`minmax` 下限 2.5rem 保证标签/时长不塌）；时间列右对齐 `tabular-nums`；列头点击区域覆盖整格。

---

## §5 看板视图（`desktop/kanban-view.tsx`，1012 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 五档分组 | `desktop/kanban-view.tsx:1-15`（头注释）、`shared/kanban-group.ts:33-51` | `project/status/priority/label/due`；`KANBAN_GROUP_LABEL`；列由 `kanbanColumns(groupBy,projects,labelsByTask,tasks)`（`:122`）生成，`primaryLabelId`（`:107`）决定一张多标签卡只进标签主列 | `views/kanban/columns.rs` | 必复刻 |
| 视图骨架 | `desktop/kanban-view.tsx:130` | 外层 `relative min-h-0 flex-1 overflow-x-auto`（拖拽中 `overflow-x-hidden`），`flex h-full gap-4 p-4`；列 `w-72 shrink-0 rounded-lg border bg-muted/20` | `views/kanban/mod.rs` | 必复刻 |
| 列头 | `desktop/kanban-view.tsx:597-611` | `flex items-center gap-2 border-b px-3 py-2`：色点 `h-2 w-2` + 标题 `text-sm font-medium` + 计数 `text-xs muted`（用 `groupTotals` 真实总数，不是已加载数）；截断提示 `bg-muted/30 px-3 py-1 text-[11px]`「已显示前 N 条，还有 M 条未加载」+「在列表中查看」按钮（回调 `onOpenColumnInList`） | `views/kanban/header.rs` | 必复刻 |
| 卡片 | `desktop/kanban-view.tsx:800-1012`、`shared/kanban-group.ts:87` | 项目色条 + 标题 + 优先级/日期/标签/提醒；`dueBucketRepresentative` 在 due 档用作列代表时间；卡片同时 `useDraggable`+`useDroppable`（`:7`、`:775-784`，id `task:<id>`） | `views/kanban/card.rs` | 必复刻 |
| 拖拽语义 | `desktop/kanban-view.tsx:130` 起（`handleDragEnd`） | `PointerSensor distance 5`；同列落卡 → 插到目标前（仅 `sortKey==="manual"`，否则 toast「列内顺序由当前排序档决定」）；同列落空白 → 尾部；异列 → 先 `moveAcross` 改归属（project→`{project_id}`、priority→`{priority:n}`、label→解挂旧链再 `todoTaskLabelCreate`、due→`{due_date:representative}`、status→`{status,done:0,done_at:null}`、done 列→`completeTask`），再 `position` 追加/插前；`refetchTasks()` 收敛 | `views/kanban/dnd.rs` | 必复刻 |
| 列内排序 | `desktop/kanban-view.tsx:1-15` | 列内保留父层排序（不按 position 重排）；`position` 仅在 manual 档参与 — 与 AGENTS「看板列内不重排」一致 | `views/kanban/order.rs` | 必复刻 |
| 卡片虚拟化 | `desktop/kanban-view.tsx:611-769` | 列体 `flex min-h-0 flex-1 flex-col overflow-y-auto p-2`；行 `estimate=76 overscan=6 measureElement`，`paddingBottom:4`；空列提示 `h-20`「拖拽任务到此处」 | `views/kanban/virtual.rs` | 必复刻 |
| 加载/空/错误 | `desktop/kanban-view.tsx:130` 起 | 4 列 `w-72` 骨架；空 `EmptyState`「还没有任务」；错误 `ErrorState` | `views/kanban/states.rs` | 必复刻 |
| 多选 | `desktop/kanban-view.tsx:130` 起 | 同列表语义的多选工具条（少「移动到项目」）；选中卡描边强调色 | `views/kanban/selection.rs` | 必复刻 |
| 拖拽浮层 | `desktop/kanban-view.tsx:800`（`KanbanCard overlay`） | 同一卡片组件传 `overlay=true`，阴影加深、不接事件 | `views/kanban/dnd.rs` | 必复刻 |

---

## §6 日历视图（`desktop/calendar-view.tsx`，1635 行；四档：月/周/时间轴/年/议程）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 四档切换 | `desktop/calendar-view.tsx:174-212`、`:600-680` | `subMode: month|week|timeline|year|agenda`；工具栏 `flex shrink-0 items-center justify-between gap-3 px-4 py-2`，`h2 text-lg font-semibold`；档位切换是 `inline-flex overflow-hidden rounded-md border` 分段钮（`h-8 rounded-none aria-pressed:bg-accent`）；议程档多「新建任务」按钮（`h-8 gap-1.5`） | `views/calendar/mod.rs` | 必复刻 |
| 左右分栏 | `desktop/calendar-view.tsx:150-158` | `SPLIT_LAYOUT="flex h-full min-h-0 flex-col gap-3 xl:flex-row"`；窄窗上下堆叠（<xl）；`LEFT_PANE` / `LEFT_CONTENT="mx-auto min-h-0 w-full max-w-3xl flex-1"`；`RIGHT_PANE="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card/40"`；外层统一右/下留白 `pr-4 pb-3 xl:pr-5`（`:516`） | `views/calendar/layout.rs` | 必复刻 |
| 日期口径（due/start） | `desktop/calendar-view.tsx:194-200`、`shared/calendar-date-field.ts:15-54` | `dateField` 由 `parseCalendarDateField(LS_CALENDAR_DATE_FIELD)` 初始化；缺失**不回落**另一字段（`calendarTaskDateMs` 返回 null 即该任务不参与分桶，`:385-400` 注释）；分段切换同时决定标题文案与行尾时刻 | `views/calendar/date_field.rs` | 必复刻 |
| 范围查询 | `desktop/calendar-view.tsx:213-256` | `calendarRange`：年档=整年、其余=当月前后各一月（当前月-1 到 +1 首日）；`queryKey=["todo_tasks","calendar",dateField,from,to,filter]`，`todoTaskPage(...,CALENDAR_RANGE_LIMIT)`；start 口径下清 `due_from/due_to` 换 `start_from/start_to`（注释详述两套区间 AND 的坑）；`staleTime=2min` | `data::tasks::calendar` | 必复刻 |
| 按日聚合 | `desktop/calendar-view.tsx:385-401` | 一次遍历 `calendarTaskDateMs` → `Map<dayKey, tasks[]>`；**组内保留父层 sortTasks 顺序**（再按 position 重排会让工具栏排序档失效）；`dayKey` 本地日 | `data::calendar::by_day` | 必复刻 |
| 右栏任务列表 | `desktop/calendar-view.tsx:769-820`、`:1511-1635` | 右栏头 `flex shrink-0 items-center gap-2 border-b px-3 py-2.5`：`h3 truncate text-sm font-semibold`「YYYY年M月的任务」+ `Badge h-5 px-1.5 text-[11px] tabular-nums`「N 条」+ 右侧「点击日期定位」；列表 `VirtualGroupedList`（`:1243`）：日头 33、任务行 44（`CalendarTaskRow` 恒 `h-11`），分组头可滚动定位到选中日；加载 6 个 `h-12 animate-pulse rounded bg-accent`；空态 CalendarX + 「本月没有带{字段}的任务」 | `views/calendar/agenda.rs` | 必复刻 |
| CalendarTaskRow | `desktop/calendar-view.tsx:1534-1635` | 行 `relative flex h-11 items-center gap-2 border-b border-border/30 px-3 hover:bg-accent/40`；左缘优先级竖条 `absolute inset-y-2 left-0 w-[3px] rounded-full`（六档全显含 P0 浅灰）；标题 `text-[13px] leading-[18px] truncate`（done 划线 muted）；元信息 `text-[11px]`：标签 max2、项目名（项目色）、`ReminderChip`、有描述 `FileText size-3`；行尾 `w-9 text-right text-[11px] tabular` 显示口径时刻；逾期换红标 `rounded bg-destructive/10 px-1.5 py-0.5` + `Calendar size=11` + `MM-dd`（tooltip 完整截止时刻） | `views/calendar/row.rs` | 必复刻 |
| 月格 | `desktop/calendar-view.tsx:715-768`、`biz/month-calendar.tsx:128-201` | `MonthCalendar`：`grid-cols-7 gap-1`；`SIZE_SPECS` 三档（`biz/month-calendar.tsx:128`：lg cell `min-h-20 rounded-xl px-1 py-1.5` / md `min-h-14 rounded-lg` / sm `h-8 rounded-md`），月档用 lg；日格内：日期数字、`HolidayBadge`（`:1167`）、最多 4 个 6px 优先级圆点 + 「+N」、任务圆点行尾「展开」按钮（打开该日 Dialog，`:980-1085`）；周末数字 `CALENDAR_WEEKEND_COLOR #4C7DF0`、非本月底 `CALENDAR_OFF_DAY_BG rgba(76,125,240,.10)`；左键选中（`selected`），右键 `onAddOnDate(formatYmd(date), dateField)` 预填新建 | `views/calendar/month.rs` | 必复刻 |
| 月格拖拽改期 | `desktop/calendar-view.tsx:1085-1166`、`:300-345` | 圆点 `useDraggable` id `dot:<taskId>`（拖拽中本体半透明）；日格 `useDroppable` id `day:<ms>`（`pointerWithin`）；落点后按 `dateField` 调 `rescheduleStartDate` 或 `rescheduleDue`（`shared/calendar-date-field.ts:54` / `shared/reschedule-due.ts:21`），**不偷偷改另一字段**（注释 `:320-330`）；同日落回 null 不动；成功后 toast「已改{截止日期|开始日期}至 YYYY-MM-DD」+「原时刻已保留」；失败 toast；`onDragCancel` 复位（`:1126-1135` 注释：不复位会让源圆点恒半透明） | `views/calendar/dnd.rs` | 必复刻 |
| 周条 | `desktop/calendar-view.tsx:820-946` | 7 列周一起始，同款格子视觉 + 拖拽改期；标题 `周范围` 滚轮切换（`useWheelStepRef`，`shared/wheel-nav.ts:125`） | `views/calendar/week.rs` | 必复刻 |
| 时间轴档 | `desktop/calendar-view.tsx:919-948`、`desktop/timeline-panel.tsx:100-422` | 复用 `TimelinePanel`：`dayCount` 1/3/7 档；拖块/拖边改期，`onReschedule` → `todoTaskUpdate`，见 §8 | `views/calendar/timeline_host.rs` | 必复刻 |
| 年档 | `desktop/calendar-view.tsx:948-1060`、`desktop/year-overview.tsx:39-241` | 左半 `YearOverviewPanel` 12 迷你月历 3×4；右栏按「月」分节（`YearSection`）列出该年任务；滚轮切年 | `views/calendar/year_host.rs` | 必复刻 |
| 议程档 | `desktop/calendar-view.tsx:1060-1085` | 无分栏，整列按日分组的 `VirtualGroupedList`（`scrollToToday`）；空态 `EmptyState Inbox` + 「新建任务」 | `views/calendar/agenda.rs` | 必复刻 |
| 返回今天 | `desktop/calendar-view.tsx:470-500` | `goToday(keepMode)`：回当月、选中今天；时间轴档保留时间轴档位；月/周/年/议程各自滚轮步进（月档 `shiftYearMonth`，`shared/wheel-nav.ts:144`） | `views/calendar/nav.rs` | 必复刻 |
| 节假日 | `desktop/calendar-view.tsx:351-380`、`shared/holiday-meta.ts:17-75` | `["holidays","list"]`（`use-holiday-marks.ts:16`）+ `["holidays","meta"]`（`holidayMeta`，`staleTime=5min`）；标题右侧两个 icon 按钮 `size-8 text-muted-foreground`：回到今天（LocateFixed）、更新节假日（Refresh/Spinner，「更新中」禁用）；tooltip 文案=最近更新+自动/手动+失败后缀（`holidayMetaLines`）；`holidaysUpdate()` 成功后失效 `["holidays"]` | `views/calendar/holiday.rs` | 必复刻 |
| 该日全部任务弹层 | `desktop/calendar-view.tsx:980-1085` | `Dialog max-w-md`，标题 `M月d日 EEEE`（`zhCN`），列表为 `TaskContextMenu` 包裹的 `CalendarTaskRow`（右键菜单可用）；逾期口径与右栏一致（截止 < 今天零点） | `views/calendar/day_dialog.rs` | 必复刻 |
| 边界态 | `desktop/calendar-view.tsx:780-800`、`:980-1000` | 范围查询首屏也算 loading（`isLoading`），避免翻月闪「当天无任务」；错误不显示空态；`rangeEnabled` 为假时用 props.tasks 兜底 | `views/calendar/states.rs` | 必复刻 |

**超长文本**：日格内标题不展示（只用圆点+徽标）；右栏标题单行 `truncate`；「+N」固定；年档月节标题 `text-xs`。**时区**：全部本地日界（AGENTS 日期分桶条款）。

---

## §7 矩阵视图（`desktop/matrix-view.tsx`，418 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 四象限恒定 2×2 | `desktop/matrix-view.tsx:1-12`（头注释）、`:71` | 不做移动端两态；`grid min-h-0 flex-1 grid-cols-2 grid-rows-2 gap-3 p-3`；四卡固定顺序 `QUADRANT_ORDER`（`:56`）：重要且紧急 / 重要不紧急 / 不重要但紧急 / 都不 | `views/matrix/mod.rs` | 必复刻 |
| 分桶口径 | `shared/task-filters.ts:658-717`、`shared/task-filters.ts:666` | `groupEisenhower(tasks,new Date())`：**重要** = `priority>=3`；**紧急** = `due_date <= 今天 24:00`（含逾期）；已完成不入桶；`EISENHOWER_META` 文案 / `QUADRANT_COLOR`（`:675`）= `#F44336/#F59E0B/#3B82F6/#22C55E` | `shared::eisenhower` | 必复刻 |
| 卡片结构 | `desktop/matrix-view.tsx:176-395` | `flex min-h-0 flex-col overflow-hidden rounded-md border bg-card`；顶缘色带 `h-[3px]` 取 QUADRANT_COLOR；header `flex shrink-0 items-center gap-2 px-3 pb-1 pt-2`：罗马徽标 `h-4 w-4 rounded-full text-[9px]` 白字底同色 + `h2 truncate text-sm font-semibold` 同色 + 总数 `ml-auto text-xs tabular-muted`；截断提示 `text-[11px]`；空「暂无任务」`text-xs muted/70` | `views/matrix/card.rs` | 必复刻 |
| 卡内虚拟化 | `desktop/matrix-view.tsx:53` | 每格独立 `useVirtualizer`：`ROW_HEIGHT=50`、`overscan=6`；行 `h-[50px] border-b border-border/30 px-3 gap-2.5`，`role=button` + Enter/Space 开详情 | `views/matrix/virtual.rs` | 必复刻 |
| 交互 | `desktop/matrix-view.tsx:71-176` | 勾选完成（`completeTask`）、点击行开详情、hover 收藏（乐观 `patch` + `todoTaskUpdate`）；**无拖拽、无多选**（与列表/看板不同，复刻时不要顺手加） | `views/matrix/actions.rs` | 必复刻 |
| 加载/空态 | `desktop/matrix-view.tsx:95-120` | 加载：四卡骨架；空：`EmptyState Grid2x2`「暂无任务」hint「底部输入栏快速记录，四象限帮你排好先后」 | `views/matrix/states.rs` | 必复刻 |

---

## §8 时间轴（`desktop/timeline-panel.tsx`，422 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 几何常量 | `desktop/timeline-panel.tsx:41-48` | `HOUR_PX=48`、`GRID_HEIGHT=1152`（24h）、`DEFAULT_SCROLL_HOUR=7`、`RESIZE_HANDLE_PX=6`、`DRAG_THRESHOLD_PX=3` | `views/timeline/mod.rs` | 必复刻 |
| 布局 | `desktop/timeline-panel.tsx:100-200` | 左 `44px` 小时刻度列 + `dayCount` 天列（1/3/7）`gridCols="44px repeat(dayCount,minmax(0,1fr))"`；列头 `py-2`，今日数字 `size-6 rounded-full` 白字底 `TODO_ACCENT`，周几 `text-xs`；`columnWidth=(clientWidth-44)/dayCount`；初始滚到「今天则当前小时-1.5，否则第 7 小时」 | `views/timeline/layout.rs` | 必复刻 |
| 网格 | `desktop/timeline-panel.tsx`（grid） | 24 行小时线，刻度 `text-[10px] tabular` 右对齐；今日列 `bg-accent/40`；当前时间红线 `h-px bg-red-500/70`；外层 `div.overflow-auto`（**不嵌 ScrollArea**，头注释 `:1-17`） | `views/timeline/grid.rs` | 必复刻 |
| 任务块 | `shared/time-block.ts:27-105` | `taskTimeBlock` 产出块；`layoutTimeBlock`+`assignLanes` 分车道；块绝对定位 `inset-x-1`，项目色底 + 左侧色条，标题 `truncate`，底部把手 `h-[6px] cursor-ns-resize`；跨日块只画起点日列 | `views/timeline/block.rs` | 必复刻 |
| 拖拽改期 | `desktop/timeline-panel.tsx:100-200`、`shared/timeslot-drag.ts:85-183` | window 捕获指针，>3px 才算拖拽；竖移改起点 / 横移改日 / 拖底边改时长；15 分钟吸附（`SNAP_MINUTES=15`）；`resolveTimeslotMove`（`:85`）按日历日推进防 DST、时刻吸附、块内夹边界；`resolveTimeslotResize`（`:119`）夹 15min-24h；`timeslotDropPatch`（`:147`）三种落库：有 start→写 start+duration；只有 due→倒推只写 due+duration（不种 start）；无时刻→只写时长；无变化返回 null | `views/timeline/dnd.rs` | 必复刻 |
| 空态 | `desktop/timeline-panel.tsx:200-260` | `CalendarX size-6` in `size-12 rounded-full bg-muted` + 「当天/本周没有可排时段的任务」+ 提示「给任务设预计时长，并填写带时刻的开始或截止时间后在此显示」 | `views/timeline/empty.rs` | 必复刻 |

---

## §9 日志视图与今日条

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 日志入口 | `desktop/logbook-view.tsx:56`、`desktop/task-panel.tsx:256` | 仅「已完成」快捷视图 + 列表档接管（`isLogbook`）；数据走 `["todo_tasks","logbook",filter,{done:true,sort:"done_at",dir:"desc"}]` | `views/logbook/mod.rs` | 必复刻 |
| 按日分组 | `shared/task-filters.ts:631-657` | `groupDoneByDay(tasks,today)`：按 `done_at` 本地日倒序、组内完成时刻倒序；输出打平为 `[日头 + 行]` 虚拟列表 | `views/logbook/group.rs` | 必复刻 |
| 日头 | `desktop/logbook-view.tsx:45-100` | `mt-4 flex items-center gap-2 px-1 py-1.5 first:mt-0`：`CheckCircle2 size-3.5 text-success` + 日期标签 `rounded px-1.5 py-0.5 text-xs font-medium`（今天= `bg-primary` 白字，其余 muted）+「N 条」`text-xs muted/70` + 分隔 `h-px flex-1 bg-border/40` | `views/logbook/header.rs` | 必复刻 |
| 行 | `desktop/logbook-view.tsx:100-193` | 复用 `CalendarTaskRow`（`desktop/calendar-view.tsx:1534`），`dateField="due"`；高度 44、下边框分隔 | `views/logbook/row.rs` | 必复刻 |
| 虚拟化/加载 | `desktop/logbook-view.tsx:56-193` | `useVirtualizer`：日头 33 / 行 56，`overscan=10`，`measureElement`；触底 400px 调 `onLoadMore`；加载 6 个 `h-12 animate-pulse` | `views/logbook/virtual.rs` | 必复刻 |
| 空态 | `desktop/logbook-view.tsx`（empty） | `EmptyState Inbox`「还没有完成记录」 | `views/logbook/empty.rs` | 必复刻 |
| 今日条 | `desktop/today-strip.tsx:43-142` | `TodayStrip`：`doneToday`=done 且 `done_at` 落本地今日；`loadMinutes=todayLoadMinutes`（`shared/capacity.ts:43`）；`status=capacityStatus`（`:61`）；三项全空则**整条不渲染**（返回 null） | `views/today_strip.rs` | 必复刻 |
| 今日条几何 | `desktop/today-strip.tsx:29-142` | `flex flex-wrap items-center gap-x-4 gap-y-1 border-b bg-muted/30 px-4 py-1.5 text-xs`：`CircleCheck size-3.5 text-success` + 「今日已达成 N 项」+ 分隔 `h-3 w-px` + `Timer size-3.5` + `capacityHint`（`shared/capacity.ts:84`，over→`text-destructive` / tight→`text-warning` / 其余 muted）；右侧「每日容量」`NumberInput h-6 w-16 step=15` placeholder 480 +「min」；预算存 `todo_capacity_budget_minutes`（`:29`，非法/非正→null） | `views/today_strip.rs` | 必复刻 |

---

## §10 快速添加栏（`desktop/quick-add-bar.tsx`，640 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 定位与骨架 | `desktop/quick-add-bar.tsx:1-8`（头注释）、`:118` | 常驻中栏底部 `border-t border-border px-4 py-2.5`；输入容器 `flex items-center gap-2 rounded-md border px-2 py-1.5 shadow-sm`；左 `Plus size-3`，`Input h-7 flex-1` 无边框，右四个 `Popover` 触发钮 `h-7 w-7`（Calendar/Clock/Flag/Folder size-4），提交 `Button h-7 px-3`（`CalendarPlus size-3.5`「快速添加」） | `views/quick_add.rs` | 必复刻 |
| NLP 解析 | `shared/parse-quick-input.ts:94` | 输入即 `parseQuickInput(title,{projects,labels,now})`；命中出可取消 chips（`desktop/quick-add-bar.tsx:54` `ParsedChip`：`inline-flex items-center gap-1 rounded-sm bg-primary/10 px-1.5 py-0.5 text-primary` + X `size-2.5`，图标 Calendar/Flag/Folder/Tag/Timer/Repeat size-3）；chips 行 `mb-1.5 flex flex-wrap gap-1.5 px-1 text-xs muted`；支持的 token 见 §20 parseQuickInput 行 | `shared::quick_input` | 必复刻 |
| 提交优先级 | `desktop/quick-add-bar.tsx:1-8`、提交分支 | NLP 显式值 > 手动 Popover > 视图默认（`quickViewCreateDefaults`，`shared/view-create-defaults.ts:42`）；today/planned/week 视图 due 归一到 18:00（`atViewDueHour`，`:23`），NLP 显式时刻跳过；提交瞬间**重算** parse（防输入竞态） | `views/quick_add/submit.rs` | 必复刻 |
| 创建链路 | `desktop/quick-add-bar.tsx`（submit） | `todoTaskCreate{title,priority,due_date,project_id,my_day_date?,is_favorite?,duration_minutes?,repeat_*}` → 标签逐个 `todoTaskLabelCreate`（失败忽略）→ 有提醒则 `todoReminderCreate`（失败 toast「任务已创建，但提醒设置失败」）；`submitLock` ref 防双击；成功后 reset + 输入框保持焦点 | `core 桥` + `views/quick_add/submit.rs` | 必复刻 |
| 四 Popover | `desktop/quick-add-bar.tsx:1-8`、渲染段 | 截止：两段式（`QuickDateMenu`（`biz/quick-date-options.tsx:72`）⇄ `PickerCalendar`+时分）；提醒：内联日历+时间输入，独立实体（先建任务再建提醒）；优先级：`w-40` 六档色点+文案；项目：`w-56` 未分组（虚线框）+ 项目色名；均 `align=end` | `views/quick_add/popovers.rs` | 必复刻 |
| 边界 | `desktop/quick-add-bar.tsx` | 空输入回车不提交；标签查询 `["todo-label","list"]` 仅在有输入时启用；超长标题输入框滚动不换行；错误 toast 为 UI 唯一失败出口（任务已建时只提示提醒失败） | `views/quick_add/states.rs` | 必复刻 |

---

## §11 任务详情抽屉（`desktop/task-detail-drawer.tsx`，2677 行）

抽屉外壳（`desktop/task-detail-drawer.tsx:186-302`）：`Sheet` + `SheetContent flex w-full max-w-xl flex-col gap-0 p-0 sm:max-w-xl`；`SheetTitle` sr-only；数据 `["todo-task-detail", selectedTaskId]` → `todoTaskGetDetail`（五合一：task/subtasks/labels/reminders/relations/comments），`enabled=open`，`gcTime=5min`（注释：列表级 key 才配 10min）。以 `task.id` 作 `Fragment key` 整体重挂，避免 A 的评论/子任务草稿写进已缓存的 B 任务。标题行**固定**在 `shrink-0 px-6 pt-8`，其余区块 `min-h-0 flex-1 overflow-y-auto` + `flex flex-col gap-4 px-6 pb-8 pt-4`，顺序固定：属性网格 → 描述 → 子任务 → 标签 → 提醒 → 关联 → 评论 → 附件 → 活动。加载态 `px-6 py-10 text-sm text-muted-foreground`「加载中…」；错误未单列（详情查询失败时停留在加载文案，靠失败 toast）。

| 区块 | 内容与控件 | 提交命令 | 证据 |
| --- | --- | --- | --- |
| 0 更新通道 | `updateTask(patch)`：按 `UNDOABLE_FIELDS` 只快照本次 patch 涉及的字段（值取详情真值）→ `patchQueriesData(["todo_tasks"],ids,patch)` + `(["todo-task-detail"])` 双缓存乐观 → `await todoTaskUpdate(id,patch)` → `refetchDetail()` → `pushUndo({label:"编辑任务", undo: 重新写 before + 双失效})`；文本类由各 Section 在 blur/Ctrl+Enter 提交（**不是逐键**），因此一次编辑=一条撤销 | `todoTaskUpdate` + `pushUndo` | `desktop/task-detail-drawer.tsx:208-240` |
| 1 标题行 | 完成钮 `h-5 w-5 rounded-[4px] border-2`（描边=优先级色），点击 `completeTask`；标题 `h2 cursor-text truncate text-xl font-semibold leading-8`（done 加删除线 muted），点击变 `Input h-8 text-xl`：Enter/blur 提交、Esc 还原；行尾 ghost `h-8 w-8`：我的一天 `Sunrise size16`（今日实心 `MY_DAY_COLOR`，`{my_day_date: toggleMyDayValue}`）、收藏 `Star size16`（`#FACC15` 实心，`{is_favorite}`）、复制（`todoTaskDuplicate` → toast「已复制为「X」」）、删除（`AlertDialog`「删除待办」+「5 秒内可撤销」，`undoableDelete` commit `todoTaskDelete`） | `todoTaskUpdate` / `completeTask` / `todoTaskDuplicate` / `todoTaskDelete` | `desktop/task-detail-drawer.tsx:304-455` |
| 2 属性网格 | 每行 `InfoRow`（导出 `:457`，icon/label/右对齐 value）：优先级（六档色点+文案）、状态（`STATUS_ITEMS` pending/doing/done）、项目（未分组 Inbox + 项目色下拉）、截止日期、开始日期、预计时长、进度（percent_done 只读）、完成时间（只读）、重复规则 | `{priority}` `{status}` `{project_id}` `{due_date}` `{start_date}` `{duration_minutes}` `repeat_*` | `desktop/task-detail-drawer.tsx:457-640` |
| 2a 截止编辑器 | `DueDateEditor`（导出 `:1094`）：Popover 两段式——快捷菜单 `QuickDateMenu` ⇄ `PickerCalendar`+时分输入；弹层 `w-auto space-y-2 p-3`（注释记录：原内嵌自带 Popover 的 DateTimePicker 被撑到 1159px）；清除走二次确认（首点变红「确认清除？」，3 秒超时复位，避免 Popover 嵌套）；提交 `onChange(ms|null)` | `{due_date}` | `desktop/task-detail-drawer.tsx:1094-1228` |
| 2b 开始编辑器 | `StartDateEditor`（导出 `:642`）：快速选项 + 日历，语义「开始=可排期时间」；无日期时 `due/start` 口径由日历/详情共用 | `{start_date}` | `desktop/task-detail-drawer.tsx:642-748` |
| 2c 重复编辑器 | `RepeatEditor`（导出 `:749`）：`repeat_mode`（不重复/每天/每周/每月/每年/自定义月模式）→ `repeat_after`、`repeat_weekdays`（周位掩码，`shared/repeat.ts:56` 文案）、`repeat_end_type/param`、`repeat_from_done`、`repeat_month_mode/nth_week`；`nextRepeatLabel`/`repeatLabel` 显示「下次 X」 | `repeat_*` 整组 | `desktop/task-detail-drawer.tsx:749-1094` |
| 3 描述 | 空态整块「+ 添加描述」；编辑 `textarea` 自适应高度（`renderMarkdown` 预览走 `shared/markdown-lite.tsx:113`）；`Ctrl/Cmd+Enter` 保存、Esc 取消、blur 兜底保存；底部提示「Ctrl+Enter 保存 · Esc 取消」`text-[11px]`；hover 预览受描述预览两键控制 | `{description}` | `desktop/task-detail-drawer.tsx:1230-1420` |
| 4 子任务 | 标题恒显示 `0/N`（`percent_done` 四舍五入）与进度；行：方框勾选 `todoSubtaskToggleDone`、行内编辑 `todoSubtaskUpdate`、上提为任务 `todoSubtaskPromote`、删除确认（文案带「其下 N 个子任务将一并删除」）`todoSubtaskDelete`、新增 `todoSubtaskCreate`；树用 `buildSubtaskTree`（`shared/subtask-tree.ts:118`）按 `parent_id` 嵌套，缩进 14px | 同左 | `desktop/task-detail-drawer.tsx:1425-1699` |
| 5 标签 | 已有标签勾选挂/卸（`todoTaskLabelCreate` / `todoTaskLabelDelete`），内联新建标签；行 `LabelChips` 同色口径 | 同左 | `desktop/task-detail-drawer.tsx:1699-1813` |
| 6 提醒 | 多条列表（时刻 `formatDateTime`、持续标记），行尾删除确认（「确定要删除 {时刻} 的提醒吗？删除后该时间不再通知。」）`todoReminderDelete`；底部新增行内 `PickerCalendar`+时分 + `Button size=sm`「保存」→ `todoReminderCreate`；「持续提醒」用 `reminder-constant-fields`（默认 5 分钟、1min-24h、预设 1/5/10/15/30/60） | 同左 | `desktop/task-detail-drawer.tsx:1813-2057`、`desktop/reminder-constant-fields.tsx:1-70` |
| 7 关联任务 | 添加候选：300ms 防抖 `globalSearch`，排除自身与已关联；无候选「没有可关联的任务」；行内确认删除；挂/卸 `todoTaskRelationCreate/Delete`；双向往来由 Rust 保证 | 同左 | `desktop/task-detail-drawer.tsx:2057-2216` |
| 8 评论 | 列表（作者+时间+内容，`renderMarkdown`），新增 `todoCommentCreate`，行内确认删除 `todoCommentDelete`（确认文案截 20 字）；空态「暂无评论」 | 同左 | `desktop/task-detail-drawer.tsx:2216-2290` |
| 9 附件 | 上传/下载/预览；删除仅解除与任务关联（`ConfirmPopover`「确定要移除…吗？仅解除与任务的关联。」）——文件实体由 asset API 管 | asset API | `desktop/task-detail-drawer.tsx:2290-2400` |
| 10 活动流 | `ActivitySection`：`todoActivityList` + `describeActivity`（`shared/activity-format.ts:146`）渲染「谁在何时把某字段从 A 改成 B」；按任务 id 隔离 key | `todoActivityList` | `desktop/task-detail-drawer.tsx:2400-2677` |

**边界态**：超长标题 `truncate` 单行（编辑态 Input 横向滚动）；描述 `max-h` 内部滚动；子任务层级过深仍缩进累计（父级折叠可收起，`useTaskOpenSubtaskIds` 持久会话）；提醒/关联/评论删除全部「行内确认」（不弹中央对话框）；抽屉关闭即卸载，草稿不保留（除 store 里的 `selectedTaskId`）。

---

## §12 新建任务抽屉（`desktop/task-create-drawer.tsx`，1113 行）

| 主题 | 内容 | 证据 |
| --- | --- | --- |
| 形态 | 与详情**同构**的 Sheet（`max-w-xl`），差异是：标题区占位「准备做什么？」`autoFocus`；未填字段用**虚线胶囊**「+ 设置」显式提示可填；底部只有「创建」；区块只到「提醒」，关联/评论/附件/历史留创建后进详情补 | `desktop/task-create-drawer.tsx:1-22`、`:240`、`:408` |
| 草稿模式 | 所有字段只写本地 `DraftState`，点「创建」才 `todoTaskCreate`；取消不产生任何行；每次打开重算默认值（跨零点正确），关闭不清空（防关闭动画闪空）；脏判定只认用户实际输入（日期/项目默认不算），有草稿时关闭 → `AlertDialog`「放弃这份草稿？」 | `:250-300`、`:653-679` |
| 默认值 | `EMPTY_DRAFT`：优先级 0、due/start 空、projectId=当前选中项目（`defaultProjectId`）、durationText ""、重复=不重复、提醒=null（**默认不提醒**，注释：曾默认一小时后被反馈打扰）、`my_day`/`favorite` 不预设 | `:132-186` |
| 截止初始值优先级 | 模板 `templateDueDate`（`shared/template-apply.ts:48`）> 日历右键 `presetDueDate` > 视图默认 `quickViewCreateDefaults` > 无 | `:193-210` |
| 开始初始值 | 今日本地零点（`todayStartMs`）——「新增即从今天开始」 | `:210-218`、`:187-191` |
| 时长 | 文本输入 `parseDurationMinutes`（`:219`）支持 `90`/`1h30m`/`1.5h` 等（解析器在 `shared` 里仅有 `time.ts:34 formatDuration` 反向），非法→null | `:219-226`、`:570-580` |
| 子任务 | 草稿标题列表：新增 `todoSubtaskCreate` 在创建后逐条落库；草稿态方框仅形制占位、恒显 `0/N`、不可勾选；`placeholder="添加子任务"` | `:756-834` |
| 标签 | 勾选已有标签 / 内联新建；创建时逐条 `todoTaskLabelCreate` | `:970-1113` |
| 提醒 | 单条草稿 + 持续标记（开关 + 间隔 Select，默认值取设置页默认 `shared/constant-interval.ts:67`）；创建时 `todoReminderCreate`（`is_constant` / `interval_ms`） | `:123-131`、`:837-969` |
| 提交顺序 | `todoTaskCreate`（title/priority/due_date/start_date/project_id/duration_minutes/repeat_*）→ 标签 → 子任务 → 提醒；任一步失败按阶段 toast（任务已建时提示后续字段失败） | `:320-380` |
| 快捷日期/重复/项目 | 复用详情原语 `DueDateEditor` / `StartDateEditor` / `RepeatEditor`（自 `task-detail-drawer.tsx` 导出，`:457/642/749/1094`）；项目下拉同详情（未分组 + 项目色） | 同左 |
| 边界 | 超长标题单行；提交中 `submitting` 禁用创建按钮防双击；`error` 文本行 `text-destructive`；无模板时模板菜单空态「暂无模板」 | `:250-260` |

**复刻注意**：新建**不是**「先落库再编辑」的轻量表单——它是详情形态的严格子集，任何在详情新增的区块都要明确是否加入草稿（当前口径：与 id 无关的字段才进草稿；id 驱动的即改即存不进）。

---

## §13 项目侧栏（`desktop/project-sidebar.tsx`，1254 行）

| 行为 / 组件 | 源码证据 | 交互与数据流 | GPUI 落点 | 状态 |
| --- | --- | --- | --- | --- |
| 折叠判据 | `desktop/project-sidebar.tsx:1-21`、`shared/sidebar-collapsed.ts:17` | 窄窗 `<lg`（1024）自动折叠；手动覆盖存 `orbit.sidebar.manualCollapsed`；`resolveSidebarCollapsed` 合并「窗口断点 + 手动值」 | `views/sidebar/mod.rs` | 必复刻 |
| 展开态骨架 | `desktop/project-sidebar.tsx:121` 起 | `nav w-56 shrink-0 overflow-y-auto border-r bg-card/30`；头「视图」`text-xs uppercase` + 折叠钮 `h-6 w-6`；快捷区 `space-y-1 p-3`，行 `flex w-full items-center gap-2 rounded-md px-3 py-2 text-sm`，active `bg-primary/10 font-medium text-primary`，图标 `size-4`，计数 `ml-auto text-xs tabular-nums muted` | `views/sidebar/expanded.rs` | 必复刻 |
| 折叠态骨架 | `desktop/project-sidebar.tsx:121` 起 | 窄条 `w-12 shrink-0 flex-col items-center gap-1 overflow-y-auto border-r bg-card/30 py-3`；快捷视图钮 `h-8 w-8 rounded-md`（active `bg-primary/10`，图标 size-4，选中才上色）；未分组/项目钮 `h-7 w-7`；tooltip 出全名 | `views/sidebar/collapsed.rs` | 必复刻 |
| 快捷入口 | `shared/constants.ts:100`（`QUICK_VIEWS`）、`shared/sidebar-counts.ts:25` | 6 视图（今天/计划中/近 7 天/我的一天/收藏/已完成）+ 回收站/统计/回顾；计数来自 `["todo_tasks","sidebar-counts",todayZero]` 七路聚合；回顾入口带逾期徽标 `ml-auto rounded-md bg-warning/15 px-1.5 py-0.5 text-xs text-warning` | `views/sidebar/quick_views.rs` | 必复刻 |
| 未分组行 | `desktop/project-sidebar.tsx:92`、`:1071` | `UNGROUPED_ID=-1` 虚拟项目参与排序（不是真项目）：`Inbox size-4` + 「未分组」+ 计数；分诊钮 hover 出现 `FolderInput size-3`；可拖拽排序/改父 | `views/sidebar/ungrouped.rs` | 必复刻 |
| 项目行 | `desktop/project-sidebar.tsx:1128` | `group flex select-none items-center gap-2 rounded-md py-1.5 pr-2 text-sm`；`paddingLeft = 12 + depth*14`；`data-testid=project-row`/`data-uuid`/`data-depth`；`Folder h-4 w-4` 项目色；未完成计数 `ml-auto text-xs tabular muted`；到期回顾琥珀圆点 `size-2`（钮 `size-3.5`）；子项折叠箭头 `size-3.5` 行尾；`onContextMenu` 弹项目菜单 | `views/sidebar/project_row.rs` | 必复刻 |
| 项目树 | `shared/project-tree.ts:123-320` | `buildProjectTree`（`parent_uuid` 嵌套、孤儿回落顶层、`normalizeParentUuid` 防自引用）→ `flattenProjectTree`（折叠过滤）→ `collectDescendantIds`（选中项目含后代谓词）；`parentFolderCandidates` 排除自身子树（防环）；`buildFolderPathLabels` 面包屑 | `shared::project_tree` | 必复刻 |
| 拖拽排序/改父 | `desktop/project-sidebar.tsx:1-21`、`shared/project-tree.ts:282-416` | `PointerSensor delay 250 tolerance 8`（长按 250ms 才起拖，防误触点击）；横向位移 `≥20px`（`DRAG_REPARENT_PX`）→ 内嵌/左移提升；不足 20px → 同级重排；`planProjectDrop` 输出 `{kind,parentUuid,orderedIds}`；落点在自己子树内拒绝；写入逐条 `todoProjectUpdateSortOrder`、改父 `todoProjectUpdate({parent_uuid})`，乐观 `setQueryData` 只改 `sort_order/parent_uuid`，失败 toast + 重拉 | `views/sidebar/dnd.rs` | 必复刻 |
| 内联新增 | `desktop/project-sidebar.tsx:1071` 前 | 项目区标题 + `Plus h-6 w-6`；新增 `Input mt-0.5 h-8 autoFocus`（Enter 提交 / Esc 取消 / blur 提交）；颜色 `PRESET_10`（`shared/constants.ts:75`）轮换；`todoProjectCreate` 后 `["todo-project","list"]` 失效 | `views/sidebar/create.rs` | 必复刻 |
| 归档区 | `desktop/project-sidebar.tsx:1-21`、`:170` | 底部「归档」`flex w-full gap-2 rounded-md py-1.5 pl-3 pr-2 text-sm text-muted-foreground`（`Archive size-3.5` + 计数 + `ChevronDown/Right size-3.5`）；展开后 `space-y-0.5 pl-2` 归档项目行（`Folder` 项目色 + 取消归档 `ConfirmPopover`）；查询 `["todo-project","archived"]` | `views/sidebar/archived.rs` | 必复刻 |
| 筛选器区 | `desktop/project-sidebar.tsx:1-21` | 有筛选器才渲染：标题 `text-xs uppercase`；行 `rounded-md px-3 py-1.5` + `Filter size-3.5` + 名称 truncate；hover 出编辑 `Pencil size-3` / 删除 `Trash2 size-3`（`ConfirmPopover`）；数据 `["saved-filters","list"]` | `views/sidebar/filters.rs` | 必复刻 |
| 项目编辑 | `desktop/project-sidebar.tsx:903` | `ProjectEditDialog`：标题/颜色（`PRESET_10` + 自定义取色）/父文件夹（防环候选）/归档/删除；删除文案带「项目下 N 个未完成任务」保护（有未完成只告知不可删，不给确认钮） | `views/sidebar/project_dialog.rs` | 必复刻 |
| 右键菜单 | `desktop/task-context-menu.tsx`（项目分支）、`AGENTS.md` 右键口径 | 项目右键：编辑 / 归档（菜单内联确认，不收起菜单，`event.preventDefault()`）/ 删除（有未完成任务时只告知）；理由：先收菜单再弹窗视觉跳锚点，且 Radix modal 焦点归还导致新 Popover 立即自关 | `views/sidebar/context_menu.rs` | 必复刻 |

**几何汇总**：展开 224px 宽（`w-56`）/ 折叠 48px（`w-12`）；项目行缩进步进 14px；图标 16（`size-4`）/ 12（`size-3`）/ 14（`size-3.5`）；行高 32（`py-1.5`+text-sm）与 36（快捷视图 `py-2`）。**边界**：项目重名不报错（id 区分）；超长项目名 `truncate`，hover tooltip 全名；折叠态不显示计数，只显示 tooltip。

---

## §14 右键菜单与工具栏菜单

| 组件 | 菜单项（全部） | 证据 |
| --- | --- | --- |
| 通用右键基元 | Radix `DropdownMenu` 受控 + 透明哨兵钉鼠标坐标；**懒挂载**：关闭态只留 `display:contents` 事件壳（实测滚动 ScriptDuration 2049ms→718ms、p95 33→16.7ms），打开才建 Provider | `desktop/context-menu.tsx:1-110` |
| 任务菜单 | 日期 ▸（今天/明天/+7/日历…/清除）、优先级 ▸（六档旗标带色）、分隔、打开详情、标记完成/未完成、收藏、我的一天、复制任务、修改标签 ▸（勾选，行内不关闭）、更换项目 ▸、设置提醒（Dialog）、添加评论（Dialog）、多选（可选）、分隔、删除（destructive） | `desktop/task-context-menu.tsx:1-12`、`:239`（日期 icon 行）、`:264`（优先级 aria-label）、`:436`（删除）、`:468/476`（截止 Dialog 取消）、`:559`（评论 Textarea placeholder「输入评论...」） |
| 项目菜单 | 标题头（项目名+计数）／编辑 / 归档（内联确认：「归档项目」说明+取消/确认，主题色）/ 删除（红色；有未完成任务时只告知） | `desktop/task-context-menu.tsx:1-12` |
| 视图菜单 | 单钮「▦」：左键循环下一档、右键五档单选；tooltip 带「下一档」预告 | `desktop/toolbar-menus.tsx:313-360` |
| 排序/分组菜单 | 「↑↓」：分组（仅看板：项目/状态/优先级/标签/截止）、排序（六档，右侧显当前值）、顺序（升/降，跟随 BASE_SORT_DIR）、状态（多选 pending/doing/done）、优先级（六档单选） | `desktop/toolbar-menus.tsx:74-300` |
| 更多菜单 | 隐藏已完成（checkbox）/ 保存为筛选器 / 搜索或跳转 / 标签管理 / 周回顾 / 分诊未分组 / 规划今天；`min-w-48` | `desktop/toolbar-menus.tsx:370-413` |
| 行内删除确认 | 筛选器删除、已归档行恢复、提醒/关联/评论删除 → `ConfirmPopover`（行内锚定，不打断、不居中） | `shared/confirm-popover.tsx:47` |

**快捷键清单**（`shared/shortcut-help.ts:31` `SHORTCUT_GROUPS`；`?` 打开帮助由 `isHelpShortcut`（`:27`）判定）：列表 `j/k` 上下、`Enter/Space` 打开、`x` 多选、`Esc` 退出多选；全局 `Ctrl/Cmd+Z` 撤销；任务详情文本域 `Ctrl/Cmd+Enter` 保存；分诊 `1-9/T/M/N/P/D/Enter/S/Backspace`（`desktop/triage-dialog.tsx:81-449`）；日历方向键切日、滚轮翻月/周/年（`shared/wheel-nav.ts:47`）。

---

## §15 弹层与专项流程（六件）

| 弹层 | 关键内容 | 证据 |
| --- | --- | --- |
| 规划今天 PlanDay | `Dialog max-w-lg`；标题「规划今天」+ 右侧「作息」钮（开时 `bg-primary/10 text-primary`）+「剩余可排 N 分钟 · 候选 M 分钟」；描述「勾选要排入的建议——应用后写入开始时间+我的一天，不改变截止日期（Ctrl+Z 可撤销）」；五桶建议（逾期→今日截止 EDF→纯日期截止→我的一天→未排期带时长）+ 硬约束（不排过去/午休不排/今日带时刻截止不越线），每条带理由徽标 `reasonTone`（`:62`）；放不下进「未排入」虚线框带原因；超容量条 `bg-warning/10 text-warning`；阶段二勾选（默认全选）→ `dayPlanApply` 写 `my_day_date+start_date` 不改 `due_date`，prev 快照进撤销栈，应用后重拉 `["day-plan"]`；作息面板六项（工作/午休起止、粒度 5-60、无时长兜底 15-120）+「把逾期任务纳入排程」，写 cfg_kv 本机偏好（`dayPlanPrefsSet`），保存即重拉预览 | `desktop/plan-day-dialog.tsx:56-386` |
| 周回顾 WeeklyReview | 三步固定顺序 `STEP_ORDER=["overdue","undated","stalled"]`（`desktop/weekly-review-dialog.tsx:55`）：①逾期处置（一键全部顺延/逐条今天·明天·下周/跳过）②无日期排期 ③停滞唤醒（`REVIEW_STALL_DAYS=7`，`shared/weekly-review.ts:19`）；每步有标题/图标/desc（`STEP_META:49`）；写路径 `todoTaskUpdate` / `rolloverOverdueTasks`（部分失败 warning，按实际写入标记）；步骤条 + 底栏；`onFinish` 供项目回顾写 `review_last_at`（`desktop/review-center.tsx` 使用） | `desktop/weekly-review-dialog.tsx:49-288` |
| 分诊 Triage | `Dialog`（`desktop/triage-dialog.tsx:81`）：队列打开时快照 `collectTriageQueue`（`shared/triage.ts:29`：未分组未完成，position 升序→创建倒序）；逐条操作：`1-9` 归项目（`projectKeyMap` 前 9 个活跃项目）／`T` 今天 18:00／`M` 明天 18:00（`triageDueMs`，`:53`）／`N` 清日期／`P` 优先级循环 无→高→紧急（`nextTriagePriority`，`shared/triage.ts:23`）／`D` 软删 5s 撤销／`Enter/S` 跳过／`Backspace` 撤销最近一次字段动作并把任务拉回队列；删除走 undoable-delete（不手动失效 `todo_tasks`）；结束给汇总 `formatTriageSummary`；底栏「撤销 Backspace」「结束」+ `KeyHint`（`:447`） | `desktop/triage-dialog.tsx:81-449`、`shared/triage.ts:16-48` |
| 筛选器 SavedFilter | `Dialog` 名称即标题（无边框大标题，`:249`）；条件分组「状态/截止时间/范围/时间范围/属性」（`:13`、`:102`）；十四键：`status/priority_min/project_ids/label_ids/due_within_days/due_overdue/favorite/due_from/due_until/created_from/done_from/has_reminder/has_attachment/has_open_subtasks`（`shared/saved-filter.ts:21`）；三态行（`TriStateRow:121`：提醒/附件/未完成子任务 = 不限/有/无）；`DUE_WINDOW_CHOICES=[1,3,7,14,30,90]`（`:169`）；`due_overdue` 与 `due_within_days`/区间三者互斥（`FilterFormState`，`shared/saved-filter-builder.ts:18`）；预填 `toolbarToForm`（`:125`），提交 `buildConditions`（`:105`）+ `savedFilterCreate/Update`；坏条件 `conditionsBroken` 禁用保存；页脚 `border-t bg-muted/30 px-6 py-3` 取消/保存 | `desktop/saved-filter-dialog.tsx:65-531`、`shared/saved-filter-builder.ts:15-140` |
| 回顾中心 Review | 根 `role=region aria-label=回顾中心`；工具栏 h1「回顾」+「待回顾项目 N 个」；数据 `project_review_api`（`review-due` 查 `["todo-project","review-due"]`，`:185` in sidebar）；行 `rounded-lg border px-4 py-3`：项目色点 `size-2.5` + 名称 + 「周期 · 上次回顾 · N 件未完成」+ 逾期徽标（红/主色）；行尾：稍后一周（`SNOOZE_DAYS=7`，`:45`）/ 已回顾（写 `review_last_at`）/ 开始回顾（复用周回顾弹层，标题「项目回顾 · X」）；加载 Spinner、错误 ErrorState + 重试（**不落空态**）、空态「没有待回顾的项目」hint 设置周期 | `desktop/review-center.tsx:45-231`、`shared/project-review.ts:10-56` |
| 标签管理 Label | `Dialog max-w-md`；列表 + 10 色预设改色（默认第 4 色 `#3B82F6`，`:153`）+ 增删；输入 `placeholder="新标签名称，Enter 创建"`（`:173`）；删除 ghost（`:137`）；重名/空名由前端与后端各拦一次 | `desktop/label-manager.tsx:40-213` |

---

## §16 独立页面（回收站 / 统计 / 年概览）

| 页面 | 内容与几何 | 数据/口径 | 证据 |
| --- | --- | --- | --- |
| 回收站 | 根 `role=region aria-label=回收站 flex h-full flex-col`；工具栏 `border-b px-4 py-3`：h1「回收站」+ 条数 `text-sm` +「（保留 N 天自动清除/永久保留，可在设置-待办中调整）」；右侧「清理过期」「清空回收站」`outline h-8` + `Trash2 14`（空/进行中/永久保留档禁用）；空态 `EmptyState Inbox`「回收站是空的」；列表 `ScrollArea` + `mx-auto max-w-2xl space-y-0.5 p-4`；行 `group flex items-center gap-3 rounded-md border px-3 py-2.5`（标题 truncate + 过期文案 `text-xs muted`）+ 恢复（`ArchiveRestore size-4`）/彻底删除（`Trash2 size-4` 红，文案含 5 秒撤销）各带 `ConfirmPopover`；清空/清理过期走**两段** `DangerousConfirmDialog`，每段 3 秒时停（`PURGE_HOLD_SECONDS=3`，`:43`） | `trashRetention` 设置决定保留期（`shared` 测试 `trash-retention`）；`todoTrashList/Restore/Purge/PurgeExpired`；过期清理由 Rust `trash_scheduler` 60s tick | `desktop/trash-page.tsx:40-321` |
| 统计 | 根 `flex h-full flex-col`；工具栏 `border-b px-4 py-3`：h1「统计」+「已完成 X · 未完成 Y」`text-xs muted`；内容 `ScrollArea` + `mx-auto max-w-5xl space-y-6 p-4`；总览 `grid grid-cols-2 gap-3 sm:grid-cols-5`（5 张卡 `rounded-lg border px-3 py-2.5`：label `text-xs muted`、值 `mt-1 text-2xl semibold tabular`：总数/未完成/已完成/近 7 天完成/近 30 天完成）；热力图 `HeatmapCalendar`（`shared/heatmap-calendar.tsx:51`）：按年逐日（当前年滚动 365 天/历史年整年）、右侧竖排年份切换、月份标签+周一三五标、Portal tooltip、少/多图例、色阶 4 档（`shared/heatmap.ts:37`）；streak 卡（当前/最长/今日是否完成）；分布卡（项目/优先级/星期）用 `DistBar`（`:26`）：行 `space-y-1` + 头 `text-xs` + 条 `h-1.5 rounded-full bg-muted/50`（多段 `h-full rounded-full`） | 一次 `stats_aggregate`（`["stats","aggregate",…]`）；只读聚合、不进同步白名单；日界本地时区 | `desktop/stats-page.tsx:26-241` |
| 年概览 | 12 迷你月历 3×4 铺满左半区；头部大年份 + 干支生肖 + 春节/初一下划线图例 + 切换年箭头（`size-8 ghost`）；今天 = 主色实心**内缩圆角方块** + 白字；春节红下划线、每月初一蓝下划线；点击日期回月视图并定位；`MIN_YEAR=1901 / MAX_YEAR=2100`、`TODAY_BG=#4C7DF0`、`WEEKDAY_LABELS 一二三四五六日` | 农历/节气由 `shared/lunar.ts:81`、`shared/almanac.ts:227-336` 纯函数算；节假日数据走 `holidays` | `desktop/year-overview.tsx:22-241` |

---

## §17 共享原语与业务组件（复刻必须落地的最小集）

| 原语/组件 | 关键几何与 API | 证据 |
| --- | --- | --- |
| `MonthCalendar` | 三档 `SIZE_SPECS`：lg（月档）/md（周档）/sm（年迷你）；`grid-cols-7 gap-1`；lg 格 `min-h-20 rounded-xl px-1 py-1.5`、title `text-3xl extrabold`、日期数字 `text-lg bold`；md `min-h-14 rounded-lg`；sm `h-8 rounded-md`；周末 `#4C7DF0`、非本月底 `rgba(76,125,240,.10)` | `biz/month-calendar.tsx:128-201` |
| `DatePicker` / `DateTimePicker` / `MonthPicker` / `YearPicker` | 触发钮 = `Button w-full justify-start` + 右侧 `size-6` 图标；弹层 `min-w-[--radix-popover-trigger-width] p-0`；精度探测 `detectPrecision` | `biz/date-picker.tsx:22/130/265/380/486` |
| `PickerCalendar` | `w-[368px] flex-col gap-2`；月份 `Select w-[76px]`、年份 `Select w-[100px]`；双箭头切月 | `biz/picker-calendar.tsx:54` |
| `QuickDateMenu` | 快捷日期项（今天/明天/下周/1 小时后/今晚/今日 18:00/指定日），图标与目标时间由 `lib/quick-dates` 统一，与右键菜单/详情截止共用同一份项 | `biz/quick-date-options.tsx:72` |
| `EmptyState` / `ErrorState` | Empty：`flex flex-col items-center gap-2 px-8 py-16 text-center`、Icon `size-10 opacity-40`、title `text-sm muted`、hint `text-xs muted/70`、可选 action；Error：`flex items-center gap-2 rounded-md border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm text-destructive` | `biz/empty-state.tsx:24`、`biz/error-state.tsx:23` |
| `TimeHmSelect` | 时/分两列数字选择（`h-8` 输入，`w-12/w-12`），供详情/新建截止与提醒弹层复用 | `biz/time-hm-select.tsx`（文件短，未逐行展开） |
| `Sheet` / `Dialog` / `Popover` / `Tooltip` / `Badge` / `Button` / `Input` / `NumberInput` / `Checkbox` / `ScrollArea` / `Spinner` / `DangerousConfirmDialog` / `Command` / `ColorPickerDialog` / `LucideIconPickerDialog` | 全部 shadcn New York 语言；`sheet.tsx` 抽屉、`dialog.tsx` 居中弹层、`dangerous-confirm-dialog.tsx` 两段确认（3 秒时停）、`number-input.tsx` 已治理原生 spinner（禁回退）、`scroll-area.tsx` 满高容器**不用于主列表**（高度链坑）；`tooltip` 统一 `bg-primary text-primary-foreground` | `ui/*`（32 文件；逐文件行号见仓库 `ui/` 目录，复刻只需保留本表所列语义） |

**卡片/按钮/输入框尺寸口径**（跨视图一致）：`Button h-8`（sm）+ 图标 14/16；`h-7`（xs，快加栏）；`h-6`（极小，侧栏折叠钮）；行内输入 `h-8`；文字阶：`text-2xl`（统计值）/`text-xl`（详情标题）/`text-lg`（页标题）/`text-sm`（正文）/`text-xs`（元信息）/`text-[11px]`（徽标）/`text-[10px]`（时间轴刻度）。圆角：`rounded-md`(6)/`rounded-lg`(8)/`rounded-xl`(12)/`rounded-[4px]`(checkbox)/`rounded-full`(圆点)；**不使用**移动端 28 大圆角。

---

## §18 `shared/` 全量清单（104 = 58 非测试 + 46 测试）

> 列义：**类别** P=纯函数 / C=常量 / T=类型 / H=hook / X=组件 / L=localStorage·副作用封装；「关键导出（行号）」给最常用入口，行号=`grep -n '^export '`；其余导出同名可查。函数语义一句话覆盖函数体职责；带参语义给在 §20。

| # | 文件 | 行数 | 类别 | 关键导出（行号）与语义 | 证据 |
| --- | --- | --- | --- | --- | --- |
| 1 | `shared/activity-format.ts` | 173 | P/C | `ACTIVITY_ACTION_LABELS`(:18) 动作中文、`ACTIVITY_FIELD_LABELS`(:65) 字段中文、`RepeatRuleSnapshot`(:83) 重复快照、`describeActivity`(:146) 把 activity 行转成一句人话 | `shared/activity-format.ts:18-173` |
| 2 | `shared/almanac.ts` | 338 | P | 农历干支/节气/节日：`solarTermLabel`(:227)、`solarFestivalLabel`(:239)、`lunarFestivalLabel`(:244)、`solarToLunar`(:255)、`daySubLabel`(:307)、`lunarYearLabel`(:336) | `shared/almanac.ts:171-338` |
| 3 | `shared/batch-actions.ts` | 362 | P | 批量写：`batchUpdate`(:25) 乐观+精确回滚、`batchUpdateStatus`(:65)、优先级/收藏/我的一天(:146/160/175)、`batchMoveToProject`(:199)、`batchDuePresetDate`(:244)、`batchSetDueDate`(:264)、`rolloverOverdueTasks`(:323) | `shared/batch-actions.ts:25-362` |
| 4 | `shared/calendar-date-field.ts` | 66 | P/C | 日历口径：`CalendarDateField`(:15)、`parseCalendarDateField`(:18)、`calendarDateFieldLabel`(:23)、`calendarTaskDateMs`(:28)、`rescheduleStartDate`(:54) | `shared/calendar-date-field.ts:15-66` |
| 5 | `shared/capacity.ts` | 94 | P/C | `DEFAULT_CAPACITY_MINUTES=480`(:17)、`CapacityLevel`(:23)、`CapacityStatus`(:26)、`todayLoadMinutes`(:43)、`capacityStatus`(:61)、`formatMinutesShort`(:73)、`capacityHint`(:84) | `shared/capacity.ts:17-94` |
| 6 | `shared/constant-interval.ts` | 90 | P/C/L | 持续提醒间隔：默认 5min(:16)、1min-24h(:18-20)、预设(:23)、`normalize`(:29)、`options`(:42)、`format`(:54)、默认值读写(:67/81) | `shared/constant-interval.ts:16-90` |
| 7 | `shared/constants.ts` | 126 | C/T | 双强调色、`PRIORITY_COLOR`(:20)、`PRIORITY_LABELS`(:23)、`STATUS_LABELS`(:26)、`STATUS_COLOR`(:33)、`FAVORITE_COLOR`(:40)、分页/窗口/预取常量(:47/57/65/68)、`MY_DAY_COLOR`(:71)、`PRESET_10`(:75)、`QUICK_VIEWS`(:100)、全部 LS 键(:114-126) | `shared/constants.ts:17-126` |
| 8 | `shared/desc-preview-pref.ts` | 61 | X/L | 描述预览开关与延迟：`DESC_PREVIEW_DELAY_DEFAULT=800`(:10)、`CHOICES`(:13)、get/set enabled(:22/33)、get/set delay(:42/55) | `shared/desc-preview-pref.ts:10-61` |
| 9 | `shared/heatmap.ts` | 133 | P | `heatmapDateRange`(:14) 当前年滚动/历史整年、`heatLevel`(:37) 四档、`HeatmapCellLayout`(:48)、`layoutHeatmap`(:73) 7×53 网格定位 | `shared/heatmap.ts:14-133` |
| 10 | `shared/holiday-meta.ts` | 75 | P | 节假日记账文案四出口：`holidayAutoLabel`(:17)、`holidayStampLabel`(:28)、`holidayMetaLines`(:36/52)、`holidayFailureSuffix`(:72) | `shared/holiday-meta.ts:17-75` |
| 11 | `shared/kanban-group.ts` | 221 | P/T/C | `KanbanGroupBy`(:33)、`KANBAN_GROUP_LABEL`(:36)、`DueBucket`(:51)/`DUE_BUCKET_META`(:53)、`dueBucketOf`(:70)、`dueBucketRepresentative`(:87)、`primaryLabelId`(:107)、`kanbanColumns`(:122)、`kanbanFallbackKey`(:183)、`kanbanColumnKey`(:200) | `shared/kanban-group.ts:33-221` |
| 12 | `shared/list-keyboard.ts` | 18 | P | `listNavDirection`(:10) j/k→up/down、`isListActivationKey`(:16) Enter/Space | `shared/list-keyboard.ts:8-18` |
| 13 | `shared/lunar.ts` | 111 | P/C | 农历数据表 `LUNAR_INFO`(:43)、`lunarToSolarDate`(:81)、`formatYmd` re-export(:111) | `shared/lunar.ts:43-111` |
| 14 | `shared/parse-quick-input.ts` | 351 | P/T | 快加 NLP：`QuickInputContext`(:34)、`ParsedRepeat`(:41)、`ParsedQuickInput`(:50)、`parseQuickInput`(:94) | `shared/parse-quick-input.ts:34-351` |
| 15 | `shared/position.ts` | 6 | P | `midpoint`(:4) 拖拽落位 position 中值 | `shared/position.ts:4-6` |
| 16 | `shared/project-review.ts` | 56 | P/C | `REVIEW_INTERVAL_PRESETS`(:10)、`REVIEW_OFF="__off__"`(:18)、`formatReviewInterval`(:21)、`formatOverdueDays`(:28)、`formatLastReviewed`(:45) | `shared/project-review.ts:10-56` |
| 17 | `shared/project-tree.ts` | 416 | P/T/C | `ProjectTreeNode`(:19)、`normalizeParentUuid`(:27)、`buildProjectTree`(:123)、`flattenProjectTree`(:159)、`collectDescendantUuids`(:177)、`collectDescendantIds`(:210)、`projectIdsWithDescendants`(:239)、`parentFolderCandidates`(:248)、`buildFolderPathLabels`(:259)、`DRAG_REPARENT_PX=20`(:282)、`ProjectDropKind/Plan`(:285/288)、`planProjectDrop`(:320) | `shared/project-tree.ts:19-416` |
| 18 | `shared/reminder-meta.ts` | 64 | P/T | `TaskReminderMeta`(:14)、`DisplayReminder`(:21)、`reminderClockLabel`(:31)、`displayReminder`(:42) | `shared/reminder-meta.ts:14-64` |
| 19 | `shared/reminder-nav.ts` | 14 | P | `openTaskFromReminder`(:11) 提醒点击→任务深链 | `shared/reminder-nav.ts:11-14` |
| 20 | `shared/reminder-snooze.ts` | 96 | P | `SNOOZE_PRESETS`(:17)、`snoozeRemindAt`(:32)、`snoozeReminder`(:52)（删旧建新+失效详情，保留持续标记）、`remindAtClockLabel`(:82)、`snoozeTargetLabel`(:90) | `shared/reminder-snooze.ts:17-96` |
| 21 | `shared/repeat-task.ts` | 53 | P/T | `NextInstancePlan`(:14)、`planNextRecurringInstance`(:21)、`subtasksToClone`(:48) | `shared/repeat-task.ts:14-53` |
| 22 | `shared/repeat.ts` | 288 | P/C | 重复规则：`REPEAT_MODE`(:9)、`REPEAT_MONTH_MODE`(:18)、`REPEAT_NTH_LAST=6`(:24)、`REPEAT_PRESETS`(:37)、`WEEKDAY_CHIPS`(:45)、`weekdayMaskLabel`(:56)、`firstWeekdayInMask`(:67)、`nthWeekLabel`(:75)、`repeatLabel`(:80)、`nextRepeatLabel`(:142)、`formatCnDate`(:174)、`nextRepeatAt`(:202)、`nthWeekdayInMonth`(:238)、`nextMonthlyNth`(:265) | `shared/repeat.ts:9-288` |
| 23 | `shared/reschedule-due.ts` | 45 | P/C | `DEFAULT_DUE_TIME_MS=18h`(:12)、`rescheduleDue`(:21) 保时刻改日 | `shared/reschedule-due.ts:12-45` |
| 24 | `shared/rollover-overdue.ts` | 47 | P/T | `RolloverPreset`(:15)、`RolloverPlan`(:18)、`rolloverTargetDay`(:24)、`planRollover`(:33) | `shared/rollover-overdue.ts:15-47` |
| 25 | `shared/saved-filter-builder.ts` | 140 | P/T/C | `ExistenceTriState`(:15)、`FilterFormState`(:18)、`EMPTY_FILTER_FORM`(:46)、`parseConditions`(:72)、`buildConditions`(:105)、`toolbarToForm`(:125) | `shared/saved-filter-builder.ts:15-140` |
| 26 | `shared/saved-filter.ts` | 103 | P/T | `SavedFilterConditions`(:21) 十四键、`TaskLabelIndex`(:39)、`TaskExistenceIndex`(:45)、`applySavedFilter`(:54) | `shared/saved-filter.ts:21-103` |
| 27 | `shared/shortcut-help.ts` | 59 | P/T | `ShortcutEntry`(:13)、`ShortcutGroup`(:20)、`isHelpShortcut`(:27)、`SHORTCUT_GROUPS`(:31) | `shared/shortcut-help.ts:13-59` |
| 28 | `shared/sidebar-collapsed.ts` | 36 | P/L | `SidebarCollapseInput`(:9)、`resolveSidebarCollapsed`(:17)、`LS_SIDEBAR_MANUAL_COLLAPSED`(:23) | `shared/sidebar-collapsed.ts:9-36` |
| 29 | `shared/sidebar-counts.ts` | 36 | P/T | `QuickViewCounts`(:11)、`QuickViewCountInput`(:14)、`buildQuickViewCounts`(:25) | `shared/sidebar-counts.ts:11-36` |
| 30 | `shared/sidebar-nav.ts` | 21 | P/C | `TODO_INDEX_PATH="/todo"`(:13)、`needsTodoIndexNav`(:19) | `shared/sidebar-nav.ts:13-21` |
| 31 | `shared/subtask-tree.ts` | 170 | P/T | `SubtaskTreeNode`(:21)、`buildSubtaskTree`(:118) 按 parent_id 嵌套、`flattenSubtaskTree`(:155) 折叠展平 | `shared/subtask-tree.ts:21-170` |
| 32 | `shared/task-actions.ts` | 108 | P | `completeTask`(:33)：进行中守卫、乐观翻转、`todoTaskComplete` 真值收敛、重复实例提示+撤销时软删克隆、取消完成 | `shared/task-actions.ts:33-108` |
| 33 | `shared/task-filters.ts` | 717 | P/T/C | 27 个导出：状态类型/`statusFilterOf`(:21)、`TaskSortKey/Dir/BASE_SORT_DIR`(:31-38)、`TaskFilterInput`(:46)、`todayStartMs`(:86)、`toggleMyDayValue`(:94)、`filterTasks`(:99)、`sortTasks`(:197)、`groupOverdueFirst`(:267)、计划四桶(:283-355)、分页下推(:356-476)、`mergeSavedFilterConditions`(:477)、完成分组(:616-657)、四象限(:658-717) | `shared/task-filters.ts:13-717` |
| 34 | `shared/template-apply.ts` | 52 | P/T | `TemplatePayload`(:14)、`parseTemplatePayload`(:23)、`templateDueDate`(:48) | `shared/template-apply.ts:14-52` |
| 35 | `shared/time-block.ts` | 105 | P/C | 日历时间块：常量(:20-23)、`TaskTimeBlock`(:27)、`taskTimeBlock`(:43)、`layoutTimeBlock`(:71)、`blockDayIndex`(:80)、`assignLanes`(:89) | `shared/time-block.ts:20-105` |
| 36 | `shared/time.ts` | 41 | P | `formatRelativeTime`(:13)、`formatDateTime`(:23)、`formatDuration`(:34) | `shared/time.ts:13-41` |
| 37 | `shared/timeslot-drag.ts` | 183 | P/C | `SNAP_MINUTES=15`(:34)、`MIN/MAX_SLOT_MINUTES`(:36-38)、`snapMinutesDelta`(:41)、`snapDayDelta`(:48)、`resolveTimeslotMove`(:85)、`resolveTimeslotResize`(:119)、`timeslotDropPatch`(:147) | `shared/timeslot-drag.ts:34-183` |
| 38 | `shared/triage.ts` | 48 | P/C | `TRIAGE_PROJECT_KEYS=9`(:16)、`TRIAGE_PRIORITY_CYCLE`(:20)、`nextTriagePriority`(:23)、`collectTriageQueue`(:29)、`projectKeyMap`(:36)、`formatTriageSummary`(:46) | `shared/triage.ts:16-48` |
| 39 | `shared/undo-bridge.ts` | 20 | P | `setUndoPusher`(:14)、`pushUndo`(:18) 非 React 模块入栈桥 | `shared/undo-bridge.ts:14-20` |
| 40 | `shared/undo-delete.ts` | 56 | P/T/C | `TimerApi`(:9)、`DelayedRun`(:14)、`UNDO_DELAY_MS=5000`(:22)、`createDelayedRun`(:24) 可取消/可 flush | `shared/undo-delete.ts:9-56` |
| 41 | `shared/undo-stack.ts` | 72 | P/T | `UndoEntry`(:8)、`UndoOutcome`(:17)、`UndoStack`(:22)、`createUndoStack`(:31)（上限 30）、`isUndoShortcut`(:58)、`undoToastText`(:68) | `shared/undo-stack.ts:8-72` |
| 42 | `shared/use-debounced-value.ts` | 17 | H | `useDebouncedValue`(:10) 300ms 防抖（搜索/关联候选） | `shared/use-debounced-value.ts:10-17` |
| 43 | `shared/use-holiday-marks.ts` | 32 | H/C | `HOLIDAYS_LIST_KEY=["holidays","list"]`(:16)、`useHolidayMarks`(:18) 返回 `Record<ymd, HolidayMark>` | `shared/use-holiday-marks.ts:16-32` |
| 44 | `shared/use-holiday-progress.ts` | 107 | H/P | `HOLIDAY_PROGRESS_EVENT`(:23)、进度状态(:25/32)、`applyHolidayProgress`(:41)、`useHolidayProgress`(:59)、百分比/文案(:81/89) | `shared/use-holiday-progress.ts:23-107` |
| 45 | `shared/use-task-dependencies.ts` | 29 | H | `useTaskDependencies`(:13) 任务→依赖徽标（前置/后继） | `shared/use-task-dependencies.ts:13-29` |
| 46 | `shared/use-task-existence-flags.ts` | 49 | H | 三存在集合：`useTaskAttachmentIds`(:34)、`useTaskOpenSubtaskIds`(:39)、`useTaskDescriptionIds`(:47) | `shared/use-task-existence-flags.ts:34-49` |
| 47 | `shared/use-task-labels.ts` | 34 | H | `useTaskLabels`(:18) 任务→标签列表 | `shared/use-task-labels.ts:18-34` |
| 48 | `shared/use-task-reminders.ts` | 36 | H | `useTaskReminders`(:17) 任务→提醒元数据 | `shared/use-task-reminders.ts:17-36` |
| 49 | `shared/view-create-defaults.ts` | 62 | P | `atViewDueHour`(:23) 归 18:00、`weekDefaultDueMs`(:30)、`quickViewCreateDefaults`(:42) | `shared/view-create-defaults.ts:23-62` |
| 50 | `shared/view-mode.ts` | 31 | P/C/T | `VIEW_MODE_ORDER`(:14)、`ViewMode`(:16)、`VIEW_MODE_SHORT_LABEL`(:19)、`nextViewMode`(:28) | `shared/view-mode.ts:14-31` |
| 51 | `shared/weekly-review.ts` | 57 | P/C/T | `REVIEW_STALL_DAYS=7`(:19)、`WeeklyReviewBuckets`(:22)、`collectWeeklyReview`(:39) | `shared/weekly-review.ts:19-57` |
| 52 | `shared/wheel-nav.ts` | 152 | P/H/C | 滚轮步进：`WHEEL_STEP_THRESHOLD_PX=24`(:19)、`WHEEL_STEP_COOLDOWN_MS=150`(:21)、`wheelDeltaPx`(:27)、`consumeWheelStep`(:47)、`attachWheelStep`(:70)、`useWheelStepRef`(:125)、`shiftYearMonth`(:144) | `shared/wheel-nav.ts:19-152` |
| 53 | `shared/confirm-popover.tsx` | 107 | X | `ConfirmPopover`(:47) 行内锚定确认（标题/描述/确认钮/tooltip），触发子元素即开关 | `shared/confirm-popover.tsx:20-107` |
| 54 | `shared/heatmap-calendar.tsx` | 273 | X | `HeatmapCalendar`(:51) 年历热力图（7 行×53 列、年份切换、Portal tooltip） | `shared/heatmap-calendar.tsx:51-273` |
| 55 | `shared/label-chips.tsx` | 54 | X | `LabelChips`(:15) 标签胶囊，`max` 截断 + 「+N」 | `shared/label-chips.tsx:15-54` |
| 56 | `shared/markdown-lite.tsx` | 218 | X/P | `renderMarkdown`(:113) 极简 Markdown→ReactNode（粗体/斜体/行内码/链接/列表/引用），无第三方依赖 | `shared/markdown-lite.tsx:113-218` |
| 57 | `shared/reminder-chip.tsx` | 16 | X | `ReminderChip`(:16) 提醒徽标（时刻/过期态） | `shared/reminder-chip.tsx:16` |
| 58 | `shared/reminder-toast.tsx` | 151 | X/P | `REMINDER_TOAST_DWELL_MS=10000`(:25)、`reminderToastOptions`(:34)、`ReminderToast`(:56) 含稍后/完成/打开 | `shared/reminder-toast.tsx:25-151` |

**46 个测试文件**（`shared/*.test.*`，共约 5793 行）：`activity-format` `batch-actions` `calendar-date-field` `capacity` `constant-interval` `desc-preview-pref` `heatmap` `holiday-meta` `kanban-group` `list-keyboard` `lunar` `markdown-lite` `parse-quick-input` `position` `priority-color` `project-review` `project-tree` `reminder-meta` `reminder-snooze` `reminder-toast` `repeat-task` `repeat` `reschedule-due` `rollover-overdue` `saved-filter-builder` `saved-filter` `shortcut-help` `sidebar-collapsed` `sidebar-counts` `sidebar-nav` `subtask-tree` `task-filters` `template-apply` `time-block` `time` `timeslot-drag` `trash-retention` `triage` `undo-bridge` `undo-delete` `undo-stack` `use-holiday-progress` `view-create-defaults` `view-mode` `weekly-review` `wheel-nav`。**GPUI 复刻后这些用例应一一对应到 Rust 单测**（名字可保留 snake_case，等价输入向量直接移植；`parse-quick-input-vectors.json` 是 NLP 解析的共享向量表，可直接喂 Rust 测）。

---

## §19 数据契约与状态清单（复刻 GPUI 必须一致）

### 19.1 queryKey 全集

| queryKey | 用途 | 证据 |
| --- | --- | --- |
| `["todo_tasks", "", taskPredicate]` | 壳层全量任务（page_size 10000，`needsFullTasks` 时） | `desktop/todo-shell.tsx:155` |
| `["todo_tasks", keyword, predicate]` | 搜索（分页下推服务端 keyword） | `desktop/task-panel.tsx:175` |
| `["todo_tasks","page",pageFilter]` | 无限滚分页（`TASK_PAGE_WINDOW=500`） | `desktop/task-panel.tsx`（pagedQuery） |
| `["todo_tasks","overdue",filter,nowTick]` | 逾期置顶段（200 条上限） | `desktop/task-panel.tsx` |
| `["todo_tasks","board",groupBy,filter,dayStart,dayEnd]` | 看板（每列 60 条） | `desktop/task-panel.tsx:83` |
| `["todo_tasks","logbook",filter,{done:true,sort:"done_at",dir:"desc"}]` | 日志 | `desktop/task-panel.tsx:256` |
| `["todo_tasks","list-total",filter]` | 计数（进度线/上限条幅） | `desktop/task-panel.tsx` |
| `["todo_tasks","overview"]` / `["todo_tasks","sidebar-counts",todayZero]` | 侧栏七路计数 | `desktop/todo-shell.tsx` |
| `["todo_tasks","calendar",dateField,from,to,filter]` | 日历范围 | `desktop/calendar-view.tsx:225` |
| `["todo-task-detail",id]` | 详情五合一（gcTime 5min） | `desktop/task-detail-drawer.tsx:193` |
| `["todo-project","list"]` / `["todo-project","archived"]` / `["todo-project","review-due"]` | 项目/归档/待回顾 | `desktop/todo-shell.tsx:155`、`desktop/project-sidebar.tsx:170/185` |
| `["saved-filters","list"]` / `["templates","list"]` / `["todo-label","list"]` | 侧栏/模板/标签 | `desktop/todo-shell.tsx`、`desktop/project-sidebar.tsx` |
| `["holidays","list"]` / `["holidays","meta"]` | 节假日 | `shared/use-holiday-marks.ts:16`、`desktop/calendar-view.tsx:352` |
| `["stats","aggregate",…]` | 统计一次聚合 | `desktop/stats-page.tsx` |
| `["day-plan"]` | 规划今天预览（应用后重拉） | `desktop/plan-day-dialog.tsx:160` |

### 19.2 localStorage 键全集（桌面）

`todo_view_mode`（`shared/constants.ts:114`）、`todo_ungrouped_after`(:116)、`todo_desc_preview_enabled`(:118)、`todo_desc_preview_delay`(:120)、`todo_constant_interval_default`(:122)、`todo_hide_done`(:124)、`todo_calendar_date_field`(:126)、`todo_sort_key`（`desktop/task-panel.tsx:95`）、`todo_sort_dir`(:97)、`todo_section_collapsed`（`desktop/task-list-view.tsx:162`）、`todo_planned_collapsed`(:170)、`todo_capacity_budget_minutes`（`desktop/today-strip.tsx:29`）、`orbit.sidebar.manualCollapsed`（`shared/sidebar-collapsed.ts:23`）。其它主题键（`color_palette` / `custom_palette_accent` / `theme_mode` / `font_family` / `font_size_level` / `font_weight_level`）在全局外观层，不属待办域。

### 19.3 命令面（按域分组，壳层只转发）

- **任务**：`todoTaskCreate` / `todoTaskUpdate` / `todoTaskComplete` / `todoTaskDelete` / `todoTaskDuplicate` / `todoTaskUpdatePosition` / `todoTaskGetDetail` / `todoTaskPage` / `todoTaskBoard` / `todoTaskOverview` / `todoTasksGlobalSearch`。
- **子任务**：`todoSubtaskCreate` / `Update` / `ToggleDone` / `Promote` / `Delete` / 列表。
- **标签**：`todoLabelCreate/Update/Delete/List`、`todoTaskLabelCreate/Delete/List`。
- **提醒**：`todoReminderCreate/Update/Delete/List`；`remindersDue` 等（到期处置在 Rust）。
- **项目**：`todoProjectCreate/Update/UpdateSortOrder/Delete/Restore`、`todoProjectList/Archived`、`projectReviewMark`（回顾）。
- **评论/关联/附件/活动**：`todoCommentCreate/Delete`、`todoTaskRelationCreate/Delete`、asset API（内容寻址）、`todoActivityList`。
- **域外但强依赖**：`statsAggregate`、`dayPlanPreview/Apply/PrefsGet/PrefsSet`、`projectReviewDue/Mark`、`savedFilterCreate/Update/Delete/List/Apply`、`templateList/Apply`、`trashList/Restore/Purge/PurgeExpired`、`holidaysList/Meta/Update`、`todoTrashRetentionGet/Set`。

> 复刻口径：GPUI 侧不得重新实现上述任何业务；只允许移植 §20 中标注「UI 纯函数」的项。

### 19.4 DTO 字段使用矩阵（各视图真正读到的字段）

| DTO | 被哪些视图读 | 字段（源码证据） |
| --- | --- | --- |
| `TodoTaskListItem` | 列表/表格/看板/矩阵/日历·时间轴/日志/今日条/侧栏计数/详情标题 | `id` `title` `done` `done_at` `status` `priority` `due_date` `start_date` `duration_minutes` `position` `project_id` `my_day_date` `is_favorite` `description`（列表通道裁剪，只留有无 → `useTaskDescriptionIds`）；`percent_done` 在行内 `ListChecks`（`task-list-view.tsx` TaskRow）；`repeat_*` 只在详情/新建（`task-detail-drawer.tsx:304-455`） |
| `TodoTaskDetail`（`todoTaskGetDetail` 五合一） | 详情抽屉 | 上述全部 + `subtasks`（树）`labels` `reminders` `relations` `comments`；`reminderEndMs` 由 `start_date/due_date/duration_minutes` 推导（`task-detail-drawer.tsx:270` 附近） |
| `TodoProject` | 侧栏、看板 project 列、日历行项目色、快加栏项目 Popover | `id` `title` `hex_color`（缺省回落 `TODO_ACCENT`）`parent_uuid`（树）`sort_order`（排序/拖拽）`review_interval_days` `review_last_at`（回顾中心 `review-center.tsx`）、归档态 |
| `TodoLabel` / `ProjectedTaskLabel` | 标签胶囊、看板 label 列、详情标签区 | `id` `name` `color`；`ProjectedTaskLabel` 是 `useTaskLabels` 投影后的扁平结构 |
| `TaskReminder` / `TaskReminderMeta` | 行内 `ReminderChip`、详情提醒区、看板卡 | `id` `remind_at` `is_constant` `interval_ms` `snoozed_until?`；`displayReminder` 取最早存活条 |
| `ActivityItem` | 详情活动流 | `action` `field` `old_value/new_value` `created_at` `actor`（`describeActivity` 消费） |
| `StatsAggregate` | 统计页 | 总览五数、`by_day`（热力图）、`streak{current,longest}`、`by_project` `by_priority` `by_weekday`（`stats-page.tsx:26-241`） |
| `DayPlan`（`dayPlanPreview`） | 规划今天 | `slots[{task_id,title,start_ms,end_ms,reason}]` `unscheduled[{task_id,title,reason}]` `capacity_minutes` `load_minutes` `overloaded`（`plan-day-dialog.tsx:160-386`） |

**口径**：GPUI 的 DTO 层照抄 `apps/desktop-tauri/src/lib/tauri.ts` 的字段名（snake_case 直透），不得改名——桥接签名双端一致性门禁（`perf-metrics/bridge-parity.mjs`）依赖同名同参。

---

## §20 TS 纯函数 → Rust 复刻清单

> 三类去向：**core**＝应下沉 `orbit-core` 并有既有对应（或应补齐）；**ui-pure**＝只是界面几何/文案，留在 GPUI 壳层纯函数（不进 core、不进同步白名单）；**drop**＝可被 Rust 侧或 GPUI 原语替代。签名保留 TS 语义，Rust 用 `i64` 毫秒 / `bool` / 结构体。

| TS 函数（证据） | 输入 → 输出 | 复刻去向 | 说明 / orbit-core 对应 |
| --- | --- | --- | --- |
| `filterTasks`（`shared/task-filters.ts:99`） | `(tasks, input)` → `TodoTaskListItem[]` | core | 谓词组合（快捷视图/项目/状态/优先级/关键词/hideDone）；Rust `todo_api` 已有 ListFilter 但前端口径更细（hideDone 仅在非 done 视图、keyword 匹配 title+description），建议 core 提供同构 `filter_tasks` 并双端复用 |
| `sortTasks`（`:197`） | `(tasks, key, dir)` → 排序副本 | core | 无值沉底恒沉底、同值回 created desc、title 用 `localeCompare zh-Hans-CN`（Rust 需 `unicode_collation` 或按 pinyin 索引，**风险项**）；`BASE_SORT_DIR`(:38) 是默认方向 |
| `groupOverdueFirst`（`:267`） | `(tasks, nowMs)` → `{overdue,rest}` | ui-pure | 逾期=未完成且 `due<now`；分组本身是 UI 编排 |
| `groupPlannedByDay`（`:306`） | `(tasks, today)` → 4 桶 | ui-pure | 先前/今天/明天/稍后；空桶不渲染 |
| `buildPagedFilter`（`:396`） | `(filters, pageSize, …)` → `ListFilter` | core | 窗口分页条件下推（title 档退 manual、excludeOverdueBefore）；必须与 Rust 分页 SQL 口径逐字段对齐 |
| `mergeSavedFilterConditions`（`:477`） | `(base, saved)` → 合并条件 | core | 保存筛选器与工具栏条件叠加 |
| `groupDoneByDay`（`:631`） | `(tasks, today)` → 日组 | ui-pure | 日志按本地日倒序 |
| `groupEisenhower`（`:691`） | `(tasks, now)` → 四桶 | core | 重要=priority≥3、紧急=due≤今末日、已完成不入桶；与移动端四象限同源，建议 core 出纯函数 |
| `statusFilterOf`（`:21`） | `TaskStatusFilterSet` → 单值 | ui-pure | 多选状态归一 |
| `todayStartMs` / `toggleMyDayValue`（`:86/94`） | 时间/值切换 | core | 日界在 Rust 侧统一（AGENTS 本地时区条款） |
| `nextRepeatAt` / `nthWeekdayInMonth` / `nextMonthlyNth`（`shared/repeat.ts:202/238/265`） | `(rule, fromMs)` → 下次时刻 | core | 重复引擎**唯一真值**；Rust `repeat` 引擎已存在（桌面只读展示）；GPUI 不得自行推进，只展示 core 返回值 |
| `repeatLabel` / `nextRepeatLabel` / `weekdayMaskLabel`（`:80/142/56`） | rule → 中文文案 | ui-pure | 文案与移动端同措辞 |
| `planNextRecurringInstance` / `subtasksToClone`（`shared/repeat-task.ts:21/48`） | task → 新实例计划 | core | 桌面仅用于「撤销时软删 clone」（`task-actions.ts:33` 内）；真值在 Rust 完成引擎 |
| `todayLoadMinutes` / `capacityStatus` / `formatMinutesShort` / `capacityHint`（`shared/capacity.ts:43/61/73/84`） | tasks/budget → 分钟/档/文案 | core（分档）+ ui-pure（文案） | 今日容量口径：未完成且 due 在今日的 duration 求和；档位 ok/tight/over/unknown 可纯函数化入 core |
| `snoozeRemindAt` / `snoozeReminder`（`shared/reminder-snooze.ts:32/52`） | 时刻/分钟 → 新时刻 | core | `max(remindAt,now)+minutes`；删旧建新由 core 事务保证；UI 只调命令 |
| `displayReminder` / `reminderClockLabel`（`shared/reminder-meta.ts:42/31`） | 多条提醒 → 代表条/时刻文案 | ui-pure | 取最早存活；过期态决定红色 |
| `dueBucketOf` / `dueBucketRepresentative`（`shared/kanban-group.ts:70/87`） | due → 桶 / 桶 → 代表时刻 | ui-pure | 桶边界按本地日；代表时刻=昨天/今天/今天+3/今天+14 的 18:00 |
| `kanbanColumns` / `kanbanColumnKey` / `primaryLabelId`（`:122/200/107`） | groupBy → 列定义 | ui-pure | 列顺序与「标签主列」规则；多标签卡只进主列 |
| `midpoint`（`shared/position.ts:4`） | prev/next → number | ui-pure | 拖拽落位；`position` 中值可能与 Rust 排序语义需同步（见风险） |
| `rescheduleDue`（`shared/reschedule-due.ts:21`） | `(origDue, targetDay)` → 新 due | core | 原为零点→目标日 18:00；否则保留时分秒；同日→null；批量改期/顺延共用 |
| `rolloverTargetDay` / `planRollover`（`shared/rollover-overdue.ts:24/33`） | preset/now → 目标日 / 计划 | core | 仅逾期未完成；无变化丢弃 |
| `batchDuePresetDate` / `batchSetDueDate` / `rolloverOverdueTasks`（`shared/batch-actions.ts:244/264/323`） | 批量 → 写 | core | 批量写应逐步下沉 core（当前 TS 逐条，Rust 可事务化） |
| `collectWeeklyReview`（`shared/weekly-review.ts:39`） | tasks/now → 三步桶 | core | 逾期/无日期/停滞（updated_at<now-7d）；与 `project_review_api` 同口径 |
| `collectTriageQueue` / `nextTriagePriority` / `projectKeyMap` / `formatTriageSummary`（`shared/triage.ts:29/23/36/46`） | tasks → 队列/优先级循环/键位/汇总 | core（队列）+ ui-pure（文案） | 队列快照口径必须与 Rust 排序一致 |
| `applySavedFilter`（`shared/saved-filter.ts:54`） | `(tasks, conditions, ctx)` → 过滤 | core | 十四键语义单一真值；Rust `saved_filter_api` 已有 Apply，桌面本地版需与它逐键对齐（**风险项**） |
| `parseConditions` / `buildConditions` / `toolbarToForm`（`shared/saved-filter-builder.ts:72/105/125`） | 条件 ↔ 表单 | ui-pure | 表单态与 DTO 的映射；坏 JSON 容错 |
| `parseQuickInput`（`shared/parse-quick-input.ts:94`） | `(raw,ctx)` → title+字段 | core | NLP 中文日期/重复/优先级/项目/标签/时长；已有向量表 `parse-quick-input-vectors.json` 可作 Rust 移植验收 |
| `templateDueDate` / `parseTemplatePayload`（`shared/template-apply.ts:48/23`） | offset/payload → due | core | 模板应用真值在 `template_api` |
| `taskTimeBlock` / `layoutTimeBlock` / `assignLanes`（`shared/time-block.ts:43/71/89`） | task/视角 → 块几何/车道 | ui-pure | 时间轴布局；跨日只画起点 |
| `resolveTimeslotMove` / `resolveTimeslotResize` / `timeslotDropPatch`（`shared/timeslot-drag.ts:85/119/147`） | 拖拽 → patch | ui-pure | 15 分钟吸附、DST 安全、三种落库；产出 patch 后走 core 命令 |
| `heatmapDateRange` / `heatLevel` / `layoutHeatmap`（`shared/heatmap.ts:14/37/73`） | 年/值 → 范围/档/格 | core（聚合）+ ui-pure（布局） | 日界与色阶 4 档；统计真值来自 `stats_aggregate` |
| `buildQuickViewCounts`（`shared/sidebar-counts.ts:25`） | 七路计数 → 归一 | core | 计数口径必须与 `todoTaskOverview` 完全一致 |
| `buildProjectTree` / `flattenProjectTree` / `collectDescendant*` / `parentFolderCandidates` / `buildFolderPathLabels` / `planProjectDrop`（`shared/project-tree.ts:123/159/177-259/320`） | projects → 树/防环/落位 | ui-pure | 树与防环是前端几何；落库仍是 `todoProjectUpdate(parent_uuid)` |
| `buildSubtaskTree` / `flattenSubtaskTree`（`shared/subtask-tree.ts:118/155`） | subtasks → 树/展平 | ui-pure | 缩进 14px，折叠态会话内 |
| `formatRelativeTime` / `formatDateTime` / `formatDuration`（`shared/time.ts:13/23/34`） | ms/分钟 → 文案 | ui-pure（或 core 文案） | 与移动端同措辞；`MM-dd`/`M月d日` 规则 15 天分界 |
| `describeActivity`（`shared/activity-format.ts:146`） | activity → 人话 | core | 字段/动作枚举翻译；活动数据来自 core |
| `formatReviewInterval` / `formatOverdueDays` / `formatLastReviewed`（`shared/project-review.ts:21/28/45`） | 周期/天数 → 文案 | ui-pure | 「今天到期/已逾期 N 天/从未回顾」 |
| `quickViewCreateDefaults` / `atViewDueHour` / `weekDefaultDueMs`（`shared/view-create-defaults.ts:42/23/30`） | view/now → 默认 due | ui-pure | 18:00 口径；周末锚周日 |
| `calendarTaskDateMs` / `rescheduleStartDate`（`shared/calendar-date-field.ts:28/54`） | task/field → ms | ui-pure | 缺失不回落；start 口径单独改期 |
| `resolveSidebarCollapsed`（`shared/sidebar-collapsed.ts:17`） | breakpoint+手动 → bool | ui-pure | 断点 1024 |
| `nextViewMode` / `VIEW_MODE_ORDER`（`shared/view-mode.ts:28`） | view → 下一档 | ui-pure | 循环顺序固定 |
| `listNavDirection` / `isListActivationKey`（`shared/list-keyboard.ts:10/16`） | key → 动作 | ui-pure | `j/k/Enter/Space`，兼容 IME composing |
| `consumeWheelStep` / `shiftYearMonth`（`shared/wheel-nav.ts:47/144`） | wheel 事件 → 步数 | ui-pure | 阈值 24px、冷却 150ms、前沿立即后沿补齐 |
| `createUndoStack` / `isUndoShortcut` / `undoToastText`（`shared/undo-stack.ts:31/58/68`） | — → 栈/判定/文案 | ui-pure | 容量 30、只撤不复；GPUI 用 `VecDeque` |
| `createDelayedRun`（`shared/undo-delete.ts:24`） | run/delay → cancel/flush | ui-pure | 延迟提交删除；进程退出即「未删」需在 Rust 侧语义确认（**风险项**） |
| `holidayAutoLabel` / `holidayMetaLines` 等（`shared/holiday-meta.ts:17-75`） | meta → 文案 | ui-pure | 与移动端同源同措辞 |
| `solarToLunar` / 节气 / 干支（`shared/lunar.ts:81`、`shared/almanac.ts:227-336`） | date → 农历/节气 | core 或 ui-pure | 与 Rust `holiday_api` 的农历表是否同源需确认（**风险项**）；节气算法量大，建议下沉 core 或复用 Rust 既有实现 |
| `formatYmd`（`shared/lunar.ts:111` re-export） | date → `yyyy-MM-dd` | ui-pure | 本地日键 |
| `renderMarkdown`（`shared/markdown-lite.tsx:113`） | text → 片段 | ui-pure（或 GPUI 富文本） | 无第三方依赖；GPUI 可用 `StyledText` 等价实现 |
| `isHelpShortcut` / `SHORTCUT_GROUPS`（`shared/shortcut-help.ts:27/31`） | event → bool / 清单 | ui-pure | `?` 帮助面板数据源 |
| `getDescPreview*`（`shared/desc-preview-pref.ts:22-55`） | — → 偏好 | ui-pure | 默认延迟 800ms |

**结论**：约 24 项应归 core（重复引擎、rollover、筛选器 Apply、四象限、周回顾、容量分档、模板、NLP 解析、统计聚合），约 30 项是 UI 纯几何/文案留 GPUI；**没有**任何一项应留在「壳层但含业务写语义」的灰区——凡是写库，一律命令化。

---

## §21 差异候选与风险（复刻前必须决策/验收）

1. **优先级色 vs 双强调色**：`PRIORITY_COLOR` 六档（`shared/constants.ts:20`）与 `TODO_ACCENT`、`primary` 三套并存；GPUI 必须建三层 token（模块色/主题色/优先级色），否则详情/日历/看板会串色。
2. **checkbox 形态不统一是有意的**：列表/详情/新建为 `rounded-[4px]` 方角（`task-list-view.tsx` TaskRow），日历行不用 checkbox（左色条），时间轴用块。复刻时不要统一成圆形。
3. **Radix 弹层 → GPUI 需要自建等价物**：菜单懒挂载（`context-menu.tsx:1-17`）、`Popover` 两段式（截止编辑器注释 `task-detail-drawer.tsx:1160-1180`）、嵌套 Popover 测量异常、`AlertDialog` 焦点归还导致新 Popover 自关（AGENTS 归档踩坑）。GPUI 需自建「锚定弹层 + 焦点哨兵 + 关闭原因上报」，不能只做一个 `PopupMenu`。
4. **拖拽库差异**：dnd-kit 的 `PointerSensor distance/delay`、`pointerWithin` 碰撞、`DragOverlay` 渲染是重要观感来源；GPUI 无等价物，需自写拖拽状态机（阈值 3/5/6px、长按 250ms、Esc 取消）。
5. **虚拟化 API 形态**：React 用 `useVirtualizer` + 绝对 top；GPUI 需自己算可见区间并 `scroll_to_item`。行高恒定（57/44/50/33）是这套实现的前提，**任何**「按内容自适应高度」的改动都会破坏滚动位置与键盘跳转。
6. **`localeCompare("zh-Hans-CN")` 标题排序**：JS 排序与 Rust `sort_by_key(String)` 结果不同（拼音 vs 码点）。要么 Rust 走 ICU/拼音索引，要么明确接受差异（当前无拼音依赖，风险偏高）。
7. **本地日界与 DST**：`rescheduleDue`/`resolveTimeslotMove` 都强调「按日历日推进」，Rust 侧须用 chrono Local 换算，禁止 `+86400000` 粗暴加毫秒；跨端测试需覆盖 3/11 月切换日。
8. **延迟删除的进程退出语义**：`createDelayedRun` 窗口内关闭应用 = 未删除（`shared/undo-delete.ts:1-10`）；GPUI 进程生命周期更长（无页面卸载回调），需要明确「退出时 flush 还是保留」——当前桌面行为是 `useEffect` 卸载 flush，GPUI 应对齐为「窗口关闭 flush」。
9. **`position` 中值策略**：`midpoint` 在两端都缺省时如何取值、浮点精度耗尽后是否重排（当前 TS 无重排逻辑）；Rust 后端若用整数 position，需要换算或改语义。
10. **分页/万行双通道**：`title` 排序退全量（`TASK_LIST_PAGE_SIZE=10000`）、其余走窗口；GPUI 若只实现一种会在 1 万条以上数据下卡顿或错序。上限条幅/进度线的计数来源（`listTotalQuery`）必须保留。
11. **重复任务派生行不在 TS 复刻**：`completeTask` 明确「next_instance 不追加，靠失效链带出」（`shared/task-actions.ts:33-108`）；GPUI 若自己也插一行会重复。
12. **撤销栈容量 30 + 只撤不复**：不要顺手加 redo（`shared/undo-stack.ts:1-10` 明确 YAGNI）；撤销后全量失效是当前口径，GPUI 可更精细但要先登记差异。
13. **tooltip 必须主题色底白字**（AGENTS 全局条）：手搓 Portal 提示不得用 `bg-popover`；GPUI 统一 `Tooltip` 封装。
14. **滚动条**：桌面全局 `index.css` 定制 10px 透明轨道主题色滑块；GPUI 无 webkit-scrollbar，需要自绘滚动条或接受系统原生（差异候选，需用户拍板）。
15. **满高容器不能嵌 ScrollArea**：多条注释（`timeline-panel.tsx:1-17`、`trash-page.tsx` 空态）记录了「ScrollArea 内 h-full 解析不到视口高度」；GPUI 用 `overflow_y_scroll` 时同样要注意 min-height 链，禁止套两层滚动容器。
16. **快捷键与输入法**：列表 j/k、分诊单键、`Ctrl+Z` 都要在 `isComposing` 时让位（`CalendarTaskRow` 有 `e.nativeEvent.isComposing` 判断）；GPUI 需读 IME 状态，否则中文输入会误触发。
17. **统计口径**：`stats_aggregate` 一次聚合、只读、不进同步白名单；热力图「当前年滚动 365 天 / 历史整年」与「周一/周三/周五 标签」是像素级规格（docs/04），GPUI 重画时必须保持 7×53 网格与色阶 4 档。
18. **农历/节气/节假日**：`shared/almanac.ts` 338 行是纯 JS 算法，与 Rust `holiday_api` 的表是否同源未确认；两端不一致会出现「桌面显示初五、手机显示初六」。→ 建议 core 出单一实现，壳层只渲染。
19. **附件/评论/关联的 id 驱动即改即存**：新建抽屉刻意不含这三块（`task-create-drawer.tsx:1-22`）；不要在 GPUI 新建流程里「补全」它们，否则草稿模式会被破坏（未落库无 id）。
20. **无 prettier / 手写样式**：TS 侧样式全靠 className 字符串，没有设计 token 文件；GPUI 必须自己建 `theme.rs`（尺寸/色/字阶/圆角）并从本表 §17 反推，否则逐处魔法值不可维护。
21. **右栏日历列表复用 `CalendarTaskRow`**：日志/日历/弹层三处共用，改行高会三处一起变（44px 是硬口径）；GPUI 应抽 `Row` 原语而不是复制三份。
22. **焦点与无障碍**：行 `role=button`、`aria-live` 播报位置、`aria-pressed` 分段钮、`aria-label` 数量庞大（本表已列关键项）；GPUI 无 ARIA，但需保留键盘可达与视觉焦点环（`focus-visible:ring-1 ring-inset`）。
23. **右键菜单内联确认**：归档/删除不收起菜单（AGENTS 硬口径），GPUI 菜单若用原生 `ContextMenu` 会强制关闭，需要自绘菜单层。
24. **性能预算**：菜单懒挂载把滚动 ScriptDuration 从 2049ms 降到 718ms（`context-menu.tsx:1-17`）；GPUI 复刻后仍应保留「关闭态零成本」结构——不要为每个行建常驻菜单实体。

---

## 附录 A 覆盖统计与复核命令

- desktop：27 源文件（1015/1345/2677/1635/1254/1113/1012/784/815/640/531/528/449/422/413/386/321/288/241×2/231/213/193/142/110/70/36 行）逐文件读。
- shared：104 文件（58 非测试 6713 行 + 46 测试 ≈ 5793 行）；导出清点命令：`for f in shared/*.ts shared/*.tsx; do grep -n '^export ' "$f"; done`。
- biz：7 文件（month-calendar/date-picker/picker-calendar/quick-date-options/empty-state/error-state/time-hm-select）；ui：32 原语按调用面抽查。
- 复核命令（全部只读）：
  - `grep -rn "queryKey:" apps/desktop-tauri/src/features/todo | sed 's/^/  /'`
  - `grep -rn "localStorage" apps/desktop-tauri/src/features/todo apps/desktop-tauri/src/hooks | sed 's/^/  /'`
  - `grep -rn "todoTask[A-Z]\|todoReminder\|todoSubtask\|todoProject" apps/desktop-tauri/src/features/todo | wc -l`
  - `cd apps/desktop-tauri && pnpm vitest run src/features/todo/shared`（移植前的 TS 基线）

## 附录 B 未确认点（≤5，复刻前需逐条确认）

1. `desktop/toolbar-menus.tsx:313-360` 视图单钮的「左键循环」具体事件绑定（`onClick`/`onPointerDown` 与右键抑制细节）未逐行核；行为已按 tooltip 文案与头注释记录。
2. `desktop/task-detail-drawer.tsx` 附件区与活动流的**起始行号**按区块区间 `:2290-2677` 估计（区块头未逐个 `grep -n`）；内容与命令已确认。
3. `biz/time-hm-select.tsx` 未逐行读（文件短，几何以 `h-8` 输入行口径记录，未取行号证据）。
4. `desktop/calendar-view.tsx:1243-1511` 的 `VirtualGroupedList` 内部滚动定位（`scrollToKey/scrollToToday`）未逐行核，只确认了对外 props 与「日头 33 / 行 44」几何。
5. 农历/节气算法（`shared/almanac.ts`、`shared/lunar.ts`）与 `orbit-core` `holiday_api` 的**数据源是否同源**未验证（属跨端一致性风险，已列 §21-18）。
