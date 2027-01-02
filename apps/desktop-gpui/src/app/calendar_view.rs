//! 日历与时间轴渲染/交互。
//!
//! 拆自 `app.rs`（R5）：月/周/时间轴/年/议程/范围面板与拖拽；
//! 数据仍来自 OrbitApp 快照与日历索引缓存。

use super::*;

/// 日历任务行高度（Tauri `CalendarTaskRow` 固定 h-11=44）。
const CALENDAR_TASK_ROW_HEIGHT: f32 = 44.;
/// 日历右栏/议程日分组头高度（Tauri `DayHeaderRow`：py-1.5 + 行底 4 → 36）。
const CALENDAR_DAY_HEADER_HEIGHT: f32 = 36.;
/// 年视图右栏月份小节头高度（Tauri `MonthSection`：py-1.5 + 行底 4 → 32）。
const CALENDAR_MONTH_HEADER_HEIGHT: f32 = 32.;

/// R82：日历选中日（非今天）柔光底色——绝对定位铺满单元格、不参与布局；
/// 120ms 淡入（与命令面板 R79 / 搜索 R80 / 侧栏 R81 选中过渡同源，减弱动效 duration=0 直接落位）。
fn calendar_selected_tint(day: i64, p: &Palette) -> AnyElement {
    let fade_ms = motion::duration(std::time::Duration::from_millis(120));
    div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .right(px(0.))
        .bottom(px(0.))
        .rounded(px(crate::theme::radius_control()))
        .bg(p.accent_soft())
        .with_animation(
            ElementId::Name(format!("cal-day-sel-{day}").into()),
            Animation::new(fade_ms),
            |el, delta| el.opacity(delta),
        )
        .into_any_element()
}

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
        // 滚轮连续翻页必须即时落位，否则每步重播转场会让整页抖动/闪动。
        self.calendar_reveal_dir = 0.;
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
    pub(super) fn calendar_card(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let card = match self.calendar_sub_mode {
            CalendarSubMode::Month => self.calendar_month_card(&p, window, cx),
            CalendarSubMode::Week => self.calendar_week_card(&p, cx),
            CalendarSubMode::Timeline => self.calendar_timeline_card(&p, cx),
            CalendarSubMode::Year => self.calendar_year_card(&p, window, cx),
            CalendarSubMode::Agenda => self.calendar_agenda_card(&p, cx),
        };
        let has_today_strip = self.snapshot.is_some() && {
            let stats = self.stats();
            stats.today_done > 0
                || stats.today_planned_minutes.max(0) > 0
                || self.capacity_minutes.is_some()
        };
        // 工具栏与今日条保持静止，不参与切换动画；只有内容卡片可能做无淡入的方向轻横移。
        // dir == 0 表示即时切换（滚轮翻页 / 子模式切换 / 回到今天），不再整页淡入闪现。
        let dir = self.calendar_reveal_dir;
        let body: AnyElement = if crate::theme::reduced_motion() {
            card
        } else if dir == 0. {
            // R74：密度档切换（月/周/时间轴/年/议程）内容区不再硬切——160ms 轻落位
            // （0.60→1.0 不透明度 + 4px 上移，与详情换任务/设置换分区同档）；
            // 滚轮翻页 / 回到今天不递增 mode_seq，仍即时落位。
            if self.calendar_mode_seq == 0 {
                card
            } else {
                let key = format!("cal-mode-switch-{}", self.calendar_mode_seq);
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(card)
                    .with_animation(
                        ElementId::Name(key.into()),
                        Animation::new(motion::duration(std::time::Duration::from_millis(
                            motion::SWITCH_MS,
                        ))),
                        |element, progress| {
                            let (opacity, offset) = motion::switch_reveal(progress);
                            element.opacity(opacity).top(px(offset))
                        },
                    )
                    .into_any_element()
            }
        } else {
            let (mode, anchor) = match self.calendar_sub_mode {
                CalendarSubMode::Month => ("month", self.calendar_month),
                CalendarSubMode::Week => ("week", self.calendar_day.unwrap_or(self.calendar_month)),
                CalendarSubMode::Timeline => {
                    ("timeline", self.calendar_day.unwrap_or(self.calendar_month))
                }
                CalendarSubMode::Year => ("year", self.calendar_month),
                CalendarSubMode::Agenda => ("agenda", self.calendar_month),
            };
            let reveal_key = format!("cal-reveal-{mode}-{anchor}");
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(card)
                .with_animation(
                    ElementId::Name(reveal_key.into()),
                    // R74：弹簧单次取用（线性时钟 + 闭包内 spring_progress）。
                    motion::spring_animation(motion::CALENDAR_PERIOD_MS),
                    move |element, delta| {
                        let progress = motion::spring_progress(delta);
                        element.left(px(motion::slide_only_offset(
                            dir,
                            progress,
                            motion::VIEW_SLIDE_PX,
                        )))
                    },
                )
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_MD))
            .child(self.calendar_toolbar(&p, cx))
            .when(has_today_strip, |column| {
                column.child(self.today_strip(&p, cx))
            })
            .child(body)
            .into_any_element()
    }
    /// 日历外层工具栏（Tauri `calendar-view.tsx` 工具栏 1:1）：大标题 +
    /// 日期口径切换 + 五档密度切换（时间档内嵌跨度档）+ 议程/时间档的今天/节假日。
    pub(super) fn calendar_toolbar(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let today = date_utils::start_of_day(self.now_ms());
        let month_dt = Local
            .timestamp_millis_opt(self.calendar_month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let selected = self.calendar_day.unwrap_or(today);
        let week_start = date_utils::start_of_week(selected);
        let title = match self.calendar_sub_mode {
            CalendarSubMode::Month | CalendarSubMode::Agenda => {
                format!("{}年{}月", month_dt.year(), month_dt.month())
            }
            CalendarSubMode::Week => {
                let week_end = week_start + 6 * DAY_MS;
                let year = Local
                    .timestamp_millis_opt(week_start)
                    .single()
                    .map(|dt| dt.date_naive().year())
                    .unwrap_or_else(|| month_dt.year());
                format!(
                    "{year}年 {}",
                    date_utils::week_range_label(week_start, week_end)
                )
            }
            CalendarSubMode::Timeline => {
                let range_end = week_start + (self.calendar_span.max(1) - 1) * DAY_MS;
                let year = Local
                    .timestamp_millis_opt(week_start)
                    .single()
                    .map(|dt| dt.date_naive().year())
                    .unwrap_or_else(|| month_dt.year());
                format!(
                    "{year}年 {}",
                    date_utils::week_range_label(week_start, range_end)
                )
            }
            CalendarSubMode::Year => format!("{}年", month_dt.year()),
        };
        let mut controls = div().flex().items_center().gap(px(8.)).flex_shrink_0();
        controls = controls.child(self.calendar_mode_bar(&p, cx));
        if matches!(
            self.calendar_sub_mode,
            CalendarSubMode::Agenda | CalendarSubMode::Timeline
        ) {
            let keep_mode = self.calendar_sub_mode == CalendarSubMode::Timeline;
            controls = controls.child(
                widgets::button(&p, "cal-today-toolbar", "今天", ButtonKind::Secondary)
                    .h(px(32.))
                    .px(px(10.))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_go_today(keep_mode, cx);
                    })),
            );
            if self.calendar_sub_mode == CalendarSubMode::Agenda {
                controls = controls.child(
                    widgets::button_with_icon(
                        &p,
                        "cal-holiday-update",
                        "节假日",
                        icons::REFRESH,
                        ButtonKind::Secondary,
                    )
                    .h(px(32.))
                    .px(px(10.))
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.update_holidays_now(cx);
                        },
                    )),
                );
            }
        }
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .h(px(48.))
            .px(px(16.))
            .py(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(controls)
            .into_any_element()
    }
    /// 回到今天（Tauri `goToday(keepMode)`）：月/议程档切回月档，周/时间档保留当前档。
    pub(super) fn calendar_go_today(&mut self, keep_mode: bool, cx: &mut Context<Self>) {
        let today = date_utils::start_of_day(self.now_ms());
        self.calendar_reveal_dir = 0.;
        self.calendar_month = month_start(today);
        self.calendar_day = Some(today);
        self.calendar_panel_scrolled_day.set(None);
        self.timeline_preview = None;
        self.timeline_drag_origin = None;
        if !keep_mode {
            self.calendar_sub_mode = CalendarSubMode::Month;
        }
        if self.calendar_sub_mode == CalendarSubMode::Timeline {
            self.scroll_timeline_to_initial(cx);
        }
        cx.notify();
    }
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
    /// 日历工具栏分段控件：日期口径（开始/截止）+ 视图密度（月/周/时间/年/议程，
    /// 时间轴档内嵌跨度档）合并到同一条内嵌胶囊轨道。
    ///
    /// 选中块是内缩 2px 的圆角胶囊，不依赖外层 `overflow_hidden` 裁剪子背景，
    /// 任何选中位置都不会在轨道圆角处露出方形蓝角（旧版双分组「犄角」的根因）。
    pub(super) fn calendar_mode_bar(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let track_bg = if p.dark {
            p.background
        } else {
            p.on_card(p.ink.opacity(0.06))
        };
        let pill_radius = crate::theme::radius_segment_pill();
        let mut bar = div()
            .flex()
            .items_center()
            .h(px(32.))
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(crate::theme::radius_segment_track()))
            .bg(track_bg);
        let divider = |bar: Div| -> Div {
            bar.child(
                div()
                    .mx(px(2.))
                    .h(px(14.))
                    .w(px(1.))
                    .flex_shrink_0()
                    .bg(p.stroke),
            )
        };

        // 时间轴档按块起点排程，不显示「开始/截止」口径切换。
        if self.calendar_sub_mode != CalendarSubMode::Timeline {
            for field in [CalendarDateField::Start, CalendarDateField::Due] {
                let active = field == self.calendar_date_field;
                bar = bar.child({
                    let pill = div()
                        .id(SharedString::from(format!("cal-field-{}", field.key())))
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(28.))
                        .px(px(10.))
                        .rounded(px(pill_radius))
                        .cursor_pointer()
                        .text_size(crate::theme::font(12.))
                        .text_color(if active { p.on_accent } else { p.muted })
                        .when(active, |el| el.bg(p.accent))
                        .when(!active, |el| {
                            el.hover(move |style| style.bg(p.hover).text_color(p.ink))
                        })
                        .child(field.short_label())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.set_calendar_date_field(field, cx);
                        }));
                    widgets::keyboard_focus(pill, p.accent)
                        .role(Role::Button)
                        .aria_label(format!("按{}日期显示", field.short_label()))
                });
            }
            bar = divider(bar);
        }

        for mode in CalendarSubMode::ALL {
            // Tauri 把时间轴跨度档嵌在「时间」与「年」之间（同一分段轨道内）。
            if mode == CalendarSubMode::Year && self.calendar_sub_mode == CalendarSubMode::Timeline
            {
                bar = divider(bar);
                for (span, label) in [(1i64, "日"), (3, "三日"), (7, "周"), (14, "两周")] {
                    let active = self.calendar_span == span;
                    bar = bar.child({
                        let pill = div()
                            .id(SharedString::from(format!("cal-span-{span}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(pill_radius))
                            .cursor_pointer()
                            .text_size(crate::theme::font(12.))
                            .text_color(if active { p.on_accent } else { p.muted })
                            .when(active, |el| el.bg(p.accent))
                            .when(!active, |el| {
                                el.hover(move |style| style.bg(p.hover).text_color(p.ink))
                            })
                            .child(label)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.calendar_span = span;
                                this.timeline_preview = None;
                                this.timeline_drag_origin = None;
                                cx.notify();
                            }));
                        widgets::keyboard_focus(pill, p.accent)
                            .role(Role::Button)
                            .aria_label(format!("时间轴跨度：{label}"))
                    });
                }
                bar = divider(bar);
            }
            let active = mode == self.calendar_sub_mode;
            let icon = match mode {
                CalendarSubMode::Month => "icons/calendar-days.svg",
                CalendarSubMode::Week => "icons/columns-3.svg",
                CalendarSubMode::Timeline => "icons/hourglass.svg",
                CalendarSubMode::Year => "icons/calendar-range.svg",
                CalendarSubMode::Agenda => "icons/calendar-clock.svg",
            };
            let pill = div()
                .id(SharedString::from(format!("cal-mode-{}", mode.label())))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .h(px(28.))
                .px(px(10.))
                .rounded(px(pill_radius))
                .cursor_pointer()
                .text_size(crate::theme::font(12.))
                .text_color(if active { p.on_accent } else { p.muted })
                .when(active, |el| el.bg(p.accent))
                .when(!active, |el| {
                    el.hover(move |style| style.bg(p.hover).text_color(p.ink))
                })
                .child(widgets::glyph(icon, 14.))
                .child(mode.label())
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.calendar_sub_mode != mode {
                        // R74：切档递增代次，内容区播一次轻落位（见 calendar_card）。
                        this.calendar_mode_seq = this.calendar_mode_seq.wrapping_add(1);
                    }
                    this.calendar_sub_mode = mode;
                    // 切档即时落位：不继承上一次翻页方向，避免重播横移/淡入。
                    this.calendar_reveal_dir = 0.;
                    this.calendar_panel_scrolled_day.set(None);
                    if mode == CalendarSubMode::Agenda {
                        this.agenda_scrolled_month.set(None);
                    }
                    if mode == CalendarSubMode::Timeline {
                        this.scroll_timeline_to_initial(cx);
                    }
                    cx.notify();
                }));
            bar = bar.child(
                widgets::keyboard_focus(pill, p.accent)
                    .role(Role::Button)
                    .aria_label(format!("日历视图：{}", mode.label())),
            );
        }
        div().flex().items_center().child(bar).into_any_element()
    }
    /// 月/周/年头部的导航动作组（Tauri MonthCalendar headerActions）：
    /// 上一页/下一页 + 回到今天（LocateFixed）+ 更新节假日（RefreshCw），32px 图标钮。
    #[allow(clippy::too_many_arguments)]
    fn calendar_header_actions<P, N, T>(
        &self,
        p: &Palette,
        id_prefix: &'static str,
        prev: P,
        next: N,
        today: T,
        cx: &mut Context<Self>,
    ) -> Div
    where
        P: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        N: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        T: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        let p = *p;
        let prev_btn = widgets::icon_button(
            &p,
            SharedString::from(format!("{id_prefix}-prev")),
            "icons/chevron-left.svg",
            32.,
            false,
        )
        .aria_label("上一页")
        .on_click(prev);
        let next_btn = widgets::icon_button(
            &p,
            SharedString::from(format!("{id_prefix}-next")),
            "icons/chevron-right.svg",
            32.,
            false,
        )
        .aria_label("下一页")
        .on_click(next);
        let today_btn = widgets::icon_button(
            &p,
            SharedString::from(format!("{id_prefix}-today")),
            "icons/locate-fixed.svg",
            32.,
            false,
        )
        .on_click(today);
        let refresh_btn = widgets::icon_button(
            &p,
            SharedString::from(format!("{id_prefix}-refresh")),
            icons::REFRESH,
            32.,
            false,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.update_holidays_now(cx);
        }));
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(4.))
            .child(crate::ui::tooltip::trigger(
                SharedString::from(format!("{id_prefix}-prev-tip")),
                "上一页",
                prev_btn,
                cx,
            ))
            .child(crate::ui::tooltip::trigger(
                SharedString::from(format!("{id_prefix}-next-tip")),
                "下一页",
                next_btn,
                cx,
            ))
            .child(crate::ui::tooltip::trigger(
                SharedString::from(format!("{id_prefix}-today-tip")),
                "回到今天",
                today_btn,
                cx,
            ))
            .child(crate::ui::tooltip::trigger(
                SharedString::from(format!("{id_prefix}-refresh-tip")),
                "更新节假日数据",
                refresh_btn,
                cx,
            ))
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
    /// 建立/复用日历按日索引（P2）：可见下标 Rc 或日期口径变化才重扫。
    /// 索引值存快照任务下标，渲染按快照借任务（零整表 clone）。
    pub(super) fn ensure_calendar_index(&self, indices: &std::rc::Rc<Vec<usize>>) {
        let mut cache = self.calendar_index.borrow_mut();
        let stale = !cache.as_ref().is_some_and(|cached| {
            std::rc::Rc::ptr_eq(&cached.indices, indices)
                && cached.field == self.calendar_date_field
        });
        if stale {
            let tasks = self.snapshot_tasks();
            let mut by_day: HashMap<String, Vec<usize>> = HashMap::new();
            for &task_index in indices.iter() {
                let Some(task) = tasks.get(task_index) else {
                    continue;
                };
                if let Some(date) = calendar_task_date(task, self.calendar_date_field) {
                    by_day
                        .entry(date_utils::day_key(date))
                        .or_default()
                        .push(task_index);
                }
            }
            *cache = Some(CalendarIndex {
                indices: indices.clone(),
                field: self.calendar_date_field,
                by_day,
            });
        }
    }
    pub(super) fn calendar_month_card(
        &self,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let cell_density = logic::calendar_month_cell_density(
            logic::calendar_month_cell_height(f32::from(window.viewport_size().height)),
            crate::theme::font_scale(),
        );
        let month = self.calendar_month;
        let now_ms = self.now_ms();
        let today = date_utils::start_of_day(now_ms);
        let indices = self.visible_indices_shared();
        self.ensure_calendar_index(&indices);
        let tasks = self.snapshot_tasks();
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
        let selected_day = self.calendar_day.unwrap_or(today);
        let relative = date_utils::relative_label(selected_day, now_ms);
        let weekend_color = p.calendar_weekend();
        let off_day_bg = p.calendar_off_day_bg();
        let mut cells: Vec<AnyElement> = Vec::with_capacity(42);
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
            let is_weekend = dt.weekday().num_days_from_monday() >= 5;
            let day_id = day;
            let lunar_label = crate::lunar::day_sub_label(dt).unwrap_or_default();
            let holiday = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.holidays.get(&key))
                .cloned();
            let is_off_day = holiday.as_ref().is_some_and(|(is_holiday, _)| *is_holiday);
            let number_color = if is_today {
                p.on_accent
            } else if is_weekend {
                weekend_color
            } else {
                p.ink
            };
            let mut inner = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .gap(px(if cell_density.lunar { 4. } else { 2. }))
                .rounded(px(crate::theme::radius_control()));
            if is_today {
                inner = inner.bg(p.accent);
            } else {
                if is_off_day {
                    inner = inner.bg(off_day_bg);
                } else if holiday.is_some() {
                    inner = inner.bg(p.hover_strong);
                } else if !selected {
                    inner = inner.hover(move |style| style.bg(p.accent_soft()));
                }
                if selected {
                    // R82：选中日柔光底 120ms 淡入（描边保持即时；底色层绝对定位不参与布局）。
                    inner = inner
                        .border_2()
                        .border_color(p.accent)
                        .child(calendar_selected_tint(day, &p));
                }
            }
            if let Some((is_holiday, _)) = &holiday {
                inner = inner.child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .right(px(2.))
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(if *is_holiday {
                            p.holiday_bg()
                        } else {
                            p.workday_bg()
                        })
                        .text_size(crate::theme::font(9.))
                        .font_weight(FontWeight(800.))
                        .text_color(p.calendar_badge_fg())
                        .child(if *is_holiday { "休" } else { "班" }),
                );
            }
            inner = inner.child(
                div()
                    .relative()
                    .text_size(crate::theme::font(18.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(number_color)
                    .when(!in_month, |style| style.opacity(0.4))
                    .child(dt.day().to_string()),
            );
            // 矮窗紧凑档：高度不足时逐级收起农历/圆点行，避免文字被裁成半行。
            if cell_density.lunar {
                inner = inner.child(
                    div()
                        .relative()
                        .max_w(px(64.))
                        .truncate()
                        .text_size(crate::theme::font(11.))
                        .text_color(if is_today {
                            p.on_accent.opacity(0.9)
                        } else {
                            p.muted
                        })
                        .when(!in_month, |style| style.opacity(0.4))
                        .child(lunar_label),
                );
            }
            if cell_density.dots {
                inner = inner.child(calendar_day_dots(tasks, day_tasks, is_today, &p));
            }
            cells.push(
                div()
                    .id(("cal-day", index as usize))
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .p(px(2.))
                    .cursor_pointer()
                    .drag_over::<CalendarDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drop(cx.listener(move |this, drag: &CalendarDrag, _window, cx| {
                        this.drop_task_on_day(drag.task_id, day, cx);
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day_id);
                        this.calendar_panel_scrolled_day.set(None);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                            this.open_create_on_date(day_id, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(inner)
                    .into_any_element(),
            );
        }

        let prev = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.calendar_reveal_dir = -1.;
            this.calendar_month = shift_month(this.calendar_month, -1);
            cx.notify();
        });
        let next = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.calendar_reveal_dir = 1.;
            this.calendar_month = shift_month(this.calendar_month, 1);
            cx.notify();
        });
        let today_cb = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.calendar_go_today(false, cx);
        });
        let actions = self.calendar_header_actions(&p, "cal-month", prev, next, today_cb, cx);
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(48.))
            .px(px(16.))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .id("cal-month-title")
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .rounded(px(crate::theme::radius_control()))
                    .px(px(4.))
                    .py(px(2.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.calendar_sub_mode = CalendarSubMode::Year;
                        this.calendar_reveal_dir = 0.;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(crate::theme::font(30.))
                            .font_weight(FontWeight(800.))
                            .text_color(p.ink)
                            .child(format!("{}月", first.month())),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(12.))
                            .text_color(p.muted)
                            .child(relative),
                    ),
            )
            .child(div().flex_1())
            .child(actions);

        let mut weekdays = div()
            .flex()
            .items_center()
            .h(px(28.))
            .gap(px(4.))
            .px(px(8.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(label),
            );
        }

        let mut grid = div().flex().flex_col().flex_1().min_h_0().gap(px(4.));
        let mut cell_iter = cells.into_iter();
        for _ in 0..6 {
            let mut week = div().flex().flex_1().min_h_0().gap(px(4.));
            for _ in 0..7 {
                if let Some(cell) = cell_iter.next() {
                    week = week.child(cell);
                }
            }
            grid = grid.child(week);
        }

        let month_card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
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
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .id("calendar-scroll")
                            .track_scroll(&self.calendar_month_scroll)
                            .overflow_y_scroll()
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                                this.calendar_wheel_input(event, CalendarWheelTarget::Month, cx);
                            }))
                            .p(px(8.))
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
            .gap(px(SPACE_LG))
            .child(month_card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }
    /// 周档：7 列日格（周一起始），格内任务圆点可拖拽改期。
    pub(super) fn calendar_week_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let now_ms = self.now_ms();
        let today = date_utils::start_of_day(now_ms);
        let selected_day = self.calendar_day.unwrap_or(today);
        let week_start = date_utils::start_of_week(selected_day);
        let week_end = week_start + 6 * DAY_MS;
        let indices = self.visible_indices_shared();
        self.ensure_calendar_index(&indices);
        let tasks = self.snapshot_tasks();
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let by_day = &calendar_index.by_day;

        let title = date_utils::week_range_label(week_start, week_end);
        let relative = date_utils::relative_label(selected_day, now_ms);
        let prev = cx.listener(|this, _: &ClickEvent, _window, cx| {
            let today = date_utils::start_of_day(this.now_ms());
            this.calendar_reveal_dir = -1.;
            this.calendar_day = Some(this.calendar_day.unwrap_or(today) - 7 * DAY_MS);
            this.calendar_panel_scrolled_day.set(None);
            cx.notify();
        });
        let next = cx.listener(|this, _: &ClickEvent, _window, cx| {
            let today = date_utils::start_of_day(this.now_ms());
            this.calendar_reveal_dir = 1.;
            this.calendar_day = Some(this.calendar_day.unwrap_or(today) + 7 * DAY_MS);
            this.calendar_panel_scrolled_day.set(None);
            cx.notify();
        });
        let today_cb = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.calendar_go_today(true, cx);
        });
        let actions = self.calendar_header_actions(&p, "cal-week", prev, next, today_cb, cx);
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(48.))
            .px(px(16.))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .gap(px(8.))
                    .px(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(24.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(crate::theme::font(12.))
                            .text_color(p.muted)
                            .child(relative),
                    ),
            )
            .child(actions);

        let weekend_color = p.calendar_weekend();
        let off_day_bg = p.calendar_off_day_bg();
        let mut weekdays = div().flex().items_center().h(px(28.)).gap(px(8.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(label),
            );
        }

        let mut columns = div().flex().gap(px(8.)).h(px(128.)).w_full();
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
            let is_weekend = dt.weekday().num_days_from_monday() >= 5;
            let day_id = day;
            let lunar_label = crate::lunar::day_sub_label(dt).unwrap_or_default();
            let is_off_day = holiday.as_ref().is_some_and(|(is_holiday, _)| *is_holiday);
            let number_color = if is_today {
                p.on_accent
            } else if is_weekend {
                weekend_color
            } else {
                p.ink
            };
            let mut inner = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .rounded(px(crate::theme::radius_control()));
            if is_today {
                inner = inner.bg(p.accent);
            } else {
                if is_off_day {
                    inner = inner.bg(off_day_bg);
                } else if holiday.is_some() {
                    inner = inner.bg(p.hover_strong);
                } else if !selected {
                    inner = inner.hover(move |style| style.bg(p.accent_soft()));
                }
                if selected {
                    // R82：选中日柔光底 120ms 淡入（描边保持即时；底色层绝对定位不参与布局）。
                    inner = inner
                        .border_2()
                        .border_color(p.accent)
                        .child(calendar_selected_tint(day, &p));
                }
            }
            if let Some((is_holiday, _)) = &holiday {
                inner = inner.child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .right(px(2.))
                        .size(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(if *is_holiday {
                            p.holiday_bg()
                        } else {
                            p.workday_bg()
                        })
                        .text_size(crate::theme::font(9.))
                        .font_weight(FontWeight(800.))
                        .text_color(p.calendar_badge_fg())
                        .child(if *is_holiday { "休" } else { "班" }),
                );
            }
            inner = inner
                .child(
                    div()
                        .relative()
                        .text_size(crate::theme::font(24.))
                        .font_weight(FontWeight(800.))
                        .text_color(number_color)
                        .child(dt.day().to_string()),
                )
                .child(
                    div()
                        .relative()
                        .max_w(px(64.))
                        .truncate()
                        .text_size(crate::theme::font(11.))
                        .text_color(if is_today {
                            p.on_accent.opacity(0.9)
                        } else {
                            p.muted
                        })
                        .child(lunar_label),
                )
                .child(calendar_day_dots(tasks, day_tasks, is_today, &p));
            columns = columns.child(
                div()
                    .id(("cal-week-day", index as usize))
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p(px(2.))
                    .cursor_pointer()
                    .drag_over::<CalendarDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drop(cx.listener(move |this, drag: &CalendarDrag, _window, cx| {
                        this.drop_task_on_day(drag.task_id, day, cx);
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day_id);
                        this.calendar_panel_scrolled_day.set(None);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                            this.open_create_on_date(day_id, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(inner),
            );
        }

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .pt(px(4.))
                    .child(weekdays)
                    .child(
                        div()
                            .id("week-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .track_scroll(&self.calendar_week_scroll)
                            .overflow_y_scroll()
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                                this.calendar_wheel_input(event, CalendarWheelTarget::Week, cx);
                            }))
                            .justify_center()
                            .child(columns),
                    ),
            );

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_LG))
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

        let indices = self.visible_indices_shared();
        let by_day = self.timeline_by_day(&indices, range_anchor, day_count);
        let timeline_count: usize = by_day.values().map(Vec::len).sum();
        let project_map = self.project_map_shared();
        let tasks = self.snapshot_tasks();

        let header = self.calendar_nav_header(
            &p,
            date_utils::week_range_label(range_anchor, range_end),
            timeline_count,
            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.shift_calendar_range(-7, cx);
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_reveal_dir = 0.;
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

        // 无可排时段任务：显示空态而非 24h 空网格（Tauri timeline-panel 同口径）。
        if timeline_count == 0 {
            let title = if day_count == 1 {
                "当天没有可排时段的任务"
            } else {
                "本周没有可排时段的任务"
            };
            let empty = div()
                .flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .child(widgets::empty_state(
                    &p,
                    icons::CALENDAR_RANGE,
                    title,
                    "给任务设预计时长，并填写带时刻的开始或截止时间后在此显示",
                ));
            let card = widgets::card(&p)
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(header)
                .child(empty);
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(card)
                .into_any_element();
        }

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

            let day_blocks: &[(usize, logic::TaskTimeBlock)] =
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
            for (index, ((task_index, block), lane)) in
                day_blocks.iter().zip(lanes.iter()).enumerate()
            {
                let Some(task) = tasks.get(*task_index) else {
                    continue;
                };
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
        self.calendar_reveal_dir = if days >= 0 { 1. } else { -1. };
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
        let hm = |ms: i64| {
            Local
                .timestamp_millis_opt(ms)
                .single()
                .map(|dt| dt.format("%H:%M").to_string())
                .unwrap_or_default()
        };
        let block_end = (block.start_ms + block.duration_min * 60_000).min(day_start + DAY_MS);
        let block_label = SharedString::from(format!(
            "{}–{} · {}",
            hm(block.start_ms.max(day_start)),
            hm(block_end),
            title
        ));
        let top_px = (top * 24.0 * f64::from(logic::HOUR_PX)) as f32;
        let height_px = ((height * 24.0 * f64::from(logic::HOUR_PX)) as f32).max(18.0);
        let mut el = div()
            .id(SharedString::from(format!("timeline-block-{task_id}")))
            .role(Role::Button)
            .aria_label(block_label)
            .tab_index(0)
            .absolute()
            .top(px(top_px))
            .left(relative(lane as f32 / lane_count as f32))
            .w(relative(1.0 / lane_count as f32))
            .h(px(height_px))
            .rounded(px(crate::theme::radius_chip()))
            .border_l_3()
            .border_color(color)
            // Tauri `timeline-panel.tsx:361-378`：块底 = 项目色 16% 淡染，左侧
            // 3px 实色边；文字用默认前景（项目色文字在绿/橙/青淡底上几乎不可读），
            // 完成态整块 50% 透明 + 删除线。
            .bg(color.opacity(0.16))
            .hover(move |style| style.bg(color.opacity(0.26)))
            .px(px(4.))
            .py(px(2.))
            .overflow_hidden()
            .cursor_pointer()
            .text_size(crate::theme::font(11.))
            .text_color(p.ink)
            .when(done, |style| style.opacity(0.5).line_through())
            .focus_visible(move |style| style.bg(color.opacity(0.30)))
            .child(div().truncate().child(title))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_detail(task_id, window, cx);
            }))
            .on_key_down(
                cx.listener(move |this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        cx.stop_propagation();
                        this.open_detail(task_id, window, cx);
                    }
                }),
            )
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
            .rounded(px(crate::theme::radius_chip()))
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
        let Some(task) = snapshot.task(drag.task_id) else {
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
                    .project(id)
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
        let Some(task) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task(preview.task_id))
            .cloned()
        else {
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
    /// 年档：12 个迷你月历（3×4，Tauri `YearOverviewPanel` 1:1）。
    pub(super) fn calendar_year_card(
        &self,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let font_scale = crate::theme::font_scale();
        let year_scrollable =
            logic::calendar_year_scrollable(f32::from(window.viewport_size().height), font_scale);
        // 渲染期写回滚动模式标记：滚轮事件据此决定「滚年网格」还是「切年」。
        self.calendar_year_scrollable.set(year_scrollable);
        let year = Local
            .timestamp_millis_opt(self.calendar_month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive()
            .year();
        let today = date_utils::start_of_day(self.now_ms());
        let today_key = date_utils::day_key(today);
        // A15：春节（农历正月初一）红杠 / 初一蓝杠。366 次农历换算按年缓存，
        // 跨年/首次进入才重算（旧实现每帧跑满 366 次）。
        let lunar_marks = {
            let cached = self.year_lunar_cache.borrow().clone();
            match cached {
                Some((cached_year, marks)) if cached_year == year => marks,
                _ => {
                    let mut marks: HashMap<String, bool> = HashMap::new();
                    for index in 0..366 {
                        let day = year_start_ms(year) + index * DAY_MS;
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
        let weekend_color = p.calendar_weekend();
        let spring_color = p.calendar_spring();
        let newmoon_color = p.calendar_newmoon();
        let mut months: Vec<AnyElement> = Vec::with_capacity(12);
        for month_index in 0..12u32 {
            let month_num = month_index + 1;
            let first = NaiveDate::from_ymd_opt(year, month_num, 1)
                .unwrap_or_else(|| NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());
            let next = if month_num == 12 {
                NaiveDate::from_ymd_opt(year + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(year, month_num + 1, 1)
            };
            let days = next.map(|n| (n - first).num_days()).unwrap_or(30) as usize;
            let offset = first.weekday().num_days_from_monday() as usize;
            let total = offset + days;
            let month_ms = Local
                .from_local_datetime(&first.and_hms_opt(0, 0, 0).unwrap())
                .single()
                .map(|dt| dt.timestamp_millis())
                .unwrap_or(self.calendar_month);
            let title = div()
                .id(("year-month", month_index as usize))
                .flex_shrink_0()
                .mb(px(2.))
                .text_size(crate::theme::font(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .cursor_pointer()
                .hover(move |style| style.text_color(p.accent))
                .child(format!("{month_num}月"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.calendar_reveal_dir = 0.;
                    this.calendar_month = month_ms;
                    this.calendar_day = Some(month_ms);
                    this.calendar_sub_mode = CalendarSubMode::Month;
                    this.calendar_panel_scrolled_day.set(None);
                    cx.notify();
                }));
            let mut weekdays_row = div().flex().gap(px(2.)).flex_shrink_0();
            for label in ["一", "二", "三", "四", "五", "六", "日"] {
                weekdays_row = weekdays_row.child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_size(crate::theme::font(10.))
                        .text_color(p.muted)
                        .child(label),
                );
            }
            let mut weeks = div().flex().flex_col().flex_1().min_h_0().gap(px(1.));
            for week in 0..6usize {
                let mut row = div().flex().flex_1().min_h_0().gap(px(2.));
                for slot in 0..7usize {
                    let idx = week * 7 + slot;
                    if idx < offset || idx >= total {
                        row = row.child(div().flex_1().min_w_0().min_h_0());
                        continue;
                    }
                    let day = (idx - offset + 1) as u32;
                    let Some(date) = NaiveDate::from_ymd_opt(year, month_num, day) else {
                        row = row.child(div().flex_1().min_w_0().min_h_0());
                        continue;
                    };
                    let day_ms = Local
                        .from_local_datetime(&date.and_hms_opt(0, 0, 0).unwrap())
                        .single()
                        .map(|dt| dt.timestamp_millis())
                        .unwrap_or(month_ms);
                    let key = date_utils::day_key(day_ms);
                    let is_today = key == today_key;
                    let is_weekend = date.weekday().num_days_from_monday() >= 5;
                    let mark = lunar_marks.get(&key).copied();
                    let month_anchor = month_start(day_ms);
                    let mut cell = div()
                        .id(("year-day", month_index as usize * 42 + idx))
                        .relative()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(move |style| style.bg(p.accent_soft()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.calendar_reveal_dir = 0.;
                            this.calendar_month = month_anchor;
                            this.calendar_day = Some(day_ms);
                            this.calendar_sub_mode = CalendarSubMode::Month;
                            this.calendar_panel_scrolled_day.set(None);
                            cx.notify();
                        }));
                    if is_today {
                        cell = cell.child(
                            div()
                                .h(relative(0.85))
                                .aspect_square()
                                .rounded(px(6.))
                                .bg(p.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(crate::theme::font(11.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.on_accent)
                                        .child(day.to_string()),
                                ),
                        );
                    } else {
                        cell = cell.child(
                            div()
                                .text_size(crate::theme::font(11.))
                                .text_color(if is_weekend { weekend_color } else { p.ink })
                                .child(day.to_string()),
                        );
                    }
                    if let Some(spring) = mark {
                        cell = cell.child(
                            div()
                                .absolute()
                                .bottom(px(2.))
                                .left(relative(0.5))
                                .ml(px(-6.))
                                .h(px(2.))
                                .w(px(12.))
                                .rounded(px(1.))
                                .bg(if spring { spring_color } else { newmoon_color }),
                        );
                    }
                    row = row.child(cell);
                }
                weeks = weeks.child(row);
            }
            months.push(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(title)
                    .child(weekdays_row)
                    .child(weeks)
                    .into_any_element(),
            );
        }

        let prev = cx.listener(|this, _: &ClickEvent, _window, cx| {
            let current = Local
                .timestamp_millis_opt(this.calendar_month)
                .single()
                .map(|dt| dt.date_naive().year())
                .unwrap_or(2024);
            if current > 1901 {
                this.calendar_reveal_dir = -1.;
                this.calendar_month = year_start_ms(current - 1);
                this.calendar_year_scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        });
        let next = cx.listener(|this, _: &ClickEvent, _window, cx| {
            let current = Local
                .timestamp_millis_opt(this.calendar_month)
                .single()
                .map(|dt| dt.date_naive().year())
                .unwrap_or(2024);
            if current < 2100 {
                this.calendar_reveal_dir = 1.;
                this.calendar_month = year_start_ms(current + 1);
                this.calendar_year_scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        });
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(48.))
            .px(px(16.))
            .border_b_1()
            .border_color(p.stroke)
            .child(crate::ui::tooltip::trigger(
                "cal-year-back-tip",
                "点击返回月视图",
                div()
                    .id("cal-year-back")
                    .flex()
                    .items_center()
                    .rounded(px(crate::theme::radius_control()))
                    .px(px(4.))
                    .py(px(2.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.calendar_sub_mode = CalendarSubMode::Month;
                        this.calendar_reveal_dir = 0.;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(crate::theme::font(30.))
                            .font_weight(FontWeight(800.))
                            .text_color(p.ink)
                            .child(year.to_string()),
                    ),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(crate::lunar::lunar_year_label(year)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(year_legend_item(&p, spring_color, "春节"))
                            .child(year_legend_item(&p, newmoon_color, "初一")),
                    ),
            )
            .child(div().flex_1())
            .child(
                widgets::icon_button(&p, "cal-year-prev", "icons/chevron-left.svg", 32., false)
                    .aria_label("上一年")
                    .on_click(prev),
            )
            .child(
                widgets::icon_button(&p, "cal-year-next", "icons/chevron-right.svg", 32., false)
                    .aria_label("下一年")
                    .on_click(next),
            );

        // 矮窗 / 大字号：月块高度低于可读下限时改为固定最小高度 + 纵向滚动，
        // 不再把 12 个月的日号压叠；常规窗仍按 flex 均分、无滚动条。
        let mut grid = div().flex().flex_col().gap(px(12.)).px(px(16.)).py(px(12.));
        if year_scrollable {
            grid = grid.h(px(logic::calendar_year_min_grid_height(font_scale)));
        } else {
            grid = grid.flex_1().min_h_0();
        }
        let mut month_iter = months.into_iter();
        for _ in 0..4 {
            let mut row = div().flex().flex_1().min_h_0().gap(px(24.));
            for _ in 0..3 {
                if let Some(month) = month_iter.next() {
                    row = row.child(month);
                }
            }
            grid = grid.child(row);
        }

        let scroll_body = if year_scrollable {
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(crate::ui::scrollbar::glide_driver(
                    &self.calendar_year_scroll,
                    crate::ui::smooth_scroll::glide_key("calendar-year"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .id("calendar-year-scroll")
                        .track_scroll(&self.calendar_year_scroll)
                        .overflow_y_scroll()
                        .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                            // 滚动模式：滚轮交给年网格自身滚动，不再同时切年。
                            if this.calendar_year_scrollable.get() {
                                return;
                            }
                            this.calendar_wheel_input(event, CalendarWheelTarget::Year, cx);
                        }))
                        .child(grid),
                )
                .child(
                    crate::ui::scrollbar::scrollbar(
                        "calendar-year-scrollbar",
                        &self.calendar_year_scroll,
                        p.dark,
                    )
                    .glide_key(crate::ui::smooth_scroll::glide_key("calendar-year")),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .id("calendar-year-scroll")
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                    this.calendar_wheel_input(event, CalendarWheelTarget::Year, cx);
                }))
                .child(grid)
                .into_any_element()
        };

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(scroll_body);

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_LG))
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
        let indices = self.visible_indices_shared();
        let field = self.calendar_date_field;
        // P1 审计：议程行模型/行高按（可见下标 Rc, 月份, 日期口径）缓存，不再逐帧重建。
        let stale = !self.agenda_cache.borrow().as_ref().is_some_and(|cached| {
            std::rc::Rc::ptr_eq(&cached.indices, &indices)
                && cached.month == month
                && cached.field == field
        });
        if stale {
            self.ensure_calendar_index(&indices);
            let calendar_index = self.calendar_index.borrow();
            let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
            let tasks = self.snapshot_tasks();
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
                day_indices.sort_by_key(|index| {
                    tasks
                        .get(*index)
                        .and_then(|task| calendar_task_date(task, field))
                        .unwrap_or(0)
                });
                let day = day_indices
                    .first()
                    .and_then(|index| tasks.get(*index))
                    .and_then(|task| calendar_task_date(task, field))
                    .map(date_utils::start_of_day)
                    .unwrap_or(month);
                rows.push(AgendaRow::Header {
                    day,
                    count: day_indices.len(),
                });
                for task_index in day_indices {
                    let Some(task) = tasks.get(task_index) else {
                        continue;
                    };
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
                            AgendaRow::Header { .. } => CALENDAR_DAY_HEADER_HEIGHT,
                            AgendaRow::Task { .. } => CALENDAR_TASK_ROW_HEIGHT,
                        };
                        size(px(1280.), px(height))
                    })
                    .collect::<Vec<_>>(),
            );
            let content_height: f32 = sizes.iter().map(|size| f32::from(size.height)).sum();
            *self.agenda_cache.borrow_mut() = Some(AgendaCache {
                indices: indices.clone(),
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
        // 议程首挂/换月自动定位到「今天或最近未来日」（Tauri scrollToToday 同口径）。
        if total > 0 && self.agenda_scrolled_month.get() != Some(month) {
            let today = date_utils::start_of_day(self.now_ms());
            let target = agenda_cache
                .rows
                .iter()
                .position(|row| matches!(row, AgendaRow::Header { day, .. } if *day >= today))
                .or_else(|| {
                    agenda_cache
                        .rows
                        .iter()
                        .rposition(|row| matches!(row, AgendaRow::Header { .. }))
                });
            if let Some(index) = target {
                self.agenda_scroll
                    .scroll_to_item(index, ScrollStrategy::Top);
            }
            self.agenda_scrolled_month.set(Some(month));
        }
        let header = self.calendar_nav_header(
            &p,
            format!("{}年{}月", first.year(), first.month()),
            total,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_reveal_dir = -1.;
                this.calendar_month = shift_month(this.calendar_month, -1);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_reveal_dir = 0.;
                this.calendar_month = month_start(today);
                this.calendar_day = Some(today);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_reveal_dir = 1.;
                this.calendar_month = shift_month(this.calendar_month, 1);
                cx.notify();
            }),
            cx,
        );

        // 扁平化成虚拟列表行：日头 36 + 任务行 44（只渲染可见窗口）。
        let body: AnyElement = if agenda_cache.rows.is_empty() {
            self.calendar_range_empty(&p, CalendarSubMode::Agenda, cx)
        } else {
            let rows_for_render = agenda_cache.rows.clone();
            let sizes = agenda_cache.sizes.clone();
            let content_height = agenda_cache.content_height;
            // 帧级时钟：可见行共用一次本地时区换算（旧实现每行各做 2~4 次）。
            let frame_now = self.now_ms();
            let frame_today = date_utils::start_of_day(frame_now);
            let list = v_virtual_list(
                cx.entity(),
                "calendar-agenda-rows",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| {
                            this.render_agenda_row(
                                &rows_for_render,
                                index,
                                frame_now,
                                frame_today,
                                cx,
                            )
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
        index: usize,
        now: i64,
        today: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        match rows.get(index) {
            Some(AgendaRow::Header { day, count }) => {
                self.calendar_day_header(&p, *day, *count, today, false, true)
            }
            Some(AgendaRow::Task { task_index, time }) => {
                let Some(task) = self.snapshot_tasks().get(*task_index) else {
                    return div().into_any_element();
                };
                let time = (!time.is_empty()).then(|| SharedString::from(time.clone()));
                self.calendar_task_row(&p, task, time, "agenda-task", now, today, cx)
            }
            None => div().into_any_element(),
        }
    }
    /// 日历任务行（Tauri `CalendarTaskRow` 1:1 版式）：议程与右栏共用。
    ///
    /// 行高固定 44：左缘优先级竖条 + 标题（完成划线）+ 元信息（≤2 标签 +
    /// `+N` / 项目 / 提醒 / 有描述）+ 行尾时刻（逾期换红色截止标）；整行右键
    /// 菜单、点击打开详情。
    #[allow(clippy::too_many_arguments)]
    fn calendar_task_row(
        &self,
        p: &Palette,
        task: &TodoTaskListItem,
        time: Option<SharedString>,
        id_prefix: &'static str,
        now: i64,
        today_zero: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = task.id;
        let done = task.done != 0;
        let overdue = !done && task.due_date.is_some_and(|due| due < today_zero);
        let snapshot = self.snapshot.as_ref();
        let projects = self.project_map_shared();
        let project = task.project_id.and_then(|pid| projects.get(&pid).cloned());
        let labels = self.task_labels_shared(id);
        let label_total = labels.total;
        let label_rest = label_total.saturating_sub(2);
        let has_labels = !labels.is_empty();
        let reminder = snapshot
            .and_then(|snapshot| snapshot.task_reminders.get(&id))
            .and_then(|rows| crate::logic::display_reminder(rows, now, done));
        let has_description = task
            .description
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty());
        let title = task.title.clone();
        // 无障碍名带完成态（Tauri `CalendarTaskRow` 同口径）。
        let row_label = SharedString::from(format!(
            "{}任务：{}",
            if done { "已完成" } else { "未完成" },
            title
        ));
        // 单次本地时间换算同时产出展示标签与逾期 tooltip（旧实现每行两次）。
        let due_dt = task
            .due_date
            .and_then(|due| Local.timestamp_millis_opt(due).single());
        let due_label = due_dt.map(|dt| dt.format("%m-%d").to_string());
        let due_tooltip = due_dt.map(|dt| {
            format!(
                "已逾期 · 截止 {}月{}日 {:02}:{:02}",
                dt.month(),
                dt.day(),
                dt.hour(),
                dt.minute()
            )
        });
        let priority = task.priority;
        let has_meta = !labels.is_empty()
            || label_rest > 0
            || project.is_some()
            || reminder.is_some()
            || has_description;

        let mut meta = div().flex().items_center().gap(px(6.)).min_w_0();
        if has_labels || label_rest > 0 {
            let mut chips = div().flex().items_center().gap(px(4.)).min_w_0();
            for (name, color) in labels.iter().cloned() {
                chips = chips.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .min_w_0()
                        .child(
                            div()
                                .size(px(6.))
                                .flex_shrink_0()
                                .rounded(px(crate::theme::radius_pill()))
                                .bg(color),
                        )
                        .child(
                            div()
                                .max_w(px(72.))
                                .truncate()
                                .text_size(crate::theme::font(10.))
                                .text_color(p.muted)
                                .child(name),
                        ),
                );
            }
            if label_rest > 0 {
                chips = chips.child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(10.))
                        .text_color(p.muted)
                        .child(format!("+{label_rest}")),
                );
            }
            meta = meta.child(chips);
        }
        if let Some((name, color)) = project {
            if has_labels {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted.opacity(0.4))
                        .child("·"),
                );
            }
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
            let color = if reminder.fired { p.danger } else { p.muted };
            let tip = if reminder.fired {
                format!("提醒已到期（{}）", reminder.clock)
            } else {
                format!("提醒 {}", reminder.clock)
            };
            let chip = div()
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
                .child(reminder.clock);
            meta = meta.child(crate::ui::tooltip::trigger(
                ("cal-rem-tip", id as usize),
                tip,
                chip,
                cx,
            ));
        }
        if has_description {
            let icon = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .child(widgets::icon(icons::WRAP, 12., p.muted));
            meta = meta.child(crate::ui::tooltip::trigger(
                ("cal-desc-tip", id as usize),
                "有描述",
                icon,
                cx,
            ));
        }

        let trailing: AnyElement = if overdue {
            let badge = div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(crate::theme::radius_control()))
                .bg(p.danger.opacity(0.1))
                .px(px(6.))
                .py(px(2.))
                .text_size(crate::theme::font(FONT_TINY))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.danger)
                .child(widgets::icon(icons::CALENDAR, 11., p.danger))
                .child(due_label.unwrap_or_default());
            crate::ui::tooltip::trigger(
                ("cal-overdue-tip", id as usize),
                due_tooltip.unwrap_or_else(|| "已逾期".to_string()),
                badge,
                cx,
            )
            .into_any_element()
        } else {
            div()
                .flex_shrink_0()
                .w(px(36.))
                .flex()
                .justify_end()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.muted)
                .when_some(time, |el, time| el.child(time))
                .into_any_element()
        };

        div()
            .id((id_prefix, id as usize))
            .role(Role::Button)
            .aria_label(row_label)
            .tab_index(0)
            .relative()
            .w_full()
            .h(px(CALENDAR_TASK_ROW_HEIGHT))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .hover(move |style| style.bg(p.hover))
            .focus_visible(move |style| style.bg(p.accent_soft()))
            .child(
                div()
                    .absolute()
                    .left(px(0.))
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
                            .text_color(if done { p.muted } else { p.ink })
                            .when(done, |style| style.line_through())
                            .child(title),
                    )
                    .when(has_meta, |column| column.child(meta)),
            )
            .child(trailing)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_task_menu(id, MenuAnchor::Point(event.position), window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.reveal_task(id, window, cx);
            }))
            .on_key_down(
                cx.listener(move |this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        cx.stop_propagation();
                        this.reveal_task(id, window, cx);
                    }
                }),
            )
            .into_any_element()
    }

    /// 日历右/下栏空态（Tauri 各档「本月/本周/本年没有带X的任务」+ 引导）。
    fn calendar_range_empty(
        &self,
        p: &Palette,
        mode: CalendarSubMode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let field = self.calendar_date_field.full_label();
        let (title, hint) = match mode {
            CalendarSubMode::Week => (
                format!("本周没有带{field}的任务"),
                "切换周次，或右键日历日期快速新增".to_string(),
            ),
            CalendarSubMode::Year => (
                format!("本年没有带{field}的任务"),
                "切换年份，或右键日历日期快速新增".to_string(),
            ),
            CalendarSubMode::Agenda => (
                format!("本月没有带{field}的任务"),
                format!("给任务设置{field}后，会按天排列在这里"),
            ),
            _ => (
                format!("本月没有带{field}的任务"),
                "切换月份，或右键日历日期快速新增".to_string(),
            ),
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .p(px(24.))
            .child(
                div()
                    .size(px(48.))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(p.hover)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(widgets::icon(
                        if mode == CalendarSubMode::Agenda {
                            icons::INBOX
                        } else {
                            "icons/calendar-x.svg"
                        },
                        24.,
                        p.muted,
                    )),
            )
            .child(
                div()
                    .text_size(crate::theme::font(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(
                div()
                    .text_size(crate::theme::font(12.))
                    .text_color(p.muted)
                    .child(hint),
            )
            .when(mode == CalendarSubMode::Agenda, |column| {
                column.child(
                    widgets::button(p, "cal-range-create", "新建任务", ButtonKind::Secondary)
                        .h(px(32.))
                        .px(px(12.))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_create(window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// 日历右栏/议程日期头（Tauri `DayHeaderRow` 1:1）。
    fn calendar_day_header(
        &self,
        p: &Palette,
        day: i64,
        count: usize,
        today: i64,
        selected: bool,
        agenda: bool,
    ) -> AnyElement {
        let is_today = day == today;
        let holiday = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.holidays.get(&date_utils::day_key(day)))
            .cloned();
        if agenda {
            let label = format!(
                "{} {}",
                date_utils::day_label(day),
                date_utils::weekday_cn(day)
            );
            let mut row = div()
                .w_full()
                .h(px(CALENDAR_DAY_HEADER_HEIGHT))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .rounded(px(crate::theme::radius_control()))
                        .px(px(6.))
                        .py(px(2.))
                        .text_size(crate::theme::font(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(is_today, |style| style.bg(p.accent).text_color(p.on_accent))
                        .when(!is_today, |style| style.text_color(p.muted))
                        .child(label),
                );
            if let Some((is_holiday, _name)) = holiday {
                let (bg, fg) = if is_holiday {
                    (p.ok.opacity(0.15), p.ok)
                } else {
                    (p.warn.opacity(0.15), p.warn)
                };
                row = row.child(
                    div()
                        .rounded(px(crate::theme::radius_control()))
                        .px(px(4.))
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .bg(bg)
                        .text_size(crate::theme::font(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(if is_holiday { "休" } else { "班" }),
                );
            }
            return row
                .child(
                    div()
                        .text_size(crate::theme::font(12.))
                        .text_color(p.muted.opacity(0.7))
                        .child(format!("{count} 条")),
                )
                .child(div().flex_1().h(px(1.)).bg(p.stroke.opacity(0.4)))
                .into_any_element();
        }
        let mut row = div()
            .id(("cal-panel-day", day as usize))
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .h(px(CALENDAR_DAY_HEADER_HEIGHT))
            .px(px(12.))
            .when(selected, |row| row.bg(p.accent.opacity(0.06)));
        if selected {
            row = row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(6.))
                    .bottom(px(6.))
                    .w(px(3.))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(p.accent),
            );
        }
        row.child(
            div()
                .text_size(crate::theme::font(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if is_today { p.accent } else { p.ink })
                .child(date_utils::day_label(day)),
        )
        .child(
            div()
                .text_size(crate::theme::font(12.))
                .text_color(p.muted)
                .child(date_utils::weekday_cn(day)),
        )
        .when(!is_today, |row| {
            row.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint.opacity(0.6))
                    .child(date_utils::relative_label(day, today)),
            )
        })
        .when(is_today, |row| {
            row.child(
                div()
                    .h(px(20.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.accent)
                    .flex()
                    .items_center()
                    .text_size(crate::theme::font(10.))
                    .text_color(p.accent)
                    .child("今天"),
            )
        })
        .child(div().flex_1())
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint.opacity(0.7))
                .child(format!("{count} 条")),
        )
        .into_any_element()
    }

    /// 日历右栏：选中日（未选中则今天）的任务清单。
    ///
    /// 与月历同一份可见下标派生，按 due_date 落日；点击行直接打开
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
        let visible = self.visible_indices_shared();
        let tasks = self.snapshot_tasks();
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
            CalendarSubMode::Year => (year_start, next_year_start, format!("{year}年的任务")),
            _ => (
                month_anchor,
                shift_month(month_anchor, 1),
                format!("{}年{}月的任务", anchor_date.year(), anchor_date.month()),
            ),
        };
        let cached = self
            .calendar_panel_cache
            .borrow()
            .as_ref()
            .and_then(|cache| {
                (std::rc::Rc::ptr_eq(&cache.indices, &visible)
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
                            cache.content_height,
                        )
                    })
            });
        let (rows, sizes, total, title, content_height) = if let Some(cached) = cached {
            cached
        } else {
            let title = range_title;

            // day start → 任务下标（BTreeMap 保证日序）。
            let mut groups: std::collections::BTreeMap<i64, Vec<usize>> =
                std::collections::BTreeMap::new();
            for &task_index in visible.iter() {
                let Some(task) = tasks.get(task_index) else {
                    continue;
                };
                let Some(ms) = calendar_task_date(task, field) else {
                    continue;
                };
                if ms < range_start || ms >= range_end {
                    continue;
                }
                groups
                    .entry(date_utils::start_of_day(ms))
                    .or_default()
                    .push(task_index);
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
                    let time = tasks
                        .get(index)
                        .and_then(|task| calendar_task_date(task, field))
                        .and_then(|ms| {
                            let dt = Local.timestamp_millis_opt(ms).single()?;
                            Some(SharedString::from(dt.format("%H:%M").to_string()))
                        });
                    rows.push(CalendarPanelRow::Task { index, time });
                }
            }

            let rows = std::rc::Rc::new(rows);
            let sizes = std::rc::Rc::new(
                rows.iter()
                    .map(|row| {
                        let height = match row {
                            CalendarPanelRow::Task { .. } => CALENDAR_TASK_ROW_HEIGHT,
                            CalendarPanelRow::Day { .. } => CALENDAR_DAY_HEADER_HEIGHT,
                            CalendarPanelRow::Month(_) => CALENDAR_MONTH_HEADER_HEIGHT,
                        };
                        size(px(320.), px(height))
                    })
                    .collect::<Vec<_>>(),
            );
            let content_height: f32 = sizes.iter().map(|row| f32::from(row.height)).sum();
            *self.calendar_panel_cache.borrow_mut() = Some(CalendarPanelCache {
                indices: visible.clone(),
                sub_mode: self.calendar_sub_mode,
                range_start,
                field,
                today,
                rows: rows.clone(),
                sizes: sizes.clone(),
                total,
                title: title.clone(),
                content_height,
            });
            (rows, sizes, total, title, content_height)
        };

        // 选中日定位（仅变更时执行一次；该日无任务行也记已处理，避免每帧全表扫描）。
        // gpui-base 的 ScrollStrategy::Top 实际只按「最近可见」处理（目标在下方时贴底），
        // 这里按行高前缀和显式把选中日分组头滚到视口顶部。
        if self.calendar_panel_scrolled_day.get() != Some(selected) {
            if let Some(index) = rows.iter().position(
                |row| matches!(row, CalendarPanelRow::Day { day, .. } if *day == selected),
            ) {
                let heights: Vec<f32> = sizes.iter().map(|row| f32::from(row.height)).collect();
                let viewport = f32::from(self.calendar_panel_scroll.bounds().size.height);
                let offset = logic::list_top_offset(&heights, index, viewport);
                self.calendar_panel_scroll
                    .set_offset(point(px(0.), px(offset)));
            }
            self.calendar_panel_scrolled_day.set(Some(selected));
        }

        let mut card = widgets::card(p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0();
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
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
            .child(widgets::count_pill(p, format!("{total} 条")));
        if total > 0 {
            header = header.child(div().flex_1()).child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint.opacity(0.8))
                    .child("点击日期定位"),
            );
        }
        card = card.child(header);

        if total == 0 {
            return card
                .child(self.calendar_range_empty(p, self.calendar_sub_mode, cx))
                .into_any_element();
        }

        let rows_for_render = rows.clone();
        let palette = *p;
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
                            &rows_for_render,
                            index,
                            now,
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
        rows: &[CalendarPanelRow],
        index: usize,
        now: i64,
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
                    .map(|dt| format!("{}月", dt.date_naive().month()))
                    .unwrap_or_default();
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .w_full()
                    .h(px(CALENDAR_MONTH_HEADER_HEIGHT))
                    .px(px(12.))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(crate::theme::font(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child(label),
                    )
                    .child(div().flex_1().h(px(1.)).bg(p.stroke))
                    .into_any_element()
            }
            CalendarPanelRow::Day { day: day_ms, count } => {
                self.calendar_day_header(p, *day_ms, *count, today, *day_ms == selected, false)
            }
            CalendarPanelRow::Task { index, time } => {
                let Some(task) = self.snapshot_tasks().get(*index) else {
                    return div().into_any_element();
                };
                self.calendar_task_row(p, task, time.clone(), "cal-task", now, today, cx)
            }
        }
    }
}

/// 某年 1 月 1 日本地零点毫秒（年视图切年与农历换算共用）。
fn year_start_ms(year: i32) -> i64 {
    NaiveDate::from_ymd_opt(year, 1, 1)
        .and_then(|date| {
            Local
                .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                .single()
        })
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| Local::now().timestamp_millis())
}

/// 年视图标题图例项：2px 短杠 + 11px 标签（春节红 / 初一蓝）。
fn year_legend_item(p: &Palette, color: Hsla, label: &'static str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(div().h(px(2.)).w(px(12.)).rounded(px(1.)).bg(color))
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.muted)
                .child(label),
        )
        .into_any_element()
}

/// 日格任务圆点行（Tauri `DayDotsDropZone` / `DraggableDot` 同口径）：
/// 最多 4 枚 6px 优先级色圆点 + `+N`，恒定 16px 占位防内容跳动；圆点可拖拽改期。
/// 圆点数量按日格宽度自适应（见 `logic::calendar_day_dots_plan`），`+N` 不收缩。
fn calendar_day_dots(
    tasks: &[TodoTaskListItem],
    indices: &[usize],
    is_today: bool,
    p: &Palette,
) -> AnyElement {
    let (dot_count, overflow_label) = logic::calendar_day_dots_plan(indices.len());
    let mut row = div()
        .flex()
        .h(px(16.))
        .w_full()
        .overflow_hidden()
        .items_center()
        .justify_center()
        .gap(px(3.));
    for index in indices.iter().take(dot_count) {
        let Some(task) = tasks.get(*index) else {
            continue;
        };
        let task_id = task.id;
        let title = task.title.clone();
        let color = crate::theme::priority_color(task.priority);
        let mut dot = div()
            .id(("cal-dot", task_id as usize))
            .size(px(6.))
            .flex_shrink_0()
            .rounded(px(crate::theme::radius_pill()))
            .bg(color)
            .cursor_pointer();
        if is_today {
            dot = dot.border_1().border_color(p.calendar_today_border());
        }
        row = row.child(dot.on_drag(
            CalendarDrag {
                task_id,
                title: title.clone(),
            },
            move |drag, _, _, cx| {
                let title = drag.title.clone();
                cx.new(move |_| CalendarDragPreview { title })
            },
        ));
    }
    if let Some(label) = overflow_label {
        row = row.child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(crate::theme::font(9.))
                .text_color(if is_today {
                    p.on_accent.opacity(0.9)
                } else {
                    p.faint
                })
                .child(label),
        );
    }
    row.into_any_element()
}
