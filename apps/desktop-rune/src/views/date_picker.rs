//! 日期 + 时间选择弹层（详情截止/开始、新建截止、快速添加共用）。
//!
//! 版式照 GPUI `views/date_picker.rs`：300 宽卡、月历 6×7（格 34、周一起始）、
//! 时分步进（时 ±1、分 ±15）、今天/清除/取消/确定；点日期只改日、确定才写回。

use chrono::{Datelike, Local, TimeZone};
use rune::{El, col, el, icon, row, text};
use rune_kit::TextInput;

use crate::logic;
use crate::state::{DateTarget, State};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};
use crate::views::dialogs;

const CELL: f32 = 34.0;

fn target_title(target: DateTarget) -> &'static str {
    match target {
        DateTarget::DetailDue => "截止日期",
        DateTarget::DetailStart => "开始日期",
        DateTarget::CreateDue => "新建截止",
        DateTarget::CreateStart => "新建开始",
        DateTarget::CreateReminder => "新建提醒",
        DateTarget::QuickAdd => "快速添加截止",
        DateTarget::QaReminder => "快速添加提醒",
        DateTarget::QuickReminder => "提醒时间",
        DateTarget::FilterDueFrom => "截止起",
        DateTarget::FilterDueUntil => "截止止（不含）",
        DateTarget::FilterCreatedFrom => "创建起",
        DateTarget::FilterDoneFrom => "完成起",
    }
}

/// 日期格：选中实底 + on_accent；今天 accent_soft + accent；本月 ink、余月 faint。
/// 副标优先显示休/班（绿/橙），否则显示农历/节气/节日（对齐 Tauri picker-calendar）。
fn day_cell(s: &State, p: &Palette, index: usize, day: i64, in_month: bool) -> El {
    let picker = &s.date_picker;
    let selected = picker.day == day;
    let today = day == logic::day_start(logic::now_ms());
    let date = Local
        .timestamp_millis_opt(day)
        .single()
        .map(|dt| dt.date_naive());
    let label = date.map(|date| date.day().to_string()).unwrap_or_default();
    let holiday = date.and_then(|date| {
        s.snapshot
            .as_ref()
            .and_then(|snap| snap.holidays.get(&date.format("%Y-%m-%d").to_string()))
    });
    let sub_label: Option<(String, rune::Color)> = if let Some((rest, _)) = holiday {
        Some((
            if *rest { "休" } else { "班" }.to_string(),
            if *rest { p.ok } else { p.warn },
        ))
    } else if s.calendar_lunar {
        date.and_then(crate::lunar::day_sub_label)
            .map(|label| (label, p.faint))
    } else {
        None
    };
    let sub_color = |color: rune::Color| {
        if selected {
            p.on_accent
        } else if today {
            p.accent
        } else {
            color
        }
    };
    let scale = theme::font_scale().max(1.0);
    let cell = CELL * scale;
    el().key(format!("picker-day-{index}"))
        .role("button")
        .label(label.clone())
        .focusable(true)
        .h(cell)
        .w(cell)
        .center()
        .radius(RADIUS)
        .fill(if selected {
            p.accent
        } else if today {
            p.accent_soft()
        } else {
            NONE
        })
        .hover(if selected { NONE } else { p.hover })
        .press(p.press)
        .on_press(move |s: &mut State| s.date_picker_select(day))
        .child(
            col()
                .center()
                .gap(0.0)
                .child(
                    text(label)
                        .font(theme::style(theme::TEXT_XS))
                        .color(if selected {
                            p.on_accent
                        } else if today {
                            p.accent
                        } else if in_month {
                            p.ink
                        } else {
                            p.faint
                        }),
                )
                .child(match sub_label {
                    Some((sub, color)) => text(sub)
                        .font(theme::style(
                            rune::TextStyle::new(9.0, 400.0).lh(10.0),
                        ))
                        .color(sub_color(color))
                        .max_w(cell - 4.0)
                        .truncate(),
                    None => el(),
                }),
        )
}

fn text_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    primary: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .min_h(26.0)
        .py(SPACE_XXS)
        .px(SPACE_MD)
        .center()
        .radius(RADIUS)
        .fill(if primary { p.accent } else { p.control })
        .border(if primary { 0.0 } else { 1.0 }, p.stroke)
        .hover(if primary {
            rune::Color {
                a: 0.88,
                ..p.accent
            }
        } else {
            p.control_hover
        })
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_XS))
                .color(if primary { p.on_accent } else { p.ink }),
        )
}

fn time_step(
    state: &State,
    p: &Palette,
    key: &'static str,
    label: &'static str,
    ic: &'static rune::Icon,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let glyph = icon(ic, ICON_SM).color(p.muted);
    let glyph = match state.icon_pose(key) {
        Some(pose) => glyph.transform_matrix(pose.matrix()),
        None => glyph,
    };
    el().key(key)
        .role("button")
        .focusable(true)
        .label(label)
        .help(label)
        .size(CONTROL_SMALL, CONTROL_SMALL)
        .center()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .hover_group()
        .on_hover_change(widgets::icon_hover_play(key.to_string()))
        .on_press(on_press)
        .child(glyph)
}

pub fn overlay(s: &State, p: &Palette, dark: bool) -> El {
    let picker = &s.date_picker;
    let month = Local
        .timestamp_millis_opt(picker.month)
        .single()
        .unwrap_or_else(Local::now);
    let month_label = format!(
        "{} 年 {} 月 · {}",
        month.year(),
        month.month(),
        target_title(picker.target)
    );
    let grid_start = logic::picker_grid_start(picker.month);

    let scale = theme::font_scale().max(1.0);
    let cell = CELL * scale;
    let mut weekday = row().gap(SPACE_XXS);
    for label in ["一", "二", "三", "四", "五", "六", "日"] {
        weekday = weekday.child(
            el().w(cell).center().child(
                text(label)
                    .font(theme::style(theme::TEXT_MICRO))
                    .color(p.faint),
            ),
        );
    }
    let mut grid = col().gap(SPACE_XXS);
    for row_index in 0..6 {
        let mut line = row().gap(SPACE_XXS);
        for column in 0..7 {
            let index = row_index * 7 + column;
            let day = grid_start + index as i64 * 86_400_000;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now);
            let in_month = dt.month() == month.month() && dt.year() == month.year();
            line = line.child(day_cell(s, p, index, day, in_month));
        }
        grid = grid.child(line);
    }

    let time_row = row()
        .gap(SPACE_XXS)
        .center_y()
        .child(time_step(
            s,
            p,
            "picker-hour-prev",
            "减 1 小时",
            &icons::MINUS,
            |s: &mut State| s.date_picker_hour(-1),
        ))
        .child(
            // 时可键入（GPUI `hour_input`：44 宽，键入 clamp 0–23）。
            TextInput::new(&picker.hour_text)
                .plain()
                .width(Some(36.0 * scale))
                .height(30.0 * scale)
                .on_edit(|s: &mut State| &mut s.date_picker.hour_text)
                .on_change(|s: &mut State, _| s.date_picker_hour_typed())
                .on_submit(|s: &mut State, _| s.date_picker_sync_time_text())
                .build(s.kit(dark))
                .key("picker-hour-input"),
        )
        .child(
            text("时")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted),
        )
        .child(time_step(
            s,
            p,
            "picker-hour-next",
            "加 1 小时",
            &icons::PLUS,
            |s: &mut State| s.date_picker_hour(1),
        ))
        .child(
            // 分可键入（GPUI `minute_input`：键入 clamp 0–59）。
            TextInput::new(&picker.minute_text)
                .plain()
                .width(Some(36.0 * scale))
                .height(30.0 * scale)
                .on_edit(|s: &mut State| &mut s.date_picker.minute_text)
                .on_change(|s: &mut State, _| s.date_picker_minute_typed())
                .on_submit(|s: &mut State, _| s.date_picker_sync_time_text())
                .build(s.kit(dark))
                .key("picker-minute-input"),
        )
        .child(
            text("分")
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted),
        )
        .child(time_step(
            s,
            p,
            "picker-minute-prev",
            "减 15 分钟",
            &icons::MINUS,
            |s: &mut State| s.date_picker_minute(-15),
        ))
        .child(time_step(
            s,
            p,
            "picker-minute-next",
            "加 15 分钟",
            &icons::PLUS,
            |s: &mut State| s.date_picker_minute(15),
        ));

    let card = col()
        .key("date-picker-card")
        .w((300.0 * scale).min(520.0))
        .padding(SPACE_LG)
        .gap(SPACE_SM)
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(widgets::icon_button_small(
                    s,
                    p,
                    "picker-prev",
                    &icons::CHEVRON_LEFT,
                    "上个月",
                    false,
                    |s: &mut State| s.date_picker_shift_month(-1),
                ))
                .child(
                    text(month_label)
                        .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(widgets::icon_button_small(
                    s,
                    p,
                    "picker-next",
                    &icons::CHEVRON_RIGHT,
                    "下个月",
                    false,
                    |s: &mut State| s.date_picker_shift_month(1),
                )),
        )
        .child(weekday)
        .child(grid)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .gap(SPACE_MD)
                .child(text_button(
                    p,
                    "picker-today",
                    "今天",
                    false,
                    |s: &mut State| s.date_picker_today(),
                ))
                // 筛选器日期字段只取日期：不显示时/分步进（确认写回 YYYY-MM-DD）。
                .child(if picker.target.is_date_only() {
                    el()
                } else {
                    time_row
                }),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text_button(
                    p,
                    "picker-clear",
                    "清除",
                    false,
                    |s: &mut State| s.date_picker_clear(),
                ))
                .child(
                    row()
                        .gap(SPACE_SM)
                        .center_y()
                        .child(text_button(
                            p,
                            "picker-cancel",
                            "取消",
                            false,
                            |s: &mut State| s.date_picker_close(),
                        ))
                        .child(text_button(
                            p,
                            "picker-confirm",
                            "确定",
                            true,
                            |s: &mut State| s.date_picker_confirm(),
                        )),
                ),
        );

    dialogs::modal_root(
        p,
        "date-picker",
        |s: &mut State| s.date_picker_close(),
        card,
    )
}
