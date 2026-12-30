//! 列表视图：分组虚拟行 + 底部悬浮快速添加（标题组已并入页工具行）。
//!
//! 几何照 GPUI `app/task_row.rs`：普通列表为双行留白行（行高走
//! `theme::list_row_height()` 44/56/64，标题 + 元信息两行，无列头）；Logbook
//! （已完成视图）保留列式账本行（行高 `theme::row_height()` 24/32/40 + 列头）。

use std::borrow::Cow;

use rune::{Color, El, GrowthSpec, ScrollSpec, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::logic::{self, HeaderKind, ListRow};
use crate::state::{QuickView, State};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE};

/// 列表卡最小宽（400 宽悬浮快加展开仍需留出列表可读区）；更窄（900 最小窗且详情
/// 抽屉展开）走横向滚动，避免固定列宽把行挤出视口。
const LIST_CARD_MIN_WIDTH: f32 = 600.0;
/// 悬浮快速添加：展开宽 / 收起正圆钮边长（与 GPUI 规格一致）。
const QUICK_ADD_WIDTH: f32 = 400.0;
const QUICK_ADD_COLLAPSED: f32 = 32.0;

pub fn render(s: &State, p: &Palette, dark: bool) -> El {
    // GPUI 纸面即唯一表面（`widgets::sheet`）：列表本身透明，不再在纸面里再套一层圆角卡。
    let mut card = col().key("todo-card").w_full().h_full();
    // GPUI `list_card`：今日条是卡片首子项（列表/Logbook 共用）。
    if let Some(strip) = crate::app::today_strip(s, p, dark) {
        card = card.child(strip);
    }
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
    if let Some(bar) = logbook_filter_bar(s, p) {
        card = card.child(bar);
    }
    // 列头只在 Logbook（已完成账本）显示；普通列表双行行不设列头（GPUI R71）。
    if s.quick == QuickView::Done {
        card = card.child(column_header(p));
    }
    let logbook = s.quick == QuickView::Done;
    let keyword = s.search.text.trim();
    let logbook_filters_active = s.logbook_range != 0 || s.logbook_project.is_some();
    let logbook_filtered_empty =
        logbook && logbook_filters_active && s.snapshot.as_ref().is_some_and(|snap| snap.done > 0);
    let (empty_title, empty_hint) = if logbook_filtered_empty {
        (
            "当前筛选下没有完成记录",
            "调整项目或时间范围，或清除筛选后再看看。",
        )
    } else if logbook {
        (
            "还没有完成记录",
            "完成的任务会按完成日归档在这里，形成你的完成历史",
        )
    } else if !keyword.is_empty() {
        ("没有符合条件的任务", "换个关键词，或清空搜索后再看看。")
    } else if s.quick == QuickView::Planned {
        (
            "暂无计划任务",
            "给任务加上截止日期后，会按先前 / 今天 / 明天 / 稍后归到这里",
        )
    } else {
        ("暂无任务", "点击底部「＋」输入标题，回车即可创建。")
    };
    let empty_action = if logbook_filtered_empty {
        Some(("清除筛选", false))
    } else if logbook || !keyword.is_empty() {
        None
    } else {
        Some(("新建任务", true))
    };
    card = card.child(if s.rows.is_empty() {
        let mut empty = col()
            .key("todo-empty")
            .grow(1.0)
            .min_h(0.0)
            .center()
            .gap(SPACE_MD)
            .child(widgets::empty_state(
                p,
                &icons::INBOX,
                empty_title,
                empty_hint,
            ));
        if let Some((label, create)) = empty_action {
            let mut button = el()
                .key("todo-empty-create")
                .role("button")
                .focusable(true)
                .label(label)
                .help(label)
                .h(CONTROL_HEIGHT)
                .px(SPACE_XL)
                .center()
                .radius(RADIUS);
            button = if create {
                button
                    .fill(p.accent)
                    .hover(theme::mix(p.accent, p.on_accent, 0.08))
                    .press(theme::mix(p.accent, p.on_accent, 0.14))
                    .color(p.on_accent)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_create(tx))
            } else {
                button
                    .fill(p.control)
                    .border(1.0, p.stroke)
                    .hover(p.control_hover)
                    .press(p.press)
                    .color(p.ink)
                    .on_press(|s: &mut State| s.reset_logbook_filters())
            };
            empty = empty.child(
                button.child(
                    text(label)
                        .font(theme::style(theme::TEXT_UI_MEDIUM))
                        .color(if create { p.on_accent } else { p.ink }),
                ),
            );
        }
        empty
    } else {
        list_body(s, p)
    });
    // 宽窗直接铺满可用宽（避免 scroll_x 内容按自然宽收缩、右侧留空白）；仅当可用宽
    // 小于卡片最小宽（900 最小窗 + 详情展开）才包横向滚动承接。
    let detail_w = if s.detail_open && !s.detail_overlay_active() {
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
/// 悬浮在输入条上方居中，窄窗/多 chip 自动折行不横向溢出。
fn quick_add_chips(s: &State, p: &Palette) -> Option<El> {
    let chips = s.qa_chips();
    if chips.is_empty() {
        return None;
    }
    let mut bar = row()
        .key("qa-chips")
        .w_full()
        .px(SPACE_XL)
        .gap(SPACE_XS)
        .center_y()
        .justify_center()
        .flex_wrap();
    for (key, label) in chips.iter() {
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
                    text(label.clone())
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

/// 快速添加条内容（图标 + 输入 + 四工具 + 添加钮）：由底部悬浮壳统一承载圆角/描边/材质。
pub fn quick_add_bar(s: &State, p: &Palette, kit: &Kit) -> El {
    row()
        .key("quick-add")
        .w_full()
        .h_full()
        .min_w(0.0)
        .pl(SPACE_MD)
        .pr(SPACE_XS)
        .gap(SPACE_SM)
        .center_y()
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
                    .on_focus_change(|s: &mut State, focused: bool, tx: &mut rune::Tx| {
                        if s.quick_add_focused != focused {
                            s.quick_add_focused = focused;
                            tx.request_poll();
                        }
                    })
                    .on_submit(|s: &mut State, tx: &mut rune::Tx| s.submit_quick_add_and_blur(tx))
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
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.submit_quick_add_and_blur(tx))
                .child(
                    text("添加")
                        .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                        .color(p.on_accent),
                )
        })
}

/// 底部居中悬浮快速添加：收起为 32×32 半透明加号；悬停 / 有输入 / 聚焦 / 快捷弹层
/// 任一成立即向左右对称展开为 400×32 输入条（宽度弹簧过渡，内容与加号交叉淡变）。
/// 外层全宽容器无填充/无事件，点击穿透到列表；只有 32/400 宽盒子自身可交互。
pub fn quick_add_floating(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let expanded = s.quick_add_expanded();
    let width = if expanded {
        QUICK_ADD_WIDTH
    } else {
        QUICK_ADD_COLLAPSED
    };
    let progress = if expanded { 1.0 } else { 0.0 };
    let reduced = s.reduced_motion.get();
    let spring = if reduced {
        rune::Spring::NONE
    } else {
        rune::Spring::new(0.25, 0.0)
    };
    let fade: rune::Anim = if reduced {
        rune::Anim::INSTANT
    } else {
        rune::Curve::tween(0.18, rune::Easing::cubic(0.0, 0.0, 0.0, 1.0)).into()
    };
    let surface = if expanded {
        p.control
    } else {
        p.control.alpha(0.72)
    };
    let border = if expanded {
        p.stroke
    } else {
        p.stroke.alpha(0.55)
    };
    let mut fixed = row()
        .key("quick-add-layer")
        .w(QUICK_ADD_WIDTH)
        .h(CONTROL_HEIGHT)
        .shrink_by(0.0)
        .items_center()
        .child(
            row()
                .w_full()
                .h_full()
                .opacity(progress)
                .opacity_motion(fade)
                .child(quick_add_bar(s, p, kit)),
        );
    if !expanded {
        let plus_x = (QUICK_ADD_WIDTH - QUICK_ADD_COLLAPSED) / 2.0;
        fixed = fixed.child(
            el().key("quick-add-floating-plus")
                .role("button")
                .label("快速添加任务")
                .help("快速添加任务")
                .focusable(true)
                .absolute(plus_x, 0.0)
                .size(QUICK_ADD_COLLAPSED, CONTROL_HEIGHT)
                .center()
                .radius(RADIUS)
                .hover(p.hover)
                .press(p.press)
                .on_press(|s: &mut State, tx: &mut rune::Tx| {
                    s.quick_add_focused = true;
                    tx.focus("quick-add-input", false);
                    tx.request_poll();
                })
                .child(icon(&icons::PLUS, ICON_MD).color(p.muted.alpha(0.6))),
        );
    }
    let box_el = row()
        .key("quick-add-floating")
        .w(width)
        .h(CONTROL_HEIGHT)
        .justify_center()
        .items_center()
        .radius(RADIUS)
        .border(1.0, border)
        .fill(surface)
        .shadow(
            0.0,
            8.0,
            theme::rgba(0x000000, if p.dark { 0.30 } else { 0.10 }),
        )
        .clip_rounded(RADIUS)
        // 横向剪裁 + 声明给布局溢出审计：收起态 32 宽窗口内按中心裁出 400 宽内容条。
        .clip_x()
        .motion(spring)
        .on_hover_change(|s: &mut State, inside: bool, tx: &mut rune::Tx| {
            if s.quick_add_hovered != inside {
                s.quick_add_hovered = inside;
                tx.request_poll();
            }
        })
        .child(fixed);
    let mut column = col()
        .key("quick-add-floating-wrap")
        .pin(Some(0.0), None, Some(0.0), Some(SPACE_XL))
        .w_full()
        .items_center()
        .gap(SPACE_SM);
    if let Some(chips) = quick_add_chips(s, p) {
        column = column.child(chips);
    }
    column.child(box_el)
}

/// 页工具行左侧标题组（GPUI `todo_page.rs::selection_heading`）：
/// 18px 视图/筛选图标 + 15 semibold 标题 + 计数胶囊 + 条件已完成数 +
/// Logbook「筛选自 X 条」+ 搜索/筛选胶囊（筛选胶囊点按清除）。
pub fn selection_heading(s: &State, p: &Palette) -> El {
    let count = s.visible_task_count();
    let completed = s.completed_in_view();
    let (view_icon, view_color) = if s.active_filter.is_some() {
        (&icons::FILTER, p.todo_accent)
    } else if let Some(project) = s.project_filter {
        match project {
            Some(id) => (
                &icons::FOLDER,
                s.project_of(id)
                    .map(|proj| parse_hex(&proj.hex_color, p.todo_accent))
                    .unwrap_or(p.todo_accent),
            ),
            None => (&icons::INBOX, p.muted),
        }
    } else {
        (
            crate::app::quick_icon(s.quick),
            p.quick_view_color(s.quick.color_index()),
        )
    };
    let mut head = row()
        .key("selection-heading")
        .h(PAGE_ACTION_HEIGHT)
        .min_w(0.0)
        .shrink()
        .gap(SPACE_MD)
        .center_y()
        .clip_x()
        .child(icon(view_icon, 18.0).color(view_color))
        .child(
            el().shrink().min_w(0.0).child(
                text(s.view_title())
                    .font(theme::style(theme::TEXT_14_SEMIBOLD))
                    .color(p.ink)
                    .truncate(),
            ),
        )
        .child(widgets::count_pill(p, count));
    if s.quick != QuickView::Done && completed > 0 {
        head = head.child(
            el().shrink().min_w(0.0).child(
                text(format!("已完成 {completed}"))
                    .font(theme::style(theme::TEXT_TINY))
                    .color(p.faint)
                    .truncate(),
            ),
        );
    }
    if s.quick == QuickView::Done {
        let total_all = s
            .snapshot
            .as_ref()
            .map(|snap| snap.done)
            .unwrap_or(count as i64);
        if count != total_all as usize {
            head = head.child(
                text(format!("筛选自 {total_all} 条"))
                    .font(theme::style(theme::TEXT_TINY))
                    .color(p.faint),
            );
        }
    }
    let keyword = s.search.text.trim();
    if !keyword.is_empty() {
        head = head.child(widgets::pill(
            p,
            format!("搜索：{keyword}"),
            p.accent_soft(),
            p.accent,
        ));
    }
    let mut parts: Vec<String> = Vec::new();
    if s.status_filter != 0 {
        parts.push(format!("状态 {}", status_filter_text(s.status_filter)));
    }
    if let Some(priority) = s.priority_filter {
        let name = logic::PRIORITY_LABELS
            .get(priority.clamp(0, 5) as usize)
            .copied()
            .unwrap_or("无");
        parts.push(format!("优先级 {name}"));
    }
    if let Some(label_id) = s.label_filter {
        let name = s
            .snapshot
            .as_ref()
            .and_then(|snap| snap.label(label_id))
            .map(|label| label.title.clone())
            .unwrap_or_else(|| "标签".to_string());
        parts.push(format!("标签 {name}"));
    }
    if !parts.is_empty() {
        head = head.child(
            el().key("clear-task-filters")
                .role("button")
                .focusable(true)
                .label("清除筛选")
                .help("清除状态/优先级/标签筛选")
                .on_press(|s: &mut State| s.clear_list_filters())
                .child(widgets::pill(
                    p,
                    format!("筛选：{} ×", parts.join(" · ")),
                    Color {
                        a: 0.12,
                        ..p.accent
                    },
                    p.accent,
                )),
        );
    }
    head
}

fn status_filter_text(mask: u8) -> String {
    if mask == 0 {
        return "不限".to_string();
    }
    let mut parts = Vec::new();
    if mask & 1 != 0 {
        parts.push("待办");
    }
    if mask & 2 != 0 {
        parts.push("进行中");
    }
    if mask & 4 != 0 {
        parts.push("已完成");
    }
    if parts.is_empty() {
        "不限".to_string()
    } else {
        parts.join(" + ")
    }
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
            "batch-duplicate",
            "复制",
            |s: &mut State| s.batch_duplicate(),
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

/// Logbook 2.0 筛选条：时间范围（全部/7/30/90 天）+ 项目筛选 + 摘要（活跃天数/最近完成/
/// 筛选自总数）；仅已完成视图显示，窄窗大字号下项目钮/摘要可收缩截断不溢出。
fn logbook_filter_bar(s: &State, p: &Palette) -> Option<El> {
    if s.quick != QuickView::Done {
        return None;
    }
    let ranges = widgets::segmented(
        p,
        "logbook-range",
        &crate::state::LOGBOOK_RANGE_LABELS,
        s.logbook_range.min(3) as usize,
        |s: &mut State, index| s.set_logbook_range(index as u8),
    );
    let raw_project = s
        .logbook_project
        .and_then(|id| {
            s.snapshot
                .as_ref()?
                .projects
                .iter()
                .find(|project| project.id == id)
                .map(|project| project.title.clone())
        })
        .unwrap_or_else(|| "全部项目".to_string());
    let project_title = if raw_project.chars().count() > 14 {
        format!("{}…", raw_project.chars().take(14).collect::<String>())
    } else {
        raw_project
    };
    let project_active = s.logbook_project.is_some();
    let fg = if project_active { p.accent } else { p.ink };
    let project_button = row()
        .key("logbook-project")
        .role("button")
        .focusable(true)
        .label(format!("项目筛选：{project_title}"))
        .help("按项目筛选已完成任务")
        .h(CONTROL_HEIGHT)
        .px(10.0)
        .gap(SPACE_SM)
        .center_y()
        .min_w(0.0)
        .shrink()
        .radius(RADIUS)
        .border(1.0, if project_active { NONE } else { p.stroke })
        .fill(if project_active {
            p.accent_soft()
        } else {
            p.control
        })
        .hover(if project_active {
            p.accent_soft()
        } else {
            p.hover
        })
        .press(p.press)
        .on_press(|s: &mut State, tx: &mut rune::Tx| s.open_logbook_project_menu(tx))
        .child(icon(&icons::FOLDER, ICON_SM).color(if project_active { p.accent } else { p.muted }))
        .child(
            text(project_title)
                .font(theme::style(theme::TEXT_UI))
                .color(fg)
                .min_w(0.0)
                .truncate(),
        )
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(if project_active {
            p.accent
        } else {
            p.muted
        }));
    let filtered = s.logbook_range != 0 || s.logbook_project.is_some();
    let summary = s.logbook_summary();
    let now = logic::now_ms();
    let recent = summary
        .recent_done_at
        .map(|ms| logic::logbook_latest_label(ms, logic::day_start(now)))
        .unwrap_or_else(|| "—".to_string());
    let summary_text = format!("活跃 {} 天 · 最近完成 {}", summary.active_days, recent);
    let mut bar = row()
        .key("logbook-filter-bar")
        .w_full()
        .min_w(0.0)
        .h(40.0)
        .px(theme::list_inset())
        .gap(6.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(ranges)
        .child(project_button);
    if project_active {
        bar = bar.child(
            el().key("logbook-project-clear")
                .role("button")
                .focusable(true)
                .label("清除项目筛选")
                .help("清除项目筛选")
                .size(24.0, 24.0)
                .center()
                .radius(RADIUS)
                .hover(p.hover)
                .press(p.press)
                .on_press(|s: &mut State| s.set_logbook_project(None))
                .child(icon(&icons::X, ICON_SM).color(p.muted)),
        );
    }
    if filtered {
        bar = bar.child(
            el().key("logbook-reset")
                .role("button")
                .focusable(true)
                .label("重置 Logbook 筛选")
                .help("重置筛选")
                .h(28.0)
                .px(SPACE_MD)
                .center_y()
                .min_w(0.0)
                .shrink()
                .radius(RADIUS)
                .hover(p.hover)
                .press(p.press)
                .on_press(|s: &mut State| s.reset_logbook_filters())
                .child(text("重置").font(theme::style(theme::TEXT_UI)).color(p.ink)),
        );
    }
    bar = bar.child(el().grow(1.0).min_w(SPACE_XS)).child(
        text(summary_text)
            .font(theme::style(theme::TEXT_CAPTION))
            .color(p.muted)
            .min_w(0.0)
            .shrink()
            .truncate(),
    );
    Some(bar)
}

/// Logbook 列头（GPUI `cards.rs::column_header`）：
/// 勾选 26 / 任务（flex，左缩进 34 对齐元信息槽）/ 标签 164 / 优先级 92 /
/// 项目 118 / 完成 64 / 行尾 48；高 30、px list_inset、底边线、bg layer。
fn column_header(p: &Palette) -> El {
    let cell = |label: &'static str, width: f32| {
        el().w(width).shrink_by(0.0).child(
            text(label)
                .font(theme::style(theme::TEXT_XS))
                .color(p.muted)
                .truncate(),
        )
    };
    row()
        .key("list-column-header")
        .w_full()
        .min_w(0.0)
        .h(TABLE_HEADER_HEIGHT)
        .px(theme::list_inset())
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .fill(p.layer)
        .child(el().w(26.0).shrink_by(0.0))
        .child(
            el().grow(1.0).min_w(0.0).pl(34.0).child(
                text("任务")
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.muted)
                    .truncate(),
            ),
        )
        .child(cell("标签", 164.0))
        .child(cell("优先级", 92.0))
        .child(cell("项目", 118.0))
        .child(cell("完成", 64.0))
        .child(el().w(48.0).shrink_by(0.0))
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
            theme::list_row_height(),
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
    let (offset, max, viewport, thumb) =
        s.virtual_scroll_metrics(0, total, theme::list_row_height());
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
                                                s.virtual_scroll_metrics(
                                                    0,
                                                    total,
                                                    theme::list_row_height(),
                                                )
                                                .0,
                                            ),
                                            rune::Phase::Up => s.end_virtual_thumb_drag(),
                                            _ => s.apply_virtual_thumb_drag(
                                                0,
                                                drag.dy,
                                                tx,
                                                "list-scroll",
                                                total,
                                                theme::list_row_height(),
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
        (s.quick == QuickView::Done, s.rows_gen),
        s.snapshot_gen,
        theme::palette_key(p),
        theme::font_scale().to_bits(),
        theme::font_weight_level(),
        s.selected == Some(id),
        s.multi.contains(&id),
        now.div_euclid(5_000),
        pose_hash(s.icon_pose(&format!("myday-{id}"))),
        pose_hash(s.icon_pose(&format!("fav-{id}"))),
        pose_hash(s.icon_pose(&format!("restore-{id}"))),
        pose_hash(s.icon_pose(&format!("delete-{id}"))),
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
                if s.quick == QuickView::Done {
                    logbook_task_row(s, *idx, p, now)
                } else {
                    task_row(s, *idx, p, now)
                }
            })
        }
    }
}

fn done_day_header(p: &Palette, key: &str, title: &str, count: usize) -> El {
    let is_today = title == "今天";
    let tag = row()
        .px(6.0)
        .py(2.0)
        .radius(RADIUS_TAG)
        .center_y()
        .fill(if is_today { p.accent_soft() } else { NONE })
        .child(
            text(title.to_string())
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(if is_today { p.accent } else { p.muted }),
        );
    row()
        .key(format!("header-{key}"))
        .role("text")
        .label(format!("{title} · {count} 条"))
        .w_full()
        .h(theme::logbook_day_height())
        .px(theme::list_inset())
        .gap(SPACE_MD)
        .center_y()
        .fill(p.card())
        .child(icon(&icons::CIRCLE_CHECK, ICON_SM).color(p.ok))
        .child(tag)
        .child(
            text(format!("{count} 条"))
                .font(theme::style(theme::TEXT_TINY))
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
        .h(theme::group_header_height())
        .px(theme::list_inset())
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

/// 普通列表双行留白任务行（GPUI `list_task_row` 同版式）：
/// 左 32 槽位勾选框、中间「标题 + 元信息」两行、右 56 槽位我的一天/收藏
/// （激活或当前行常显，其余行悬停显现）；行底 1px hairline。
fn task_row(s: &State, idx: usize, p: &Palette, now: i64) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let done = task.done;
    let overdue = !done && task.due.is_some_and(|due| due < now);
    let selected = s.selected == Some(id);
    let marked = s.multi.contains(&id);
    let keyword = s.search.text.trim();
    let title_color = if done { p.faint } else { p.ink };
    // 完成反馈：刚勾选的单行 220ms 浅底淡出 + 勾选框弹跳（减弱动效恒 0/1）。
    let flash = s.completion_flash(id);
    let pop = s.completion_pop_scale(id);

    let mut title = if keyword.is_empty() {
        text(&*task.title)
            .font(theme::style(theme::TEXT_14_MEDIUM))
            .color(title_color)
    } else {
        widgets::highlighted_text(
            &*task.title,
            keyword,
            theme::style(theme::TEXT_14_MEDIUM),
            title_color,
            p.accent,
        )
    }
    .grow(1.0)
    .min_w(0.0)
    .truncate()
    .help((*task.title).to_string());
    if done {
        title = title.strike(0, task.title.len(), None);
    }
    let mut content = col()
        .key("row-main")
        .justify_center()
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .child(row().key("row-title").w_full().min_w(0.0).child(title));

    // 元信息顺序对齐 GPUI：逾期 → 标签(+N) → 描述/重复/关联 → 项目 → 提醒 →
    // 截止 → 完成度 → 预计时长。无元信息时不占第二行（行高固定不变）。
    let mut meta = row()
        .key("row-meta")
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .center_y()
        .clip_x();
    let mut has_meta = false;
    if overdue {
        has_meta = true;
        meta = meta.child(
            row()
                .h(18.0)
                .px(5.0)
                .center_y()
                .radius(RADIUS_TAG)
                .fill(Color {
                    a: 0.10,
                    ..p.danger
                })
                .child(
                    text("已逾期")
                        .font(theme::style(theme::TEXT_TINY))
                        .color(p.danger),
                ),
        );
    }
    if let Some(snap) = s.snapshot.as_ref() {
        let label_ids = snap.task_label_ids(id);
        for (i, label) in snap.task_labels_for(id).take(2).enumerate() {
            let color = parse_hex(&label.hex_color, p.accent);
            has_meta = true;
            meta = meta.child(
                row()
                    .key(format!("label-{i}"))
                    .h(18.0)
                    .px(6.0)
                    .center_y()
                    .min_w(36.0)
                    .max_w(96.0)
                    .shrink()
                    .radius(RADIUS_TAG)
                    .fill(p.tag_bg(color))
                    .child(
                        text(label.title.clone())
                            .font(theme::style(theme::TEXT_TINY))
                            .color(p.tag_fg(color))
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
        if label_ids.len() > 2 {
            has_meta = true;
            meta = meta.child(
                text(format!("+{}", label_ids.len() - 2))
                    .font(theme::style(theme::TEXT_TINY))
                    .color(p.faint),
            );
        }
    }
    let meta_icon = |ic: &'static rune::Icon, size: f32, color: Color| icon(ic, size).color(color);
    if task.has_description {
        has_meta = true;
        meta = meta.child(meta_icon(&icons::WRAP, 12.0, p.faint));
    }
    if task.repeat_mode != 0 {
        has_meta = true;
        meta = meta.child(meta_icon(&icons::REPEAT, 12.0, p.faint));
    }
    if let Some(snap) = &s.snapshot
        && (snap.relation_counts.contains_key(&id) || snap.relation_task_ids.contains(&id))
    {
        has_meta = true;
        meta = meta.child(
            row()
                .key(format!("relation-{id}"))
                .center_y()
                .child(meta_icon(&icons::LINK, 12.0, p.faint)),
        );
    }
    if let Some(proj) = task.project.and_then(|pid| s.project_of(pid)) {
        has_meta = true;
        meta = meta.child(
            row()
                .key("meta-project")
                .gap(3.0)
                .min_w(48.0)
                .max_w(140.0)
                .shrink()
                .center_y()
                .child(meta_icon(
                    &icons::FOLDER,
                    12.0,
                    parse_hex(&proj.hex_color, p.accent),
                ))
                .child(
                    text(proj.title.clone())
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.muted)
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                ),
        );
    }
    if let Some((remind_at, fired)) = s.display_reminder(id, now, done) {
        has_meta = true;
        let color = if fired { p.danger } else { p.faint };
        meta = meta.child(
            row()
                .key(format!("reminder-{id}"))
                .gap(2.0)
                .center_y()
                .help(if fired {
                    format!("提醒已到期（{}）", logic::format_hm(remind_at))
                } else {
                    format!("提醒 {}", logic::format_hm(remind_at))
                })
                .child(meta_icon(
                    if fired {
                        &icons::BELL_RING
                    } else {
                        &icons::BELL
                    },
                    12.0,
                    color,
                ))
                .child(
                    text(logic::format_hm(remind_at))
                        .font(theme::style(theme::TEXT_XS))
                        .color(color),
                ),
        );
    }
    if task.due.is_some() {
        has_meta = true;
        let color = if overdue {
            p.danger
        } else if done {
            p.faint
        } else {
            p.muted
        };
        meta = meta.child(
            row()
                .key("meta-due")
                .gap(3.0)
                .center_y()
                .child(meta_icon(&icons::CLOCK, 12.0, color))
                .child(
                    text(&*task.due_text)
                        .font(theme::style(theme::TEXT_XS))
                        .color(color),
                ),
        );
    }
    if task.percent_done > 0.0 && task.percent_done < 100.0 {
        has_meta = true;
        meta = meta.child(
            row()
                .key("meta-percent")
                .gap(2.0)
                .center_y()
                .child(meta_icon(&icons::LIST_CHECKS, 11.0, p.faint))
                .child(
                    text(format!("{:.0}%", task.percent_done))
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.faint),
                ),
        );
    }
    if let Some(minutes) = task.duration_minutes {
        has_meta = true;
        meta = meta.child(
            row()
                .key("meta-duration")
                .gap(2.0)
                .center_y()
                .child(meta_icon(&icons::TIMER, 11.0, p.faint))
                .child(
                    text(logic::duration_label(Some(minutes)))
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.faint),
                ),
        );
    }
    if has_meta {
        content = content.child(meta);
    }

    let always = task.my_day_today || task.favorite || selected;
    let trailing = row()
        .key("row-actions")
        .w(56.0)
        .shrink_by(0.0)
        .gap(8.0)
        .center_y()
        .justify_end()
        .group_opacity(if always { 1.0 } else { 0.0 }, 1.0)
        .child(row_action(
            s,
            p,
            format!("myday-{id}"),
            &icons::SUNRISE,
            if task.my_day_today {
                "移出我的一天"
            } else {
                "加入我的一天"
            },
            task.my_day_today,
            if task.my_day_today { p.my_day } else { p.faint },
            move |s: &mut State| s.toggle_my_day(id),
        ))
        .child(row_action(
            s,
            p,
            format!("fav-{id}"),
            &icons::STAR,
            if task.favorite {
                "取消收藏"
            } else {
                "收藏"
            },
            task.favorite,
            if task.favorite { p.favorite } else { p.faint },
            move |s: &mut State| s.toggle_favorite(id),
        ));

    row()
        .key(format!("task-{id}"))
        .w_full()
        .h(theme::list_row_height())
        .px(theme::list_inset())
        .gap(SPACE_MD)
        .center_y()
        .border_sides(
            [0.0, 0.0, 1.0, 0.0],
            Color {
                a: 0.35,
                ..p.stroke
            },
        )
        .fill(if marked || selected {
            widgets::selection_fill(p)
        } else if flash > 0.0 {
            Color {
                a: 0.20 * flash,
                ..p.accent
            }
        } else {
            NONE
        })
        .hover(widgets::row_hover_fill(p))
        .hover_group()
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
        .child(if s.multi_mode {
            el().key(format!("priority-bar-{id}"))
                .absolute(0.0, 10.0)
                .w(4.0)
                .h(theme::list_row_height() - 20.0)
                .radius(2.0)
                .fill(p.priority(task.priority))
        } else {
            el().size(0.0, 0.0)
        })
        .child(row().key("check-cell").w(32.0).center_y().child({
            let mut check = widgets::checkbox_sized(
                p,
                format!("check-{id}"),
                done,
                format!("完成 {}", &*task.title),
                if done {
                    None
                } else {
                    Some(p.priority(task.priority))
                },
                20.0,
                move |s: &mut State| s.toggle_complete(id),
            )
            .on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
                s.toggle_multi_shift(id)
            });
            if pop != 1.0 {
                // 围绕 20px 勾选框中心缩放（避免左上角锚点位移）。
                let shift = 10.0 * (1.0 - pop);
                check = check.transform_matrix([pop, 0.0, 0.0, pop, shift, shift]);
            }
            check
        }))
        .child(content)
        .child(trailing)
}

fn logbook_task_row(s: &State, idx: usize, p: &Palette, now: i64) -> El {
    let task = &s.task_refs[idx];
    let id = task.id;
    let done = task.done;
    let overdue = !done && task.due.is_some_and(|due| due < now);
    let title_color = if done { p.faint } else { p.ink };
    let selected = s.selected == Some(id);
    let keyword = s.search.text.trim();

    // Logbook 标题列（GPUI 方案 A）：左侧固定 34px 元信息槽（最多 2 枚 12px 图标，
    // 全部元信息汇总进 tooltip），右侧标题 14 独占弹性宽并截断。
    let mut meta_icons: Vec<(&'static rune::Icon, Color)> = Vec::new();
    let mut meta_tips: Vec<String> = Vec::new();
    if let Some((remind_at, fired)) = s.display_reminder(id, now, task.done) {
        meta_icons.push((
            if fired {
                &icons::BELL_RING
            } else {
                &icons::BELL
            },
            if fired { p.danger } else { p.faint },
        ));
        meta_tips.push(format!(
            "提醒 {}{}",
            logic::format_hm(remind_at),
            if fired { "（已触发）" } else { "" }
        ));
    }
    if task.repeat_mode > 0 {
        meta_icons.push((&icons::REPEAT, p.faint));
        meta_tips.push("重复任务".to_string());
    }
    let has_relation = s
        .snapshot
        .as_ref()
        .is_some_and(|snap| snap.relation_task_ids.contains(&id));
    if has_relation {
        meta_icons.push((&icons::LINK, p.faint));
        meta_tips.push("有关联任务".to_string());
    }
    if task.has_description {
        meta_icons.push((&icons::WRAP, p.faint));
        meta_tips.push("有描述".to_string());
    }
    if task.percent_done > 0.0 && task.percent_done < 100.0 {
        meta_tips.push(format!("完成度 {:.0}%", task.percent_done));
    }
    if let Some(minutes) = task.duration_minutes.filter(|minutes| *minutes > 0) {
        meta_tips.push(format!("预计 {}", logic::format_minutes_short(minutes)));
    }
    let mut meta_slot = row()
        .key("meta-slot")
        .w(34.0)
        .shrink_by(0.0)
        .gap(4.0)
        .center_y();
    if !meta_tips.is_empty() {
        meta_slot = meta_slot.help(meta_tips.join(" · "));
        for (meta_icon, color) in meta_icons.iter().take(2) {
            meta_slot = meta_slot.child(icon(meta_icon, 12.0).color(*color));
        }
    }
    let mut title_text = if keyword.is_empty() {
        text(&*task.title)
            .font(theme::style(theme::TEXT_UI))
            .color(title_color)
    } else {
        widgets::highlighted_text(
            &*task.title,
            keyword,
            theme::style(theme::TEXT_UI),
            title_color,
            p.accent,
        )
    }
    .grow(1.0)
    .shrink()
    .min_w(0.0)
    .truncate()
    .help((*task.title).to_string());
    if done {
        title_text = title_text.strike(0, task.title.len(), None);
    }
    let title_cell = row()
        .key("title-cell")
        .grow(1.0)
        .min_w(0.0)
        .shrink()
        .pr(SPACE_MD)
        .center_y()
        .child(meta_slot)
        .child(title_text);

    let project = task.project.and_then(|pid| s.project_of(pid));

    let mut r = row()
        .key(format!("task-{id}"))
        .w_full()
        .h(theme::row_height())
        .px(theme::list_inset())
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
                    if overdue {
                        Some(p.danger)
                    } else {
                        Some(p.accent)
                    },
                    move |s: &mut State| s.toggle_complete(id),
                )
                .on_press_with(rune::Mods::SHIFT, move |s: &mut State| {
                    s.toggle_multi_shift(id)
                }),
            ),
        )
        .child(title_cell);

    // 标签独立列（164）：最多 2 枚彩色胶囊（tag_bg/tag_fg）+ 「+N」；无标签占位「—」。
    let labels: Vec<(String, Color)> = s
        .snapshot
        .as_ref()
        .map(|snap| {
            snap.task_labels_for(id)
                .map(|label| (label.title.clone(), parse_hex(&label.hex_color, p.accent)))
                .collect()
        })
        .unwrap_or_default();
    let mut tags = row()
        .key("label-cell")
        .w(164.0)
        .shrink_by(0.0)
        .min_w(0.0)
        .gap(4.0)
        .center_y();
    if labels.is_empty() {
        tags = tags.child(text("—").font(theme::style(theme::TEXT_XS)).color(p.faint));
    } else {
        let chip_max = match labels.len() {
            0 | 1 => 156.0,
            2 => 78.0,
            _ => 56.0,
        };
        for (i, (title, color)) in labels.iter().take(2).enumerate() {
            tags = tags.child(
                row()
                    .key(format!("label-{i}"))
                    .h(20.0)
                    .px(6.0)
                    .min_w(0.0)
                    .max_w(chip_max)
                    .shrink_by(0.0)
                    .center_y()
                    .radius(RADIUS_TAG)
                    .fill(p.tag_bg(*color))
                    .child(
                        text(title.clone())
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.tag_fg(*color))
                            .min_w(0.0)
                            .truncate(),
                    ),
            );
        }
        if labels.len() > 2 {
            tags = tags.child(
                text(format!("+{}", labels.len() - 2))
                    .shrink_by(0.0)
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            );
        }
    }
    r = r.child(tags);

    // 优先级 92 / 项目 118（与表头严格同宽）。
    let priority = task.priority.clamp(0, 5) as usize;
    r = r.child(
        row()
            .key("priority-cell")
            .w(92.0)
            .shrink_by(0.0)
            .gap(6.0)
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
    let project_cell = match project {
        Some(proj) => {
            let color = parse_hex(&proj.hex_color, p.accent);
            row()
                .key("project-cell")
                .w(118.0)
                .shrink_by(0.0)
                .gap(6.0)
                .center_y()
                .min_w(0.0)
                .child(icon(&icons::FOLDER, ICON_XS).color(color))
                .child(
                    text(proj.title.clone())
                        .font(theme::style(theme::TEXT_XS))
                        .color(p.muted)
                        .truncate(),
                )
        }
        None => row()
            .key("project-cell")
            .w(118.0)
            .shrink_by(0.0)
            .center_y()
            .child(text("—").font(theme::style(theme::TEXT_XS)).color(p.faint)),
    };
    r = r.child(project_cell);

    // Logbook「完成」列 64：本地 HH:mm，原截止与完整完成时刻进悬停提示。
    let done_tip = match (task.done_at, task.due) {
        (Some(at), Some(_)) => format!(
            "完成于 {} · 原截止 {}",
            logic::format_local_datetime(at),
            task.due_text
        ),
        (Some(at), None) => format!("完成于 {} · 无截止日期", logic::format_local_datetime(at)),
        (None, Some(_)) => format!("完成时间未知 · 原截止 {}", task.due_text),
        (None, None) => "完成时间未知 · 无截止日期".to_string(),
    };
    r = r.child(
        row()
            .key("done-cell")
            .w(64.0)
            .shrink_by(0.0)
            .center_y()
            .help(done_tip)
            .child(
                text(logic::logbook_done_clock(task.done_at))
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.muted),
            ),
    );

    // 行尾固定 48：恢复为待办 + 更多操作（同右键菜单）。
    let more_key = format!("more-{id}");
    let more_glyph = match s.icon_pose(&more_key) {
        Some(pose) => icon(&icons::ELLIPSIS, ICON_SM)
            .color(p.faint)
            .transform_matrix(pose.matrix()),
        None => icon(&icons::ELLIPSIS, ICON_SM)
            .color(p.faint)
            .group_scale(1.12),
    };
    r = r.child(
        row()
            .key("row-actions")
            .w(48.0)
            .shrink_by(0.0)
            .gap(0.0)
            .center_y()
            .justify_end()
            .child(row_action(
                s,
                p,
                format!("restore-{id}"),
                &icons::ARCHIVE_RESTORE,
                "恢复为待办",
                false,
                p.muted,
                move |s: &mut State| s.toggle_complete(id),
            ))
            .child(
                el().key(more_key.clone())
                    .role("button")
                    .label("更多操作")
                    .help("更多操作（同右键菜单）")
                    .focusable(true)
                    .size(24.0, 24.0)
                    .radius(RADIUS)
                    .center()
                    .hover(p.hover)
                    .press(p.press)
                    .on_hover_change(widgets::icon_hover_play(more_key.clone()))
                    .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                        s.open_task_menu_keyed(id, format!("more-{id}"), tx);
                    })
                    .child(more_glyph),
            ),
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
