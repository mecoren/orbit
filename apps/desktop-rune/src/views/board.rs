//! 看板视图：按项目分列（列宽 248、列距 10、板内边距 12、卡距 8）。
//!
//! 每列最多 60 张卡（与 GPUI 窗口化口径一致）；卡片点击打开右侧详情。

use rune::{Color, El, col, el, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

const COLUMN_WIDTH: f32 = 248.0;
const MAX_CARDS: usize = 60;

pub fn render(s: &State, p: &Palette) -> El {
    let Some(snap) = &s.snapshot else {
        return empty(p);
    };
    let today = logic::local_today_zero();
    let today_end = logic::day_start(today) + 86_400_000;

    let mut columns = row()
        .key("board-columns")
        .h_full()
        .gap(SPACE_TEN)
        .padding(SPACE_LG);

    type BoardColumn = (i64, Option<i64>, String, Color, Vec<usize>);
    let mut groups: Vec<BoardColumn> = Vec::new();
    for (i, proj) in snap.projects.iter().enumerate() {
        groups.push((
            i as i64,
            Some(proj.id),
            proj.title.clone(),
            parse_hex(&proj.hex_color, p.accent),
            Vec::new(),
        ));
    }
    let ungrouped_idx = groups.len();
    groups.push((
        ungrouped_idx as i64,
        None,
        "未分组".to_string(),
        p.faint,
        Vec::new(),
    ));

    for (idx, task) in s.task_refs.iter().enumerate() {
        if task.done {
            continue;
        }
        let slot = task
            .project
            .and_then(|pid| groups.iter().position(|g| g.1 == Some(pid)))
            .unwrap_or(ungrouped_idx);
        if groups.get(slot).is_some() {
            groups[slot].4.push(idx);
        }
    }

    for (key, _, title, color, items) in groups {
        if items.is_empty() && key as usize != ungrouped_idx {
            continue;
        }
        let mut cards = col()
            .key(format!("board-col-body-{key}"))
            .w_full()
            .gap(SPACE_MD);
        for idx in items.iter().take(MAX_CARDS) {
            let task = &s.task_refs[*idx];
            cards = cards.child(board_card(s, p, task, today_end));
        }
        if items.len() > MAX_CARDS {
            cards = cards.child(
                text(format!("还有 {} 条 · 在列表查看", items.len() - MAX_CARDS))
                    .font(theme::TEXT_MICRO)
                    .color(p.accent),
            );
        }
        columns = columns.child(
            col()
                .key(format!("board-col-{key}"))
                .w(COLUMN_WIDTH)
                .h_full()
                .gap(SPACE_MD)
                .child(
                    row()
                        .gap(SPACE_SM)
                        .center_y()
                        .child(el().size(7.0, 7.0).radius(3.5).fill(color))
                        .child(
                            text(title)
                                .font(theme::TEXT_SMALL_MEDIUM)
                                .color(p.ink)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            text(items.len().to_string())
                                .font(theme::TEXT_CAPTION)
                                .color(p.faint),
                        ),
                )
                .child(
                    col()
                        .key("board-cards-scroll")
                        .grow(1.0)
                        .min_h(0.0)
                        .gap(SPACE_MD)
                        .scroll(rune::ScrollSpec::default())
                        .child(cards),
                ),
        );
    }

    widgets::card(p)
        .key("board-card")
        .grow(1.0)
        .h_full()
        .child(
            row()
                .key("board-header")
                .w_full()
                .h(40.0)
                .px(SPACE_LG)
                .gap(SPACE_MD)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
                .child(text("看板").font(theme::TEXT_UI_SEMIBOLD).color(p.ink))
                .child(text("按项目").font(theme::TEXT_CAPTION).color(p.faint))
                .child(el().grow(1.0)),
        )
        .child(
            col()
                .key("board-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll_x()
                .child(columns),
        )
}

fn board_card(s: &State, p: &Palette, task: &logic::TaskRef, today_end: i64) -> El {
    let id = task.id;
    let (due_text, overdue) = logic::due_label(task.due, logic::local_today_zero());
    let _ = today_end;
    let labels = s
        .snapshot
        .as_ref()
        .and_then(|snap| snap.task_labels.get(&id));
    let mut meta = row().key("card-meta").gap(SPACE_SM).center_y();
    if let Some(labels) = labels {
        for (i, label) in labels.iter().take(2).enumerate() {
            meta = meta.child(
                row()
                    .key(format!("card-label-{i}"))
                    .gap(SPACE_XS)
                    .center_y()
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(parse_hex(&label.hex_color, p.accent)),
                    )
                    .child(
                        text(label.title.clone())
                            .font(theme::TEXT_CAPTION)
                            .color(p.muted),
                    ),
            );
        }
    }
    meta = meta.child(el().grow(1.0)).child(
        el().px(SPACE_SM)
            .py(2.0)
            .radius(RADIUS)
            .fill(if overdue {
                Color {
                    a: 0.10,
                    ..p.danger
                }
            } else {
                NONE
            })
            .child(text(due_text).font(theme::TEXT_CAPTION).color(if overdue {
                p.danger
            } else {
                p.muted
            })),
    );
    col()
        .key(format!("board-card-{id}"))
        .w_full()
        .gap(SPACE_SM)
        .padding(SPACE_TEN)
        .radius(RADIUS_CARD)
        .border(1.0, p.stroke)
        .fill(p.card())
        .hover(p.hover)
        .on_press(move |s: &mut State| s.open_detail(id))
        .child(
            row()
                .gap(SPACE_MD)
                .center_y()
                .child(
                    text(task.title.clone())
                        .font(theme::TEXT_XS)
                        .color(p.ink)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(logic::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize])
                        .font(theme::TEXT_MICRO)
                        .color(p.priority(task.priority)),
                ),
        )
        .child(meta)
}

fn empty(p: &Palette) -> El {
    col()
        .key("board-empty")
        .w_full()
        .h_full()
        .px(SPACE_LG)
        .py(SPACE_LG)
        .child(
            widgets::card(p)
                .grow(1.0)
                .center()
                .child(widgets::empty_state(
                    p,
                    &icons::COLUMNS_3,
                    "还没有任务",
                    "创建任务并设置项目后，看板会按项目分列。",
                )),
        )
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
