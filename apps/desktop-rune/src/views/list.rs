//! 列表视图：卡头（标题/计数/快速添加）+ 分组虚拟行。
//!
//! 几何照 GPUI `app.rs`：行高 30、列宽 `[勾选 26 | 标题 flex | 截止 120 |
//! 优先级 92 | 项目 118 | 行尾 48]`；分组头 30，逾期底 `danger@8%`、
//! 其余 `accent@8%`。

use std::borrow::Cow;

use rune::{Color, El, GrowthSpec, ScrollSpec, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::logic::{self, HeaderKind, ListRow};
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

/// 列表卡最小宽（卡头标题/计数/已完成 + 400 宽快速添加条 ≈ 600）；更窄（900 最小窗
/// 且详情抽屉展开）走横向滚动，避免固定列宽把卡头或行挤出视口。
const LIST_CARD_MIN_WIDTH: f32 = 600.0;

pub fn render(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let mut card = widgets::card(p)
        .key("todo-card")
        .h_full()
        .child(card_header(s, p, kit));
    // 命中单次装载上限（`SNAPSHOT_TASK_LIMIT`）：明确告知列表不完整，收窄范围后自动消失。
    if s.snapshot.as_ref().is_some_and(|snap| snap.tasks_truncated) {
        card = card.child(
            row()
                .key("todo-truncated")
                .w_full()
                .min_h(26.0)
                .px(SPACE_LG)
                .py(SPACE_XS)
                .gap(SPACE_SM)
                .center_y()
                .fill(theme::mix(p.warn, p.background, 0.9))
                .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                .child(icon(&icons::TRIANGLE_ALERT, 14.0).color(p.warn))
                .child(
                    text(format!(
                        "任务数超过单次加载上限 {} 条，当前列表不完整——请用搜索、项目或快捷视图收窄范围",
                        crate::service::SNAPSHOT_TASK_LIMIT
                    ))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.warn),
                ),
        );
    }
    if let Some(chips) = quick_add_chips(s, p) {
        card = card.child(chips);
    }
    card = card.child(column_header(p)).child(if s.rows.is_empty() {
        col()
            .key("todo-empty")
            .grow(1.0)
            .min_h(0.0)
            .center()
            .gap(SPACE_MD)
            .child(widgets::empty_state(
                p,
                &icons::INBOX,
                "没有符合条件的任务",
                "用上方输入框快速添加，或点「新建」填写日期、标签等字段。",
            ))
            .child(
                el().key("todo-empty-create")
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
            )
    } else {
        list_body(s, p)
    });
    // 宽窗直接铺满可用宽（避免 scroll_x 内容按自然宽收缩、右侧留空白）；仅当可用宽
    // 小于卡片最小宽（900 最小窗 + 详情展开）才包横向滚动承接。
    let detail_w = if s.detail_open {
        s.detail_width + SPACE_TEN
    } else {
        0.0
    };
    let available_w = s.viewport_w - s.sidebar_effective_width() - 2.0 * SPACE_LG - detail_w;
    if available_w < LIST_CARD_MIN_WIDTH {
        el().key("list-x-scroll")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .scroll_x()
            .child(card.w_full().min_w(LIST_CARD_MIN_WIDTH).h_full())
    } else {
        card.grow(1.0).shrink().min_w(0.0).h_full()
    }
}

/// 快速添加解析 chips：空白文本不显示；每枚可点取消（改词后自动重现）。
fn quick_add_chips(s: &State, p: &Palette) -> Option<El> {
    let chips = s.qa_chips();
    if chips.is_empty() {
        return None;
    }
    let mut bar = row()
        .key("qa-chips")
        .w_full()
        .h(24.0)
        .px(SPACE_LG)
        .gap(SPACE_XS)
        .center_y();
    for (key, label) in chips {
        let pressed = key.clone();
        bar = bar.child(
            row()
                .key(format!("qa-chip-{key}"))
                .role("button")
                .label(format!("取消 {label}"))
                .help("取消此项")
                .focusable(true)
                .h(CHIP_HEIGHT)
                .px(SPACE_SM)
                .gap(SPACE_XS)
                .center_y()
                .radius(RADIUS_PILL)
                .fill(p.accent_soft())
                .hover(p.accent_on_control())
                .press(p.press)
                .on_press(move |s: &mut State| s.dismiss_qa_chip(pressed.clone()))
                .child(
                    text(label)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.accent),
                )
                .child(icon(&icons::X, 10.0).color(p.accent)),
        );
    }
    Some(bar)
}

/// 快加工具钮（22×22，选中态 accent_soft 底 + 主题色图标）。
fn qa_tool(
    p: &Palette,
    key: &'static str,
    ic: &'static rune::Icon,
    name: &'static str,
    active: bool,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .size(22.0, 22.0)
        .center()
        .radius(RADIUS)
        .fill(if active { p.accent_soft() } else { NONE })
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(icon(ic, 14.0).color(if active { p.accent } else { p.muted }))
}

/// 快速添加条（列表卡头 / 看板·日历·表格·矩阵底部共用同一组件，状态走 `quick_add`）。
pub fn quick_add_bar(s: &State, p: &Palette, kit: &Kit) -> El {
    row()
        .key("quick-add")
        .w(400.0)
        .min_w(220.0)
        .shrink()
        .h(CONTROL_HEIGHT)
        .pl(SPACE_MD)
        .pr(SPACE_XS)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS)
        .border(
            1.0,
            if s.quick_add.focused {
                Color {
                    a: 0.55,
                    ..p.accent
                }
            } else {
                p.stroke
            },
        )
        .fill(if s.quick_add.focused {
            p.layer_strong
        } else {
            p.control
        })
        .child(icon(&icons::PLUS, ICON_SM).color(p.faint))
        .child(
            // TextInput 的 width(None) 是「铺满父宽」；必须包一层 grow 容器吃掉剩余
            // 宽度，否则 100% 基准会把右侧四工具与 Enter 键帽挤出 400 宽输入条。
            el().grow(1.0).min_w(0.0).child(
                TextInput::new(&s.quick_add)
                    .placeholder("添加任务，回车创建…")
                    .plain()
                    .width(None)
                    .height(24.0)
                    .on_edit(|s: &mut State| &mut s.quick_add)
                    .on_submit(|s: &mut State, _| s.submit_quick_add())
                    .build(kit)
                    .key("quick-add-input"),
            ),
        )
        .child(qa_tool(
            p,
            "qa-due",
            &icons::CALENDAR,
            "截止日期",
            s.qa_due.is_some(),
            |s: &mut State, tx: &mut rune::Tx| s.open_qa_due_menu(tx),
        ))
        .child(qa_tool(
            p,
            "qa-reminder",
            &icons::BELL,
            "提醒",
            s.qa_reminder.is_some(),
            |s: &mut State, tx: &mut rune::Tx| s.open_qa_reminder_menu(tx),
        ))
        .child(qa_tool(
            p,
            "qa-priority",
            &icons::CHECK,
            "优先级",
            s.qa_priority.is_some(),
            |s: &mut State, tx: &mut rune::Tx| s.open_qa_priority_menu(tx),
        ))
        .child(qa_tool(
            p,
            "qa-project",
            &icons::FOLDER,
            "项目",
            s.qa_project_effective().is_some(),
            |s: &mut State, tx: &mut rune::Tx| s.open_qa_project_menu(tx),
        ))
        .child(if s.quick_add.text.trim().is_empty() {
            widgets::kbd(p, "Enter")
        } else {
            el().key("quick-add-submit")
                .role("button")
                .label("添加任务")
                .help("添加任务（Enter）")
                .focusable(true)
                .h(22.0)
                .px(SPACE_MD)
                .center()
                .radius(RADIUS_PILL)
                .fill(p.accent)
                .hover(p.accent)
                .press(p.press)
                .on_press(|s: &mut State| s.submit_quick_add())
                .child(
                    text("添加")
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(p.on_accent),
                )
        })
}

fn card_header(s: &State, p: &Palette, kit: &Kit) -> El {
    let count = s.visible_task_count();
    let completed = s.completed_in_view();
    let tail = quick_add_bar(s, p, kit);
    let mut header = row()
        .key("card-header")
        .w_full()
        .min_w(0.0)
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
        .child(
            el().shrink().min_w(0.0).child(
                text(s.view_title())
                    .font(theme::style(theme::TEXT_UI_SEMIBOLD))
                    .color(p.ink)
                    .truncate(),
            ),
        )
        .child(widgets::count_pill(p, count))
        .child(
            el().shrink().min_w(0.0).child(
                text(format!("已完成 {completed}"))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint)
                    .truncate(),
            ),
        )
        .child(el().grow(1.0));
    header = header.child(tail);
    // 完成进度线（Tauri 工具栏底缘同款）：既有未完成又有已完成时出现，2px 主题色
    // 贴卡头底缘、宽度 = 完成占比；全完成/全未完成不画。
    if completed > 0 && completed < count {
        header = header.child(
            el().absolute(0.0, 38.0)
                .w_frac(completed as f32 / count as f32)
                .h(2.0)
                .fill(p.accent)
                .a11y_hidden(),
        );
    }
    header
}

/// 跨视图批量操作条（列表/表格/看板/矩阵共用；多选态显示）。
pub fn batch_bar(s: &State, p: &Palette) -> Option<El> {
    if !s.multi_mode {
        return None;
    }
    // 动态标签：全部已完成 → 「未完成/移回待办」；全部已收藏 → 「取消收藏」；
    // 全部已在我的一天 → 「移出我的一天」（Tauri 列工具条同口径 + 批量我的一天可逆）。
    let all_done = s.multi_all_done();
    let all_favorite = s.multi_all_favorite();
    let all_my_day = s.multi_all_my_day();
    let bar = row()
        .key("batch-bar")
        .w_full()
        .h(PAGE_ACTION_HEIGHT)
        .px(SPACE_LG)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .child(widgets::soft_chip(
            p,
            format!("已选 {}", s.multi.len()),
            p.accent,
        ))
        .child(batch_button(
            p,
            "batch-complete",
            if all_done { "未完成" } else { "完成" },
            move |s: &mut State| {
                if all_done {
                    s.batch_uncomplete();
                } else {
                    s.batch_complete();
                }
            },
        ))
        .child(batch_button(
            p,
            "batch-status",
            if all_done {
                "移回待办"
            } else {
                "移入进行中"
            },
            |s: &mut State| s.batch_toggle_status(),
        ))
        .child(batch_button(
            p,
            "batch-myday",
            if all_my_day {
                "移出我的一天"
            } else {
                "我的一天"
            },
            |s: &mut State| s.batch_my_day(),
        ))
        .child(batch_button(
            p,
            "batch-favorite",
            if all_favorite {
                "取消收藏"
            } else {
                "收藏"
            },
            move |s: &mut State| s.batch_favorite(!all_favorite),
        ))
        .child(batch_button_tx(
            p,
            "batch-priority-btn",
            "优先级",
            |s: &mut State, tx: &mut rune::Tx| s.open_batch_priority_menu(tx),
        ))
        .child(batch_button_tx(
            p,
            "batch-due-btn",
            "改期",
            |s: &mut State, tx: &mut rune::Tx| s.open_batch_due_menu(tx),
        ))
        .child(batch_button_tx(
            p,
            "batch-project-btn",
            "移动项目",
            |s: &mut State, tx: &mut rune::Tx| s.open_batch_project_menu(tx),
        ))
        .child(batch_button(
            p,
            "batch-labels",
            "标签",
            |s: &mut State| s.open_batch_labels(),
        ))
        .child(batch_button(
            p,
            "batch-delete",
            "删除",
            |s: &mut State| s.batch_delete(),
        ))
        .child(batch_button(
            p,
            "batch-cancel",
            "取消",
            |s: &mut State| s.clear_multi(),
        ));
    Some(bar)
}

/// 列头：与行同列宽（勾选 26 / 标题 flex / 截止 120 / 优先级 92 / 项目 118 /
/// 行尾 48），高 34、px 10、底边 1px，与 GPUI `cards.rs::column_header` 同版式。
fn column_header(p: &Palette) -> El {
    let cell = |label: &'static str, width: f32| {
        el().w(width).child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(p.faint)
                .truncate(),
        )
    };
    row()
        .key("list-column-header")
        .w_full()
        .min_w(0.0)
        .h(TABLE_HEADER_HEIGHT)
        .px(CELL_PADDING)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .fill(p.card_soft())
        .child(el().w(26.0))
        .child(
            el().grow(1.0).min_w(0.0).child(
                text("任务名称")
                    .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                    .color(p.faint)
                    .truncate(),
            ),
        )
        .child(cell("截止", 120.0))
        .child(cell("优先级", 92.0))
        .child(cell("项目", 118.0))
        .child(el().w(48.0))
}

fn list_body(s: &State, p: &Palette) -> El {
    let p = *p;
    // 帧级时钟：可见行共用一次当前毫秒（截止文案已按快照预计算）。
    let now = logic::now_ms();
    let rows = col()
        .key("list-rows")
        .w_full()
        .min_w(0.0)
        .gap(0.0)
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.rows.len(),
            ROW_HEIGHT,
            |s: &State, i| row_key(s, i),
            move |s: &State, i| build_row(s, i, &p, now),
        )
        // 行表未变时跳过全行 key 重算（50k 下每次 view 提交省 5 万次 format）。
        // 默认 overscan 2 屏（共 5 屏行）对固定 30 高行过宽：收紧到 ±0.75 屏，
        // 减少离屏行挂载与切换视图/滚动帧的构建/绘制开销。
        .virtual_overscan(0.75, 0.35)
        .virtual_rows_version(s.rows_gen)
        // 惰性填充：首帧只挂视口 + 少量护栏，离屏 overscan 在滚动/输入帧补齐，
        // 不安排空闲填充帧（50k 静止窗口不再周期自唤醒）。
        .on_visible_rows(|s: &mut State, range| {
            let next = (range.start, range.end);
            // 可见窗变化 ≤1 行时不请求重跑：50k 逾期分组下虚拟窗在分数像素上
            // 可能逐帧抖动一行，旧逻辑会形成「render → request_poll → render」
            // 自旋（表现为空闲 CPU ~100%）。拇指最多滞后一行，视觉无感。
            let delta = next.0.abs_diff(s.list_visible.0) + next.1.abs_diff(s.list_visible.1);
            s.list_visible = next;
            if delta > 1 {
                // 拇指拖拽期间：指针事件本身每帧都会重跑视图，这里不再额外请求一次
                // （2×20k 大跨跳时省掉半帧视图成本）；滚轮/程序滚动仍需同帧重跑。
                s.virtual_thumb_drag.is_none()
            } else {
                false
            }
        });
    let total = s.rows.len();
    let (offset, max, viewport, thumb) = s.virtual_scroll_metrics(0, total, ROW_HEIGHT);
    let top = if max > 0.0 {
        offset / max * (viewport - thumb)
    } else {
        0.0
    };
    let mut body = col()
        .key("list-scroll-wrap")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .clip_rounded(0.0)
        .child(
            col()
                .key("list-scroll")
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        );
    // 虚拟列表自绘拇指（4px，常显；拖拽经 scroll_to_y 同帧落位）：
    // rune-kit ScrollBar 的 wrap 会打断 virtual_rows 的 scroll 祖先识别，
    // 故用纯 overlay + on_visible_rows 的可见窗几何。
    if max > 0.0 {
        body = body.child(
            // 外层必须是 col（交叉轴 = 水平）才能把拇指靠右；`el()` 默认横向布局，
            // items_end 会变成纵向贴底（曾把拇指画到列表左缘）。
            col()
                .key("list-scroll-overlay")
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
                            el().key("list-scroll-thumb")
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
                                                0,
                                                s.virtual_scroll_metrics(0, total, ROW_HEIGHT).0,
                                            ),
                                            rune::Phase::Up => s.end_virtual_thumb_drag(),
                                            _ => s.apply_virtual_thumb_drag(
                                                0,
                                                drag.dy,
                                                tx,
                                                "list-scroll",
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
}

fn row_key<'a>(s: &'a State, i: usize) -> Cow<'a, str> {
    match &s.rows[i] {
        ListRow::Header(header) => Cow::Borrowed(header.key.as_str()),
        ListRow::Task(idx) => Cow::Owned(format!("task-{}", s.task_refs[*idx].id)),
    }
}

/// 图标姿态指纹（行内动作钮 hover 一次性动效参与记忆化版本）。
fn pose_hash(pose: Option<crate::icon_motion::Pose>) -> u32 {
    let Some(pose) = pose else {
        return 0;
    };
    let mut hash = 0u32;
    for value in pose.matrix() {
        hash = hash.wrapping_mul(31).wrapping_add(value.to_bits());
    }
    hash
}

/// 列表行记忆化版本：覆盖行渲染读取的全部可变输入（数据代际 / 调色板 / 字阶 /
/// 选中与多选态 / 分钟桶内时钟（逾期与提醒 fired）/ 行动作图标动效姿态）。
fn row_version(
    s: &State,
    task: &crate::logic::TaskRef,
    p: &Palette,
    now: i64,
) -> impl std::hash::Hash {
    let id = task.id;
    (
        s.rows_gen,
        s.snapshot_gen,
        theme::palette_key(p),
        theme::font_scale().to_bits(),
        theme::font_weight_level(),
        s.selected == Some(id),
        s.multi.contains(&id),
        now.div_euclid(5_000),
        pose_hash(s.icon_pose(&format!("myday-{id}"))),
        pose_hash(s.icon_pose(&format!("fav-{id}"))),
    )
}

fn build_row(s: &State, i: usize, p: &Palette, now: i64) -> El {
    match &s.rows[i] {
        ListRow::Header(header) => {
            // 静态分组头：切视图/弹层动画期间同一 rows_gen 内复用上一帧子树。
            let header = header.as_ref();
            let key = &header.key;
            let title = &header.title;
            let count = header.count;
            let kind = header.kind;
            if kind == HeaderKind::DoneDay {
                // Logbook 完成日头：非交互日头（勾 + 今日胶囊 + N 条 + 分隔线），
                // 与 Tauri `logbook-view.tsx` / GPUI `logbook_day_header` 同版式。
                return rune::memo(
                    format!("list-head-{key}"),
                    (
                        s.rows_gen,
                        s.snapshot_gen,
                        theme::palette_key(p),
                        theme::font_scale().to_bits(),
                        theme::font_weight_level(),
                    ),
                    || done_day_header(p, key, title, count),
                );
            }
            let collapsed = s.collapsed.contains(key);
            let version = (
                s.rows_gen,
                s.snapshot_gen,
                theme::palette_key(p),
                theme::font_scale().to_bits(),
                theme::font_weight_level(),
                collapsed,
            );
            rune::memo(format!("list-head-{key}"), version, || {
                header_row(p, key, title, count, kind, collapsed)
            })
        }
        ListRow::Task(idx) => {
            let task = &s.task_refs[*idx];
            let version = row_version(s, task, p, now);
            // 视图切换分段滑块动画期间每帧重建整棵树：行内容未变时直接复用缓存子树
            // （只重排/重绘，不重跑 build_row），交互 update p95 压回 8ms 内。
            rune::memo(format!("list-row-{}", task.id), version, || {
                task_row(s, *idx, p, now)
            })
        }
    }
}

fn done_day_header(p: &Palette, key: &str, title: &str, count: usize) -> El {
    let is_today = title == "今天";
    let tag = row()
        .h(20.0)
        .px(6.0)
        .radius(RADIUS)
        .center_y()
        .fill(if is_today { p.accent } else { NONE })
        .child(
            text(title.to_string())
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(if is_today { p.on_accent } else { p.muted }),
        );
    row()
        .key(format!("header-{key}"))
        .role("text")
        .label(format!("{title} · {count} 条"))
        .w_full()
        .h(GROUP_HEADER_HEIGHT)
        .px(CELL_PADDING)
        .gap(SPACE_MD)
        .center_y()
        .child(icon(&icons::CIRCLE_CHECK, ICON_SM).color(p.ok))
        .child(tag)
        .child(
            text(format!("{count} 条"))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(el().grow(1.0).h(1.0).fill(p.stroke))
}

fn header_row(
    p: &Palette,
    key: &str,
    title: &str,
    count: usize,
    kind: HeaderKind,
    collapsed: bool,
) -> El {
    let danger = kind == HeaderKind::Overdue;
    let base = if danger { p.danger } else { p.accent };
    let bg = p.on_card(Color { a: 0.08, ..base });
    let hover = p.on_card(Color { a: 0.12, ..base });
    let key_owned = key.to_string();
    let mut head = row()
        .key(format!("header-{key}"))
        .role("button")
        .label(format!("{} 分组（{} 项）", title, count))
        .help(if collapsed {
            "展开分组"
        } else {
            "折叠分组"
        })
        .focusable(true)
        .w_full()
        .h(GROUP_HEADER_HEIGHT)
        .px(CELL_PADDING)
        .gap(SPACE_MD)
        .center_y()
        .fill(bg)
        .hover(hover)
        .press(p.press)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .on_press(move |s: &mut State| s.toggle_group(&key_owned))
        .child(
            icon(
                if collapsed {
                    &icons::CHEVRON_RIGHT
                } else {
                    &icons::CHEVRON_DOWN
                },
                ICON_XS,
            )
            .color(if danger { p.danger } else { p.accent }),
        )
        .child(
            el().size(7.0, 7.0)
                .radius(3.5)
                .fill(if danger { p.danger } else { p.accent }),
        )
        .child(
            text(title.to_string())
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(if danger { p.danger } else { p.accent }),
        )
        .child(
            text(count.to_string())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(el().grow(1.0));
    if danger {
        // 逾期处置条「顺延」：今天 / 明天两档（点选即执行，不折叠分组）。
        head = head.child(
            el().key("group-rollover")
                .role("button")
                .focusable(true)
                .label("顺延")
                .help("顺延逾期任务")
                .h(24.0)
                .px(SPACE_MD)
                .gap(SPACE_XS)
                .center_y()
                .radius(RADIUS)
                .hover(Color {
                    a: 0.10,
                    ..p.danger
                })
                .press(p.press)
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_rollover_menu(tx))
                .child(icon(&icons::CALENDAR_CLOCK, 12.0).color(p.danger))
                .child(
                    text("顺延")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.danger),
                ),
        );
    }
    head
}

fn task_row(s: &State, idx: usize, p: &Palette, now: i64) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let done = task.done;
    let due_text = &*task.due_text;
    let overdue = task.due.is_some_and(|due| due < now);
    let title_color = if done { p.faint } else { p.ink };
    let selected = s.selected == Some(id);

    let mut title_cell = row()
        .key("title-cell")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(SPACE_MD)
        .center_y()
        .pr(SPACE_MD);
    let mut title_text = text(&*task.title)
        .font(theme::style(theme::TEXT_SMALL))
        .color(title_color)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .truncate()
        .help((*task.title).to_string());
    if done {
        title_text = title_text.strike(0, task.title.len(), None);
    }
    title_cell = title_cell.child(title_text);
    if overdue && !done {
        title_cell = title_cell.child(widgets::soft_chip(p, "已逾期", p.danger));
    }
    if let Some(snap) = s.snapshot.as_ref() {
        let label_ids = snap.task_label_ids(id);
        for (i, label) in snap.task_labels_for(id).take(2).enumerate() {
            title_cell = title_cell.child(
                row()
                    .key(format!("label-{i}"))
                    .h(CHIP_HEIGHT)
                    .px(SPACE_MD)
                    .gap(SPACE_XS)
                    .center_y()
                    .min_w(0.0)
                    .shrink()
                    .radius(RADIUS_PILL)
                    .fill(p.on_card(p.hover))
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(parse_hex(&label.hex_color, p.accent)),
                    )
                    .child(
                        text(label.title.clone())
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(p.muted)
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
        if label_ids.len() > 2 {
            title_cell = title_cell.child(
                text(format!("+{}", label_ids.len() - 2))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            );
        }
    }

    // 行内元信息（GPUI task_row 同序）：描述/重复/提醒/关联/进度/时长。
    let meta_icon = |ic: &'static rune::Icon| icon(ic, 11.0).color(p.faint);
    if task.has_description {
        title_cell = title_cell.child(meta_icon(&icons::ALIGN_LEFT));
    }
    if task.repeat_mode != 0 {
        title_cell = title_cell.child(meta_icon(&icons::REFRESH_CW));
    }
    if let Some(snap) = &s.snapshot {
        if let Some((remind_at, fired)) = s.display_reminder(id, now, task.done) {
            let color = if fired { p.danger } else { p.faint };
            title_cell = title_cell.child(
                row()
                    .key(format!("reminder-{id}"))
                    .gap(2.0)
                    .center_y()
                    .min_w(0.0)
                    .shrink()
                    .help(if fired {
                        format!("提醒已到期（{}）", logic::format_hm(remind_at))
                    } else {
                        format!("提醒 {}", logic::format_hm(remind_at))
                    })
                    .child(icon(&icons::BELL, 11.0).color(color))
                    .child(
                        text(logic::format_hm(remind_at))
                            .font(theme::style(theme::TEXT_MICRO))
                            .color(color)
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
        if let Some(count) = snap.relation_counts.get(&id) {
            title_cell = title_cell.child(
                row()
                    .key(format!("relation-{id}"))
                    .gap(2.0)
                    .center_y()
                    .min_w(0.0)
                    .help(format!("关联任务 {count} 个"))
                    .child(meta_icon(&icons::LINK))
                    .child(
                        text(count.to_string())
                            .font(theme::style(theme::TEXT_MICRO))
                            .color(p.faint)
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    ),
            );
        } else if snap.relation_task_ids.contains(&id) {
            title_cell = title_cell.child(meta_icon(&icons::LINK));
        }
    }
    if task.percent_done > 0.0 && task.percent_done < 100.0 {
        title_cell = title_cell.child(
            text(format!("{:.0}%", task.percent_done))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
                .min_w(0.0)
                .shrink()
                .truncate(),
        );
    }
    if task.duration_minutes.is_some() {
        title_cell = title_cell.child(
            text(logic::duration_label(task.duration_minutes))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint)
                .min_w(0.0)
                .shrink()
                .truncate(),
        );
    }

    let project = task.project.and_then(|pid| s.project_of(pid));

    let mut r = row()
        .key(format!("task-{id}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(CELL_PADDING)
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
        .on_drag(
            move |s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                if drag.phase == rune::Phase::Up {
                    if drag.cancelled() {
                        s.drag_task = None;
                        s.drag_steps = 0;
                    } else {
                        s.commit_task_drag(id, s.drag_steps);
                    }
                } else {
                    s.drag_task_by(id, drag.dy);
                }
            },
        )
        .child(
            row().key("check-cell").w(26.0).center_y().child(
                widgets::checkbox(
                    p,
                    format!("check-{id}"),
                    done,
                    format!("完成 {}", &*task.title),
                    if overdue { Some(p.danger) } else { None },
                    move |s: &mut State| s.toggle_complete(id),
                )
                .on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
                    s.toggle_multi_shift(id)
                }),
            ),
        )
        .child(title_cell);

    // 截止 120 / 优先级 92 / 项目 118
    r = r.child(
        row()
            .key("due-cell")
            .w(120.0)
            .gap(SPACE_XS)
            .center_y()
            .child(
                text(due_text)
                    .font(theme::style(theme::TEXT_XS))
                    .color(if done {
                        p.faint
                    } else if overdue {
                        p.danger
                    } else {
                        p.muted
                    }),
            ),
    );
    let priority = task.priority.clamp(0, 5) as usize;
    r = r.child(
        row()
            .key("priority-cell")
            .w(92.0)
            .gap(SPACE_SM)
            .center_y()
            .child(
                el().size(6.0, 6.0)
                    .radius(3.0)
                    .fill(p.priority(task.priority)),
            )
            .child(
                text(logic::PRIORITY_LABELS[priority])
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.muted),
            ),
    );
    let (project_name, project_color) = match project {
        Some(proj) => (proj.title.clone(), parse_hex(&proj.hex_color, p.accent)),
        None => ("—".to_string(), p.faint),
    };
    r = r.child(
        row()
            .key("project-cell")
            .w(118.0)
            .gap(SPACE_SM)
            .center_y()
            .child(if project.is_some() {
                icon(&icons::FOLDER, ICON_XS).color(project_color)
            } else {
                el().size(1.0, 1.0)
            })
            .child(
                text(project_name)
                    .font(theme::style(theme::TEXT_XS))
                    .color(if project.is_some() { p.muted } else { p.faint })
                    .truncate(),
            ),
    );

    let my_day = task.my_day_today;
    r = r.child(
        row()
            .key("row-actions")
            .w(48.0)
            .gap(0.0)
            .center_y()
            .justify_end()
            .child(row_action(
                s,
                p,
                format!("myday-{id}"),
                &icons::SUN_MEDIUM,
                "我的一天",
                my_day,
                if my_day { p.warn } else { p.faint },
                move |s: &mut State| s.toggle_my_day(id),
            ))
            .child(row_action(
                s,
                p,
                format!("fav-{id}"),
                &icons::STAR,
                "收藏",
                task.favorite,
                if task.favorite { p.fav } else { p.faint },
                move |s: &mut State| s.toggle_favorite(id),
            )),
    );
    r
}

// 列表行动作原语：状态/调色板/键/图标/文案/选中/颜色/动作。
#[allow(clippy::too_many_arguments)]
fn row_action(
    state: &State,
    p: &Palette,
    key: String,
    ic: &'static rune::Icon,
    name: &'static str,
    active: bool,
    color: Color,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let fg = if active { color } else { p.faint };
    let glyph = match state.icon_pose(&key) {
        Some(pose) => icon(ic, ICON_SM).color(fg).transform_matrix(pose.matrix()),
        None => icon(ic, ICON_SM).color(fg).group_scale(1.12),
    };
    el().key(key.clone())
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .size(24.0, 24.0)
        .radius(RADIUS)
        .center()
        .hover(p.hover)
        .press(p.press)
        .hover_group()
        .on_hover_change(widgets::icon_hover_play(key))
        .on_press(on_press)
        .child(glyph)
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

fn batch_button_tx(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    on_press: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .label(label)
        .h(24.0)
        .px(SPACE_MD)
        .min_w(0.0)
        .shrink()
        .center()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted)
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
}

fn batch_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .label(label)
        .h(24.0)
        .px(SPACE_MD)
        .min_w(0.0)
        .shrink()
        .center()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted)
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
}
