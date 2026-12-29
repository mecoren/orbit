//! 表格视图（GPUI `views/table.rs` 同口径）：标题弹性列 + 5 个可选列
//! （项目 / 标签 / 开始 / 截止 / 时长）+ 160 尾部（排序菜单 + 列显隐菜单）。
//!
//! 表头高 34、行高随密度档（标准 32）；表头/行都用透明分隔（Arke 口径不另铺
//! 亮带与 1px 线）；标题列 flex_1 min_w_0，其余列固定宽（可拖宽 48–400）。

use rune::{El, GrowthSpec, ScrollSpec, col, el, icon, row, text};

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

/// 表头高（GPUI `views/table.rs::HEADER_HEIGHT`）。
const HEADER_HEIGHT: f32 = 34.0;
/// 行首勾选框尺寸（与 GPUI `CHECKBOX_SIZE` 同值）。
const CHECKBOX_SIZE: f32 = 18.0;
/// 表头首列缩进：行 px4 + 勾选框 18 + gap 8。
const TITLE_INDENT: f32 = CHECKBOX_SIZE + SPACE_MD;
/// 表头尾部操作区与表体行尾共用宽度（排序菜单 + 列显隐 + 我的一天 + 收藏）。
const TRAILING_WIDTH: f32 = 160.0;
/// 可选列：0 项目 / 1 标签 / 2 开始 / 3 截止 / 4 时长（GPUI `Column::ALL` 同序）。
pub const COLUMN_LABELS: [&str; 5] = ["项目", "标签", "开始", "截止", "时长"];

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
            theme::row_height(),
            move |s: &State, i| {
                std::borrow::Cow::Owned(format!("t-{}", s.task_refs[key_indices[i]].id))
            },
            move |s: &State, i| table_row(s, indices[i], &palette, now),
        )
        // 固定行高收紧 overscan（同列表）：少挂离屏行，切换/滚动帧更轻。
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

    let head = table_head(s, p);

    let (offset, max, viewport, thumb) = s.virtual_scroll_metrics(1, count, theme::row_height());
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
                                                    theme::row_height(),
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
                                                theme::row_height(),
                                            ),
                                        }
                                    },
                                ),
                        ),
                ),
        );
    }

    // GPUI 口径：表格始终铺满可用宽度，标题列弹性压缩（min_w_0），不包横向滚动容器。
    let card = widgets::card(p).key("table-card").child(head).child(body);
    card.grow(1.0).min_w(0.0).h_full()
}

/// 表头：标题（可排序，弹性）+ 可选列（按固定顺序，可拖宽）+ 尾部 160（排序 + 列显隐）。
fn table_head(s: &State, p: &Palette) -> El {
    let mut head = row()
        .key("table-head")
        .w_full()
        .h(HEADER_HEIGHT)
        .px(SPACE_XS)
        .center_y()
        // 极窄宽度（900 最小窗且侧栏展开时）：与 GPUI 纸面裁切口径一致，
        // 头部尾部控件贴右裁切而不越出纸面。
        .clip_x();
    head = head.child(head_sort_cell(
        p,
        "table-sort-title",
        "标题",
        None,
        logic::SortKey::Title,
        TITLE_INDENT,
        s,
    ));
    for col in 0..5 {
        if !s.table_hidden[col] {
            head = head.child(head_column_cell(s, p, col));
        }
    }
    head.child(
        row()
            .w(TRAILING_WIDTH)
            .justify_end()
            .gap(SPACE_MD)
            .center_y()
            .child(sort_select_button(s, p))
            .child(
                el().key("table-columns")
                    .role("button")
                    .label("列显隐")
                    .help("列显隐")
                    .focusable(true)
                    .size(CONTROL_SMALL, CONTROL_SMALL)
                    .radius(RADIUS)
                    .center()
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_table_columns_menu(tx))
                    .child(icon(&icons::COLUMNS_3, ICON_SM).color(p.muted)),
            ),
    )
}

/// 可排序表头格（标题列）：激活时文字 ink + MEDIUM，hover/press 有底面。
fn head_sort_cell(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    width: Option<f32>,
    target: logic::SortKey,
    indent: f32,
    s: &State,
) -> El {
    let active = s.table_sort == target;
    let suffix = if active {
        if s.table_sort_desc { " ↓" } else { " ↑" }
    } else {
        ""
    };
    let mut cell = row()
        .key(key)
        .role("button")
        .label(label)
        .help(if active {
            "切换排序方向"
        } else {
            "按此列排序"
        })
        .focusable(true)
        .h(HEADER_HEIGHT)
        .px(SPACE_TEN)
        .pl(indent.max(SPACE_TEN))
        .gap(SPACE_XS)
        .center_y()
        .radius(RADIUS_SMALL)
        .fill(if active { p.on_card(p.hover) } else { NONE })
        .hover(p.hover)
        .press(p.press)
        .on_press(move |s: &mut State| {
            if s.table_sort == target {
                s.table_sort_desc = !s.table_sort_desc;
            } else {
                s.table_sort = target;
                s.table_sort_desc = false;
            }
            s.rebuild_rows();
        })
        .child(
            text(format!("{label}{suffix}"))
                .font(theme::style(if active {
                    theme::TEXT_CAPTION_MEDIUM
                } else {
                    theme::TEXT_CAPTION
                }))
                .color(if active { p.ink } else { p.muted })
                .truncate(),
        );
    if let Some(width) = width {
        cell = cell.w(width).shrink();
    } else {
        cell = cell.grow(1.0).min_w(0.0);
    }
    cell
}

/// 可选列表头格：固定列宽、可拖宽（右缘 7px 热区），开始/截止可点击排序。
fn head_column_cell(s: &State, p: &Palette, col: usize) -> El {
    let width = s.table_widths[col];
    let label = COLUMN_LABELS[col];
    let sort = match col {
        2 => Some(logic::SortKey::Start),
        3 => Some(logic::SortKey::Due),
        _ => None,
    };
    let mut cell = row()
        .key(match col {
            2 => "table-sort-start",
            3 => "table-sort-due",
            _ => "table-col-head",
        })
        .w(width)
        .h_full()
        .px(SPACE_TEN)
        .gap(SPACE_XS)
        .center_y();
    if let Some(target) = sort {
        let active = s.table_sort == target;
        let suffix = if active {
            if s.table_sort_desc { " ↓" } else { " ↑" }
        } else {
            ""
        };
        cell = cell
            .role("button")
            .label(label)
            .help(if active {
                "切换排序方向"
            } else {
                "按此列排序"
            })
            .focusable(true)
            .radius(RADIUS_SMALL)
            .fill(if active { p.on_card(p.hover) } else { NONE })
            .hover(p.hover)
            .press(p.press)
            .on_press(move |s: &mut State| {
                if s.table_sort == target {
                    s.table_sort_desc = !s.table_sort_desc;
                } else {
                    s.table_sort = target;
                    s.table_sort_desc = false;
                }
                s.rebuild_rows();
            })
            .child(
                text(format!("{label}{suffix}"))
                    .font(theme::style(if active {
                        theme::TEXT_CAPTION_MEDIUM
                    } else {
                        theme::TEXT_CAPTION
                    }))
                    .color(if active { p.ink } else { p.muted })
                    .truncate(),
            );
    } else {
        cell = cell.child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
                .truncate(),
        );
    }
    cell.child(
        el().key(format!("table-col-resize-{col}"))
            .role("separator")
            .label("调整列宽")
            .absolute(width - 7.0, 0.0)
            .w(7.0)
            .h_full()
            .cursor(rune::Cursor::ResizeColumn)
            .hover(p.hover)
            .on_drag_start(move |s: &mut State, _: &mut rune::Tx| s.begin_table_resize(col as u8))
            .on_drag(
                move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                    s.apply_table_resize(col as u8, drag.dx);
                },
            ),
    )
}

/// 排序菜单触发钮（GPUI `table-sort-select`：当前排序 + chevron，锚定弹出菜单）。
fn sort_select_button(s: &State, p: &Palette) -> El {
    row()
        .key("table-sort-select")
        .role("button")
        .label("排序方式")
        .help("排序方式")
        .focusable(true)
        .h(CONTROL_SMALL)
        .px(SPACE_MD)
        .gap(SPACE_XS)
        .center_y()
        .radius(RADIUS)
        .fill(p.control)
        .border(1.0, p.stroke)
        .hover(p.control_hover)
        .press(p.press)
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_table_sort_menu(tx))
        .child(
            text(s.table_sort.label())
                .font(theme::style(theme::TEXT_XS))
                .color(p.muted)
                .truncate(),
        )
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(p.faint))
}

fn table_row(s: &State, idx: usize, p: &Palette, now: i64) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let due_text = &*task.due_text;
    let overdue = task.due.is_some_and(|due| due < now);
    let project = task.project.and_then(|pid| s.project_of(pid));
    let selected = s.selected == Some(id);
    let done = task.done;
    let multi = !s.multi.is_empty();
    let marked = s.multi.contains(&id);
    let check_state = if multi { marked } else { done };
    let title_color = if done { p.muted } else { p.ink };

    let mut r = row()
        .key(format!("table-row-{id}"))
        .w_full()
        .h(theme::row_height())
        // 与表头共用 ROW_INSET=4；行内列 px 10 与表头同档逐列共线。
        .px(SPACE_XS)
        .center_y()
        // 与表头同口径裁切：900 最小窗 + 展开详情时尾部固定列贴右裁切不越出纸面。
        .clip_x()
        .fill(if selected {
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
                .grow(1.0)
                .min_w(0.0)
                .gap(SPACE_MD)
                .center_y()
                .clip_x()
                .child({
                    let mut check = widgets::checkbox(
                        p,
                        format!("table-check-{id}"),
                        check_state,
                        format!("完成 {}", &*task.title),
                        if overdue { Some(p.danger) } else { None },
                        move |s: &mut State| {
                            if s.multi.is_empty() {
                                s.toggle_complete(id);
                            } else {
                                s.toggle_multi(id);
                            }
                        },
                    );
                    check = check.on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
                        s.toggle_multi_shift(id)
                    });
                    check
                })
                .child({
                    let mut title = text(&*task.title)
                        .font(theme::style(theme::TEXT_UI))
                        .color(title_color)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help((*task.title).to_string());
                    if done {
                        title = title.strike(0, task.title.len(), None);
                    }
                    title
                })
                .child(if task.percent_done > 0.0 && task.percent_done < 100.0 {
                    text(format!("{:.0}%", task.percent_done))
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.muted)
                } else {
                    el()
                }),
        );

    // 可选列：项目 / 标签 / 开始 / 截止 / 时长（与表头列宽逐列共线）。
    if !s.table_hidden[0] {
        let width = s.table_widths[0];
        let content = if let Some(project) = project {
            let color = crate::views::dialogs::parse_hex(&project.hex_color, p.muted);
            row()
                .gap(SPACE_SM)
                .center_y()
                .min_w(0.0)
                .child(icon(&icons::FOLDER, 12.0).color(color))
                .child(
                    text(project.title.clone())
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.muted)
                        .min_w(0.0)
                        .truncate(),
                )
        } else {
            row().child(
                text("未分组")
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.faint),
            )
        };
        r = r.child(
            row()
                .key("table-col-project")
                .w(width)
                .px(SPACE_TEN)
                .center_y()
                .min_w(0.0)
                .child(content),
        );
    }
    if !s.table_hidden[1] {
        let width = s.table_widths[1];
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
        let mut chips = row()
            .key("table-col-labels")
            .w(width)
            .px(SPACE_TEN)
            .gap(SPACE_XS)
            .center_y()
            .min_w(0.0)
            .clip_x();
        if labels.is_empty() {
            chips = chips.child(text("—").font(theme::style(theme::TEXT_XS)).color(p.faint));
        } else {
            for label in labels {
                chips = chips.child(
                    row()
                        .gap(3.0)
                        .center_y()
                        .min_w(0.0)
                        .child(
                            el().size(6.0, 6.0)
                                .radius(3.0)
                                .fill(crate::views::dialogs::parse_hex(&label.hex_color, p.muted)),
                        )
                        .child(
                            text(label.title.clone())
                                .font(theme::style(theme::TEXT_XS))
                                .color(p.muted)
                                .min_w(0.0)
                                .truncate(),
                        ),
                );
            }
            if label_ids.len() > 2 {
                chips = chips.child(
                    text(format!("+{}", label_ids.len() - 2))
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.faint),
                );
            }
        }
        r = r.child(chips);
    }
    if !s.table_hidden[2] {
        let width = s.table_widths[2];
        let start_text = task
            .start
            .map(logic::format_local_date)
            .unwrap_or_else(|| "—".to_string());
        r = r.child(
            el().w(width).px(SPACE_TEN).center_y().child(
                text(start_text)
                    .font(theme::style(theme::TEXT_XS))
                    .color(if task.start.is_some() {
                        p.muted
                    } else {
                        p.faint
                    })
                    .truncate(),
            ),
        );
    }
    if !s.table_hidden[3] {
        let width = s.table_widths[3];
        r = r.child(
            el().w(width).px(SPACE_TEN).center_y().child(
                text(due_text.to_string())
                    .font(theme::style(theme::TEXT_XS))
                    .color(if overdue {
                        p.danger
                    } else if done {
                        p.faint
                    } else {
                        p.muted
                    })
                    .truncate(),
            ),
        );
    }
    if !s.table_hidden[4] {
        let width = s.table_widths[4];
        r = r.child(
            el().w(width).px(SPACE_TEN).center_y().child(
                text(logic::duration_label(task.duration_minutes))
                    .font(theme::style(theme::TEXT_XS))
                    .color(if task.duration_minutes.is_some() {
                        p.muted
                    } else {
                        p.faint
                    })
                    .truncate(),
            ),
        );
    }

    // 行尾动作列（GPUI `TRAILING_WIDTH`）：我的一天 → 收藏。
    r.child(
        row()
            .w(TRAILING_WIDTH)
            .justify_end()
            .gap(SPACE_MD)
            .center_y()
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
            )),
    )
}
