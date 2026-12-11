//! 统计页：五项指标卡 + 近 7 天完成柱 + 项目分布条。
//!
//! 数据全部从首屏快照聚合（只读聚合不进同步白名单）；分桶按本地日界
//! （`logic::day_start`），与任务列表同口径。

use chrono::TimeZone;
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

    let overdue = snapshot
        .tasks
        .iter()
        .filter(|t| t.done == 0 && t.due_date.is_some_and(|d| d < today_end))
        .count() as i64;
    let rate = if snapshot.all == 0 {
        0.0
    } else {
        snapshot.done as f64 / snapshot.all as f64 * 100.0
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
            snapshot.all.to_string(),
            "未完成 + 已完成",
            p.chart(1),
        ))
        .child(metric_card(
            p,
            "完成率",
            format!("{rate:.0}%"),
            &format!("{} / {}", snapshot.done, snapshot.all),
            p.ok,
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

    // 近 7 天完成柱：done_at 落在当日 [0, 24h)。
    let mut days = Vec::new();
    let mut max = 1usize;
    for offset in (0..7).rev() {
        let start = logic::day_start(today) - offset * 86_400_000;
        let end = start + 86_400_000;
        let count = snapshot
            .tasks
            .iter()
            .filter(|t| t.done_at.is_some_and(|at| at >= start && at < end))
            .count();
        max = max.max(count);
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
                .map(|d| {
                    use chrono::Datelike;
                    format!("{}", d.day())
                })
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

    let mut project_rows = col().key("stats-projects").w_full().gap(SPACE_LG);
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

    // 优先级分布：未完成任务的六档计数。
    let mut priority_rows = col().key("stats-priority").w_full().gap(SPACE_SM);
    let priority_max = (1..=5)
        .map(|prio| {
            snapshot
                .tasks
                .iter()
                .filter(|t| t.done == 0 && t.priority == prio)
                .count()
        })
        .max()
        .unwrap_or(1)
        .max(1);
    for prio in 1..=5i32 {
        let count = snapshot
            .tasks
            .iter()
            .filter(|t| t.done == 0 && t.priority == prio)
            .count();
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

    // 完成热力图：最近 12 周（84 天），列 = 周、行 = 周一..周日。
    let today_day = logic::day_start(today);
    let end = today_day + 86_400_000;
    let start = today_day - 83 * 86_400_000;
    let mut counts: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
    for task in &snapshot.tasks {
        if let Some(at) = task.done_at.filter(|at| *at >= start && *at < end) {
            *counts.entry(logic::day_start(at)).or_insert(0) += 1;
        }
    }
    let max_count = counts.values().copied().max().unwrap_or(1).max(1);
    let mut heat = row().key("stats-heatmap").gap(3.0);
    for week in 0..12 {
        let mut col_ = col().key(format!("heat-week-{week}")).gap(3.0);
        for weekday in 0..7 {
            let day = start + (week * 7 + weekday) as i64 * 86_400_000;
            let count = counts.get(&day).copied().unwrap_or(0);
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

    page(
        p,
        col()
            .key("stats-content")
            .w_full()
            .gap(SPACE_XXXL)
            .child(cards)
            .child(section_card(p, "近 7 天完成", bars))
            .child(section_card(p, "完成热力图 · 最近 12 周", heat))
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
                    text("完成趋势与分布")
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
