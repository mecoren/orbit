//! 四象限（艾森豪威尔）：紧急 = 截止 < 明天；重要 = 优先级 ≥ 3。

use rune::{El, col, el, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::tokens::*;
use crate::ui::widgets;
use rune_kit::ScrollBar as _;

pub fn render(s: &State, p: &Palette) -> El {
    let today_end = logic::day_start(logic::local_today_zero()) + 86_400_000;
    let quadrants = [
        ("紧急且重要", true, true, p.danger),
        ("重要不紧急", false, true, p.accent),
        ("紧急不重要", true, false, p.warn),
        ("不紧急不重要", false, false, p.muted),
    ];
    // 一次遍历分四桶（此前每个象限各扫一遍可见集，4×50k）。
    let mut buckets: [Vec<usize>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for &idx in s.visible_task_indices() {
        let task = &s.task_refs[idx];
        if task.done {
            continue;
        }
        let urgent = task.due.is_some_and(|d| d < today_end);
        let important = task.priority >= 3;
        let slot = match (urgent, important) {
            (true, true) => 0,
            (false, true) => 1,
            (true, false) => 2,
            (false, false) => 3,
        };
        buckets[slot].push(idx);
    }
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
            let mut rows = col().key("matrix-rows").w_full().gap(2.0);
            for idx in items.iter().take(80) {
                let task = &s.task_refs[*idx];
                let id = task.id;
                rows = rows.child(
                    row()
                        .key(format!("matrix-task-{id}"))
                        .w_full()
                        .h(28.0)
                        .px(SPACE_SM)
                        .gap(SPACE_MD)
                        .center_y()
                        .radius(RADIUS)
                        .hover(widgets::row_hover_fill(p))
                        .on_press(move |s: &mut State| s.open_detail(id))
                        .child(widgets::checkbox(
                            p,
                            format!("matrix-check-{id}"),
                            false,
                            format!("完成 {}", &*task.title),
                            None,
                            move |s: &mut State| s.toggle_complete(id),
                        ))
                        .child(
                            text(&*task.title)
                                .font(theme::style(theme::TEXT_XS))
                                .color(p.ink)
                                .grow(1.0)
                                .truncate(),
                        ),
                );
            }
            line = line.child(
                col()
                    .key(format!("matrix-cell-{slot}"))
                    .grow(1.0)
                    .h(320.0)
                    .gap(SPACE_SM)
                    .padding(SPACE_LG)
                    .radius(RADIUS_CARD)
                    .border(1.0, p.stroke)
                    .fill(p.card())
                    .child(
                        row()
                            .gap(SPACE_SM)
                            .center_y()
                            .child(el().size(7.0, 7.0).radius(3.5).fill(color))
                            .child(
                                text(label)
                                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                                    .color(p.ink)
                                    .grow(1.0),
                            )
                            .child(
                                text(items.len().to_string())
                                    .font(theme::style(theme::TEXT_CAPTION))
                                    .color(p.faint),
                            ),
                    )
                    .child(
                        col()
                            .key("matrix-scroll")
                            .grow(1.0)
                            .min_h(0.0)
                            .scroll(rune::ScrollSpec::default())
                            .scroll_bar_styled(widgets::scroll_style(p))
                            .child(rows),
                    ),
            );
        }
        grid = grid.child(line);
    }

    widgets::card(p)
        .key("matrix-card")
        .grow(1.0)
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
                .scroll_bar_styled(widgets::scroll_style(p))
                .child(grid),
        )
}
