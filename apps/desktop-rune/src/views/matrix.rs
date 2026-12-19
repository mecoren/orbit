//! 四象限（艾森豪威尔）：紧急 = 截止 < 明天；重要 = 优先级 ≥ 3。

use rune::{Color, El, GrowthSpec, col, el, icon, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};

pub fn render(s: &State, p: &Palette) -> El {
    let today_end = logic::day_start(logic::local_today_zero()) + 86_400_000;
    let quadrants = [
        ("紧急且重要", true, true, p.danger),
        ("重要不紧急", false, true, p.accent),
        ("紧急不重要", true, false, p.warn),
        ("不紧急不重要", false, false, p.muted),
    ];
    // 四象限分桶走 State 缓存（按 rows_gen + 今日边界失效）；格内行表虚拟化。
    let buckets = s.matrix_buckets(today_end);
    let now = logic::now_ms();
    let palette = *p;
    let mut grid = col()
        .key("matrix-grid")
        .w_full()
        .gap(SPACE_TEN)
        .padding(SPACE_LG);
    for pair in [0usize, 2] {
        let mut line = row()
            .key(format!("matrix-row-{pair}"))
            .w_full()
            .gap(SPACE_TEN);
        for &slot in &[pair, pair + 1] {
            let (label, _urgent, _important, color) = quadrants[slot];
            let items = &buckets[slot];
            let count = items.len();
            let rows = col()
                .key(format!("matrix-rows-{slot}"))
                .w_full()
                .growth(GrowthSpec::default())
                .virtual_rows(
                    count,
                    50.0,
                    move |s: &State, i| {
                        let buckets = s.matrix_buckets(today_end);
                        let index = buckets[slot][i];
                        format!("matrix-task-{}", s.task_refs[index].id).into()
                    },
                    move |s: &State, i| {
                        let buckets = s.matrix_buckets(today_end);
                        let index = buckets[slot][i];
                        matrix_row(s, &palette, &s.task_refs[index], now)
                    },
                )
                // 行表未变时跳过每格全行 key 重算（工具栏切换/滚动帧省 format）。
                // 四格视口收紧 overscan（同看板/列表）：减少离屏任务行挂载。
                .virtual_overscan(0.75, 0.35)
                .virtual_rows_version(s.rows_gen);
            line = line.child(
                widgets::panel(p)
                    .key(format!("matrix-cell-{slot}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(320.0)
                    .gap(SPACE_SM)
                    .padding(SPACE_LG)
                    .child(
                        row()
                            .gap(SPACE_SM)
                            .center_y()
                            .child(el().size(7.0, 7.0).radius(3.5).fill(color))
                            .child(
                                text(label)
                                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                                    .color(p.ink)
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(widgets::count_pill(p, items.len())),
                    )
                    .child(if count == 0 {
                        col()
                            .key("matrix-empty-slot")
                            .grow(1.0)
                            .min_h(0.0)
                            .center()
                            .gap(SPACE_SM)
                            .child(icon(&icons::INBOX, 20.0).color(p.faint))
                            .child(
                                text("暂无任务")
                                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                                    .color(p.faint),
                            )
                    } else {
                        col()
                            .key("matrix-scroll")
                            .grow(1.0)
                            .min_h(0.0)
                            .scroll(rune::ScrollSpec::default())
                            .child(rows)
                            .scroll_with_bar(p)
                    }),
            );
        }
        grid = grid.child(line);
    }

    widgets::card(p)
        .key("matrix-card")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(
            row()
                .key("matrix-header")
                .w_full()
                .h(40.0)
                .px(SPACE_LG)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
                .child(
                    text("四象限")
                        .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                        .color(p.ink),
                ),
        )
        .child(
            col()
                .key("matrix-body")
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::default())
                .child(grid)
                .scroll_with_bar(p),
        )
}

/// 矩阵行（Argus h-50 两行版式）：上行 checkbox + 标题，下行标签/项目/提醒/截止/进度；
/// 行尾星标常驻弱显（与列表行同位同序，象限格是优先级工作面不放我的一天）。
fn matrix_row(s: &State, p: &Palette, task: &logic::TaskRef, now: i64) -> El {
    let id = task.id;
    let selected = s.multi.contains(&id) || s.selected == Some(id);
    let overdue = task.due.is_some_and(|due| due < now && !task.done);
    let mut info = row().key("matrix-info").gap(SPACE_SM).center_y().min_w(0.0);
    if let Some(labels) = s
        .snapshot
        .as_ref()
        .and_then(|snap| snap.task_labels.get(&id))
    {
        for (i, label) in labels.iter().take(2).enumerate() {
            info = info.child(
                row()
                    .key(format!("matrix-label-{i}"))
                    .gap(SPACE_XS)
                    .center_y()
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(parse_hex(&label.hex_color, p.accent)),
                    )
                    .child(
                        text(label.title.clone())
                            .font(theme::style(theme::TEXT_MICRO))
                            .color(p.muted),
                    ),
            );
        }
        if labels.len() > 2 {
            info = info.child(
                text(format!("+{}", labels.len() - 2))
                    .font(theme::style(theme::TEXT_MICRO))
                    .color(p.faint),
            );
        }
    }
    if let Some(project) = task.project.and_then(|pid| s.project_of(pid)) {
        info = info.child(
            text(project.title.clone())
                .font(theme::style(theme::TEXT_MICRO))
                .color(parse_hex(&project.hex_color, p.accent))
                .max_w(96.0)
                .truncate(),
        );
    }
    if let Some((remind_at, fired)) = s.display_reminder(id, now, task.done) {
        let color = if fired { p.danger } else { p.faint };
        info = info.child(
            row()
                .key(format!("matrix-reminder-{id}"))
                .gap(2.0)
                .center_y()
                .help(if fired {
                    format!("提醒已到期（{}）", logic::format_hm(remind_at))
                } else {
                    format!("提醒 {}", logic::format_hm(remind_at))
                })
                .child(icon(&icons::BELL, 10.0).color(color))
                .child(
                    text(logic::format_hm(remind_at))
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(color),
                ),
        );
    }
    if task.due.is_some() {
        info = info.child(
            row()
                .gap(2.0)
                .center_y()
                .child(icon(&icons::CLOCK, 10.0).color(if overdue { p.danger } else { p.muted }))
                .child(
                    text(&*task.due_text)
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(if overdue { p.danger } else { p.muted }),
                ),
        );
    }
    if task.percent_done > 0.0 && task.percent_done < 100.0 {
        info = info.child(
            text(format!("{:.0}%", task.percent_done))
                .font(theme::style(theme::TEXT_MICRO))
                .color(p.faint),
        );
    }
    row()
        .key(format!("matrix-task-{id}"))
        .w_full()
        .h(50.0)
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
        .on_press(move |s: &mut State| s.open_detail(id))
        .on_secondary_press(move |s: &mut State, press, tx: &mut rune::Tx| {
            s.open_task_menu(id, press, tx);
        })
        .child(widgets::checkbox(
            p,
            format!("matrix-check-{id}"),
            task.done,
            format!("完成 {}", &*task.title),
            None,
            move |s: &mut State| s.toggle_complete(id),
        ))
        .child(
            col()
                .key("matrix-title-col")
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(&*task.title)
                        .font(theme::style(theme::TEXT_XS))
                        .color(if task.done { p.faint } else { p.ink })
                        .truncate()
                        .help((*task.title).to_string()),
                )
                .child(info),
        )
        .child({
            let fav_key = format!("matrix-fav-{id}");
            let fav_fg = if task.favorite { p.fav } else { p.faint };
            let fav_glyph = match s.icon_pose(&fav_key) {
                Some(pose) => icon(&icons::STAR, 13.0)
                    .color(fav_fg)
                    .transform_matrix(pose.matrix()),
                None => icon(&icons::STAR, 13.0).color(fav_fg).group_scale(1.12),
            };
            el().key(fav_key.clone())
                .role("button")
                .focusable(true)
                .label(if task.favorite {
                    "取消收藏"
                } else {
                    "收藏"
                })
                .help(if task.favorite {
                    "取消收藏"
                } else {
                    "收藏"
                })
                .size(24.0, 24.0)
                .radius(RADIUS)
                .center()
                .hover(p.hover)
                .press(p.press)
                .hover_group()
                .on_hover_change(widgets::icon_hover_play(fav_key))
                .on_press(move |s: &mut State| s.toggle_favorite(id))
                .child(fav_glyph)
        })
}

fn parse_hex(raw: &str, fallback: Color) -> Color {
    let raw = raw.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return fallback;
    }
    u32::from_str_radix(raw, 16)
        .map(theme::rgb)
        .unwrap_or(fallback)
}
