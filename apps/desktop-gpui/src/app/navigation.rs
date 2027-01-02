//! 列表键盘导航、选中、排序/视图切换与主题/侧栏开关。
//!
//! 拆自 `app.rs`（R5）：仅移动实现，不改逻辑。

use gpui_kit::WindowBackgroundAppearance;

use super::*;

impl OrbitApp {
    /// 表格/其他视图行点击：与列表行同口径（Shift 区间、Ctrl 切换、普通点击开详情）。
    pub fn row_click(
        &mut self,
        id: i64,
        shift: bool,
        control: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if shift {
            self.select_range(id, cx);
        } else if control || !self.selected_ids.is_empty() {
            // 多选态下普通点击 = 切换勾选（Tauri task-list/table-view 同口径），
            // 不因误触退出多选并弹详情。
            self.toggle_selected(id, cx);
        } else {
            self.selected_ids.clear();
            self.selection_anchor = Some(id);
            self.select_task(id, window, cx);
        }
        // 表格行多选/光标由 TableView 自持，点击后同步一次（列表视图无额外成本）。
        self.sync_views(cx);
    }
    /// 多选：Shift+点击从最近一次勾选锚点到当前行的区间（替换现有选区，可反复改选）。
    pub(super) fn select_range(&mut self, id: i64, cx: &mut Context<Self>) {
        let nav = self.nav_index();
        // 无有效选区时锚点回落到当前行（等价于只选中这一行）。
        let anchor = if self.selected_ids.is_empty() {
            id
        } else {
            self.selection_anchor.or(self.cursor).unwrap_or(id)
        };
        let (Some(a), Some(b)) = (nav.order.get(&anchor).copied(), nav.order.get(&id).copied())
        else {
            self.selected_ids.clear();
            self.selected_ids.insert(id);
            self.cursor = Some(id);
            cx.notify();
            return;
        };
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        self.selected_ids.clear();
        for value in &nav.ids[low..=high] {
            self.selected_ids.insert(*value);
        }
        self.cursor = Some(id);
        cx.notify();
    }
    /// 是否有页内瞬态弹层独占前台（帮助/搜索/命令面板/日期选择/各业务抽屉）。
    ///
    /// 根层据此遮蔽全局快捷键与列表导航，避免弹层上叠出新建抽屉/切页/二次搜索；
    /// Esc 仍放行给根层统一的关闭链。
    pub(super) fn page_overlay_open(&self, cx: &Context<Self>) -> bool {
        self.help_open
            || self.picker_target.is_some()
            || self
                .detail_view
                .as_ref()
                .is_some_and(|view| view.read(cx).date_picker_open(cx))
            || self.comment_target.is_some()
            || self.edit_project.is_some()
            || self
                .search_overlay
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .command_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .create_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .plan_day_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .label_manager_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .saved_filter_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .review_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .triage_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
            || self
                .weekly_review_view
                .as_ref()
                .is_some_and(|view| view.read(cx).is_open())
    }

    /// 关闭当前最上层页内瞬态弹层（Esc 统一入口）；无弹层返回 false。
    ///
    /// 必须在列表键盘导航之前执行：否则待办页根焦点按 Esc 会被列表导航先吞掉，
    /// 只清选中而不关弹层（R59 UI 审计）。确认/菜单/listbox 由各自焦点链处理。
    pub(super) fn dismiss_page_overlay_on_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.help_open {
            self.close_help(cx);
            return true;
        }
        if let Some(view) = self.search_overlay.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |overlay, cx| overlay.close(window, cx));
            return true;
        }
        if let Some(view) = self.command_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |palette, cx| palette.close(cx));
            return true;
        }
        if self
            .detail_view
            .as_ref()
            .is_some_and(|view| view.read(cx).date_picker_open(cx))
        {
            if let Some(view) = self.detail_view.clone() {
                view.update(cx, |detail, cx| detail.cancel_date_picker(cx));
            }
            return true;
        }
        if self
            .saved_filter_view
            .as_ref()
            .is_some_and(|view| view.read(cx).date_picker_open(cx))
        {
            if let Some(view) = self.saved_filter_view.clone() {
                view.update(cx, |dialog, cx| dialog.cancel_date_picker(cx));
            }
            return true;
        }
        if self.picker_target.is_some() {
            self.picker_target = None;
            self.date_picker.update(cx, |picker, cx| picker.cancel(cx));
            return true;
        }
        if self.comment_target.is_some() {
            self.close_comment(cx);
            return true;
        }
        if self.edit_project.is_some() {
            self.close_project_edit(cx);
            return true;
        }
        if let Some(view) = self.triage_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |dialog, cx| dialog.close(cx));
            return true;
        }
        if let Some(view) = self.review_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |center, cx| center.close(cx));
            return true;
        }
        if let Some(view) = self.weekly_review_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |dialog, cx| dialog.close(cx));
            return true;
        }
        if let Some(view) = self.plan_day_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |dialog, cx| dialog.close(cx));
            return true;
        }
        if let Some(view) = self.label_manager_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |manager, cx| manager.close(cx));
            return true;
        }
        if let Some(view) = self.saved_filter_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |dialog, cx| dialog.close(cx));
            return true;
        }
        if let Some(view) = self.create_view.clone()
            && view.read(cx).is_open()
        {
            view.update(cx, |drawer, cx| drawer.request_close(window, cx));
            return true;
        }
        false
    }

    /// 弹层关闭后归还根焦点（仅当没有其它弹层/确认占用前台）。
    pub(super) fn restore_root_focus_if_free(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm.is_none() && !self.page_overlay_open(cx) {
            window.focus(&self.focus, cx);
        }
    }

    /// 键盘导航是否可用：焦点在文本输入里时让位给输入法/编辑。
    pub(super) fn keyboard_nav_ok(&self, window: &Window, cx: &Context<Self>) -> bool {
        let Some(focused) = window.focused(cx) else {
            return true;
        };
        let inputs = [
            &self.password,
            &self.search,
            &self.quick_add,
            &self.new_project,
            &self.detail_title,
            &self.capacity_input,
            &self.components_filter,
        ];
        if inputs
            .iter()
            .any(|input| input.read(cx).focus_handle(cx) == focused)
        {
            return false;
        }
        if self.detail_desc.read(cx).focus_handle(cx) == focused {
            return false;
        }
        // 详情内嵌输入框（标题/描述草稿、子任务、评论、标签、关联、提醒、重复、
        // 日期选择器）由 DetailDrawer 自持实体，逐个对比焦点句柄。
        if self
            .detail_view
            .as_ref()
            .is_some_and(|view| view.read(cx).has_text_focus(window, cx))
        {
            return false;
        }
        true
    }
    /// 焦点是否在任一文本输入（含详情/新建内部输入）：Ctrl+Z 归字段级撤销，
    /// 根层不抢（否则会触发「撤销上一次删除」并吞掉输入框的 undo）。
    pub(super) fn text_field_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        if !self.keyboard_nav_ok(window, cx) {
            return true;
        }
        if self
            .detail_view
            .as_ref()
            .is_some_and(|view| view.read(cx).has_text_focus(window, cx))
        {
            return true;
        }
        self.create_view
            .as_ref()
            .is_some_and(|view| view.read(cx).has_text_focus(window, cx))
            || self.settings_view.read(cx).has_text_focus(window, cx)
    }
    /// j/k 光标在当前可见任务间移动（分组头不占光标位）。
    pub(super) fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let nav = self.nav_index();
        if nav.ids.is_empty() {
            return;
        }
        let current = self
            .cursor
            .and_then(|cursor| nav.order.get(&cursor).copied());
        let Some(next) = logic::next_cursor_index(current, nav.ids.len(), delta) else {
            return;
        };
        self.cursor = Some(nav.ids[next]);
        self.scroll_cursor_into_view();
        self.scroll_table_cursor(cx);
        cx.notify();
    }
    /// 键盘光标滚进视野（虚拟列表按行索引，含分组头行）。
    pub(super) fn scroll_cursor_into_view(&self) {
        let Some(cursor) = self.cursor else {
            return;
        };
        let nav = self.nav_index();
        if let Some(index) = nav.row.get(&cursor).copied() {
            self.list_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }
    /// 表格视图的光标滚动（列表滚动条归 `scroll_cursor_into_view`；
    /// 表格是独立虚拟列表实体，按自己的行索引定位）。
    pub(super) fn scroll_table_cursor(&self, cx: &mut Context<Self>) {
        if self.prefs.view_mode == ViewMode::Table
            && let (Some(view), Some(cursor)) = (self.table_view.clone(), self.cursor)
        {
            view.update(cx, |view, _cx| view.scroll_to_task(cursor));
        }
    }
    /// Home / End：光标跳到可见任务首/末。
    pub(super) fn cursor_to_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        let nav = self.nav_index();
        let Some(id) = (if end { nav.ids.last() } else { nav.ids.first() }).copied() else {
            return;
        };
        self.cursor = Some(id);
        self.scroll_cursor_into_view();
        self.scroll_table_cursor(cx);
        cx.notify();
    }
    /// 键盘动作：Enter 打开详情 / Space·x 勾选 / Delete 删除（带 5 秒撤销）。
    pub(super) fn keyboard_nav_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let moved = match key {
            "j" | "down" => {
                self.move_cursor(1, cx);
                true
            }
            "k" | "up" => {
                self.move_cursor(-1, cx);
                true
            }
            "pagedown" => {
                self.move_cursor(10, cx);
                true
            }
            "pageup" => {
                self.move_cursor(-10, cx);
                true
            }
            "home" => {
                self.cursor_to_edge(false, cx);
                true
            }
            "end" => {
                self.cursor_to_edge(true, cx);
                true
            }
            _ => self.keyboard_act(key, window, cx),
        };
        // Shift + 方向键 = 连选（每步把光标行并入多选）。
        if shift
            && moved
            && let Some(cursor) = self.cursor
        {
            self.selected_ids.insert(cursor);
            cx.notify();
        }
        moved
    }
    pub(super) fn keyboard_act(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A8：Esc 清空多选不要求先有光标（看板首次点击可能只设选中）。
        if key == "escape" {
            self.cursor = None;
            self.selected_ids.clear();
            self.sync_views(cx);
            cx.notify();
            return true;
        }
        let Some(id) = self.cursor else {
            return false;
        };
        match key {
            "enter" | "space" => {
                // Tauri list-keyboard 同口径：Enter / Space 都打开详情，
                // 完成切换走勾选框或 x。
                self.select_task(id, window, cx);
                true
            }
            "x" => {
                self.toggle_selected(id, cx);
                true
            }
            "delete" | "backspace" => {
                if self.selected_ids.is_empty() {
                    self.delete_task(id, cx);
                } else {
                    self.request_batch_delete(cx);
                }
                true
            }
            "escape" => {
                // 已在函数入口处理（A8：无光标也可清空）。
                false
            }
            _ => false,
        }
    }
    /// 选中任务：展开右侧独立任务预览块；再次点击同一任务收回预览块。
    pub(super) fn select_task(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if logic::detail_click_action(self.selected_task, self.details_open, id)
            == logic::DetailClickAction::Collapse
        {
            self.dismiss_details(cx);
            return;
        }
        self.selected_task = Some(id);
        self.details_open = true;
        self.note_recent_task(id);
        self.ensure_detail_view(window, cx);
        if let (Some(pool), Some(view)) = (self.db.clone(), self.detail_view.clone()) {
            view.update(cx, |drawer, cx| drawer.open(pool, id, window, cx));
        }
        cx.notify();
    }
    /// 收回任务预览块：清空选中、关闭面板并释放详情组件内数据。
    pub(super) fn dismiss_details(&mut self, cx: &mut Context<Self>) {
        self.selected_task = None;
        self.details_open = false;
        if let Some(view) = self.detail_view.clone() {
            view.update(cx, |drawer, cx| drawer.close_silent(cx));
        }
        cx.notify();
    }
    /// 切换到快捷视图（侧栏与命令面板共用）：清保存筛选器、回待办页、收起详情并同步视图。
    pub(super) fn select_quick_view(&mut self, view: QuickView, cx: &mut Context<Self>) {
        self.selection = Selection::QuickView(view);
        self.remember_selection();
        self.active_filter = None;
        self.page = Page::Todo;
        self.dismiss_details(cx);
        self.sync_views(cx);
        cx.notify();
    }
    /// 搜索命中：总是打开详情（不按 toggle 语义）。
    pub fn reveal_task(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Todo;
        self.selected_task = Some(id);
        self.details_open = true;
        self.note_recent_task(id);
        self.ensure_detail_view(window, cx);
        if let (Some(pool), Some(view)) = (self.db.clone(), self.detail_view.clone()) {
            view.update(cx, |drawer, cx| drawer.open(pool, id, window, cx));
        }
        cx.notify();
    }
    /// 记录最近打开的任务（命令面板「最近任务」组；去重、最多 5 条）。
    pub(super) fn note_recent_task(&mut self, id: i64) {
        self.recent_task_ids.retain(|existing| *existing != id);
        self.recent_task_ids.insert(0, id);
        self.recent_task_ids.truncate(5);
    }
    /// 把最近任务 id 解析成标题（快照里已删除/不可见的任务跳过）。
    ///
    /// 会话内最近打开优先；不足 5 条时按 `updated_at` 降序补全（Tauri 命令面板
    /// 每次打开取全库最近 5 条同语义，首次启动也有内容）。
    pub(super) fn recent_tasks(&self) -> Vec<RecentTask> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut out: Vec<RecentTask> = self
            .recent_task_ids
            .iter()
            .filter_map(|id| {
                snapshot
                    .task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .map(|task| RecentTask {
                        id: *id,
                        title: task.title.clone(),
                    })
            })
            .collect();
        if out.len() < 5 {
            // P1 审计：补全池按 snapshot_rev 缓存（一次线性取前 5），不再每次打开
            // 命令面板都对全表排序。
            let cached = self
                .recent_pool_cache
                .borrow()
                .as_ref()
                .filter(|(rev, _)| *rev == self.snapshot_rev)
                .map(|(_, pool)| pool.clone());
            let pool = if let Some(pool) = cached {
                pool
            } else {
                let mut top: Vec<(i64, i64, String)> = Vec::with_capacity(6);
                for task in &snapshot.tasks {
                    let position = top
                        .iter()
                        .position(|(_, updated, _)| task.updated_at > *updated)
                        .unwrap_or(top.len());
                    if position < 5 {
                        top.insert(position, (task.id, task.updated_at, task.title.clone()));
                        top.truncate(5);
                    }
                }
                let pool: Vec<(i64, String)> =
                    top.into_iter().map(|(id, _, title)| (id, title)).collect();
                *self.recent_pool_cache.borrow_mut() = Some((self.snapshot_rev, pool.clone()));
                pool
            };
            for (id, title) in pool {
                if out.len() >= 5 {
                    break;
                }
                if !self.recent_task_ids.contains(&id) && !out.iter().any(|recent| recent.id == id)
                {
                    out.push(RecentTask { id, title });
                }
            }
        }
        out
    }
    pub(super) fn set_theme_mode(
        &mut self,
        mode: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dark = match mode {
            "dark" => true,
            "light" => false,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        self.theme_mode = mode.to_string();
        self.dark = dark;
        settings::save_theme_mode(mode);
        theme::apply(dark, Some(window), cx);
        // Tauri `use-mica-effect` 同口径：暗色关闭 Mica（发灰会压低对比度）、
        // 亮色恢复；高对比度与验收用 Opaque 模式不参与切换。
        if !theme::high_contrast() && std::env::var_os("ORBIT_OPAQUE_WINDOW").is_none() {
            window.set_background_appearance(if dark {
                WindowBackgroundAppearance::Opaque
            } else {
                WindowBackgroundAppearance::MicaBackdrop
            });
        }
        self.stats_view.update(cx, |page, cx| {
            page.set_palette(dark);
            cx.notify();
        });
        // 标题栏切主题时设置页可能正处于打开状态：同步刷新其 segmented 选中项。
        self.settings_view.update(cx, |page, cx| page.refresh(cx));
        cx.notify();
    }
    pub(super) fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 一键切亮暗：按当前生效外观直接取反，避免三态循环里
        // system → light 与当前画面一致导致「第一次点击没反应」。
        let mode = settings::toggled_theme_mode(self.dark);
        self.set_theme_mode(mode, window, cx);
    }
    /// 切页：所有入口（页签/侧栏/状态栏/快捷键/命令面板）统一走这里，
    /// 方向 + 序号驱动 250ms 入场；页签点击与侧栏/快捷键不再两种观感。
    pub(super) fn switch_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.view_options_open = false;
        if self.page == page {
            return;
        }
        let old = Page::ALL
            .iter()
            .position(|candidate| *candidate == self.page)
            .unwrap_or(0) as f32;
        let new = Page::ALL
            .iter()
            .position(|candidate| *candidate == page)
            .unwrap_or(0) as f32;
        self.page_dir = if new >= old { 1. } else { -1. };
        self.page_seq += 1;
        // 首帧呈现前先挂在满位移；paint 探针确认呈现后由 render 重锚时钟。
        self.page_pending = true;
        self.page_presented.set(false);
        self.page_switched = std::time::Instant::now();
        let previous = self.page;
        self.page = page;
        if page == Page::Trash && !self.trash_loaded {
            self.refresh_trash(cx);
        }
        if page != Page::Todo {
            self.selected_task = None;
            self.details_open = false;
            // 离开待办页后悬浮快速添加被卸载，不会收到 on_hover(false)；
            // 清掉悬停态避免返回时误展开。
            self.quick_add_hovered = false;
            // 离开待办页：关闭详情并释放附件缩略图/输入态（返回时按需重开）。
            if previous == Page::Todo
                && let Some(view) = self.detail_view.clone()
            {
                view.update(cx, |view, cx| view.close_silent(cx));
            }
        }
        // 离开统计/设置页：释放聚合与长列表（进入时懒加载重拉）。
        if previous == Page::Stats && page != Page::Stats {
            self.stats_loaded = false;
            let view = self.stats_view.clone();
            view.update(cx, |view, cx| view.clear(cx));
        }
        if previous == Page::Settings && page != Page::Settings {
            let view = self.settings_view.clone();
            view.update(cx, |view, _cx| view.release_lists());
        }
        cx.notify();
    }
    /// 打开 Arke 视图选项浮层：焦点复位到当前布局档，并把键盘焦点收进浮层。
    pub(super) fn open_view_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view_options_focus_idx = ViewMode::ALL
            .iter()
            .position(|mode| *mode == self.prefs.view_mode)
            .unwrap_or(0);
        self.view_options_open = true;
        self.view_options_leaving = false;
        self.view_options_keyboard = false;
        self.view_options_seq = self.view_options_seq.wrapping_add(1);
        window.focus(&self.view_options_focus, cx);
        cx.notify();
    }
    /// 收起视图选项浮层并把键盘焦点归还根节点（恢复全局快捷键）。
    ///
    /// Arke `EXIT` 档：非减弱动效时保留 120ms 退场淡出（`view_options_leaving`），
    /// 期间真实状态已关闭（键位/focus 立即归还），仅绘制残影。
    pub(super) fn close_view_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.view_options_open {
            return;
        }
        self.view_options_open = false;
        if !crate::theme::reduced_motion() {
            self.view_options_leaving = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(120))
                    .await;
                this.update(cx, |this, cx| {
                    if this.view_options_leaving {
                        this.view_options_leaving = false;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }
    /// 激活视图选项浮层的第 `index` 个键盘槽位（与鼠标点击同一条状态路径）。
    ///
    /// 顺序：布局 0..=4（选后收起）→ 密度 5..=7（保持展开）→
    /// 隐藏已完成 8 → 显示详情面板 9（保持展开便于连调）。
    pub(super) fn activate_view_option(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.view_options_focus_idx = index.min(logic::VIEW_OPTIONS_FOCUS_COUNT - 1);
        match index {
            0..=4 => {
                self.set_view_mode(ViewMode::ALL[index], cx);
                self.close_view_options(window, cx);
            }
            5..=7 => {
                let density = [
                    theme::Density::Compact,
                    theme::Density::Standard,
                    theme::Density::Spacious,
                ][index - 5];
                self.set_density(density, cx);
            }
            8 => self.toggle_hide_done(cx),
            9 => {
                self.details_open = !self.details_open;
                cx.notify();
            }
            _ => {}
        }
    }
    pub(super) fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        if self.prefs.view_mode != mode {
            let from = ViewMode::ALL
                .iter()
                .position(|item| *item == self.prefs.view_mode)
                .unwrap_or(0);
            let to = ViewMode::ALL
                .iter()
                .position(|item| *item == mode)
                .unwrap_or(0);
            self.view_switch_dir = motion::MotionDirection::from_ranks(from, to);
            self.view_switch_seq = self.view_switch_seq.wrapping_add(1);
            // 切主视图后不继承日历上一次翻页方向，避免切回日历时重播横移。
            self.calendar_reveal_dir = 0.;
        }
        self.prefs.view_mode = mode;
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }
    /// 指定界面密度（视图选项浮层/设置页共用），即时落盘并重排几何。
    pub(super) fn set_density(&mut self, next: theme::Density, cx: &mut Context<Self>) {
        if theme::density() == next {
            return;
        }
        theme::set_density(next);
        let mut settings = settings::load();
        settings.density = next;
        settings::save_debounced(&settings);
        *self.rows_cache.borrow_mut() = None;
        self.release_task_view_caches();
        self.sync_views(cx);
        cx.notify();
    }
    /// 命令面板循环切换界面密度（紧凑 → 标准 → 宽松 → 紧凑），即时落盘并重排几何。
    pub(super) fn cycle_density(&mut self, cx: &mut Context<Self>) {
        let next = theme::density().next();
        theme::set_density(next);
        let mut settings = settings::load();
        settings.density = next;
        settings::save_debounced(&settings);
        *self.rows_cache.borrow_mut() = None;
        self.release_task_view_caches();
        self.sync_views(cx);
        self.push_toast(
            format!("界面密度：{}", next.label()),
            crate::ui::toast::ToastKind::Info,
            cx,
        );
        cx.notify();
    }
    /// 命令面板切换「减弱动态效果」：按当前生效值取反并写入本机设置，即时作用于全局动效。
    pub(super) fn toggle_reduce_motion(&mut self, cx: &mut Context<Self>) {
        let next = !theme::reduced_motion();
        theme::set_reduced_motion_override(Some(next));
        cx.set_reduce_motion(theme::reduced_motion());
        let mut settings = settings::load();
        settings.reduce_motion = Some(next);
        settings::save_debounced(&settings);
        self.push_toast(
            if next {
                "已开启减弱动态效果"
            } else {
                "已关闭减弱动态效果"
            },
            crate::ui::toast::ToastKind::Info,
            cx,
        );
        cx.notify();
    }
    /// 命令面板「快捷键面板」：与 `?` 同源切换快捷键帮助浮层（开/关都播过渡）。
    pub(super) fn toggle_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.help_open {
            self.close_help(cx);
        } else {
            self.open_help(window, cx);
        }
    }
    /// 命令面板「完成历史」：切到待办页的已完成快捷视图（Logbook 表格账本）。
    pub(super) fn open_logbook(&mut self, cx: &mut Context<Self>) {
        self.selection = Selection::QuickView(QuickView::Done);
        self.remember_selection();
        self.active_filter = None;
        self.page = Page::Todo;
        self.dismiss_details(cx);
        self.sync_views(cx);
        cx.notify();
    }
    /// 命令面板「清除列表筛选」：重置已应用筛选器、状态/优先级/标签工具栏筛选与 Logbook 过滤。
    ///
    /// 只清筛选不改视图/排序/关键词；无筛选可清时仍保持幂等并提示。
    pub(super) fn clear_list_filters(&mut self, cx: &mut Context<Self>) {
        let had_filters = self.active_filter.is_some()
            || self.status_filter != 0
            || self.priority_filter.is_some()
            || self.label_filter.is_some()
            || self.logbook_filters_active();
        self.active_filter = None;
        self.status_filter = 0;
        self.priority_filter = None;
        self.label_filter = None;
        self.logbook_range = logic::LogbookRange::All;
        self.logbook_project = logic::LogbookProject::All;
        *self.rows_cache.borrow_mut() = None;
        self.sync_views(cx);
        self.push_toast(
            if had_filters {
                "已清除列表筛选"
            } else {
                "当前没有生效的筛选"
            },
            crate::ui::toast::ToastKind::Info,
            cx,
        );
        cx.notify();
    }
    /// 指定排序键（页签栏「⋯」菜单里的六档单选；与 React SortMenu 同语义）。
    pub(super) fn set_sort_key(&mut self, key: SortKey, cx: &mut Context<Self>) {
        self.prefs.sort_key = key;
        self.prefs.sort_dir = None;
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }
    pub(super) fn toggle_sort_dir(&mut self, cx: &mut Context<Self>) {
        self.prefs.sort_dir = Some(self.prefs.effective_sort_dir().toggled());
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }
    /// 表头点列（表格视图）：同列再点切方向，换列走默认方向。
    pub fn set_sort_public(&mut self, key: &str, cx: &mut Context<Self>) {
        let key = SortKey::from_key(key);
        if self.prefs.sort_key == key {
            self.toggle_sort_dir(cx);
        } else {
            self.set_sort_key(key, cx);
        }
    }
    /// 表格排序下拉：只换排序键，不改方向（与点击列头的「同列切方向」区分）。
    pub fn set_sort_key_public(&mut self, key: &str, cx: &mut Context<Self>) {
        self.set_sort_key(SortKey::from_key(key), cx);
    }
    /// 表格列布局（宽度/顺序/隐藏列）由表格视图回写；只落盘，页内视图已自更新。
    pub fn set_table_layout(
        &mut self,
        widths: Vec<f32>,
        order: Vec<String>,
        hidden: Vec<String>,
        _cx: &mut Context<Self>,
    ) {
        self.prefs.table_column_widths = Some(widths);
        self.prefs.table_column_order = Some(order);
        self.prefs.table_hidden_columns = Some(hidden);
        self.prefs.save();
    }
    pub(super) fn toggle_hide_done(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.selection.quick_view(),
            Some(QuickView::Done) | Some(QuickView::Planned)
        ) {
            return;
        }
        self.prefs.hide_done = !self.prefs.hide_done;
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }
    /// 持久化列表分段/项目树折叠集合（本机视图态，300ms 去抖写盘）。
    pub(super) fn persist_collapsible_state(&self) {
        let mut settings = settings::load();
        settings.collapsed_sections = self.collapsed.iter().cloned().collect();
        settings.collapsed_projects = self.collapsed_projects.iter().copied().collect();
        settings::save_debounced(&settings);
    }
    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let collapsed = self.prefs.sidebar_collapsed.unwrap_or(false);
        self.prefs.sidebar_collapsed = Some(!collapsed);
        self.prefs.save();
        // Argus `layout.rs:142-147`：侧栏宽度无过渡（即时切换），只有导航
        // 指示条自己滑动；内容在下一帧按新宽度重排。
        cx.notify();
    }
}
