//! 四象限（艾森豪威尔）：紧急 = 截止 < 明天；重要 = 优先级 ≥ 3。

use rune::{Color, El, GrowthSpec, col, el, icon, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};

/// 四象限格头语义（R51 对齐 Tauri `EISENHOWER_META` / `QUADRANT_ROMAN`）：
/// 展示顺序 = 先重要后次要、先紧急后不紧急；罗马徽标在格头承载象限序号。
pub const QUADRANTS: [(&str, &str); 4] = [
    ("重要且紧急", "Ⅰ"),
    ("重要不紧急", "Ⅱ"),
    ("不重要但紧急", "Ⅲ"),
    ("不重要不紧急", "Ⅳ"),
];

pub fn render(s: &State, p: &Palette) -> El {
    let today_end = logic::day_start(logic::local_today_zero()) + 86_400_000;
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
            let (label, roman) = QUADRANTS[slot];
            let color = p.quadrant(slot);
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
                    .clip_rounded(RADIUS_PANEL)
                    .grow(1.0)
                    .min_w(0.0)
                    .h(320.0)
                    .gap(0.0)
                    .child(
                        // 象限识别色带：顶缘 3px（只做识别信号，不整格铺色；同 Tauri）。
                        el().key(format!("matrix-band-{slot}"))
                            .w_full()
                            .h(3.0)
                            .fill(color)
                            .a11y_hidden(),
                    )
                    .child(
                        col()
                            .key(format!("matrix-body-{slot}"))
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .gap(SPACE_SM)
                            .padding(SPACE_LG)
                            .child(
                                row()
                                    .key(format!("matrix-head-{slot}"))
                                    .w_full()
                                    .gap(SPACE_SM)
                                    .center_y()
                                    .child(
                                        el().key(format!("matrix-badge-{slot}"))
                                            .size(16.0, 16.0)
                                            .radius(RADIUS_PILL)
                                            .center()
                                            .fill(color)
                                            .a11y_hidden()
                                            .child(
                                                text(roman)
                                                    .font(theme::style(theme::TEXT_MICRO))
                                                    .color(theme::text_on(color)),
                                            ),
                                    )
                                    .child(
                                        text(label)
                                            .font(theme::style(theme::TEXT_MD_SEMIBOLD))
                                            .color(color)
                                            .grow(1.0)
                                            .truncate(),
                                    )
                                    .child(widgets::count_pill(p, items.len())),
                            )
                            .child(if count == 0 {
                                col()
                                    .key(format!("matrix-empty-{slot}"))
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
                                    .key(format!("matrix-scroll-{slot}"))
                                    .grow(1.0)
                                    .min_h(0.0)
                                    .scroll(rune::ScrollSpec::default())
                                    .child(rows)
                                    .scroll_with_bar(p)
                            }),
                    ),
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

    // 信息行按象限格可用宽度做预算（实测文案宽度 + 图标/间距）：900 宽 + 详情并排时
    // 格内只剩 ~60pt，先保截止/提醒，再按剩余预算放标签/项目/进度；放不下的项截断或
    // 省略——整行不被撑出格宽（高 DPI / 大字号布局矩阵回归）。
    let info_budget = {
        let sidebar = s.sidebar_effective_width();
        let detail = if s.detail_open && !s.detail_overlay_active() {
            s.detail_width
        } else {
            0.0
        };
        let content = (s.viewport_w - sidebar - detail - 4.0 * SPACE_LG).max(240.0);
        let cell = (content - SPACE_MD) / 2.0;
        (cell - 96.0).max(0.0)
    };
    let micro = theme::style(theme::TEXT_MICRO);
    let measure = |value: &str| rune::text::measure(value, &[], micro, None).0;
    let gap = SPACE_SM;
    let mut remaining = info_budget;
    let mut take = |want: f32| -> Option<f32> {
        if remaining < 20.0 {
            return None;
        }
        let take = want.min(remaining);
        remaining = (remaining - take - gap).max(0.0);
        Some(take)
    };

    let due_row = if task.due.is_some() {
        let value = (*task.due_text).to_string();
        let want = 12.0 + measure(&value).min(96.0);
        take(want).map(|take| (value, take))
    } else {
        None
    };
    let reminder_row = s
        .display_reminder(id, now, task.done)
        .and_then(|(at, fired)| {
            let hm = logic::format_hm(at);
            let want = 12.0 + measure(&hm).min(76.0);
            take(want).map(|take| (at, fired, take))
        });
    let mut label_rows: Vec<(String, rune::Color, f32)> = Vec::new();
    if let Some(snap) = s.snapshot.as_ref() {
        for label in snap.task_labels_for(id).take(2) {
            let want = 14.0 + measure(&label.title).min(120.0);
            let Some(take) = take(want) else {
                break;
            };
            label_rows.push((
                label.title.clone(),
                parse_hex(&label.hex_color, p.accent),
                take,
            ));
        }
    }
    let project_row = task
        .project
        .and_then(|pid| s.project_of(pid))
        .and_then(|project| {
            let want = measure(&project.title).min(96.0);
            take(want).map(|take| {
                (
                    project.title.clone(),
                    parse_hex(&project.hex_color, p.accent),
                    take,
                )
            })
        });
    let percent_row = if task.percent_done > 0.0 && task.percent_done < 100.0 {
        let value = format!("{:.0}%", task.percent_done);
        let want = measure(&value);
        take(want).map(|take| (value, take))
    } else {
        None
    };

    let mut info = row()
        .key("matrix-info")
        .gap(gap)
        .center_y()
        .min_w(0.0)
        .shrink()
        .clip_x();
    for (i, (title, color, take)) in label_rows.into_iter().enumerate() {
        let text_w = (take - 14.0).max(12.0);
        info = info.child(
            row()
                .key(format!("matrix-label-{i}"))
                .gap(SPACE_XS)
                .center_y()
                .min_w(0.0)
                .child(el().size(6.0, 6.0).radius(3.0).fill(color))
                .child(
                    text(title)
                        .font(micro)
                        .color(p.muted)
                        .max_w(text_w)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }
    if let Some((title, color, take)) = project_row {
        info = info.child(
            text(title)
                .font(micro)
                .color(color)
                .max_w(take)
                .min_w(0.0)
                .truncate(),
        );
    }
    if let Some((at, fired, take)) = reminder_row {
        let color = if fired { p.danger } else { p.faint };
        let text_w = (take - 12.0).max(12.0);
        info = info.child(
            row()
                .key(format!("matrix-reminder-{id}"))
                .gap(2.0)
                .center_y()
                .help(if fired {
                    format!("提醒已到期（{}）", logic::format_hm(at))
                } else {
                    format!("提醒 {}", logic::format_hm(at))
                })
                .child(icon(&icons::BELL, 10.0).color(color))
                .child(
                    text(logic::format_hm(at))
                        .font(micro)
                        .color(color)
                        .max_w(text_w)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }
    if let Some((value, take)) = due_row {
        let text_w = (take - 12.0).max(12.0);
        info = info.child(
            row()
                .gap(2.0)
                .center_y()
                .help(value.clone())
                .child(icon(&icons::CLOCK, 10.0).color(if overdue { p.danger } else { p.muted }))
                .child(
                    text(value)
                        .font(micro)
                        .color(if overdue { p.danger } else { p.muted })
                        .max_w(text_w)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }
    if let Some((value, take)) = percent_row {
        info = info.child(
            text(value)
                .font(micro)
                .color(p.faint)
                .max_w(take)
                .min_w(0.0)
                .truncate(),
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
        .press(p.press)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::Snapshot;
    use crate::state::{Page, QuickView, ViewMode};
    use orbit_core::models::business::TodoTaskListItem;
    use rune::{Env, Runtime};

    fn task(id: i64, priority: i32, due: Option<i64>) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: format!("象限任务 {id}"),
            description: None,
            project_id: None,
            priority,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: due,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    /// 四象限展示名/罗马徽标与 Tauri `EISENHOWER_META` + `QUADRANT_ROMAN` 同口径。
    #[test]
    fn quadrant_meta_matches_tauri() {
        assert_eq!(
            QUADRANTS.map(|(label, _)| label),
            ["重要且紧急", "重要不紧急", "不重要但紧急", "不重要不紧急"]
        );
        assert_eq!(QUADRANTS.map(|(_, roman)| roman), ["Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ"]);
    }

    /// 矩阵渲染四格色带/罗马徽标/标题，并在 1280 与 900 最小窗下零横向逃逸。
    #[test]
    fn matrix_renders_bands_badges_and_titles() {
        let today = logic::day_start(logic::local_today_zero());
        let snapshot = Snapshot {
            tasks: vec![
                task(1, 4, Some(today + 3_600_000)),
                task(2, 4, Some(today + 7 * 86_400_000)),
                task(3, 1, Some(today + 3_600_000)),
                task(4, 1, Some(today + 7 * 86_400_000)),
            ],
            all: 4,
            undone: 4,
            today: 2,
            ..Snapshot::default()
        };
        for (width, height) in [(1280.0, 832.0), (900.0, 600.0)] {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(snapshot.clone());
            state.page = Page::Todo;
            state.quick = QuickView::All;
            state.view_mode = ViewMode::Matrix;
            state.data_dir = std::env::temp_dir()
                .join(format!("orbit-rune-matrix-{width}-{}", std::process::id()));
            state.rebuild_rows();
            let mut rt = Runtime::new(
                state,
                crate::app::view,
                (width, height),
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            for slot in 0..4 {
                assert!(rt.find(&format!("matrix-cell-{slot}")).is_some());
                assert!(rt.find(&format!("matrix-band-{slot}")).is_some());
                assert!(rt.find(&format!("matrix-badge-{slot}")).is_some());
                assert!(rt.find(&format!("matrix-head-{slot}")).is_some());
            }
            let escapes: Vec<String> = rt
                .overflow_warnings()
                .into_iter()
                .filter(|w| matches!(w.kind, rune::OverflowKind::Escape))
                .map(|w| format!("{}（{:.1}pt）", w.message, w.overflow_pt))
                .collect();
            assert!(
                escapes.is_empty(),
                "{width}×{height} 矩阵横向逃逸：{}",
                escapes.join("; ")
            );
        }
    }
}
