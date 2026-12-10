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
    let indices: Vec<usize> = s
        .rows
        .iter()
        .filter_map(|r| match r {
            logic::ListRow::Task(i) => Some(*i),
            _ => None,
        })
        .collect();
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
        );

    widgets::card(p)
        .key("table-card")
        .grow(1.0)
        .h_full()
        .child(
            row()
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
                )
                .child(head_cell(p, "截止", 78.0))
                .child(head_cell(p, "优先级", 92.0))
                .child(head_cell(p, "项目", 96.0))
                .child(head_cell(p, "时长", 58.0))
                .child(el().grow(1.0)),
        )
        .child(
            col()
                .key("table-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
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
    let (due_text, overdue) = logic::due_label(task.due, today);
    let project = task.project.and_then(|pid| {
        s.snapshot
            .as_ref()?
            .projects
            .iter()
            .find(|proj| proj.id == pid)
    });
    let selected = s.selected == Some(id);
    let done = task.done;

    row()
        .key(format!("table-row-{id}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(SPACE_LG)
        .center_y()
        .fill(if selected {
            widgets::selection_fill(p)
        } else {
            NONE
        })
        .hover(widgets::row_hover_fill(p))
        .on_press(move |s: &mut State| s.open_detail(id))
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
        )
        .child(
            el().w(78.0).px(SPACE_TEN).child(
                text(due_text)
                    .font(theme::TEXT_XS)
                    .color(if overdue { p.danger } else { p.muted }),
            ),
        )
        .child(
            row()
                .w(92.0)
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
        )
        .child(
            el().w(96.0).px(SPACE_TEN).child(
                text(
                    project
                        .map(|p| p.title.clone())
                        .unwrap_or_else(|| "—".to_string()),
                )
                .font(theme::TEXT_XS)
                .color(p.muted)
                .truncate(),
            ),
        )
        .child(
            el().w(58.0).px(SPACE_TEN).child(
                text(logic::duration_label(task.duration_minutes))
                    .font(theme::TEXT_XS)
                    .color(p.faint),
            ),
        )
        .child(el().grow(1.0))
        .child(widgets::icon_button_small(
            p,
            format!("table-fav-{id}"),
            &icons::STAR,
            "收藏",
            task.favorite,
            move |s: &mut State| s.toggle_favorite(id),
        ))
}
