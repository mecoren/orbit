//! 列表/表格任务行渲染（task_row / list_task_row）。
//!
//! 拆自 `app.rs`（R5）：普通列表双行留白行与表格/Logbook 列式行共享同一套
//! 勾选、点击、键盘、多选、右键、拖拽与完成/FLIP 动画外壳。

use super::*;

impl OrbitApp {
    /// 普通列表双行留白任务行（参考 Tauri `task-list-view.tsx`）。
    ///
    /// 左侧 20px 勾选框（未完成描边 = 优先级色，多选态改行左缘优先级竖条），中间
    /// 「标题 + 元信息」两行，右侧固定 56px 槽位放我的一天 / 收藏（激活或当前行
    /// 常显，其余悬停显现）；行高走 `theme::list_row_height()`，不再设固定列。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn list_task_row(
        &self,
        p: &Palette,
        task: &TodoTaskListItem,
        now: i64,
        today_zero: i64,
        today_end: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = task.id;
        let done = task.done != 0;
        let favorite = task.is_favorite != 0;
        let overdue = !done && task.due_date.is_some_and(|due| due < now);
        let selected = self.selected_task == Some(id) || self.cursor == Some(id);
        let multi = !self.selected_ids.is_empty();
        let project = task
            .project_id
            .and_then(|pid| self.project_map_shared().get(&pid).cloned());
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

        let group = SharedString::from(format!("list-row-{id}"));
        let mut row = self
            .task_row_frame(
                &p,
                id,
                &task.title,
                done,
                selected,
                theme::list_row_height(),
                cx,
            )
            .group(group.clone())
            // 极浅分隔线（Tauri 列表同款）：长列表扫读清晰，又不抢内容层级。
            .border_b_1()
            .border_color(p.stroke.opacity(0.35));
        if multi {
            // 多选态勾选框不再承载优先级色，改由行左缘竖条承接（优先级信息不丢）。
            row = row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(10.))
                    .bottom(px(10.))
                    .w(px(logic::LIST_PRIORITY_BAR_WIDTH))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(theme::priority_color(task.priority)),
            );
        }

        // 勾选框：未完成描边 = 优先级色（P0 回落中性灰，Tauri 同口径）。
        row = row.child(self.task_check_cell(
            &p,
            id,
            &task.title,
            done,
            theme::priority_color(task.priority),
            logic::LIST_ROW_CHECK_SLOT,
            logic::LIST_ROW_CHECKBOX,
            cx,
        ));

        // 标题 + 元信息两行：整体垂直居中；无元信息时标题独占并居中，行高固定不变。
        let mut content = div()
            .flex()
            .flex_col()
            .justify_center()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .truncate()
                    .text_size(crate::theme::font(FONT_MD))
                    .font_weight(FontWeight::MEDIUM)
                    .when(done, |style| style.line_through().text_color(p.faint))
                    .child(widgets::highlighted_text_weight(
                        &task.title,
                        self.keyword.trim(),
                        if done { p.faint } else { p.ink },
                        p.accent,
                        FONT_MD,
                        done,
                        FontWeight::MEDIUM,
                    )),
            );

        let mut meta = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .overflow_hidden()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted);
        let mut has_meta = false;

        // 顺序对齐 Tauri 列表行元信息：逾期徽标 → 标签 → 描述/重复/关联 → 项目 →
        // 提醒 → 截止 → 子任务进度 → 预计时长。
        if overdue {
            has_meta = true;
            meta = meta.child(
                div()
                    .flex_shrink_0()
                    .rounded(px(crate::theme::radius_chip()))
                    .bg(p.danger.opacity(0.10))
                    .px(px(5.))
                    .py(px(1.))
                    .text_size(crate::theme::font(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.danger)
                    .child("已逾期"),
            );
        }
        for (label_title, label_color) in all_labels.iter().take(2) {
            has_meta = true;
            meta = meta.child(
                div()
                    // 溢出时先收缩标签与项目名，避免把右侧提醒/截止等硬信息裁掉。
                    .flex_shrink_1()
                    .min_w(px(36.))
                    .flex()
                    .items_center()
                    .max_w(px(96.))
                    .h(px(18.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_chip()))
                    .bg(p.tag_bg(*label_color))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.tag_fg(*label_color))
                    .child(div().min_w_0().truncate().child(label_title.clone())),
            );
        }
        if all_labels.len() > 2 {
            has_meta = true;
            meta = meta.child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!("+{}", all_labels.len() - 2)),
            );
        }
        if let Some(description) = task
            .description
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        {
            has_meta = true;
            if self.desc_preview_enabled {
                let button = Button::new(("desc-preview", id as usize))
                    .ghost()
                    .compact()
                    .w(px(14.))
                    .h(px(14.))
                    .icon(widgets::icon(icons::WRAP, 12., p.faint));
                meta = meta.child(crate::ui::tooltip::trigger_delay(
                    ("tip-desc", id as usize),
                    SharedString::from(description.to_string()),
                    std::time::Duration::from_millis(self.desc_preview_delay_ms),
                    button,
                    cx,
                ));
            } else {
                meta = meta.child(widgets::icon(icons::WRAP, 12., p.faint));
            }
        }
        if task.repeat_mode > 0 {
            has_meta = true;
            meta = meta.child(widgets::icon("icons/repeat.svg", 12., p.faint));
        }
        if has_relation {
            has_meta = true;
            meta = meta.child(widgets::icon("icons/link.svg", 12., p.faint));
        }
        if let Some((title, color)) = &project {
            has_meta = true;
            meta = meta.child(
                div()
                    .flex_shrink_1()
                    .min_w(px(48.))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .max_w(px(140.))
                    .child(widgets::icon(icons::FOLDER, 12., *color))
                    .child(div().min_w_0().truncate().child(title.clone())),
            );
        }
        if let Some(reminder) = reminder {
            has_meta = true;
            // Tauri ReminderChip：Bell + HH:mm；已到期且未完成 → BellRing 红态。
            let color = if reminder.fired { p.danger } else { p.faint };
            meta = meta.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(2.))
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
        if let Some(due) = task.due_date {
            has_meta = true;
            let color = if overdue {
                p.danger
            } else if done {
                p.faint
            } else {
                p.muted
            };
            meta = meta.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_color(color)
                    .child(widgets::icon(icons::CLOCK, 12., color))
                    .child(date_utils::format_due_label(due, now)),
            );
        }
        if task.percent_done > 0. && task.percent_done < 100. {
            has_meta = true;
            meta = meta.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .text_color(p.faint)
                    .child(widgets::icon("icons/list-checks.svg", 11., p.faint))
                    .child(format!("{:.0}%", task.percent_done)),
            );
        }
        if let Some(minutes) = task.duration_minutes.filter(|value| *value > 0) {
            has_meta = true;
            meta = meta.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .text_color(p.faint)
                    .child(widgets::icon(icons::TIMER, 11., p.faint))
                    .child(crate::logic::format_minutes_short(minutes)),
            );
        }
        if has_meta {
            content = content.child(meta);
        }
        row = row.child(content);

        // 行尾：固定槽位（两枚 24px 按钮 + 8px 间距），显隐不挤标题；激活态或当前
        // 选中行常显，其余悬停整行才显现（Tauri `group-hover` 同口径）。
        let trailing_always = my_day_today || favorite || selected;
        let (my_day_button, fav_button) =
            self.task_quick_actions(&p, id, my_day_today, favorite, trailing_always, cx);
        row = row.child(
            div()
                .w(px(logic::LIST_ROW_TRAILING_WIDTH))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .opacity(if trailing_always { 1. } else { 0. })
                .group_hover(group, move |style| {
                    if trailing_always {
                        style
                    } else {
                        style.opacity(1.)
                    }
                })
                .child(my_day_button)
                .child(fav_button),
        );

        self.finish_task_row(row, &p, id, done, selected, true)
    }

    /// 表格视图 / Logbook「表格账本」列式任务行（固定列与列头严格对齐）。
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

        let mut row =
            self.task_row_frame(&p, id, &task.title, done, selected, theme::row_height(), cx);
        row = row.child(self.task_check_cell(
            &p,
            id,
            &task.title,
            done,
            if overdue { p.danger } else { p.accent },
            logic::ROW_CHECK_WIDTH,
            18.,
            cx,
        ));
        row = row.child({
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
        });
        if !logbook {
            row = row.child(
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
            );
        } else {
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
                // 164px 列宽内按标签枚数分配：1 枚吃满、2 枚均分、3 枚以上给「+N」让位。
                let chip_max = match all_labels.len() {
                    0 | 1 => 156.,
                    2 => 78.,
                    _ => 56.,
                };
                for (label_title, label_color) in all_labels.iter().take(2) {
                    tags = tags.child(
                        div()
                            .flex()
                            .items_center()
                            .min_w_0()
                            .max_w(px(chip_max))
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
            row = row.child(tags);
        }
        row = row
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
            .child(project_cell);
        if logbook {
            // Logbook「完成」列：本地 HH:mm；原截止日期与完整完成时刻放进悬停提示。
            let completed = task
                .done_at
                .map(|ms| format!("完成于 {}", date_utils::format_date_time(ms)))
                .unwrap_or_else(|| "完成时间未知".to_string());
            let due_tip = task
                .due_date
                .map(|due| format!("原截止 {}", date_utils::format_due_label(due, now)))
                .unwrap_or_else(|| "无截止日期".to_string());
            row = row.child(crate::ui::tooltip::trigger_styled(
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
            ));
        }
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
        if !logbook {
            let (my_day_button, fav_button) =
                self.task_quick_actions(&p, id, my_day_today, favorite, true, cx);
            row = row.child(my_day_button).child(fav_button);
        } else {
            // Logbook 行尾固定两枚 24px 按钮（48px 槽）：恢复 + 更多。
            // 常驻显示而非悬停才显形，键盘 Tab 与读屏均可达；完整动作走更多菜单/右键。
            let restore_button =
                widgets::icon_button(
                    &p,
                    ("restore-task", id as usize),
                    icons::ARCHIVE_RESTORE,
                    24.,
                    false,
                )
                .aria_label("恢复为待办")
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.toggle_task(id, true, cx)
                }));
            let more_button =
                widgets::icon_button(&p, ("more-task", id as usize), icons::MORE, 24., false)
                    .aria_label("更多操作")
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        let position = match event {
                            ClickEvent::Mouse(click) => click.down.position,
                            _ => window.mouse_position(),
                        };
                        this.open_task_menu(id, position, window, cx);
                    }));
            row = row
                .child(crate::ui::tooltip::trigger_styled(
                    ("restore-task-tip", id as usize),
                    "恢复为待办",
                    None,
                    |inner| inner.w(px(24.)).flex_shrink_0(),
                    restore_button,
                    cx,
                ))
                .child(crate::ui::tooltip::trigger_styled(
                    ("more-task-tip", id as usize),
                    "更多操作（同右键菜单）",
                    None,
                    |inner| inner.w(px(24.)).flex_shrink_0(),
                    more_button,
                    cx,
                ));
        }
        self.finish_task_row(row, &p, id, done, selected, layout == TableLayout::List)
    }

    /// 任务行外壳：点击 / 键盘 / 多选 / 右键 / 手动排序拖拽与悬停、选中底色。
    ///
    /// 双行留白行与表格/Logbook 列式行共用，保证两套视觉下的行为、快捷键、
    /// 无障碍语义完全一致；行高由调用方按各自口径传入。
    #[allow(clippy::too_many_arguments)]
    fn task_row_frame(
        &self,
        p: &Palette,
        id: i64,
        title: &str,
        done: bool,
        selected: bool,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = *p;
        let drag_entity = cx.entity();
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
                title
            )))
            // 键盘可达：Tab 聚焦行，Enter/Space 打开详情，x 多选，Esc 退出多选。
            .tab_index(0)
            .focus_visible(move |style| {
                style
                    .bg(p.accent_soft())
                    .shadow(motion::focus_ring(p.accent))
            })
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
            .h(px(height))
            // 与表头 column_header / 分组头同用 theme::list_inset()，左右严格对齐。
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
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_task_menu(id, event.position, window, cx);
                    cx.stop_propagation();
                }),
            );
        row = row.when(self.prefs.sort_key == SortKey::Manual, {
            let drag_entity = drag_entity.clone();
            let title = title.to_string();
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
                .on_drag_move::<ListDrag>(move |event: &DragMoveEvent<ListDrag>, _window, cx| {
                    let middle = event.bounds.origin.y + event.bounds.size.height / 2.0;
                    let above = event.event.position.y < middle;
                    let hover = Some((id, above));
                    hover_entity.update(cx, |this, cx| {
                        if this.drag_hover != hover {
                            this.drag_hover = hover;
                            cx.notify();
                        }
                    });
                })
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
        row
    }

    /// 任务行勾选单元（双行行 / 表格 / Logbook 共用）。
    ///
    /// 读屏语义 `task-checkbox-{id}`、键盘 Space/Enter、点击切换完成/多选、
    /// 完成弹跳动画集中在同一处，避免两套行渲染各自漂移。
    #[allow(clippy::too_many_arguments)]
    fn task_check_cell(
        &self,
        p: &Palette,
        id: i64,
        title: &str,
        done: bool,
        ring: Hsla,
        slot_width: f32,
        box_size: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = *p;
        let a11y_entity = cx.entity();
        let multi = !self.selected_ids.is_empty();
        let marked = self.selected_ids.contains(&id);
        let checked_state = if multi { marked } else { done };
        let checkbox = widgets::checkbox_sized(&p, checked_state, ring, box_size);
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
        let checkbox: AnyElement = if let Some(seq) = pop_seq {
            checkbox
                .with_animation(
                    ("task-check-pop", seq),
                    Animation::new(motion::duration(std::time::Duration::from_millis(
                        motion::POP_MS,
                    )))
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
        };
        div()
            .id(("check-cell", id as usize))
            .w(px(slot_width))
            .flex_shrink_0()
            .flex()
            // 读屏语义：勾选框的选中态直接进 AccessKit 树（NVDA/UIA 可读）。
            // 稳定外部 id 让 UIA 自动化可按数值任务 id 复核，不依赖中文标题。
            .role(Role::CheckBox)
            .accessibility_id(SharedString::from(format!("task-checkbox-{id}")))
            .aria_toggled(checked_state.into())
            .aria_label(SharedString::from(title.to_string()))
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
            .child(checkbox)
    }

    /// 行尾「我的一天 + 收藏」两枚快捷钮（普通列表与表格共用同一位置与提示）。
    ///
    /// `tabbable = false` 对应普通列表未悬停/未选中的隐藏态：按钮仍可鼠标点击
    /// （悬停整行即显现），但不进 Tab 顺序，避免键盘焦点落到 opacity=0 的隐形钮上。
    fn task_quick_actions(
        &self,
        p: &Palette,
        id: i64,
        my_day_today: bool,
        favorite: bool,
        tabbable: bool,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let p = *p;
        let my_day_tip = if my_day_today {
            "移出我的一天"
        } else {
            "加入我的一天"
        };
        let my_day_button = widgets::icon_button(
            &p,
            ("myday-task", id as usize),
            icons::SUNRISE,
            24.,
            my_day_today,
        )
        .aria_label(my_day_tip)
        .when(my_day_today, |style| {
            style.text_color(Hsla::from(rgb(crate::theme::my_day_hex())))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.toggle_my_day(id, my_day_today, cx)
        }))
        .when(!tabbable, |button| button.tab_stop(false));
        let my_day = crate::ui::tooltip::trigger_styled(
            ("myday-task-tip", id as usize),
            my_day_tip,
            None,
            |inner| inner.w(px(24.)).flex_shrink_0(),
            my_day_button,
            cx,
        )
        .into_any_element();

        let fav_tip = if favorite { "取消收藏" } else { "收藏" };
        let fav_button =
            widgets::icon_button(&p, ("fav-task", id as usize), icons::STAR, 24., favorite)
                .aria_label(fav_tip)
                .when(favorite, |style| {
                    style.text_color(Hsla::from(rgb(crate::theme::favorite_hex())))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.set_favorite(id, !favorite, cx)
                }))
                .when(!tabbable, |button| button.tab_stop(false));
        let fav = crate::ui::tooltip::trigger_styled(
            ("fav-task-tip", id as usize),
            fav_tip,
            None,
            |inner| inner.w(px(24.)).flex_shrink_0(),
            fav_button,
            cx,
        )
        .into_any_element();
        (my_day, fav)
    }

    /// 行状态收尾：拖拽插入线、完成闪底淡出与 FLIP 落位（两种行共用）。
    fn finish_task_row(
        &self,
        row: Stateful<Div>,
        p: &Palette,
        id: i64,
        done: bool,
        selected: bool,
        list_layout: bool,
    ) -> AnyElement {
        let p = *p;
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
        if list_layout {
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
