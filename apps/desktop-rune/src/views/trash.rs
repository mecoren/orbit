//! 回收站页：对齐 GPUI `app/trash_view.rs`（固定 44 行、多选/Shift 区间、
//! 批量恢复/彻底删除、刷新与过期清理、5s 撤销窗）。
//!
//! 彻底删除是唯一物理 DELETE 路径（ADR 0005 延迟提交边界）。

use chrono::Local;
use rune::{El, GrowthSpec, col, el, row, text};

use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ActionKind};

/// 回收站行高固定 44（不随密度档变化；GPUI `trash_view.rs` 同口径）。
const TRASH_ROW_HEIGHT: f32 = 44.0;

pub fn render(s: &State, p: &Palette) -> El {
    let retention = s
        .settings_data
        .as_ref()
        .map(|data| data.trash_retention_days)
        .unwrap_or(30);
    let retention_label = if retention <= 0 {
        "永久保留（不自动清理）".to_string()
    } else {
        format!("{retention} 天后自动清理")
    };
    // 虚拟行：回收站可能积压数千行，只挂可见窗（行高固定 44）。
    let p_copy = *p;
    let rows = col()
        .key("trash-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.trash.len(),
            TRASH_ROW_HEIGHT,
            |s: &State, i| {
                s.trash
                    .get(i)
                    .map(|task| format!("trash-{}", task.id).into())
                    .unwrap_or("trash-row".into())
            },
            move |s: &State, i| trash_row(s, &p_copy, i, retention),
        )
        .virtual_overscan(0.75, 0.35)
        .virtual_rows_version(trash_version(s))
        .on_visible_rows(|s: &mut State, range| {
            let next = (range.start, range.end);
            // 与列表/表格同口径：可见窗变化 ≤1 行不请求重跑，防分数像素抖动自旋。
            let delta = next.0.abs_diff(s.trash_visible.0) + next.1.abs_diff(s.trash_visible.1);
            s.trash_visible = next;
            if delta > 1 {
                s.virtual_thumb_drag.is_none()
            } else {
                false
            }
        });

    let mut header = row()
        .key("trash-header")
        .w_full()
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(
            el().center()
                .child(rune::icon(&icons::TRASH, 16.0).color(p.danger)),
        )
        .child(
            text("回收站")
                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                .color(p.ink),
        )
        .child(widgets::count_pill(p, s.trash.len()))
        .child(
            text(retention_label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(el().grow(1.0))
        .child(widgets::action_button_kind(
            p,
            "trash-refresh",
            "刷新",
            ActionKind::Ghost,
            |s: &mut State| s.refresh_trash(),
        ));
    if retention > 0 {
        header = header.child(widgets::action_button_kind(
            p,
            "trash-clean-expired",
            "清理已过期",
            ActionKind::Ghost,
            |s: &mut State| s.ask_trash_purge_expired(),
        ));
    }
    if !s.trash.is_empty() {
        header = header.child(widgets::action_button_kind(
            p,
            "trash-purge-all",
            "清空回收站",
            ActionKind::DangerGhost,
            |s: &mut State| s.ask_trash_purge_all(),
        ));
    }

    let batch_bar = if s.trash_selected.is_empty() {
        None
    } else {
        let count = s.trash_selected.len();
        Some(
            row()
                .key("trash-batch")
                .w_full()
                .px(SPACE_LG)
                .py(6.0)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .fill(widgets::selection_fill(p))
                .child(
                    text(format!("已选 {count} 项"))
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink),
                )
                .child(el().grow(1.0))
                .child(widgets::action_button_sized(
                    p,
                    "trash-restore-selected",
                    "恢复选中",
                    ActionKind::Ghost,
                    26.0,
                    |s: &mut State| s.ask_trash_restore_selected(),
                ))
                .child(widgets::action_button_sized(
                    p,
                    "trash-purge-selected",
                    "彻底删除",
                    ActionKind::DangerGhost,
                    26.0,
                    |s: &mut State| s.ask_trash_purge_selected(),
                ))
                .child(widgets::action_button_sized(
                    p,
                    "trash-clear-selected",
                    "取消",
                    ActionKind::Ghost,
                    26.0,
                    |s: &mut State| s.clear_trash_selected(),
                )),
        )
    };

    let body = if s.trash.is_empty() {
        col()
            .key("trash-empty")
            .grow(1.0)
            .center()
            .child(widgets::empty_state(
                p,
                &icons::TRASH,
                "回收站是空的",
                "删除的任务会先来到这里，保留期内可以随时恢复。",
            ))
    } else {
        let total = s.trash.len();
        let (offset, max, viewport, thumb) = s.virtual_scroll_metrics(2, total, TRASH_ROW_HEIGHT);
        let top = if max > 0.0 {
            offset / max * (viewport - thumb)
        } else {
            0.0
        };
        let mut body = col()
            .key("trash-scroll-wrap")
            .grow(1.0)
            .min_h(0.0)
            .clip_rounded(0.0)
            .child(
                col()
                    .key("trash-scroll")
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(rune::ScrollSpec::default())
                    .child(rows),
            );
        // 虚拟列表自绘 4px 拇指（与清单/表格同口径；常显、可拖）。
        if max > 0.0 {
            body = body.child(
                col()
                    .key("trash-scroll-overlay")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .items_end()
                    .child(
                        col()
                            .w(8.0)
                            .h_full()
                            .items_end()
                            .child(el().w(4.0).h(top))
                            .child(
                            el().key("trash-scroll-thumb")
                                .w(4.0)
                                .h(thumb)
                                .radius(2.0)
                                .fill(p.scroll_thumb)
                                .hover(p.scroll_thumb_hover)
                                .on_drag(
                                    move |s: &mut State,
                                          drag: &mut rune::Drag,
                                          tx: &mut rune::Tx| {
                                        match drag.phase {
                                            rune::Phase::Down => s.begin_virtual_thumb_drag(
                                                2,
                                                s.virtual_scroll_metrics(
                                                    2,
                                                    total,
                                                    TRASH_ROW_HEIGHT,
                                                )
                                                .0,
                                            ),
                                            rune::Phase::Up => s.end_virtual_thumb_drag(),
                                            _ => s.apply_virtual_thumb_drag(
                                                2,
                                                drag.dy,
                                                tx,
                                                "trash-scroll",
                                                total,
                                                TRASH_ROW_HEIGHT,
                                            ),
                                        }
                                    },
                                ),
                        ),
                    ),
            );
        }
        body
    };

    let mut card = widgets::card(p)
        .key("trash-card")
        .grow(1.0)
        .h_full()
        .child(header);
    if let Some(batch_bar) = batch_bar {
        card = card.child(batch_bar);
    }
    col()
        .key("trash-page")
        .w_full()
        .h_full()
        .padding(SPACE_LG)
        .child(card.child(body))
}

fn trash_version(s: &State) -> u64 {
    s.trash_gen
}

fn trash_row(s: &State, p: &Palette, i: usize, retention: i64) -> El {
    let Some(task) = s.trash.get(i) else {
        return el();
    };
    let id = task.id;
    let now = Local::now().timestamp_millis();
    let expires = crate::logic::trash_expires_label(task.deleted_at, retention, now);
    let expired = retention > 0
        && task
            .deleted_at
            .is_some_and(|at| at < now - retention * 86_400_000);
    let selected = s.trash_selected.contains(&id);
    row()
        .key(format!("trash-{id}"))
        .w_full()
        .h(TRASH_ROW_HEIGHT)
        .px(SPACE_LG)
        .gap(10.0)
        .center_y()
        .fill(if selected {
            widgets::selection_fill(p)
        } else {
            widgets::NONE
        })
        .hover(widgets::row_hover_fill(p))
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(
            row().w(24.0).center_y().child(
                widgets::checkbox(
                    p,
                    format!("trash-check-{id}"),
                    selected,
                    format!("选择 {}", task.title),
                    Some(p.accent),
                    move |s: &mut State| s.toggle_trash_selected(id),
                )
                .on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
                    s.toggle_trash_selected_shift(id)
                }),
            ),
        )
        .child(
            text(&task.title)
                .font(theme::style(theme::TEXT_UI))
                .color(p.muted)
                .grow(1.0)
                .truncate()
                .help(task.title.clone()),
        )
        .child(
            text(expires)
                .w(150.0)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(if expired { p.danger } else { p.faint }),
        )
        .child(widgets::action_button_sized(
            p,
            format!("trash-restore-{id}"),
            "恢复",
            ActionKind::Ghost,
            28.0,
            move |s: &mut State| s.ask_trash_restore(id),
        ))
        .child(widgets::action_button_sized(
            p,
            format!("trash-purge-{id}"),
            "彻底删除",
            ActionKind::DangerGhost,
            28.0,
            move |s: &mut State| s.ask_trash_purge(id),
        ))
}
