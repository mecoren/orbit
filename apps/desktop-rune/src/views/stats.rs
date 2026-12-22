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
use crate::ui::widgets::NONE;
use crate::ui::widgets::{self, ScrollWithBar};

/// 本地日历日索引（热力图内部同口径即可；避开逐格时区换算与字符串键）。
fn day_index(date: chrono::NaiveDate) -> i64 {
    date.num_days_from_ce() as i64
}

pub fn render(s: &State, p: &Palette) -> El {
    let Some(snapshot) = &s.snapshot else {
        return page(p, stats_empty(p));
    };
    let today = logic::local_today_zero();
    let today_end = logic::day_start(today) + 86_400_000;
    let stats = s.stats_data.as_ref();
    let overview = stats.map(|data| &data.overview);
    let streak = stats.map(|data| &data.streak);

    let overdue = s.overdue_count(today_end);
    let total = overview.map(|o| o.total).unwrap_or(snapshot.all);
    // 页面级空态（对齐 Tauri `stats-page` 的 `o.total === 0`）：空库不铺零值卡片。
    if total == 0 {
        return page(p, stats_empty(p));
    }
    let done = overview.map(|o| o.done).unwrap_or(snapshot.done);
    let rate = done as f64 / total as f64 * 100.0;

    let cards: Vec<El> = vec![
        metric_card(p, "今日", snapshot.today.to_string(), "含逾期", p.chart(0)),
        metric_card(
            p,
            "全部任务",
            total.to_string(),
            &format!(
                "未完成 {}",
                overview.map(|o| o.pending).unwrap_or(total - done)
            ),
            p.chart(1),
        ),
        metric_card(
            p,
            "完成率",
            format!("{rate:.0}%"),
            &format!("{done} / {total}"),
            p.ok,
        ),
        metric_card(
            p,
            "近 7 天完成",
            overview.map(|o| o.done_last_7d).unwrap_or(0).to_string(),
            &format!(
                "近 30 天 {}",
                overview.map(|o| o.done_last_30d).unwrap_or(0)
            ),
            p.chart(2),
        ),
        metric_card(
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
        ),
        metric_card(p, "逾期", overdue.to_string(), "需要顺延", p.danger),
        metric_card(p, "收藏", snapshot.favorite.to_string(), "星标任务", p.fav),
    ];
    // 指标卡按可用宽自适应列数（最小 180pt/卡，5 位 56px 数字不挤出卡片）：
    // 1280 主窗 5 列、900 最小窗 3 列；最后一行补空位保持卡宽一致。
    let content_w = (s.viewport_w - s.sidebar_effective_width() - 2.0 * SPACE_XXXL).max(320.0);
    // 大字号档下 56px hero 数字同步放大：提高单卡最小宽，避免 5 位任务数挤出卡片。
    let min_card_w = 180.0 * theme::font_scale().max(1.0);
    let cols = (((content_w + SPACE_LG) / (min_card_w + SPACE_LG)).floor() as usize).clamp(2, 7);
    let mut card_rows = col().key("stats-cards").w_full().gap(SPACE_LG);
    let mut iter = cards.into_iter();
    loop {
        let mut line = row().w_full().gap(SPACE_LG);
        let mut filled = 0;
        for _ in 0..cols {
            match iter.next() {
                Some(card) => {
                    line = line.child(card);
                    filled += 1;
                }
                None => line = line.child(el().grow(1.0)),
            }
        }
        if filled == 0 {
            break;
        }
        card_rows = card_rows.child(line);
        if filled < cols {
            break;
        }
    }
    let cards = card_rows;

    // 近 7 天完成柱：固定取「今天往前 7 天」，与年份档解耦（历史年份热力图不含今天）。
    // 单遍扫 snapshot 的 done_at（50k 下只在统计页每帧一次）。
    let mut days = Vec::new();
    let mut max = 1i64;
    let today_day = logic::day_start(today);
    let week_start = today_day - 6 * 86_400_000;
    let week_end = today_day + 86_400_000;
    let recent = {
        let stale = {
            let cache = s.stats_week_cache.borrow();
            cache.0 != s.rows_gen || cache.1 != today_day
        };
        if stale {
            let mut counts = [0i64; 7];
            for task in &snapshot.tasks {
                let Some(done_at) = task.done_at else {
                    continue;
                };
                if done_at >= week_start && done_at < week_end {
                    let day = logic::day_start(done_at);
                    let index = ((day - week_start) / 86_400_000).clamp(0, 6) as usize;
                    counts[index] += 1;
                }
            }
            *s.stats_week_cache.borrow_mut() = (s.rows_gen, today_day, counts);
            counts
        } else {
            s.stats_week_cache.borrow().2
        }
    };
    for offset in 0..7 {
        let start = week_start + offset * 86_400_000;
        let count = recent[offset as usize] as usize;
        max = max.max(count as i64);
        days.push((start, count));
    }
    let bars = row()
        .key("stats-bars")
        .w_full()
        .h(100.0)
        .gap(SPACE_SM)
        .items_end()
        .children(days.into_iter().enumerate().map(|(i, (start, count))| {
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
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(
                    // 56 高圆角轨道 + 底部对齐的填充柱：0 值显示轨道底，非 0 值
                    // 按比例填充（高 8..56），比例关系比裸柱更易读。
                    col()
                        .key(format!("bar-track-{i}"))
                        .w(24.0)
                        .h(56.0)
                        .justify_end()
                        .items_center()
                        .radius(12.0)
                        .fill(p.card_soft())
                        .child(
                            el().key(format!("bar-fill-{i}"))
                                .w(16.0)
                                .h(if count == 0 {
                                    0.0
                                } else {
                                    8.0 + 48.0 * (count as f32 / max as f32)
                                })
                                .radius(8.0)
                                .fill(p.accent),
                        ),
                )
                .child(
                    text(label)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted),
                )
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
                                .font(theme::style(theme::TEXT_XS))
                                .color(p.ink)
                                .truncate(),
                            )
                            .child(
                                text(format!("{}/{}", entry.done_count, project_total))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.muted),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h(6.0)
                            .radius(3.0)
                            .clip_rounded(3.0)
                            .fill(p.card_soft())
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
        // 兜底聚合按行表代际缓存：项目 id → (总数, 已完成)，50k 全表扫描只跑一次。
        let stale = s.stats_project_cache.borrow().0 != s.rows_gen;
        if stale {
            let mut totals: std::collections::HashMap<i64, (i64, i64)> =
                std::collections::HashMap::new();
            for task in &snapshot.tasks {
                let Some(project_id) = task.project_id else {
                    continue;
                };
                let entry = totals.entry(project_id).or_insert((0, 0));
                entry.0 += 1;
                if task.done != 0 {
                    entry.1 += 1;
                }
            }
            *s.stats_project_cache.borrow_mut() = (s.rows_gen, std::rc::Rc::new(totals));
        }
        let totals = s.stats_project_cache.borrow().1.clone();
        let max_project = totals
            .values()
            .map(|(total, _)| *total)
            .max()
            .unwrap_or(1)
            .max(1);
        for (i, proj) in snapshot.projects.iter().enumerate() {
            let (total, done) = totals.get(&proj.id).copied().unwrap_or((0, 0));
            if total == 0 {
                continue;
            }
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
                                    .font(theme::style(theme::TEXT_XS))
                                    .color(p.ink)
                                    .truncate(),
                            )
                            .child(
                                text(format!("{done}/{total}"))
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.muted),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h(6.0)
                            .radius(3.0)
                            .clip_rounded(3.0)
                            .fill(p.card_soft())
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

    // 优先级分布：core by_priority 同时含已完成与未完成；含无优先级 0 档，
    // 双段条与项目分布同款（done/total）。聚合未到时一次扫描兜底。
    let mut priority_rows = col().key("stats-priority").w_full().gap(SPACE_SM);
    let fallback_priority = if stats.is_none() {
        // 兜底计数按行表代际缓存：50k 全表扫描只跑一次。
        let stale = s.stats_priority_cache.borrow().0 != s.rows_gen;
        if stale {
            let mut counts = [[0i64; 2]; 6];
            for task in &snapshot.tasks {
                let prio = task.priority.clamp(0, 5) as usize;
                counts[prio][usize::from(task.done == 0)] += 1;
            }
            *s.stats_priority_cache.borrow_mut() = (s.rows_gen, counts);
        }
        Some(s.stats_priority_cache.borrow().1)
    } else {
        None
    };
    let priority_counts: Vec<(i32, i64, i64)> = (0..=5)
        .map(|prio| {
            let (done, pending) = stats
                .and_then(|data| {
                    data.by_priority
                        .iter()
                        .find(|row| row.priority == prio as i64)
                })
                .map(|row| (row.done_count, row.pending_count))
                .or_else(|| {
                    fallback_priority
                        .map(|counts| (counts[prio as usize][0], counts[prio as usize][1]))
                })
                .unwrap_or((0, 0));
            (prio, done, pending)
        })
        .collect();
    let priority_max = priority_counts
        .iter()
        .map(|(_, done, pending)| done + pending)
        .max()
        .unwrap_or(1)
        .max(1);
    for (prio, done, pending) in priority_counts {
        let total = done + pending;
        let done_ratio = done as f32 / priority_max as f32;
        let open_ratio = pending as f32 / priority_max as f32;
        let rest_ratio = 1.0 - (total as f32 / priority_max as f32);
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
                                .font(theme::style(theme::TEXT_XS))
                                .color(p.muted),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .h(6.0)
                        .radius(3.0)
                        .clip_rounded(3.0)
                        .fill(p.card_soft())
                        .child(el().grow(done_ratio.max(0.001)).h_full().fill(color))
                        .child(
                            el().grow(open_ratio.max(0.001))
                                .h_full()
                                .fill(rune::Color { a: 0.28, ..color }),
                        )
                        .child(el().grow(rest_ratio.max(0.001)).h_full().fill(NONE)),
                )
                .child(
                    text(format!("{done}/{total}"))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .w(44.0),
                ),
        );
    }

    // 星期分布：core `by_weekday`（周一..周日，已完成计数）；首帧回退按快照
    // done_at 桶一次并按行表代际缓存，避免 50k 行逐帧重扫。
    let weekday_counts: [i64; 7] = if let Some(data) = stats {
        let mut counts = [0i64; 7];
        for dist in &data.by_weekday {
            if (0..7).contains(&dist.weekday) {
                counts[dist.weekday as usize] = dist.done_count;
            }
        }
        counts
    } else {
        let stale = s.stats_weekday_cache.borrow().0 != s.rows_gen;
        if stale {
            let counts =
                logic::weekday_counts(snapshot.tasks.iter().filter_map(|task| task.done_at));
            *s.stats_weekday_cache.borrow_mut() = (s.rows_gen, counts);
            counts
        } else {
            s.stats_weekday_cache.borrow().1
        }
    };
    let weekday_max = weekday_counts.iter().copied().max().unwrap_or(0).max(1);
    let mut weekday_rows = col().key("stats-weekday").w_full().gap(SPACE_SM);
    for (index, count) in weekday_counts.iter().enumerate() {
        let ratio = *count as f32 / weekday_max as f32;
        weekday_rows = weekday_rows.child(
            row()
                .key(format!("stats-weekday-{index}"))
                .w_full()
                .h(22.0)
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text(["周一", "周二", "周三", "周四", "周五", "周六", "周日"][index])
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.muted)
                        .w(90.0),
                )
                .child(
                    row()
                        .grow(1.0)
                        .h(6.0)
                        .radius(3.0)
                        .clip_rounded(3.0)
                        .fill(p.card_soft())
                        .child(el().grow(ratio.max(0.002)).h_full().fill(p.accent))
                        .child(el().grow((1.0 - ratio).max(0.001)).h_full().fill(NONE)),
                )
                .child(
                    text(count.to_string())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .w(34.0),
                ),
        );
    }

    // 完成热力图：按 core 年度窗口（heatmap.start_date..end_date）铺整年周网格
    // （列 = 周、行 = 周一..周日；历史年 = 1/1..12/31，当前年 = 今天往前 364 天）。
    // 旧实现固定「今天往前 83 天」，切到历史年份后整年数据会错位/全 0。
    let parse_day = |raw: &str| {
        chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
            .ok()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .and_then(|naive| naive.and_local_timezone(chrono::Local).single())
            .map(|dt| dt.timestamp_millis())
    };
    let today_day = logic::day_start(today);
    let heat_start = stats
        .and_then(|data| parse_day(&data.heatmap.start_date))
        .unwrap_or(today_day - 364 * 86_400_000);
    let heat_end = stats
        .and_then(|data| parse_day(&data.heatmap.end_date))
        .unwrap_or(today_day);
    // 热力图计数按本地日历日索引缓存：stats 聚合路径按 stats 代际、首帧兜底按
    // 行表代际；每帧只做 Rc 引用计数，371 格查找零字符串分配（原实现每帧
    // 克隆 371 个 String 键并为每格 format 一次日期）。
    let heat_counts: std::rc::Rc<std::collections::HashMap<i64, i64>> = {
        let from_stats = stats.is_some();
        let generation = if from_stats { s.stats_gen } else { s.rows_gen };
        let stale = {
            let cache = s.stats_heat_cache.borrow();
            cache.0 != generation
                || cache.1 != from_stats
                || cache.2 != heat_start
                || cache.3 != heat_end
        };
        if stale {
            let mut counts: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
            match stats {
                Some(data) => {
                    for cell in &data.heatmap.cells {
                        if let Ok(date) = chrono::NaiveDate::parse_from_str(&cell.date, "%Y-%m-%d")
                        {
                            *counts.entry(day_index(date)).or_insert(0) += cell.count;
                        }
                    }
                }
                None => {
                    for task in &snapshot.tasks {
                        let Some(done_at) = task.done_at else {
                            continue;
                        };
                        if done_at < heat_start || done_at >= heat_end + 86_400_000 {
                            continue;
                        }
                        let index = chrono::Local
                            .timestamp_millis_opt(done_at)
                            .single()
                            .map(|dt| day_index(dt.date_naive()))
                            .unwrap_or_default();
                        *counts.entry(index).or_insert(0) += 1;
                    }
                }
            }
            *s.stats_heat_cache.borrow_mut() = (
                generation,
                from_stats,
                heat_start,
                heat_end,
                std::rc::Rc::new(counts),
            );
        }
        s.stats_heat_cache.borrow().4.clone()
    };
    let max_count = heat_counts.values().copied().max().unwrap_or(1).max(1);
    let start_date = chrono::Local
        .timestamp_millis_opt(heat_start)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_default();
    let end_date = chrono::Local
        .timestamp_millis_opt(heat_end)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_default();
    let start_weekday = start_date.weekday().num_days_from_monday() as i64;
    let grid_start_date = start_date - chrono::Duration::days(start_weekday);
    let total_days = ((heat_end - heat_start) / 86_400_000 + 1).max(1);
    let weeks = ((start_weekday + total_days) as usize).div_ceil(7);
    let mut heat = row().key("stats-heatmap").gap(3.0);
    for week in 0..weeks {
        let mut col_ = col().key(format!("heat-week-{week}")).gap(3.0);
        for weekday in 0..7 {
            let date = grid_start_date + chrono::Duration::days((week * 7 + weekday) as i64);
            let in_window = date >= start_date && date <= end_date;
            let count = heat_counts.get(&day_index(date)).copied().unwrap_or(0);
            // 色阶按 22/45/68/90% 四档取整（Tauri `heatLevel` / GPUI 同源：
            // effectiveMax 至少 4，少量完成映射到浅色档，不再按连续比例插值）。
            let alpha = match logic::heat_level(count, max_count) {
                1 => 0.22,
                2 => 0.45,
                3 => 0.68,
                _ => 0.90,
            };
            let fill = if !in_window {
                NONE
            } else if count == 0 {
                p.stroke
            } else {
                rune::Color {
                    a: alpha,
                    ..p.accent
                }
            };
            let tip = if in_window {
                format!("{} · 完成 {} 项", date.format("%Y-%m-%d"), count)
            } else {
                String::new()
            };
            col_ = col_.child(
                el().key(format!("heat-{week}-{weekday}"))
                    .size(14.0, 14.0)
                    .radius(3.0)
                    .fill(fill)
                    .help(tip),
            );
        }
        heat = heat.child(col_);
    }
    // 星期行标 + 少/多图例（对齐 Tauri 热力图的可读性辅助；格阵本体保持可横滚）。
    let mut weekday_labels = col().key("stats-heat-weekdays").gap(3.0);
    for (index, label) in ["一", "", "三", "", "五", "", "日"].iter().enumerate() {
        weekday_labels = weekday_labels.child(
            el().key(format!("heat-weekday-{index}"))
                .w(16.0)
                .h(14.0)
                .center()
                .child(
                    text(*label)
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(p.faint),
                ),
        );
    }
    let heat_grid = row()
        .key("stats-heat-grid")
        .gap(SPACE_SM)
        .items_start()
        .child(weekday_labels)
        .child(heat);
    // 月份刻度（对齐 Tauri `heatmap-calendar.tsx`：某月首日所在列打「M月」，
    // 最小 4 列距防重叠；放格阵正上方，随格阵一起横滚，左侧让出星期行标列宽）。
    const HEAT_COL_PITCH: f32 = 14.0 + 3.0;
    let months_width = (weeks as f32 * HEAT_COL_PITCH - 3.0).max(0.0);
    let mut months = el().key("stats-heat-months").w(months_width).h(14.0);
    for (column, label) in logic::heatmap_month_labels(start_date, end_date) {
        months = months.child(
            text(label)
                .font(theme::style(theme::TEXT_MICRO))
                .color(p.faint)
                .absolute(column as f32 * HEAT_COL_PITCH, 0.0),
        );
    }
    let months_line = row()
        .key("stats-heat-months-line")
        .gap(SPACE_SM)
        .items_start()
        .child(el().w(16.0).h(1.0))
        .child(months);
    let heat_block = col()
        .key("stats-heat-block")
        .items_start()
        .gap(SPACE_XS)
        .child(months_line)
        .child(heat_grid);
    let mut legend = row()
        .key("stats-heat-legend")
        .gap(SPACE_XS)
        .center_y()
        .child(
            text("少")
                .font(theme::style(theme::TEXT_MICRO))
                .color(p.faint),
        );
    legend = legend.child(el().size(12.0, 12.0).radius(3.0).fill(p.stroke));
    for alpha in [0.22, 0.45, 0.68, 0.90] {
        legend = legend.child(el().size(12.0, 12.0).radius(3.0).fill(rune::Color {
            a: alpha,
            ..p.accent
        }));
    }
    legend = legend.child(
        text("多")
            .font(theme::style(theme::TEXT_MICRO))
            .color(p.faint),
    );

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
                .focusable(true)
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
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(if active { p.on_accent } else { p.muted }),
                ),
        );
    }
    if stats.is_some() {
        year_row = year_row.child(
            text(if s.stats_loading { "更新中…" } else { "" })
                .font(theme::style(theme::TEXT_MICRO))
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
                col()
                    .w_full()
                    .gap(SPACE_MD)
                    .child(year_row)
                    // 全年 53 周格阵在窄窗超过卡片宽：横向滚动承接（对齐 Tauri 热力图
                    // 最小格宽 + overflow-x-auto 口径），不压缩格阵也不逃逸父容器。
                    .child(
                        el().key("stats-heat-scroll")
                            .w_full()
                            .min_w(0.0)
                            .scroll_x()
                            .child(heat_block),
                    )
                    .child(legend),
            ))
            .child(section_card(p, "优先级分布", priority_rows))
            .child(section_card(p, "项目分布", project_rows))
            .child(section_card(p, "星期分布（已完成）", weekday_rows)),
    )
}

fn stats_empty(p: &Palette) -> El {
    el().key("stats-empty").w_full().child(widgets::empty_state(
        p,
        &icons::BAR_CHART_3,
        "暂无统计数据",
        "创建并完成一些任务后，这里会展示你的完成情况。",
    ))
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
                .child(
                    text("统计")
                        .font(theme::style(theme::TEXT_20_SEMIBOLD))
                        .color(p.ink),
                )
                .child(
                    text("完成趋势与分布（core 聚合，本地优先）")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.muted),
                ),
        )
        .child(
            col()
                .key("stats-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .px(SPACE_XXXL)
                .py(SPACE_XL)
                .child(content)
                .scroll_with_bar(p),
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
        .min_w(0.0)
        // 56px hero 数字随字号档缩放；卡高同步留足 1.1 行高 + 题/注，避免裁切。
        .h(136.0 + 96.0 * (theme::font_scale() - 1.0).max(0.0))
        .padding(SPACE_LG)
        .gap(SPACE_SM)
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(color))
                .child(
                    text(label)
                        .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                        .color(p.muted)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        )
        .child(
            row().gap(SPACE_XS).items_end().child(
                text(value)
                    .font(theme::style(theme::TEXT_METRIC))
                    .color(color)
                    .shrink()
                    .truncate(),
            ),
        )
        .child(
            text(hint.to_string())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
                .truncate(),
        )
}

fn section_card(p: &Palette, title: &'static str, body: El) -> El {
    widgets::card(p)
        .key(format!("stats-section-{title}"))
        .w_full()
        .padding(SPACE_XL)
        .gap(SPACE_LG)
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(p.accent))
                .child(
                    text(title)
                        .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                        .color(p.ink),
                ),
        )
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
