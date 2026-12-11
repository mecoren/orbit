//! 统计页：指标卡 + 近 7 天完成柱 + 年度热力图 + 优先级/项目分布。
//!
//! 数据主源 = core `stats_api::aggregate`（一次往返七路聚合，`StatsAggregate`）；
//! 首帧聚合未到达时用同一快照做等价兜底（不改变分桶口径：done_at 本地日界）。
//! 只读聚合不进同步白名单。

use chrono::{Datelike, TimeZone};
use rune::{El, col, el, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets;
use crate::ui::widgets::NONE;
use rune_kit::ScrollBar as _;

pub fn render(s: &State, p: &Palette) -> El {
    let Some(snapshot) = &s.snapshot else {
        return page(
            p,
            widgets::empty_state(
                p,
                &icons::BAR_CHART_3,
                "暂无统计数据",
                "创建并完成任务后这里会显示趋势。",
            ),
        );
    };
    let today = logic::local_today_zero();
    let today_end = logic::day_start(today) + 86_400_000;
    let stats = s.stats_data.as_ref();
    let overview = stats.map(|data| &data.overview);
    let streak = stats.map(|data| &data.streak);

    let overdue = snapshot
        .tasks
        .iter()
        .filter(|t| t.done == 0 && t.due_date.is_some_and(|d| d < today_end))
        .count() as i64;
    let total = overview.map(|o| o.total).unwrap_or(snapshot.all);
    let done = overview.map(|o| o.done).unwrap_or(snapshot.done);
    let rate = if total == 0 {
        0.0
    } else {
        done as f64 / total as f64 * 100.0
    };

    let cards = row()
        .key("stats-cards")
        .w_full()
        .gap(SPACE_LG)
        .child(metric_card(
            p,
            "今日",
            snapshot.today.to_string(),
            "含逾期",
            p.chart(0),
        ))
        .child(metric_card(
            p,
            "全部任务",
            total.to_string(),
            &format!(
                "未完成 {}",
                overview.map(|o| o.pending).unwrap_or(total - done)
            ),
            p.chart(1),
        ))
        .child(metric_card(
            p,
            "完成率",
            format!("{rate:.0}%"),
            &format!("{done} / {total}"),
            p.ok,
        ))
        .child(metric_card(
            p,
            "近 7 天完成",
            overview.map(|o| o.done_last_7d).unwrap_or(0).to_string(),
            &format!(
                "近 30 天 {}",
                overview.map(|o| o.done_last_30d).unwrap_or(0)
            ),
            p.chart(2),
        ))
        .child(metric_card(
            p,
            "连续完成",
            streak.map(|st| st.current).unwrap_or(0).to_string(),
            &format!(
                "最长 {} 天{}",
                streak.map(|st| st.best).unwrap_or(0),
                if streak.is_some_and(|st| st.done_today) {
                    " · 今天已完成"
                } else {
                    ""
                }
            ),
            p.fav,
        ))
        .child(metric_card(
            p,
            "逾期",
            overdue.to_string(),
            "需要顺延",
            p.danger,
        ))
        .child(metric_card(
            p,
            "收藏",
            snapshot.favorite.to_string(),
            "星标任务",
            p.fav,
        ));

    // 近 7 天完成柱：优先用 core 热力图日计数（本地日期字符串）。
    let heat_counts: std::collections::HashMap<&str, i64> = stats
        .map(|data| {
            data.heatmap
                .cells
                .iter()
                .map(|cell| (cell.date.as_str(), cell.count))
                .collect()
        })
        .unwrap_or_default();
    let mut days = Vec::new();
    let mut max = 1i64;
    for offset in (0..7).rev() {
        let start = logic::day_start(today) - offset * 86_400_000;
        let date = chrono::Local
            .timestamp_millis_opt(start)
            .single()
            .map(|dt| dt.date_naive().format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let count = if stats.is_some() {
            heat_counts.get(date.as_str()).copied().unwrap_or(0) as usize
        } else {
            let end = start + 86_400_000;
            snapshot
                .tasks
                .iter()
                .filter(|t| t.done_at.is_some_and(|at| at >= start && at < end))
                .count()
        };
        max = max.max(count as i64);
        days.push((start, count));
    }
    let bars = row()
        .key("stats-bars")
        .w_full()
        .h(96.0)
        .gap(SPACE_SM)
        .items_end()
        .children(days.into_iter().enumerate().map(|(i, (start, count))| {
            let height = 8.0 + 72.0 * (count as f32 / max as f32);
            let label = chrono::Local
                .timestamp_millis_opt(start)
                .single()
                .map(|d| format!("{}", d.day()))
                .unwrap_or_default();
            col()
                .key(format!("bar-{i}"))
                .grow(1.0)
                .gap(SPACE_XS)
                .items_center()
                .child(
                    text(count.to_string())
                        .font(theme::TEXT_CAPTION)
                        .color(p.faint),
                )
                .child(
                    el().key(format!("bar-fill-{i}"))
                        .w(18.0)
                        .h(height)
                        .radius(4.0)
                        .fill(if count == 0 { p.stroke } else { p.accent }),
                )
                .child(text(label).font(theme::TEXT_CAPTION).color(p.muted))
        }));

    // 项目分布：core by_project（uuid 口径）；兜底按快照 project_id 聚合。
    let mut project_rows = col().key("stats-projects").w_full().gap(SPACE_LG);
    if let Some(data) = stats {
        let max_project = data
            .by_project
            .iter()
            .map(|row| row.done_count + row.pending_count)
            .max()
            .unwrap_or(1)
            .max(1);
        for (i, entry) in data.by_project.iter().enumerate() {
            let project_total = entry.done_count + entry.pending_count;
            if project_total == 0 {
                continue;
            }
            let color = entry
                .project_hex_color
                .as_deref()
                .map(|hex| parse_hex(hex, p.accent))
                .unwrap_or(p.accent);
            let done_ratio = entry.done_count as f32 / max_project as f32;
            let open_ratio = entry.pending_count as f32 / max_project as f32;
            let rest_ratio = 1.0 - (project_total as f32 / max_project as f32);
            project_rows = project_rows.child(
                col()
                    .key(format!("proj-{i}"))
                    .w_full()
                    .gap(SPACE_XS)
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(
                                text(
                                    entry
                                        .project_title
                                        .clone()
                                        .unwrap_or_else(|| "未分组".to_string()),
                                )
                                .font(theme::TEXT_XS)
                                .color(p.ink)
                                .truncate(),
                            )
                            .child(
                                text(format!("{}/{}", entry.done_count, project_total))
                                    .font(theme::TEXT_CAPTION)
                                    .color(p.muted),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h(6.0)
                            .radius(3.0)
                            .clip_rounded(3.0)
                            .child(el().grow(done_ratio.max(0.001)).h_full().fill(color))
                            .child(
                                el().grow(open_ratio.max(0.001))
                                    .h_full()
                                    .fill(rune::Color { a: 0.28, ..color }),
                            )
                            .child(el().grow(rest_ratio.max(0.001)).h_full().fill(NONE)),
                    ),
            );
        }
    } else {
        let max_project = snapshot
            .projects
            .iter()
            .map(|proj| {
                snapshot
                    .tasks
                    .iter()
                    .filter(|t| t.project_id == Some(proj.id))
                    .count()
            })
            .max()
            .unwrap_or(1)
            .max(1);
        for (i, proj) in snapshot.projects.iter().enumerate() {
            let total = snapshot
                .tasks
                .iter()
                .filter(|t| t.project_id == Some(proj.id))
                .count();
            if total == 0 {
                continue;
            }
            let done = snapshot
                .tasks
                .iter()
                .filter(|t| t.project_id == Some(proj.id) && t.done != 0)
                .count();
            let done_ratio = done as f32 / max_project as f32;
            let open_ratio = (total - done) as f32 / max_project as f32;
            let rest_ratio = 1.0 - (total as f32 / max_project as f32);
            let color = parse_hex(&proj.hex_color, p.accent);
            project_rows = project_rows.child(
                col()
                    .key(format!("proj-{i}"))
                    .w_full()
                    .gap(SPACE_XS)
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .child(
                                text(proj.title.clone())
                                    .font(theme::TEXT_XS)
                                    .color(p.ink)
                                    .truncate(),
                            )
                            .child(
                                text(format!("{done}/{total}"))
                                    .font(theme::TEXT_CAPTION)
                                    .color(p.muted),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h(6.0)
                            .radius(3.0)
                            .clip_rounded(3.0)
                            .child(el().grow(done_ratio.max(0.001)).h_full().fill(color))
                            .child(
                                el().grow(open_ratio.max(0.001))
                                    .h_full()
                                    .fill(rune::Color { a: 0.28, ..color }),
                            )
                            .child(el().grow(rest_ratio.max(0.001)).h_full().fill(NONE)),
                    ),
            );
        }
    }

    // 优先级分布：core by_priority（未完成数）。
    let mut priority_rows = col().key("stats-priority").w_full().gap(SPACE_SM);
    let priority_counts: Vec<(i32, i64)> = (1..=5)
        .map(|prio| {
            let count = stats
                .and_then(|data| {
                    data.by_priority
                        .iter()
                        .find(|row| row.priority == prio as i64)
                })
                .map(|row| row.pending_count)
                .unwrap_or_else(|| {
                    snapshot
                        .tasks
                        .iter()
                        .filter(|t| t.done == 0 && t.priority == prio)
                        .count() as i64
                });
            (prio, count)
        })
        .collect();
    let priority_max = priority_counts
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(1)
        .max(1);
    for (prio, count) in priority_counts {
        let ratio = count as f32 / priority_max as f32;
        let color = p.priority(prio);
        priority_rows = priority_rows.child(
            row()
                .key(format!("stats-priority-{prio}"))
                .w_full()
                .h(22.0)
                .gap(SPACE_MD)
                .center_y()
                .child(
                    row()
                        .gap(SPACE_SM)
                        .center_y()
                        .w(90.0)
                        .child(el().size(6.0, 6.0).radius(3.0).fill(color))
                        .child(
                            text(logic::PRIORITY_LABELS[prio as usize])
                                .font(theme::TEXT_XS)
                                .color(p.muted),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .h(6.0)
                        .radius(3.0)
                        .clip_rounded(3.0)
                        .child(el().grow(ratio.max(0.002)).h_full().fill(color))
                        .child(el().grow(1.0 - ratio).h_full().fill(NONE)),
                )
                .child(
                    text(count.to_string())
                        .font(theme::TEXT_CAPTION)
                        .color(p.faint)
                        .w(34.0),
                ),
        );
    }

    // 完成热力图：最近 12 周（列 = 周、行 = 周一..周日）；数据取 core 年度 cells。
    let today_day = logic::day_start(today);
    let start = today_day - 83 * 86_400_000;
    let max_count = heat_counts.values().copied().max().unwrap_or(1).max(1);
    let mut heat = row().key("stats-heatmap").gap(3.0);
    for week in 0..12 {
        let mut col_ = col().key(format!("heat-week-{week}")).gap(3.0);
        for weekday in 0..7 {
            let day = start + (week * 7 + weekday) as i64 * 86_400_000;
            let date = chrono::Local
                .timestamp_millis_opt(day)
                .single()
                .map(|dt| dt.date_naive().format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let count = heat_counts.get(date.as_str()).copied().unwrap_or(0);
            let level = count as f32 / max_count as f32;
            let fill = if count == 0 {
                p.stroke
            } else {
                rune::Color {
                    a: 0.25 + 0.75 * level,
                    ..p.accent
                }
            };
            col_ = col_.child(
                el().key(format!("heat-{week}-{weekday}"))
                    .size(14.0, 14.0)
                    .radius(3.0)
                    .fill(fill),
            );
        }
        heat = heat.child(col_);
    }

    // 年份切换：core available_years（有完成记录的年份）。
    let years: Vec<i64> = stats
        .map(|data| data.available_years.clone())
        .unwrap_or_default();
    let active_year = stats.map(|data| data.heatmap.year).unwrap_or(0);
    let mut year_row = row().key("stats-years").gap(SPACE_XS);
    for year in years {
        let active = year == active_year;
        year_row = year_row.child(
            el().key(format!("stats-year-{year}"))
                .role("button")
                .label(format!("{year} 年"))
                .checked(active)
                .h(22.0)
                .px(SPACE_SM)
                .center()
                .radius(RADIUS)
                .border(1.0, if active { p.accent } else { p.stroke })
                .fill(if active { p.accent } else { p.card() })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_stats_year(year))
                .child(
                    text(format!("{year}"))
                        .font(theme::TEXT_MICRO)
                        .color(if active { p.on_accent } else { p.muted }),
                ),
        );
    }
    if stats.is_some() {
        year_row = year_row.child(
            text(if s.stats_loading { "更新中…" } else { "" })
                .font(theme::TEXT_MICRO)
                .color(p.faint),
        );
    }

    page(
        p,
        col()
            .key("stats-content")
            .w_full()
            .gap(SPACE_XXXL)
            .child(cards)
            .child(section_card(p, "近 7 天完成", bars))
            .child(section_card(
                p,
                "完成热力图",
                col().w_full().gap(SPACE_MD).child(year_row).child(heat),
            ))
            .child(section_card(p, "优先级分布", priority_rows))
            .child(section_card(p, "项目分布", project_rows)),
    )
}

fn page(p: &Palette, content: El) -> El {
    col()
        .key("stats-page")
        .w_full()
        .h_full()
        .child(
            col()
                .key("stats-header")
                .w_full()
                .px(SPACE_XXXL)
                .pt(SPACE_XXL)
                .pb(SPACE_XL)
                .gap(SPACE_XS)
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(text("统计").font(theme::TEXT_20_SEMIBOLD).color(p.ink))
                .child(
                    text("完成趋势与分布（core 聚合，本地优先）")
                        .font(theme::TEXT_SMALL)
                        .color(p.muted),
                ),
        )
        .child(
            col()
                .key("stats-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .scroll_bar_styled(widgets::scroll_style(p))
                .px(SPACE_XXXL)
                .py(SPACE_XL)
                .child(content),
        )
}

fn metric_card(
    p: &Palette,
    label: &'static str,
    value: String,
    hint: &str,
    color: rune::Color,
) -> El {
    widgets::card(p)
        .key(format!("metric-{label}"))
        .grow(1.0)
        .h(128.0)
        .padding(SPACE_LG)
        .gap(SPACE_SM)
        .child(
            row()
                .gap(SPACE_SM)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(color))
                .child(text(label).font(theme::TEXT_SMALL_MEDIUM).color(p.muted)),
        )
        .child(
            row()
                .gap(SPACE_XS)
                .items_end()
                .child(text(value).font(theme::TEXT_METRIC).color(color)),
        )
        .child(
            text(hint.to_string())
                .font(theme::TEXT_CAPTION)
                .color(p.faint),
        )
}

fn section_card(p: &Palette, title: &'static str, body: El) -> El {
    widgets::card(p)
        .key(format!("stats-section-{title}"))
        .w_full()
        .padding(SPACE_XL)
        .gap(SPACE_LG)
        .child(text(title).font(theme::TEXT_MD_SEMIBOLD).color(p.ink))
        .child(body)
}

fn parse_hex(raw: &str, fallback: rune::Color) -> rune::Color {
    let raw = raw.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return fallback;
    }
    u32::from_str_radix(raw, 16)
        .map(theme::rgb)
        .unwrap_or(fallback)
}
