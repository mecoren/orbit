# 设计文档：GPUI 待办页底部悬浮快速添加 + 标题并入工具行

## 一、需求理解

把「全部任务」卡片头内的快速添加框改为待办页底部居中的半透明加号，悬浮/聚焦/有输入时左右对称展开为现有输入框；把整组标题信息移入「新建」所在页工具行，移除卡片头重复预览开关（详细见同目录 requirements.md）。

## 二、关键技术决策

1. **悬浮层承载位置**：在 `OrbitApp::todo_page` 的根 `page`（`relative flex flex_col flex_1`）末尾追加 `.absolute().left_0().right_0().bottom(px(16.)).flex().justify_center()` 容器（与现有 `batch_bar` 同款）。外层无 id/hover/click 不产生 hitbox，不阻挡列表点击；内容列（chips + 输入框）整体 `.occlude()`，该列范围内点击/滚轮不穿透到底部列表。`selected_ids` 非空时（批量条占底部居中）不渲染悬浮层。
2. **展开/回收规则**：纯函数 `state::quick_add_floating_expanded(hovered, has_input, has_tools, focused, popup_open) = hovered || has_input || has_tools || focused || popup_open`，放在 `state.rs` 便于 `pure_logic` 测试。
   - `has_input`：`quick_add` 输入值 `trim()` 非空；
   - `has_tools`：已通过右侧工具选定截止/提醒/优先级/项目（`qa_due / qa_priority / qa_project / qa_reminder` 任一为 Some），无文字输入也算有内容；
   - `focused`：`quick_add` 的 FocusHandle `.is_focused(window)`；
   - `popup_open`：仅快速添加自身工具栏菜单打开（`quick_add_menu_open`，由 `open_quick_add_menu` 置位并在关闭回调清零）或 `picker_target` 为 `QuickAddDue / QuickAddReminder`；详情预览等其它区域的菜单不参与判定。
   - 新增 `OrbitApp.quick_add_hovered` 字段，由悬浮盒 `.id("quick-add-floating").on_hover(...)` 更新并 `cx.notify()`；离开待办页时清零。
   - 快捷添加输入订阅增加 `InputEvent::Focus | InputEvent::Blur => cx.notify()`；`reset_quick_add` 清空后若输入框仍聚焦则 `window.blur(cx)`，满足提交/Esc 后失焦回收。
3. **左右对称展开动画**：复用 `gpui_kit::base::motion::transition`（键控值过渡，自动请求动画帧）：
   - `width = transition("quick-add-floating-width", expanded ? 400. : 32., motion::transition_slow(), window, cx)`；
   - 容器 `w(px(width)) h(px(32.)) overflow_hidden rounded(theme::radius_control())`；
   - 内层固定 400 宽输入内容与 32 宽加号都用 `.left(relative(0.5)).ml(px(-固定宽/2))` 绝对居中，因此容器变宽时从中心向左右等量露出/收起；
   - `progress = state::quick_add_reveal_progress(width, 32., 400.)`：展开内容 `opacity(progress)`，加号 `opacity(1 - progress)`；表面/描边透明度随 progress 从半透明过渡到不透明；
   - 减弱动效由 `motion::transition_slow()` 内部 `motion::duration` 归零直接落位。
4. **视觉规格**：
   - 收起：32×32，`radius_control()`（8），`bg(p.control.opacity(0.72))`、`border p.stroke.opacity(0.55)`、`icons::PLUS` 16px `p.muted.opacity(0.6)`、`motion::float_shadow_for(p.dark)`。
   - 展开：400×32，与现 `quick_add_input` 一致（`radius_control`、1px `p.stroke` 边、`p.control` 底、`pl 8 / pr 6 / gap 6`、图标 + 输入框 + 四工具 + 「添加」）。
5. **标题迁移**：把 `card_header` 左侧整组标题逻辑抽为 `selection_heading`（图标、`selection_label`、`count_pill`、已完成数 tooltip、Logbook 总数提示、关键词 pill、筛选 pill 及清除点击），放入 `page_bar` 左端、拖拽区之前；待办页左内边距取 `theme::list_inset()` 对齐列表。`card_header` 整体删除，各视图直接渲染 `today_strip`。
6. **看板分组入口**：`kanban_card` 的 `extra` 分组下拉抽为 `kanban_group_button`，在 `page_bar` 视图切换前按 `ViewMode::Kanban` 渲染，避免删除卡头后丢失入口。
7. **旧入口清理**：删除 `calendar_quick_add`、`logbook_quick_add_open` 与卡头 `todo-details` 预览开关；保留 `page_bar` 的 `details-toggle`。空态提示改为底部「＋」入口文案。保留 `quick-add-input` 无障碍 id。

## 三、实现步骤

1. 在 `prd/gpui-floating-quick-add/` 落盘需求/设计文档。
2. `state.rs` 新增 `quick_add_floating_expanded` / `quick_add_reveal_progress`；`tests/pure_logic.rs` 先补失败测试（真值表与进度边界）。
3. `app.rs`：新增 `quick_add_hovered`、移除 `logbook_quick_add_open`；输入订阅补 Focus/Blur 通知；`focus_quick_add` 去 Logbook 标志；`reset_quick_add` 失焦；Esc 分支清理。
4. `todo_page.rs`：抽 `selection_heading`；删 `card_header` / `calendar_quick_add` / `quick_add_input`；新增 `quick_add_box_content` 与 `floating_quick_add`；`todo_page` 挂载悬浮层；表格缓存分支持 `today_strip`。
5. 清理 `chrome.rs`（page_bar 标题 + 看板分组）、`cards.rs`（去 `todo-details`、改 today_strip 与文案）、`kanban_view.rs`、`matrix_view.rs`、`calendar_view.rs`（去顶部快加）。

## 四、边界与风险

- **焦点保持**：空输入但聚焦时按用户确认保持展开；仅在失焦且无输入/悬浮/弹层后回收，提交/Esc 主动 `window.blur` 以避免隐藏焦点继续吃输入。
- **菜单期间不回收**：工具菜单与根级日期选择器打开期间即使鼠标离开盒子也不回收，关闭后按状态自动回收。
- **缓存视图**：`page_bar` 与 `todo_page` 均挂在 `ChromeView` 缓存下，标题计数走派生行缓存；悬浮动画帧只重渲 TodoPage，不 notify 宿主，列表缓存不受逐帧影响。
- **点击穿透**：悬浮层外层全宽但无 hitbox；内容列 `.occlude()` 让 32/400 宽盒子与 chips 区域的点击不穿透到底部列表行，外层左右空白仍可正常点击列表。
- **无障碍/e2e**：保留 `quick-add-input` 节点；收起态输入仍在裁剪容器内渲染，UIA 仍可定位。
