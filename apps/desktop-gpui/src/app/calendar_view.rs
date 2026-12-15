//! 日历与时间轴渲染/交互。
//!
//! 拆自 `app.rs`（R5）：月/周/时间轴/年/议程/范围面板与拖拽；
//! 数据仍来自 OrbitApp 快照与日历索引缓存。

use super::*;

impl OrbitApp {
    /// 日历滚轮输入：24px 累积 + 150ms 前后沿节流（Tauri `wheel-nav.ts` 同口径）。
    ///
    /// 滚轮一律接管（即使未过阈值），否则页面会跟着滚动；尾随步数由一次性任务
    /// 在冷却期满结算，150ms 内切档时仍写回事件发生时所在的视图。
    fn calendar_wheel_input(
        &mut self,
        event: &ScrollEvent,
        target: CalendarWheelTarget,
        cx: &mut Context<Self>,
    ) {
        use crate::ui::wheel::{DeltaUnit, Outcome};
        let (unit, x, y) = match event.delta {
            ScrollDelta::Pixels(point) => {
                (DeltaUnit::Pixels, f32::from(point.x), f32::from(point.y))
            }
            // 官方 gpui 无 `ScrollDelta::Pages`：平台把系统「一次滚一屏」的
            // WHEEL_PAGESCROLL 哨兵乘进 Lines（约 ±4.29e9），这里还原为整页档。
            ScrollDelta::Lines(point) => {
                if crate::ui::smooth_scroll::is_page_scroll(point) {
                    (
                        DeltaUnit::Pages,
                        if point.x == 0. { 0. } else { point.x.signum() },
                        if point.y == 0. { 0. } else { point.y.signum() },
                    )
                } else {
                    (DeltaUnit::Lines, point.x, point.y)
                }
            }
        };
        let delta = crate::ui::wheel::delta_px(unit, x, y);
        if delta.abs() < 0.5 {
            return;
        }
        cx.stop_propagation();
        self.calendar_wheel_target = target;
        match self.calendar_wheel.input(delta, std::time::Instant::now()) {
            Outcome::Step(0) => {}
            Outcome::Step(steps) => self.apply_calendar_wheel(steps, target, cx),
            Outcome::Deferred(after) => {
                if self.calendar_wheel_task.is_none() {
                    self.calendar_wheel_task = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(after).await;
                        this.update(cx, |this, cx| {
                            this.calendar_wheel_task = None;
                            let steps = this.calendar_wheel.flush(std::time::Instant::now());
                            if steps != 0 {
                                let target = this.calendar_wheel_target;
                                this.apply_calendar_wheel(steps, target, cx);
                            }
                        })
                        .ok();
                    }));
                }
            }
        }
        cx.notify();
    }

    /// 应用滚轮步数（n 可为负；月/年为月步进，周为周步进）。
    fn apply_calendar_wheel(
        &mut self,
        steps: i32,
        target: CalendarWheelTarget,
        cx: &mut Context<Self>,
    ) {
        match target {
            CalendarWheelTarget::Month => {
                self.calendar_month = shift_month(self.calendar_month, steps);
            }
            CalendarWheelTarget::Week => {
                let today = date_utils::start_of_day(self.now_ms());
                let current = self.calendar_day.unwrap_or(today);
                self.calendar_day = Some(current + steps as i64 * 7 * DAY_MS);
            }
            CalendarWheelTarget::Year => {
                self.calendar_month = shift_month(self.calendar_month, steps * 12);
            }
        }
        cx.notify();
    }

    /// 日历入口：按密度档分派到月 / 周 / 时间轴 / 年 / 议程。
    pub(super) fn calendar_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let card = match self.calendar_sub_mode {
            CalendarSubMode::Month => self.calendar_month_card(p, cx),
            CalendarSubMode::Week => self.calendar_week_card(p, cx),
            CalendarSubMode::Timeline => self.calendar_timeline_card(p, cx),
            CalendarSubMode::Year => self.calendar_year_card(p, cx),
            CalendarSubMode::Agenda => self.calendar_agenda_card(p, cx),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_MD))
            .child(self.calendar_quick_add(p, cx))
            .child(card)
            .into_any_element()
    }
    /// 日历密度切换条（月/周/时间轴/年/议程）。
    /// 手动更新节假日（Tauri 日历设置同入口；成功后 reload 刷新休/班标记）。
    pub(super) fn update_holidays_now(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::holiday_api::update_holidays(&pool)
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.push_toast(
                            "节假日已更新".to_string(),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                        this.reload(cx);
                    }
                    Err(error) => this.push_toast(
                        format!("节假日更新失败：{error}"),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    ),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn calendar_mode_bar(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut bar = div()
            .flex()
            .items_center()
            .h(px(26.))
            .rounded(px(theme::RADIUS_SM))
            .border_1()
            .border_color(p.stroke)
            .overflow_hidden();
        for mode in CalendarSubMode::ALL {
            let active = mode == self.calendar_sub_mode;
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("cal-mode-{}", mode.label())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .px(px(10.))
                    .cursor_pointer()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if active { p.on_accent } else { p.muted })
                    .bg(if active { p.accent } else { p.card() })
                    .child(mode.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_sub_mode = mode;
                        if mode == CalendarSubMode::Timeline {
                            this.scroll_timeline_to_initial(cx);
                        }
                        cx.notify();
                    })),
            );
        }
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(bar)
            // A24：时间轴按块起点语义渲染，不提供按截止/按开始切换（Tauri 同口径）。
            .when(self.calendar_sub_mode != CalendarSubMode::Timeline, |row| {
                row.child(self.calendar_date_field_toggle(p, cx))
            })
            .child(
                widgets::button(p, "cal-holiday-update", "更新节假日", ButtonKind::Ghost)
                    .h(px(26.))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.update_holidays_now(cx)
                    })),
            )
            .into_any_element()
    }
    /// 日历「按截止 / 按开始」二档切换（Tauri `CalendarDateFieldToggle` 同语义）。
    pub(super) fn calendar_date_field_toggle(
        &self,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut toggle = div()
            .flex()
            .items_center()
            .h(px(26.))
            .rounded(px(theme::RADIUS_SM))
            .border_1()
            .border_color(p.stroke)
            .overflow_hidden();
        for field in [CalendarDateField::Due, CalendarDateField::Start] {
            let active = field == self.calendar_date_field;
            toggle = toggle.child(
                div()
                    .id(SharedString::from(format!("cal-field-{}", field.key())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .px(px(10.))
                    .cursor_pointer()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if active { p.accent } else { p.muted })
                    .bg(if active { p.accent_soft() } else { p.card() })
                    .child(field.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_calendar_date_field(field, cx);
                    })),
            );
        }
        toggle.into_any_element()
    }
    /// 切换日历口径并落盘（Tauri 用 localStorage；GPUI 统一 settings.json）。
    pub(super) fn set_calendar_date_field(
        &mut self,
        field: CalendarDateField,
        cx: &mut Context<Self>,
    ) {
        if self.calendar_date_field == field {
            return;
        }
        self.calendar_date_field = field;
        let mut settings = settings::load();
        settings.calendar_date_field = field.key().to_string();
        settings::save_debounced(&settings);
        cx.notify();
    }
    /// 建立/复用日历按日索引（P2）：视图任务 Rc 或日期口径变化才重扫。
    pub(super) fn ensure_calendar_index(&self, tasks: &std::rc::Rc<Vec<TodoTaskListItem>>) {
        let mut cache = self.calendar_index.borrow_mut();
        let stale = !cache.as_ref().is_some_and(|cached| {
            std::rc::Rc::ptr_eq(&cached.tasks, tasks) && cached.field == self.calendar_date_field
        });
        if stale {
            let mut by_day: HashMap<String, Vec<usize>> = HashMap::new();
            for (index, task) in tasks.iter().enumerate() {
                if let Some(date) = calendar_task_date(task, self.calendar_date_field) {
                    by_day
                        .entry(date_utils::day_key(date))
                        .or_default()
                        .push(index);
                }
            }
            *cache = Some(CalendarIndex {
                tasks: tasks.clone(),
                field: self.calendar_date_field,
                by_day,
            });
        }
    }
    pub(super) fn calendar_month_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let month = self.calendar_month;
        let today = date_utils::start_of_day(self.now_ms());
        let tasks = self.visible_tasks_shared();
        self.ensure_calendar_index(&tasks);
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let by_day = &calendar_index.by_day;

        let first = Local
            .timestamp_millis_opt(month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let offset = first.weekday().num_days_from_monday() as i64;
        let grid_start = month - offset * DAY_MS;
        let month_prefix = format!("{}-{:02}", first.year(), first.month());
        let month_count: usize = by_day
            .iter()
            .filter(|(key, _)| key.starts_with(&month_prefix))
            .map(|(_, tasks)| tasks.len())
            .sum();
        let mut cells: Vec<AnyElement> = Vec::new();
        for index in 0..42 {
            let day = grid_start + index as i64 * DAY_MS;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now)
                .date_naive();
            let in_month = dt.month() == first.month() && dt.year() == first.year();
            let key = date_utils::day_key(day);
            let day_tasks = by_day.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let selected = self.calendar_day == Some(day);
            let is_today = day == today;
            let day_id = day;
            let lunar_label = crate::lunar::day_sub_label(dt);

            let holiday = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.holidays.get(&key))
                .cloned();
            let mut chips: Vec<AnyElement> = Vec::new();
            if let Some((is_holiday, name)) = &holiday {
                chips.push(
                    div()
                        .truncate()
                        .text_size(crate::theme::font(10.))
                        .text_color(if *is_holiday { p.danger } else { p.muted })
                        .child(format!(
                            "{}·{}",
                            if *is_holiday { "休" } else { "班" },
                            name
                        ))
                        .into_any_element(),
                );
            }
            for task_index in day_tasks.iter().take(3) {
                let task = &tasks[*task_index];
                chips.push(self.calendar_chip(task.id, &task.title, task.done != 0, &p, cx));
            }
            if day_tasks.len() > 3 {
                chips.push(
                    div()
                        .id(("cal-more", index as usize))
                        .text_size(crate::theme::font(10.))
                        .text_color(p.faint)
                        .cursor_pointer()
                        .hover(move |style| style.text_color(p.accent))
                        .child(format!("+{} 展开", day_tasks.len() - 3))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.calendar_day = Some(day_id);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }

            cells.push(
                div()
                    .id(("cal-day", index as usize))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .h(px(84.))
                    .p(px(6.))
                    .border_1()
                    .border_color(if selected { p.accent } else { p.stroke })
                    .bg(if selected { p.accent_soft() } else { p.card() })
                    .cursor_pointer()
                    .drag_over::<CalendarDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drop(cx.listener(move |this, drag: &CalendarDrag, _window, cx| {
                        this.drop_task_on_day(drag.task_id, day, cx);
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day_id);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                            this.open_create_on_date(day_id, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(crate::theme::font(FONT_TINY))
                                            .font_weight(if is_today {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                crate::theme::body_weight()
                                            })
                                            .text_color(if is_today {
                                                p.accent
                                            } else if in_month {
                                                p.ink
                                            } else {
                                                p.faint
                                            })
                                            .child(dt.day().to_string()),
                                    )
                                    .when_some(lunar_label, |row, label| {
                                        row.child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_size(crate::theme::font(9.))
                                                .text_color(if is_today {
                                                    p.accent
                                                } else {
                                                    p.faint
                                                })
                                                .child(label),
                                        )
                                    }),
                            )
                            .child(if day_tasks.is_empty() {
                                div()
                            } else {
                                div()
                                    .text_size(crate::theme::font(10.))
                                    .text_color(p.faint)
                                    .child(day_tasks.len().to_string())
                            }),
                    )
                    .children(chips)
                    .into_any_element(),
            );
        }

        let month_label = format!("{} 年 {} 月", first.year(), first.month());
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(self.calendar_mode_bar(&p, cx))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(month_label),
            )
            .child(widgets::count_pill(&p, month_count.to_string()))
            .child(div().flex_1())
            .child(
                widgets::icon_button(&p, "cal-prev", "icons/chevron-left.svg", 28., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.calendar_month = shift_month(this.calendar_month, -1);
                        cx.notify();
                    })),
            )
            .child(
                widgets::button(&p, "cal-today", "今天", ButtonKind::Ghost).on_click(cx.listener(
                    move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_month = month_start(today);
                        this.calendar_day = Some(today);
                        cx.notify();
                    },
                )),
            )
            .child(
                widgets::icon_button(&p, "cal-next", "icons/chevron-right.svg", 28., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.calendar_month = shift_month(this.calendar_month, 1);
                        cx.notify();
                    })),
            );

        let mut weekdays = div().flex().h(px(24.)).px(px(2.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .flex_1()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(label),
            );
        }

        let mut grid = div().flex().flex_col().gap(px(2.));
        let mut cells = cells.into_iter();
        for _ in 0..6 {
            let mut week = div().flex().gap(px(2.));
            for _ in 0..7 {
                if let Some(cell) = cells.next() {
                    week = week.child(div().flex_1().child(cell));
                }
            }
            grid = grid.child(week);
        }

        let month_card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(header)
            .child(self.today_strip(&p))
            .child(weekdays)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(crate::ui::scrollbar::glide_driver(
                        &self.calendar_month_scroll,
                        crate::ui::smooth_scroll::glide_key("calendar-month"),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .id("calendar-scroll")
                            .track_scroll(&self.calendar_month_scroll)
                            .overflow_y_scroll()
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                                this.calendar_wheel_input(event, CalendarWheelTarget::Month, cx);
                            }))
                            .p(px(12.))
                            .child(grid),
                    )
                    .child(
                        crate::ui::scrollbar::scrollbar(
                            "calendar-month-scrollbar",
                            &self.calendar_month_scroll,
                            p.dark,
                        )
                        .glide_key(crate::ui::smooth_scroll::glide_key("calendar-month")),
                    ),
            );

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(month_card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }
    /// 日历任务小条（可拖拽；月/周格内共用）。
    pub(super) fn calendar_chip(
        &self,
        task_id: i64,
        title: &str,
        done: bool,
        p: &Palette,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = title.to_string();
        div()
            .id(("cal-chip", task_id as usize))
            .truncate()
            .text_size(crate::theme::font(10.))
            .text_color(if done { p.faint } else { p.ink })
            .child(format!("· {title}"))
            .on_drag(
                CalendarDrag {
                    task_id,
                    title: title.clone(),
                },
                move |drag, _, _, cx| {
                    let title = drag.title.clone();
                    cx.new(move |_| CalendarDragPreview { title })
                },
            )
            .into_any_element()
    }
    /// 周档：7 列日格（周一起始），格内任务可拖拽改期。
    pub(super) fn calendar_week_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let today = date_utils::start_of_day(self.now_ms());
        let selected_day = self.calendar_day.unwrap_or(today);
        let week_start = date_utils::start_of_week(selected_day);
        let week_end = week_start + 6 * DAY_MS;
        let tasks = self.visible_tasks_shared();
        self.ensure_calendar_index(&tasks);
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let by_day = &calendar_index.by_day;

        let title = date_utils::week_range_label(week_start, week_end);
        let week_count: usize = (0..7)
            .map(|index| {
                by_day
                    .get(&date_utils::day_key(week_start + index * DAY_MS))
                    .map_or(0, Vec::len)
            })
            .sum();
        let header = self.calendar_nav_header(
            &p,
            title,
            week_count,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_day = Some(
                    this.calendar_day
                        .unwrap_or_else(|| date_utils::start_of_day(this.now_ms()))
                        - 7 * DAY_MS,
                );
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_day = Some(today);
                this.calendar_month = month_start(today);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_day = Some(
                    this.calendar_day
                        .unwrap_or_else(|| date_utils::start_of_day(this.now_ms()))
                        + 7 * DAY_MS,
                );
                cx.notify();
            }),
            cx,
        );

        let mut weekdays = div().flex().h(px(24.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .flex_1()
                    .px(px(6.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(label),
            );
        }

        let mut columns = div().flex().gap(px(2.)).flex_1().min_h_0();
        for index in 0..7 {
            let day = week_start + index * DAY_MS;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now)
                .date_naive();
            let key = date_utils::day_key(day);
            let day_tasks = by_day.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let holiday = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.holidays.get(&key))
                .cloned();
            let is_today = day == today;
            let selected = self.calendar_day == Some(day);
            let day_id = day;
            let lunar_label = crate::lunar::day_sub_label(dt);

            let mut chips = div().flex().flex_col().gap(px(2.)).px(px(4.));
            if let Some((is_holiday, name)) = &holiday {
                chips = chips.child(
                    div()
                        .truncate()
                        .text_size(crate::theme::font(10.))
                        .text_color(if *is_holiday { p.danger } else { p.muted })
                        .child(format!(
                            "{}·{}",
                            if *is_holiday { "休" } else { "班" },
                            name
                        )),
                );
            }
            for task_index in day_tasks.iter().take(10) {
                let task = &tasks[*task_index];
                chips =
                    chips.child(self.calendar_chip(task.id, &task.title, task.done != 0, &p, cx));
            }
            if day_tasks.len() > 10 {
                chips = chips.child(
                    div()
                        .text_size(crate::theme::font(10.))
                        .text_color(p.faint)
                        .child(format!("+{}", day_tasks.len() - 10)),
                );
            }

            columns = columns.child(
                div()
                    .id(("cal-week-day", index as usize))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .p(px(6.))
                    .border_1()
                    .border_color(if selected { p.accent } else { p.stroke })
                    .bg(if selected { p.accent_soft() } else { p.card() })
                    .cursor_pointer()
                    .drag_over::<CalendarDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drop(cx.listener(move |this, drag: &CalendarDrag, _window, cx| {
                        this.drop_task_on_day(drag.task_id, day, cx);
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day_id);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                            this.open_create_on_date(day_id, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(crate::theme::font(FONT_XS))
                                            .font_weight(if is_today {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                crate::theme::body_weight()
                                            })
                                            .text_color(if is_today { p.accent } else { p.ink })
                                            .child(format!("{} 日", dt.day())),
                                    )
                                    .when_some(lunar_label, |col, label| {
                                        col.child(
                                            div()
                                                .truncate()
                                                .text_size(crate::theme::font(9.))
                                                .text_color(p.faint)
                                                .child(label),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(10.))
                                    .text_color(p.faint)
                                    .child(day_tasks.len().to_string()),
                            ),
                    )
                    .child(chips),
            );
        }

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(self.today_strip(&p))
            .child(weekdays)
            .child(
                div()
                    .id("week-scroll")
                    .flex_1()
                    .min_h_0()
                    .p(px(8.))
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                        this.calendar_wheel_input(event, CalendarWheelTarget::Week, cx);
                    }))
                    .child(columns),
            );

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }
    /// 时间轴档（对标 React `TimelinePanel`）：N 天 × 24 小时网格（默认一周）。
    ///
    /// 任务按「显式 start 带时刻，否则带时刻的 due 向截止收拢」渲染为绝对定位块；
    /// 拖块体改起点/换日、拖底边改时长（15 分钟吸附），松手才落库——
    /// 纯几何口径在 [`logic::resolve_timeslot_move`] / [`logic::resolve_timeslot_resize`]。
    pub(super) fn calendar_timeline_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        // 补帧定位的调度闸门：本代卡片已上屏才允许下一帧落位。
        self.timeline_rendered_gen
            .set(self.timeline_rendered_gen.get().wrapping_add(1));
        let today = date_utils::start_of_day(self.now_ms());
        let selected_day = self.calendar_day.unwrap_or(today);
        let day_count = self.calendar_span.max(1);
        let range_anchor = date_utils::start_of_week(selected_day);
        let range_end = range_anchor + (day_count - 1) * DAY_MS;

        let tasks = self.visible_tasks_shared();
        let by_day = self.timeline_by_day(&tasks, range_anchor, day_count);
        let timeline_count: usize = by_day.values().map(Vec::len).sum();
        let project_map = self.project_map_shared();

        let header = self.calendar_nav_header(
            &p,
            date_utils::week_range_label(range_anchor, range_end),
            timeline_count,
            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.shift_calendar_range(-7, cx);
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_day = Some(today);
                this.calendar_month = month_start(today);
                this.timeline_preview = None;
                this.timeline_drag_origin = None;
                cx.notify();
            }),
            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.shift_calendar_range(7, cx);
            }),
            cx,
        );

        // 跨度档：日 / 三日 / 周 / 两周（对标 calendar-view 的 TIMELINE_SPANS）。
        let mut span_bar = div().flex().items_center().gap(px(4.));
        for (span, label) in [(1i64, "日"), (3, "三日"), (7, "周"), (14, "两周")] {
            let active = self.calendar_span == span;
            span_bar = span_bar.child(
                div()
                    .id(SharedString::from(format!("cal-span-{span}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(22.))
                    .px(px(9.))
                    .rounded(px(theme::RADIUS_SM))
                    .border_1()
                    .border_color(if active { p.accent } else { p.stroke })
                    .bg(if active { p.accent } else { p.card() })
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if active { p.on_accent } else { p.muted })
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_span = span;
                        this.timeline_preview = None;
                        this.timeline_drag_origin = None;
                        cx.notify();
                    })),
            );
        }
        let span_bar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(34.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("跨度"),
            )
            .child(span_bar);

        let now_minutes = Local
            .timestamp_millis_opt(self.now_ms())
            .single()
            .map(|dt| dt.hour() as f64 * 60.0 + dt.minute() as f64 + dt.second() as f64 / 60.0)
            .unwrap_or(0.0);
        let grid_height = 24.0 * logic::HOUR_PX;

        // P3：只构建与可视窗相交的刻度/网格/块（窗口外滚不到，构建了也白费）。
        let scroll_top = (-f32::from(self.timeline_scroll.offset().y)).max(0.);
        let viewport_h = f32::from(self.timeline_scroll.bounds().size.height);
        if viewport_h > 0.
            && !logic::timeline_window_covers(
                self.timeline_window.get(),
                scroll_top,
                viewport_h,
                grid_height,
            )
        {
            self.timeline_window.set(logic::timeline_visible_window(
                scroll_top,
                viewport_h,
                grid_height,
                logic::TIMELINE_WINDOW_BUFFER_PX,
            ));
        }
        let timeline_window = self.timeline_window.get();

        // 左侧刻度列：每整点一行，绝对定位到该小时高度处。
        let mut scale = div()
            .relative()
            .w(px(44.))
            .h(px(grid_height))
            .flex_shrink_0();
        for hour in 0..24 {
            let top = hour as f32 * logic::HOUR_PX;
            if !logic::time_block_intersects(top - 7., 14., timeline_window) {
                continue;
            }
            scale = scale.child(
                div()
                    .absolute()
                    .top(px(top - 7.))
                    .right(px(6.))
                    .text_size(crate::theme::font(10.))
                    .text_color(p.faint)
                    .child(format!("{hour:02}:00")),
            );
        }

        let mut day_header = div().flex().items_center().h(px(26.)).pl(px(44.));
        let mut columns = div()
            .relative()
            .flex()
            .flex_1()
            .h(px(grid_height))
            .min_w_0()
            .on_drag_move::<TimelineDrag>(cx.listener(
                move |this, event: &DragMoveEvent<TimelineDrag>, _window, cx| {
                    this.update_timeline_preview(event, range_anchor, day_count, cx);
                },
            ))
            .on_drop::<TimelineDrag>(cx.listener(|this, _drag: &TimelineDrag, _window, cx| {
                this.commit_timeline_drag(cx);
            }));

        for index in 0..day_count {
            let day = range_anchor + index * DAY_MS;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now)
                .date_naive();
            let is_today = day == today;
            let weekday = ["一", "二", "三", "四", "五", "六", "日"]
                [dt.weekday().num_days_from_monday() as usize];
            day_header = day_header.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if is_today { p.accent } else { p.muted })
                    .child(format!("{} {}日", weekday, dt.day())),
            );

            let day_blocks: &[(TodoTaskListItem, logic::TaskTimeBlock)] =
                by_day.get(&day).map(Vec::as_slice).unwrap_or_default();
            let layouts: Vec<(f64, f64)> = day_blocks
                .iter()
                .map(|(_, block)| logic::layout_time_block(block, day))
                .collect();
            let lanes = logic::assign_lanes(&layouts);
            let lane_count = lanes.iter().copied().max().unwrap_or(0) + 1;

            let mut column = div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .border_l_1()
                .border_color(p.stroke)
                .when(is_today, |style| style.bg(p.accent_soft()));
            for hour in 1..24 {
                let top = hour as f32 * logic::HOUR_PX;
                if !logic::time_block_intersects(top, 1., timeline_window) {
                    continue;
                }
                column = column.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .right(px(0.))
                        .top(px(top))
                        .h(px(1.))
                        .bg(p.stroke.opacity(0.6)),
                );
            }
            if is_today {
                let now_top = (now_minutes / 1440.0) as f32 * grid_height;
                if logic::time_block_intersects(now_top, 1., timeline_window) {
                    column = column.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .right(px(0.))
                            .top(px(now_top))
                            .h(px(1.))
                            .bg(p.danger),
                    );
                }
            }
            for (index, ((task, block), lane)) in day_blocks.iter().zip(lanes.iter()).enumerate() {
                let (top_ratio, height_ratio) = layouts[index];
                if !logic::time_block_intersects(
                    top_ratio as f32 * grid_height,
                    height_ratio as f32 * grid_height,
                    timeline_window,
                ) {
                    continue;
                }
                if self
                    .timeline_preview
                    .as_ref()
                    .is_some_and(|preview| preview.task_id == task.id)
                {
                    continue;
                }
                let color = task
                    .project_id
                    .and_then(|id| project_map.get(&id).map(|(_, color)| *color))
                    .unwrap_or(p.accent);
                column = column
                    .child(self.timeline_block(task, block, day, *lane, lane_count, color, &p, cx));
            }
            if let Some(preview) = self.timeline_preview.as_ref()
                && preview.day_index == index
            {
                column = column.child(self.timeline_preview_block(preview, day, &p));
            }
            columns = columns.child(column);
        }

        let scroll = div()
            .flex_1()
            .min_h_0()
            .id("timeline-scroll")
            .track_scroll(&self.timeline_scroll)
            .overflow_y_scroll()
            // F15：横向滚轮/触控板翻页（纵向滚轮仍留给 24h 时间轴滚动）。
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                // P3：纵向滚出已渲染窗口时扩窗（视口内滚动不重绘）。
                let grid = 24. * logic::HOUR_PX;
                let offset_px = (-f32::from(this.timeline_scroll.offset().y)).max(0.);
                let viewport_px = f32::from(this.timeline_scroll.bounds().size.height);
                if viewport_px > 0.
                    && !logic::timeline_window_covers(
                        this.timeline_window.get(),
                        offset_px,
                        viewport_px,
                        grid,
                    )
                {
                    this.timeline_window.set(logic::timeline_visible_window(
                        offset_px,
                        viewport_px,
                        grid,
                        logic::TIMELINE_WINDOW_BUFFER_PX,
                    ));
                    cx.notify();
                }
                let (dx, dy) = match event.delta {
                    ScrollDelta::Pixels(point) => (f32::from(point.x), f32::from(point.y)),
                    ScrollDelta::Lines(point)
                        if crate::ui::smooth_scroll::is_page_scroll(point) =>
                    {
                        // 整页滚轮：横向翻一整段（与 vendor Pages 档同语义）。
                        (point.x.signum() * 320., 0.)
                    }
                    ScrollDelta::Lines(point) => (0., point.y),
                };
                if dx.abs() < 0.5 || dx.abs() <= dy.abs() {
                    return;
                }
                let span = this.calendar_span.max(1);
                this.shift_calendar_range(if dx > 0. { span } else { -span }, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex()
                    .h(px(grid_height))
                    .on_children_prepainted({
                        // P3：滚动只重绘不重跑 render；窗口被滚出视口时在此扩窗并
                        // 请求重绘（迟滞 = 上下各 1 小时，视口内滚动零额外帧）。
                        let window_cell = self.timeline_window.clone();
                        let scroll_handle = self.timeline_scroll.clone();
                        let this = cx.entity().downgrade();
                        move |_, _window, cx| {
                            let offset_px = (-f32::from(scroll_handle.offset().y)).max(0.);
                            let viewport_px = f32::from(scroll_handle.bounds().size.height);
                            if viewport_px > 0.
                                && !logic::timeline_window_covers(
                                    window_cell.get(),
                                    offset_px,
                                    viewport_px,
                                    grid_height,
                                )
                            {
                                window_cell.set(logic::timeline_visible_window(
                                    offset_px,
                                    viewport_px,
                                    grid_height,
                                    logic::TIMELINE_WINDOW_BUFFER_PX,
                                ));
                                this.update(cx, |_, cx| cx.notify()).ok();
                            }
                        }
                    })
                    .child(scale)
                    .child(columns),
            );
        let scroll = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .relative()
            .child(crate::ui::scrollbar::glide_driver(
                &self.timeline_scroll,
                crate::ui::smooth_scroll::glide_key("timeline"),
            ))
            .child(scroll)
            .child(
                crate::ui::scrollbar::scrollbar(
                    "timeline-scrollbar",
                    &self.timeline_scroll,
                    p.dark,
                )
                .glide_key(crate::ui::smooth_scroll::glide_key("timeline")),
            );

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                    if this.timeline_preview.is_some() || this.timeline_drag_origin.is_some() {
                        this.timeline_preview = None;
                        this.timeline_drag_origin = None;
                        cx.notify();
                    }
                }),
            )
            .child(header)
            .child(self.today_strip(&p))
            .child(span_bar)
            .child(day_header)
            .child(scroll);

        // 时间轴档为全宽布局（Tauri 同口径，无右栏）。
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(card)
            .into_any_element()
    }
    /// A16/P3：进入时间轴时把视口滚到「含今天 → 当前时刻前 1.5h；否则第 7 小时」。
    ///
    /// 布局前的 `set_offset` 会被 ScrollHandle 按 `max_offset=0` 钳成 0，因此这里
    /// 先尽力设置，同时挂 pending 由下一帧（布局完成后）补一次。
    pub(super) fn scroll_timeline_to_initial(&mut self, cx: &mut Context<Self>) {
        self.timeline_pending_scroll.set(true);
        self.timeline_scroll_retries.set(0);
        self.apply_timeline_scroll(cx);
    }
    /// 时间轴定位落点：负向 offset（ScrollHandle 语义）+ 同步可视窗。
    ///
    /// `ORBIT_START_TIMELINE_SCROLL=<hour>` 为验收/截图钩子，只消费一次。
    pub(super) fn apply_timeline_scroll(&mut self, cx: &mut Context<Self>) {
        let grid = 24. * logic::HOUR_PX;
        let probe = (!self.timeline_scroll_probe.get())
            .then(|| std::env::var("ORBIT_START_TIMELINE_SCROLL").ok())
            .flatten()
            .and_then(|value| value.parse::<f32>().ok());
        let target_hours = if let Some(hours) = probe {
            self.timeline_scroll_probe.set(true);
            hours
        } else {
            let now = self.now_ms();
            let today = date_utils::start_of_day(now);
            let selected = self.calendar_day.unwrap_or(today);
            let anchor = date_utils::start_of_week(selected);
            let count = self.calendar_span.max(1);
            let end = anchor + (count - 1) * DAY_MS;
            let has_today = today >= anchor && today <= end;
            let hour = (now - today) as f64 / 3_600_000.;
            logic::timeline_initial_offset_hours(hour, has_today) as f32
        };
        let max = f32::from(self.timeline_scroll.max_offset().y).max(0.);
        let viewport_now = f32::from(self.timeline_scroll.bounds().size.height);
        // 内容比视口还矮（超大窗口）时无需滚动，直接接受 0 落位。
        if max <= 0. && target_hours > 0. && viewport_now < 24. * logic::HOUR_PX - 1. {
            // 时间轴还没布局出高度（装载期/首帧）：有限帧内保留 pending 重试。
            let retries = self.timeline_scroll_retries.get().saturating_add(1);
            self.timeline_scroll_retries.set(retries);
            self.timeline_pending_scroll.set(retries < 8);
            cx.notify();
            return;
        }
        self.timeline_pending_scroll.set(false);
        self.timeline_scroll_retries.set(0);
        let y = (-(target_hours * logic::HOUR_PX)).clamp(-max, 0.);
        self.timeline_scroll.set_offset(point(px(0.), px(y)));
        let viewport = f32::from(self.timeline_scroll.bounds().size.height);
        let viewport = if viewport > 0. { viewport } else { 600. };
        self.timeline_window.set(logic::timeline_visible_window(
            -y,
            viewport,
            grid,
            logic::TIMELINE_WINDOW_BUFFER_PX,
        ));
        cx.notify();
    }
    /// 前/后翻时间轴范围（7 天步进，与页头左右箭头一致）。
    pub(super) fn shift_calendar_range(&mut self, days: i64, cx: &mut Context<Self>) {
        let fallback = date_utils::start_of_day(self.now_ms());
        self.calendar_day = Some(self.calendar_day.unwrap_or(fallback) + days * DAY_MS);
        self.timeline_preview = None;
        self.timeline_drag_origin = None;
        cx.notify();
    }
    /// 时间轴块：绝对定位到「列 × 时刻 × 车道」；块体拖动移动，底边热区拖动改时长。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn timeline_block(
        &self,
        task: &TodoTaskListItem,
        block: &logic::TaskTimeBlock,
        day_start: i64,
        lane: usize,
        lane_count: usize,
        color: Hsla,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (top, height) = logic::layout_time_block(block, day_start);
        let task_id = task.id;
        let title = task.title.clone();
        let done = block.done;
        let top_px = (top * 24.0 * f64::from(logic::HOUR_PX)) as f32;
        let height_px = ((height * 24.0 * f64::from(logic::HOUR_PX)) as f32).max(18.0);
        let mut el = div()
            .id(SharedString::from(format!("timeline-block-{task_id}")))
            .absolute()
            .top(px(top_px))
            .left(relative(lane as f32 / lane_count as f32))
            .w(relative(1.0 / lane_count as f32))
            .h(px(height_px))
            .rounded(px(4.))
            .border_l_3()
            .border_color(color)
            // Tauri `timeline-panel.tsx:361-378`：块底 = 项目色 16% 淡染，左侧
            // 3px 实色边；文字用默认前景（项目色文字在绿/橙/青淡底上几乎不可读），
            // 完成态整块 50% 透明 + 删除线。
            .bg(color.opacity(0.16))
            .px(px(4.))
            .py(px(2.))
            .overflow_hidden()
            .cursor_pointer()
            .text_size(crate::theme::font(11.))
            .text_color(p.ink)
            .when(done, |style| style.opacity(0.5).line_through())
            .child(div().truncate().child(title))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_detail(task_id, window, cx);
            }))
            .on_drag(
                TimelineDrag {
                    task_id,
                    kind: TimelineDragKind::Move,
                },
                |_drag, _offset, _window, cx| cx.new(|_| TimelineDragGhost),
            );

        // 底边 6px 热区：拖拽改时长（块体其余部分负责移动）。
        if height_px >= 22.0 {
            el = el.child(
                div()
                    .id(SharedString::from(format!("timeline-resize-{task_id}")))
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .h(px(6.))
                    .on_drag(
                        TimelineDrag {
                            task_id,
                            kind: TimelineDragKind::Resize,
                        },
                        |_drag, _offset, _window, cx| cx.new(|_| TimelineDragGhost),
                    ),
            );
        }
        el.into_any_element()
    }
    /// 拖拽中的落点预览块（已吸附；松手前不落库）。
    pub(super) fn timeline_preview_block(
        &self,
        preview: &TimelinePreview,
        day_start: i64,
        p: &Palette,
    ) -> AnyElement {
        let rel_start = (preview.start_ms - day_start) as f64;
        let rel_end = rel_start + preview.duration_min as f64 * 60_000.0;
        let top = rel_start.clamp(0.0, DAY_MS as f64) / DAY_MS as f64;
        let bottom = rel_end.clamp(0.0, DAY_MS as f64) / DAY_MS as f64;
        let top_px = (top * 24.0 * f64::from(logic::HOUR_PX)) as f32;
        let height_px =
            (((bottom - top).max(0.0) * 24.0 * f64::from(logic::HOUR_PX)) as f32).max(18.0);
        div()
            .absolute()
            .top(px(top_px))
            .left(px(0.))
            .right(px(0.))
            .h(px(height_px))
            .rounded(px(4.))
            .border_1()
            .border_color(preview.color)
            .bg(preview.color.opacity(0.24))
            .px(px(4.))
            .py(px(2.))
            .overflow_hidden()
            .text_size(crate::theme::font(11.))
            // 与落定块同口径：文字用默认前景，完成态整块弱化。
            .text_color(p.ink)
            .when(preview.done, |style| style.opacity(0.5).line_through())
            .child(div().truncate().child(preview.title.clone()))
            .into_any_element()
    }
    /// 记录拖拽起点（首个 drag_move）并把当前吸附落点写入预览。
    pub(super) fn update_timeline_preview(
        &mut self,
        event: &DragMoveEvent<TimelineDrag>,
        anchor_ms: i64,
        day_count: i64,
        cx: &mut Context<Self>,
    ) {
        let drag = *event.drag(cx);
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let Some(task) = snapshot.tasks.iter().find(|task| task.id == drag.task_id) else {
            return;
        };
        let Some(block) = logic::task_time_block(task) else {
            return;
        };
        let Some(from_index) = logic::block_day_index(&block, anchor_ms, day_count) else {
            return;
        };
        let position = event.event.position;
        let (origin_position, origin_start, origin_duration) = match self.timeline_drag_origin {
            Some((task_id, start, start_ms, duration)) if task_id == drag.task_id => {
                (start, start_ms, duration)
            }
            _ => {
                self.timeline_drag_origin =
                    Some((drag.task_id, position, block.start_ms, block.duration_min));
                (position, block.start_ms, block.duration_min)
            }
        };
        let delta_x = f32::from(position.x - origin_position.x) as f64;
        let delta_y = f32::from(position.y - origin_position.y) as f64;
        let column_width = f32::from(event.bounds.size.width) as f64 / day_count.max(1) as f64;

        let (start_ms, duration_min) = match drag.kind {
            TimelineDragKind::Move => {
                let (start, _) = logic::resolve_timeslot_move(
                    &block,
                    from_index,
                    day_count,
                    delta_x,
                    delta_y,
                    logic::HOUR_PX as f64,
                    column_width,
                );
                (start, origin_duration)
            }
            TimelineDragKind::Resize => (
                origin_start,
                logic::resolve_timeslot_resize(origin_duration, delta_y, logic::HOUR_PX as f64),
            ),
        };
        let moved = logic::TaskTimeBlock {
            start_ms,
            duration_min,
            ..block.clone()
        };
        let day_index = logic::block_day_index(&moved, anchor_ms, day_count).unwrap_or(from_index);
        let color = task
            .project_id
            .and_then(|id| {
                snapshot
                    .projects
                    .iter()
                    .find(|project| project.id == id)
                    .map(|project| project_color(&project.hex_color))
            })
            .unwrap_or_else(|| Palette::current(cx).accent);
        let next = TimelinePreview {
            task_id: drag.task_id,
            day_index,
            start_ms,
            duration_min,
            title: task.title.clone(),
            done: task.done != 0,
            color,
        };
        if self.timeline_preview.as_ref() != Some(&next) {
            self.timeline_preview = Some(next);
            cx.notify();
        }
    }
    /// 松手：把预览落点折算成写库字段（已吸附），无变化则什么都不做。
    pub(super) fn commit_timeline_drag(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.timeline_preview.take() else {
            self.timeline_drag_origin = None;
            return;
        };
        self.timeline_drag_origin = None;
        let Some(task) = self.snapshot.as_ref().and_then(|snapshot| {
            snapshot
                .tasks
                .iter()
                .find(|task| task.id == preview.task_id)
                .cloned()
        }) else {
            cx.notify();
            return;
        };
        let Some(patch) = logic::timeslot_patch(&task, preview.start_ms, preview.duration_min)
        else {
            self.notice = Some("时段没有变化".into());
            cx.notify();
            return;
        };
        let mut payload = serde_json::Map::new();
        if let Some(value) = patch.start_date {
            payload.insert("start_date".to_string(), value.into());
        }
        if let Some(value) = patch.due_date {
            payload.insert("due_date".to_string(), value.into());
        }
        if let Some(value) = patch.duration_minutes {
            payload.insert("duration_minutes".to_string(), value.into());
        }
        let message = if patch.due_date.is_some() {
            "时段已调整（截止时刻同步）"
        } else {
            "时段已调整"
        };
        self.patch_task(
            preview.task_id,
            serde_json::Value::Object(payload),
            message,
            cx,
        );
    }
    /// 年档：12 个迷你月历（3×4），点日切回月档。
    pub(super) fn calendar_year_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let year = Local
            .timestamp_millis_opt(self.calendar_month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive()
            .year();
        let today = date_utils::start_of_day(self.now_ms());
        let tasks = self.visible_tasks_shared();
        self.ensure_calendar_index(&tasks);
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let year_prefix = format!("{year}-");
        let by_day: HashMap<&str, usize> = calendar_index
            .by_day
            .iter()
            .filter(|(key, _)| key.starts_with(&year_prefix))
            .map(|(key, items)| (key.as_str(), items.len()))
            .collect();
        let year_count: usize = by_day.values().sum();
        // A15：春节（农历正月初一）红杠 / 初一蓝杠。366 次农历换算按年缓存，
        // 跨年/首次进入才重算（旧实现每帧跑满 366 次）。
        let lunar_marks = {
            let cached = self.year_lunar_cache.borrow().clone();
            match cached {
                Some((cached_year, marks)) if cached_year == year => marks,
                _ => {
                    let mut marks: HashMap<String, bool> = HashMap::new();
                    for index in 0..366 {
                        let day = month_start(
                            Local
                                .with_ymd_and_hms(year, 1, 1, 0, 0, 0)
                                .single()
                                .map(|dt| dt.timestamp_millis())
                                .unwrap_or(self.calendar_month),
                        ) + index * DAY_MS;
                        let Some(dt) = Local.timestamp_millis_opt(day).single() else {
                            continue;
                        };
                        if dt.date_naive().year() != year {
                            break;
                        }
                        if let Some(lunar) = crate::lunar::solar_to_lunar(dt.date_naive())
                            && lunar.day == 1
                            && !lunar.is_leap_month
                        {
                            marks.insert(date_utils::day_key(day), lunar.month == 1);
                        }
                    }
                    let marks = std::rc::Rc::new(marks);
                    *self.year_lunar_cache.borrow_mut() = Some((year, marks.clone()));
                    marks
                }
            }
        };
        let header = self.calendar_nav_header(
            &p,
            format!("{year} 年 · {}", crate::lunar::lunar_year_label(year)),
            year_count,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, -12);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_month = month_start(today);
                this.calendar_day = Some(today);
                this.calendar_sub_mode = CalendarSubMode::Month;
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, 12);
                cx.notify();
            }),
            cx,
        );

        let january = month_start(
            Local
                .with_ymd_and_hms(year, 1, 1, 0, 0, 0)
                .single()
                .map(|dt| dt.timestamp_millis())
                .unwrap_or(self.calendar_month),
        );
        let mut rows = div().flex().flex_col().gap(px(8.)).flex_1().min_h_0();
        for row in 0..4 {
            let mut line = div().flex().gap(px(8.));
            for column in 0..3 {
                let month_index = row * 3 + column;
                let month = shift_month(january, month_index);
                let first = Local
                    .timestamp_millis_opt(month)
                    .single()
                    .unwrap_or_else(Local::now)
                    .date_naive();
                let offset = first.weekday().num_days_from_monday() as i64;
                let grid_start = month - offset * DAY_MS;
                let mut cells = div().flex().flex_col().gap(px(1.));
                for week in 0..6 {
                    let mut line_cells = div().flex().gap(px(1.));
                    for weekday in 0..7 {
                        let index = week * 7 + weekday;
                        let day = grid_start + index as i64 * DAY_MS;
                        let dt = Local
                            .timestamp_millis_opt(day)
                            .single()
                            .unwrap_or_else(Local::now)
                            .date_naive();
                        let in_month = dt.month() == first.month() && dt.year() == first.year();
                        let key = date_utils::day_key(day);
                        let count = by_day.get(key.as_str()).copied().unwrap_or(0);
                        let weekend = dt.weekday().num_days_from_monday() >= 5;
                        let weekend_color = if p.dark {
                            Hsla::from(gpui_kit::rgb(0x38bdf8))
                        } else {
                            Hsla::from(gpui_kit::rgb(0x0284c7))
                        };
                        let lunar_mark = lunar_marks.get(&key).copied();
                        let day_id = day;
                        let mut cell = div()
                            .id(("year-day", month_index as usize * 42 + index as usize))
                            .flex_1()
                            .h(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(3.))
                            .text_size(crate::theme::font(9.))
                            .cursor_pointer()
                            .text_color(if day == today {
                                p.on_accent
                            } else if in_month && weekend {
                                weekend_color
                            } else if in_month {
                                p.ink
                            } else {
                                p.faint
                            })
                            .bg(if day == today { p.accent } else { p.card() })
                            .child(dt.day().to_string())
                            .when_some(lunar_mark, |cell, spring| {
                                cell.child(
                                    div()
                                        .absolute()
                                        .bottom(px(2.))
                                        .left(relative(0.5))
                                        .ml(px(-6.))
                                        .h(px(2.))
                                        .w(px(12.))
                                        .rounded(px(1.))
                                        .bg(if spring {
                                            Hsla::from(gpui_kit::rgb(0xf43f5e))
                                        } else {
                                            Hsla::from(gpui_kit::rgb(0x0ea5e9))
                                        }),
                                )
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.calendar_month = month_start(day_id);
                                this.calendar_day = Some(day_id);
                                this.calendar_sub_mode = CalendarSubMode::Month;
                                cx.notify();
                            }));
                        if count > 0 && day != today {
                            cell = cell.border_b_2().border_color(p.accent);
                        }
                        line_cells = line_cells.child(cell);
                    }
                    cells = cells.child(line_cells);
                }
                line = line.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .p(px(8.))
                        .rounded(px(theme::RADIUS_MD))
                        .border_1()
                        .border_color(p.stroke)
                        .child(
                            div()
                                .id(("year-month", month_index as usize))
                                .text_size(crate::theme::font(FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .cursor_pointer()
                                .hover(|style| style.text_color(p.accent))
                                .child(format!("{} 月", first.month()))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.calendar_month = month;
                                    this.calendar_day = Some(month);
                                    this.calendar_sub_mode = CalendarSubMode::Month;
                                    cx.notify();
                                })),
                        )
                        .child(cells),
                );
            }
            rows = rows.child(line);
        }
        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(self.today_strip(&p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(crate::ui::scrollbar::glide_driver(
                        &self.calendar_year_scroll,
                        crate::ui::smooth_scroll::glide_key("calendar-year"),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .id("calendar-year-scroll")
                            .track_scroll(&self.calendar_year_scroll)
                            .overflow_y_scroll()
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                                this.calendar_wheel_input(event, CalendarWheelTarget::Year, cx);
                            }))
                            .p(px(12.))
                            .child(rows),
                    )
                    .child(
                        crate::ui::scrollbar::scrollbar(
                            "calendar-year-scrollbar",
                            &self.calendar_year_scroll,
                            p.dark,
                        )
                        .glide_key(crate::ui::smooth_scroll::glide_key("calendar-year")),
                    ),
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }
    /// 议程档：整月按日分组的滚动列表。
    pub(super) fn calendar_agenda_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let month = self.calendar_month;
        let first = Local
            .timestamp_millis_opt(month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let tasks = self.visible_tasks_shared();
        let field = self.calendar_date_field;
        // P1 审计：议程行模型/行高按（任务 Rc, 月份, 日期口径）缓存，不再逐帧重建。
        let stale = !self.agenda_cache.borrow().as_ref().is_some_and(|cached| {
            std::rc::Rc::ptr_eq(&cached.tasks, &tasks)
                && cached.month == month
                && cached.field == field
        });
        if stale {
            self.ensure_calendar_index(&tasks);
            let calendar_index = self.calendar_index.borrow();
            let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
            let month_prefix = format!("{}-{:02}-", first.year(), first.month());
            let mut day_keys: Vec<(&str, &Vec<usize>)> = calendar_index
                .by_day
                .iter()
                .filter(|(key, _)| key.starts_with(&month_prefix))
                .map(|(key, items)| (key.as_str(), items))
                .collect();
            day_keys.sort_by(|left, right| left.0.cmp(right.0));
            let total: usize = day_keys.iter().map(|(_, items)| items.len()).sum();
            let mut rows: Vec<AgendaRow> = Vec::new();
            for (_, indices) in day_keys {
                let mut day_indices: Vec<usize> = indices.clone();
                day_indices
                    .sort_by_key(|index| calendar_task_date(&tasks[*index], field).unwrap_or(0));
                let day = day_indices
                    .first()
                    .and_then(|index| calendar_task_date(&tasks[*index], field))
                    .map(date_utils::start_of_day)
                    .unwrap_or(month);
                let dt = Local
                    .timestamp_millis_opt(day)
                    .single()
                    .unwrap_or_else(Local::now)
                    .date_naive();
                let is_today = day == date_utils::start_of_day(self.now_ms());
                rows.push(AgendaRow::Header {
                    label: format!("{} 月 {} 日", dt.month(), dt.day()),
                    count: day_indices.len(),
                    today: is_today,
                });
                for task_index in day_indices {
                    let task = &tasks[task_index];
                    let time = calendar_task_date(task, field)
                        .and_then(|due| Local.timestamp_millis_opt(due).single())
                        .map(|dt| dt.format("%H:%M").to_string())
                        .unwrap_or_default();
                    rows.push(AgendaRow::Task { task_index, time });
                }
            }
            let rows = std::rc::Rc::new(rows);
            let sizes = std::rc::Rc::new(
                rows.iter()
                    .map(|row| {
                        let height = match row {
                            AgendaRow::Header { .. } => 30.,
                            AgendaRow::Task { .. } => 44.,
                        };
                        size(px(1280.), px(height))
                    })
                    .collect::<Vec<_>>(),
            );
            let content_height: f32 = sizes.iter().map(|size| f32::from(size.height)).sum();
            *self.agenda_cache.borrow_mut() = Some(AgendaCache {
                tasks: tasks.clone(),
                month,
                field,
                rows,
                sizes,
                content_height,
                total,
            });
        }
        let agenda_cache = self.agenda_cache.borrow();
        let agenda_cache = agenda_cache.as_ref().expect("议程缓存已建立");
        let total = agenda_cache.total;
        let header = self.calendar_nav_header(
            &p,
            format!("{} 年 {} 月", first.year(), first.month()),
            total,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, -1);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_month = month_start(today);
                this.calendar_day = Some(today);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, 1);
                cx.notify();
            }),
            cx,
        );

        // 扁平化成虚拟列表行：日头 30 + 任务行 44（只渲染可见窗口）。
        let body: AnyElement = if agenda_cache.rows.is_empty() {
            div()
                .py(px(48.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("本月没有带截止日期的任务"),
                )
                .child(
                    widgets::button(&p, "agenda-empty-new", "新建任务", ButtonKind::Primary)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_create(window, cx)
                        })),
                )
                .into_any_element()
        } else {
            let rows_for_render = agenda_cache.rows.clone();
            let tasks_for_render = agenda_cache.tasks.clone();
            let sizes = agenda_cache.sizes.clone();
            let content_height = agenda_cache.content_height;
            let list = v_virtual_list(
                cx.entity(),
                "calendar-agenda-rows",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| {
                            this.render_agenda_row(&rows_for_render, &tasks_for_render, index, cx)
                        })
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.agenda_scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            div()
                .flex_1()
                .min_h_0()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.agenda_scroll,
                    &self.agenda_scroll,
                    cx.entity().entity_id(),
                    crate::ui::smooth_scroll::glide_key("agenda"),
                ))
                .child(list)
                .child(
                    crate::ui::scrollbar::scrollbar(
                        "agenda-scrollbar",
                        &self.agenda_scroll,
                        p.dark,
                    )
                    .content(px(content_height))
                    .glide_key(crate::ui::smooth_scroll::glide_key("agenda")),
                )
                .into_any_element()
        };

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(self.today_strip(&p))
            // 虚拟列表需要 display:flex 的中间层才能解析 flex_1（裸 div 会让
            // body 高度塌成 0，议程曾因此整块空白）。
            .child(div().flex().flex_col().flex_1().min_h_0().child(body));
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(card)
            .into_any_element()
    }
    /// 议程虚拟列表单行渲染（日头 / 任务行）。
    ///
    /// 任务行按 Tauri `CalendarTaskRow` 版式：两行（标题 + 标签/项目/提醒/
    /// 描述元信息）、行尾时刻或逾期红标、优先级左缘竖条、整行右键菜单。
    pub(super) fn render_agenda_row(
        &self,
        rows: &[AgendaRow],
        tasks: &[TodoTaskListItem],
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        match rows.get(index) {
            Some(AgendaRow::Header {
                label,
                count,
                today,
            }) => div()
                .h(px(30.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(6.))
                .bg(p.accent_soft())
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if *today { p.accent } else { p.ink })
                        .child(label.clone()),
                )
                .child(widgets::count_pill(&p, count.to_string()))
                .into_any_element(),
            Some(AgendaRow::Task { task_index, time }) => {
                let task = &tasks[*task_index];
                let id = task.id;
                let done = task.done != 0;
                let today_zero = crate::logic::today_zero();
                let overdue = !done && task.due_date.is_some_and(|due| due < today_zero);
                let snapshot = self.snapshot.as_ref();
                let projects = self.project_map_shared();
                let project = task.project_id.and_then(|pid| projects.get(&pid).cloned());
                let label_map = self.label_map_shared();
                let label = snapshot
                    .and_then(|snapshot| snapshot.task_primary_label.get(&id))
                    .and_then(|label_id| label_map.get(label_id).cloned());
                let reminder = snapshot
                    .and_then(|snapshot| snapshot.task_reminders.get(&id))
                    .and_then(|rows| crate::logic::display_reminder(rows, self.now_ms(), done));
                let has_description = task
                    .description
                    .as_deref()
                    .is_some_and(|text| !text.trim().is_empty());
                let title = task.title.clone();
                let time = time.clone();
                let due_label = task.due_date.and_then(|due| {
                    Local
                        .timestamp_millis_opt(due)
                        .single()
                        .map(|dt| dt.format("%m-%d").to_string())
                });
                let priority = task.priority;

                let mut meta = div().flex().items_center().gap(px(6.));
                if let Some((name, color)) = label {
                    meta = meta.child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(color))
                            .child(name),
                    );
                }
                if let Some((name, color)) = project {
                    meta = meta.child(
                        div()
                            .flex_shrink_0()
                            .max_w(px(110.))
                            .truncate()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(color)
                            .child(name),
                    );
                }
                if let Some(reminder) = reminder {
                    // Tauri ReminderChip：未来 Bell muted；已到期未完成 BellRing 红态。
                    let color = if reminder.fired { p.danger } else { p.faint };
                    meta = meta.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(color)
                            .child(widgets::icon(
                                if reminder.fired {
                                    "icons/bell-ring.svg"
                                } else {
                                    "icons/bell.svg"
                                },
                                11.,
                                color,
                            ))
                            .child(reminder.clock),
                    );
                }
                if has_description {
                    meta = meta.child(widgets::icon(icons::WRAP, 11., p.faint));
                }

                let trailing = if overdue {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .rounded(px(RADIUS))
                        .bg(p.danger.opacity(0.1))
                        .px(px(4.))
                        .py(px(1.))
                        .text_size(crate::theme::font(11.))
                        .text_color(p.danger)
                        .child(widgets::icon(icons::CALENDAR_CLOCK, 11., p.danger))
                        .child(due_label.unwrap_or_default())
                        .into_any_element()
                } else {
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(10.))
                        .text_color(p.muted)
                        .child(time)
                        .into_any_element()
                };

                div()
                    .id(("agenda-task", id as usize))
                    .relative()
                    .h(px(44.))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(p.stroke)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover))
                    .child(
                        div()
                            .absolute()
                            .left(px(3.))
                            .top(px(8.))
                            .bottom(px(8.))
                            .w(px(3.))
                            .rounded(px(2.))
                            .bg(theme::priority_color(priority)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font(13.))
                                    .text_color(if done { p.faint } else { p.ink })
                                    .when(done, |style| style.line_through())
                                    .child(title),
                            )
                            .child(meta),
                    )
                    .child(trailing)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.open_task_menu(id, event.position, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.reveal_task(id, window, cx);
                    }))
                    .into_any_element()
            }
            None => div().into_any_element(),
        }
    }
    /// 日历右栏：选中日（未选中则今天）的任务清单。
    ///
    /// 与月历同一份 `visible_tasks()` 派生，按 due_date 落日；点击行直接打开
    /// 右侧详情面板（与列表行同一入口，不另开浮层）。
    /// 日历右栏：当前范围任务的分组清单（A1，Tauri VirtualGroupedList 同口径）。
    ///
    /// 月/周按日分组；年按月分节。行模型只存任务下标（Rc 快照共享，不克隆任务），
    /// 走 `v_virtual_list`，选中日变更时定位到对应日分组头。
    pub(super) fn calendar_range_panel(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let now = self.now_ms();
        let today = date_utils::start_of_day(now);
        let selected = self.calendar_day.unwrap_or(today);
        let field = self.calendar_date_field;
        let tasks = self.visible_tasks_shared();
        let month_anchor = month_start(self.calendar_month);
        let anchor_date = Local
            .timestamp_millis_opt(month_anchor)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let year = anchor_date.year();
        let year_start = NaiveDate::from_ymd_opt(year, 1, 1)
            .and_then(|date| {
                Local
                    .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                    .single()
            })
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(month_anchor);
        let next_year_start = NaiveDate::from_ymd_opt(year + 1, 1, 1)
            .and_then(|date| {
                Local
                    .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                    .single()
            })
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(month_anchor);

        // 范围键与选中日无关：点任一天只改高亮/定位，不应重建行模型；
        // Week 用周首、Year 用年初、Month 用月首（P13）。
        let (range_start, range_end, range_title) = match self.calendar_sub_mode {
            CalendarSubMode::Week => {
                let start = date_utils::start_of_week(selected);
                (start, start + 7 * DAY_MS, "本周任务".to_string())
            }
            CalendarSubMode::Year => (year_start, next_year_start, format!("{year} 年的任务")),
            _ => (
                month_anchor,
                shift_month(month_anchor, 1),
                format!("{} 年 {} 月的任务", anchor_date.year(), anchor_date.month()),
            ),
        };
        let cached = self
            .calendar_panel_cache
            .borrow()
            .as_ref()
            .and_then(|cache| {
                (std::rc::Rc::ptr_eq(&cache.tasks, &tasks)
                    && cache.sub_mode == self.calendar_sub_mode
                    && cache.range_start == range_start
                    && cache.field == field
                    && cache.today == today)
                    .then(|| {
                        (
                            cache.rows.clone(),
                            cache.sizes.clone(),
                            cache.total,
                            cache.title.clone(),
                        )
                    })
            });
        let (rows, sizes, total, title) = if let Some(cached) = cached {
            cached
        } else {
            let title = range_title;

            // day start → 任务下标（BTreeMap 保证日序）。
            let mut groups: std::collections::BTreeMap<i64, Vec<usize>> =
                std::collections::BTreeMap::new();
            for (index, task) in tasks.iter().enumerate() {
                let Some(ms) = calendar_task_date(task, field) else {
                    continue;
                };
                if ms < range_start || ms >= range_end {
                    continue;
                }
                groups
                    .entry(date_utils::start_of_day(ms))
                    .or_default()
                    .push(index);
            }
            let total: usize = groups.values().map(Vec::len).sum();

            let mut rows: Vec<CalendarPanelRow> = Vec::with_capacity(total + groups.len() * 2);
            let mut last_month: Option<u32> = None;
            for (day_ms, indices) in groups {
                let date = Local
                    .timestamp_millis_opt(day_ms)
                    .single()
                    .map(|dt| dt.date_naive());
                if self.calendar_sub_mode == CalendarSubMode::Year
                    && let Some(date) = date
                    && last_month != Some(date.month())
                {
                    last_month = Some(date.month());
                    rows.push(CalendarPanelRow::Month(day_ms));
                }
                rows.push(CalendarPanelRow::Day {
                    day: day_ms,
                    count: indices.len(),
                });
                for index in indices {
                    let time = calendar_task_date(&tasks[index], field).and_then(|ms| {
                        let dt = Local.timestamp_millis_opt(ms).single()?;
                        if dt.hour() == 0 && dt.minute() == 0 {
                            None
                        } else {
                            Some(SharedString::from(dt.format("%H:%M").to_string()))
                        }
                    });
                    rows.push(CalendarPanelRow::Task { index, time });
                }
            }

            let rows = std::rc::Rc::new(rows);
            let sizes = std::rc::Rc::new(
                rows.iter()
                    .map(|row| {
                        let height = match row {
                            CalendarPanelRow::Task { .. } => ROW_HEIGHT,
                            CalendarPanelRow::Day { .. } | CalendarPanelRow::Month(_) => {
                                GROUP_HEADER_HEIGHT
                            }
                        };
                        size(px(320.), px(height))
                    })
                    .collect::<Vec<_>>(),
            );
            *self.calendar_panel_cache.borrow_mut() = Some(CalendarPanelCache {
                tasks: tasks.clone(),
                sub_mode: self.calendar_sub_mode,
                range_start,
                field,
                today,
                rows: rows.clone(),
                sizes: sizes.clone(),
                total,
                title: title.clone(),
            });
            (rows, sizes, total, title)
        };

        // 选中日定位（仅变更时执行一次）。
        if self.calendar_panel_scrolled_day.get() != Some(selected)
            && let Some(index) = rows.iter().position(
                |row| matches!(row, CalendarPanelRow::Day { day, .. } if *day == selected),
            )
        {
            self.calendar_panel_scrolled_day.set(Some(selected));
            self.calendar_panel_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }

        let mut card = widgets::card(p)
            .flex()
            .flex_col()
            .w(px(theme::DETAILS_WIDTH))
            .min_w(px(theme::DETAILS_WIDTH));
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .px(px(SPACE_LG))
            .py(px(SPACE_MD))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(widgets::count_pill(p, total.to_string()));
        if total > 0 {
            header = header.child(div().flex_1()).child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("点击日期定位"),
            );
        }
        card = card.child(header);

        if total == 0 {
            return card
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(SPACE_SM))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("此范围没有带日期的任务"),
                        )
                        .child(
                            widgets::button(
                                p,
                                "cal-range-create",
                                "新建任务",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.pending_calendar_create = Some(selected);
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .into_any_element();
        }

        let tasks_for_render = tasks.clone();
        let rows_for_render = rows.clone();
        let palette = *p;
        let content_height: f32 = sizes.iter().map(|row| f32::from(row.height)).sum();
        let panel_key = crate::ui::smooth_scroll::glide_key("calendar-panel");
        let list = v_virtual_list(
            cx.entity(),
            "calendar-range-rows",
            sizes,
            move |this, range, _window, cx| {
                range
                    .map(|index| {
                        this.calendar_range_row(
                            &palette,
                            &tasks_for_render,
                            &rows_for_render,
                            index,
                            today,
                            selected,
                            field,
                            cx,
                        )
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.calendar_panel_scroll)
        .flex_1()
        .min_h_0()
        .w_full();
        card.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .relative()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.calendar_panel_scroll,
                    &self.calendar_panel_scroll,
                    cx.entity().entity_id(),
                    panel_key,
                ))
                .child(list)
                .child(
                    crate::ui::scrollbar::scrollbar(
                        "calendar-panel-scrollbar",
                        &self.calendar_panel_scroll,
                        p.dark,
                    )
                    .content(px(content_height))
                    .glide_key(panel_key),
                ),
        )
        .into_any_element()
    }
    /// 日历右栏单行：月份小节 / 日分组头 / 任务行。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn calendar_range_row(
        &self,
        p: &Palette,
        tasks: &[TodoTaskListItem],
        rows: &[CalendarPanelRow],
        index: usize,
        today: i64,
        selected: i64,
        _field: CalendarDateField,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &rows[index] {
            CalendarPanelRow::Month(day_ms) => {
                let label = Local
                    .timestamp_millis_opt(*day_ms)
                    .single()
                    .map(|dt| format!("{} 月", dt.date_naive().month()))
                    .unwrap_or_default();
                div()
                    .flex()
                    .items_center()
                    .h(px(GROUP_HEADER_HEIGHT))
                    .px(px(SPACE_LG))
                    .text_size(crate::theme::font(FONT_XS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(label)
                    .into_any_element()
            }
            CalendarPanelRow::Day { day: day_ms, count } => {
                let day = *day_ms;
                let is_today = day == today;
                let is_selected = day == selected;
                let count = *count;
                div()
                    .id(("cal-panel-day", day as usize))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .h(px(GROUP_HEADER_HEIGHT))
                    .px(px(SPACE_LG))
                    .when(is_selected, |row| row.bg(p.accent_soft()))
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day);
                        this.calendar_month = month_start(day);
                        this.calendar_panel_scrolled_day.set(None);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .font_weight(if is_today || is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                crate::theme::body_weight()
                            })
                            .text_color(if is_today { p.accent } else { p.ink })
                            .child(date_utils::calendar_group_label(day, today)),
                    )
                    .child(widgets::count_pill(p, count.to_string()))
                    .into_any_element()
            }
            CalendarPanelRow::Task { index, time } => {
                let task = &tasks[*index];
                let id = task.id;
                let done = task.done != 0;
                let snapshot = self.snapshot.as_ref();
                let projects = self.project_map_shared();
                let project = task.project_id.and_then(|pid| projects.get(&pid).cloned());
                let label_map = self.label_map_shared();
                let label = snapshot
                    .and_then(|snapshot| snapshot.task_primary_label.get(&id))
                    .and_then(|label_id| label_map.get(label_id).cloned());
                let reminder = snapshot
                    .and_then(|snapshot| snapshot.task_reminders.get(&id))
                    .and_then(|rows| crate::logic::display_reminder(rows, self.now_ms(), done));
                div()
                    .id(("cal-task", id as usize))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.select_task(id, window, cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.open_task_menu(id, event.position, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(widgets::checkbox(p, done, p.stroke_strong))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(if done { p.faint } else { p.ink })
                            .child(SharedString::from(task.title.clone())),
                    )
                    .when_some(label, |row, (name, color)| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(3.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.muted)
                                .child(div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(color))
                                .child(name),
                        )
                    })
                    .when_some(project, |row, (name, color)| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .max_w(px(88.))
                                .truncate()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(color)
                                .child(name),
                        )
                    })
                    .when_some(reminder, |row, reminder| {
                        let color = if reminder.fired { p.danger } else { p.faint };
                        row.child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(2.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(color)
                                .child(widgets::icon(
                                    if reminder.fired {
                                        "icons/bell-ring.svg"
                                    } else {
                                        "icons/bell.svg"
                                    },
                                    11.,
                                    color,
                                ))
                                .child(reminder.clock),
                        )
                    })
                    .when_some(time.clone(), |row, time| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(time),
                        )
                    })
                    .into_any_element()
            }
        }
    }
}
