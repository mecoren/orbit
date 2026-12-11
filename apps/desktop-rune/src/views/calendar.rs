//! 日历视图：月 / 周 / 议程 / 年 四档。
//!
//! 分桶按本地日界（`logic::day_start`），与列表/统计同口径；今日用主题色实心块。
//! 周起始与周数/节假日显示取 `rune_settings.json`；节假日名称来自 core 快照。

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use rune::{El, col, el, row, text};

use crate::logic;
use crate::state::{CalendarMode, State};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};
use rune_kit::ScrollBar as _;

pub fn render(s: &State, p: &Palette) -> El {
    let header = header(s, p);
    let body = match s.calendar_mode {
        CalendarMode::Month => month_view(s, p, s.calendar_month),
        CalendarMode::Week => week_view(s, p),
        CalendarMode::Agenda => agenda_view(s, p),
        CalendarMode::Year => year_view(s, p),
    };
    widgets::card(p)
        .key("calendar-card")
        .grow(1.0)
        .h_full()
        .child(header)
        .child(body)
}

fn header(s: &State, p: &Palette) -> El {
    let mut modes = row()
        .key("cal-mode-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.layer);
    for mode in CalendarMode::ALL {
        let on = s.calendar_mode == mode;
        modes = modes.child(
            el().key(format!("cal-mode-{}", mode.label()))
                .role("button")
                .label(mode.label())
                .h(CONTROL_MEDIUM)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .fill(if on { p.control_checked } else { NONE })
                .border(if on { 1.0 } else { 0.0 }, if on { p.stroke } else { NONE })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.calendar_mode = mode)
                .child(text(mode.label()).font(theme::TEXT_SMALL).color(if on {
                    p.ink
                } else {
                    p.muted
                })),
        );
    }
    let label = calendar_label(s);
    row()
        .key("calendar-header")
        .w_full()
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
        .child(text(label).font(theme::TEXT_UI_SEMIBOLD).color(p.ink))
        .child(el().grow(1.0))
        .child(modes)
        .child(widgets::icon_button_small(
            p,
            "cal-prev",
            &icons::CHEVRON_LEFT,
            "上一段",
            false,
            |s: &mut State| match s.calendar_mode {
                CalendarMode::Month => s.calendar_month -= 1,
                CalendarMode::Week => s.calendar_week_offset -= 1,
                CalendarMode::Agenda => s.calendar_month -= 1,
                CalendarMode::Year => s.calendar_year -= 1,
            },
        ))
        .child(
            el().key("cal-today")
                .role("button")
                .label("今天")
                .h(28.0)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS)
                .hover(p.hover)
                .press(p.press)
                .on_press(|s: &mut State| {
                    s.calendar_month = 0;
                    s.calendar_week_offset = 0;
                    s.calendar_year = 0;
                })
                .child(text("今天").font(theme::TEXT_XS).color(p.muted)),
        )
        .child(widgets::icon_button_small(
            p,
            "cal-next",
            &icons::CHEVRON_RIGHT,
            "下一段",
            false,
            |s: &mut State| match s.calendar_mode {
                CalendarMode::Month => s.calendar_month += 1,
                CalendarMode::Week => s.calendar_week_offset += 1,
                CalendarMode::Agenda => s.calendar_month += 1,
                CalendarMode::Year => s.calendar_year += 1,
            },
        ))
}

fn calendar_label(s: &State) -> String {
    let today = Local::now().date_naive();
    match s.calendar_mode {
        CalendarMode::Month | CalendarMode::Agenda => {
            let first = add_months(month_first(today.year(), today.month()), s.calendar_month);
            if s.calendar_mode == CalendarMode::Agenda {
                format!("{} 年 {} 月 · 议程", first.year(), first.month())
            } else {
                format!("{} 年 {} 月", first.year(), first.month())
            }
        }
        CalendarMode::Week => {
            let start = week_start(today, s.calendar_week_start)
                + Duration::weeks(s.calendar_week_offset as i64);
            let end = start + Duration::days(6);
            format!(
                "{} 月 {} 日 – {} 月 {} 日",
                start.month(),
                start.day(),
                end.month(),
                end.day()
            )
        }
        CalendarMode::Year => format!("{} 年", today.year() + s.calendar_year),
    }
}

// ── 月 ──────────────────────────────────────────────────────────────────────

fn month_view(s: &State, p: &Palette, offset: i32) -> El {
    let today = Local::now().date_naive();
    let first = add_months(month_first(today.year(), today.month()), offset);
    let month = first.month();
    let grid_start = week_start(first, s.calendar_week_start);
    let by_day = tasks_by_day(s);
    let holidays = s.snapshot.as_ref().map(|snap| &snap.holidays);

    let weekday_row = weekday_row(p, s.calendar_week_start, s.calendar_show_weeks);
    let mut grid = col().key("cal-grid").w_full().gap(2.0);
    for week in 0..6 {
        let mut week_row = row().key(format!("cal-week-{week}")).w_full().gap(2.0);
        if s.calendar_show_weeks {
            let week_no = (grid_start + Duration::days(week * 7)).iso_week().week();
            week_row = week_row.child(
                text(format!("W{week_no:02}"))
                    .font(theme::TEXT_MICRO)
                    .color(p.faint)
                    .w(24.0),
            );
        }
        for slot in 0..7 {
            let date = grid_start + Duration::days(week * 7 + slot);
            week_row = week_row.child(day_cell(
                s,
                p,
                date,
                by_day
                    .get(&local_day_ms(date))
                    .map(|v| v.as_slice())
                    .unwrap_or(&[]),
                date == today,
                date.month() == month,
                holidays.and_then(|m| m.get(&date.format("%Y-%m-%d").to_string())),
                84.0,
                3,
            ));
        }
        grid = grid.child(week_row);
    }
    col()
        .key("cal-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .scroll_bar_styled(widgets::scroll_style(p))
        .padding(SPACE_LG)
        .child(weekday_row)
        .child(grid)
}

// ── 周 ──────────────────────────────────────────────────────────────────────

fn week_view(s: &State, p: &Palette) -> El {
    let today = Local::now().date_naive();
    let start =
        week_start(today, s.calendar_week_start) + Duration::weeks(s.calendar_week_offset as i64);
    let by_day = tasks_by_day(s);
    let holidays = s.snapshot.as_ref().map(|snap| &snap.holidays);
    let mut cols = row()
        .key("cal-week-columns")
        .w_full()
        .h_full()
        .min_h(520.0)
        .gap(2.0);
    let weekdays = weekday_names(s.calendar_week_start);
    for (slot, weekday) in weekdays.iter().enumerate() {
        let date = start + Duration::days(slot as i64);
        let tasks = by_day
            .get(&local_day_ms(date))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let mut chips = col().key("cal-week-chips").w_full().gap(3.0);
        for idx in tasks.iter().take(20) {
            let task = &s.task_refs[*idx];
            let id = task.id;
            chips = chips.child(
                text(format!("· {}", task.title))
                    .key(format!("cal-chip-{id}"))
                    .font(theme::TEXT_MICRO)
                    .color(if task.done { p.faint } else { p.ink })
                    .truncate()
                    .on_press(move |s: &mut State| s.open_detail(id)),
            );
        }
        cols = cols.child(
            col()
                .key(format!("cal-week-day-{}", date.num_days_from_ce()))
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .gap(SPACE_SM)
                .padding(SPACE_SM)
                .radius(RADIUS)
                .border(1.0, if date == today { p.accent } else { p.stroke })
                .fill(if date == today { p.accent_soft() } else { NONE })
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .child(
                            col().gap(0.0).child(
                                text(format!("{} {}", weekday, date.day()))
                                    .font(theme::TEXT_CAPTION_MEDIUM)
                                    .color(if date == today { p.accent } else { p.ink }),
                            ),
                        )
                        .child(
                            text(if tasks.is_empty() {
                                String::new()
                            } else {
                                tasks.len().to_string()
                            })
                            .font(theme::TEXT_MICRO)
                            .color(p.faint),
                        ),
                )
                .child(
                    text(
                        holidays
                            .and_then(|m| m.get(&date.format("%Y-%m-%d").to_string()))
                            .map(|(_, name)| name.clone())
                            .unwrap_or_default(),
                    )
                    .font(theme::TEXT_MICRO)
                    .color(p.warn),
                )
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(rune::ScrollSpec::default())
                        .scroll_bar_styled(widgets::scroll_style(p))
                        .child(chips),
                ),
        );
    }
    col()
        .key("cal-week-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .scroll_bar_styled(widgets::scroll_style(p))
        .padding(SPACE_LG)
        .child(cols)
}

// ── 议程 ────────────────────────────────────────────────────────────────────

fn agenda_view(s: &State, p: &Palette) -> El {
    let today = Local::now().date_naive();
    let first = add_months(month_first(today.year(), today.month()), s.calendar_month);
    let start = local_day_ms(first);
    let end = local_day_ms(add_months(first, 1));
    let mut rows = col().key("cal-agenda").w_full().gap(2.0);
    let mut current_day: Option<i64> = None;
    let mut bucket: Vec<usize> = Vec::new();
    let mut ordered: Vec<usize> = s
        .task_refs
        .iter()
        .enumerate()
        .filter(|(_, task)| task.due.is_some_and(|due| due >= start && due < end))
        .map(|(idx, _)| idx)
        .collect();
    ordered.sort_by_key(|idx| s.task_refs[*idx].due.unwrap_or(0));
    for idx in ordered {
        let task = &s.task_refs[idx];
        let day = task.due.map(logic::day_start).unwrap_or(0);
        if current_day != Some(day) {
            if let Some(day) = current_day {
                rows = rows.child(agenda_day(s, p, day, &bucket, today));
            }
            current_day = Some(day);
            bucket.clear();
        }
        bucket.push(idx);
    }
    if let Some(day) = current_day {
        rows = rows.child(agenda_day(s, p, day, &bucket, today));
    }
    if rows_is_empty(s, start, end) {
        rows = rows.child(
            col().w_full().py(48.0).center().child(
                text("本月没有排期任务")
                    .font(theme::TEXT_SMALL)
                    .color(p.muted),
            ),
        );
    }
    col()
        .key("cal-agenda-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .scroll_bar_styled(widgets::scroll_style(p))
        .padding(SPACE_LG)
        .child(rows)
}

fn rows_is_empty(s: &State, start: i64, end: i64) -> bool {
    !s.task_refs
        .iter()
        .any(|task| task.due.is_some_and(|due| due >= start && due < end))
}

fn agenda_day(s: &State, p: &Palette, day: i64, tasks: &[usize], today: NaiveDate) -> El {
    let date = Local
        .timestamp_millis_opt(day)
        .single()
        .map(|d| d.date_naive())
        .unwrap_or_else(|| Local::now().date_naive());
    let mut list = col().gap(2.0);
    for idx in tasks {
        let task = &s.task_refs[*idx];
        let id = task.id;
        list = list.child(
            row()
                .key(format!("agenda-{}-{id}", date.num_days_from_ce()))
                .w_full()
                .h(30.0)
                .px(SPACE_SM)
                .gap(SPACE_MD)
                .center_y()
                .radius(RADIUS)
                .hover(p.hover)
                .on_press(move |s: &mut State| s.open_detail(id))
                .child(widgets::checkbox(
                    p,
                    format!("agenda-check-{id}"),
                    task.done,
                    format!("完成 {}", task.title),
                    None,
                    move |s: &mut State| s.toggle_complete(id),
                ))
                .child(
                    text(task.title.clone())
                        .font(theme::TEXT_SMALL)
                        .color(if task.done { p.faint } else { p.ink })
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(logic::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize])
                        .font(theme::TEXT_CAPTION)
                        .color(p.priority(task.priority)),
                ),
        );
    }
    col()
        .key(format!("agenda-day-{}", date.num_days_from_ce()))
        .w_full()
        .gap(SPACE_XS)
        .pb(SPACE_MD)
        .child(
            row()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text(format!("{} 月 {} 日", date.month(), date.day()))
                        .font(theme::TEXT_SMALL_MEDIUM)
                        .color(if date == today { p.accent } else { p.ink }),
                )
                .child(
                    text(if date == today { "今天" } else { "" })
                        .font(theme::TEXT_CAPTION)
                        .color(p.accent),
                )
                .child(el().grow(1.0))
                .child(
                    text(tasks.len().to_string())
                        .font(theme::TEXT_CAPTION)
                        .color(p.faint),
                ),
        )
        .child(list)
}

// ── 年 ──────────────────────────────────────────────────────────────────────

fn year_view(s: &State, p: &Palette) -> El {
    let year = Local::now().year() + s.calendar_year;
    let by_day = tasks_by_day(s);
    let mut rows = col().key("cal-year").w_full().gap(SPACE_LG);
    for quarter in 0..4 {
        let mut row_ = row()
            .key(format!("cal-year-row-{quarter}"))
            .w_full()
            .gap(SPACE_LG);
        for m in 1..=3 {
            let month = (quarter * 3 + m) as u32;
            row_ = row_.child(mini_month(s, p, year, month, &by_day));
        }
        rows = rows.child(row_);
    }
    col()
        .key("cal-year-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .scroll_bar_styled(widgets::scroll_style(p))
        .padding(SPACE_LG)
        .child(rows)
}

fn mini_month(
    s: &State,
    p: &Palette,
    year: i32,
    month: u32,
    by_day: &std::collections::HashMap<i64, Vec<usize>>,
) -> El {
    let first = month_first(year, month);
    let start = week_start(first, s.calendar_week_start);
    let today = Local::now().date_naive();
    let offset = (year - today.year()) * 12 + month as i32 - today.month() as i32;
    let mut grid = col().w_full().gap(1.0);
    for week in 0..6 {
        let mut row_ = row().w_full().gap(1.0);
        for slot in 0..7 {
            let date = start + Duration::days(week * 7 + slot);
            let tasks = by_day
                .get(&local_day_ms(date))
                .map(|v| v.len())
                .unwrap_or(0);
            let in_month = date.month() == month;
            row_ = row_.child(
                col()
                    .key(format!("mini-{}-{}", date.num_days_from_ce(), slot))
                    .grow(1.0)
                    .h(18.0)
                    .center()
                    .radius(3.0)
                    .fill(if date == today {
                        p.accent
                    } else if !in_month {
                        NONE
                    } else if tasks > 0 {
                        p.hover
                    } else {
                        NONE
                    })
                    .child(text(date.day().to_string()).font(theme::TEXT_MICRO).color(
                        if date == today {
                            p.on_accent
                        } else if in_month {
                            p.muted
                        } else {
                            p.faint
                        },
                    )),
            );
        }
        grid = grid.child(row_);
    }
    col()
        .key(format!("mini-month-{year}-{month}"))
        .w_full()
        .gap(SPACE_XS)
        .padding(SPACE_SM)
        .radius(RADIUS_CARD)
        .border(1.0, p.stroke)
        .hover(p.hover)
        .on_press(move |s: &mut State| {
            s.calendar_month = offset;
            s.calendar_mode = CalendarMode::Month;
        })
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(format!("{month} 月"))
                        .font(theme::TEXT_CAPTION_MEDIUM)
                        .color(p.ink),
                )
                .child(el().grow(1.0)),
        )
        .child(grid)
}

// ── 共用 ────────────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn day_cell(
    s: &State,
    p: &Palette,
    date: NaiveDate,
    tasks: &[usize],
    is_today: bool,
    in_month: bool,
    holiday: Option<&(bool, String)>,
    height: f32,
    max_chips: usize,
) -> El {
    let mut chips = col().key("cal-chips").w_full().gap(2.0);
    for idx in tasks.iter().take(max_chips) {
        let task = &s.task_refs[*idx];
        let id = task.id;
        chips = chips.child(
            text(format!("· {}", task.title))
                .key(format!("cal-chip-{id}"))
                .font(theme::TEXT_MICRO)
                .color(if task.done { p.faint } else { p.ink })
                .truncate()
                .on_press(move |s: &mut State| s.open_detail(id))
                .on_drag(
                    move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                        if drag.phase != rune::Phase::Up || drag.cancelled() {
                            return;
                        }
                        let cell_w = s.calendar_cell_w.max(1.0);
                        let cell_h = s.calendar_cell_h.max(1.0);
                        let days = (drag.dx / cell_w).round() as i64
                            + (drag.dy / cell_h).round() as i64 * 7;
                        s.reschedule_task(id, days);
                    },
                ),
        );
    }
    if tasks.len() > max_chips {
        chips = chips.child(
            text(format!("+{} 条", tasks.len() - max_chips))
                .font(theme::TEXT_MICRO)
                .color(p.faint),
        );
    }
    let (rest, holiday_name) = match holiday {
        Some((is_holiday, name)) => (*is_holiday, name.as_str()),
        None => (false, ""),
    };
    col()
        .key(format!("cal-day-{}", date.num_days_from_ce()))
        .grow(1.0)
        .h(height)
        .padding(SPACE_SM)
        .gap(2.0)
        .radius(RADIUS)
        .border(1.0, if is_today { p.accent } else { p.stroke })
        .fill(if is_today { p.accent_soft() } else { NONE })
        .on_layout_tx(|s: &mut State, rect: [f32; 4], _: &mut rune::Tx| {
            s.calendar_cell_w = rect[2];
            s.calendar_cell_h = rect[3];
        })
        .child(
            row()
                .w_full()
                .justify_between()
                .child(
                    row()
                        .gap(SPACE_XS)
                        .center_y()
                        .child(
                            text(date.day().to_string())
                                .font(if is_today {
                                    theme::TEXT_CAPTION_MEDIUM
                                } else {
                                    theme::TEXT_CAPTION
                                })
                                .color(if is_today {
                                    p.accent
                                } else if in_month {
                                    p.ink
                                } else {
                                    p.faint
                                }),
                        )
                        .child(if s.calendar_lunar {
                            text(crate::lunar::day_sub_label(date).unwrap_or_default())
                                .font(theme::TEXT_MICRO)
                                .color(if is_today { p.accent } else { p.faint })
                        } else {
                            el()
                        })
                        .child(if holiday_name.is_empty() {
                            el()
                        } else {
                            text(holiday_name).font(theme::TEXT_MICRO).color(if rest {
                                p.warn
                            } else {
                                p.muted
                            })
                        }),
                )
                .child(
                    text(if tasks.is_empty() {
                        String::new()
                    } else {
                        tasks.len().to_string()
                    })
                    .font(theme::TEXT_MICRO)
                    .color(p.faint),
                ),
        )
        .child(chips)
}

fn weekday_row(p: &Palette, week_start: u8, show_weeks: bool) -> El {
    let mut row_ = row()
        .key("cal-weekdays")
        .w_full()
        .padding(SPACE_XS)
        .gap(2.0);
    if show_weeks {
        row_ = row_.child(el().w(24.0));
    }
    for name in weekday_names(week_start) {
        row_ = row_.child(
            col()
                .grow(1.0)
                .center()
                .child(text(name).font(theme::TEXT_CAPTION).color(p.faint)),
        );
    }
    row_
}

fn weekday_names(week_start: u8) -> [&'static str; 7] {
    if week_start == 1 {
        ["日", "一", "二", "三", "四", "五", "六"]
    } else {
        ["一", "二", "三", "四", "五", "六", "日"]
    }
}

fn tasks_by_day(s: &State) -> std::collections::HashMap<i64, Vec<usize>> {
    let mut by_day: std::collections::HashMap<i64, Vec<usize>> = std::collections::HashMap::new();
    for idx in s.visible_task_indices() {
        let Some(due) = s.task_refs[idx].due else {
            continue;
        };
        by_day.entry(logic::day_start(due)).or_default().push(idx);
    }
    by_day
}

fn week_start(date: NaiveDate, week_start: u8) -> NaiveDate {
    let weekday = if week_start == 1 {
        date.weekday().num_days_from_sunday() as i64
    } else {
        date.weekday().num_days_from_monday() as i64
    };
    date - Duration::days(weekday)
}

fn month_first(year: i32, month: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, 1)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 1, 1).unwrap())
}

fn add_months(date: NaiveDate, delta: i32) -> NaiveDate {
    let mut year = date.year();
    let mut month = date.month() as i32 + delta;
    while month > 12 {
        month -= 12;
        year += 1;
    }
    while month < 1 {
        month += 12;
        year -= 1;
    }
    month_first(year, month as u32)
}

fn local_day_ms(date: NaiveDate) -> i64 {
    let midnight = date.and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}
