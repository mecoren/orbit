//! 表格视图：扁平任务行 + 表头（34）+ 行 30；标题/截止/优先级/项目/时长。
//!
//! 列宽照 GPUI `views/table.rs`：标题 flex、截止 78、优先级 92、项目 96、时长 58。

use rune::{El, GrowthSpec, ScrollSpec, col, el, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

pub fn render(s: &State, p: &Palette) -> El {
    let palette = *p;
    // 表格消费过滤后的可见任务集（不含列表分组折叠，PAR-19）。
    let mut indices = s.visible_task_indices();
    sort_indices(s, &mut indices);
    let count = indices.len();
    let rows = col()
        .key("table-rows")
        .w_full()
        .gap(0.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            count,
            ROW_HEIGHT,
            {
                let indices = indices.clone();
                move |s: &State, i| {
                    std::borrow::Cow::Owned(format!("t-{}", s.task_refs[indices[i]].id))
                }
            },
            move |s: &State, i| table_row(s, indices[i], &palette),
        )
        .on_visible_rows(|s: &mut State, range| {
            let next = (range.start, range.end);
            if s.table_visible != next {
                s.table_visible = next;
                // 拇指拖拽期间不额外请求视图重跑（指针事件每帧自带一次）。
                s.virtual_thumb_drag.is_none()
            } else {
                false
            }
        });

    let mut head = row()
        .key("table-head")
        .w_full()
        .h(TABLE_HEADER_HEIGHT)
        .px(SPACE_LG)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(
            text("表格")
                .font(theme::TEXT_UI_SEMIBOLD)
                .color(p.ink)
                .w(320.0),
        );
    if !s.table_hidden[0] {
        head = head
            .child(head_button(
                p,
                "due",
                "截止",
                s.table_widths[0],
                crate::state::TableSort::Due,
                s,
            ))
            .child(col_divider(p, 0));
    }
    if !s.table_hidden[1] {
        head = head
            .child(head_button(
                p,
                "priority",
                "优先级",
                s.table_widths[1],
                crate::state::TableSort::Priority,
                s,
            ))
            .child(col_divider(p, 1));
    }
    if !s.table_hidden[2] {
        head = head
            .child(head_cell(p, "项目", s.table_widths[2]))
            .child(col_divider(p, 2));
    }
    if !s.table_hidden[3] {
        head = head
            .child(head_cell(p, "标签", s.table_widths[3]))
            .child(col_divider(p, 3));
    }
    if !s.table_hidden[4] {
        head = head
            .child(head_cell(p, "开始", s.table_widths[4]))
            .child(col_divider(p, 4));
    }
    if !s.table_hidden[5] {
        head = head
            .child(head_cell(p, "时长", s.table_widths[5]))
            .child(col_divider(p, 5));
    }
    head = head.child(el().grow(1.0));
    for (column, label) in ["截止", "优先级", "项目", "标签", "开始", "时长"]
        .iter()
        .enumerate()
    {
        let hidden = s.table_hidden[column];
        head = head.child(
            el().key(format!("table-col-toggle-{column}"))
                .role("switch")
                .label(format!("显示{label}列"))
                .checked(!hidden)
                .focusable(true)
                .h(22.0)
                .px(SPACE_SM)
                .center()
                .radius(RADIUS)
                .fill(if hidden { NONE } else { p.control })
                .hover(p.hover)
                .on_press(move |s: &mut State| s.toggle_table_column(column))
                .child(text(*label).font(theme::TEXT_CAPTION).color(if hidden {
                    p.faint
                } else {
                    p.muted
                })),
        );
    }
    head = head.child(
        text(format!(
            "排序：{}{}",
            s.table_sort.label(),
            if s.table_sort == crate::state::TableSort::Manual {
                ""
            } else if s.table_sort_desc {
                " ↓"
            } else {
                " ↑"
            }
        ))
        .font(theme::TEXT_CAPTION)
        .color(p.faint)
        .pl(SPACE_MD),
    );

    let (offset, max, viewport, thumb) = s.virtual_scroll_metrics(1, count, ROW_HEIGHT);
    let top = if max > 0.0 {
        offset / max * (viewport - thumb)
    } else {
        0.0
    };
    let mut body = col()
        .key("table-scroll-wrap")
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .child(
            col()
                .key("table-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        );
    if max > 0.0 {
        body = body.child(
            // 外层 col（交叉轴 = 水平）才能把拇指靠右；见清单视图同注释。
            col()
                .key("table-scroll-overlay")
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
                            el().key("table-scroll-thumb")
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
                                                1,
                                                s.virtual_scroll_metrics(1, count, ROW_HEIGHT).0,
                                            ),
                                            rune::Phase::Up => s.end_virtual_thumb_drag(),
                                            _ => s.apply_virtual_thumb_drag(
                                                1,
                                                drag.dy,
                                                tx,
                                                "table-scroll",
                                                count,
                                                ROW_HEIGHT,
                                            ),
                                        }
                                    },
                                ),
                        ),
                ),
        );
    }

    widgets::card(p)
        .key("table-card")
        .grow(1.0)
        .h_full()
        .child(head)
        .child(body)
}

fn head_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    width: f32,
    target: crate::state::TableSort,
    s: &State,
) -> El {
    let active = s.table_sort == target;
    let suffix = if active {
        if s.table_sort_desc { " ↓" } else { " ↑" }
    } else {
        ""
    };
    el().key(format!("table-sort-{key}"))
        .role("button")
        .label(label)
        .help("按此列排序")
        .focusable(true)
        .w(width)
        .h_full()
        .px(SPACE_TEN)
        .center_y()
        .radius(RADIUS)
        .hover(p.hover)
        .on_press(move |s: &mut State| {
            if s.table_sort == target {
                s.table_sort_desc = !s.table_sort_desc;
            } else {
                s.table_sort = target;
                s.table_sort_desc = target == crate::state::TableSort::Priority;
            }
        })
        .child(
            text(format!("{label}{suffix}"))
                .font(theme::TEXT_XS)
                .color(if active { p.accent } else { p.muted }),
        )
}

fn col_divider(p: &Palette, column: u8) -> El {
    el().key(format!("table-col-divider-{column}"))
        .role("separator")
        .label("调整列宽")
        .w(5.0)
        .h_full()
        .cursor(rune::Cursor::ResizeColumn)
        .hover(p.hover)
        .on_drag_start(move |s: &mut State, _: &mut rune::Tx| s.begin_table_resize(column))
        .on_drag(
            move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                s.apply_table_resize(column, drag.dx);
            },
        )
        .child(el().w(1.0).h_full().fill(p.stroke))
}

fn head_cell(p: &Palette, label: &'static str, width: f32) -> El {
    el().w(width)
        .px(SPACE_TEN)
        .child(text(label).font(theme::TEXT_XS).color(p.muted))
}

fn table_row(s: &State, idx: usize, p: &Palette) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let today = logic::local_today_zero();
    let (due_text, overdue) = logic::due_label(task.due, today, logic::now_ms());
    let project = task.project.and_then(|pid| {
        s.snapshot
            .as_ref()?
            .projects
            .iter()
            .find(|proj| proj.id == pid)
    });
    let selected = s.selected == Some(id);
    let done = task.done;

    let mut r = row()
        .key(format!("table-row-{id}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE_LG)
        .center_y()
        .fill(if s.multi.contains(&id) || selected {
            widgets::selection_fill(p)
        } else {
            NONE
        })
        .hover(widgets::row_hover_fill(p))
        .on_press(move |s: &mut State| {
            if s.multi_mode {
                s.toggle_multi(id);
            } else {
                s.open_detail(id);
            }
        })
        .on_secondary_press(move |s: &mut State, press, tx: &mut rune::Tx| {
            s.open_task_menu(id, press, tx);
        })
        .child(
            row()
                .key("table-title")
                .w(320.0)
                .gap(SPACE_MD)
                .center_y()
                .child(widgets::checkbox(
                    p,
                    format!("table-check-{id}"),
                    done,
                    format!("完成 {}", task.title),
                    None,
                    move |s: &mut State| s.toggle_complete(id),
                ))
                .child(
                    text(task.title.clone())
                        .font(theme::TEXT_SMALL)
                        .color(if done { p.faint } else { p.ink })
                        .grow(1.0)
                        .truncate(),
                ),
        );
    if !s.table_hidden[0] {
        r = r.child(
            el().w(s.table_widths[0]).px(SPACE_TEN).child(
                text(due_text)
                    .font(theme::TEXT_XS)
                    .color(if overdue { p.danger } else { p.muted }),
            ),
        );
    }
    if !s.table_hidden[1] {
        r = r.child(
            row()
                .w(s.table_widths[1])
                .px(SPACE_TEN)
                .gap(SPACE_SM)
                .center_y()
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(p.priority(task.priority)),
                )
                .child(
                    text(logic::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize])
                        .font(theme::TEXT_XS)
                        .color(p.muted),
                ),
        );
    }
    if !s.table_hidden[2] {
        r = r.child(
            el().w(s.table_widths[2]).px(SPACE_TEN).child(
                text(
                    project
                        .map(|p| p.title.clone())
                        .unwrap_or_else(|| "—".to_string()),
                )
                .font(theme::TEXT_XS)
                .color(p.muted)
                .truncate(),
            ),
        );
    }
    if !s.table_hidden[3] {
        let mut chips = row()
            .w(s.table_widths[3])
            .px(SPACE_TEN)
            .gap(SPACE_XS)
            .center_y();
        let labels = s
            .snapshot
            .as_ref()
            .and_then(|snap| snap.task_labels.get(&id))
            .map(|labels| labels.as_slice())
            .unwrap_or(&[]);
        for label in labels.iter().take(2) {
            chips = chips.child(
                text(label.title.clone())
                    .font(theme::TEXT_CAPTION)
                    .color(p.muted)
                    .fill(p.hover)
                    .px(SPACE_XS)
                    .radius(RADIUS)
                    .truncate(),
            );
        }
        if labels.len() > 2 {
            chips = chips.child(
                text(format!("+{}", labels.len() - 2))
                    .font(theme::TEXT_CAPTION)
                    .color(p.faint),
            );
        }
        if labels.is_empty() {
            chips = chips.child(text("—").font(theme::TEXT_XS).color(p.faint));
        }
        r = r.child(chips);
    }
    if !s.table_hidden[4] {
        let start = s
            .snapshot
            .as_ref()
            .and_then(|snap| snap.tasks.get(task.idx))
            .and_then(|task| task.start_date)
            .map(logic::format_local_datetime)
            .unwrap_or_else(|| "—".to_string());
        r = r.child(
            el().w(s.table_widths[4])
                .px(SPACE_TEN)
                .child(text(start).font(theme::TEXT_XS).color(p.faint).truncate()),
        );
    }
    if !s.table_hidden[5] {
        r = r.child(
            el().w(s.table_widths[5]).px(SPACE_TEN).child(
                text(logic::duration_label(task.duration_minutes))
                    .font(theme::TEXT_XS)
                    .color(p.faint),
            ),
        );
    }
    r.child(el().grow(1.0)).child(widgets::icon_button_small(
        p,
        format!("table-fav-{id}"),
        &icons::STAR,
        "收藏",
        task.favorite,
        move |s: &mut State| s.toggle_favorite(id),
    ))
}

fn sort_indices(s: &State, indices: &mut [usize]) {
    use crate::state::TableSort;
    match s.table_sort {
        TableSort::Manual => indices.sort_by(|a, b| {
            s.task_refs[*a]
                .position
                .partial_cmp(&s.task_refs[*b].position)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(s.task_refs[*a].id.cmp(&s.task_refs[*b].id))
        }),
        TableSort::Due => indices.sort_by(|a, b| {
            let da = s.task_refs[*a].due;
            let db = s.task_refs[*b].due;
            let ord = match (da, db) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            };
            apply_dir(ord, s.table_sort_desc)
        }),
        TableSort::Priority => indices.sort_by(|a, b| {
            let ord = s.task_refs[*a]
                .priority
                .cmp(&s.task_refs[*b].priority)
                .then(s.task_refs[*a].id.cmp(&s.task_refs[*b].id));
            apply_dir(ord, s.table_sort_desc)
        }),
        TableSort::Title => indices.sort_by(|a, b| {
            let ord = s.task_refs[*a]
                .title
                .to_lowercase()
                .cmp(&s.task_refs[*b].title.to_lowercase());
            apply_dir(ord, s.table_sort_desc)
        }),
    }
}

fn apply_dir(ord: std::cmp::Ordering, desc: bool) -> std::cmp::Ordering {
    if desc { ord.reverse() } else { ord }
}
