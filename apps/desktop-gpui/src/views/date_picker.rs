//! 日期 + 时间选择弹层（新建/详情共用）。
//!
//! React 蓝本：`components/business/date-picker.tsx` + `picker-calendar.tsx`
//! （月历 + 时分选择 + 清除/确定）。GPUI 侧做成独立 Entity 浮层：
//! 宿主把 `DatePicker` 作为根级 overlay 的最后一个孩子渲染，选择结果经
//! `DatePickerEvent::Picked(Option<i64>)` 回传（`None` = 清除日期）。
//!
//! 交互口径：点日期只改日期、保留已有时分；确定才写回；遮罩/取消关闭不写回；
//! 今日高亮、选中主题色实心。

use chrono::{Datelike, Local, TimeZone, Timelike};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::date_utils;
use crate::theme::{self, Palette};
use crate::ui::tokens::{FONT_SM, FONT_XS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS};
use crate::ui::widgets::{self, ButtonKind};

const DAY_MS: i64 = 86_400_000;
const CELL: f32 = 34.0;

/// 选择结果事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatePickerEvent {
    /// 确认：`Some(ms)` 写回，`None` 清除日期。
    Picked(Option<i64>),
    /// 取消/点遮罩关闭（不写回）。
    Closed,
}

impl EventEmitter<DatePickerEvent> for DatePicker {}

/// 日期时间选择器实体（每次打开装载一次状态）。
pub struct DatePicker {
    open: bool,
    /// 当前显示月（本地月首零点毫秒）。
    month: i64,
    /// 选中日（本地零点毫秒）。
    day: i64,
    hour: u32,
    minute: u32,
    /// 标题（「截止日期」/「开始日期」）。
    title: String,
}

fn local_date(ms: i64) -> chrono::NaiveDate {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now)
        .date_naive()
}

fn at_midnight(date: chrono::NaiveDate) -> i64 {
    date.and_hms_opt(0, 0, 0)
        .and_then(|naive| Local.from_local_datetime(&naive).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(now_ms)
}

fn month_start(ms: i64) -> i64 {
    let date = local_date(ms);
    let first = date.with_day(1).unwrap_or(date);
    at_midnight(first)
}

/// 月首平移（负 delta 用 div_euclid，避免跨年借位错月）。
fn shift_month(ms: i64, delta: i32) -> i64 {
    let date = local_date(ms);
    let total = date.year() * 12 + date.month0() as i32 + delta;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .map(at_midnight)
        .unwrap_or(ms)
}

impl DatePicker {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let _ = cx;
        Self {
            open: false,
            month: month_start(date_utils::start_of_day(now_ms())),
            day: date_utils::start_of_day(now_ms()),
            hour: 18,
            minute: 0,
            title: "选择日期".to_string(),
        }
    }

    /// 打开选择器：`initial` 为当前值（None = 未设置，默认今天 18:00）。
    pub fn open(&mut self, initial: Option<i64>, title: &str, cx: &mut Context<Self>) {
        let now = now_ms();
        let day = initial.unwrap_or_else(|| date_utils::start_of_day(now));
        let (hour, minute) = initial
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
            .map(|dt| (dt.hour(), dt.minute()))
            .unwrap_or((18, 0));
        self.open = true;
        self.day = date_utils::start_of_day(day);
        self.month = month_start(day);
        self.hour = hour;
        // 保留原分钟（不静默取整）；步进按钮按 15 分钟走。
        self.minute = minute;
        self.title = title.to_string();
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        cx.emit(DatePickerEvent::Closed);
        cx.notify();
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let date = local_date(self.day);
        let value = date
            .and_hms_opt(self.hour, self.minute, 0)
            .and_then(|naive| Local.from_local_datetime(&naive).single())
            .map(|dt| dt.timestamp_millis());
        self.open = false;
        cx.emit(DatePickerEvent::Picked(value));
        cx.notify();
    }

    /// 单个日期格（月历 6×7）。
    fn day_cell(
        &self,
        p: &Palette,
        index: usize,
        day: i64,
        in_month: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dt = local_date(day);
        let is_today = day == date_utils::start_of_day(crate::logic::today_zero());
        let is_selected = self.day == day;
        div()
            .id(("picker-day", index))
            .flex()
            .items_center()
            .justify_center()
            .h(px(CELL))
            .rounded(px(theme::RADIUS_SM))
            .cursor_pointer()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(if is_selected {
                p.on_accent
            } else if is_today {
                p.accent
            } else if in_month {
                p.ink
            } else {
                p.faint
            })
            .bg(if is_selected {
                p.accent
            } else if is_today {
                p.accent_soft()
            } else {
                p.hover.opacity(0.)
            })
            .hover(move |style| {
                if is_selected {
                    style
                } else {
                    style.bg(p.hover)
                }
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.day = day;
                cx.notify();
            }))
            .child(dt.day().to_string())
            .into_any_element()
    }

    fn render_overlay(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let month = local_date(self.month);
        let offset = month.weekday().num_days_from_monday() as i64;
        let grid_start = self.month - offset * DAY_MS;

        let mut grid = div().flex().flex_col().gap(px(2.));
        for row in 0..6 {
            let mut line = div().flex().gap(px(2.));
            for column in 0..7 {
                let index = row * 7 + column;
                let day = grid_start + index as i64 * DAY_MS;
                let dt = local_date(day);
                let in_month = dt.month() == month.month() && dt.year() == month.year();
                line = line.child(self.day_cell(p, index, day, in_month, cx));
            }
            grid = grid.child(line);
        }

        let mut weekday = div().flex().gap(px(2.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekday = weekday.child(
                div()
                    .w(px(CELL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(10.))
                    .text_color(p.faint)
                    .child(label),
            );
        }

        let hour = self.hour;
        let minute = self.minute;
        let time_row = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SPACE_XS))
            .child(
                widgets::icon_button(p, "picker-hour-prev", "icons/minus.svg", 14., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.hour = (this.hour + 23) % 24;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .w(px(52.))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.ink)
                    .child(format!("{hour:02} 时")),
            )
            .child(
                widgets::icon_button(p, "picker-hour-next", "icons/plus.svg", 14., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.hour = (this.hour + 1) % 24;
                        cx.notify();
                    }),
                ),
            )
            .child(
                div()
                    .w(px(52.))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.ink)
                    .child(format!("{minute:02} 分")),
            )
            .child(
                widgets::icon_button(p, "picker-minute-prev", "icons/minus.svg", 14., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.minute = (this.minute + 45) % 60;
                        cx.notify();
                    })),
            )
            .child(
                widgets::icon_button(p, "picker-minute-next", "icons/plus.svg", 14., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.minute = (this.minute + 15) % 60;
                        cx.notify();
                    })),
            );

        let card = widgets::card(p)
            .w(px(300.))
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .p(px(SPACE_LG))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(
                        widgets::icon_button(
                            p,
                            "picker-prev",
                            "icons/chevron-left.svg",
                            16.,
                            false,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.month = shift_month(this.month, -1);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(format!(
                                "{} 年 {} 月 · {}",
                                month.year(),
                                month.month(),
                                self.title
                            )),
                    )
                    .child(
                        widgets::icon_button(
                            p,
                            "picker-next",
                            "icons/chevron-right.svg",
                            16.,
                            false,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.month = shift_month(this.month, 1);
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(weekday)
            .child(grid)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_MD))
                    .child(
                        widgets::button(p, "picker-today", "今天", ButtonKind::Ghost).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let today = date_utils::start_of_day(crate::logic::today_zero());
                                this.month = month_start(today);
                                this.day = today;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(time_row),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_SM))
                    .child(
                        widgets::button(p, "picker-clear", "清除", ButtonKind::Ghost).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.open = false;
                                cx.emit(DatePickerEvent::Picked(None));
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .child(
                                widgets::button(p, "picker-cancel", "取消", ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.close(cx)
                                    })),
                            )
                            .child(
                                widgets::button(p, "picker-confirm", "确定", ButtonKind::Primary)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.confirm(cx)
                                    })),
                            ),
                    ),
            );

        div()
            .id("date-picker-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(Hsla::from(rgb(0x000000)).opacity(0.32))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| this.close(cx)),
            )
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                    .child(card),
            )
            .into_any_element()
    }
}

impl Render for DatePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);
        self.render_overlay(&p, cx)
    }
}

fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_default()
}
