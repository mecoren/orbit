//! 日历视图（月档）：6×7 网格、日格 84 高、任务 chip 最多 3 条。
//!
//! 分桶按本地日界（`logic::day_start`），与列表/统计同口径；今日用主题色实心块。

use chrono::{Datelike, Duration, NaiveDate, TimeZone};
use rune::{El, col, el, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

pub fn render(s: &State, p: &Palette) -> El {
    let today_start = logic::local_today_zero();
    let now = chrono::Local
        .timestamp_millis_opt(today_start)
        .single()
        .unwrap_or_else(chrono::Local::now);
    let first = month_first(now.year(), now.month());
    let first = add_months(first, s.calendar_month);
    let (year, month) = (first.year(), first.month());
    let weekday = first.weekday().num_days_from_monday() as i64;
    let grid_start = first - Duration::days(weekday);
    let today_day = day_of(today_start);

    let mut by_day: std::collections::HashMap<i64, Vec<usize>> = std::collections::HashMap::new();
    for (idx, task) in s.task_refs.iter().enumerate() {
        let Some(due) = task.due else { continue };
        by_day.entry(logic::day_start(due)).or_default().push(idx);
    }

    let weekdays = ["一", "二", "三", "四", "五", "六", "日"];
    let header = row()
        .key("calendar-header")
        .w_full()
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
        .child(
            text(format!("{year} 年 {month} 月"))
                .font(theme::TEXT_UI_SEMIBOLD)
                .color(p.ink),
        )
        .child(el().grow(1.0))
        .child(widgets::icon_button_small(
            p,
            "cal-prev",
            &icons::CHEVRON_LEFT,
            "上个月",
            false,
            |s: &mut State| s.calendar_month -= 1,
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
                .on_press(|s: &mut State| s.calendar_month = 0)
                .child(text("今天").font(theme::TEXT_XS).color(p.muted)),
        )
        .child(widgets::icon_button_small(
            p,
            "cal-next",
            &icons::CHEVRON_RIGHT,
            "下个月",
            false,
            |s: &mut State| s.calendar_month += 1,
        ));

    let mut weekday_row = row()
        .key("cal-weekdays")
        .w_full()
        .padding(SPACE_XS)
        .gap(2.0);
    for name in weekdays {
        weekday_row = weekday_row.child(
            col()
                .grow(1.0)
                .center()
                .child(text(name).font(theme::TEXT_CAPTION).color(p.faint)),
        );
    }

    let mut grid = col().key("cal-grid").w_full().gap(2.0);
    for week in 0..6 {
        let mut week_row = row().key(format!("cal-week-{week}")).w_full().gap(2.0);
        for slot in 0..7 {
            let date = grid_start + Duration::days(week * 7 + slot);
            let day_start = local_day_ms(date);
            let tasks = by_day.get(&day_start).cloned().unwrap_or_default();
            let is_today = date == today_day;
            let in_month = date.month() == month;
            week_row = week_row.child(day_cell(
                s,
                p,
                date,
                &tasks,
                is_today,
                in_month,
                today_start,
            ));
        }
        grid = grid.child(week_row);
    }

    widgets::card(p)
        .key("calendar-card")
        .grow(1.0)
        .h_full()
        .child(header)
        .child(weekday_row)
        .child(
            col()
                .key("cal-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .padding(SPACE_LG)
                .child(grid),
        )
}

fn day_cell(
    s: &State,
    p: &Palette,
    date: NaiveDate,
    tasks: &[usize],
    is_today: bool,
    in_month: bool,
    _today_start: i64,
) -> El {
    let mut chips = col().key("cal-chips").w_full().gap(2.0);
    for idx in tasks.iter().take(3) {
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
    if tasks.len() > 3 {
        chips = chips.child(
            text(format!("+{} 条", tasks.len() - 3))
                .font(theme::TEXT_MICRO)
                .color(p.faint),
        );
    }

    col()
        .key(format!("cal-day-{}", date.num_days_from_ce()))
        .grow(1.0)
        .h(84.0)
        .padding(SPACE_SM)
        .gap(2.0)
        .radius(RADIUS)
        .border(1.0, if is_today { p.accent } else { p.stroke })
        .fill(if is_today { p.accent_soft() } else { NONE })
        .child(
            row()
                .w_full()
                .justify_between()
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

fn day_of(ms: i64) -> NaiveDate {
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.date_naive())
        .unwrap_or_else(|| chrono::Local::now().date_naive())
}

fn local_day_ms(date: NaiveDate) -> i64 {
    let midnight = date.and_hms_opt(0, 0, 0).unwrap_or_default();
    chrono::Local
        .from_local_datetime(&midnight)
        .single()
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}
