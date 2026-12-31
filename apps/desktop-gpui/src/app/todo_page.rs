//! 待办页外框：标题组、今日条、底部悬浮快速添加与页面骨架。
//!
//! 拆自 `app.rs`（R5）：列表/看板/表格/日历/四象限由各自模块渲染。

use super::*;

impl OrbitApp {
    pub(super) fn todo_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // P2 审计：表格行模型缓存了逾期/我的一天标记，跨过下一条截止或跨日
        // 时需要补一次数据同步；数据没变时 sync_views 只重设选中（Rc 判重）。
        if self.prefs.view_mode == ViewMode::Table {
            let today_zero = date_utils::start_of_day(self.now_ms());
            // 先把逾期边界检查跑一遍（行缓存命中时 O(1)）。
            let _ = self.visible_rows();
            let synced = (self.overdue_gen.get(), today_zero);
            if self.table_synced.get() != synced {
                self.sync_views(cx);
                self.table_synced.set(synced);
            }
            // 右键行描边：表格为 `.cached` 子视图，宿主上下文变化需显式失效。
            if self.table_context_seen.replace(self.context_row) != self.context_row
                && let Some(view) = self.table_view.clone()
            {
                view.update(cx, |_, cx| cx.notify());
            }
        }
        let p = Palette::current(cx);
        // 右侧任务预览块已拆到壳层（`detail_pane::todo_surface`）与纸面并排，
        // 这里只负责列表/表格/看板/日历/矩阵主体本身。
        let body = div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.todo_card(&p, window, cx));

        let mut page = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full();
        // 装载上限命中：明确告知只显示前 N 条（不静默截断）。
        if self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.tasks_truncated)
        {
            let limit = crate::service::SNAPSHOT_TASK_LIMIT;
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.accent.opacity(0.35))
                    .bg(p.accent.opacity(0.06))
                    .child(widgets::glyph(icons::INFO, 14.).text_color(p.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .child(format!(
                                "任务超过 {limit} 条：当前视图只加载前 {limit} 条，请归档或清理已完成任务"
                            )),
                    ),
            );
        }
        if let Some(error) = self.reload_error.clone() {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.danger.opacity(0.35))
                    .bg(p.danger.opacity(0.06))
                    .child(widgets::glyph(icons::INFO, 14.).text_color(p.danger))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.danger)
                            .child(error),
                    )
                    .child(
                        widgets::button_small(
                            &p,
                            "reload-retry",
                            "重试",
                            widgets::ButtonKind::Secondary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.reload_error = None;
                                this.reload(cx);
                                cx.notify();
                            },
                        )),
                    ),
            );
        }
        page = page.child(body);
        if let Some(bar) = self.batch_bar(&p, cx) {
            page = page.child(bar);
        }
        // 底部居中悬浮快速添加：多选批量条占用底部居中时让位隐藏，避免重叠。
        if self.selected_ids.is_empty() {
            page = page.child(self.floating_quick_add(&p, window, cx));
        }
        // A16/P3：时间轴首屏定位必须在布局完成后补一次——构造函数里的
        // set_offset 会被 ScrollHandle 按 max_offset=0 钳成 0。
        // 调度点放在卡片构建之后：本帧时间轴确实上屏（gen 变化）才排下一帧，
        // 装载期（卡片未构建）不空耗重试。
        if self.timeline_pending_scroll.get()
            && self.prefs.view_mode == ViewMode::Calendar
            && self.calendar_sub_mode == CalendarSubMode::Timeline
            && self.timeline_rendered_gen.get() != self.timeline_scroll_scheduled_gen.get()
        {
            self.timeline_scroll_scheduled_gen
                .set(self.timeline_rendered_gen.get());
            let this = cx.entity().downgrade();
            window.on_next_frame(move |_window, cx| {
                this.update(cx, |this, cx| {
                    if this.timeline_pending_scroll.get() {
                        this.apply_timeline_scroll(cx);
                    }
                })
                .ok();
            });
        }
        page.into_any_element()
    }
    pub(super) fn todo_card(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card =
            match self.prefs.view_mode {
                ViewMode::List => self.list_card(p, window, cx),
                ViewMode::Table => {
                    if let Some(view) = self.table_view.clone() {
                        widgets::sheet()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(self.today_strip(p, cx))
                            .child(
                                // 缓存边界：表格滚动（TableView 自通知）只重绘表格子树；
                                // 侧栏滚动等宿主帧直接复用表格的 prepaint/paint。
                                div().flex_1().min_h_0().w_full().flex().flex_col().child(
                                    view.cached(gpui::StyleRefinement::default().size_full()),
                                ),
                            )
                            .into_any_element()
                    } else {
                        self.table_card(p, cx)
                    }
                }
                ViewMode::Kanban => self.kanban_card(p, cx),
                ViewMode::Calendar => self.calendar_card(p, window, cx),
                ViewMode::Matrix => self.matrix_card(p, cx),
            };
        let seq = self.view_switch_seq;
        let direction = self.view_switch_dir;
        if seq == 0 || theme::reduced_motion() {
            return card;
        }
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .child(card)
            .with_animation(
                ("view-switch", seq),
                // R74：弹簧只取一次（线性时钟 + 闭包内 spring_progress），
                // 不再给 Animation 挂 spring_ease（二次套用会压到 ~150ms 空转）。
                motion::spring_animation(motion::SPRING_MS),
                move |panel, delta| {
                    let progress = motion::spring_progress(delta);
                    // 只做方向轻横移与轻微落位，不把整卡压到 25% 不透明度（旧版整页闪动根因）。
                    panel
                        .left(px(motion::slide_only_offset(
                            direction.sign(),
                            progress,
                            motion::VIEW_SLIDE_PX,
                        )))
                        .top(px((1. - progress.clamp(0., 1.)) * 4.))
                },
            )
            .into_any_element()
    }
    /// 今日容量预算：回车/失焦解析（空 = 清除）并落盘 settings.json。
    pub(super) fn commit_capacity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.capacity_input.read(cx).value().trim().to_string();
        let parsed = if raw.is_empty() {
            None
        } else {
            raw.parse::<i64>().ok().filter(|value| *value > 0)
        };
        if !raw.is_empty() && parsed.is_none() {
            // 非法输入回到「未设」显示，避免留下无法解析的文本。
            self.capacity_input
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        if self.capacity_minutes != parsed {
            self.capacity_minutes = parsed;
            let mut settings = settings::load();
            settings.capacity_minutes = parsed;
            settings::save_debounced(&settings);
        }
        cx.notify();
    }
    /// 今日条（Tauri `today-strip.tsx`）：今日已达成 / 今日已排（含容量预算编辑）；
    /// 三项都空时隐藏。
    pub(super) fn today_strip(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.snapshot.is_none() {
            return div().into_any_element();
        }
        let stats = self.stats();
        let done = stats.today_done;
        let planned = stats.today_planned_minutes.max(0);
        let budget = self.capacity_minutes;
        if done == 0 && planned == 0 && budget.is_none() {
            return div().into_any_element();
        }
        let (level, _) = logic::capacity_status(planned, budget);
        let capacity_color = match level {
            logic::CapacityLevel::Over => p.danger,
            logic::CapacityLevel::Tight => p.warn,
            _ => p.muted,
        };
        let done_text = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(widgets::icon(icons::CIRCLE_CHECK, 14., p.ok))
            .child("今日已达成")
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(done > 0, |style| style.text_color(p.ok))
                    .child(done.to_string()),
            )
            .child("项");
        let capacity_text = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_color(capacity_color)
            .child(widgets::icon(icons::CLOCK, 14., capacity_color))
            .child(logic::capacity_hint(planned, budget));
        div()
            // 飞书高亮块（Callout）：B50 浅蓝底 + 8 圆角 + 左侧主蓝图标 + 正文 13。
            .mx(px(8.))
            .my(px(6.))
            .min_h(px(32.))
            .px(px(12.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(px(crate::theme::radius_control()))
            .bg(p.accent_soft())
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .child(widgets::icon(icons::INFO, 16., p.accent))
            .child(crate::ui::tooltip::trigger(
                "tip-today-done",
                "今天完成的任务数（本地日界）",
                done_text,
                cx,
            ))
            .child(div().h(px(12.)).w(px(1.)).bg(p.accent.opacity(0.2)))
            .child(crate::ui::tooltip::trigger(
                "tip-today-capacity",
                logic::capacity_tooltip(planned, budget),
                capacity_text,
                cx,
            ))
            .child(div().flex_1())
            .child("每日容量")
            .child(
                div()
                    .w(px(64.))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.card())
                    .px(px(6.))
                    .child(
                        crate::ui::field::input(&self.capacity_input)
                            .appearance(false)
                            .bordered(false)
                            .accessibility_id("capacity-input")
                            .aria_label("每日容量预算（分钟）")
                            .text_size(crate::theme::font(FONT_XS))
                            .h(px(22.)),
                    ),
            )
            .child("min")
            .into_any_element()
    }
    /// 待办页标题组：图标 + 标题 + 计数 + 已完成数 + 搜索/筛选标签。
    /// 挂在「新建」所在页工具行（`page_bar`）左侧，不再单独占用卡片头一行。
    pub(super) fn selection_heading(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let p = *p;
        // 计数取派生行缓存（已含选中态/关键词/保存筛选器/工具栏筛选），
        // 不能再按 snapshot 全量过滤，否则筛选后标题计数与实际行数不一致。
        let (count, done) = self.visible_row_counts();
        let icon_path = if self.active_filter.is_some() {
            icons::FILTER
        } else {
            match self.selection {
                Selection::QuickView(view) => view.icon(),
                Selection::Project(_) => icons::FOLDER,
                Selection::Ungrouped => icons::INBOX,
            }
        };
        let icon_color = self.selection_color();

        let mut header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            // 窄窗/打开详情栏时标题组让位给尾部动作组：标题与 pill 先收缩截断。
            .flex_shrink_1()
            .min_w_0()
            .child(widgets::icon(icon_path, 18., icon_color).flex_shrink_0())
            .child(
                div()
                    .min_w_0()
                    .flex_shrink_1()
                    .truncate()
                    .text_size(crate::theme::font(FONT_MD))
                    .font_weight(FontWeight(WEIGHT_SEMIBOLD))
                    .text_color(p.ink)
                    .child(self.selection_label()),
            )
            .child(widgets::count_pill(&p, count.to_string()))
            .when(
                self.selection.quick_view() != Some(QuickView::Done) && done > 0,
                |header| {
                    // 其余视图可见已完成行 = 0 时不显示「已完成 0」（与 Tauri 进度线同口径）。
                    let label = div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(format!("已完成 {done}"));
                    header.child(crate::ui::tooltip::trigger(
                        "tip-card-done",
                        format!("已完成 {done} / {count}"),
                        label,
                        cx,
                    ))
                },
            )
            .when_some(
                if self.selection.quick_view() == Some(QuickView::Done) {
                    // 已完成视图的 count pill 已是当前可见完成数：未筛选不再写「共 N 条」，
                    // 筛选后才弱提示「筛选自 X 条」（X 取快照完成总数）。
                    let total_all = self
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.done)
                        .unwrap_or(count);
                    logic::logbook_total_hint(count != total_all, total_all)
                } else {
                    None
                },
                |header, text| {
                    header.child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(text),
                    )
                },
            );

        if !self.keyword.is_empty() {
            header = header.child(div().min_w_0().flex_shrink_1().overflow_hidden().child(
                widgets::pill(format!("搜索：{}", self.keyword), p.accent_soft(), p.accent),
            ));
        }

        let mut filter_parts: Vec<String> = Vec::new();
        if self.status_filter != 0 {
            filter_parts.push(format!("状态 {}", status_filter_label(self.status_filter)));
        }
        if let Some(priority) = self.priority_filter {
            let name = state::PRIORITY_LABELS
                .get(priority as usize)
                .copied()
                .unwrap_or("无");
            filter_parts.push(format!("优先级 {name}"));
        }
        if let Some(label_id) = self.label_filter {
            let name = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .labels
                        .iter()
                        .find(|label| label.id == label_id)
                        .map(|label| label.title.clone())
                })
                .unwrap_or_else(|| "标签".to_string());
            filter_parts.push(format!("标签 {name}"));
        }
        if !filter_parts.is_empty() {
            header = header.child(widgets::keyboard_focus(
                div()
                    .id("clear-task-filters")
                    .flex()
                    .items_center()
                    .min_w_0()
                    .flex_shrink_1()
                    .cursor_pointer()
                    .rounded(px(crate::theme::radius_chip()))
                    .role(Role::Button)
                    .aria_label("清除筛选")
                    .hover(move |style| style.opacity(0.82))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = None;
                        this.sync_views(cx);
                        cx.notify();
                    }))
                    .child(div().min_w_0().overflow_hidden().child(widgets::pill(
                        format!("筛选：{} ×", filter_parts.join(" · ")),
                        p.accent.opacity(0.12),
                        p.accent,
                    ))),
                p.accent,
            ));
        }

        header
    }
    /// 快速添加输入框内容（图标 + 输入 + 工具 + 添加按钮，不含外框/固定宽度）。
    /// 供底部悬浮层在固定 400 宽内容层里复用完整的现有输入条样式。
    fn quick_add_box_content(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let p = *p;
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(8.))
            .pr(px(6.))
            .child(widgets::icon(icons::PLUS, 14., p.faint))
            .child(
                div().flex_1().min_w_0().child(
                    crate::ui::field::input(&self.quick_add)
                        .appearance(false)
                        .bordered(false)
                        .accessibility_id("quick-add-input")
                        .aria_label("快速添加任务"),
                ),
            )
            .child(self.quick_add_tools(&p, cx))
            .child(
                widgets::button(&p, "qa-submit", "添加", ButtonKind::Primary)
                    .h(px(24.))
                    .px(px(8.))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.submit_quick_add(window, cx)
                    })),
            )
    }
    /// 待办页底部居中悬浮快速添加：收起为 32×32 半透明圆角加号；鼠标悬浮、聚焦、
    /// 有输入或快捷弹层打开时，向左右对称展开为原 400×32 输入框（宽度走 transition）。
    pub(super) fn floating_quick_add(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const COLLAPSED_W: f32 = 32.;
        const EXPANDED_W: f32 = 400.;
        let p = *p;
        let (has_input, focused) = {
            let input = self.quick_add.read(cx);
            (
                !input.value().trim().is_empty(),
                input.focus_handle(cx).is_focused(window),
            )
        };
        let popup_open = self.quick_add_menu_open
            || matches!(
                self.picker_target,
                Some(PickerTarget::QuickAddDue | PickerTarget::QuickAddReminder)
            );
        // 已通过右侧工具选定截止/提醒/优先级/项目：即使还没输入文字也算有内容，
        // 鼠标移开后保持展开（提交或 Esc 重置时随 quick_add 选项一起清空）。
        let has_tools = self.qa_due.is_some()
            || self.qa_priority.is_some()
            || self.qa_project.is_some()
            || self.qa_reminder.is_some();
        let expanded = state::quick_add_floating_expanded(
            self.quick_add_hovered,
            has_input,
            has_tools,
            focused,
            popup_open,
        );
        // 过渡只在 32 ↔ 400 两个目标间插值；运行期自动请求动画帧，减弱动效直接落位。
        let target_w = if expanded { EXPANDED_W } else { COLLAPSED_W };
        let width = gpui_kit::base::motion::transition(
            "quick-add-floating-width",
            target_w,
            motion::transition_slow(),
            window,
            cx,
        );
        let progress = state::quick_add_reveal_progress(width, COLLAPSED_W, EXPANDED_W);
        // 收起态半透明、展开态恢复为现有输入条的不透明控件面。
        let surface_alpha = 0.72 + 0.28 * progress;
        let border_alpha = 0.55 + 0.45 * progress;
        let box_ = div()
            .id("quick-add-floating")
            .relative()
            .flex()
            .items_center()
            .h(px(32.))
            .w(px(width))
            .rounded(px(crate::theme::radius_control()))
            .border_1()
            .border_color(p.stroke.opacity(border_alpha))
            .bg(p.control.opacity(surface_alpha))
            .shadow(motion::float_shadow_for(p.dark))
            .overflow_hidden()
            .on_hover(cx.listener(|this, hovered: &bool, _window, cx| {
                if this.quick_add_hovered != *hovered {
                    this.quick_add_hovered = *hovered;
                    cx.notify();
                }
            }))
            // 展开内容固定 400 宽并水平居中：容器变宽时从中心向左右对称露出。
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(relative(0.5))
                    .ml(px(-(EXPANDED_W / 2.)))
                    .w(px(EXPANDED_W))
                    .flex()
                    .items_center()
                    .opacity(progress)
                    .child(self.quick_add_box_content(&p, cx)),
            )
            // 收起加号叠在中心，随展开进度淡出。
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(relative(0.5))
                    .ml(px(-(COLLAPSED_W / 2.)))
                    .w(px(COLLAPSED_W))
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(1. - progress)
                    .child(widgets::icon(icons::PLUS, 16., p.muted.opacity(0.6))),
            );
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(16.))
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    // 透明整列 occlude：否则点击盒子空白/间隙/内嵌按钮会穿透到底部列表行；
                    // 仅拦截本列范围，外层全宽容器保持点击穿透。
                    .occlude()
                    .when_some(self.quick_add_chips(&p, cx), |column, chips| {
                        column.child(chips)
                    })
                    .child(box_),
            )
            .into_any_element()
    }
    /// 快速添加右侧四个弹层（日期 / 提醒 / 优先级 / 项目）。
    /// NLP 显式 token 优先于这里的值（提交时合并）。
    pub(super) fn quick_add_tools(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let now = self.now_ms();
        let mut tools = div().flex().items_center().gap(px(2.));
        let entity = cx.entity().downgrade();

        // 日期（Tauri quick-add `kind="date"`：本地零点，下周=下周一）
        {
            let mut items: Vec<OrbitMenuItem> = logic::quick_date_options(now)
                .into_iter()
                .map(|option| {
                    let entity = entity.clone();
                    let value = option.value;
                    OrbitMenuItem::new(option.label).hint(option.hint).on_click(
                        move |_window, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.qa_due = Some(value);
                                cx.notify();
                            });
                        },
                    )
                })
                .collect();
            {
                let entity = entity.clone();
                items.push(OrbitMenuItem::new("清除日期").on_click(move |_window, cx| {
                    let _ = entity.update(cx, |this, cx| {
                        this.qa_due = None;
                        cx.notify();
                    });
                }));
            }
            let pick_entity = entity.clone();
            items.push(
                OrbitMenuItem::new("选择日期和时间…").on_click(move |_window, cx| {
                    let _ = pick_entity.update(cx, |this, cx| {
                        this.open_quick_add_due_picker(cx);
                    });
                }),
            );
            let mut btn = Button::new("qa-due")
                .ghost()
                .compact()
                .rounded(px(crate::theme::radius_control()))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    icons::CALENDAR,
                    14.,
                    if self.qa_due.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_due.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-due",
                "截止日期",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_quick_add_menu(
                        crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        // 提醒（Tauri quick-add `kind="datetime"`：已选截止时先列相对截止档，
        // 其后 1h / 今晚 22:00 / 明天 09:00 / 下周一 09:00）
        {
            let relative = logic::reminder_presets(self.qa_due, None, None);
            let mut items: Vec<OrbitMenuItem> = relative
                .into_iter()
                .map(|(label, hint, value)| {
                    let entity = entity.clone();
                    let mut item = OrbitMenuItem::new(label)
                        .checked(self.qa_reminder == Some(value))
                        .on_click(move |_window, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.qa_reminder = Some(value);
                                cx.notify();
                            });
                        });
                    if let Some(hint) = hint {
                        item = item.hint(hint);
                    }
                    item
                })
                .collect();
            if !items.is_empty() {
                items.push(OrbitMenuItem::separator());
            }
            items.extend(
                logic::quick_datetime_options(now)
                    .into_iter()
                    .map(|option| {
                        let entity = entity.clone();
                        let value = option.value;
                        let checked = self.qa_reminder == Some(value);
                        OrbitMenuItem::new(option.label)
                            .hint(option.hint)
                            .checked(checked)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |this, cx| {
                                    this.qa_reminder = Some(value);
                                    cx.notify();
                                });
                            })
                    }),
            );
            {
                let entity = entity.clone();
                items.push(OrbitMenuItem::new("不提醒").on_click(move |_window, cx| {
                    let _ = entity.update(cx, |this, cx| {
                        this.qa_reminder = None;
                        cx.notify();
                    });
                }));
            }
            let pick_entity = entity.clone();
            items.push(
                OrbitMenuItem::new("自定义提醒…").on_click(move |_window, cx| {
                    let _ = pick_entity.update(cx, |this, cx| {
                        this.open_quick_add_reminder_picker(cx);
                    });
                }),
            );
            let mut btn = Button::new("qa-reminder")
                .ghost()
                .compact()
                .rounded(px(crate::theme::radius_control()))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    "icons/bell.svg",
                    14.,
                    if self.qa_reminder.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_reminder.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-reminder",
                "提醒",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_quick_add_menu(
                        crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        // 优先级
        {
            let selected = self.qa_priority;
            let items: Vec<OrbitMenuItem> = crate::state::PRIORITY_LABELS
                .iter()
                .enumerate()
                .map(|(level, label)| {
                    let entity = entity.clone();
                    let level = level as i32;
                    OrbitMenuItem::new(*label)
                        .icon("icons/circle.svg", theme::priority_color(level))
                        .checked(selected == Some(level))
                        .on_click(move |_window, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.qa_priority = (level > 0).then_some(level);
                                cx.notify();
                            });
                        })
                })
                .collect();
            let mut btn = Button::new("qa-priority")
                .ghost()
                .compact()
                .rounded(px(crate::theme::radius_control()))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    icons::CHECK,
                    14.,
                    if self.qa_priority.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_priority.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-priority",
                "优先级",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_quick_add_menu(
                        crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        // 项目：菜单只在点击时构建（避免每帧 2P 个菜单项/闭包与项目表克隆）。
        {
            let mut btn = Button::new("qa-project")
                .ghost()
                .compact()
                .rounded(px(crate::theme::radius_control()))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    icons::FOLDER,
                    14.,
                    if self.qa_project.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_project.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-project",
                "项目",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let entity = cx.entity().downgrade();
                    let selected = this.qa_project;
                    let mut items = Vec::new();
                    items.push({
                        let entity = entity.clone();
                        OrbitMenuItem::new("未分组")
                            .checked(selected.is_none())
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |this, cx| {
                                    this.qa_project = None;
                                    cx.notify();
                                });
                            })
                    });
                    if let Some(snapshot) = &this.snapshot {
                        for project in &snapshot.projects {
                            let entity = entity.clone();
                            let id = project.id;
                            let color = theme::project_color(&project.hex_color);
                            items.push(
                                OrbitMenuItem::new(project.title.clone())
                                    .icon(icons::FOLDER, color)
                                    .checked(selected == Some(id))
                                    .on_click(move |_window, cx| {
                                        let _ = entity.update(cx, |this, cx| {
                                            this.qa_project = Some(id);
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                    }
                    this.open_quick_add_menu(
                        crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                        items,
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        tools.into_any_element()
    }
}
