//! 日历视图：月 / 周 / 议程 / 年 四档。
//!
//! 分桶按本地日界（`logic::day_start`），与列表/统计同口径；今日用主题色实心块。
//! 周起始与周数/节假日显示取 `rune_settings.json`；节假日名称来自 core 快照。

use std::hash::{Hash, Hasher};

use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use rune::{Color, El, GrowthSpec, col, el, icon, row, text};

use crate::logic;
use crate::state::{AgendaEntry, CalendarMode, State};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};

pub fn render(s: &State, p: &Palette) -> El {
    let header = header(s, p);
    let body = match s.calendar_mode {
        CalendarMode::Month => month_view(s, p, s.calendar_month),
        CalendarMode::Week => week_view(s, p),
        CalendarMode::Timeline => timeline_view(s, p),
        CalendarMode::Agenda => agenda_view(s, p),
        CalendarMode::Year => year_view(s, p),
    };
    widgets::card(p)
        .key("calendar-card")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(header)
        .child(body)
}

fn calendar_content_width(s: &State) -> f32 {
    let detail_w = if s.detail_open && !s.detail_overlay_active() {
        s.detail_width + SPACE_TEN
    } else {
        0.0
    };
    (s.viewport_w - s.sidebar_effective_width() - 2.0 * SPACE_LG - detail_w - 6.0).max(320.0)
}

/// 月/周/年右栏在宽内容区显示；900 最小窗叠加详情抽屉时隐藏，主网格独占宽度。
fn calendar_side_panel_visible(s: &State) -> bool {
    calendar_content_width(s) >= 720.0
}

fn header(s: &State, p: &Palette) -> El {
    let labels: Vec<&str> = CalendarMode::ALL.iter().map(|mode| mode.label()).collect();
    let mode_index = CalendarMode::ALL
        .iter()
        .position(|mode| *mode == s.calendar_mode)
        .unwrap_or(0);
    let modes = widgets::segmented(
        p,
        "cal-mode-segment",
        &labels,
        mode_index,
        |s: &mut State, index| {
            let mode = CalendarMode::ALL[index];
            s.calendar_mode = mode;
            if mode == CalendarMode::Timeline && s.timeline_scroll <= 0.0 {
                s.timeline_scroll = 7.0 * 48.0; // 默认从 07:00 起看
            }
        },
    );
    let label = calendar_label(s);
    let label_el = text(label)
        .font(theme::style(theme::TEXT_UI_SEMIBOLD))
        .color(p.ink)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .truncate();
    // 月/周/年/议程提供日期口径切换（时间轴按块起点语义，不提供；Tauri 同口径）。
    let date_field = (s.calendar_mode != CalendarMode::Timeline).then(|| {
        widgets::segmented(
            p,
            "cal-date-field",
            &["按截止", "按开始"],
            usize::from(s.calendar_date_field.min(1)),
            |s: &mut State, index| s.set_calendar_date_field(index as u8),
        )
    });
    // 节假日手动更新（Tauri 日历头部动作同口径；tooltip 带上次成功与自动更新口径）。
    let holiday_auto = s
        .settings_data
        .as_ref()
        .map(|data| data.holiday_auto)
        .unwrap_or(true);
    let holiday_status = s
        .settings_data
        .as_ref()
        .map(|data| {
            logic::holiday_status_text(data.holiday_last_update_ms, data.holiday_failure_count)
        })
        .unwrap_or_else(|| "尚未成功更新过".to_string());
    let refresh = widgets::icon_button_small(
        s,
        p,
        "cal-holiday-refresh",
        &icons::REFRESH_CW,
        "更新节假日数据",
        false,
        |s: &mut State| s.refresh_holidays(),
    )
    .help(format!(
        "更新节假日数据 · {holiday_status} · {}",
        if holiday_auto {
            "每月自动更新"
        } else {
            "已关闭每月自动更新"
        }
    ));
    let prev = widgets::icon_button_small(
        s,
        p,
        "cal-prev",
        &icons::CHEVRON_LEFT,
        "上一段",
        false,
        |s: &mut State| match s.calendar_mode {
            CalendarMode::Month => s.calendar_month -= 1,
            CalendarMode::Week | CalendarMode::Timeline => s.calendar_week_offset -= 1,
            CalendarMode::Agenda => s.calendar_month -= 1,
            CalendarMode::Year => s.calendar_year -= 1,
        },
    );
    let today = el()
        .key("cal-today")
        .role("button")
        .label("今天")
        .help("回到今天")
        .focusable(true)
        .h(CONTROL_MEDIUM)
        .px(SPACE_MD)
        .center()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(|s: &mut State| {
            s.calendar_month = 0;
            s.calendar_week_offset = 0;
            s.calendar_year = 0;
            s.timeline_scroll = 7.0 * 48.0;
            s.calendar_selected_day = Some(logic::day_start(logic::now_ms()));
        })
        .child(
            text("今天")
                .font(theme::style(theme::TEXT_XS))
                .color(p.muted),
        );
    let next = widgets::icon_button_small(
        s,
        p,
        "cal-next",
        &icons::CHEVRON_RIGHT,
        "下一段",
        false,
        |s: &mut State| match s.calendar_mode {
            CalendarMode::Month => s.calendar_month += 1,
            CalendarMode::Week | CalendarMode::Timeline => s.calendar_week_offset += 1,
            CalendarMode::Agenda => s.calendar_month += 1,
            CalendarMode::Year => s.calendar_year += 1,
        },
    );
    // 窄内容区（900 窗 + 详情展开）折成两行：标题/导航一行、视图档/日期口径一行，
    // 避免单行固定控件挤出卡片右缘。
    if calendar_content_width(s) < 620.0 {
        let title_row = row()
            .key("calendar-header-main")
            .w_full()
            .h(36.0)
            .px(SPACE_LG)
            .gap(SPACE_SM)
            .center_y()
            .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
            .child(label_el)
            .child(refresh)
            .child(prev)
            .child(today)
            .child(next);
        let controls = row()
            .key("calendar-header-controls")
            .w_full()
            .h(34.0)
            .px(SPACE_LG)
            .gap(SPACE_MD)
            .center_y()
            .child(modes);
        let mut header = col()
            .key("calendar-header")
            .w_full()
            .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
            .on_wheel(|s: &mut State, event: rune::WheelEvent, _| s.calendar_wheel_step(event.dy))
            .child(title_row)
            .child(controls);
        if let Some(field) = date_field {
            header = header.child(
                row()
                    .key("calendar-header-field")
                    .w_full()
                    .h(34.0)
                    .px(SPACE_LG)
                    .gap(SPACE_MD)
                    .center_y()
                    .child(field),
            );
        }
        return header;
    }
    let mut bar = row()
        .key("calendar-header")
        .w_full()
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .on_wheel(|s: &mut State, event: rune::WheelEvent, _| s.calendar_wheel_step(event.dy))
        .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
        .child(label_el)
        .child(modes);
    if let Some(field) = date_field {
        bar = bar.child(field);
    }
    bar.child(refresh).child(prev).child(today).child(next)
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
        CalendarMode::Timeline => {
            let anchor = week_start(today, s.calendar_week_start)
                + Duration::weeks(s.calendar_week_offset as i64);
            let end = anchor + Duration::days(s.calendar_span.max(1) - 1);
            format!(
                "时间轴 · {} 月 {} 日 – {} 月 {} 日",
                anchor.month(),
                anchor.day(),
                end.month(),
                end.day()
            )
        }
        CalendarMode::Year => {
            let year = today.year() + s.calendar_year;
            // 年视图标题带农历年名（春节红杠/初一蓝杠的语义锚点，对齐 Tauri year-overview）。
            if s.calendar_lunar {
                format!("{} 年 · {}", year, crate::lunar::lunar_year_label(year))
            } else {
                format!("{year} 年")
            }
        }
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
    let scale = theme::font_scale();
    let cell_height = month_cell_height(scale);
    let max_chips = month_chip_capacity(cell_height, scale);
    let mut grid = col().key("cal-grid").w_full().gap(2.0);
    for week in 0..6 {
        let mut week_row = row().key(format!("cal-week-{week}")).w_full().gap(2.0);
        if s.calendar_show_weeks {
            let week_no = (grid_start + Duration::days(week * 7)).iso_week().week();
            week_row = week_row.child(
                text(format!("W{week_no:02}"))
                    .font(theme::style(theme::TEXT_MICRO))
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
                cell_height,
                max_chips,
            ));
        }
        grid = grid.child(week_row);
    }
    let mut body = row()
        .key("cal-month-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            col()
                .key("cal-scroll")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .padding(SPACE_LG)
                .child(weekday_row)
                .child(grid)
                .scroll_with_bar(p),
        );
    if calendar_side_panel_visible(s) {
        body = body.child(range_panel(
            s,
            p,
            local_day_ms(first),
            local_day_ms(add_months(first, 1)),
            format!("{}年{}月的任务", first.year(), month),
            "本月",
        ));
    }
    body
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
        let mut chips = col().key("cal-week-chips").w_full().min_w(0.0).gap(3.0);
        for idx in tasks.iter().take(20) {
            let task = &s.task_refs[*idx];
            let id = task.id;
            chips = chips.child(
                text(format!("· {}", task.title))
                    .key(format!("cal-chip-{id}"))
                    .font(theme::style(theme::TEXT_MICRO))
                    .color(if task.done { p.faint } else { p.ink })
                    .truncate()
                    .on_press(move |s: &mut State| s.open_detail(id))
                    // 周视图跨列拖拽改期：按真实列宽吸附到目标日。
                    .on_drag(
                        move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                            if drag.phase != rune::Phase::Up || drag.cancelled() {
                                return;
                            }
                            let column_w = s.calendar_week_w.max(1.0);
                            let days = (drag.dx / column_w).round() as i64;
                            if days != 0 {
                                s.reschedule_task_in_field(id, days);
                            }
                        },
                    ),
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
                .on_layout_tx(|s: &mut State, rect: [f32; 4], _: &mut rune::Tx| {
                    s.calendar_week_w = rect[2];
                })
                // 右键空白处以该日期新建（与月格/详情口径一致）。
                .on_secondary_press(move |s: &mut State, _press, tx: &mut rune::Tx| {
                    s.open_create_on_date(local_day_ms(date), tx);
                })
                .child(
                    row()
                        .w_full()
                        .gap(SPACE_XS)
                        .justify_between()
                        .center_y()
                        .child(
                            col().grow(1.0).min_w(0.0).gap(0.0).child(
                                text(format!("{} {}", weekday, date.day()))
                                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                    .color(if date == today { p.accent } else { p.ink })
                                    .truncate(),
                            ),
                        )
                        .child(
                            text(if tasks.is_empty() {
                                String::new()
                            } else {
                                tasks.len().to_string()
                            })
                            .font(theme::style(theme::TEXT_MICRO))
                            .color(p.faint),
                        ),
                )
                .child(
                    // 周列同一份休/班徽标（月格已用；名称跟在徽标后弱显）。
                    if let Some((rest, name)) =
                        holidays.and_then(|m| m.get(&date.format("%Y-%m-%d").to_string()))
                    {
                        row()
                            .key("cal-week-holiday")
                            .w_full()
                            .gap(SPACE_XS)
                            .center_y()
                            .child(
                                row()
                                    .px(3.0)
                                    .radius(2.0)
                                    .fill(Color {
                                        a: 0.14,
                                        ..(if *rest { p.ok } else { p.warn })
                                    })
                                    .child(
                                        text(if *rest { "休" } else { "班" })
                                            .font(theme::style(theme::TEXT_MICRO))
                                            .color(if *rest { p.ok } else { p.warn }),
                                    ),
                            )
                            .child(
                                text(name.clone())
                                    .font(theme::style(theme::TEXT_MICRO))
                                    .color(p.muted)
                                    .grow(1.0)
                                    .truncate(),
                            )
                    } else {
                        el()
                    },
                )
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(rune::ScrollSpec::default())
                        .child(chips)
                        .scroll_with_bar(p),
                ),
        );
    }
    let mut body = row()
        .key("cal-week-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            col()
                .key("cal-week-scroll")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .padding(SPACE_LG)
                .child(cols)
                .scroll_with_bar(p),
        );
    if calendar_side_panel_visible(s) {
        body = body.child(range_panel(
            s,
            p,
            local_day_ms(start),
            local_day_ms(start + Duration::days(7)),
            format!(
                "{} 月 {} 日 – {} 月 {} 日",
                start.month(),
                start.day(),
                (start + Duration::days(6)).month(),
                (start + Duration::days(6)).day()
            ),
            "本周",
        ));
    }
    body
}

/// 日历右栏（月/周共用）：按可见范围聚合任务（日头 + 任务行），点日头定位选中日；
/// 虚拟行拍平自月/周左格同一份 `by_day` 数据，列表只建可见行。
fn range_version(s: &State, from_ms: i64, to_ms: i64) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    s.rows_gen.hash(&mut hasher);
    from_ms.hash(&mut hasher);
    to_ms.hash(&mut hasher);
    s.calendar_date_field.hash(&mut hasher);
    hasher.finish()
}

/// 按行表代际/范围/日期口径缓存拍平右栏（行索引落 `task_refs`）。
fn ensure_range(s: &State, from_ms: i64, to_ms: i64) {
    let version = range_version(s, from_ms, to_ms);
    {
        let cache = s.calendar_range_cache.borrow();
        if cache.0 == version && cache.1 == from_ms && cache.2 == to_ms {
            return;
        }
    }
    let mut ordered: Vec<(i64, usize)> = s
        .visible_task_indices()
        .iter()
        .copied()
        .filter_map(|idx| {
            let task = &s.task_refs[idx];
            let raw = if s.calendar_date_field == 0 {
                task.due
            } else {
                task.start
            };
            let at = raw?;
            if at < from_ms || at >= to_ms {
                return None;
            }
            Some((logic::day_start(at), idx))
        })
        .collect();
    ordered.sort_by_key(|(day, _)| *day);
    let mut entries = Vec::with_capacity(ordered.len() + 31);
    let mut current_day: Option<i64> = None;
    for (day, idx) in ordered {
        if current_day != Some(day) {
            entries.push(AgendaEntry::Day(day));
            current_day = Some(day);
        }
        entries.push(AgendaEntry::Task(idx));
    }
    // 日头条数与任务总数在建缓存时一次算好：渲染每帧只读，不再线性扫描。
    let mut counts = vec![0usize; entries.len()];
    let mut total_tasks = 0usize;
    let mut current_count = 0usize;
    for (index, entry) in entries.iter().enumerate().rev() {
        match entry {
            AgendaEntry::Task(_) => {
                current_count += 1;
                total_tasks += 1;
            }
            AgendaEntry::Day(_) => {
                counts[index] = current_count;
                current_count = 0;
            }
        }
    }
    *s.calendar_range_cache.borrow_mut() = (version, from_ms, to_ms, entries, counts, total_tasks);
}

fn range_key(s: &State, i: usize) -> std::borrow::Cow<'_, str> {
    match s.calendar_range_cache.borrow().3.get(i).copied() {
        Some(AgendaEntry::Day(day)) => format!("cal-range-day-{day}").into(),
        Some(AgendaEntry::Task(idx)) => s
            .task_refs
            .get(idx)
            .map(|task| format!("cal-range-task-{}", task.id))
            .unwrap_or_else(|| "cal-range-row".to_string())
            .into(),
        None => "cal-range-row".into(),
    }
}

fn range_row(s: &State, p: &Palette, i: usize, today_ms: i64, selected_ms: i64) -> El {
    match s.calendar_range_cache.borrow().3.get(i).copied() {
        Some(AgendaEntry::Day(day)) => {
            let count = s
                .calendar_range_cache
                .borrow()
                .4
                .get(i)
                .copied()
                .unwrap_or(0);
            let date = Local
                .timestamp_millis_opt(day)
                .single()
                .map(|dt| dt.date_naive())
                .unwrap_or_else(|| Local::now().date_naive());
            let selected = day == selected_ms;
            let weekday = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
                [date.weekday().num_days_from_monday() as usize];
            row()
                .key(format!("cal-range-day-{day}"))
                .role("button")
                .label(format!("{} 月 {} 日", date.month(), date.day()))
                .help("选中该日")
                .focusable(true)
                .w_full()
                .h(CALENDAR_TASK_ROW_HEIGHT)
                .px(SPACE_SM)
                .gap(SPACE_SM)
                .center_y()
                .radius(RADIUS)
                .fill(if selected {
                    widgets::selection_fill(p)
                } else {
                    p.card_soft()
                })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.select_calendar_day(day))
                .child(
                    text(format!("{} 月 {} 日", date.month(), date.day()))
                        .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                        .color(if selected { p.accent } else { p.ink }),
                )
                .child(
                    text(weekday)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(if day == today_ms {
                    widgets::soft_chip(p, "今天", p.accent)
                } else {
                    el()
                })
                .child(el().grow(1.0))
                .child(widgets::count_pill(p, count))
        }
        Some(AgendaEntry::Task(idx)) => {
            let task = &s.task_refs[idx];
            let id = task.id;
            let selected = s.multi.contains(&id) || s.selected == Some(id);
            row()
                .key(format!("cal-range-task-{id}"))
                .w_full()
                .h(CALENDAR_TASK_ROW_HEIGHT)
                .px(SPACE_SM)
                .gap(SPACE_MD)
                .center_y()
                .radius(RADIUS)
                .fill(if selected {
                    widgets::selection_fill(p)
                } else {
                    NONE
                })
                .hover(widgets::row_hover_fill(p))
                .press(p.press)
                .on_press(move |s: &mut State| s.open_detail(id))
                .on_secondary_press(move |s: &mut State, press, tx: &mut rune::Tx| {
                    s.open_task_menu(id, press, tx);
                })
                .child(widgets::checkbox(
                    p,
                    format!("range-check-{id}"),
                    task.done,
                    format!("完成 {}", &*task.title),
                    None,
                    move |s: &mut State| s.toggle_complete(id),
                ))
                .child(
                    text(&*task.title)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(if task.done { p.faint } else { p.ink })
                        .grow(1.0)
                        .truncate()
                        .help((*task.title).to_string()),
                )
                .child(widgets::soft_chip(
                    p,
                    logic::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize],
                    p.priority(task.priority),
                ))
        }
        None => el(),
    }
}

/// 月/周右栏：按可见范围聚合任务（虚拟行），点日头定位选中日、底部新建任务。
fn range_panel(
    s: &State,
    p: &Palette,
    from_ms: i64,
    to_ms: i64,
    title: String,
    period_empty: &'static str,
) -> El {
    let p = *p;
    let today_ms = logic::day_start(logic::now_ms());
    let selected = s.calendar_selected_day.unwrap_or(today_ms);
    ensure_range(s, from_ms, to_ms);
    let (version, count, task_count) = {
        let cache = s.calendar_range_cache.borrow();
        (cache.0, cache.3.len(), cache.5)
    };
    let mut scroll = col()
        .key("cal-range-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .padding(SPACE_MD);
    if task_count == 0 {
        scroll = scroll.child(
            col()
                .key("cal-range-empty")
                .w_full()
                .grow(1.0)
                .center()
                .child(widgets::empty_state(
                    &p,
                    &icons::CALENDAR_DAYS,
                    format!("{period_empty}没有任务"),
                    "切换日期，或右键日历日期快速新增",
                )),
        );
    } else {
        let rows = col()
            .key("cal-range-rows")
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                count,
                CALENDAR_TASK_ROW_HEIGHT,
                range_key,
                move |s: &State, i| range_row(s, &p, i, today_ms, selected),
            )
            .virtual_overscan(0.75, 0.35)
            .virtual_rows_version(version);
        scroll = scroll.child(rows);
    }
    col()
        .key("cal-range-panel")
        .w(260.0)
        .h_full()
        .min_h(0.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            row()
                .key("cal-range-panel-header")
                .w_full()
                .h(40.0)
                .px(SPACE_LG)
                .gap(SPACE_SM)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(
                    text(title)
                        .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                        .color(p.ink)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(widgets::count_pill(&p, task_count)),
        )
        .child(scroll)
        .child(
            row()
                .w_full()
                .padding(SPACE_MD)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
                .child(
                    el().key("cal-range-create")
                        .role("button")
                        .focusable(true)
                        .label("新建任务")
                        .h(28.0)
                        .grow(1.0)
                        .center()
                        .radius(RADIUS)
                        .border(1.0, p.stroke)
                        .fill(p.control)
                        .hover(p.control_hover)
                        .press(p.press)
                        .on_press(move |s: &mut State| s.open_create_on_day(selected))
                        .child(
                            text("新建任务")
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.muted),
                        ),
                ),
        )
}

// ── 时间轴 ──────────────────────────────────────────────────────────────────

/// 时间轴：N 天 × 24 小时网格（默认一周）；带时刻的 start/due 渲染为绝对定位块。
/// 块体点击打开详情；拖块体改时段（跨列改日、15 分钟吸附），拖底边改时长；
/// 落库口径由 `logic::timeslot_patch` 决定（截止倒推块只写 due，不种 start）。
fn timeline_view(s: &State, p: &Palette) -> El {
    const HOUR_PX: f32 = 48.0;
    const TIME_GUTTER: f32 = 44.0;
    let today = Local::now().date_naive();
    let anchor =
        week_start(today, s.calendar_week_start) + Duration::weeks(s.calendar_week_offset as i64);
    let days = s.calendar_span.clamp(1, 14);
    // 列宽按可用内容宽自适应；列宽不足时由下方横向滚动承接（不再裁剪右侧日期）。
    let available_w = calendar_content_width(s);
    let col_w = ((available_w - TIME_GUTTER) / days as f32).max(40.0);
    let content_w = TIME_GUTTER + days as f32 * col_w;
    let anchor_ms = local_day_ms(anchor);
    let range_end = anchor_ms + days * 86_400_000;

    // 跨度档：日 / 三日 / 周 / 两周。
    let mut span_bar = row().key("cal-timeline-spans").gap(SPACE_XS).center_y();
    for (span, label) in [(1i64, "日"), (3, "三日"), (7, "周"), (14, "两周")] {
        let active = days == span;
        span_bar = span_bar.child(
            el().key(format!("cal-span-{span}"))
                .role("button")
                .label(label)
                .focusable(true)
                .checked(active)
                .h(22.0)
                .px(SPACE_SM)
                .center()
                .radius(RADIUS)
                .border(1.0, if active { p.accent } else { p.stroke })
                .fill(if active { p.accent } else { p.card() })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_calendar_span(span))
                .child(
                    text(label)
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(if active { p.on_accent } else { p.muted }),
                ),
        );
    }
    let span_row = row()
        .key("cal-timeline-toolbar")
        .w_full()
        .h(34.0)
        .px(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(
            text("跨度")
                .font(theme::style(theme::TEXT_MICRO))
                .color(p.faint),
        )
        .child(span_bar)
        .child(el().grow(1.0).min_w(0.0))
        .child(
            el().min_w(0.0).shrink().child(
                text("点击块打开详情 · 拖拽块体改期 · 拖底边改时长")
                    .font(theme::style(theme::TEXT_MICRO))
                    .color(p.faint)
                    .truncate()
                    .help("点击块打开详情 · 拖拽块体改期 · 拖底边改时长"),
            ),
        );

    // 任务块：显式 start 优先；否则带时刻的 due；无时长默认 30 分钟。
    // 走 State 缓存（rows_gen + 时间窗失效），静态态直接按本地日取桶；
    // 拖拽预览会影响跨日归属，只有拖拽期才回退全量 flat 扫描。
    let drag_task_id = s.timeline_drag.as_ref().map(|drag| drag.task_id);

    let mut time_col = col()
        .key("cal-timeline-time")
        .w(TIME_GUTTER)
        .h(24.0 * HOUR_PX);
    for hour in 0..24 {
        time_col = time_col.child(
            text(format!("{hour:02}:00"))
                .font(theme::style(theme::TEXT_MICRO))
                .color(p.faint)
                .absolute(0.0, hour as f32 * HOUR_PX - 7.0),
        );
    }
    let weekdays = weekday_names(s.calendar_week_start);
    // 日期表头固定在滚动视口上方（原先在各列内容内随 24h 网格滚走，滚到 07:00 起
    // 就看不到每列是哪一天；现在与列同宽对齐，纵向滚动时保持可读）。
    let mut head = row()
        .key("cal-timeline-header")
        .w(content_w)
        .h(24.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(el().w(TIME_GUTTER).h_full());
    for index in 0..days {
        let date = anchor + Duration::days(index);
        let weekday = weekdays[(index as usize) % 7];
        head = head.child(
            row()
                .key(format!("cal-timeline-head-{}", date.num_days_from_ce()))
                .w(col_w)
                .h_full()
                .center()
                .border_sides([0.0, 0.0, 0.0, 1.0], p.stroke)
                .child(
                    text(format!("{} {}", weekday, date.day()))
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(if date == today { p.accent } else { p.muted }),
                ),
        );
    }
    let mut grid = row()
        .key("cal-timeline-grid")
        .w(content_w)
        .h(24.0 * HOUR_PX)
        .child(time_col);
    for index in 0..days {
        let date = anchor + Duration::days(index);
        let day_start = local_day_ms(date);
        let day_end = day_start + 86_400_000;
        let mut column = col()
            .key(format!("cal-timeline-day-{}", date.num_days_from_ce()))
            .w(col_w)
            .h(24.0 * HOUR_PX)
            .border_sides([0.0, 0.0, 0.0, 1.0], p.stroke);
        for hour in 0..24 {
            column = column.child(
                el().absolute(0.0, hour as f32 * HOUR_PX)
                    .w_full()
                    .h(1.0)
                    .fill(p.stroke),
            );
        }
        // 静态态：按本地日缓存桶直接取（已按起点排序），不再 D×B 全扫/重排；
        // 拖拽预览会影响跨日归属，仅拖拽期回退全量 flat 过滤 + 排序。
        let day_blocks: Vec<(i64, i64, usize)> = if drag_task_id.is_some() {
            let blocks = s.timeline_blocks(anchor_ms, range_end);
            let mut rows: Vec<(i64, i64, usize)> = blocks
                .iter()
                .filter_map(|&(orig_start, orig_duration, task_index)| {
                    let id = s.task_refs[task_index].id;
                    let (start_ms, duration) = if drag_task_id == Some(id) {
                        s.timeline_preview(id)
                            .unwrap_or((orig_start, orig_duration))
                    } else {
                        (orig_start, orig_duration)
                    };
                    (start_ms >= day_start && start_ms < day_end)
                        .then_some((start_ms, duration, task_index))
                })
                .collect();
            rows.sort_by_key(|(start_ms, _, _)| *start_ms);
            rows
        } else {
            s.timeline_day_blocks(anchor_ms, range_end, day_start)
        };
        // 重叠块按起点贪心分配泳道，同泳道并行不互相覆盖；最多 6 条泳道（极端同刻
        // 重叠时超出部分汇入末道，避免列宽被无限切碎）。
        const MAX_LANES: usize = 6;
        let mut lane_ends: Vec<i64> = Vec::new();
        let mut lanes: Vec<usize> = Vec::with_capacity(day_blocks.len());
        for &(start_ms, duration, _) in &day_blocks {
            let end_ms = start_ms.saturating_add(duration.saturating_mul(60_000));
            let lane = lane_ends
                .iter()
                .position(|lane_end| *lane_end <= start_ms)
                .unwrap_or_else(|| {
                    if lane_ends.len() < MAX_LANES {
                        lane_ends.push(0);
                        lane_ends.len() - 1
                    } else {
                        MAX_LANES - 1
                    }
                });
            lane_ends[lane] = end_ms;
            lanes.push(lane);
        }
        let lane_count = lane_ends.len().clamp(1, MAX_LANES);
        let lane_w = (col_w - 8.0).max(24.0) / lane_count as f32;
        let show_title = lane_w >= 44.0;
        for ((start_ms, duration, task_index), lane) in day_blocks.iter().zip(lanes.iter()) {
            let task = &s.task_refs[*task_index];
            let id = task.id;
            let title = task.title.to_string();
            let dt = Local
                .timestamp_millis_opt(*start_ms)
                .single()
                .unwrap_or_else(Local::now);
            let minute = dt.hour() as f32 * 60.0 + dt.minute() as f32;
            let top = minute / 60.0 * HOUR_PX;
            let height = (*duration as f32 / 60.0 * HOUR_PX).max(17.0);
            let task_id = id;
            let dragging = s
                .timeline_drag
                .as_ref()
                .is_some_and(|d| d.task_id == task_id);
            column = column.child(
                el().key(format!("cal-timeline-block-{task_id}"))
                    .role("button")
                    .focusable(true)
                    .label(title.clone())
                    .absolute(3.0 + *lane as f32 * lane_w, top)
                    .w((lane_w - 2.0).max(12.0))
                    .h(height)
                    .px(if show_title { SPACE_XS } else { 0.0 })
                    .py(1.0)
                    .radius(RADIUS_INNER)
                    .fill(widgets::selection_fill(p))
                    .border_sides([0.0, 0.0, 0.0, 2.0], p.accent)
                    .hover(p.accent_on_control())
                    .on_press(move |s: &mut State| s.open_detail(task_id))
                    .on_drag(
                        move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| match drag
                            .phase
                        {
                            rune::Phase::Down => s.begin_timeline_drag(task_id, false),
                            rune::Phase::Up => s.commit_timeline_drag(),
                            _ => s.update_timeline_drag(
                                drag.dx, drag.dy, anchor_ms, days, HOUR_PX, col_w,
                            ),
                        },
                    )
                    .child(if show_title {
                        text(title.clone())
                            .font(theme::style(theme::TEXT_MICRO))
                            .color(p.ink)
                            .truncate()
                    } else {
                        el()
                    })
                    // 底边 5px 热区：拖拽改时长（只在块足够高时露出）。
                    .child(
                        el().key(format!("cal-timeline-resize-{task_id}"))
                            .absolute(0.0, height - 5.0)
                            .w_full()
                            .h(5.0)
                            .fill(if dragging { p.accent_soft() } else { NONE })
                            .on_drag(
                                move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                                    match drag.phase {
                                        rune::Phase::Down => s.begin_timeline_drag(task_id, true),
                                        rune::Phase::Up => s.commit_timeline_drag(),
                                        _ => s.update_timeline_drag(
                                            drag.dx, drag.dy, anchor_ms, days, HOUR_PX, col_w,
                                        ),
                                    }
                                },
                            ),
                    ),
            );
        }
        grid = grid.child(column);
    }
    // 当前时间线：今天列内按当前时刻画 2px 强调线。
    if let Some(now_index) = (0..days).position(|offset| anchor + Duration::days(offset) == today) {
        let now = Local::now();
        let minute = now.hour() as f32 * 60.0 + now.minute() as f32 + now.second() as f32 / 60.0;
        grid = grid.child(
            el().key("cal-timeline-now")
                .absolute(
                    TIME_GUTTER + now_index as f32 * col_w,
                    minute / 60.0 * HOUR_PX,
                )
                .w(col_w)
                .h(2.0)
                .fill(p.danger)
                .a11y_hidden(),
        );
    }
    // 自绘滚动：24h 网格改为「自适应视口 + 负偏移内容 + clip」，wheel 直接写偏移。
    // 视口高由布局实测（on_layout_tx 回填），不再用固定扣高魔法数导致 900×600 底部裁切。
    let content_h = 24.0 * HOUR_PX;
    let fallback_h = (s.viewport_h - 250.0).max(160.0);
    let measured_h = s.timeline_viewport_h.get();
    let viewport_h = if measured_h > 1.0 {
        measured_h
    } else {
        fallback_h
    };
    let max_scroll = (content_h - viewport_h).max(0.0);
    let offset = s.timeline_scroll.clamp(0.0, max_scroll);
    let mut viewport = col()
        .key("cal-timeline-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .on_layout_tx(|s: &mut State, rect: [f32; 4], tx: &mut rune::Tx| {
            let height = rect[3].max(1.0);
            if (s.timeline_viewport_h.get() - height).abs() > 0.5 {
                s.timeline_viewport_h.set(height);
                tx.request_poll();
            }
        })
        .on_wheel(move |s: &mut State, event: rune::WheelEvent, _| {
            let height = s.timeline_viewport_h.get();
            let viewport_h = if height > 1.0 { height } else { fallback_h };
            let max_scroll = (content_h - viewport_h).max(0.0);
            s.timeline_scroll = (s.timeline_scroll - event.dy).clamp(0.0, max_scroll);
            true
        })
        .child(
            col()
                .key("cal-timeline-content")
                .absolute(0.0, -offset)
                .w_full()
                .h(content_h)
                .child(grid),
        );
    if max_scroll > 0.0 {
        let thumb_h = (viewport_h * viewport_h / content_h).max(24.0);
        let thumb_y = offset / max_scroll * (viewport_h - thumb_h);
        viewport = viewport.child(
            // 拇指贴视口右缘内缩 2（原先绝对定位 left=-6 落在裁剪区外，既不可见又报溢出）。
            el().pin(None, Some(thumb_y), Some(2.0), None)
                .size(4.0, thumb_h)
                .radius(2.0)
                .fill(p.scroll_thumb),
        );
    }
    if s.timeline_blocks(anchor_ms, range_end).is_empty() {
        viewport = viewport.child(
            el().key("cal-timeline-empty")
                .absolute(0.0, 12.0)
                .w_full()
                .px(SPACE_LG)
                .center()
                .a11y_hidden()
                .child(
                    text("本时段没有可排程的任务（带开始/截止时刻的任务显示在这里）")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .truncate(),
                ),
        );
    }
    let timeline_content = col()
        .key("cal-timeline-content-col")
        .w(content_w)
        .grow(1.0)
        .min_h(0.0)
        .child(head)
        .child(viewport);
    let scroll_area = el()
        .key("cal-timeline-hscroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll_x()
        .child(timeline_content);
    col()
        .key("cal-timeline-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(span_row)
        .child(scroll_area)
}

// ── 议程 ────────────────────────────────────────────────────────────────────

fn agenda_view(s: &State, p: &Palette) -> El {
    let p = *p;
    let today = Local::now().date_naive();
    ensure_agenda(s);
    let count = s.agenda_cache.borrow().2.len();
    let rows = col()
        .key("cal-agenda-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            count,
            CALENDAR_TASK_ROW_HEIGHT,
            agenda_key,
            move |s: &State, i| agenda_row(s, &p, i, today),
        )
        .virtual_overscan(0.75, 0.35)
        .virtual_rows_version(agenda_version(s));
    let mut scroll = col()
        .key("cal-agenda-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        // 注意：不能在 virtual_rows 外套 rune-kit `scroll_bar_styled`（wrap 会打断
        // 滚动祖先识别，虚拟列表退化为底部锚定）；与清单/表格同口径。
        .padding(SPACE_LG);
    if count == 0 {
        scroll = scroll.child(
            col().w_full().py(48.0).center().child(
                text("本月没有排期任务")
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.muted),
            ),
        );
    } else {
        scroll = scroll.child(rows);
    }
    scroll
}

fn agenda_version(s: &State) -> u64 {
    s.rows_gen
        .wrapping_add((s.calendar_month as i64 as u64) << 32)
        .wrapping_add((u64::from(s.calendar_date_field)) << 48)
}

/// 按行表代际/月份/日期口径缓存拍平议程（行索引仍落在 `task_refs`）。
fn ensure_agenda(s: &State) {
    let version = agenda_version(s);
    if s.agenda_cache.borrow().0 == version && s.agenda_cache.borrow().1 == s.calendar_month {
        return;
    }
    let today = Local::now().date_naive();
    let first = add_months(month_first(today.year(), today.month()), s.calendar_month);
    let start = local_day_ms(first);
    let end = local_day_ms(add_months(first, 1));
    let date_of = |task: &crate::logic::TaskRef| {
        if s.calendar_date_field == 1 {
            task.start
        } else {
            task.due
        }
    };
    let mut ordered: Vec<usize> = s
        .visible_task_indices()
        .iter()
        .copied()
        .filter(|idx| date_of(&s.task_refs[*idx]).is_some_and(|day| day >= start && day < end))
        .collect();
    ordered.sort_by_key(|idx| date_of(&s.task_refs[*idx]).unwrap_or(0));
    let mut entries = Vec::with_capacity(ordered.len() + 31);
    let mut current_day: Option<i64> = None;
    for idx in ordered {
        let day = date_of(&s.task_refs[idx])
            .map(logic::day_start)
            .unwrap_or(0);
        if current_day != Some(day) {
            entries.push(AgendaEntry::Day(day));
            current_day = Some(day);
        }
        entries.push(AgendaEntry::Task(idx));
    }
    *s.agenda_cache.borrow_mut() = (version, s.calendar_month, entries);
}

fn agenda_key(s: &State, i: usize) -> std::borrow::Cow<'_, str> {
    match s.agenda_cache.borrow().2.get(i).copied() {
        Some(AgendaEntry::Day(day)) => format!("agenda-day-{day}").into(),
        Some(AgendaEntry::Task(idx)) => {
            let id = s.task_refs.get(idx).map(|task| task.id).unwrap_or(0);
            format!("agenda-task-{id}").into()
        }
        None => "agenda-row".into(),
    }
}

fn agenda_row(s: &State, p: &Palette, i: usize, today: NaiveDate) -> El {
    match s.agenda_cache.borrow().2.get(i).copied() {
        Some(AgendaEntry::Day(day)) => agenda_day_header(p, day, today),
        Some(AgendaEntry::Task(idx)) => agenda_task_row(s, p, idx),
        None => el(),
    }
}

fn agenda_day_header(p: &Palette, day: i64, today: NaiveDate) -> El {
    let date = Local
        .timestamp_millis_opt(day)
        .single()
        .map(|d| d.date_naive())
        .unwrap_or_else(|| Local::now().date_naive());
    row()
        .key(format!("agenda-day-{}", date.num_days_from_ce()))
        .w_full()
        .h(CALENDAR_TASK_ROW_HEIGHT)
        .px(SPACE_MD)
        .gap(SPACE_MD)
        .center_y()
        .radius(RADIUS)
        .fill(p.card_soft())
        .child(
            text(format!("{} 月 {} 日", date.month(), date.day()))
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(if date == today { p.accent } else { p.ink }),
        )
        .child(if date == today {
            widgets::soft_chip(p, "今天", p.accent)
        } else {
            el()
        })
        .child(el().grow(1.0))
}

fn agenda_task_row(s: &State, p: &Palette, idx: usize) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let selected = s.multi.contains(&id) || s.selected == Some(id);
    row()
        .key(format!("agenda-task-{id}"))
        .w_full()
        .h(CALENDAR_TASK_ROW_HEIGHT)
        .px(SPACE_SM)
        .gap(SPACE_MD)
        .center_y()
        .radius(RADIUS)
        .fill(if selected {
            widgets::selection_fill(p)
        } else {
            NONE
        })
        .hover(widgets::row_hover_fill(p))
        .press(p.press)
        .on_press(move |s: &mut State| s.open_detail(id))
        .on_secondary_press(move |s: &mut State, press, tx: &mut rune::Tx| {
            s.open_task_menu(id, press, tx);
        })
        .child(widgets::checkbox(
            p,
            format!("agenda-check-{id}"),
            task.done,
            format!("完成 {}", &*task.title),
            None,
            move |s: &mut State| s.toggle_complete(id),
        ))
        .child(
            text(&*task.title)
                .font(theme::style(theme::TEXT_SMALL))
                .color(if task.done { p.faint } else { p.ink })
                .grow(1.0)
                .truncate()
                .help((*task.title).to_string()),
        )
        .child(widgets::soft_chip(
            p,
            logic::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize],
            p.priority(task.priority),
        ))
}

fn year_view(s: &State, p: &Palette) -> El {
    let year = Local::now().year() + s.calendar_year;
    let by_day = tasks_by_day(s);
    let mut rows = col().key("cal-year").w_full().gap(SPACE_LG);
    // 窄内容区（900 窗 + 详情展开）从 3 列降为 2 列：每张迷你月获得足够格宽，
    // 不再把日号/农历标记挤出迷你格（宽窗仍保持 4×3 季视图）。
    let per_row = if calendar_content_width(s) < 720.0 {
        2usize
    } else {
        3
    };
    let row_count = 12 / per_row;
    for row_index in 0..row_count {
        let mut row_ = row()
            .key(format!("cal-year-row-{row_index}"))
            .w_full()
            .gap(SPACE_LG);
        for slot in 0..per_row {
            let month = (row_index * per_row + slot + 1) as u32;
            row_ = row_.child(mini_month(s, p, year, month, &by_day));
        }
        rows = rows.child(row_);
    }
    let grid = col()
        .key("cal-year-scroll")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .padding(SPACE_LG)
        .child(rows)
        .scroll_with_bar(p);
    // 右栏：当年任务（Tauri 年视图右半区同口径：按月分节 + 虚拟行）；
    // 窄内容区隐藏右栏，避免 3 个迷你月被压到不可读。
    let mut split = row()
        .key("cal-year-split")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(grid);
    if calendar_side_panel_visible(s) {
        let (entries, total) = year_entries(s, year, &by_day);
        split = split.child(year_panel(s, p, year, entries, total));
    }
    split
}

/// 年视图右栏条目：`Month` = 月份标题（含该月条数），`Task` = `task_refs` 下标。
enum YearEntry {
    Month(u32, usize),
    Task(usize),
}

/// 年视图右栏缓存条目：(快照代次, 日期口径, 年份, 条目, 任务总数)。
type YearEntriesCache = (u64, u8, i32, std::rc::Rc<Vec<YearEntry>>, usize);

thread_local! {
    /// 年视图右栏条目缓存（单条目；键 = 快照代次 + 日期口径 + 年份）。
    // bounded-by-lifecycle: 单条目，键变化即整体替换。
    static YEAR_ENTRIES: std::cell::RefCell<Option<YearEntriesCache>> =
        const { std::cell::RefCell::new(None) };
}

fn year_entries(
    s: &State,
    year: i32,
    by_day: &std::collections::HashMap<i64, Vec<usize>>,
) -> (std::rc::Rc<Vec<YearEntry>>, usize) {
    let field = s.calendar_date_field;
    YEAR_ENTRIES.with(|cache| {
        if let Some((cached_gen, cached_field, cached_year, entries, total)) =
            cache.borrow().as_ref()
            && *cached_gen == s.rows_gen
            && *cached_field == field
            && *cached_year == year
        {
            return (entries.clone(), *total);
        }
        let mut months: std::collections::BTreeMap<u32, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (day, list) in by_day {
            let Some(date) = Local
                .timestamp_millis_opt(*day)
                .single()
                .map(|dt| dt.date_naive())
            else {
                continue;
            };
            if date.year() != year {
                continue;
            }
            months
                .entry(date.month())
                .or_default()
                .extend(list.iter().copied());
        }
        let mut entries = Vec::new();
        let mut total = 0usize;
        for (month, list) in months {
            entries.push(YearEntry::Month(month, list.len()));
            total += list.len();
            for idx in list {
                entries.push(YearEntry::Task(idx));
            }
        }
        let entries = std::rc::Rc::new(entries);
        *cache.borrow_mut() = Some((s.rows_gen, field, year, entries.clone(), total));
        (entries, total)
    })
}

fn year_panel(
    s: &State,
    p: &Palette,
    year: i32,
    entries: std::rc::Rc<Vec<YearEntry>>,
    total: usize,
) -> El {
    let field_label = if s.calendar_date_field == 1 {
        "开始日期"
    } else {
        "截止日期"
    };
    let palette = *p;
    let panel = col()
        .key("cal-year-panel")
        .w(300.0)
        .h_full()
        .min_h(0.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
        .child(
            row()
                .w_full()
                .h(40.0)
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(
                    text(format!("{year}年的任务"))
                        .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                        .color(p.ink),
                )
                .child(el().grow(1.0))
                .child(widgets::count_pill(p, format!("{total} 条"))),
        );
    if entries.is_empty() {
        return panel.child(
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(SPACE_XS)
                .padding(SPACE_XL)
                .child(
                    text(format!("本年没有带{field_label}的任务"))
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.muted),
                )
                .child(
                    text("切换年份，或右键日历日期快速新增")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
    }
    let count = entries.len();
    let key_entries = entries.clone();
    let version = s.rows_gen ^ ((year as u64) << 32) ^ u64::from(s.calendar_date_field);
    panel.child(
        // 年视图右栏条目可能上千行：virtual_rows 必须挂在真实滚动视口内才有可视窗口
        // （否则 Rune 报 "virtual stack ... is not inside a scroll viewport" 且列表无法滚动）。
        col()
            .key("cal-year-panel-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(rune::ScrollSpec::default())
            .child(
                col()
                    .key("cal-year-panel-list")
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .gap(0.0)
                    .virtual_rows(
                        count,
                        CALENDAR_TASK_ROW_HEIGHT,
                        move |_s: &State, index| std::borrow::Cow::Owned(format!("yp-{index}")),
                        move |s: &State, index| match &key_entries[index] {
                            YearEntry::Month(month, total) => row()
                                .w_full()
                                .h(CALENDAR_TASK_ROW_HEIGHT)
                                .px(SPACE_MD)
                                .gap(SPACE_SM)
                                .center_y()
                                .child(
                                    text(format!("{month} 月"))
                                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                        .color(palette.muted)
                                        .grow(1.0),
                                )
                                .child(widgets::count_pill(&palette, format!("{total} 条"))),
                            YearEntry::Task(idx) => {
                                let Some(task) = s.task_refs.get(*idx) else {
                                    return el();
                                };
                                let id = task.id;
                                let day = if s.calendar_date_field == 1 {
                                    task.start
                                } else {
                                    task.due
                                };
                                let day_text = day
                                    .and_then(|ms| {
                                        Local
                                            .timestamp_millis_opt(ms)
                                            .single()
                                            .map(|dt| dt.date_naive().day())
                                    })
                                    .map(|day| format!("{day} 日"))
                                    .unwrap_or_else(|| "—".to_string());
                                row()
                                    .key(format!("yp-task-{id}"))
                                    .role("button")
                                    .label(format!("打开任务 {}", task.title))
                                    .help(format!("打开任务：{}", task.title))
                                    .focusable(true)
                                    .w_full()
                                    .h(CALENDAR_TASK_ROW_HEIGHT)
                                    .px(SPACE_MD)
                                    .gap(SPACE_SM)
                                    .center_y()
                                    .fill(if s.selected == Some(id) {
                                        widgets::selection_fill(&palette)
                                    } else {
                                        NONE
                                    })
                                    .hover(widgets::row_hover_fill(&palette))
                                    .press(palette.press)
                                    .on_press(move |s: &mut State| s.open_detail(id))
                                    .child(el().size(6.0, 6.0).radius(3.0).fill(if task.done {
                                        palette.faint
                                    } else {
                                        palette.priority(task.priority)
                                    }))
                                    .child(
                                        text(&*task.title)
                                            .font(theme::style(theme::TEXT_SMALL))
                                            .color(if task.done {
                                                palette.faint
                                            } else {
                                                palette.ink
                                            })
                                            .grow(1.0)
                                            .truncate()
                                            .help((*task.title).to_string()),
                                    )
                                    .child(
                                        text(day_text)
                                            .font(theme::style(theme::TEXT_MICRO))
                                            .color(palette.faint),
                                    )
                            }
                        },
                    )
                    .virtual_overscan(0.75, 0.35)
                    .virtual_rows_version(version),
            ),
    )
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
    // 年视图迷你月格仅 18pt 高、7 列等分：字号档 ≥ 特大 时按 0.9 系数收一档，
    // 避免分数 DPI（150%/175%）下两位日号比格宽多出 1px 被判横向逃逸。
    let mini_day_style = {
        let style = theme::style(theme::TEXT_MICRO);
        if theme::font_scale() > 1.25 {
            rune::TextStyle {
                size: style.size * 0.9,
                line_height: style.line_height * 0.9,
                ..style
            }
        } else {
            style
        }
    };
    let mut grid = col().w_full().gap(1.0);
    for week in 0..6 {
        let mut row_ = row().w_full().gap(1.0);
        for slot in 0..7 {
            let date = start + Duration::days(week * 7 + slot);
            let day_ms = local_day_ms(date);
            let tasks = by_day.get(&day_ms).map(|v| v.len()).unwrap_or(0);
            let in_month = date.month() == month;
            // 农历杠（春节红/初一蓝）：与 Tauri year-overview 同语义，仅非闰月
            // 初一显示；关农历时不出标记。
            let lunar_mark = if s.calendar_lunar && in_month {
                crate::lunar::solar_to_lunar(date)
                    .filter(|lunar| !lunar.is_leap_month && lunar.day == 1)
                    .map(|lunar| if lunar.month == 1 { p.danger } else { p.accent })
            } else {
                None
            };
            let mut cell =
                col()
                    .key(format!("mini-{}-{}", date.num_days_from_ce(), slot))
                    .role("button")
                    .focusable(true)
                    .label(format!("{} 月 {} 日", date.month(), date.day()))
                    .help(format!("跳到 {} 月 {} 日", date.month(), date.day()))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(18.0)
                    .items_center()
                    .justify_center()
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
                    .hover_fill(if date == today {
                        p.accent
                    } else if !in_month {
                        p.hover
                    } else {
                        p.hover_strong
                    })
                    .press(p.press)
                    .on_press(move |s: &mut State| s.jump_calendar_day(day_ms))
                    .child(text(date.day().to_string()).font(mini_day_style).color(
                        if date == today {
                            p.on_accent
                        } else if in_month {
                            p.muted
                        } else {
                            p.faint
                        },
                    ));
            if let Some(color) = lunar_mark {
                cell = cell.child(el().w(12.0).h(2.0).radius(1.0).fill(color));
            }
            row_ = row_.child(cell);
        }
        grid = grid.child(row_);
    }
    col()
        .key(format!("mini-month-{year}-{month}"))
        // 一行三张迷你月：按比例分宽（w_full 会各占满行宽、把后两月挤出可视区）。
        .grow(1.0)
        .min_w(0.0)
        .gap(SPACE_XS)
        .padding(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .hover(p.hover_strong)
        .child(
            row()
                .key(format!("mini-title-{year}-{month}"))
                .role("button")
                .focusable(true)
                .label(format!("{month} 月"))
                .help(format!("打开 {year} 年 {month} 月"))
                .w_full()
                .h(18.0)
                .px(SPACE_XS)
                .radius(RADIUS_INNER)
                .center_y()
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| {
                    s.calendar_month = offset;
                    s.calendar_mode = CalendarMode::Month;
                })
                .child(
                    text(format!("{month} 月"))
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(p.ink),
                )
                .child(el().grow(1.0)),
        )
        .child(grid)
}

// ── 共用 ────────────────────────────────────────────────────────────────────

/// 月历格高：随字号放大（最低保持 84），避免大字号下任务行与「+N 条」被裁切。
pub(crate) fn month_cell_height(scale: f32) -> f32 {
    84.0 * scale.max(1.0)
}

/// 月历格内最多展示的任务行数（为「+N 条」预留一行）：按格高 + 当前字号档
/// 计算，避免 Apple 字阶（12px 注 / 15px 正文）下第 3 行或「+N 条」被格底裁切；
/// 空间不足时允许返回 0（只显示「+N 条」入口）。
pub(crate) fn month_chip_capacity(cell_height: f32, scale: f32) -> usize {
    let line = theme::scaled(theme::TEXT_MICRO, scale, theme::WEIGHT_NORMAL).line_height;
    let header = theme::scaled(theme::TEXT_CAPTION, scale, theme::WEIGHT_NORMAL).line_height;
    let available = cell_height - 2.0 * SPACE_SM - header - 2.0;
    let row = line + 2.0;
    if row <= 0.0 || available <= 0.0 {
        return 0;
    }
    let fit = (available / row).floor() as usize;
    fit.saturating_sub(1)
}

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
    let day_ms = local_day_ms(date);
    let mut chips = col().key("cal-chips").w_full().min_w(0.0).gap(2.0);
    for idx in tasks.iter().take(max_chips) {
        let task = &s.task_refs[*idx];
        let id = task.id;
        chips = chips.child(
            text(format!("· {}", task.title))
                .key(format!("cal-chip-{id}"))
                .role("button")
                .label(format!("打开任务 {}", task.title))
                .help(format!("打开任务：{}", task.title))
                .focusable(true)
                .font(theme::style(theme::TEXT_MICRO))
                .color(if task.done { p.faint } else { p.ink })
                .truncate()
                .hover(p.hover)
                .press(p.press)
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
                        s.reschedule_task_in_field(id, days);
                    },
                ),
        );
    }
    if tasks.len() > max_chips {
        let hidden = tasks.len() - max_chips;
        let label = format!(
            "展开 {} 月 {} 日的全部 {} 条任务",
            date.month(),
            date.day(),
            tasks.len()
        );
        chips = chips.child(
            el().key(format!("cal-more-{}", date.num_days_from_ce()))
                .role("button")
                .focusable(true)
                .label(label.clone())
                .help(label)
                .min_h(18.0 * theme::font_scale().max(1.0))
                .px(SPACE_XS)
                .radius(RADIUS_INNER)
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.calendar_day_popup = Some(day_ms))
                .child(
                    text(format!("+{hidden} 条"))
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(p.faint),
                ),
        );
    }
    let (rest, holiday_name) = match holiday {
        Some((is_holiday, name)) => (*is_holiday, name.as_str()),
        None => (false, ""),
    };
    let today_ms = logic::day_start(logic::now_ms());
    let selected = s.calendar_selected_day.unwrap_or(today_ms) == day_ms;
    let today_badge = 18.0 * theme::font_scale().max(1.0);
    // 窄内容区（900 宽 + 详情并排 / 大字号）日格仅 ~26pt：任务计数让位给日期徽标，
    // 否则「日期 + 计数」同行横向溢出（任务条数在格内 chips 已可见）。
    let show_day_count = calendar_content_width(s) >= 480.0;
    col()
        .key(format!("cal-day-{}", date.num_days_from_ce()))
        .role("button")
        .label(format!("{} 月 {} 日", date.month(), date.day()))
        .help("选中该日期；右键按此日期新建任务")
        .focusable(true)
        .grow(1.0)
        // 长任务标题是 flex 子项的固有最小宽：不放开 min-width 会把整周格子撑宽溢出网格。
        .min_w(0.0)
        .h(height)
        .padding(SPACE_SM)
        .gap(2.0)
        .radius(RADIUS)
        .border(
            1.0,
            if is_today {
                p.accent
            } else if selected {
                Color {
                    a: 0.65,
                    ..p.accent
                }
            } else {
                p.stroke
            },
        )
        .fill(if is_today {
            p.accent_soft()
        } else if selected {
            p.on_card(p.hover)
        } else {
            NONE
        })
        // Argus hover 反馈（非选中格轻微加深；今天/选中保持自身底色）。
        .hover(if is_today || selected { NONE } else { p.hover })
        .press(p.press)
        .on_press(move |s: &mut State| s.select_calendar_day(day_ms))
        // 右键空白格以该日期新建（Tauri `onDayContextMenu` → `openCreateFormOnDate`）。
        .on_secondary_press(move |s: &mut State, _press, tx: &mut rune::Tx| {
            s.open_create_on_date(day_ms, tx);
        })
        .on_layout_tx(|s: &mut State, rect: [f32; 4], _: &mut rune::Tx| {
            s.calendar_cell_w = rect[2];
            s.calendar_cell_h = rect[3];
        })
        .child(
            row()
                .w_full()
                .gap(SPACE_XS)
                .justify_between()
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(SPACE_XS)
                        .center_y()
                        .child(
                            el().size(today_badge, today_badge)
                                .radius(today_badge / 2.0)
                                .center()
                                .fill(if is_today { p.accent } else { NONE })
                                .child(
                                    text(date.day().to_string())
                                        .font(if is_today {
                                            theme::style(theme::TEXT_CAPTION_MEDIUM)
                                        } else {
                                            theme::style(theme::TEXT_CAPTION)
                                        })
                                        .color(if is_today {
                                            p.on_accent
                                        } else if in_month {
                                            p.ink
                                        } else {
                                            p.faint
                                        }),
                                ),
                        )
                        .child(if s.calendar_lunar && calendar_content_width(s) >= 560.0 {
                            el().grow(1.0).min_w(0.0).child(
                                text(crate::lunar::day_sub_label(date).unwrap_or_default())
                                    .font(theme::style(theme::TEXT_MICRO))
                                    .color(if is_today { p.accent } else { p.faint })
                                    .truncate()
                                    .help(crate::lunar::day_sub_label(date).unwrap_or_default()),
                            )
                        } else {
                            el()
                        })
                        .child(if holiday_name.is_empty() {
                            el()
                        } else {
                            // 休/班徽标（Tauri 日历同口径：放假绿「休」/调休橙「班」；
                            // 节日全名走 tooltip，日格内只留单字徽标避免挤压农历）。
                            row()
                                .key("holiday-badge")
                                .px(3.0)
                                .radius(2.0)
                                .fill(Color {
                                    a: 0.14,
                                    ..(if rest { p.ok } else { p.warn })
                                })
                                .help(holiday_name.to_string())
                                .child(
                                    text(if rest { "休" } else { "班" })
                                        .font(theme::style(theme::TEXT_MICRO))
                                        .color(if rest { p.ok } else { p.warn }),
                                )
                        }),
                )
                .child(
                    text(if tasks.is_empty() || !show_day_count {
                        String::new()
                    } else {
                        tasks.len().to_string()
                    })
                    .font(theme::style(theme::TEXT_MICRO))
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
            col().grow(1.0).center().child(
                text(name)
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            ),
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

/// 可见任务按本地日界分桶；月/周/年/右栏共用一份缓存（切日期口径才重算）。
fn tasks_by_day(s: &State) -> std::cell::Ref<'_, std::collections::HashMap<i64, Vec<usize>>> {
    let field = s.calendar_date_field;
    let stale = {
        let cache = s.by_day_cache.borrow();
        cache.0 != s.rows_gen || cache.1 != field
    };
    if stale {
        let mut by_day: std::collections::HashMap<i64, Vec<usize>> =
            std::collections::HashMap::new();
        for &idx in s.visible_task_indices() {
            let day = if field == 1 {
                s.task_refs[idx].start
            } else {
                s.task_refs[idx].due
            };
            let Some(day) = day else {
                continue;
            };
            by_day.entry(logic::day_start(day)).or_default().push(idx);
        }
        *s.by_day_cache.borrow_mut() = (s.rows_gen, field, by_day);
    }
    std::cell::Ref::map(s.by_day_cache.borrow(), |cache| &cache.2)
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

/// 月格「+N 条」展开浮层：列出当天全部任务（窄窗右栏隐藏时的补偿入口）。
pub fn day_popup_overlay(s: &State, p: &Palette) -> El {
    let Some(day_ms) = s.calendar_day_popup else {
        return el();
    };
    let date = Local
        .timestamp_millis_opt(day_ms)
        .single()
        .map(|dt| dt.date_naive());
    let title = date
        .map(|date| format!("{} 月 {} 日 · 全部任务", date.month(), date.day()))
        .unwrap_or_else(|| "当天任务".to_string());
    let by_day = tasks_by_day(s);
    let indices = by_day.get(&day_ms).cloned().unwrap_or_default();
    let mut list = col().key("calendar-day-popup-list").w_full().gap(2.0);
    let mut has_rows = false;
    for index in indices {
        let Some(task) = s.task_refs.get(index) else {
            continue;
        };
        has_rows = true;
        let id = task.id;
        let title_text = task.title.to_string();
        list = list.child(
            row()
                .key(format!("calendar-popup-task-{id}"))
                .role("button")
                .focusable(true)
                .label(title_text.clone())
                .w_full()
                .h(36.0)
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .center_y()
                .radius(RADIUS)
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| {
                    s.close_calendar_day_popup();
                    s.open_detail(id);
                })
                .child(widgets::checkbox(
                    p,
                    format!("calendar-popup-check-{id}"),
                    task.done,
                    format!("完成 {title_text}"),
                    None,
                    move |s: &mut State| s.toggle_complete(id),
                ))
                .child(
                    text(title_text)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(if task.done { p.faint } else { p.ink })
                        .grow(1.0)
                        .truncate(),
                ),
        );
    }
    if !has_rows {
        // 无任务时给空态（理论上 +N 入口只在有溢出任务时出现）。
        list = list.child(
            text("当天没有任务")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .py(SPACE_LG),
        );
    }
    let card = col()
        .key("calendar-day-popup-card")
        .w(380.0)
        .max_h((s.viewport_h * 0.6).max(220.0))
        .gap(SPACE_SM)
        .padding(SPACE_LG)
        .radius(RADIUS_CARD)
        .border(1.0, p.stroke_strong)
        .fill(p.flyout)
        .on_press(|_: &mut State| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(SPACE_SM)
                .child(
                    text(title.clone())
                        .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    el().key("calendar-day-popup-close")
                        .role("button")
                        .focusable(true)
                        .label("关闭")
                        .help("关闭")
                        .size(26.0, 26.0)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(|s: &mut State| s.close_calendar_day_popup())
                        .child(icon(&icons::X, ICON_XS).color(p.muted)),
                ),
        )
        .child(
            col()
                .key("calendar-day-popup-scroll")
                .w_full()
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .child(list)
                .scroll_with_bar(p),
        );
    el().key("calendar-day-popup")
        .role("dialog")
        .label(title)
        .modal_trap()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(p.scrim)
        .on_press(|s: &mut State| s.close_calendar_day_popup())
        .child(el().w_full().h_full().center().child(card))
}

#[cfg(test)]
mod tests {
    use super::{
        AgendaEntry, ensure_agenda, month_cell_height, month_chip_capacity, tasks_by_day,
        year_entries,
    };
    use chrono::{Datelike, Local, NaiveDate};
    use orbit_core::models::business::TodoTaskListItem;

    #[test]
    fn month_chip_capacity_fits_rows_with_more_indicator() {
        // Arke 字阶（12/19.2 + 11/17.6 头）默认档：84 格高下 1 条 + 「+N 条」共 2 行。
        let default = month_chip_capacity(84.0, 1.0);
        assert_eq!(default, 1);
        // 大字号档格高随字号放大，仍至少能放 1 条并预留「+N 条」行。
        let scaled = month_cell_height(1.6);
        let large = month_chip_capacity(scaled, 1.6);
        assert!(large >= 1, "放大格高后仍至少容纳 1 条任务");
        let line = crate::theme::scaled(crate::theme::TEXT_MICRO, 1.6, crate::theme::WEIGHT_NORMAL)
            .line_height;
        let header =
            crate::theme::scaled(crate::theme::TEXT_CAPTION, 1.6, crate::theme::WEIGHT_NORMAL)
                .line_height;
        assert!(
            2.0 * crate::ui::tokens::SPACE_SM + header + 2.0 + (large as f32 + 1.0) * (line + 2.0)
                <= scaled + 0.001,
            "任务行 + +N 行不得超过格高"
        );
        // 极端矮格时可退化为 0 条（仅显示 +N 入口），不再强行塞 1 条溢出。
        assert_eq!(month_chip_capacity(20.0, 1.6), 0);
    }

    #[test]
    fn agenda_respects_selected_date_field() {
        let today = Local::now().date_naive();
        let start_day = NaiveDate::from_ymd_opt(today.year(), today.month(), 5).unwrap();
        let due_day = NaiveDate::from_ymd_opt(today.year(), today.month(), 10).unwrap();
        let start = super::local_day_ms(start_day) + 10 * 3_600_000;
        let due = super::local_day_ms(due_day) + 10 * 3_600_000;
        let task = TodoTaskListItem {
            id: 1,
            title: "双日期任务".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: Some(start),
            repeat_mode: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        };
        let snapshot = crate::service::Snapshot {
            tasks: vec![task],
            task_by_id: [(1, 0)].into_iter().collect(),
            all: 1,
            undone: 1,
            ..Default::default()
        };
        let mut state = crate::state::State::default();
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();

        state.calendar_date_field = 0;
        ensure_agenda(&state);
        let due_header = state
            .agenda_cache
            .borrow()
            .2
            .iter()
            .find_map(|entry| match entry {
                AgendaEntry::Day(day) => Some(*day),
                _ => None,
            });
        assert_eq!(due_header, Some(crate::logic::day_start(due)));

        state.calendar_date_field = 1;
        ensure_agenda(&state);
        let start_header = state
            .agenda_cache
            .borrow()
            .2
            .iter()
            .find_map(|entry| match entry {
                AgendaEntry::Day(day) => Some(*day),
                _ => None,
            });
        assert_eq!(start_header, Some(crate::logic::day_start(start)));
    }

    #[test]
    fn year_entries_cache_carries_task_total() {
        let today = Local::now().date_naive();
        let due = NaiveDate::from_ymd_opt(today.year(), today.month(), 12).unwrap();
        let due_ms = super::local_day_ms(due) + 10 * 3_600_000;
        let task = TodoTaskListItem {
            id: 1,
            title: "年视图任务".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: Some(due_ms),
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        };
        let snapshot = crate::service::Snapshot {
            tasks: vec![task],
            task_by_id: [(1, 0)].into_iter().collect(),
            all: 1,
            undone: 1,
            ..Default::default()
        };
        let mut state = crate::state::State::default();
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        let by_day = tasks_by_day(&state);
        let (entries, total) = year_entries(&state, today.year(), &by_day);
        assert_eq!(total, 1, "年视图缓存应携带任务总数");
        assert!(
            entries
                .iter()
                .any(|entry| matches!(entry, super::YearEntry::Task(0)))
        );
    }
}
