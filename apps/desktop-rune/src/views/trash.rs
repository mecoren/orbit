//! 回收站：软删任务列表（行 30）、恢复/彻底删除、清空（二次确认）。
//!
//! 彻底删除是唯一物理 DELETE 路径（ADR 0005 延迟提交边界）。

use chrono::{Local, TimeZone};
use rune::{El, GrowthSpec, col, el, row, text};

use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets;

pub fn render(s: &State, p: &Palette) -> El {
    let retention = s
        .settings_data
        .as_ref()
        .map(|data| data.trash_retention_days)
        .unwrap_or(30);
    // 虚拟行：回收站可能积压数千行，只挂可见窗（行高 30）。
    let p_copy = *p;
    let rows = col()
        .key("trash-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.trash.len(),
            ROW_HEIGHT,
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

    let purge_expired_disabled = retention <= 0 || s.trash.is_empty();
    let purge_expired = if purge_expired_disabled {
        action_disabled(p, "purge-expired", "清理过期")
    } else {
        action(
            p,
            "purge-expired",
            if s.trash_purge_expired_confirm {
                "确认清理"
            } else {
                "清理过期"
            },
            |s: &mut State| {
                if s.trash_purge_expired_confirm {
                    s.purge_expired_trash();
                } else {
                    s.trash_purge_expired_confirm = true;
                    s.trash_confirm = false;
                }
            },
        )
    };
    let header = row()
        .key("trash-header")
        .w_full()
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(el().size(8.0, 8.0).radius(4.0).fill(p.danger))
        .child(
            text("回收站")
                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                .color(p.ink),
        )
        .child(widgets::count_pill(p, s.trash.len()))
        .child(
            text(if retention <= 0 {
                "永久保留，可在设置 - 待办中调整".to_string()
            } else {
                format!("保留 {retention} 天，可在设置 - 待办中调整")
            })
            .font(theme::style(theme::TEXT_CAPTION))
            .color(p.faint),
        )
        .child(el().grow(1.0))
        .child(purge_expired)
        .child(action_danger(
            p,
            "purge-all",
            if s.trash_confirm {
                "确认清空"
            } else {
                "清空回收站"
            },
            |s: &mut State| {
                if s.trash_confirm {
                    s.trash_confirm = false;
                    s.purge_all_trash();
                } else {
                    s.trash_confirm = true;
                    s.trash_purge_expired_confirm = false;
                }
            },
        ));

    col()
        .key("trash-page")
        .w_full()
        .h_full()
        .padding(SPACE_LG)
        .child(
            widgets::card(p)
                .key("trash-card")
                .grow(1.0)
                .h_full()
                .child(header)
                .child(if s.trash.is_empty() {
                    col()
                        .key("trash-empty")
                        .grow(1.0)
                        .center()
                        .child(widgets::empty_state(
                            p,
                            &icons::TRASH_2,
                            "回收站是空的",
                            &if retention <= 0 {
                                "删除的任务会在这里永久保留，可随时恢复。".to_string()
                            } else {
                                format!("删除的任务会在这里保留 {retention} 天，可随时恢复。")
                            },
                        ))
                } else {
                    let total = s.trash.len();
                    let (offset, max, viewport, thumb) =
                        s.virtual_scroll_metrics(2, total, ROW_HEIGHT);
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
                                                            rune::Phase::Down => s
                                                                .begin_virtual_thumb_drag(
                                                                    2,
                                                                    s.virtual_scroll_metrics(
                                                                        2,
                                                                        total,
                                                                        ROW_HEIGHT,
                                                                    )
                                                                    .0,
                                                                ),
                                                            rune::Phase::Up => {
                                                                s.end_virtual_thumb_drag()
                                                            }
                                                            _ => s.apply_virtual_thumb_drag(
                                                                2,
                                                                drag.dy,
                                                                tx,
                                                                "trash-scroll",
                                                                total,
                                                                ROW_HEIGHT,
                                                            ),
                                                        }
                                                    },
                                                ),
                                        ),
                                ),
                        );
                    }
                    body
                }),
        )
}

fn trash_version(s: &State) -> u64 {
    s.trash_gen
}

fn trash_row(s: &State, p: &Palette, i: usize, retention: i64) -> El {
    let Some(task) = s.trash.get(i) else {
        return el();
    };
    let id = task.id;
    let deleted = task
        .deleted_at
        .and_then(|ms| Local.timestamp_millis_opt(ms).single())
        .map(|d| d.format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".to_string());
    let expiry_suffix = if retention <= 0 {
        "永久保留".to_string()
    } else if let Some(deleted_at) = task.deleted_at {
        let remain = ((deleted_at + retention * 86_400_000 - Local::now().timestamp_millis())
            as f64
            / 86_400_000.0)
            .ceil() as i64;
        if remain <= 0 {
            "即将自动清除".to_string()
        } else {
            format!("{remain} 天后自动清除")
        }
    } else {
        format!("{retention} 天后自动清除")
    };
    let purge_label = if s.purge_confirm == Some(id) {
        "确认彻底删除"
    } else {
        "彻底删除"
    };
    row()
        .key(format!("trash-{id}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .hover(widgets::row_hover_fill(p))
        .border_sides(
            if i + 1 == s.trash.len() {
                [0.0; 4]
            } else {
                [0.0, 0.0, 1.0, 0.0]
            },
            p.stroke,
        )
        .child(
            text(&task.title)
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.ink)
                .grow(1.0)
                .truncate()
                .help(task.title.clone()),
        )
        .child(
            text(format!("{deleted} · {expiry_suffix}"))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(action(
            p,
            format!("restore-{id}"),
            "恢复",
            move |s: &mut State| {
                s.purge_confirm = None;
                s.restore_trash(id);
            },
        ))
        .child(action_danger(
            p,
            format!("purge-{id}"),
            purge_label,
            move |s: &mut State| {
                if s.purge_confirm == Some(id) {
                    s.purge_confirm = None;
                    s.trash_confirm = false;
                    s.purge_trash(id);
                } else {
                    s.purge_confirm = Some(id);
                    s.trash_confirm = false;
                }
            },
        ))
}

fn action(
    p: &Palette,
    key: impl Into<String>,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .h(24.0)
        .px(SPACE_MD)
        .center()
        .radius(RADIUS_PILL)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted),
        )
}

fn action_disabled(p: &Palette, key: impl Into<String>, label: &'static str) -> El {
    el().key(key.into())
        .role("button")
        .label(label)
        .h(24.0)
        .px(SPACE_MD)
        .center()
        .radius(RADIUS_PILL)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
}

fn action_danger(
    p: &Palette,
    key: impl Into<String>,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .h(24.0)
        .px(SPACE_MD)
        .center()
        .radius(RADIUS_PILL)
        .hover(if label.starts_with("确认") {
            rune::Color {
                a: 0.16,
                ..p.danger
            }
        } else {
            p.hover
        })
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        )
}
