//! 看板视图：按项目/标签/优先级/截止/状态分组（列宽 248、列距 10、卡距 8）。
//!
//! 列内卡片走 `virtual_rows` 可变高窗口化（无 60 张上限）：只挂载视口 ± 两屏内的卡，
//! 卡高按 key 实测记忆；卡片点击打开右侧详情。
//! 分组维度由页头按钮循环切换（Project → Label → Priority → Due → Status）。

use rune::{Color, El, GrowthSpec, col, el, icon, row, text};

use crate::logic;
use crate::state::{BoardGroup, State};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ScrollWithBar};

const COLUMN_WIDTH: f32 = 248.0;
/// 卡片高度估算（实测按 key 记忆后取代；首帧占位用）。
const CARD_ESTIMATE: f32 = 88.0;

thread_local! {
    /// 看板分组缓存：按 rows_gen + 分组档 + 主题（亮暗/强调色）失效。
    /// 50k 可见集逐帧全量分拣是动画帧 p95 的主要来源；缓存后每帧只遍历列内卡片。
    static BOARD_CACHE: std::cell::RefCell<Option<BoardCacheEntry>> =
        const { std::cell::RefCell::new(None) };
}

type BoardCacheEntry = (u64, u64, u8, bool, [u32; 4], std::rc::Rc<Vec<Column>>);

fn board_group_code(group: BoardGroup) -> u8 {
    match group {
        BoardGroup::Project => 0,
        BoardGroup::Label => 1,
        BoardGroup::Priority => 2,
        BoardGroup::Due => 3,
        BoardGroup::Status => 4,
    }
}

fn accent_key(p: &Palette) -> [u32; 4] {
    [
        p.accent.r.to_bits(),
        p.accent.g.to_bits(),
        p.accent.b.to_bits(),
        p.accent.a.to_bits(),
    ]
}

/// 分组结果按 (rows_gen, snapshot_gen, 分组档, 亮暗, 强调色) 缓存为 Rc；同帧多卡共享。
fn cached_groups(
    s: &State,
    snap: &crate::service::Snapshot,
    p: &Palette,
) -> std::rc::Rc<Vec<Column>> {
    let code = board_group_code(s.board_group);
    let key = accent_key(p);
    BOARD_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((generation, snapshot, group, dark, accent, groups)) = cache.as_ref()
            && *generation == s.rows_gen
            && *snapshot == s.snapshot_gen
            && *group == code
            && *dark == p.dark
            && *accent == key
        {
            return groups.clone();
        }
        let groups = std::rc::Rc::new(build_groups(s, snap, p));
        *cache = Some((
            s.rows_gen,
            s.snapshot_gen,
            code,
            p.dark,
            key,
            groups.clone(),
        ));
        groups
    })
}

struct Column {
    key: String,
    title: String,
    color: Color,
    /// 列内任务下标与 id 表在分组缓存时一次建好后走 Rc 共享，渲染期不再整列克隆。
    items: std::rc::Rc<Vec<usize>>,
    column_ids: std::rc::Rc<Vec<i64>>,
}

pub fn render(s: &State, p: &Palette) -> El {
    let Some(snap) = &s.snapshot else {
        return empty(p);
    };
    let now = logic::now_ms();
    let groups = cached_groups(s, snap, p);
    let palette = *p;
    let multi_hash = s.multi.iter().fold(0u64, |hash, id| {
        hash ^ (*id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
    });
    // 视图切换分段滑块/滚动动画期间根视图每帧重建：列容器与卡内容均未变化时复用
    // 整棵看板子树，只让父级动画推进 —— 避免每帧重建全部列/卡并重跑 memo 查表。
    let columns_version = (
        s.rows_gen,
        s.snapshot_gen,
        board_group_code(s.board_group),
        theme::palette_key(p),
        theme::font_scale().to_bits(),
        theme::font_weight_level(),
        s.selected,
        s.multi_mode,
        multi_hash,
        now.div_euclid(5_000),
    );
    let columns = rune::memo("board-columns-body", columns_version, || {
        let group_keys: std::rc::Rc<Vec<String>> =
            std::rc::Rc::new(groups.iter().map(|group| group.key.clone()).collect());
        let mut columns = row()
            .key("board-columns")
            .h_full()
            .gap(SPACE_TEN)
            .padding(SPACE_LG);

        for (column_index, group) in groups.iter().enumerate() {
            // 列内卡序（同列纵向拖拽排序用；每列一次、各卡共享 Rc；虚拟化后用全量 id 表）。
            let items = group.items.clone();
            let column_ids = group.column_ids.clone();
            let count = items.len();
            let key_items = items.clone();
            let build_items = items;
            let build_group_keys = group_keys.clone();
            let build_column_ids = column_ids.clone();
            // 空列不挂虚拟列表/滚动容器（固定空列仅占位可落卡）：少构建一棵滚动子树，
            // 看板切换动画帧更轻；居中给出轻量空态提示，避免整列空白。
            let cards_body = if count == 0 {
                col()
                    .key(format!("board-cards-empty-{}", group.key))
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
                // 列内卡表：只构建视口 ± 两屏的卡（原先 60 张硬上限取消）。
                let cards = col()
                    .key(format!("board-col-list-{}", group.key))
                    .w_full()
                    .gap(SPACE_MD)
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        count,
                        CARD_ESTIMATE,
                        move |s: &State, i| {
                            let id = key_items
                                .get(i)
                                .and_then(|idx| s.task_refs.get(*idx))
                                .map(|task| task.id)
                                .unwrap_or(0);
                            format!("board-card-{id}").into()
                        },
                        move |s: &State, i| {
                            let Some(idx) = build_items.get(i).copied() else {
                                return el();
                            };
                            let Some(task) = s.task_refs.get(idx) else {
                                return el();
                            };
                            let id = task.id;
                            // 卡片记忆化版本：数据代际 / 调色板 / 字阶 / 选中与多选 /
                            // 5s 时钟桶（逾期与提醒 fired）/ 所在列（拖拽跨列换算）。
                            let version = (
                                s.rows_gen,
                                s.snapshot_gen,
                                theme::palette_key(&palette),
                                theme::font_scale().to_bits(),
                                theme::font_weight_level(),
                                s.selected == Some(id),
                                s.multi.contains(&id),
                                now.div_euclid(5_000),
                                column_index,
                            );
                            rune::memo(format!("board-card-{id}"), version, || {
                                board_card(
                                    s,
                                    &palette,
                                    task,
                                    now,
                                    build_group_keys.clone(),
                                    column_index,
                                    build_column_ids.clone(),
                                )
                            })
                        },
                    )
                    // 默认 overscan 2 屏（共 5 屏卡）在 8-10 列看板里会挂数百张离屏卡；
                    // 收紧到 ±0.5 屏（共 2 屏）+ 0.25 边缘触发，切换动画帧/滚动更轻。
                    .virtual_overscan(0.5, 0.25)
                    .virtual_rows_version(s.rows_gen);
                col()
                    .key(format!("board-cards-scroll-{}", group.key))
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(rune::ScrollSpec::default())
                    .child(cards)
                    .scroll_with_bar(p)
            };
            columns = columns.child(
                col()
                    .key(format!("board-col-{}", group.key))
                    .w(COLUMN_WIDTH)
                    .h_full()
                    .gap(SPACE_MD)
                    .child(
                        row()
                            .key(format!("board-col-head-{}", group.key))
                            .w_full()
                            .gap(6.0)
                            .center_y()
                            .child(el().size(7.0, 7.0).radius(3.5).fill(group.color))
                            .child(
                                text(group.title.clone())
                                    .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                                    .color(p.ink)
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(
                                text(group.items.len().to_string())
                                    .key(format!("board-count-{}", group.key))
                                    .font(theme::style(theme::TEXT_TINY))
                                    .color(p.faint),
                            ),
                    )
                    .child(cards_body),
            );
        }
        columns
    });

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
                .child(
                    text("看板")
                        .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                        .color(p.ink),
                )
                .child(
                    el().key("board-group")
                        .role("button")
                        .label(format!("分组：{}", s.board_group.label()))
                        .help("切换看板分组维度")
                        .focusable(true)
                        .h(24.0)
                        .px(SPACE_MD)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(|s: &mut State| s.board_group = s.board_group.next())
                        .child(
                            text(s.board_group.label())
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.muted),
                        ),
                )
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

fn build_groups(s: &State, snap: &crate::service::Snapshot, p: &Palette) -> Vec<Column> {
    let mut groups = match s.board_group {
        BoardGroup::Project => {
            let mut groups: Vec<Column> = snap
                .projects
                .iter()
                .map(|proj| Column {
                    key: format!("project:{}", proj.id),
                    title: proj.title.clone(),
                    color: parse_hex(&proj.hex_color, p.accent),
                    items: std::rc::Rc::default(),
                    column_ids: std::rc::Rc::default(),
                })
                .collect();
            let ungrouped = groups.len();
            groups.push(Column {
                key: "project:none".to_string(),
                title: "未分组".to_string(),
                color: p.faint,
                items: std::rc::Rc::default(),
                column_ids: std::rc::Rc::default(),
            });
            // 项目 id → 列槽位：一次建表，避免每个任务线性扫项目表（O(n×P)）。
            let slots: std::collections::HashMap<i64, usize> = snap
                .projects
                .iter()
                .enumerate()
                .map(|(slot, proj)| (proj.id, slot))
                .collect();
            for &idx in s.visible_task_indices() {
                let task = &s.task_refs[idx];
                let slot = task
                    .project
                    .and_then(|pid| slots.get(&pid).copied())
                    .unwrap_or(ungrouped);
                if let Some(group) = groups.get_mut(slot) {
                    std::rc::Rc::make_mut(&mut group.items).push(idx);
                }
            }
            // 与 Tauri `kanbanColumns` 同口径：全部项目列 + 未分组列恒保留（空列可落卡）。
            groups
        }
        BoardGroup::Label => {
            let mut groups: Vec<Column> = snap
                .labels
                .iter()
                .map(|label| Column {
                    key: format!("label:{}", label.id),
                    title: label.title.clone(),
                    color: parse_hex(&label.hex_color, p.accent),
                    items: std::rc::Rc::default(),
                    column_ids: std::rc::Rc::default(),
                })
                .collect();
            let none = groups.len();
            groups.push(Column {
                key: "label:none".to_string(),
                title: "无标签".to_string(),
                color: p.faint,
                items: std::rc::Rc::default(),
                column_ids: std::rc::Rc::default(),
            });
            // 标签 id → 列槽位：一次建表，避免每个任务再扫标签表。
            let slots: std::collections::HashMap<i64, usize> = snap
                .labels
                .iter()
                .enumerate()
                .map(|(slot, label)| (label.id, slot))
                .collect();
            for &idx in s.visible_task_indices() {
                let task = &s.task_refs[idx];
                let labels = snap.task_label_index.get(&task.id);
                let slot = labels
                    .and_then(|ids| ids.iter().find_map(|id| slots.get(id).copied()))
                    .unwrap_or(none);
                if let Some(group) = groups.get_mut(slot) {
                    std::rc::Rc::make_mut(&mut group.items).push(idx);
                }
            }
            // 有任务的标签各一列 + 未贴标签兜底列恒保留（空标签列不出，同 Tauri）。
            groups.retain(|group| !group.items.is_empty() || group.key == "label:none");
            groups
        }
        BoardGroup::Priority => {
            // 与 Tauri 同口径：P5→P0 固定六列全显（空列可落卡）；已完成任务不剔除。
            let mut groups: Vec<Column> = [5usize, 4, 3, 2, 1, 0]
                .iter()
                .map(|&priority| Column {
                    key: format!("priority:{priority}"),
                    title: if priority == 0 {
                        "无优先级".to_string()
                    } else {
                        logic::PRIORITY_LABELS[priority].to_string()
                    },
                    color: p.priority(priority as i32),
                    items: std::rc::Rc::default(),
                    column_ids: std::rc::Rc::default(),
                })
                .collect();
            for &idx in s.visible_task_indices() {
                let task = &s.task_refs[idx];
                let priority = task.priority.clamp(0, 5) as usize;
                std::rc::Rc::make_mut(&mut groups[5 - priority].items).push(idx);
            }
            groups
        }
        BoardGroup::Due => {
            let today = logic::local_today_zero();
            let today_start = logic::day_start(today);
            let week_end = today_start + 7 * 86_400_000;
            let mut groups: Vec<Column> = [
                ("overdue", "已逾期"),
                ("today", "今天"),
                ("week", "本周"),
                ("later", "以后"),
                ("none", "无日期"),
            ]
            .iter()
            .map(|(key, title)| Column {
                key: format!("due:{key}"),
                title: (*title).to_string(),
                color: match *key {
                    "overdue" => p.danger,
                    "today" => p.accent,
                    _ => p.faint,
                },
                items: std::rc::Rc::default(),
                column_ids: std::rc::Rc::default(),
            })
            .collect();
            for &idx in s.visible_task_indices() {
                let task = &s.task_refs[idx];
                let slot = match task.due {
                    Some(due) if due < today_start => 0,
                    Some(due) if due < today_start + 86_400_000 => 1,
                    Some(due) if due < week_end => 2,
                    Some(_) => 3,
                    None => 4,
                };
                std::rc::Rc::make_mut(&mut groups[slot].items).push(idx);
            }
            // 五个日期桶固定全显（含空桶，同 Tauri）。
            groups
        }
        BoardGroup::Status => {
            let mut groups = vec![
                Column {
                    key: "status:pending".to_string(),
                    title: "待办".to_string(),
                    color: p.muted,
                    items: std::rc::Rc::default(),
                    column_ids: std::rc::Rc::default(),
                },
                Column {
                    key: "status:doing".to_string(),
                    title: "进行中".to_string(),
                    color: p.accent,
                    items: std::rc::Rc::default(),
                    column_ids: std::rc::Rc::default(),
                },
                Column {
                    key: "status:done".to_string(),
                    title: "已完成".to_string(),
                    color: p.ok,
                    items: std::rc::Rc::default(),
                    column_ids: std::rc::Rc::default(),
                },
            ];
            for &idx in s.visible_task_indices() {
                let task = &s.task_refs[idx];
                let slot = if task.done {
                    2
                } else if task.status.as_ref() == "doing" {
                    1
                } else {
                    0
                };
                std::rc::Rc::make_mut(&mut groups[slot].items).push(idx);
            }
            // 待办 / 进行中 / 已完成固定三列（含空列，同 Tauri）。
            groups
        }
    };
    for group in &mut groups {
        group.column_ids = std::rc::Rc::new(
            group
                .items
                .iter()
                .filter_map(|idx| s.task_refs.get(*idx).map(|task| task.id))
                .collect(),
        );
    }
    groups
}

fn board_card(
    s: &State,
    p: &Palette,
    task: &logic::TaskRef,
    now: i64,
    group_keys: std::rc::Rc<Vec<String>>,
    column_index: usize,
    column_ids: std::rc::Rc<Vec<i64>>,
) -> El {
    let id = task.id;
    let due_text = &*task.due_text;
    let overdue = task.due.is_some_and(|due| due < now);
    let label_ids = s
        .snapshot
        .as_ref()
        .map(|snap| snap.task_label_ids(id))
        .unwrap_or(&[]);

    // 标题行：勾选 + 标题 + 收藏（优先级/截止移到 meta 行，给中文标题留更多宽度）。
    let mut title_text = text(&*task.title)
        .font(theme::style(theme::TEXT_SMALL))
        .color(if task.done { p.faint } else { p.ink })
        .grow(1.0)
        .min_w(0.0)
        .truncate()
        .help((*task.title).to_string());
    if task.done {
        title_text = title_text.strike(0, task.title.len(), None);
    }

    let mut meta = row().key("card-meta").w_full().gap(SPACE_SM).center_y();
    meta = meta.child(el().grow(1.0).min_w(0.0));
    if task.percent_done > 0.0 && task.percent_done < 100.0 {
        meta = meta.child(
            text(format!("{:.0}%", task.percent_done))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        );
    }
    if let Some((remind_at, fired)) = s.display_reminder(id, now, task.done) {
        let color = if fired { p.danger } else { p.faint };
        meta = meta.child(
            row()
                .key(format!("card-reminder-{id}"))
                .gap(2.0)
                .center_y()
                .help(if fired {
                    format!("提醒已到期（{}）", logic::format_hm(remind_at))
                } else {
                    format!("提醒 {}", logic::format_hm(remind_at))
                })
                .child(icon(&icons::BELL, 11.0).color(color))
                .child(
                    text(logic::format_hm(remind_at))
                        .font(theme::style(theme::TEXT_MICRO))
                        .color(color),
                ),
        );
    }
    let priority = logic::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize];
    meta = meta.child(widgets::soft_chip(p, priority, p.priority(task.priority)));
    meta = meta.child(if overdue {
        widgets::soft_chip(p, due_text.to_string(), p.danger)
    } else {
        widgets::neutral_chip(p, due_text.to_string())
    });

    let selected = s.multi.contains(&id) || s.selected == Some(id);
    let mut card = col()
        .key(format!("board-card-{id}"))
        .w_full()
        .gap(6.0)
        .padding(SPACE_TEN)
        .radius(RADIUS_CARD_INNER)
        .border(
            1.0,
            if selected {
                Color {
                    a: 0.45,
                    ..p.accent
                }
            } else {
                p.stroke
            },
        )
        .fill(if selected {
            widgets::selection_fill(p)
        } else {
            p.card()
        })
        .hover(p.hover)
        .press_fill(p.press)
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
        .on_drag(
            move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                if drag.phase != rune::Phase::Up || drag.cancelled() {
                    return;
                }
                let step = (COLUMN_WIDTH + SPACE_TEN).max(1.0);
                let steps = (drag.dx / step).round() as i32;
                if steps != 0 {
                    let target = (column_index as i32 + steps).clamp(0, group_keys.len() as i32 - 1)
                        as usize;
                    if target == column_index {
                        return;
                    }
                    let key = group_keys[target].clone();
                    let group = s.board_group;
                    s.move_board_task(id, group, &key);
                    return;
                }
                // 同列纵向排序：manual 档下按卡高（约 88px 含间距）换算插入位。
                if s.table_sort != crate::state::TableSort::Manual {
                    return;
                }
                let row_step = 88.0;
                let y_steps = (drag.dy / row_step).round() as i32;
                if y_steps == 0 {
                    return;
                }
                let Some(current) = column_ids.iter().position(|task| *task == id) else {
                    return;
                };
                let target = (current as i32 + y_steps)
                    .clamp(0, column_ids.len().saturating_sub(1) as i32)
                    as usize;
                if target != current {
                    s.commit_board_reorder(id, &column_ids, target);
                }
            },
        )
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(SPACE_SM)
                .center_y()
                .child(widgets::checkbox(
                    p,
                    format!("board-check-{id}"),
                    task.done,
                    format!("完成 {}", &*task.title),
                    Some(p.priority(task.priority)),
                    move |s: &mut State| s.toggle_complete(id),
                ))
                .child(title_text)
                .child(
                    el().key(format!("board-fav-{id}"))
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
                        .size(22.0, 22.0)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(move |s: &mut State| s.toggle_favorite(id))
                        .child(icon(&icons::STAR, 12.0).color(if task.favorite {
                            p.fav
                        } else {
                            p.faint
                        })),
                ),
        );
    if let Some(snap) = s.snapshot.as_ref()
        && !label_ids.is_empty()
    {
        let mut label_row = row()
            .key("card-labels")
            .w_full()
            .min_w(0.0)
            .gap(SPACE_MD)
            .center_y();
        for (i, label) in snap.task_labels_for(id).take(2).enumerate() {
            label_row = label_row.child(
                row()
                    .key(format!("card-label-{i}"))
                    .min_w(0.0)
                    .gap(SPACE_XS)
                    .center_y()
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(parse_hex(&label.hex_color, p.accent)),
                    )
                    .child(
                        text(label.title.clone())
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted)
                            .truncate(),
                    ),
            );
        }
        if label_ids.len() > 2 {
            label_row = label_row.child(
                text(format!("+{}", label_ids.len() - 2))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            );
        }
        card = card.child(label_row);
    }
    card.child(meta)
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
                    "创建任务后，看板会按所选维度分列。",
                ))
                .child(
                    el().key("board-empty-create")
                        .role("button")
                        .focusable(true)
                        .label("新建任务")
                        .help("新建任务")
                        .h(CONTROL_HEIGHT)
                        .px(SPACE_XL)
                        .center()
                        .radius(RADIUS_PILL)
                        .fill(if p.dark {
                            Color {
                                a: 0.92,
                                ..p.accent
                            }
                        } else {
                            Color {
                                a: 0.86,
                                ..p.accent
                            }
                        })
                        .hover(p.accent)
                        .press(Color {
                            a: 0.90,
                            ..p.accent
                        })
                        .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_create(tx))
                        .child(
                            text("新建任务")
                                .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                                .color(p.on_accent),
                        ),
                ),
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
