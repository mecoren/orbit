//! 列表/表格卡片与批量操作条渲染。
//!
//! 拆自 `app.rs`（R5）：卡片、行/表头与批量条；写路径仍走 OrbitApp。

use super::*;

impl OrbitApp {
    pub(super) fn list_card(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let rows = self.visible_rows();
        let planned = self.selection.quick_view() == Some(QuickView::Planned);
        let logbook = self.selection.quick_view() == Some(QuickView::Done);
        let logbook_filtered_empty = logbook
            && self.logbook_filters_active()
            && self
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.done > 0);

        // 虚拟列表：只渲染可见行（分组头 30 / 任务行 36），10k 行不建全量 Element。
        let body: AnyElement = if rows.is_empty() {
            if logbook_filtered_empty {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(widgets::empty_state(
                        &p,
                        icons::INBOX,
                        "当前筛选下没有完成记录",
                        "调整项目或时间范围，或清除筛选后再看看。",
                    ))
                    .child(
                        widgets::button(
                            &p,
                            "logbook-empty-clear",
                            "清除筛选",
                            ButtonKind::Secondary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| this.clear_logbook_filters(cx),
                        )),
                    )
                    .into_any_element()
            } else {
                let (title, hint) = if logbook {
                    (
                        "还没有完成记录",
                        "完成的任务会按完成日归档在这里，形成你的完成历史",
                    )
                } else if !self.keyword.is_empty() {
                    ("没有符合条件的任务", "换个关键词，或清空搜索后再看看。")
                } else if planned {
                    (
                        "暂无计划任务",
                        "给任务加上截止日期后，会按先前 / 今天 / 明天 / 稍后归到这里",
                    )
                } else {
                    // 与待办页底部居中的悬浮加号入口保持一致。
                    ("暂无任务", "点击底部「＋」输入标题，回车即可创建。")
                };
                let empty = widgets::empty_state(&p, icons::INBOX, title, hint);
                // 空态入口：非搜索/非完成记录时给「新建任务」（Tauri 空态同语义）。
                if logbook || !self.keyword.is_empty() {
                    empty.into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(empty)
                        .child(
                            widgets::button(
                                &p,
                                "empty-create-task",
                                "新建任务",
                                ButtonKind::Primary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.pending_create = true;
                                    cx.notify();
                                },
                            )),
                        )
                        .into_any_element()
                }
            }
        } else {
            let app_entity = cx.entity();
            let view = self
                .list_body_view
                .get_or_init(|| {
                    cx.new(|cx| {
                        chrome::ChromeView::new(chrome::ChromeKind::ListBody, app_entity, cx)
                    })
                })
                .clone();
            // 与表格一致的缓存边界：滚动自通知只重渲 ListBody 子树，宿主帧复用缓存。
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(view.cached(gpui::StyleRefinement::default().size_full()))
                .into_any_element()
        };

        let mut card = widgets::sheet().min_w_0().child(self.today_strip(&p, cx));
        if logbook {
            // Logbook（已完成）保留「表格账本」列头；普通列表改为双行留白任务行，
            // 不再渲染列头与固定列（与表格视图形成清晰区分）。
            card = card
                .child(self.logbook_filter_bar(&p, window, cx))
                .child(self.column_header(&p, TableLayout::List));
        }
        card.child(body).into_any_element()
    }
    /// 批量写同一 patch：一次 runtime 内逐条写库，完成后只 reload 一次。
    /// 批量动作的逆 patch 集合（选中任务的原字段值；快照缺失的任务跳过）。
    pub(super) fn batch_previous_patches(
        &self,
        patch: &TodoTaskUpdateInput,
    ) -> Vec<(i64, TodoTaskUpdateInput)> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        self.selected_ids
            .iter()
            .filter_map(|id| {
                snapshot
                    .task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .map(|task| (*id, invert_batch_patch(task, patch)))
            })
            .collect()
    }
    pub(super) fn batch_patch(
        &mut self,
        patch: TodoTaskUpdateInput,
        label: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let count = ids.len();
        // 撤销快照：只记录本次 patch 触及的字段原值（批量写成功后可写回）。
        let previous = self.batch_previous_patches(&patch);
        let undo_label = label.to_string();
        // P4：批量乐观 patch（单次重算计数 + 一次 sync_views）。
        self.apply_task_updates_optimistic(&ids, &patch, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    // 逐条容错：单条失败不中止后续，并精确记录失败 id
                    // （Tauri `batchUpdate` try/catch 同口径）。
                    let mut failed: Vec<i64> = Vec::new();
                    for id in ids {
                        if business_api::update_todo_task(&pool, id, &patch)
                            .await
                            .is_err()
                        {
                            failed.push(id);
                        }
                    }
                    failed
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(failed) => {
                        this.selected_ids.clear();
                        let patches: Vec<(i64, TodoTaskUpdateInput)> = previous
                            .into_iter()
                            .filter(|(id, _)| !failed.contains(id))
                            .collect();
                        if !patches.is_empty() {
                            this.arm_undo_entry(
                                UndoKind::BatchRestoreFields {
                                    patches,
                                    label: undo_label,
                                    next_instances: Vec::new(),
                                },
                                cx,
                            );
                        }
                        if failed.is_empty() {
                            this.push_toast(
                                format!("已{label} {count} 条"),
                                crate::ui::toast::ToastKind::Success,
                                cx,
                            );
                        } else {
                            // 失败行由 reload 收敛回库内真值；成功行已落库。
                            this.reload(cx);
                            this.push_toast(
                                format!("{label}：{count} 条中 {} 条失败", failed.len()),
                                crate::ui::toast::ToastKind::Error,
                                cx,
                            );
                        }
                        // 批量纯字段写：乐观快照即真值；失败分支才 reload 回滚。
                        cx.notify();
                    }
                    Err(error) => {
                        // 回滚乐观批量 patch。
                        this.reload(cx);
                        this.push_toast(
                            format!("{label}失败：{error}"),
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn selected_all_done(&self) -> bool {
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        !self.selected_ids.is_empty()
            && self.selected_ids.iter().all(|id| {
                snapshot
                    .task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .is_some_and(|task| task.done != 0)
            })
    }
    /// 批量完成/取消完成：完成走引擎（重复任务续排），取消只清标记。
    pub(super) fn batch_toggle_complete(&mut self, cx: &mut Context<Self>) {
        if self.selected_all_done() {
            let mut patch = service::empty_task_update();
            patch.status = Some("pending".into());
            patch.done = Some(0);
            patch.done_at = Some(None);
            self.batch_patch(patch, "移回待办", cx);
        } else {
            self.complete_selected(cx);
        }
    }
    pub(super) fn batch_set_status(&mut self, status: &str, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.status = Some(status.to_string());
        patch.done = Some(0);
        patch.done_at = Some(None);
        self.batch_patch(
            patch,
            if status == "doing" {
                "移入进行中"
            } else {
                "移回待办"
            },
            cx,
        );
    }
    pub(super) fn batch_set_my_day(&mut self, cx: &mut Context<Self>) {
        let today = date_utils::start_of_day(self.now_ms());
        let mut patch = service::empty_task_update();
        patch.my_day_date = Some(Some(today));
        self.batch_patch(patch, "加入我的一天", cx);
    }
    pub(super) fn batch_set_favorite(&mut self, value: bool, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.is_favorite = Some(i32::from(value));
        self.batch_patch(patch, if value { "收藏" } else { "取消收藏" }, cx);
    }
    pub(super) fn batch_set_priority(&mut self, priority: i32, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.priority = Some(priority.clamp(0, 5));
        self.batch_patch(patch, "设置优先级", cx);
    }
    /// 批量改期：按每任务原 due 复用 `logic::reschedule_due` 的时间语义
    /// （原时刻保留、零点/无截止归 18:00、同日跳过），`None` = 清除档。
    /// 逐条容错；撤销恢复原 due（Tauri `batchSetDueDate` 同口径）。
    pub(super) fn batch_reschedule_due(&mut self, day_zero: Option<i64>, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let items: Vec<(i64, Option<i64>)> = ids
            .iter()
            .filter_map(|id| {
                snapshot
                    .task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .map(|task| (task.id, task.due_date))
            })
            .collect();
        let plans = logic::plan_batch_due(&items, day_zero);
        if plans.is_empty() {
            self.selected_ids.clear();
            self.push_toast(
                if day_zero.is_some() {
                    "所选任务已在该日期"
                } else {
                    "所选任务均无截止"
                },
                crate::ui::toast::ToastKind::Info,
                cx,
            );
            cx.notify();
            return;
        }
        // 撤销快照取本次 patch 触及的字段（due_date）原值。
        let mut probe = service::empty_task_update();
        probe.due_date = Some(day_zero);
        let previous = self.batch_previous_patches(&probe);
        let total = ids.len();
        let changed = plans.len();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let mut done_ids = Vec::new();
                    let mut failed = 0usize;
                    for (id, due) in plans {
                        let mut patch = service::empty_task_update();
                        patch.due_date = Some(due);
                        match business_api::update_todo_task(&pool, id, &patch).await {
                            Ok(_) => done_ids.push(id),
                            Err(_) => failed += 1,
                        }
                    }
                    (done_ids, failed)
                })
                .await;
            this.update(cx, |this, cx| match result {
                Ok((done_ids, failed)) => {
                    this.selected_ids.clear();
                    let patches: Vec<(i64, TodoTaskUpdateInput)> = previous
                        .into_iter()
                        .filter(|(id, _)| done_ids.contains(id))
                        .collect();
                    if !patches.is_empty() {
                        this.arm_undo_entry(
                            UndoKind::BatchRestoreFields {
                                patches,
                                label: if day_zero.is_some() {
                                    "批量改期".into()
                                } else {
                                    "清除截止".into()
                                },
                                next_instances: Vec::new(),
                            },
                            cx,
                        );
                    }
                    let label = if day_zero.is_some() {
                        "批量改期"
                    } else {
                        "清除截止"
                    };
                    if failed > 0 {
                        this.push_toast(
                            format!("{label}：{total} 条中 {failed} 条失败"),
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                    } else {
                        this.push_toast(
                            format!("已{label} {changed} 条"),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                    }
                    this.reload(cx);
                    cx.notify();
                }
                Err(error) => {
                    this.push_toast(
                        format!("批量改期失败：{error}"),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    );
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    /// 批量移动项目：`project_id` 与目标项目尾位 `position` 双字段写，
    /// 尾位按 `midpoint` 逐条推进（整批同一 position 会让手动排序退化为按
    /// id）；撤销恢复原 `project_id + position`（Tauri `batchMoveToProject`）。
    pub(super) fn batch_set_project(&mut self, project_id: Option<i64>, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let max_pos = snapshot
            .tasks
            .iter()
            .filter(|task| task.project_id == project_id && !self.selected_ids.contains(&task.id))
            .map(|task| task.position)
            .fold(0.0_f64, f64::max);
        let mut plans: Vec<(i64, f64)> = Vec::with_capacity(ids.len());
        let mut cursor = max_pos;
        for id in &ids {
            cursor = logic::midpoint(Some(cursor), None);
            plans.push((*id, cursor));
        }
        let previous: Vec<(i64, TodoTaskUpdateInput)> = ids
            .iter()
            .filter_map(|id| {
                let task = snapshot
                    .task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))?;
                let mut patch = service::empty_task_update();
                patch.project_id = Some(task.project_id);
                patch.position = Some(task.position);
                Some((*id, patch))
            })
            .collect();
        let total = ids.len();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let mut moved = Vec::new();
                    let mut failed = 0usize;
                    for (id, position) in plans {
                        let mut patch = service::empty_task_update();
                        patch.project_id = Some(project_id);
                        patch.position = Some(position);
                        match business_api::update_todo_task(&pool, id, &patch).await {
                            Ok(_) => moved.push(id),
                            Err(_) => failed += 1,
                        }
                    }
                    (moved, failed)
                })
                .await;
            this.update(cx, |this, cx| match result {
                Ok((moved, failed)) => {
                    this.selected_ids.clear();
                    let patches: Vec<(i64, TodoTaskUpdateInput)> = previous
                        .into_iter()
                        .filter(|(id, _)| moved.contains(id))
                        .collect();
                    if !patches.is_empty() {
                        this.arm_undo_entry(
                            UndoKind::BatchRestoreFields {
                                patches,
                                label: "移动到项目".into(),
                                next_instances: Vec::new(),
                            },
                            cx,
                        );
                    }
                    if failed > 0 {
                        this.push_toast(
                            format!("批量移动项目：{total} 条中 {failed} 条失败"),
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                    } else {
                        this.push_toast(
                            format!("已移动到项目 {total} 条"),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                    }
                    this.reload(cx);
                    cx.notify();
                }
                Err(error) => {
                    this.push_toast(
                        format!("移动到项目失败：{error}"),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    );
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    /// 批量标签：全部已挂则全部卸下，否则全部挂上；成功本地投影更新 + 5s 撤销。
    pub(super) fn batch_toggle_label(
        &mut self,
        label_id: i64,
        label_title: String,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let previous: Vec<(i64, bool)> = {
            let Some(snapshot) = self.snapshot.as_ref() else {
                return;
            };
            let mut ids: Vec<i64> = self
                .selected_ids
                .iter()
                .copied()
                .filter(|id| snapshot.task_by_id.contains_key(id))
                .collect();
            ids.sort_unstable();
            ids.into_iter()
                .map(|id| {
                    let linked = snapshot
                        .task_label_index
                        .get(&id)
                        .is_some_and(|labels| labels.contains(&label_id));
                    (id, linked)
                })
                .collect()
        };
        if previous.is_empty() {
            return;
        }
        let linked_count = previous.iter().filter(|(_, linked)| *linked).count();
        let should_link = matches!(
            logic::batch_label_toggle(previous.len(), linked_count),
            logic::BatchLabelToggle::AttachAll
        );
        let changed: Vec<(i64, bool)> = previous
            .iter()
            .copied()
            .filter(|(_, linked)| *linked != should_link)
            .collect();
        if changed.is_empty() {
            return;
        }
        let local_changes: Vec<(i64, i64, bool)> = changed
            .iter()
            .map(|(task_id, _)| (*task_id, label_id, should_link))
            .collect();
        self.apply_local_batch_labels(&local_changes, cx);
        let handle = self.service.handle();
        let undo_restores = changed.clone();
        let undo_label = label_title.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for (task_id, was_linked) in changed {
                        service::toggle_task_label(&pool, task_id, label_id, was_linked).await?;
                    }
                    Ok::<(), String>(())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.selected_ids.clear();
                        let changed_count = undo_restores.len();
                        this.arm_undo_entry(
                            UndoKind::BatchLabels {
                                label_id,
                                label: undo_label.clone(),
                                restores: undo_restores,
                            },
                            cx,
                        );
                        this.push_toast(
                            format!(
                                "已{}标签「{}」{} 条",
                                if should_link { "添加" } else { "移除" },
                                undo_label,
                                changed_count
                            ),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                    }
                    Err(error) => {
                        this.rollback_after_write_error(cx);
                        this.push_toast(
                            format!("批量标签失败：{error}"),
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 批量复制：逐条复用 core `duplicate_task`，成功后本地插入全部副本并清空多选。
    pub(super) fn batch_duplicate(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let mut ids: Vec<i64> = self.selected_ids.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        ids.sort_unstable();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let mut copies = Vec::with_capacity(ids.len());
                    for id in ids {
                        copies.push(service::duplicate_task(&pool, id).await?);
                    }
                    Ok::<_, String>(copies)
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(copies) => {
                        let count = copies.len();
                        this.selected_ids.clear();
                        this.apply_local_tasks_duplicated(copies, cx);
                        this.push_toast(
                            format!("已复制 {count} 条任务"),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                    }
                    Err(error) => {
                        this.rollback_after_write_error(cx);
                        this.push_toast(
                            format!("批量复制失败：{error}"),
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 多选工具条（Tauri `task-list-view.tsx` 同款）：底部居中浮动，
    /// 计数 + 图标动作 + 优先级/改期/项目三档菜单 + 删除 + 退出。
    pub(super) fn batch_bar(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.selected_ids.len();
        if count == 0 {
            return None;
        }
        let p = *p;
        let all_done = self.selected_all_done();
        let mut bar = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            .child(
                div()
                    .px(px(8.))
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child(format!("已选 {count} 条")),
            )
            .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(p.stroke));
        macro_rules! tip_button {
            ($id:expr, $text:expr, $button:expr $(,)?) => {{
                let button = $button;
                crate::ui::tooltip::trigger($id, $text, button, cx)
            }};
        }
        bar = bar
            .child(tip_button!(
                "batch-tip-complete",
                if all_done {
                    "标记未完成"
                } else {
                    "标记完成"
                },
                widgets::icon_button(
                    &p,
                    "batch-complete",
                    if all_done {
                        icons::CIRCLE_DOT
                    } else {
                        icons::CIRCLE_CHECK
                    },
                    32.,
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.batch_toggle_complete(cx)
                })),
            ))
            .child(tip_button!(
                "batch-tip-status",
                if all_done {
                    "移回待办"
                } else {
                    "移入进行中"
                },
                widgets::icon_button(&p, "batch-status", icons::CIRCLE_DOT, 32., false).on_click(
                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.batch_set_status(if all_done { "pending" } else { "doing" }, cx)
                    }),
                ),
            ))
            .child(tip_button!(
                "batch-tip-myday",
                "加入我的一天",
                widgets::icon_button(&p, "batch-myday", icons::SUNRISE, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.batch_set_my_day(cx)),
                ),
            ))
            .child(tip_button!(
                "batch-tip-fav",
                "收藏",
                widgets::icon_button(&p, "batch-fav", icons::STAR, 32., false).on_click(
                    cx.listener(
                        |this, _: &ClickEvent, _window, cx| this.batch_set_favorite(true, cx)
                    ),
                ),
            ))
            .child(tip_button!(
                "batch-tip-unfav",
                "取消收藏",
                widgets::icon_button(&p, "batch-unfav", icons::STAR, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.batch_set_favorite(false, cx)
                    }),
                ),
            ));
        // 优先级六档菜单。
        let entity = cx.entity().downgrade();
        let priority_items: Vec<OrbitMenuItem> = crate::state::PRIORITY_LABELS
            .iter()
            .enumerate()
            .map(|(level, label)| {
                let owner = entity.clone();
                OrbitMenuItem::new(*label)
                    .icon("icons/flag.svg", theme::priority_color(level as i32))
                    .on_click(move |_window, cx| {
                        owner
                            .update(cx, |this, cx| this.batch_set_priority(level as i32, cx))
                            .ok();
                    })
            })
            .collect();
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-priority",
            "设置优先级",
            widgets::icon_button(&p, "batch-priority", "icons/flag.svg", 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor_center(&trigger_bounds, window),
                        priority_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        // 批量标签：全选（打勾）/部分（标“部分”）/未选；点击统一挂上或统一卸下。
        let selected_for_labels: Vec<i64> = self.selected_ids.iter().copied().collect();
        let labels: Vec<(i64, String, String, usize)> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .labels
                    .iter()
                    .map(|label| {
                        let linked = selected_for_labels
                            .iter()
                            .filter(|id| {
                                snapshot
                                    .task_label_index
                                    .get(id)
                                    .is_some_and(|ids| ids.contains(&label.id))
                            })
                            .count();
                        (
                            label.id,
                            label.title.clone(),
                            label.hex_color.clone(),
                            linked,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut label_items: Vec<OrbitMenuItem> = Vec::new();
        for (label_id, title, hex, linked) in labels {
            let (all, partial) = logic::batch_label_indicator(count, linked);
            let text = if partial {
                format!("{title}（部分）")
            } else {
                title.clone()
            };
            let owner = entity.clone();
            label_items.push(
                OrbitMenuItem::new(text)
                    .icon(icons::TAG, project_color(&hex))
                    .checked(all)
                    .on_click(move |_window, cx| {
                        owner
                            .update(cx, |this, cx| {
                                this.batch_toggle_label(label_id, title.clone(), cx)
                            })
                            .ok();
                    }),
            );
        }
        if label_items.is_empty() {
            label_items.push(OrbitMenuItem::new("暂无标签").disabled(true));
        }
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-label",
            "批量标签",
            widgets::icon_button(&p, "batch-label", icons::TAG, 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor_center(&trigger_bounds, window),
                        label_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        // 改期：今天 / 明天 / 下周一 / 清除。按各任务原截止保留时分秒，
        // 零点/无截止归 18:00（React `rescheduleDue` 同口径）。
        let today_zero = date_utils::start_of_day(self.now_ms());
        let entity = cx.entity().downgrade();
        let due_today = entity.clone();
        let due_tomorrow = entity.clone();
        let due_monday = entity.clone();
        let due_clear = entity.clone();
        let due_items = vec![
            OrbitMenuItem::new("今天").on_click(move |_window, cx| {
                due_today
                    .update(cx, |this, cx| {
                        this.batch_reschedule_due(Some(today_zero), cx)
                    })
                    .ok();
            }),
            OrbitMenuItem::new("明天").on_click(move |_window, cx| {
                due_tomorrow
                    .update(cx, |this, cx| {
                        this.batch_reschedule_due(Some(date_utils::add_days(today_zero, 1)), cx)
                    })
                    .ok();
            }),
            OrbitMenuItem::new("下周一").on_click(move |_window, cx| {
                due_monday
                    .update(cx, |this, cx| {
                        let monday = date_utils::start_of_week(today_zero) + 7 * DAY_MS;
                        this.batch_reschedule_due(Some(monday), cx)
                    })
                    .ok();
            }),
            OrbitMenuItem::separator(),
            OrbitMenuItem::new("清除截止").on_click(move |_window, cx| {
                due_clear
                    .update(cx, |this, cx| this.batch_reschedule_due(None, cx))
                    .ok();
            }),
        ];
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-due",
            "批量改期",
            widgets::icon_button(&p, "batch-due", icons::CALENDAR_CLOCK, 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor_center(&trigger_bounds, window),
                        due_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        // 移动到项目（未分组 + 全部活跃项目）。
        let entity = cx.entity().downgrade();
        let mut project_items = vec![OrbitMenuItem::new("未分组").on_click(move |_window, cx| {
            entity
                .update(cx, |this, cx| this.batch_set_project(None, cx))
                .ok();
        })];
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                let owner = cx.entity().downgrade();
                let id = project.id;
                project_items.push(
                    OrbitMenuItem::new(project.title.clone())
                        .icon(icons::FOLDER, project_color(&project.hex_color))
                        .on_click(move |_window, cx| {
                            owner
                                .update(cx, |this, cx| this.batch_set_project(Some(id), cx))
                                .ok();
                        }),
                );
            }
        }
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-project",
            "移动到项目",
            widgets::icon_button(&p, "batch-project", icons::FOLDER, 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor_center(&trigger_bounds, window),
                        project_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        bar = bar
            .child(tip_button!(
                "batch-tip-duplicate",
                "复制所选",
                widgets::icon_button(&p, "batch-duplicate", icons::COPY, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.batch_duplicate(cx)),
                ),
            ))
            .child(tip_button!(
                "batch-tip-delete",
                "删除",
                widgets::icon_button(&p, "batch-delete", icons::TRASH, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.request_batch_delete(cx)),
                ),
            ))
            .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(p.stroke))
            .child(tip_button!(
                "batch-tip-exit",
                "退出多选",
                widgets::icon_button(&p, "batch-clear", icons::X, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.selected_ids.clear();
                        cx.notify();
                    }),
                ),
            ));
        let bar = bar.with_animation(
            "batch-bar-enter",
            Animation::new(motion::duration(std::time::Duration::from_millis(
                motion::SPRING_MS,
            )))
            .with_easing(motion::spring_ease()),
            |bar, delta| {
                let progress = motion::spring_progress(delta);
                bar.opacity(0.3 + 0.7 * progress)
                    .top(px((1. - progress) * 8.))
            },
        );
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(16.))
                .flex()
                .justify_center()
                .child(bar)
                .into_any_element(),
        )
    }
    /// 虚拟列表按索引取行：分组头与任务行共用同一行模型。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_list_row(
        &self,
        rows: &[ListRow],
        index: usize,
        now: i64,
        today_zero: i64,
        today_end: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        match rows.get(index) {
            Some(ListRow::Header(header)) => self.group_header(
                &p,
                &header.key,
                &header.label,
                header.count,
                header.overdue,
                header.collapsible,
                cx,
            ),
            Some(ListRow::DoneDay(day)) => self.logbook_day_header(&p, &day.label, day.count),
            Some(ListRow::Task(task_index)) => {
                let Some(task) = self
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.tasks.get(*task_index))
                else {
                    return div().into_any_element();
                };
                if self.selection.quick_view() == Some(QuickView::Done) {
                    // Logbook 账本行：保留既有列式布局（标签/优先级/项目/完成列）。
                    self.task_row(&p, TableLayout::List, task, now, today_zero, today_end, cx)
                } else {
                    self.list_task_row(&p, task, now, today_zero, today_end, cx)
                }
            }
            None => div().into_any_element(),
        }
    }
    pub(super) fn table_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let indices = self.visible_indices_shared();
        let tasks = self.snapshot_tasks();
        let frame_now = self.now_ms();
        let today_zero = date_utils::start_of_day(frame_now);
        let today_end = date_utils::next_day_start(today_zero);
        let mut body: Vec<AnyElement> = Vec::new();
        if indices.is_empty() {
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(widgets::empty_state(
                        &p,
                        icons::TABLE,
                        "没有可显示的任务",
                        "切换视图或创建一条任务。",
                    ))
                    .child(
                        widgets::button(&p, "empty-create-table", "新建任务", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.pending_create = true;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        } else {
            for task in logic::visible_task_refs(tasks, &indices) {
                body.push(self.task_row(
                    &p,
                    TableLayout::Table,
                    task,
                    frame_now,
                    today_zero,
                    today_end,
                    cx,
                ));
            }
        }

        widgets::sheet()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.today_strip(&p, cx))
            .child(self.column_header(&p, TableLayout::Table))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .id("table-scroll")
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }
    pub(super) fn column_header(&self, p: &Palette, layout: TableLayout) -> Div {
        let cell = |label: &'static str, width: f32| {
            div()
                .w(px(width))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(crate::theme::font(FONT_XS))
                .font_weight(crate::theme::body_weight())
                .text_color(p.muted)
                .child(label)
        };
        let logbook =
            layout == TableLayout::List && self.selection.quick_view() == Some(QuickView::Done);
        let mut row = div()
            .flex()
            .items_center()
            .h(px(TABLE_HEADER_HEIGHT))
            .px(px(theme::list_inset()))
            .border_b_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .flex_shrink_0()
            .child(div().w(px(logic::ROW_CHECK_WIDTH)).flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    // Logbook 行内标题左侧固定 34px 元信息图标槽，表头文字同样缩进对齐标题起点。
                    .when(logbook, |style| {
                        style.pl(px(logic::LOGBOOK_META_STRIP_WIDTH))
                    })
                    .text_size(crate::theme::font(FONT_XS))
                    .font_weight(crate::theme::body_weight())
                    .text_color(p.muted)
                    .child(if logbook { "任务" } else { "任务名称" }),
            );
        // Logbook（方案 A）：标签独立成列；原「截止」列位置让给「完成」时刻（截止进悬停提示）。
        // 标签列在优先级左侧，与行内 child 顺序严格一致。
        if logbook {
            row = row.child(cell("标签", logic::LOGBOOK_TAG_WIDTH));
        } else {
            row = row.child(cell("截止", logic::ROW_DUE_WIDTH));
        }
        row = row
            .child(cell("优先级", logic::ROW_PRIORITY_WIDTH))
            .child(cell("项目", logic::ROW_PROJECT_WIDTH));
        if logbook {
            row = row.child(cell("完成", logic::LOGBOOK_DONE_TIME_WIDTH));
        }
        if layout == TableLayout::Table {
            row = row.child(cell("创建", 108.)).child(cell("状态", 64.));
        }
        // 行尾固定两枚 24px 快捷钮（普通列表：我的一天 + 收藏；Logbook：恢复 + 更多），
        // 与 task_row 共用 ROW_TRAILING_WIDTH，表头与行内容右缘严格对齐。
        row.child(div().w(px(logic::ROW_TRAILING_WIDTH)).flex_shrink_0())
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn group_header(
        &self,
        p: &Palette,
        key: &str,
        label: &str,
        count: usize,
        overdue: bool,
        collapsible: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = collapsible && !self.collapsed.contains(key);
        let color = if overdue { p.danger } else { p.accent };
        let key_owned = key.to_string();
        let mut head = div()
            .id(format!("group-{key}"))
            .flex()
            .items_center()
            .w_full()
            .gap(px(8.))
            .h(px(theme::group_header_height()))
            // 与双行列表行同用 list_inset，分组标题左缘与勾选框对齐。
            .px(px(theme::list_inset()))
            .bg(if overdue {
                p.danger.opacity(0.08)
            } else {
                p.accent.opacity(0.08)
            })
            .border_b_1()
            .border_color(p.stroke);
        if collapsible {
            head = head
                .cursor_pointer()
                .hover(move |style| {
                    style.bg(if overdue {
                        p.danger.opacity(0.12)
                    } else {
                        p.accent.opacity(0.12)
                    })
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.collapsed.contains(&key_owned) {
                        this.collapsed.remove(&key_owned);
                    } else {
                        this.collapsed.insert(key_owned.clone());
                    }
                    this.persist_collapsible_state();
                    cx.notify();
                }))
                .child(widgets::glyph(
                    if open {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-right.svg"
                    },
                    12.,
                ));
        }
        if overdue {
            // 逾期处置条：警示三角（参考 Tauri / 竞品列表告警条），语义比圆点更明确。
            head = head.child(widgets::icon(icons::TRIANGLE_ALERT, 13., color));
        } else {
            head = head.child(
                div()
                    .size(px(7.))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(color),
            );
        }
        head = head
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!("{count}")),
            );
        if overdue {
            // 逾期处置条「顺延」：今天 / 明天两档（点选即执行，不折叠分组）。
            let entity = cx.entity().downgrade();
            let today_entity = entity.clone();
            let tomorrow_entity = entity;
            let items = vec![
                OrbitMenuItem::new("顺延到今天").on_click(move |_window, cx| {
                    today_entity
                        .update(cx, |this, cx| this.rollover_overdue(true, cx))
                        .ok();
                }),
                OrbitMenuItem::new("顺延到明天").on_click(move |_window, cx| {
                    tomorrow_entity
                        .update(cx, |this, cx| this.rollover_overdue(false, cx))
                        .ok();
                }),
            ];
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            let slot = trigger_bounds.clone();
            head = head.child(div().flex_1()).child(
                div()
                    .id("group-rollover")
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(crate::theme::radius_control()))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.danger.opacity(0.1)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_menu_at(
                            crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                            items.clone(),
                            window,
                            cx,
                        );
                    }))
                    .child(widgets::icon(icons::CALENDAR_CLOCK, 12., p.danger))
                    .child("顺延"),
            );
        }
        head.into_any_element()
    }
    /// 列表主体（虚拟列表 + 自绘滚动条 + 滚轮滑行），挂在独立 `ListBody` 缓存视图内。
    /// 滚轮通知与滑行期 `request_animation_frame` 都只指向当前视图（`window.current_view()`，
    /// 即本 `ListBody`），不再连带 `OrbitApp` 根视图与侧栏/工具条/筛选条逐帧重建。
    pub(super) fn list_body(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let rows = self.visible_rows();
        if rows.is_empty() {
            return div().into_any_element();
        }
        let sizes = self.visible_row_sizes();
        let content_height = self.visible_content_height();
        // 帧级时钟：可见行共用一个 now/今日边界，避免每行各做 3~4 次
        // chrono 本地时区换算（30 行滚动帧从 ~100+ 次降到 2 次）。
        let frame_now = self.now_ms();
        let today_zero = date_utils::start_of_day(frame_now);
        let today_end = date_utils::next_day_start(today_zero);
        let rows_for_render = rows.clone();
        let list = v_virtual_list(
            cx.entity(),
            "list-rows",
            sizes,
            move |this, range, _window, cx| {
                range
                    .map(|index| {
                        this.render_list_row(
                            &rows_for_render,
                            index,
                            frame_now,
                            today_zero,
                            today_end,
                            cx,
                        )
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.list_scroll)
        .flex_1()
        .min_h_0()
        .w_full();
        // C16：Argus 自绘滚动条（虚拟列表本身不画条），轨道按压 87.5% 翻页 +
        // 250ms 后每 50ms 连翻；滚轮 capture 阶段走 glide（Argus 同款）。
        // Logbook 吸顶日头画在 ListBody 内：滚动/滑行只失效 ListBody 子视图（不连带外层卡片头），
        // 吸头条随本函数重算。普通 div 不插 hitbox，滚轮/触控板滚动仍落到下方虚拟列表。
        let sticky_header = if self.selection.quick_view() == Some(QuickView::Done) {
            let scroll_top = (-f32::from(self.list_scroll.offset().y)).max(0.);
            logic::logbook_sticky_header(
                &rows,
                scroll_top,
                theme::logbook_day_height(),
                theme::row_height(),
                theme::group_header_height(),
            )
        } else {
            None
        };
        let list_scrollbar =
            crate::ui::scrollbar::scrollbar("list-scrollbar", &self.list_scroll, p.dark)
                .content(px(content_height))
                .glide_key(crate::ui::smooth_scroll::glide_key("list"));
        div()
            .relative()
            // 与 chrome.rs 的 TodoPage 缓存容器同理：`.cached(size_full)` 外层是 Block 包装节点，
            // 内层根必须显式 `size_full + flex_col`；否则 height:auto 塌成内容高度，叠加
            // overflow_hidden 会把虚拟列表与吸顶日头一起裁成不可见。
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            // 拖到列表空白区（行 hitbox 之外）= 追加到末尾。
            .on_drop::<ListDrag>(cx.listener(|this, drag: &ListDrag, _window, cx| {
                this.drop_task_to_end(drag.task_id, cx);
            }))
            .child(crate::ui::scrollbar::wheel_glide(
                &self.list_scroll,
                &self.list_scroll,
                window.current_view(),
                crate::ui::smooth_scroll::glide_key("list"),
            ))
            .child(list)
            .when_some(sticky_header, |container, sticky| {
                container.child(
                    div()
                        .absolute()
                        .top(px(sticky.translate_y))
                        .left_0()
                        .right_0()
                        .h(px(theme::logbook_day_height()))
                        .bg(p.card())
                        .child(self.logbook_day_header(&p, &sticky.label, sticky.count)),
                )
            })
            .child(list_scrollbar)
            .into_any_element()
    }

    /// 项目筛选菜单项（仅在点开菜单时构建，不随每帧渲染克隆整份回调列表）。
    fn logbook_project_items(&self, p: &Palette, cx: &mut Context<Self>) -> Vec<OrbitMenuItem> {
        let p = *p;
        let entity = cx.entity().downgrade();
        let owner = cx.entity().downgrade();
        let mut project_items = vec![
            OrbitMenuItem::new("全部项目")
                .icon(icons::LIST, p.ink)
                .checked(self.logbook_project == logic::LogbookProject::All)
                .on_click(move |_window, cx| {
                    entity
                        .update(cx, |this, cx| {
                            this.set_logbook_project(logic::LogbookProject::All, cx)
                        })
                        .ok();
                }),
            OrbitMenuItem::new("未分组")
                .icon(icons::INBOX, p.ink)
                .checked(self.logbook_project == logic::LogbookProject::Ungrouped)
                .on_click(move |_window, cx| {
                    owner
                        .update(cx, |this, cx| {
                            this.set_logbook_project(logic::LogbookProject::Ungrouped, cx)
                        })
                        .ok();
                }),
        ];
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                let owner = cx.entity().downgrade();
                let id = project.id;
                let checked = self.logbook_project == logic::LogbookProject::Project(id);
                project_items.push(
                    OrbitMenuItem::new(project.title.clone())
                        .icon(icons::FOLDER, project_color(&project.hex_color))
                        .checked(checked)
                        .on_click(move |_window, cx| {
                            owner
                                .update(cx, |this, cx| {
                                    this.set_logbook_project(logic::LogbookProject::Project(id), cx)
                                })
                                .ok();
                        }),
                );
            }
        }
        project_items
    }

    /// Logbook 筛选条（方案 A）：左侧分段范围 + 项目下拉（文件夹图标 + 箭头）+ 重置；
    /// 右侧弱色摘要只保留「活跃天数 · 最近完成」（总数已在页头 count pill 显示，不再重复
    /// 也不再把筛选后的条数误称「累计完成」）。
    pub(super) fn logbook_filter_bar(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let summary = self.logbook_summary();
        let today_zero = date_utils::start_of_day(self.now_ms());
        let latest = summary
            .latest_day
            .map(|day| logic::logbook_latest_label(day, today_zero))
            .unwrap_or_else(|| "—".to_string());
        let raw_project_label = match self.logbook_project {
            logic::LogbookProject::All => "全部项目".to_string(),
            logic::LogbookProject::Ungrouped => "未分组".to_string(),
            logic::LogbookProject::Project(id) => self
                .snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .projects
                        .iter()
                        .find(|project| project.id == id)
                        .map(|project| project.title.clone())
                })
                .unwrap_or_else(|| "项目".to_string()),
        };
        // 触发钮文字限长，避免超长项目名撑破筛选条；完整名称在下拉项与 tooltip 中可见。
        let project_label = if raw_project_label.chars().count() > 14 {
            format!(
                "{}…",
                raw_project_label.chars().take(14).collect::<String>()
            )
        } else {
            raw_project_label.clone()
        };
        let project_active = self.logbook_project != logic::LogbookProject::All;

        let range_items: Vec<crate::ui::segmented::SegmentItem> = logic::LogbookRange::ALL
            .into_iter()
            .map(|range| {
                crate::ui::segmented::SegmentItem::text(range.label(), self.logbook_range == range)
            })
            .collect();
        let range_entity = cx.entity().downgrade();
        let mut bar = div()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .h(px(40.))
            .px(px(theme::list_inset()))
            .border_b_1()
            .border_color(p.stroke)
            .flex_shrink_0()
            .child(crate::ui::segmented::segments(
                &p,
                "logbook-range",
                &range_items,
                move |index, _event, _window, cx| {
                    if let Some(&range) = logic::LogbookRange::ALL.get(index) {
                        range_entity
                            .update(cx, |this, cx| this.set_logbook_range(range, cx))
                            .ok();
                    }
                },
                window,
                cx,
            ));

        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(
            widgets::button_with_icon(
                &p,
                "logbook-project",
                project_label,
                icons::FOLDER,
                if project_active {
                    ButtonKind::Secondary
                } else {
                    ButtonKind::Ghost
                },
            )
            .h(px(32.))
            .px(px(10.))
            .when(project_active, |style| {
                style.bg(p.accent_soft()).text_color(p.accent)
            })
            .on_prepaint({
                let slot = trigger_bounds.clone();
                move |bounds, _window, _cx| slot.set(Some(bounds))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let project_items = this.logbook_project_items(&p, cx);
                this.open_menu_at(
                    crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                    project_items,
                    window,
                    cx,
                );
            }))
            .child(widgets::icon(
                "icons/chevron-down.svg",
                12.,
                if project_active { p.accent } else { p.muted },
            )),
        );

        if project_active {
            bar = bar.child(crate::ui::tooltip::trigger_styled(
                "logbook-project-clear-tip",
                "清除项目筛选",
                None,
                |wrap| wrap.flex_shrink_0(),
                widgets::icon_button(&p, "logbook-project-clear", icons::X, 24., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.set_logbook_project(logic::LogbookProject::All, cx);
                    }),
                ),
                cx,
            ));
        }
        if self.logbook_filters_active() {
            bar = bar.child(
                widgets::button(&p, "logbook-clear-filters", "重置", ButtonKind::Ghost)
                    .h(px(28.))
                    .px(px(8.))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.clear_logbook_filters(cx)
                    })),
            );
        }

        bar.child(div().flex_1().min_w_0())
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.muted)
                    .child(format!(
                        "活跃 {} 天 · 最近完成 {}",
                        summary.active_days, latest
                    )),
            )
            .into_any_element()
    }
    /// Logbook 完成日头：勾选图标 + 日期（今天为强调色胶囊）+ N 条 + 分隔线。
    ///
    /// 与 Tauri `logbook-view.tsx` 的日头同版式；高度 34 介于段头 30 与行 36
    /// 之间，避免与列表分段头（带折叠箭头与整行底色）混淆。
    pub(super) fn logbook_day_header(&self, p: &Palette, label: &str, count: usize) -> AnyElement {
        let is_today = label == "今天";
        let mut tag = div()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(crate::theme::radius_chip()))
            .text_size(crate::theme::font(FONT_XS))
            .font_weight(FontWeight::MEDIUM);
        tag = if is_today {
            tag.bg(p.accent_soft()).text_color(p.accent)
        } else {
            tag.text_color(p.muted)
        };
        div()
            .flex()
            .items_center()
            .w_full()
            .gap(px(SPACE_MD))
            .h(px(theme::logbook_day_height()))
            .px(px(theme::list_inset()))
            .bg(p.card())
            .child(widgets::icon(icons::CIRCLE_CHECK, ICON_SM, p.ok))
            .child(tag.child(label.to_string()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!("{count} 条")),
            )
            .child(div().flex_1().h(px(1.)).bg(p.stroke))
            .into_any_element()
    }
}
