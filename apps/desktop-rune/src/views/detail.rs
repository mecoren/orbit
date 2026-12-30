//! 任务详情面板（内联右侧，默认 348 宽）：头部 + 属性 + 描述 + 标签/子任务/
//! 评论/提醒/附件/活动流，全部读写真源都是 `orbit-core`。
//!
//! 几何照 GPUI `views/detail.rs`：头 `px20 pt20 pb12`、体 `px20 pt12 pb20 gap12`、
//! 属性盒 `p12 gap6 radius8`、值按钮高 26；分区标题 13 MEDIUM。

use rune::{Color, El, col, el, icon, row, text};
use rune_kit::{TextArea, TextInput};

use crate::logic;
use crate::service::DetailData;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ScrollWithBar};

pub fn render(s: &State, p: &Palette, dark: bool) -> El {
    let kit = s.kit(dark);
    let Some(id) = s.selected else {
        return empty_panel(s, p);
    };
    let Some(data) = s.detail_data.as_ref().filter(|data| data.task_id == id) else {
        return loading_panel(s, p, s.detail_loading);
    };
    let Some(detail) = data.detail.as_ref() else {
        return loading_panel(s, p, s.detail_loading);
    };
    let task = &detail.task;
    let done = task.done != 0;
    let favorite = task.is_favorite != 0;
    let my_day = task.my_day_date == Some(logic::local_today_zero());
    let today = logic::local_today_zero();

    let header = row()
        .key("detail-header")
        .w_full()
        .px(SPACE_XL)
        .pt(SPACE_XL)
        .pb(SPACE_LG)
        .gap(SPACE_LG)
        .center_y()
        .child(widgets::checkbox(
            p,
            "detail-check",
            done,
            format!("完成 {}", &*task.title),
            None,
            move |s: &mut State| s.toggle_complete(id),
        ))
        .child(
            el().grow(1.0).min_w(0.0).child(
                TextInput::new(&s.detail_title)
                    .plain()
                    .width(None)
                    .height(32.0)
                    .text_style(theme::style(theme::TEXT_DETAIL_TITLE))
                    .on_edit(|s: &mut State| &mut s.detail_title)
                    .on_submit(|s: &mut State, _| s.save_detail())
                    .on_blur(|s: &mut State, _| s.save_detail())
                    .build(kit),
            ),
        )
        .child(widgets::icon_button_small(
            s,
            p,
            "detail-fav",
            &icons::STAR,
            if favorite { "取消收藏" } else { "收藏" },
            favorite,
            move |s: &mut State| s.toggle_favorite(id),
        ))
        .child(widgets::icon_button_small(
            s,
            p,
            "detail-myday",
            &icons::SUNRISE,
            if my_day {
                "移出我的一天"
            } else {
                "加入我的一天"
            },
            my_day,
            move |s: &mut State| s.toggle_my_day(id),
        ))
        .child(widgets::icon_button_small(
            s,
            p,
            "detail-duplicate",
            &icons::COPY,
            "复制任务",
            false,
            move |s: &mut State| s.duplicate_task(id),
        ))
        .child(widgets::icon_button_small(
            s,
            p,
            "detail-delete",
            &icons::TRASH_2,
            "删除",
            false,
            move |s: &mut State| s.open_detail_delete(),
        ))
        .child(el().size(1.0, 14.0).fill(p.stroke))
        .child(widgets::icon_button_small(
            s,
            p,
            "detail-close",
            &icons::X,
            "关闭",
            false,
            |s: &mut State| s.close_detail(),
        ));

    let body = col()
        .key("detail-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .px(SPACE_XL)
        .pt(SPACE_LG)
        .pb(SPACE_XL)
        .gap(SPACE_LG)
        .child(properties(s, p, id, task, today, kit))
        .child(description(s, p, kit))
        .child(subtasks_section(s, p, detail, kit, data))
        .child(labels_section(s, p, detail, kit))
        .child(attachments_section(s, p))
        .child(reminders_section(s, p, detail, kit))
        .child(relations_section(s, p, kit))
        .child(comments_section(s, p, detail, kit))
        .child(activity_section(s, p, s.detail_data.as_ref()))
        .scroll_with_bar(p);

    // Apple 风格浮起详情卡：air 底内嵌 26pt 圆角白卡（hairline + 轻阴影），
    // 宽度拖拽把手贴卡片左缘（6pt 热区落在卡内，避免绝对负偏移在窄窗被判为横向逃逸）。
    col()
        .key("detail-shell")
        .w(s.detail_width)
        .h_full()
        .py(SPACE_MD)
        .pr(SPACE_MD)
        .child(
            el().key("detail-resize")
                .w(6.0)
                .h_full()
                .absolute(0.0, 0.0)
                .hover(p.hover)
                .on_drag(|s: &mut State, drag: &mut rune::Drag, _: &mut rune::Tx| {
                    match drag.phase {
                        rune::Phase::Down => s.begin_detail_resize(),
                        rune::Phase::Up => s.commit_detail_resize(),
                        _ => s.apply_detail_resize(drag.dx),
                    }
                }),
        )
        .child(
            widgets::card(p)
                .key("detail-panel")
                .w_full()
                .h_full()
                .child(header)
                .child(body)
                .on_drop_files(|s: &mut State, files, _| s.add_attachments(files))
                // 剪贴板图片粘贴（Ctrl+V）：只在详情打开时生效；文本粘贴由输入框自己消费。
                .on_paste_content(|s: &mut State, content, _| {
                    if let Some(image) = content.image() {
                        s.paste_attachment_png(image.png().to_vec());
                    }
                }),
        )
}

fn empty_panel(s: &State, p: &Palette) -> El {
    col()
        .key("detail-shell")
        .w(s.detail_width)
        .h_full()
        .py(SPACE_MD)
        .pr(SPACE_MD)
        .child(
            widgets::card(p)
                .key("detail-empty")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .child(widgets::empty_state(
                    p,
                    &icons::PANEL_LEFT,
                    "选择一条任务",
                    "点击列表中的任务查看属性、描述与附件。",
                )),
        )
}

fn loading_panel(s: &State, p: &Palette, loading: bool) -> El {
    let mut panel = col()
        .key("detail-loading")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(SPACE_MD)
        .center();
    if loading {
        panel = panel
            .child(widgets::ring_spinner(p, s.spinner_phase(), 22.0))
            .child(
                text("正在装载详情…")
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.faint),
            );
    } else {
        panel = panel.child(widgets::empty_state(
            p,
            &icons::PANEL_LEFT,
            "详情暂不可用",
            "任务数据尚未就绪，请稍后重试。",
        ));
    }
    col()
        .key("detail-shell")
        .w(s.detail_width)
        .h_full()
        .py(SPACE_MD)
        .pr(SPACE_MD)
        .child(widgets::card(p).w_full().h_full().child(panel))
}

fn properties(
    s: &State,
    p: &Palette,
    id: i64,
    task: &orbit_core::models::business::TodoTask,
    today: i64,
    kit: &rune_kit::Kit,
) -> El {
    let (due_text, overdue) = logic::due_label(task.due_date, today, logic::now_ms());
    let due_value = task.due_date;
    let start_value = task.start_date;
    let priority = task.priority.clamp(0, 5);
    let project = task.project_id.and_then(|pid| s.project_of(pid));
    let project_name = project
        .map(|p| p.title.clone())
        .unwrap_or_else(|| "未分组".to_string());
    let repeat = logic::RepeatDraft::from_columns(
        task.repeat_mode,
        task.repeat_after,
        task.repeat_weekdays,
        task.repeat_end_type,
        task.repeat_end_param,
        task.repeat_from_done,
        task.repeat_month_mode,
        task.repeat_nth_week,
    )
    .summary();
    let status_text = match task.status.as_str() {
        "doing" => "进行中",
        "done" => "已完成",
        _ => "未开始",
    };
    let start_text = task
        .start_date
        .map(logic::format_local_datetime)
        .unwrap_or_else(|| "—".to_string());
    let duration_text = logic::duration_label(task.duration_minutes);
    let progress_text = format!("{}%", task.percent_done.round().clamp(0.0, 100.0) as i64);

    let mut box_ = col()
        .key("detail-properties")
        .w_full()
        .padding(SPACE_LG)
        .gap(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .child(prop_row(
            p,
            &icons::FLAG,
            "优先级",
            logic::PRIORITY_LABELS[priority as usize],
            p.priority(priority),
            move |s: &mut State| s.set_priority(id, (priority + 1) % 6),
        ))
        .child(prop_row(
            p,
            &icons::CIRCLE_CHECK,
            "状态",
            status_text,
            if task.status == "done" {
                p.ok
            } else if task.status == "doing" {
                p.accent
            } else {
                p.muted
            },
            move |s: &mut State| s.cycle_status(),
        ))
        // 完成时间（Tauri 详情属性区同款只读行；未完成时不占位）。
        .child(match task.done_at {
            Some(done_at) => prop_row(
                p,
                &icons::CLOCK,
                "完成时间",
                &logic::format_local_datetime(done_at),
                p.ok,
                |_: &mut State| {},
            ),
            None => el(),
        })
        .child(prop_row(
            p,
            &icons::CALENDAR,
            "截止",
            &due_text,
            if overdue { p.danger } else { p.ink },
            |_: &mut State| {},
        ))
        .child(
            row()
                .key("detail-due-quick")
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(small_action(
                    p,
                    "due-today",
                    "今天",
                    move |s: &mut State| s.set_due(id, Some(today_plus(0))),
                ))
                .child(small_action(
                    p,
                    "due-tomorrow",
                    "明天",
                    move |s: &mut State| s.set_due(id, Some(today_plus(1))),
                ))
                .child(small_action(
                    p,
                    "due-week",
                    "下周",
                    move |s: &mut State| s.set_due(id, Some(today_plus(7))),
                ))
                .child(small_action(
                    p,
                    "due-clear",
                    "清除",
                    move |s: &mut State| s.set_due(id, None),
                ))
                .child({
                    let glyph = icon(&icons::CALENDAR_DAYS, ICON_SM).color(p.muted);
                    let glyph = match s.icon_pose("detail-due-pick") {
                        Some(pose) => glyph.transform_matrix(pose.matrix()),
                        None => glyph,
                    };
                    el().key("detail-due-pick")
                        .role("button")
                        .focusable(true)
                        .label("选择截止日期和时间")
                        .help("选择日期和时间")
                        .size(24.0, 24.0)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .hover_group()
                        .on_hover_change(widgets::icon_hover_play("detail-due-pick".to_string()))
                        .on_press(move |s: &mut State| {
                            s.open_date_picker(crate::state::DateTarget::DetailDue, due_value)
                        })
                        .child(glyph)
                }),
        )
        .child(
            row()
                .key("detail-due-input")
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(icon(&icons::CALENDAR, ICON_XS).color(p.faint))
                .child(
                    // TextInput 根节点自带 w_full：必须放进可收缩的 flex 槽，
                    // 否则「图标 + 100% 宽输入框」会横向溢出行宽（窄详情栏必现）。
                    el().grow(1.0).min_w(0.0).center_y().child(
                        TextInput::new(&s.due_input)
                            .placeholder("自定义日期时间，如 2026-12-31 18:00")
                            .plain()
                            .width(None)
                            .height(26.0)
                            .on_edit(|s: &mut State| &mut s.due_input)
                            .on_submit(|s: &mut State, _| s.set_due_from_input())
                            .build(kit),
                    ),
                ),
        )
        .child(prop_row(
            p,
            &icons::CALENDAR,
            "开始",
            &start_text,
            if task.start_date.is_some() {
                p.ink
            } else {
                p.muted
            },
            |_: &mut State| {},
        ))
        .child(
            row()
                .key("detail-start-input")
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(icon(&icons::CALENDAR, ICON_XS).color(p.faint))
                .child(
                    el().grow(1.0).min_w(0.0).center_y().child(
                        TextInput::new(&s.start_input)
                            .placeholder("开始时间，如 2026-12-31 09:00（空=清除）")
                            .plain()
                            .width(None)
                            .height(26.0)
                            .on_edit(|s: &mut State| &mut s.start_input)
                            .on_submit(|s: &mut State, _| s.set_start_from_input())
                            .build(kit),
                    ),
                )
                .child({
                    let glyph = icon(&icons::CALENDAR_DAYS, ICON_SM).color(p.muted);
                    let glyph = match s.icon_pose("detail-start-pick") {
                        Some(pose) => glyph.transform_matrix(pose.matrix()),
                        None => glyph,
                    };
                    el().key("detail-start-pick")
                        .role("button")
                        .focusable(true)
                        .label("选择开始日期和时间")
                        .help("选择日期和时间")
                        .size(24.0, 24.0)
                        .center()
                        .radius(RADIUS)
                        .hover(p.hover)
                        .hover_group()
                        .on_hover_change(widgets::icon_hover_play("detail-start-pick".to_string()))
                        .on_press(move |s: &mut State| {
                            s.open_date_picker(crate::state::DateTarget::DetailStart, start_value)
                        })
                        .child(glyph)
                }),
        )
        .child(prop_row(
            p,
            &icons::CLOCK,
            "时长",
            &duration_text,
            p.ink,
            |_: &mut State| {},
        ))
        .child(
            row()
                .key("detail-duration-input")
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(icon(&icons::CLOCK, ICON_XS).color(p.faint))
                .child(
                    el().grow(1.0).min_w(0.0).center_y().child(
                        TextInput::new(&s.duration_input)
                            .placeholder("时长分钟，如 45（空=清除）")
                            .plain()
                            .width(None)
                            .height(26.0)
                            .on_edit(|s: &mut State| &mut s.duration_input)
                            .on_submit(|s: &mut State, _| s.set_duration_from_input())
                            .build(kit),
                    ),
                ),
        )
        .child(prop_row(
            p,
            &icons::CIRCLE_CHECK,
            "进度",
            &progress_text,
            p.muted,
            |_: &mut State| {},
        ))
        .child(prop_row(
            p,
            &icons::FOLDER,
            "项目",
            &project_name,
            p.ink,
            |s: &mut State| s.detail_project_open = !s.detail_project_open,
        ))
        .child(prop_row(
            p,
            &icons::REPEAT,
            "重复",
            &repeat,
            if task.repeat_mode > 0 {
                p.accent
            } else {
                p.muted
            },
            |s: &mut State| s.open_repeat_editor(),
        ));

    if s.detail_project_open
        && let Some(snapshot) = &s.snapshot
    {
        let mut list = col().key("detail-projects").w_full().gap(2.0).pt(SPACE_XS);
        list = list.child(project_pick_row(p, "未分组", None, task.project_id, None));
        for proj in &snapshot.projects {
            list = list.child(project_pick_row(
                p,
                &proj.title,
                Some(proj.id),
                task.project_id,
                Some(parse_hex(&proj.hex_color, p.accent)),
            ));
        }
        box_ = box_.child(list);
    }
    if s.detail_repeat_open {
        box_ = box_.child(repeat_editor(s, p, kit, "", "detail-repeat-editor"));
    }
    box_
}

/// 结构化重复编辑器：6 档模式 + 间隔 + 每周星期选择。
///
/// `prefix` 给键加前缀（详情为空保持既有键；新建抽屉传 `create-` 避免同屏重键），
/// `editor_key` 是容器键。两个入口共用同一套草稿字段与 [`State::save_repeat_draft`]。
pub fn repeat_editor(
    s: &State,
    p: &Palette,
    kit: &rune_kit::Kit,
    prefix: &str,
    editor_key: &str,
) -> El {
    let mode = s.repeat_draft_mode.clamp(0, 5);
    let modes = ["无", "每天", "每周", "工作日", "每月", "每年"];
    // 六档等分窄栏：特大字号下把档位文案收至 0.88（"工作日"三字刚好不出格）。
    let repeat_label_style = {
        let style = theme::style(theme::TEXT_CAPTION);
        if theme::font_scale() > 1.25 {
            rune::TextStyle {
                size: style.size * 0.88,
                line_height: style.line_height * 0.88,
                ..style
            }
        } else {
            style
        }
    };
    let mut segment = row().key(format!("{prefix}repeat-mode")).w_full().gap(2.0);
    for (index, label) in modes.iter().enumerate() {
        let value = index as i32;
        let active = mode == value;
        segment = segment.child(
            el().key(format!("{prefix}repeat-mode-{index}"))
                .role("button")
                .focusable(true)
                .label(format!("重复{label}"))
                .checked(active)
                .h(24.0)
                .grow(1.0)
                .min_w(0.0)
                .center()
                .radius(RADIUS)
                .fill(if active { p.accent } else { p.control })
                .hover(p.hover)
                .press(p.press)
                .on_press(move |s: &mut State| s.set_repeat_draft_mode(value))
                .child(
                    text(label.to_string())
                        .font(repeat_label_style)
                        .color(if active { p.on_accent } else { p.muted }),
                ),
        );
    }
    let mut editor = col()
        .key(editor_key.to_string())
        .w_full()
        .gap(SPACE_SM)
        .pt(SPACE_SM)
        .child(segment);
    if mode == 2 || mode == 3 || (mode == 4 && s.repeat_draft_month_mode == 1) {
        let mut weekdays = row()
            .key(format!("{prefix}repeat-weekdays"))
            .w_full()
            .gap(2.0);
        for (bit, label) in ["一", "二", "三", "四", "五", "六", "日"]
            .iter()
            .enumerate()
        {
            let active = s.repeat_draft_weekdays & (1 << bit) != 0;
            weekdays = weekdays.child(
                el().key(format!("{prefix}repeat-weekday-{bit}"))
                    .role("button")
                    .focusable(true)
                    .label(format!("周{label}"))
                    .help(format!("每周{label}"))
                    .checked(active)
                    .h(24.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .center()
                    .radius(RADIUS)
                    .fill(if active { p.accent_soft() } else { p.control })
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| s.toggle_repeat_weekday(bit as i32))
                    .child(
                        text(label.to_string())
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(if active { p.accent } else { p.muted }),
                    ),
            );
        }
        editor = editor.child(weekdays);
    }
    if mode == 4 {
        editor = editor.child(
            row()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    text("每月")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted),
                )
                .child(widgets::segmented(
                    p,
                    format!("{prefix}repeat-month-mode"),
                    &["按日号", "按第 N 个周X"],
                    s.repeat_draft_month_mode as usize,
                    |s: &mut State, index| s.set_repeat_month_mode(index as i32),
                )),
        );
        if s.repeat_draft_month_mode == 1 {
            let nth_index = (s.repeat_draft_nth_week.clamp(1, 6) - 1) as usize;
            // 面板内宽约 300：短标签「第 一 … 第 五 / 第 最后」，6 档才能完整可见。
            editor = editor.child(
                row()
                    .gap(SPACE_SM)
                    .center_y()
                    .child(
                        text("第")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    )
                    .child(widgets::segmented(
                        p,
                        format!("{prefix}repeat-nth"),
                        &["一", "二", "三", "四", "五", "最后"],
                        nth_index,
                        |s: &mut State, index| s.set_repeat_nth_week(index as i32 + 1),
                    )),
            );
        }
    }
    if mode != 0 {
        editor = editor
            .child(
                row()
                    .gap(SPACE_SM)
                    .center_y()
                    .child(
                        text("每")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    )
                    .child(small_action(
                        p,
                        format!("{prefix}repeat-minus"),
                        "−",
                        |s: &mut State| s.adjust_repeat_after(-1),
                    ))
                    .child(
                        text(s.repeat_draft_after.to_string())
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.ink)
                            .w(28.0),
                    )
                    .child(small_action(
                        p,
                        format!("{prefix}repeat-plus"),
                        "＋",
                        |s: &mut State| s.adjust_repeat_after(1),
                    ))
                    .child(
                        text(match mode {
                            1 => "天",
                            2 | 3 => "周",
                            4 => "个月",
                            _ => "年",
                        })
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted),
                    ),
            )
            // 按完成日推进（when done）：未完成时从完成当天起算下一次。
            .child({
                let active = s.repeat_draft_from_done;
                row().gap(SPACE_SM).center_y().child(
                    el().key(format!("{prefix}repeat-from-done"))
                        .role("button")
                        .focusable(true)
                        .label("按完成日推进")
                        .checked(active)
                        .h(22.0)
                        .px(SPACE_MD)
                        .center()
                        .radius(RADIUS)
                        .border(1.0, if active { p.accent } else { p.stroke })
                        .fill(if active { p.accent_soft() } else { p.control })
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(|s: &mut State| s.toggle_repeat_from_done())
                        .child(
                            text("按完成日推进")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(if active { p.accent } else { p.muted }),
                        ),
                )
            })
            .child(
                row()
                    .key(format!("{prefix}repeat-end"))
                    .gap(SPACE_SM)
                    .center_y()
                    .child(
                        text("结束")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    )
                    .child(widgets::segmented(
                        p,
                        format!("{prefix}repeat-end-type"),
                        &["永不", "按日期", "按次数"],
                        s.repeat_draft_end_type.clamp(0, 2) as usize,
                        |s: &mut State, index| s.set_repeat_end_type(index as i32),
                    )),
            );
        match s.repeat_draft_end_type {
            1 => {
                editor = editor.child(
                    TextInput::new(&s.repeat_end_input)
                        .placeholder("结束日期，如 2027-01-31")
                        .plain()
                        .width(None)
                        .height(24.0)
                        .on_edit(|s: &mut State| &mut s.repeat_end_input)
                        .on_submit(|s: &mut State, _| s.save_repeat_draft())
                        .build(kit),
                );
            }
            2 => {
                editor = editor.child(
                    row()
                        .gap(SPACE_SM)
                        .center_y()
                        .child(
                            text("再重复")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.muted),
                        )
                        .child(small_action(
                            p,
                            format!("{prefix}repeat-end-minus"),
                            "−",
                            |s| s.adjust_repeat_end_param(-1),
                        ))
                        .child(
                            text(s.repeat_draft_end_param.max(1).to_string())
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.ink)
                                .w(28.0),
                        )
                        .child(small_action(
                            p,
                            format!("{prefix}repeat-end-plus"),
                            "＋",
                            |s| s.adjust_repeat_end_param(1),
                        ))
                        .child(
                            text("次")
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.muted),
                        ),
                );
            }
            _ => {}
        }
        editor = editor.child(
            row()
                .gap(SPACE_SM)
                .justify_end()
                .child(small_action(
                    p,
                    format!("{prefix}repeat-off"),
                    "清除",
                    |s: &mut State| {
                        s.set_repeat_draft_mode(0);
                        s.save_repeat_draft();
                    },
                ))
                .child(small_action(
                    p,
                    format!("{prefix}repeat-save"),
                    "保存重复",
                    |s: &mut State| s.save_repeat_draft(),
                )),
        );
    } else {
        editor = editor.child(row().justify_end().child(small_action(
            p,
            format!("{prefix}repeat-clear"),
            "关闭",
            |s| s.close_repeat_editor(),
        )));
    }
    editor
}

fn project_pick_row(
    p: &Palette,
    title: &str,
    id: Option<i64>,
    current: Option<i64>,
    dot: Option<Color>,
) -> El {
    let active = current == id;
    row()
        .key(format!("detail-project-{title}"))
        .role("button")
        .focusable(true)
        .label(title.to_string())
        .w_full()
        .h(26.0)
        .px(SPACE_SM)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS)
        .fill(if active {
            p.accent_soft()
        } else {
            widgets::NONE
        })
        .hover(p.hover)
        .on_press(move |s: &mut State| s.set_task_project(id))
        .child(match dot {
            Some(color) => icon(&icons::FOLDER, ICON_XS).color(color),
            None => icon(&icons::INBOX, ICON_XS).color(p.faint),
        })
        .child(
            text(title.to_string())
                .font(theme::style(theme::TEXT_SMALL))
                .color(if active { p.accent } else { p.muted })
                .grow(1.0)
                .truncate(),
        )
}

fn description(s: &State, p: &Palette, kit: &rune_kit::Kit) -> El {
    let empty = s.detail_desc.text.trim().is_empty();
    let mut section = col()
        .key("detail-description")
        .w_full()
        .gap(SPACE_SM)
        .child(section_title(
            p,
            &icons::SQUARE_PEN,
            "描述",
            Some(("detail-desc-edit", "编辑", |s: &mut State| {
                s.detail_desc_editing = true
            })),
        ));
    if s.detail_desc_editing || empty {
        section = section.child(
            TextArea::new(&s.detail_desc)
                .plain()
                .width(None)
                .rows(4)
                .placeholder("补充说明…（支持 Markdown：**粗体**、列表、`代码`）")
                .on_edit(|s: &mut State| &mut s.detail_desc)
                .on_blur(|s: &mut State, _| {
                    s.save_detail();
                    s.detail_desc_editing = false;
                })
                .build(kit),
        );
    } else {
        // 展示态封顶 256（Tauri max-h-64）并在块内滚动；停留满设置档后弹全量预览。
        section = section.child(
            el().key("detail-desc-preview")
                .w_full()
                .max_h(256.0)
                .radius(RADIUS)
                .clip_rounded(RADIUS)
                .scroll(rune::ScrollSpec::default())
                .scroll_with_bar(p)
                .hover(p.hover)
                .on_layout(|s: &mut State, rect: [f32; 4]| s.desc_rect.set(Some(rect)))
                .on_hover_change(|s: &mut State, inside: bool, _: &mut rune::Tx| {
                    s.set_desc_hover(inside)
                })
                .on_press(|s: &mut State| s.detail_desc_editing = true)
                .child(
                    el().w_full()
                        .px(SPACE_SM)
                        .py(SPACE_XS)
                        .on_layout(|s: &mut State, rect: [f32; 4]| s.desc_content_h.set(rect[3]))
                        .child(crate::views::markdown::render(
                            &s.detail_desc.text,
                            p,
                            theme::FONT_SM,
                        )),
                ),
        );
    }
    section_panel(p, section)
}

fn labels_section(
    s: &State,
    p: &Palette,
    detail: &orbit_core::api::todo_api::TodoTaskDetail,
    kit: &rune_kit::Kit,
) -> El {
    let mut attached = row().w_full().gap(SPACE_XS).min_w(0.0);
    if detail.labels.is_empty() {
        attached = attached.child(
            text("暂无标签")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint),
        );
    }
    for item in &detail.labels {
        let label_id = item.label.id;
        let color = parse_hex(&item.label.hex_color, p.accent);
        attached = attached.child(
            row()
                .key(format!("detail-label-{}", label_id))
                .role("button")
                .label(format!("移除标签 {}", item.label.title))
                .help(format!("点击移除标签：{}", item.label.title))
                .focusable(true)
                .h(20.0)
                .px(SPACE_SM)
                .gap(SPACE_XS)
                .center_y()
                .min_w(0.0)
                .shrink()
                .radius(RADIUS_PILL)
                .fill(p.hover)
                .hover(p.hover_strong)
                .press(p.press)
                .on_press(move |s: &mut State| s.toggle_task_label(label_id))
                .child(el().size(6.0, 6.0).radius(3.0).fill(color))
                .child(
                    text(item.label.title.clone())
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted)
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                )
                .child(icon(&icons::X, 10.0).color(p.faint)),
        );
    }

    let mut section = col()
        .key("detail-labels")
        .w_full()
        .gap(SPACE_SM)
        .child(section_title(
            p,
            &icons::TAG,
            "标签",
            Some((
                "detail-labels-toggle",
                if s.detail_labels_open {
                    "收起"
                } else {
                    "选择"
                },
                |s: &mut State| s.detail_labels_open = !s.detail_labels_open,
            )),
        ))
        .child(attached)
        .child(
            row()
                .key("detail-label-add")
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    TextInput::new(&s.label_input)
                        .placeholder("新建标签，回车添加")
                        .plain()
                        .width(None)
                        .height(26.0)
                        .on_edit(|s: &mut State| &mut s.label_input)
                        .on_submit(|s: &mut State, _| s.create_and_attach_label())
                        .build(kit),
                ),
        );
    if s.detail_labels_open {
        let mut picker = col()
            .key("detail-label-picker")
            .w_full()
            .gap(2.0)
            .pt(SPACE_XS);
        let linked: std::collections::HashSet<i64> =
            detail.labels.iter().map(|l| l.label.id).collect();
        let labels = s
            .snapshot
            .as_ref()
            .map(|s| s.labels.as_slice())
            .unwrap_or(&[]);
        for label in labels {
            let id = label.id;
            let title = label.title.as_str();
            let on = linked.contains(&id);
            picker = picker.child(
                row()
                    .key(format!("detail-label-pick-{id}"))
                    .role("checkbox")
                    .focusable(true)
                    .label(title)
                    .checked(on)
                    .w_full()
                    .h(26.0)
                    .px(SPACE_SM)
                    .gap(SPACE_SM)
                    .center_y()
                    .radius(RADIUS)
                    .fill(if on { p.accent_soft() } else { widgets::NONE })
                    .hover(p.hover)
                    .on_press(move |s: &mut State| s.toggle_task_label(id))
                    .child(
                        icon(if on { &icons::CHECK } else { &icons::SQUARE }, ICON_XS)
                            .color(if on { p.accent } else { p.faint }),
                    )
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(parse_hex(&label.hex_color, p.accent)),
                    )
                    .child(
                        text(title)
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(if on { p.accent } else { p.muted })
                            .grow(1.0)
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    ),
            );
        }
        section = section.child(picker);
    }
    section_panel(p, section)
}

/// 关联任务：搜索候选 + 当前关联列表（双向）。
fn relations_section(s: &State, p: &Palette, kit: &rune_kit::Kit) -> El {
    let Some(data) = s.detail_data.as_ref() else {
        return el();
    };
    let task_id = data.task_id;
    let mut rows = col().key("detail-relations").w_full().gap(2.0);
    if data.relations.is_empty() {
        rows = rows.child(
            text("无关联任务")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .pl(SPACE_XS),
        );
    }
    for relation in &data.relations {
        let other_id = if relation.task_id == task_id {
            relation.other_task_id
        } else {
            relation.task_id
        };
        let title = s
            .snapshot
            .as_ref()
            .and_then(|snapshot| {
                snapshot
                    .task_by_id
                    .get(&other_id)
                    .and_then(|index| snapshot.tasks.get(*index))
            })
            .map(|task| task.title.clone())
            .unwrap_or_else(|| format!("任务 #{other_id}"));
        let link_id = relation.id;
        let open_id = other_id;
        rows = rows.child(
            row()
                .key(format!("relation-row-{link_id}"))
                .w_full()
                .h(26.0)
                .px(SPACE_SM)
                .gap(SPACE_SM)
                .center_y()
                .child(icon(&icons::LINK, ICON_XS).color(p.muted))
                .child(
                    el().grow(1.0)
                        .min_w(0.0)
                        .shrink()
                        .h(22.0)
                        .center_y()
                        .role("button")
                        .label(format!("打开关联任务 {title}"))
                        .help("打开关联任务")
                        .focusable(true)
                        .radius(RADIUS_INNER)
                        .hover(p.hover)
                        .press(p.press)
                        .on_press(move |s: &mut State| s.open_detail(open_id))
                        .child(
                            text(title)
                                .font(theme::style(theme::TEXT_SMALL))
                                .color(p.ink)
                                .min_w(0.0)
                                .truncate(),
                        ),
                )
                .child(
                    text(relation_type_label(&relation.relation_type))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted),
                )
                .child(widgets::icon_button_small(
                    s,
                    p,
                    format!("relation-del-{link_id}"),
                    &icons::X,
                    "移除关联",
                    false,
                    move |s: &mut State| s.remove_relation(link_id),
                )),
        );
    }
    let candidates = s.relation_candidates();
    let mut section = col()
        .key("detail-relations-section")
        .w_full()
        .gap(SPACE_SM)
        .child(section_title(p, &icons::LINK, "关联任务", None))
        .child(rows)
        .child(
            TextInput::new(&s.relation_input)
                .placeholder("搜索任务标题添加关联…")
                .plain()
                .width(None)
                .height(26.0)
                .on_edit(|s: &mut State| &mut s.relation_input)
                .build(kit),
        );
    if !candidates.is_empty() {
        let mut list = col().key("relation-candidates").w_full().gap(1.0);
        for (id, title) in candidates {
            list = list.child(
                row()
                    .key(format!("relation-candidate-{id}"))
                    .role("button")
                    .label(format!("添加关联 {title}"))
                    .help("添加关联任务")
                    .focusable(true)
                    .w_full()
                    .h(26.0)
                    .px(SPACE_SM)
                    .radius(RADIUS)
                    .hover(p.hover)
                    .press(p.press)
                    .center_y()
                    .on_press(move |s: &mut State| s.add_relation(id))
                    .child(
                        text(title)
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.muted)
                            .truncate(),
                    ),
            );
        }
        section = section.child(list);
    }
    section_panel(p, section)
}

fn subtasks_section(
    s: &State,
    p: &Palette,
    detail: &orbit_core::api::todo_api::TodoTaskDetail,
    kit: &rune_kit::Kit,
    data: &DetailData,
) -> El {
    let done = data.subtask_done;
    let mut list = col().key("detail-subtasks").w_full().gap(2.0);
    for &(index, depth) in &data.subtask_rows {
        let Some(item) = detail.subtasks.get(index) else {
            continue;
        };
        let id = item.id;
        let is_done = item.done != 0;
        let editing = s.subtask_edit_id == Some(id);
        let title_text = item.title.clone();
        let parent_uuid = item.parent_uuid.clone();
        let grandparent_uuid = parent_uuid.as_ref().and_then(|parent| {
            detail
                .subtasks
                .iter()
                .find(|candidate| &candidate.uuid == parent)
                .and_then(|candidate| candidate.parent_uuid.clone())
        });
        let mut line = row()
            .key(format!("detail-subtask-{id}"))
            .w_full()
            .h(28.0)
            .pl(SPACE_SM + depth as f32 * 14.0)
            .gap(SPACE_SM)
            .center_y()
            .child(widgets::checkbox(
                p,
                format!("subtask-check-{id}"),
                is_done,
                format!("完成 {}", item.title),
                None,
                move |s: &mut State| s.toggle_subtask(id, !is_done),
            ));
        if editing {
            line = line.child(
                el().grow(1.0).min_w(0.0).center_y().child(
                    TextInput::new(&s.subtask_edit_input)
                        .placeholder("子任务标题，回车保存")
                        .plain()
                        .width(None)
                        .height(26.0)
                        .on_edit(|s: &mut State| &mut s.subtask_edit_input)
                        .on_submit(|s: &mut State, _| s.commit_subtask_edit())
                        .build(kit),
                ),
            );
        } else {
            let title = title_text.clone();
            line = line.child(
                text(item.title.clone())
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(if is_done { p.faint } else { p.ink })
                    .grow(1.0)
                    .truncate()
                    .role("button")
                    .label(format!("编辑子任务 {}", item.title))
                    .help("点击编辑子任务标题")
                    .focusable(true)
                    .hover(p.hover)
                    .on_press(move |s: &mut State| s.begin_subtask_edit(id, &title)),
            );
        }
        line = line.child({
            let menu_key = format!("subtask-menu-{id}");
            let glyph = match s.icon_pose(&menu_key) {
                Some(pose) => icon(&icons::ELLIPSIS, ICON_XS)
                    .color(p.muted)
                    .transform_matrix(pose.matrix()),
                None => icon(&icons::ELLIPSIS, ICON_XS).color(p.muted),
            };
            el().key(menu_key.clone())
                .role("button")
                .focusable(true)
                .label("子任务操作")
                .size(24.0, 24.0)
                .center()
                .radius(RADIUS)
                .hover(p.hover)
                .hover_group()
                .on_hover_change(widgets::icon_hover_play(menu_key))
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    s.open_subtask_menu(
                        id,
                        parent_uuid.clone(),
                        grandparent_uuid.clone(),
                        title_text.clone(),
                        tx,
                    )
                })
                .child(glyph)
        });
        list = list.child(line);
    }
    if detail.subtasks.is_empty() {
        list = list.child(
            text("暂无子任务")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .pl(SPACE_XS),
        );
    }
    // 目标父级提示条（「添加到某子任务下」期间常驻，可原位取消）。
    let parent_hint = if let Some(parent) = &s.subtask_parent_uuid {
        let _ = parent;
        row()
            .key("subtask-parent-hint")
            .w_full()
            .h(24.0)
            .gap(SPACE_XS)
            .center_y()
            .child(
                text(format!("将添加到「{}」下", s.subtask_parent_label))
                    .font(theme::style(theme::TEXT_XS))
                    .color(p.accent),
            )
            .child(el().grow(1.0))
            .child(
                el().key("subtask-parent-cancel")
                    .role("button")
                    .label("取消")
                    .help("取消挂到该子任务下")
                    .focusable(true)
                    .h(22.0)
                    .px(SPACE_SM)
                    .center()
                    .radius(RADIUS_INNER)
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(|s: &mut State| s.clear_subtask_parent())
                    .child(
                        text("取消")
                            .font(theme::style(theme::TEXT_XS))
                            .color(p.muted),
                    ),
            )
    } else {
        el()
    };
    col()
        .key("detail-subtasks-section")
        .w_full()
        .gap(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .padding(SPACE_LG)
        .child(section_title(p, &icons::LIST_TODO, "子任务", None))
        .child(
            text(format!("{done}/{}", detail.subtasks.len()))
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.faint),
        )
        .child(list)
        .child(parent_hint)
        .child(
            TextInput::new(&s.subtask_input)
                .placeholder(if s.subtask_parent_uuid.is_some() {
                    "添加子任务，回车确认（挂到上级下）"
                } else {
                    "添加子任务，回车确认"
                })
                .plain()
                .width(None)
                .height(26.0)
                .on_edit(|s: &mut State| &mut s.subtask_input)
                .on_submit(|s: &mut State, _| s.add_subtask())
                .build(kit)
                .key("subtask-add-input"),
        )
}

fn reminders_section(
    s: &State,
    p: &Palette,
    detail: &orbit_core::api::todo_api::TodoTaskDetail,
    kit: &rune_kit::Kit,
) -> El {
    let now = chrono::Local::now().timestamp_millis();
    let mut list = col().key("detail-reminders").w_full().gap(2.0);
    for item in &detail.reminders {
        let id = item.id;
        let constant = item.is_constant != 0;
        // Tauri 同口径：未完成任务且已到期 → BellRing + destructive 文案。
        let fired = detail.task.done == 0 && item.remind_at <= now;
        list = list.child(
            row()
                .key(format!("detail-reminder-{id}"))
                .w_full()
                .h(26.0)
                .px(SPACE_SM)
                .gap(SPACE_SM)
                .center_y()
                .child(
                    icon(
                        if fired {
                            &icons::BELL_RING
                        } else {
                            &icons::BELL
                        },
                        ICON_XS,
                    )
                    .color(if fired { p.danger } else { p.warn }),
                )
                .child(
                    text(logic::format_relative(item.remind_at, now))
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(if fired { p.danger } else { p.ink })
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                )
                .child(
                    text(if constant {
                        format!(
                            "{} · {}",
                            logic::format_local_datetime(item.remind_at),
                            logic::format_constant_interval(item.constant_interval_ms)
                        )
                    } else {
                        logic::format_local_datetime(item.remind_at)
                    })
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(if constant { p.accent } else { p.faint })
                    .grow(1.0)
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
                )
                .child(widgets::icon_button_small(
                    s,
                    p,
                    format!("reminder-edit-{id}"),
                    &icons::SQUARE_PEN,
                    "编辑提醒",
                    s.reminder_edit_id == Some(id),
                    move |s: &mut State| {
                        s.open_reminder_editor(id, item_remind_at(s, id), constant, interval(s, id))
                    },
                ))
                .child(widgets::icon_button_small(
                    s,
                    p,
                    format!("reminder-del-{id}"),
                    &icons::X,
                    "删除提醒",
                    false,
                    move |s: &mut State| s.open_reminder_delete(id),
                )),
        );
        if s.reminder_edit_id == Some(id) {
            list = list.child(reminder_inline_editor(s, p, kit));
        }
    }
    if detail.reminders.is_empty() {
        list = list.child(
            text("无提醒")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .pl(SPACE_XS),
        );
    }
    // 相对截止档：结束时 / 截止当天 09:00 / 截止前 1h·30m·15m（同刻去重，Argus 口径）。
    let presets = logic::reminder_presets(
        detail.task.due_date,
        detail.task.start_date,
        detail.task.duration_minutes,
    );
    let mut relative = col().key("detail-reminder-relative").w_full().gap(SPACE_XS);
    for chunk in presets.chunks(2) {
        let mut line = row().w_full().gap(SPACE_XS);
        for (index, (label, time, at)) in chunk.iter().enumerate() {
            let label = match time {
                Some(hm) => format!("{label} {hm}"),
                None => label.clone(),
            };
            let at = *at;
            line = line.child(
                el().key(format!("remind-rel-{index}-{at}"))
                    .role("button")
                    .focusable(true)
                    .label(label.clone())
                    .h(22.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .border(1.0, p.stroke)
                    .fill(p.control)
                    .hover(p.control_hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| s.add_reminder_at(at))
                    .child(
                        text(label)
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted)
                            .min_w(0.0)
                            .truncate(),
                    ),
            );
        }
        relative = relative.child(line);
    }
    let mut section = col()
        .key("detail-reminders-section")
        .w_full()
        .gap(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .padding(SPACE_LG)
        .child(section_title(p, &icons::BELL, "提醒", None))
        .child(list)
        .child(
            TextInput::new(&s.reminder_input)
                .placeholder("提醒时间，如 2026-12-31 09:00（空 = 1 小时后）")
                .plain()
                .width(None)
                .height(26.0)
                .on_edit(|s: &mut State| &mut s.reminder_input)
                .on_submit(|s: &mut State, _| s.add_reminder())
                .build(kit),
        )
        .child({
            // 四档预设两行两列：窄详情栏 / 大字号下每个按钮可收缩并截断文案，
            // 避免固定内边距的 4 连按钮把行宽撑出详情卡（高 DPI 矩阵回归）。
            let preset_btn = |key: &'static str, label: &'static str, f: fn(&mut State)| {
                el().key(key)
                    .role("button")
                    .focusable(true)
                    .label(label)
                    .h(26.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .px(SPACE_SM)
                    .center()
                    .radius(RADIUS_PILL)
                    .border(1.0, p.stroke)
                    .fill(p.control)
                    .hover_fill(p.control_hover)
                    .press_fill(p.press)
                    .on_press(f)
                    .child(
                        text(label)
                            .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                            .color(p.muted)
                            .min_w(0.0)
                            .truncate(),
                    )
            };
            col()
                .key("detail-reminder-presets")
                .w_full()
                .gap(SPACE_XS)
                .child(
                    row()
                        .w_full()
                        .gap(SPACE_XS)
                        .child(preset_btn("remind-1h", "1 小时后", |s| {
                            s.add_reminder_preset(0)
                        }))
                        .child(preset_btn("remind-tonight", "今晚 18:00", |s| {
                            s.add_reminder_preset(1)
                        })),
                )
                .child(
                    row()
                        .w_full()
                        .gap(SPACE_XS)
                        .child(preset_btn("remind-tomorrow", "明天 9:00", |s| {
                            s.add_reminder_preset(2)
                        }))
                        .child(preset_btn("remind-3d", "3 天后", |s| {
                            s.add_reminder_preset(3)
                        })),
                )
        });
    if !presets.is_empty() {
        section = section.child(relative);
    }
    section
}

/// 提醒行内编辑：时间草稿 + 持续提醒开关 + 间隔档（1/5/10/15/30/60 分钟）。
fn reminder_inline_editor(s: &State, p: &Palette, kit: &rune_kit::Kit) -> El {
    const INTERVAL_MINUTES: [i64; 6] = [1, 5, 10, 15, 30, 60];
    let mut editor = col()
        .key("reminder-editor")
        .w_full()
        .gap(SPACE_XS)
        .pl(SPACE_LG)
        .child(
            TextInput::new(&s.reminder_edit_input)
                .placeholder("提醒时间 YYYY-MM-DD HH:mm")
                .plain()
                .width(None)
                .height(24.0)
                .on_edit(|s: &mut State| &mut s.reminder_edit_input)
                .on_submit(|s: &mut State, _| s.save_reminder_editor())
                .build(kit),
        )
        .child({
            let active = s.reminder_constant;
            row().gap(SPACE_SM).center_y().child(
                el().key("reminder-constant")
                    .role("button")
                    .focusable(true)
                    .label("持续提醒")
                    .checked(active)
                    .h(22.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .border(1.0, if active { p.accent } else { p.stroke })
                    .fill(if active { p.accent_soft() } else { p.control })
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(move |s: &mut State| s.set_reminder_constant(!active))
                    .child(
                        text("持续提醒")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(if active { p.accent } else { p.muted }),
                    ),
            )
        });
    if s.reminder_constant {
        let current = s.reminder_interval_min;
        let index = INTERVAL_MINUTES
            .iter()
            .position(|minutes| *minutes == current)
            .unwrap_or(1);
        editor = editor.child(
            row()
                .gap(SPACE_SM)
                .center_y()
                .child(widgets::segmented(
                    p,
                    "reminder-interval",
                    &["1", "5", "10", "15", "30", "60"],
                    index,
                    |s: &mut State, index| s.set_reminder_interval(INTERVAL_MINUTES[index]),
                ))
                .child(
                    text("分钟")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.muted),
                ),
        );
    }
    editor.child(
        row()
            .justify_end()
            .gap(SPACE_SM)
            .child(small_action(
                p,
                "reminder-cancel",
                "取消",
                |s: &mut State| s.cancel_reminder_editor(),
            ))
            .child(small_action(
                p,
                "reminder-save",
                "保存",
                |s: &mut State| s.save_reminder_editor(),
            )),
    )
}

/// 行内编辑打开时取该提醒的当前时刻（避免闭包借用已借出的 list 数据）。
fn item_remind_at(s: &State, id: i64) -> i64 {
    s.detail_data
        .as_ref()
        .and_then(|d| d.detail.as_ref())
        .and_then(|d| d.reminders.iter().find(|row| row.id == id))
        .map(|row| row.remind_at)
        .unwrap_or_else(logic::now_ms)
}

/// 行内编辑打开时取该提醒的持续间隔（分钟）。
fn interval(s: &State, id: i64) -> i64 {
    s.detail_data
        .as_ref()
        .and_then(|d| d.detail.as_ref())
        .and_then(|d| d.reminders.iter().find(|row| row.id == id))
        .map(|row| (row.constant_interval_ms / 60_000).clamp(1, 60))
        .unwrap_or(5)
}

fn attachments_section(s: &State, p: &Palette) -> El {
    let mut list = col().key("detail-attachments").w_full().gap(2.0);
    let attachments = s
        .detail_data
        .as_ref()
        .map(|d| d.attachments.as_slice())
        .unwrap_or(&[]);
    for item in attachments {
        let link_id = item.link_id;
        let hash = item.hash.clone();
        let name = item.original_name.clone();
        let is_image = item.mime_type.starts_with("image/");
        let preview_hash = hash.clone();
        let preview_name = name.clone();
        // 图片附件：本地已解码时画 22×22 缩略图，点开 lightbox；否则沿用文件行。
        let leading = s
            .attachment_thumbs
            .get(&hash)
            .filter(|_| is_image && item.is_local_cached != 0)
            .map(|image| {
                el().size(22.0, 22.0)
                    .radius(RADIUS)
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fill)
            })
            .unwrap_or_else(|| icon(&icons::PAPERCLIP, ICON_XS).color(p.muted));
        let mut entry = row()
            .key(format!("detail-attachment-{link_id}"))
            .role("button")
            .label(format!("打开附件 {}", item.original_name))
            .help(format!("打开附件：{}", item.original_name))
            .w_full()
            .h(28.0)
            .px(SPACE_SM)
            .gap(SPACE_SM)
            .center_y()
            .radius(RADIUS)
            .hover(p.hover)
            .press(p.press)
            .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                if is_image && s.attachment_thumbs.contains_key(&hash) {
                    s.open_attachment_preview(preview_hash.clone(), preview_name.clone());
                    tx.focus("attachment-preview-close", false);
                } else {
                    s.open_attachment(hash.clone(), name.clone());
                }
            })
            .child(leading)
            .child(
                text(item.original_name.clone())
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.ink)
                    .grow(1.0)
                    .truncate(),
            )
            .child(
                text(format_bytes(item.size_bytes))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint),
            );
        // 未缓存（云端未落地）的附件行给「立即同步」入口（GPUI 同语义）。
        if item.is_local_cached == 0 {
            entry = entry.child(
                el().key(format!("attachment-sync-{link_id}"))
                    .role("button")
                    .focusable(true)
                    .label("立即同步")
                    .help("立即从云端拉取该附件")
                    .h(20.0)
                    .px(SPACE_XS)
                    .center()
                    .radius(RADIUS)
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(|s: &mut State| s.run_sync_now())
                    .child(
                        text("立即同步")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.accent),
                    ),
            );
        }
        entry = entry.child(widgets::icon_button_small(
            s,
            p,
            format!("attachment-del-{link_id}"),
            &icons::X,
            "移除附件",
            false,
            move |s: &mut State| s.ask_remove_attachment(link_id),
        ));
        list = list.child(entry);
    }
    if attachments.is_empty() {
        list = list.child(
            text("把文件拖到详情面板即可添加附件")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .pl(SPACE_XS),
        );
    }
    col()
        .key("detail-attachments-section")
        .w_full()
        .gap(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .padding(SPACE_LG)
        .child(section_title(p, &icons::PAPERCLIP, "附件", None))
        .child(list)
        .child(
            row().justify_end().child(
                el().key("attachment-pick")
                    .role("button")
                    .label("添加附件")
                    .help("选择本地文件挂到任务")
                    .focusable(true)
                    .h(24.0)
                    .px(SPACE_MD)
                    .center()
                    .radius(RADIUS)
                    .hover(p.hover)
                    .press(p.press)
                    .on_press(|_: &mut State, tx: &mut rune::Tx| {
                        tx.open_file(
                            rune::FileDialogOptions {
                                title: "选择附件".to_string(),
                                ..Default::default()
                            },
                            |s: &mut State, result, _| {
                                if let Ok(Some(path)) = result {
                                    s.add_attachments(&[path]);
                                }
                            },
                        );
                    })
                    .child(
                        text("添加附件")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted),
                    ),
            ),
        )
}

fn comments_section(
    s: &State,
    p: &Palette,
    detail: &orbit_core::api::todo_api::TodoTaskDetail,
    kit: &rune_kit::Kit,
) -> El {
    let now = chrono::Local::now().timestamp_millis();
    let palette = *p;
    let total = detail.comments.len();
    let version = (total as u64)
        ^ ((detail.comments.first().map(|c| c.id).unwrap_or(0) as u64) << 16)
        ^ ((detail.comments.last().map(|c| c.id).unwrap_or(0) as u64) << 32)
        ^ s.snapshot_gen;
    // 评论全量虚拟化（可变高，按 key 记忆）：不再 30 条分页 / 600 条封顶，
    // 只构建详情视口 ± 两屏内的评论行。
    let list = if total == 0 {
        col().key("detail-comments").w_full().gap(SPACE_SM).child(
            text("暂无评论")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint)
                .pl(SPACE_XS),
        )
    } else {
        col()
            .key("detail-comments")
            .w_full()
            .gap(SPACE_SM)
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                total,
                46.0,
                |s: &State, i| {
                    let id = s
                        .detail_data
                        .as_ref()
                        .and_then(|data| data.detail.as_ref())
                        .and_then(|detail| detail.comments.get(i))
                        .map(|comment| comment.id)
                        .unwrap_or(0);
                    format!("detail-comment-{id}").into()
                },
                move |s: &State, i| {
                    let Some(comment) = s
                        .detail_data
                        .as_ref()
                        .and_then(|data| data.detail.as_ref())
                        .and_then(|detail| detail.comments.get(i))
                    else {
                        return el();
                    };
                    comment_row(s, &palette, comment, now)
                },
            )
            .virtual_overscan(0.75, 0.35)
            .virtual_rows_version(version)
    };
    col()
        .key("detail-comments-section")
        .w_full()
        .gap(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .padding(SPACE_LG)
        .child(section_title(p, &icons::MESSAGE_SQUARE, "评论", None))
        .child(list)
        .child(
            TextArea::new(&s.comment_input)
                .placeholder("添加评论（Ctrl+Enter 提交）")
                .plain()
                .width(None)
                .rows(2)
                .max_height(120.0)
                .return_inserts_newline(true)
                .on_edit(|s: &mut State| &mut s.comment_input)
                .on_submit(|s: &mut State, _| s.add_comment())
                .build(kit)
                .key("detail-comment-input"),
        )
}

/// 单条评论行（可变高；虚拟窗口按 key 记忆高度）。
fn comment_row(
    s: &State,
    p: &Palette,
    item: &orbit_core::models::business::TodoComment,
    now: i64,
) -> El {
    let id = item.id;
    row()
        .key(format!("detail-comment-{id}"))
        .w_full()
        .gap(SPACE_SM)
        .child(el().size(1.0, 26.0).fill(p.stroke))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(item.content.as_str())
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.ink)
                        .wrap(),
                )
                .child(
                    text(logic::format_relative(item.created_at, now))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        )
        .child(widgets::icon_button_small(
            s,
            p,
            format!("comment-del-{id}"),
            &icons::X,
            "删除评论",
            false,
            move |s: &mut State| s.open_comment_delete(id),
        ))
}

fn activity_section(s: &State, p: &Palette, data: Option<&DetailData>) -> El {
    let now = chrono::Local::now().timestamp_millis();
    let mut list = col().key("detail-activity").w_full().gap(2.0);
    let rows = data.map(|d| d.activity.as_slice()).unwrap_or(&[]);
    for (index, item) in rows.iter().enumerate() {
        // 摘要由装载期一次解析（`activity_summaries`），渲染期不再逐行 JSON parse。
        let changes = data
            .and_then(|d| d.activity_summaries.get(index))
            .and_then(|summary| summary.as_deref());
        let mut entry = col()
            .key(format!("activity-{}", item.id))
            .w_full()
            .gap(1.0)
            .py(SPACE_XXS)
            .child(
                row()
                    .w_full()
                    .h(20.0)
                    .gap(SPACE_SM)
                    .center_y()
                    .child(
                        text(activity_label(&item.action))
                            .font(theme::style(theme::TEXT_XS))
                            .color(p.muted)
                            .grow(1.0),
                    )
                    .child(
                        text(logic::format_relative(item.created_at, now))
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    ),
            );
        if let Some(summary) = changes {
            entry = entry.child(
                text(summary)
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.faint)
                    .truncate(),
            );
        }
        list = list.child(entry);
    }
    if rows.is_empty() {
        list = list.child(
            text("暂无活动记录")
                .font(theme::style(theme::TEXT_XS))
                .color(p.faint),
        );
    }
    let has_more = rows.len() as i64 >= s.detail_activity_limit;
    let mut section = col()
        .key("detail-activity-section")
        .w_full()
        .gap(SPACE_SM)
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .padding(SPACE_LG)
        .child(section_title(p, &icons::CLOCK, "活动", None))
        .child(list);
    if has_more {
        section = section.child(
            row()
                .key("activity-load-more")
                .w_full()
                .justify_center()
                .on_press(|s: &mut State| s.load_more_activity())
                .child(
                    text("加载更多活动")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.accent),
                ),
        );
    }
    section
}

fn activity_label(action: &str) -> &'static str {
    match action {
        "create" => "创建",
        "update" => "更新",
        "complete" => "完成",
        "uncomplete" => "取消完成",
        "delete" => "删除",
        "restore" => "恢复",
        "subtask_add" => "子任务",
        "subtask_delete" => "删子任务",
        "comment_add" => "评论",
        "comment_delete" => "删评论",
        "reminder_add" => "提醒",
        "reminder_delete" => "删提醒",
        "attachment_delete" => "删附件",
        _ => "操作",
    }
}

/// Apple 风格内嵌分组卡：20→18pt 同心圆角、hairline、card_soft tile 底。
fn section_panel(p: &Palette, section: El) -> El {
    section
        .radius(RADIUS_CARD_INNER)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
        .padding(SPACE_LG)
}

fn prop_row(
    p: &Palette,
    ic: &'static rune::Icon,
    label: &'static str,
    value: &str,
    value_color: rune::Color,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(format!("prop-{label}"))
        .w_full()
        .gap(SPACE_SM)
        .center_y()
        .child(icon(ic, ICON_XS).color(p.faint))
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(p.muted)
                .w(56.0),
        )
        .child(
            el().key(format!("prop-value-{label}"))
                .h(30.0)
                .px(SPACE_MD)
                .grow(1.0)
                .radius(10.0)
                .hover(p.hover)
                .on_press(on_press)
                .child(
                    text(value.to_string())
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(value_color)
                        .truncate(),
                ),
        )
}

fn small_action(
    p: &Palette,
    key: impl Into<String>,
    label: &'static str,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .focusable(true)
        .label(label)
        .h(26.0)
        .px(SPACE_LG)
        .center()
        .radius(RADIUS_PILL)
        .border(1.0, p.stroke)
        .fill(p.control)
        .hover_fill(p.control_hover)
        .press_fill(p.press)
        .on_press(on_press)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(p.muted),
        )
}

#[allow(clippy::type_complexity)] // 原语签名：标题按钮（key/文案/动作）
fn section_title(
    p: &Palette,
    ic: &'static rune::Icon,
    label: &'static str,
    action: Option<(&'static str, &'static str, fn(&mut State))>,
) -> El {
    let mut r = row()
        .key(format!("detail-section-{label}"))
        .w_full()
        .gap(SPACE_SM)
        .center_y()
        .child(icon(ic, ICON_SM).color(p.faint))
        .child(
            text(label)
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(p.muted),
        )
        .child(el().grow(1.0));
    if let Some((key, text_label, f)) = action {
        r = r.child(
            el().key(key)
                .role("button")
                .focusable(true)
                .label(text_label)
                .h(20.0)
                .px(SPACE_SM)
                .center()
                .radius(RADIUS)
                .hover(p.hover)
                .on_press(f)
                .child(
                    text(text_label)
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        );
    }
    r
}

fn today_plus(days: i64) -> i64 {
    logic::day_start(logic::local_today_zero()) + days * 86_400_000 + 18 * 3_600_000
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

fn format_bytes(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// 关联类型中文标签（与 Tauri `RELATION_TYPE_LABEL` 同源；`related` 为旧值别名）。
fn relation_type_label(kind: &str) -> &'static str {
    match kind {
        "subtask" => "子任务",
        "blocks" => "阻塞",
        "blocked_by" => "被阻塞",
        "relates_to" | "related" => "关联",
        "duplicates" => "重复于",
        "duplicated_by" => "重复项",
        _ => "关联",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::models::business::TodoSubtask;

    fn sub(id: i64, uuid: &str, parent: Option<&str>) -> TodoSubtask {
        TodoSubtask {
            id,
            uuid: uuid.into(),
            task_id: 1,
            title: format!("s{id}"),
            done: 0,
            done_at: None,
            position: 0.0,
            parent_uuid: parent.map(str::to_string),
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        }
    }

    /// 子任务树 DFS：父子缩进、悬空父按顶层、根按输入顺序。
    #[test]
    fn flatten_subtasks_orders_by_tree_depth() {
        let items = vec![
            sub(1, "a", None),
            sub(2, "b", Some("a")),
            sub(3, "c", Some("b")),
            sub(4, "d", None),
            sub(5, "e", Some("missing")),
        ];
        let ids: Vec<(i64, usize)> = logic::flatten_subtask_indices(&items)
            .iter()
            .map(|(index, depth)| (items[*index].id, *depth))
            .collect();
        assert_eq!(ids, vec![(1, 0), (2, 1), (3, 2), (4, 0), (5, 0)]);
    }

    /// 关联类型标签与 Tauri 同源；未知/旧值回落「关联」。
    #[test]
    fn relation_labels_match_tauri() {
        assert_eq!(relation_type_label("blocks"), "阻塞");
        assert_eq!(relation_type_label("blocked_by"), "被阻塞");
        assert_eq!(relation_type_label("related"), "关联");
        assert_eq!(relation_type_label("duplicates"), "重复于");
        assert_eq!(relation_type_label("unknown"), "关联");
    }
}
