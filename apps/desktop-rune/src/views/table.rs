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
    // 可见索引按 rows_gen 缓存为 Rc，逐帧不重复复制（50k ≈ 400KB/帧）。
    let indices: std::rc::Rc<[usize]> = s.visible_task_indices_rc();
    let count = indices.len();
    let key_indices = indices.clone();
    // 帧级时钟：可见行共用一次（截止文案已按快照预计算）。
    let now = logic::now_ms();
    let rows = col()
        .key("table-rows")
        .w_full()
        .gap(0.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            count,
            theme::list_row_height(),
            move |s: &State, i| {
                std::borrow::Cow::Owned(format!("t-{}", s.task_refs[key_indices[i]].id))
            },
            move |s: &State, i| table_row(s, indices[i], &palette, now),
        )
        // 固定 30 高行收紧 overscan（同列表）：少挂离屏行，切换/滚动帧更轻。
        .virtual_overscan(0.75, 0.35)
        .virtual_rows_version(s.rows_gen)
        // 惰性填充：静止窗口不安排 overscan 填充帧（滚动/输入帧补齐）。
        .on_visible_rows(|s: &mut State, range| {
            let next = (range.start, range.end);
            // 可见窗变化 ≤1 行不请求重跑（与列表同口径：分数像素抖动会形成
            // render→request_poll 自旋；拇指最多滞后一行，视觉无感）。
            let delta = next.0.abs_diff(s.table_visible.0) + next.1.abs_diff(s.table_visible.1);
            s.table_visible = next;
            if delta > 1 {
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
        // Argus 表头行内距 ROW_INSET=4（单元自身再留 CELL_PADDING=10）。
        .px(SPACE_XS)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .fill(p.card_soft())
        .child(
            // 排序摘要收进首列（原在列尾被列显隐芯片挤出可视区）。
            row()
                .w(TITLE_COL_WIDTH)
                .gap(SPACE_MD)
                .center_y()
                // 行首 checkbox 17 宽 + 间距 8：表头标题补同宽占位，与任务标题共线。
                .child(el().w(17.0))
                .child(
                    text("表格")
                        .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                        .color(p.ink),
                )
                .child(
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
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint)
                    .truncate(),
                ),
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
    // 列显隐芯片：胶囊底 + 紧凑内距，和列标题区分开（原裸文字与表头同名易读成
    // 重复列，且把尾部排序摘要挤出 1280 宽可视区）。
    let mut toggles = row().key("table-col-toggles").gap(2.0).center_y().child(
        text("列")
            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
            .color(p.faint),
    );
    for (column, label) in ["截止", "优先级", "项目", "标签", "开始", "时长"]
        .iter()
        .enumerate()
    {
        let hidden = s.table_hidden[column];
        toggles = toggles.child(
            el().key(format!("table-col-toggle-{column}"))
                .role("switch")
                .label(format!("显示{label}列"))
                .checked(!hidden)
                .focusable(true)
                .h(22.0)
                .px(SPACE_XS)
                .center()
                .radius(RADIUS_PILL)
                .border(1.0, if hidden { NONE } else { p.stroke })
                .fill(if hidden { NONE } else { p.on_card(p.hover) })
                .hover(p.hover_strong)
                .press(p.press)
                .on_press(move |s: &mut State| s.toggle_table_column(column))
                .child(
                    text(*label)
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(if hidden { p.faint } else { p.muted }),
                ),
        );
    }
    head = head.child(toggles);

    let (offset, max, viewport, thumb) =
        s.virtual_scroll_metrics(1, count, theme::list_row_height());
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
                .child(if count == 0 {
                    col()
                        .key("table-empty")
                        .w_full()
                        .h_full()
                        .center()
                        .gap(SPACE_MD)
                        .child(widgets::empty_state(
                            p,
                            &icons::INBOX,
                            "没有符合条件的任务",
                            "调整筛选条件，或用上方「新建」/快速添加创建任务。",
                        ))
                } else {
                    rows
                }),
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
                                                s.virtual_scroll_metrics(
                                                    1,
                                                    count,
                                                    theme::list_row_height(),
                                                )
                                                .0,
                                            ),
                                            rune::Phase::Up => s.end_virtual_thumb_drag(),
                                            _ => s.apply_virtual_thumb_drag(
                                                1,
                                                drag.dy,
                                                tx,
                                                "table-scroll",
                                                count,
                                                theme::list_row_height(),
                                            ),
                                        }
                                    },
                                ),
                        ),
                ),
        );
    }

    // 窄窗横向滚动（对齐 Tauri `overflow-x-auto` + `min-w-[860px]`）：表头与表体
    // 同在一张卡内一起横滚，列宽与表头/行共线不被压缩裁切；宽窗直接铺满可用宽度。
    let card = widgets::card(p).key("table-card").child(head).child(body);
    let detail_w = if s.detail_open && !s.detail_overlay_active() {
        s.detail_width + SPACE_TEN
    } else {
        0.0
    };
    let available_w = s.viewport_w - s.sidebar_effective_width() - 2.0 * SPACE_LG - detail_w;
    if available_w < TABLE_MIN_WIDTH {
        el().key("table-x-scroll")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .scroll_x()
            .child(card.w_full().min_w(TABLE_MIN_WIDTH).h_full())
    } else {
        card.grow(1.0).h_full()
    }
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
        .help(if active {
            "切换排序方向"
        } else {
            "按此列排序"
        })
        .focusable(true)
        .w(width)
        .h_full()
        .px(SPACE_TEN)
        .center_y()
        .radius(RADIUS)
        .fill(if active { p.on_card(p.hover) } else { NONE })
        .hover(p.hover)
        .press(p.press)
        .on_press(move |s: &mut State| {
            if s.table_sort == target {
                s.table_sort_desc = !s.table_sort_desc;
            } else {
                s.table_sort = target;
                s.table_sort_desc = target == crate::state::TableSort::Priority;
            }
            s.rebuild_rows();
        })
        .child(
            text(format!("{label}{suffix}"))
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(if active { p.accent } else { p.muted }),
        )
}

fn col_divider(p: &Palette, column: u8) -> El {
    el().key(format!("table-col-divider-{column}"))
        .role("separator")
        .label("调整列宽")
        .w(COL_DIVIDER_WIDTH)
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

/// 列显隐/排序控件前的宽度预留；表体行按同一宽度补位，表头与数据列才逐列共线。
const TITLE_COL_WIDTH: f32 = 280.0;
const COL_DIVIDER_WIDTH: f32 = 5.0;
/// 表格内容最小宽（标题列 280 + 六列默认宽 506 + 分隔 30 + 列显隐胶囊 ≈ 1020）；
/// 低于此宽走横向滚动，避免固定列宽把表头或数据行挤出视口。
const TABLE_MIN_WIDTH: f32 = 1020.0;

fn head_cell(p: &Palette, label: &'static str, width: f32) -> El {
    el().w(width).px(SPACE_TEN).center_y().child(
        text(label)
            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
            .color(p.faint),
    )
}

fn table_row(s: &State, idx: usize, p: &Palette, now: i64) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let due_text = &*task.due_text;
    let overdue = task.due.is_some_and(|due| due < now);
    let project = task.project.and_then(|pid| s.project_of(pid));
    let selected = s.selected == Some(id);
    let done = task.done;

    let mut r = row()
        .key(format!("table-row-{id}"))
        .w_full()
        .h(theme::list_row_height())
        // 与表头共用 ROW_INSET=4（Argus `delegate.rs`）；行用 12 会让除首列外
        // 每列右移 8px，表头与数据列不共线（2026-12-14 审计定位）。
        .px(SPACE_XS)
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
        .on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
            s.toggle_multi_shift(id)
        })
        .on_secondary_press(move |s: &mut State, press, tx: &mut rune::Tx| {
            s.open_task_menu(id, press, tx);
        })
        .child(
            row()
                .key("table-title")
                .w(TITLE_COL_WIDTH)
                .gap(SPACE_MD)
                .center_y()
                .child(
                    widgets::checkbox(
                        p,
                        format!("table-check-{id}"),
                        done,
                        format!("完成 {}", &*task.title),
                        None,
                        move |s: &mut State| s.toggle_complete(id),
                    )
                    .on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
                        s.toggle_multi_shift(id)
                    }),
                )
                .child(
                    text(&*task.title)
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(if done { p.faint } else { p.ink })
                        .grow(1.0)
                        .truncate()
                        .help((*task.title).to_string()),
                ),
        );
    if !s.table_hidden[0] {
        r = r
            .child(
                el().w(s.table_widths[0]).px(SPACE_TEN).child(
                    text(due_text)
                        .font(theme::style(theme::TEXT_XS))
                        .color(if overdue { p.danger } else { p.muted }),
                ),
            )
            .child(el().w(COL_DIVIDER_WIDTH));
    }
    if !s.table_hidden[1] {
        r = r
            .child(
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
                            .font(theme::style(theme::TEXT_XS))
                            .color(p.muted),
                    ),
            )
            .child(el().w(COL_DIVIDER_WIDTH));
    }
    if !s.table_hidden[2] {
        r = r
            .child(
                el().w(s.table_widths[2]).px(SPACE_TEN).child(
                    text(
                        project
                            .map(|p| p.title.clone())
                            .unwrap_or_else(|| "—".to_string()),
                    )
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.muted)
                    .truncate(),
                ),
            )
            .child(el().w(COL_DIVIDER_WIDTH));
    }
    if !s.table_hidden[3] {
        let mut chips = row()
            .w(s.table_widths[3])
            .px(SPACE_TEN)
            .gap(SPACE_XS)
            .center_y();
        let (label_ids, labels) = s
            .snapshot
            .as_ref()
            .map(|snap| {
                let ids = snap.task_label_ids(id);
                let labels: Vec<&orbit_core::models::business::TodoLabel> =
                    snap.task_labels_for(id).take(2).collect();
                (ids, labels)
            })
            .unwrap_or((&[], Vec::new()));
        for label in labels {
            chips = chips.child(
                text(label.title.clone())
                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                    .color(p.muted)
                    .fill(p.on_card(p.hover))
                    .h(CHIP_HEIGHT)
                    .px(SPACE_SM)
                    .center()
                    .radius(RADIUS_PILL)
                    .truncate(),
            );
        }
        if label_ids.len() > 2 {
            chips = chips.child(
                text(format!("+{}", label_ids.len() - 2))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            );
        }
        if label_ids.is_empty() {
            chips = chips.child(text("—").font(theme::style(theme::TEXT_XS)).color(p.faint));
        }
        r = r.child(chips).child(el().w(COL_DIVIDER_WIDTH));
    }
    if !s.table_hidden[4] {
        let start = s
            .snapshot
            .as_ref()
            .and_then(|snap| snap.tasks.get(task.idx))
            .and_then(|task| task.start_date)
            .map(logic::format_local_datetime)
            .unwrap_or_else(|| "—".to_string());
        r = r
            .child(
                el().w(s.table_widths[4]).px(SPACE_TEN).child(
                    text(start)
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.faint)
                        .truncate(),
                ),
            )
            .child(el().w(COL_DIVIDER_WIDTH));
    }
    if !s.table_hidden[5] {
        r = r
            .child(
                el().w(s.table_widths[5]).px(SPACE_TEN).child(
                    text(logic::duration_label(task.duration_minutes))
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.faint),
                ),
            )
            .child(el().w(COL_DIVIDER_WIDTH));
    }
    r.child(el().grow(1.0))
        // 行尾动作列（与列表行同位同序）：我的一天 → 收藏。
        .child(widgets::icon_button_small(
            s,
            p,
            format!("table-myday-{id}"),
            &icons::SUN_MEDIUM,
            "我的一天",
            task.my_day_today,
            move |s: &mut State| s.toggle_my_day(id),
        ))
        .child(widgets::icon_button_small(
            s,
            p,
            format!("table-fav-{id}"),
            &icons::STAR,
            "收藏",
            task.favorite,
            move |s: &mut State| s.toggle_favorite(id),
        ))
}
