//! 周回顾 / 规划今天 / 分诊三个流程弹层。
//!
//! 口径与 GPUI 同源（Argus 基线）：
//! - 周回顾三步（逾期 → 无日期 → 停滞），逐条或整批顺延，停滞任务「动一动」；
//! - 规划今天用 core `day_planner_api` 的只读预览，勾选后单事务写入
//!   `my_day_date` + `start_date`；
//! - 分诊一次只展示一条未分组任务：指派项目 / 今天到期 / 跳过 / 删除。

use rune::{Color, El, col, el, icon, row, text};
use rune_kit::TextInput;

use crate::logic;
use crate::state::State;
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets::{self, NONE, ScrollWithBar};

use super::dialogs::modal_root;

fn card_shell(width: f32) -> El {
    card_shell_sized(width, 640.0)
}

fn card_shell_sized(width: f32, max_h: f32) -> El {
    col().w(width).max_h(max_h).padding(SPACE_XXL).gap(SPACE_MD)
}

fn title(p: &Palette, label: impl Into<String>) -> El {
    text(label.into())
        .font(theme::style(theme::TEXT_20_SEMIBOLD))
        .color(p.ink)
}

fn hint(p: &Palette, label: impl Into<String>) -> El {
    text(label.into())
        .font(theme::style(theme::TEXT_SMALL))
        .color(p.muted)
        .wrap()
}

fn action(
    p: &Palette,
    key: impl Into<String>,
    label: &'static str,
    primary: bool,
    f: impl Fn(&mut State) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .h(28.0)
        .px(SPACE_LG)
        .center()
        .radius(RADIUS)
        .fill(if primary { p.accent } else { p.control })
        .border(if primary { 0.0 } else { 1.0 }, p.stroke)
        .hover(if primary {
            rune::Color {
                a: 0.88,
                ..p.accent
            }
        } else {
            p.control_hover
        })
        .press(p.press)
        .on_press(f)
        .child(
            text(label)
                .font(theme::style(theme::TEXT_SMALL_MEDIUM))
                .color(if primary { p.on_accent } else { p.muted }),
        )
}

// ── 周回顾 ─────────────────────────────────────────────────────────────────

pub fn weekly_review_modal(s: &State, p: &Palette) -> El {
    let review = &s.weekly_review;
    let step = review.step;
    let (step_title, step_hint) = match step {
        0 => (
            "逾期任务",
            "这些任务已过截止还没完成——顺延到今天/明天，或整批一起处理",
        ),
        1 => (
            "无日期任务",
            "没有截止日的任务容易被遗忘——给它们排个日期，或先留着",
        ),
        _ => (
            "停滞任务",
            "超过 7 天没动过的任务——碰一下表示「还在关注」，或跳过",
        ),
    };
    let heading = match &review.project {
        Some((_, name)) => format!("{name} · 回顾"),
        None => "周回顾".to_string(),
    };
    let mut steps = row().gap(SPACE_XS);
    for index in 0..3u8 {
        let active = index == step;
        steps = steps.child(el().h(4.0).grow(1.0).radius(2.0).fill(if active {
            p.accent
        } else {
            p.control
        }));
    }
    let current = s.weekly_review_current(Some(80));
    let mut list = col().key("weekly-list").w_full().gap(0.0);
    if current.is_empty() {
        list = list.child(
            text(if step < 2 {
                "这一组已经处理完了，进入下一步。"
            } else {
                "这一组已经处理完了。"
            })
            .font(theme::style(theme::TEXT_SMALL))
            .color(p.faint)
            .py(SPACE_LG),
        );
    }
    for (id, title_text) in current.iter() {
        let task_id = *id;
        let mut line = row()
            .key(format!("weekly-row-{task_id}"))
            .w_full()
            .min_h(40.0)
            .gap(SPACE_MD)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
            .child(
                text(title_text.clone())
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.ink)
                    .grow(1.0)
                    .truncate(),
            );
        match step {
            0 | 1 => {
                line = line
                    .child(action(
                        p,
                        format!("weekly-today-{task_id}"),
                        "今天",
                        false,
                        move |s| s.weekly_review_set_due(task_id, 0),
                    ))
                    .child(action(
                        p,
                        format!("weekly-tomorrow-{task_id}"),
                        "明天",
                        false,
                        move |s| s.weekly_review_set_due(task_id, 1),
                    ));
                if step == 1 {
                    line = line.child(action(
                        p,
                        format!("weekly-monday-{task_id}"),
                        "下周一",
                        false,
                        move |s| s.weekly_review_set_due(task_id, 2),
                    ));
                }
            }
            _ => {
                line = line.child(action(
                    p,
                    format!("weekly-wake-{task_id}"),
                    "动一动",
                    false,
                    move |s| s.weekly_review_wake(task_id),
                ));
            }
        }
        // 逐条跳过：不改任务，只移出本轮（Tauri 周回顾「跳过」）。
        line = line.child(action(
            p,
            format!("weekly-skip-{task_id}"),
            "跳过",
            false,
            move |s| s.weekly_review_skip(task_id),
        ));
        list = list.child(line);
    }
    let remaining = current.len();
    let mut footer = row().w_full().gap(SPACE_MD).center_y();
    if step < 2 && remaining > 0 {
        footer = footer.child(action(
            p,
            "weekly-bulk-today",
            "全部顺延今天",
            false,
            |s| s.weekly_review_bulk(0),
        ));
        footer = footer.child(action(
            p,
            "weekly-bulk-tomorrow",
            "全部顺延明天",
            false,
            |s| s.weekly_review_bulk(1),
        ));
    }
    footer = footer
        .child(el().grow(1.0))
        .child(if step > 0 {
            action(p, "weekly-prev", "上一步", false, |s| {
                s.weekly_review_step(-1)
            })
        } else {
            el()
        })
        .child(if step < 2 {
            action(p, "weekly-next", "下一步", true, |s| {
                s.weekly_review_step(1)
            })
        } else {
            action(p, "weekly-finish", "完成", true, |s| {
                s.push_toast(
                    "周回顾完成：清单已收拢",
                    None,
                    crate::state::ToastKind::Success,
                );
                s.finish_weekly_review()
            })
        });

    let card = card_shell(580.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(title(p, format!("{heading} · {step_title}")))
                .child(el().grow(1.0))
                .child(
                    text(format!("{} / 3", step + 1))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        )
        .child(steps)
        .child(hint(p, step_hint))
        .child(
            col()
                .key("weekly-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .max_h(360.0)
                .scroll(rune::ScrollSpec::default())
                .child(list)
                .scroll_with_bar(p),
        );
    let card = if let Some(message) = &review.message {
        card.child(
            text(message.clone())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.muted),
        )
    } else {
        card
    };
    modal_root(
        p,
        "weekly-review",
        State::close_weekly_review,
        card.child(footer),
    )
}

// ── 规划今天 ───────────────────────────────────────────────────────────────

fn clock_label(ms: i64) -> String {
    chrono::DateTime::<chrono::Local>::from(
        std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms.max(0) as u64),
    )
    .format("%H:%M")
    .to_string()
}

pub fn plan_day_modal(s: &State, p: &Palette, dark: bool) -> El {
    let state = &s.plan_day;
    let mut body = col().key("plan-day-body").w_full().gap(SPACE_MD);
    if state.loading {
        body = body.child(
            row()
                .key("plan-day-loading")
                .gap(SPACE_SM)
                .center_y()
                .py(SPACE_LG)
                .child(widgets::ring_spinner(p, s.spinner_phase(), 14.0))
                .child(
                    text("正在生成今日排程…")
                        .font(theme::style(theme::TEXT_SMALL))
                        .color(p.faint),
                ),
        );
    }
    if let Some(message) = &state.message {
        body = body.child(
            text(message.clone())
                .font(theme::style(theme::TEXT_SMALL))
                .color(p.danger)
                .wrap(),
        );
    }
    if let Some(plan) = &state.plan {
        body = body.child(
            row()
                .w_full()
                .gap(SPACE_LG)
                .center_y()
                .child(
                    text(format!(
                        "可排 {} 分钟 · 候选 {} 分钟",
                        plan.capacity_minutes, plan.load_minutes
                    ))
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted),
                )
                .child(if plan.overloaded {
                    text("候选超出剩余容量")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.warn)
                } else {
                    el()
                }),
        );
        let mut slots = col().key("plan-slots").w_full().gap(0.0);
        for slot in &plan.slots {
            let task_id = slot.task_id;
            let checked = state.selected.contains(&task_id);
            slots = slots.child(
                row()
                    .key(format!("plan-slot-{task_id}"))
                    .w_full()
                    .min_h(38.0)
                    .gap(SPACE_MD)
                    .center_y()
                    .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
                    .child(
                        el().key(format!("plan-check-{task_id}"))
                            .role("checkbox")
                            .label(slot.title.clone())
                            .checked(checked)
                            .focusable(true)
                            .size(18.0, 18.0)
                            .radius(RADIUS)
                            .center()
                            .border(2.0, if checked { p.accent } else { p.stroke_strong })
                            .fill(if checked { p.accent } else { NONE })
                            .hover_fill(if checked {
                                p.accent
                            } else {
                                Color {
                                    a: 0.08,
                                    ..p.accent
                                }
                            })
                            .on_press(move |s: &mut State| s.toggle_plan_slot(task_id))
                            .child(if checked {
                                icon(&icons::CHECK, 11.0).color(p.on_accent)
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(format!(
                            "{}–{}",
                            clock_label(slot.start_ms),
                            clock_label(slot.end_ms)
                        ))
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .w(90.0),
                    )
                    .child(
                        text(slot.title.clone())
                            .font(theme::style(theme::TEXT_SMALL))
                            .color(p.ink)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        text(slot.reason.clone())
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.muted)
                            .max_w(150.0)
                            .truncate(),
                    ),
            );
        }
        if plan.slots.is_empty() {
            slots = slots.child(
                text("今天没有可排程的任务：先给任务加时长或截止日期。")
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.faint)
                    .py(SPACE_MD),
            );
        }
        body = body.child(slots);
        if !plan.unscheduled.is_empty() {
            let mut unscheduled = col().key("plan-unscheduled").w_full();
            for row_data in plan.unscheduled.iter().take(20) {
                unscheduled = unscheduled.child(
                    row()
                        .w_full()
                        .min_h(28.0)
                        .gap(SPACE_MD)
                        .center_y()
                        .child(
                            text(row_data.title.clone())
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.muted)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            text(row_data.reason.clone())
                                .font(theme::style(theme::TEXT_CAPTION))
                                .color(p.faint),
                        ),
                );
            }
            body = body.child(
                col()
                    .key("plan-unscheduled-card")
                    .w_full()
                    .gap(SPACE_XS)
                    .child(
                        text("未排入")
                            .font(theme::style(theme::TEXT_CAPTION))
                            .color(p.faint),
                    )
                    .child(unscheduled),
            );
        }
    }
    // 头部与底部动作固定，中间整块单一滚动区：900×600 最小窗与大量未排入任务下，
    // 底部「应用排程」始终可达，不再被内容挤出卡片或出现嵌套滚动。
    let max_h = (s.viewport_h - 80.0).clamp(360.0, 640.0);
    let scroll_body = col()
        .key("plan-day-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(SPACE_MD)
        .scroll(rune::ScrollSpec::default())
        .child(plan_prefs_section(s, p, dark))
        .child(body)
        .scroll_with_bar(p);
    let card = card_shell_sized(620.0, max_h)
        .child(
            row()
                .w_full()
                .center_y()
                .child(title(p, "规划今天"))
                .child(el().grow(1.0))
                .child(
                    text("应用会写入「我的一天」与开始时间")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                ),
        )
        .child(hint(
            p,
            "按优先级、截止与时长生成时段；勾选要应用的条目，可先预览再决定。",
        ))
        .child(scroll_body)
        .child(
            row()
                .w_full()
                .gap(SPACE_MD)
                .justify_end()
                .child(action(p, "plan-cancel", "取消", false, |s| {
                    s.close_plan_day()
                }))
                .child(action(p, "plan-apply", "应用排程", true, |s| {
                    s.apply_plan_day()
                })),
        );
    modal_root(p, "plan-day", State::close_plan_day, card)
}

/// 排程偏好（工作/午休时段 + 粒度 + 默认时长 + 含逾期），保存后立即重排。
fn plan_prefs_section(s: &State, p: &Palette, dark: bool) -> El {
    let state = &s.plan_day;
    let kit = s.kit(dark);
    col()
        .key("plan-prefs")
        .w_full()
        .gap(SPACE_SM)
        .child(
            text("排程偏好")
                .font(theme::style(theme::TEXT_CAPTION_MEDIUM))
                .color(p.muted),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    text("工作")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(time_input(&state.work_start, "plan-work-start", kit))
                .child(
                    text("–")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(time_input(&state.work_end, "plan-work-end", kit))
                .child(
                    text("午休")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .pl(SPACE_SM),
                )
                .child(time_input(&state.lunch_start, "plan-lunch-start", kit))
                .child(
                    text("–")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(time_input(&state.lunch_end, "plan-lunch-end", kit)),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    text("粒度")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(widgets::segmented::<State>(
                    p,
                    "plan-granularity",
                    &["15 分", "30 分", "60 分"],
                    state.granularity as usize,
                    |s: &mut State, index| s.plan_day.granularity = index as u8,
                ))
                .child(
                    text("默认时长")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint)
                        .pl(SPACE_SM),
                )
                .child(widgets::segmented::<State>(
                    p,
                    "plan-default",
                    &["15", "30", "45", "60"],
                    state.default_minutes as usize,
                    |s: &mut State, index| s.plan_day.default_minutes = index as u8,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(SPACE_SM)
                .center_y()
                .child(
                    text("逾期任务")
                        .font(theme::style(theme::TEXT_CAPTION))
                        .color(p.faint),
                )
                .child(widgets::segmented::<State>(
                    p,
                    "plan-overdue",
                    &["纳入排程", "不纳入"],
                    if state.include_overdue { 0 } else { 1 },
                    |s: &mut State, index| s.plan_day.include_overdue = index == 0,
                ))
                .child(el().grow(1.0))
                .child(action(
                    p,
                    "plan-prefs-save",
                    "保存偏好并重排",
                    false,
                    |s| s.save_plan_prefs(),
                )),
        )
}

fn time_input(input: &rune::TextEdit, key: &'static str, kit: &rune_kit::Kit) -> El {
    TextInput::new(input)
        .placeholder("HH:MM")
        .plain()
        .width(Some(64.0))
        .height(26.0)
        .on_edit(move |s: &mut State| match key {
            "plan-work-start" => &mut s.plan_day.work_start,
            "plan-work-end" => &mut s.plan_day.work_end,
            "plan-lunch-start" => &mut s.plan_day.lunch_start,
            _ => &mut s.plan_day.lunch_end,
        })
        .build(kit)
}

// ── 分诊 ───────────────────────────────────────────────────────────────────

pub fn triage_modal(s: &State, p: &Palette) -> El {
    let state = &s.triage;
    let current = state.queue.first().and_then(|id| {
        let snapshot = s.snapshot.as_ref()?;
        if let Some(index) = snapshot.task_by_id.get(id).copied()
            && let Some(task) = snapshot.tasks.get(index)
        {
            return Some(task);
        }
        snapshot.tasks.iter().find(|task| task.id == *id)
    });
    let mut body = col().key("triage-body").w_full().gap(SPACE_MD);
    body = body.child(
        text(format!(
            "剩余 {} 条 · 已处理 {} · 跳过 {}",
            state.queue.len(),
            state.handled,
            state.skipped
        ))
        .font(theme::style(theme::TEXT_CAPTION))
        .color(p.faint),
    );
    match current {
        Some(task) => {
            body = body
                .child(
                    text(task.title.clone())
                        .font(theme::style(theme::TEXT_DETAIL_TITLE))
                        .color(p.ink)
                        .wrap(),
                )
                .child(
                    text(match task.due_date {
                        Some(due) => format!("截止 {}", logic::format_local_datetime(due)),
                        None => "未设置截止日期".to_string(),
                    })
                    .font(theme::style(theme::TEXT_CAPTION))
                    .color(p.muted),
                );
            if state.picking_project {
                let mut projects = col().key("triage-projects").w_full();
                if let Some(snapshot) = &s.snapshot {
                    for project in snapshot
                        .projects
                        .iter()
                        .filter(|project| project.is_archived == 0)
                    {
                        let id = project.id;
                        projects = projects.child(
                            row()
                                .key(format!("triage-project-{id}"))
                                .w_full()
                                .min_h(34.0)
                                .px(SPACE_MD)
                                .gap(SPACE_MD)
                                .center_y()
                                .radius(RADIUS)
                                .hover(p.hover)
                                .on_press(move |s: &mut State| s.triage_assign_project(Some(id)))
                                .child(
                                    el().size(8.0, 8.0).radius(4.0).fill(
                                        super::dialogs::parse_hex(&project.hex_color, p.accent),
                                    ),
                                )
                                .child(
                                    text(project.title.clone())
                                        .font(theme::style(theme::TEXT_SMALL))
                                        .color(p.ink)
                                        .grow(1.0)
                                        .truncate(),
                                ),
                        );
                    }
                }
                body = body.child(
                    col()
                        .key("triage-projects-scroll")
                        .w_full()
                        .max_h(260.0)
                        .scroll(rune::ScrollSpec::default())
                        .child(projects)
                        .scroll_with_bar(p),
                );
                body = body.child(row().gap(SPACE_MD).child(action(
                    p,
                    "triage-project-back",
                    "返回",
                    false,
                    |s| s.triage.picking_project = false,
                )));
            } else {
                body = body.child(
                    col()
                        .w_full()
                        .gap(SPACE_MD)
                        .child(
                            row()
                                .gap(SPACE_MD)
                                .child(action(p, "triage-project", "指派项目…", false, |s| {
                                    s.triage.picking_project = true
                                }))
                                .child(action(p, "triage-today", "今天", true, |s| {
                                    s.triage_due_today()
                                }))
                                .child(action(p, "triage-tomorrow", "明天", false, |s| {
                                    s.triage_due_tomorrow()
                                }))
                                .child(action(p, "triage-clear-due", "清日期", false, |s| {
                                    s.triage_clear_due()
                                })),
                        )
                        .child(
                            row()
                                .gap(SPACE_MD)
                                .child(action(p, "triage-priority", "优先级", false, |s| {
                                    s.triage_cycle_priority()
                                }))
                                .child(action(p, "triage-undo", "撤销", false, |s| {
                                    s.triage_undo()
                                }))
                                .child(action(p, "triage-skip", "跳过", false, |s| {
                                    s.triage_skip()
                                }))
                                .child(action(p, "triage-delete", "删除", false, |s| {
                                    s.triage_delete()
                                })),
                        ),
                );
            }
        }
        None => {
            body = body.child(
                text("收件箱已清空：没有未分组的未完成任务。")
                    .font(theme::style(theme::TEXT_SMALL))
                    .color(p.faint)
                    .py(SPACE_LG),
            );
        }
    }
    if let Some(message) = &state.message {
        body = body.child(
            text(message.clone())
                .font(theme::style(theme::TEXT_CAPTION))
                .color(p.danger),
        );
    }
    let card = card_shell(520.0)
        .child(title(p, "分诊 · 未分组任务"))
        .child(hint(
            p,
            "一次只看一条：指派项目、排今天/明天（18:00）、清日期、循环优先级，或跳过；撤销回退上一步。",
        ))
        .child(body)
        .child(row().w_full().justify_end().child(action(
            p,
            "triage-close",
            "关闭",
            false,
            |s| s.close_triage(),
        )));
    modal_root(p, "triage", State::close_triage, card)
}
