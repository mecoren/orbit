//! 列表/表格统一行渲染（task_row）。
//!
//! 拆自 `app.rs`（R5）：行内 checkbox/标签/截止/子任务/收藏等元信息。

use super::*;

impl OrbitApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn task_row(
        &self,
        p: &Palette,
        layout: TableLayout,
        task: &TodoTaskListItem,
        now: i64,
        today_zero: i64,
        today_end: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = task.id;
        let drag_entity = cx.entity();
        let a11y_entity = cx.entity();
        let done = task.done != 0;
        let logbook =
            layout == TableLayout::List && self.selection.quick_view() == Some(QuickView::Done);
        let favorite = task.is_favorite != 0;
        let overdue = !done && task.due_date.is_some_and(|due| due < now);
        let selected = self.selected_task == Some(id) || self.cursor == Some(id);
        let project = task
            .project_id
            .and_then(|pid| self.project_map_shared().get(&pid).cloned());
        // 行内标签 chips：全部标签（最多两枚再「+N」，与表格标签列同口径）。
        let all_labels: Vec<(String, Hsla)> = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task_label_index.get(&id))
            .filter(|ids| !ids.is_empty())
            .map(|ids| {
                let label_map = self.label_map_shared();
                ids.iter()
                    .filter_map(|label_id| label_map.get(label_id).cloned())
                    .collect()
            })
            .unwrap_or_default();
        let reminder = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task_reminders.get(&id))
            .and_then(|rows| logic::display_reminder(rows, now, done));
        let has_relation = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.relation_task_ids.contains(&id));
        let my_day_today = task
            .my_day_date
            .is_some_and(|day| day >= today_zero && day < today_end);

        let project_cell = match &project {
            Some((title, color)) => div()
                .w(px(logic::ROW_PROJECT_WIDTH))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .child(widgets::icon(icons::FOLDER, 12., *color))
                .child(
                    div()
                        .truncate()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(title.clone()),
                ),
            None => div()
                .w(px(logic::ROW_PROJECT_WIDTH))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.faint)
                .child("—"),
        };

        let mut row = div()
            .id(("task-row", id as usize))
            .relative()
            .flex()
            .items_center()
            .w_full()
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "{}任务：{}",
                if done { "已完成" } else { "未完成" },
                task.title
            )))
            // 键盘可达：Tab 聚焦行，Enter/Space 打开详情，x 多选，Esc 退出多选。
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.accent_soft()))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" | "space" => {
                        this.select_task(id, window, cx);
                        // 行已处理，阻止冒泡到根层列表导航（否则 Enter 会打开后立即关闭）。
                        cx.stop_propagation();
                    }
                    "x" => {
                        this.toggle_selected(id, cx);
                        cx.stop_propagation();
                    }
                    "escape" if !this.selected_ids.is_empty() => {
                        this.selected_ids.clear();
                        this.sync_views(cx);
                        cx.notify();
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .h(px(crate::theme::row_height()))
            // 与表头 column_header 同用 theme::list_inset()，消除左右 6px 水平错位。
            .px(px(theme::list_inset()))
            .bg(if selected || self.selected_ids.contains(&id) {
                p.accent_soft()
            } else {
                p.hover.opacity(0.)
            })
            .cursor_pointer()
            .hover(
                move |style| {
                    if selected { style } else { style.bg(p.hover) }
                },
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let (shift, control) = match event {
                    ClickEvent::Mouse(click) => {
                        (click.down.modifiers.shift, click.down.modifiers.control)
                    }
                    _ => (false, false),
                };
                if shift {
                    this.select_range(id, cx);
                } else if control || !this.selected_ids.is_empty() {
                    this.toggle_selected(id, cx);
                } else {
                    this.selected_ids.clear();
                    this.selection_anchor = Some(id);
                    this.select_task(id, window, cx);
                }
            }))
            .child({
                let multi = !self.selected_ids.is_empty();
                let marked = self.selected_ids.contains(&id);
                let checked_state = if multi { marked } else { done };
                div()
                    .id(("check-cell", id as usize))
                    .w(px(logic::ROW_CHECK_WIDTH))
                    .flex_shrink_0()
                    .flex()
                    // 读屏语义：勾选框的选中态直接进 AccessKit 树（NVDA/UIA 可读）。
                    // 稳定外部 id 让 UIA 自动化可按数值任务 id 复核，不依赖中文标题。
                    .role(Role::CheckBox)
                    .accessibility_id(SharedString::from(format!("task-checkbox-{id}")))
                    .aria_toggled(checked_state.into())
                    .aria_label(SharedString::from(task.title.clone()))
                    // 无障碍可操作：UIA TogglePattern 走显式 Click 动作，
                    // 不依赖「在节点中心合成鼠标事件」的兜底路径；Tab 可聚焦、
                    // Space/Enter 与点击同语义。
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(p.accent_soft()))
                    .on_a11y_action(AccessibleAction::Click, move |_, _window, cx| {
                        a11y_entity.update(cx, |this, cx| {
                            if this.selected_ids.is_empty() {
                                this.toggle_task(id, done, cx);
                            } else {
                                this.toggle_selected(id, cx);
                            }
                        });
                    })
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                            cx.stop_propagation();
                            if this.selected_ids.is_empty() {
                                this.toggle_task(id, done, cx);
                            } else {
                                this.toggle_selected(id, cx);
                            }
                        }
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        // 勾选只切完成态，不冒泡到行 on_click 打开详情（Tauri stopPropagation 同口径）。
                        cx.stop_propagation();
                        if this.selected_ids.is_empty() {
                            this.toggle_task(id, done, cx);
                        } else {
                            this.toggle_selected(id, cx);
                        }
                    }))
                    .child({
                        let checkbox = widgets::checkbox(
                            &p,
                            checked_state,
                            if overdue { p.danger } else { p.accent },
                        );
                        // 只对「刚完成的那一条」播一次勾选弹跳（与 completion-flash 同口径）；
                        // 历史完成行滚入视野不再批量挂载 220ms 逐帧动画。
                        let pop_seq = self.recent_completion.and_then(|(cid, at, seq)| {
                            (cid == id
                                && done
                                && !multi
                                && !crate::theme::reduced_motion()
                                && at.elapsed() < std::time::Duration::from_millis(motion::POP_MS))
                            .then_some(seq)
                        });
                        if let Some(seq) = pop_seq {
                            checkbox
                                .with_animation(
                                    ("task-check-pop", seq),
                                    Animation::new(motion::duration(
                                        std::time::Duration::from_millis(motion::POP_MS),
                                    ))
                                    .with_easing(motion::spring_ease()),
                                    |el, delta| {
                                        let progress = motion::spring_progress(delta);
                                        let bounce = (motion::pop_scale(progress) - 1.) * 14.;
                                        el.opacity(0.65 + 0.35 * progress).top(px(-bounce))
                                    },
                                )
                                .into_any_element()
                        } else {
                            checkbox.into_any_element()
                        }
                    })
            })
            .child({
                if logbook {
                    // Logbook 标题弹性列（方案 A）：左侧固定 34px 元信息图标槽（最多 2 枚图标，
                    // 全部元信息汇总进 tooltip），右侧标题独占剩余弹性宽度并截断。
                    let mut meta_icons: Vec<(&'static str, Hsla)> = Vec::new();
                    let mut meta_tips: Vec<String> = Vec::new();
                    if let Some(reminder) = reminder {
                        let color = if reminder.fired { p.danger } else { p.faint };
                        meta_icons.push((
                            if reminder.fired {
                                "icons/bell-ring.svg"
                            } else {
                                "icons/bell.svg"
                            },
                            color,
                        ));
                        meta_tips.push(format!(
                            "提醒 {}{}",
                            reminder.clock,
                            if reminder.fired {
                                "（已触发）"
                            } else {
                                ""
                            }
                        ));
                    }
                    if task.repeat_mode > 0 {
                        meta_icons.push(("icons/repeat.svg", p.faint));
                        meta_tips.push("重复任务".to_string());
                    }
                    if has_relation {
                        meta_icons.push(("icons/link.svg", p.faint));
                        meta_tips.push("有关联任务".to_string());
                    }
                    if let Some(description) = task
                        .description
                        .as_deref()
                        .map(str::trim)
                        .filter(|text| !text.is_empty())
                    {
                        meta_icons.push((icons::WRAP, p.faint));
                        let short: String = description.chars().take(80).collect();
                        meta_tips.push(format!("描述：{short}"));
                    }
                    if task.percent_done > 0. && task.percent_done < 100. {
                        meta_tips.push(format!("完成度 {:.0}%", task.percent_done));
                    }
                    if let Some(minutes) = task.duration_minutes.filter(|value| *value > 0) {
                        meta_tips.push(format!(
                            "预计 {}",
                            crate::logic::format_minutes_short(minutes)
                        ));
                    }

                    let meta_slot: AnyElement = if meta_tips.is_empty() {
                        div()
                            .w(px(logic::LOGBOOK_META_STRIP_WIDTH))
                            .flex_shrink_0()
                            .into_any_element()
                    } else {
                        let slot = div().w_full().flex().items_center().gap(px(4.)).children(
                            meta_icons
                                .iter()
                                .take(2)
                                .map(|(icon, color)| widgets::icon(*icon, 12., *color)),
                        );
                        crate::ui::tooltip::trigger_styled(
                            ("logbook-meta-tip", id as usize),
                            meta_tips.join(" · "),
                            Some(360.),
                            |wrap| wrap.w(px(logic::LOGBOOK_META_STRIP_WIDTH)).flex_shrink_0(),
                            slot,
                            cx,
                        )
                        .into_any_element()
                    };

                    div()
                        .flex_1()
                        .min_w_0()
                        .pr(px(8.))
                        .flex()
                        .items_center()
                        .child(meta_slot)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_SM))
                                .when(done, |style| style.line_through().text_color(p.faint))
                                .child(widgets::highlighted_text(
                                    &task.title,
                                    self.keyword.trim(),
                                    if done { p.faint } else { p.ink },
                                    p.accent,
                                    FONT_SM,
                                    done,
                                )),
                        )
                } else {
                    let mut cell = div()
                        .flex_1()
                        .min_w_0()
                        .pr(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_SM))
                                .when(done, |style| style.line_through().text_color(p.faint))
                                .child(widgets::highlighted_text(
                                    &task.title,
                                    self.keyword.trim(),
                                    if done { p.faint } else { p.ink },
                                    p.accent,
                                    FONT_SM,
                                    done,
                                )),
                        );

                    // A23：逾期行元信息首位红胶囊（Tauri `task-overdue-badge` 同款）。
                    if overdue {
                        cell = cell.child(
                            div()
                                .flex_shrink_0()
                                .rounded(px(crate::theme::radius_chip()))
                                .bg(p.danger.opacity(0.10))
                                .px(px(5.))
                                .py(px(1.))
                                .text_size(crate::theme::font(11.))
                                .text_color(p.danger)
                                .child("已逾期"),
                        );
                    }

                    // 行元信息：描述/重复/时长/主标签（React 行内 chips 的精简档，
                    // 只读快照字段，不额外查库）。描述图标开启悬浮预览时按本机
                    // 延迟弹出完整描述（设置页「描述预览」开关/延迟即时生效）。
                    if let Some(description) = task
                        .description
                        .as_deref()
                        .filter(|text| !text.trim().is_empty())
                    {
                        if self.desc_preview_enabled {
                            let button = Button::new(("desc-preview", id as usize))
                                .ghost()
                                .compact()
                                .w(px(14.))
                                .h(px(14.))
                                .icon(widgets::icon(icons::WRAP, 12., p.faint));
                            cell = cell.child(crate::ui::tooltip::trigger_delay(
                                ("tip-desc", id as usize),
                                SharedString::from(description.to_string()),
                                std::time::Duration::from_millis(self.desc_preview_delay_ms),
                                button,
                                cx,
                            ));
                        } else {
                            cell = cell.child(widgets::icon(icons::WRAP, 12., p.faint));
                        }
                    }
                    if task.repeat_mode > 0 {
                        cell = cell.child(widgets::icon("icons/repeat.svg", 12., p.faint));
                    }
                    if let Some(reminder) = reminder {
                        // Tauri ReminderChip：Bell + HH:mm；已到期且未完成 → BellRing 红态。
                        let color = if reminder.fired { p.danger } else { p.faint };
                        cell = cell.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(color)
                                .child(widgets::icon(
                                    if reminder.fired {
                                        "icons/bell-ring.svg"
                                    } else {
                                        "icons/bell.svg"
                                    },
                                    12.,
                                    color,
                                ))
                                .child(reminder.clock),
                        );
                    }
                    if has_relation {
                        cell = cell.child(widgets::icon("icons/link.svg", 12., p.faint));
                    }
                    if task.percent_done > 0. && task.percent_done < 100. {
                        cell = cell.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(widgets::icon("icons/list-checks.svg", 11., p.faint))
                                .child(format!("{:.0}%", task.percent_done)),
                        );
                    }
                    if let Some(minutes) = task.duration_minutes.filter(|value| *value > 0) {
                        cell = cell.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(widgets::icon(icons::CLOCK, 11., p.faint))
                                .child(crate::logic::format_minutes_short(minutes)),
                        );
                    }
                    for (label_title, label_color) in all_labels.iter().take(2) {
                        cell = cell.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .h(px(20.))
                                .px(px(6.))
                                .rounded(px(crate::theme::radius_chip()))
                                .bg(p.tag_bg(*label_color))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.tag_fg(*label_color))
                                .child(label_title.clone()),
                        );
                    }
                    if all_labels.len() > 2 {
                        cell = cell.child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(format!("+{}", all_labels.len() - 2)),
                        );
                    }
                    cell
                }
            })
            .when(!logbook, |row| {
                row.child(
                    div()
                        .w(px(logic::ROW_DUE_WIDTH))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if overdue {
                            p.danger
                        } else if done {
                            p.faint
                        } else {
                            p.muted
                        })
                        .child(
                            task.due_date
                                .map(|due| date_utils::format_due_label(due, now))
                                .unwrap_or_else(|| "—".into()),
                        ),
                )
            })
            .when(logbook, |row| {
                // Logbook 独立「标签」列：彩色胶囊原色板，最多 2 枚 + 「+N」，无标签占位「—」。
                let mut tags = div()
                    .w(px(logic::LOGBOOK_TAG_WIDTH))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .min_w_0();
                if all_labels.is_empty() {
                    tags = tags.child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.faint)
                            .child("—"),
                    );
                } else {
                    for (label_title, label_color) in all_labels.iter().take(2) {
                        tags = tags.child(
                            div()
                                .flex()
                                .items_center()
                                .min_w_0()
                                .max_w(px(64.))
                                .flex_shrink_0()
                                .h(px(20.))
                                .px(px(6.))
                                .rounded(px(crate::theme::radius_chip()))
                                .bg(p.tag_bg(*label_color))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.tag_fg(*label_color))
                                .child(div().min_w_0().truncate().child(label_title.clone())),
                        );
                    }
                    if all_labels.len() > 2 {
                        tags = tags.child(
                            div()
                                .flex_shrink_0()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(format!("+{}", all_labels.len() - 2)),
                        );
                    }
                }
                row.child(tags)
            })
            .child(
                div()
                    .w(px(logic::ROW_PRIORITY_WIDTH))
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(widgets::priority_dot(theme::priority_color(task.priority)))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(priority_label(task.priority)),
                    ),
            )
            .child(project_cell)
            .when(logbook, |row| {
                // Logbook「完成」列：本地 HH:mm；原截止日期与完整完成时刻放进悬停提示。
                let completed = task
                    .done_at
                    .map(|ms| format!("完成于 {}", date_utils::format_date_time(ms)))
                    .unwrap_or_else(|| "完成时间未知".to_string());
                let due_tip = task
                    .due_date
                    .map(|due| format!("原截止 {}", date_utils::format_due_label(due, now)))
                    .unwrap_or_else(|| "无截止日期".to_string());
                row.child(crate::ui::tooltip::trigger_styled(
                    ("logbook-done-tip", id as usize),
                    format!("{completed} · {due_tip}"),
                    Some(320.),
                    |wrap| wrap.w(px(logic::LOGBOOK_DONE_TIME_WIDTH)).flex_shrink_0(),
                    div()
                        .w_full()
                        .whitespace_nowrap()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(logic::logbook_done_clock(task.done_at)),
                    cx,
                ))
            });

        if layout == TableLayout::Table {
            row = row
                .child(
                    div()
                        .w(px(108.))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.faint)
                        .child(date_utils::format_ymd(task.created_at)),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if done {
                            Hsla::from(rgb(crate::theme::done_hex()))
                        } else {
                            p.muted
                        })
                        .child(if done { "已完成" } else { "进行中" }),
                );
        }

        row = row
            .when(!logbook, |row| {
                row.child({
                    // 我的一天快捷钮（今日已加入时实心高亮；Tauri 行尾同入口）。
                    let tip = if my_day_today {
                        "移出我的一天"
                    } else {
                        "加入我的一天"
                    };
                    let button = widgets::icon_button(
                        &p,
                        ("myday-task", id as usize),
                        icons::SUNRISE,
                        24.,
                        my_day_today,
                    )
                    .aria_label(tip)
                    .when(my_day_today, |style| {
                        style.text_color(Hsla::from(rgb(crate::theme::my_day_hex())))
                    })
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.toggle_my_day(id, my_day_today, cx)
                        },
                    ));
                    crate::ui::tooltip::trigger_styled(
                        ("myday-task-tip", id as usize),
                        tip,
                        None,
                        |inner| inner.w(px(24.)).flex_shrink_0(),
                        button,
                        cx,
                    )
                })
                .child({
                    let tip = if favorite { "取消收藏" } else { "收藏" };
                    let button = widgets::icon_button(
                        &p,
                        ("fav-task", id as usize),
                        icons::STAR,
                        24.,
                        favorite,
                    )
                    .aria_label(tip)
                    .when(favorite, |style| {
                        style.text_color(Hsla::from(rgb(crate::theme::favorite_hex())))
                    })
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.set_favorite(id, !favorite, cx)
                        },
                    ));
                    crate::ui::tooltip::trigger_styled(
                        ("fav-task-tip", id as usize),
                        tip,
                        None,
                        |inner| inner.w(px(24.)).flex_shrink_0(),
                        button,
                        cx,
                    )
                })
            })
            .when(logbook, |row| {
                // Logbook 行尾固定两枚 24px 按钮（48px 槽）：恢复 + 更多。
                // 常驻显示而非悬停才显形，键盘 Tab 与读屏均可达；完整动作走更多菜单/右键。
                row.child({
                    let button = widgets::icon_button(
                        &p,
                        ("restore-task", id as usize),
                        icons::ARCHIVE_RESTORE,
                        24.,
                        false,
                    )
                    .aria_label("恢复为待办")
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| this.toggle_task(id, true, cx),
                    ));
                    crate::ui::tooltip::trigger_styled(
                        ("restore-task-tip", id as usize),
                        "恢复为待办",
                        None,
                        |inner| inner.w(px(24.)).flex_shrink_0(),
                        button,
                        cx,
                    )
                })
                .child({
                    let button = widgets::icon_button(
                        &p,
                        ("more-task", id as usize),
                        icons::MORE,
                        24.,
                        false,
                    )
                    .aria_label("更多操作")
                    .on_click(cx.listener(
                        move |this, event: &ClickEvent, window, cx| {
                            let position = match event {
                                ClickEvent::Mouse(click) => click.down.position,
                                _ => window.mouse_position(),
                            };
                            this.open_task_menu(id, position, window, cx);
                        },
                    ));
                    crate::ui::tooltip::trigger_styled(
                        ("more-task-tip", id as usize),
                        "更多操作（同右键菜单）",
                        None,
                        |inner| inner.w(px(24.)).flex_shrink_0(),
                        button,
                        cx,
                    )
                })
            })
            .when(self.prefs.sort_key == SortKey::Manual, {
                let drag_entity = drag_entity.clone();
                let title = task.title.clone();
                move |row| {
                    let hover_entity = drag_entity.clone();
                    let drop_entity = drag_entity.clone();
                    row.on_drag(
                        ListDrag {
                            task_id: id,
                            title: title.clone(),
                        },
                        move |drag, _, _, cx| {
                            let title = drag.title.clone();
                            cx.new(move |_| CalendarDragPreview { title })
                        },
                    )
                    .drag_over::<ListDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drag_move::<ListDrag>(
                        move |event: &DragMoveEvent<ListDrag>, _window, cx| {
                            let middle = event.bounds.origin.y + event.bounds.size.height / 2.0;
                            let above = event.event.position.y < middle;
                            let hover = Some((id, above));
                            hover_entity.update(cx, |this, cx| {
                                if this.drag_hover != hover {
                                    this.drag_hover = hover;
                                    cx.notify();
                                }
                            });
                        },
                    )
                    .on_drop(move |drag: &ListDrag, _window, cx| {
                        let dragged = drag.task_id;
                        drop_entity.update(cx, |this, cx| {
                            let above = this
                                .drag_hover
                                .filter(|(hover_id, _)| *hover_id == id)
                                .map(|(_, above)| above)
                                .unwrap_or(true);
                            this.drag_hover = None;
                            this.drop_task_row(dragged, id, above, cx);
                        });
                    })
                }
            });
        let row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_task_menu(id, event.position, window, cx);
                cx.stop_propagation();
            }),
        );
        // R4：拖拽插入线（上/下半区各贴对应边）。
        let row = if let Some((_, above)) = self.drag_hover.filter(|(hover_id, _)| *hover_id == id)
        {
            row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(2.))
                    .bg(p.accent)
                    .when(above, |style| style.top(px(-1.)))
                    .when(!above, |style| style.bottom(px(-1.))),
            )
        } else {
            row
        };
        // R67 完成反馈：刚完成的行播一次强调浅底淡出（减弱动效时跳过）。
        let completion_key = self.recent_completion.and_then(|(cid, at, seq)| {
            (cid == id
                && !done
                && !crate::theme::reduced_motion()
                && at.elapsed() < std::time::Duration::from_millis(motion::POP_MS))
            .then_some(seq)
        });
        if let Some(seq) = completion_key {
            let selected_bg =
                (selected || self.selected_ids.contains(&id)).then(|| p.accent_soft());
            return row
                .with_animation(
                    ("completion-flash", seq),
                    Animation::new(motion::duration(std::time::Duration::from_millis(
                        motion::POP_MS,
                    )))
                    .with_easing(motion::spring_ease()),
                    move |row, delta| {
                        let progress = motion::spring_progress(delta);
                        let base = selected_bg.unwrap_or_else(|| {
                            p.accent.opacity(0.20 * motion::flash_opacity(progress))
                        });
                        row.bg(base)
                    },
                )
                .into_any_element();
        }
        // R4 FLIP：落位后的行从旧位置滑回（220ms 收敛到 0）。官方 GPUI 0.3.0
        // 无任意子树绘制期变换（vendor paint_transform 已退出），用相对 top
        // 偏移近似：兄弟布局位置不变，但动画期命中区随绘制位置移动（已登记边界）。
        if layout == TableLayout::List {
            let now = std::time::Instant::now();
            let offset = self.flip.offset(&id.to_string(), now);
            if offset.abs() > 0.01 {
                let key = self
                    .flip_generation
                    .get()
                    .wrapping_mul(1_000_003)
                    .wrapping_add(id as u64);
                return row
                    .with_animation(
                        ("flip-settle", key),
                        Animation::new(motion::duration(std::time::Duration::from_millis(220)))
                            .with_easing(motion::ease_out()),
                        move |row, progress| {
                            // 相对定位偏移做翻转落位；布局/命中区限制见 docs/20。
                            row.top(px(offset * (1.0 - progress)))
                        },
                    )
                    .into_any_element();
            }
        }
        row.into_any_element()
    }
}
