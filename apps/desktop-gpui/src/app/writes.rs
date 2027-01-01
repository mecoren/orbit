//! 写路径：任务/项目/标签/回收站的写操作与撤销栈入栈。
//!
//! 拆自 `app.rs`（R5）：仅移动实现，不改逻辑。

use super::*;

impl OrbitApp {
    /// 写路径失败回滚：仅失败分支整快照 reload 收敛真值（成功路径禁止 reload）。
    pub(super) fn rollback_after_write_error(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
    }
    pub(super) fn toggle_task(&mut self, id: i64, done: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 撤销快照：当前 done 是旧值；取消完成要带回原 done_at。
        let prev_done_at = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task(id))
            .and_then(|task| task.done_at);
        let prev_done = if done { 1 } else { 0 };
        if done {
            // 取消完成不播完成反馈。
            if self.recent_completion.is_some_and(|(cid, _, _)| cid == id) {
                self.recent_completion = None;
            }
        } else {
            self.completion_seq = self.completion_seq.wrapping_add(1);
            self.recent_completion = Some((id, std::time::Instant::now(), self.completion_seq));
        }
        // P4：先乐观翻转本行；重复任务下一期在写成功回调里本地插入。
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            done: Some(if done { 0 } else { 1 }),
            done_at: Some(if done { None } else { Some(self.now_ms()) }),
            status: Some(if done { "pending" } else { "done" }.to_string()),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(id, &optimistic, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    if done {
                        service::uncomplete_task(&pool, id).await.map(|_| None)
                    } else {
                        service::complete_task(&pool, id).await.map(Some)
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let completed = match result {
                Ok(completed) => completed,
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("更新失败：{error}").into());
                        // 写库失败：回滚乐观 patch。
                        this.rollback_after_write_error(cx);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            this.update(cx, |this, cx| {
                let next_id = completed
                    .as_ref()
                    .and_then(|local| local.next_instance.as_ref())
                    .map(|next| next.task.id);
                let next_due = completed
                    .as_ref()
                    .and_then(|local| local.next_instance.as_ref())
                    .and_then(|next| next.task.due_date);
                this.arm_undo_entry(
                    UndoKind::ToggleDone {
                        id,
                        prev_done,
                        prev_done_at,
                        next_instance: next_id,
                    },
                    cx,
                );
                // 写后本地收敛：完成行/旧提醒/派生的下一期一次补齐，不整快照 reload。
                if let Some(local) = &completed {
                    this.apply_local_completed_tasks(std::slice::from_ref(local), cx);
                    // Tauri `task-actions.ts` 同口径：明确告知列表里多出的那条从哪来。
                    if let Some(due) = next_due
                        && let Some(dt) = Local.timestamp_millis_opt(due).single()
                    {
                        let weekday = ["一", "二", "三", "四", "五", "六", "日"]
                            [dt.weekday().num_days_from_monday() as usize];
                        this.push_toast(
                            format!(
                                "已完成，已生成下一期：{}月{}日（周{}）",
                                dt.month(),
                                dt.day(),
                                weekday
                            ),
                            crate::ui::toast::ToastKind::Success,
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
    pub(super) fn set_favorite(&mut self, id: i64, value: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            is_favorite: Some(i32::from(value)),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(id, &optimistic, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_favorite(&pool, id, value).await })
                .await;
            if let Err(error) = result.unwrap_or_else(|error| Err(error.to_string())) {
                this.update(cx, |this, cx| {
                    this.notice = Some(format!("收藏失败：{error}").into());
                    // 回滚乐观 patch。
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
                return;
            }
            // 纯字段写：乐观 patch 即真值，成功后不再全量 reload（P1 审计）。
            this.update(cx, |_this, cx| cx.notify()).ok();
        })
        .detach();
    }
    pub(super) fn delete_task(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let title = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task(id))
            .map(|task| task.title.clone())
            .unwrap_or_else(|| "任务".to_string());
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::delete_task(&pool, id).await })
                .await;
            if let Err(error) = result.unwrap_or_else(|error| Err(error.to_string())) {
                this.update(cx, |this, cx| {
                    this.notice = Some(format!("删除失败：{error}").into());
                    cx.notify();
                })
                .ok();
                return;
            }
            this.update(cx, |this, cx| {
                this.dismiss_details(cx);
                this.cursor = None;
                this.notice = Some("已移入回收站".into());
                this.arm_undo(id, title, cx);
                this.apply_local_task_deleted(&[id], cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 多选：切换单行（x / Ctrl+点击）。
    pub(super) fn toggle_selected(&mut self, id: i64, cx: &mut Context<Self>) {
        if !self.selected_ids.remove(&id) {
            self.selected_ids.insert(id);
        }
        // Shift 区间选择的锚点：最近一次非 Shift 勾选/点击的行。
        self.selection_anchor = Some(id);
        self.cursor = Some(id);
        cx.notify();
    }
    /// 多选切换（独立视图多选框调用；与列表 x/Ctrl+点击同语义）。
    pub fn toggle_selected_public(&mut self, id: i64, cx: &mut Context<Self>) {
        self.toggle_selected(id, cx);
        self.sync_views(cx);
    }
    /// 多选区间（独立视图勾选框 Shift+点击调用；与列表行 Shift+点击同语义）。
    pub fn select_range_public(&mut self, id: i64, cx: &mut Context<Self>) {
        self.select_range(id, cx);
        self.sync_views(cx);
    }
    /// 清空多选（独立视图行内 Esc 调用；Tauri 行级 Escape 同口径）。
    pub fn clear_selection_public(&mut self, cx: &mut Context<Self>) {
        if !self.selected_ids.is_empty() {
            self.selected_ids.clear();
            self.sync_views(cx);
            cx.notify();
        }
    }
    /// 批量完成：一次 runtime 内循环写库，完成后只 reload 一次。
    pub(super) fn complete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let selected: Vec<i64> = self.selected_ids.drain().collect();
        if selected.is_empty() {
            return;
        }
        // 已完成条目跳过（Tauri `if (t.done) continue`）：幂等，不重复推进重复任务。
        let targets: Vec<i64> = {
            let snapshot = self.snapshot.as_ref();
            selected
                .iter()
                .copied()
                .filter(|id| {
                    snapshot
                        .and_then(|snapshot| {
                            snapshot
                                .task_by_id
                                .get(id)
                                .and_then(|index| snapshot.tasks.get(*index))
                        })
                        .is_some_and(|task| task.done == 0)
                })
                .collect()
        };
        if targets.is_empty() {
            self.notice = Some("所选任务均已完成".into());
            cx.notify();
            return;
        }
        let total = targets.len();
        // 撤销 = 逐条移回待办；重复任务派生的下一期 id 随结果收集，撤销时一并软删。
        let undo_patches: Vec<(i64, TodoTaskUpdateInput)> = targets
            .iter()
            .map(|id| {
                let mut previous = service::empty_task_update();
                previous.status = Some("pending".into());
                previous.done = Some(0);
                previous.done_at = Some(None);
                (*id, previous)
            })
            .collect();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let mut completed = Vec::new();
                    let mut failed = 0usize;
                    for id in targets {
                        match service::complete_task(&pool, id).await {
                            Ok(result) => completed.push(result),
                            Err(_) => failed += 1,
                        }
                    }
                    (completed, failed)
                })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok((completed, failed)) => {
                        let completed_ids: Vec<i64> =
                            completed.iter().map(|item| item.task.id).collect();
                        let next_instances: Vec<i64> = completed
                            .iter()
                            .filter_map(|item| item.next_instance.as_ref().map(|next| next.task.id))
                            .collect();
                        let patches: Vec<(i64, TodoTaskUpdateInput)> = undo_patches
                            .into_iter()
                            .filter(|(id, _)| completed_ids.contains(id))
                            .collect();
                        if !patches.is_empty() {
                            this.arm_undo_entry(
                                UndoKind::BatchRestoreFields {
                                    patches,
                                    label: "批量完成".into(),
                                    next_instances: next_instances.clone(),
                                },
                                cx,
                            );
                        }
                        if failed > 0 {
                            this.notice =
                                Some(format!("批量完成：{total} 条中 {failed} 条失败").into());
                        } else {
                            this.notice = Some(format!("已批量完成 {}", completed.len()).into());
                        }
                        // 重复任务推进提示（Tauri `clones.length > 0` 同口径）。
                        if !next_instances.is_empty() {
                            this.push_toast(
                                format!("已为 {} 条重复任务生成下一期", next_instances.len()),
                                crate::ui::toast::ToastKind::Success,
                                cx,
                            );
                        }
                        // 完成行 + 派生下一期均走本地补丁，不再整快照 reload。
                        this.apply_local_completed_tasks(&completed, cx);
                    }
                    Err(error) => this.notice = Some(format!("批量完成失败：{error}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn request_batch_delete(&mut self, cx: &mut Context<Self>) {
        let count = self.selected_ids.len();
        if count == 0 {
            return;
        }
        self.confirm = Some(Confirm {
            title: "删除所选任务",
            message: format!("{count} 个任务会移入回收站，可在回收站恢复。确定删除？"),
            label: "删除",
            kind: ConfirmKind::DeleteSelected,
            hold_seconds: 0,
            danger: true,
        });
        cx.notify();
    }
    pub(super) fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.drain().collect();
        let undo_ids = ids.clone();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for id in ids {
                        service::delete_task(&pool, id).await?;
                    }
                    Ok::<(), String>(())
                })
                .await;
            this.update(cx, |this, cx| {
                match result.unwrap_or_else(|error| Err(error.to_string())) {
                    Ok(()) => {
                        let ids_for_delete = undo_ids.clone();
                        this.arm_undo_entry(UndoKind::BatchRestoreDeleted { ids: undo_ids }, cx);
                        this.notice = Some("已批量移入回收站".into());
                        this.apply_local_task_deleted(&ids_for_delete, cx);
                    }
                    Err(error) => this.notice = Some(format!("批量删除失败：{error}").into()),
                }
                this.dismiss_details(cx);
                this.cursor = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 展示新的撤销条：清掉旧退场残影并作废旧清理定时器。
    pub(super) fn show_undo(&mut self, entry: UndoEntry) {
        self.undo_exit = None;
        self.undo_exit_seq = self.undo_exit_seq.wrapping_add(1);
        self.undo_delete = Some(entry);
    }
    /// 收起撤销条：进入 120ms 右滑淡出退场窗；减少动效直接清空，不留残影。
    pub(super) fn retire_undo(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.undo_delete.take() else {
            return;
        };
        self.undo_exit_seq = self.undo_exit_seq.wrapping_add(1);
        if crate::theme::reduced_motion() {
            self.undo_exit = None;
            cx.notify();
            return;
        }
        let seq = self.undo_exit_seq;
        self.undo_exit = Some(UndoExit {
            entry,
            at: std::time::Instant::now(),
            seq,
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(motion::OVERLAY_EXIT_MS))
                .await;
            this.update(cx, |this, cx| {
                if this.undo_exit.as_ref().is_some_and(|exit| exit.seq == seq) {
                    this.undo_exit = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    /// 挂 5 秒撤销条；token 防止旧计时器清掉新一条（历史仍留在撤销栈）。
    pub(super) fn arm_undo(&mut self, id: i64, title: String, cx: &mut Context<Self>) {
        self.undo_seq += 1;
        let token = self.undo_seq;
        let entry = UndoEntry {
            kind: UndoKind::RestoreTask { id, title },
            token,
        };
        self.push_undo_stack(entry.clone());
        self.show_undo(entry);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if this
                    .undo_delete
                    .as_ref()
                    .is_some_and(|undo| undo.token == token)
                {
                    this.retire_undo(cx);
                }
            })
            .ok();
        })
        .detach();
    }
    /// 回收站彻底删除：先乐观隐藏行并挂 5 秒撤销条，到期才真正物理删除
    /// （对齐 Tauri `useUndoableDeleteAction`）。多笔彻底删除各持自己的 5 秒
    /// 计时；撤销栈里的对应项被撤销后，计时器找不到 token 即跳过提交。
    pub(super) fn arm_purge_undo(
        &mut self,
        ids: Vec<i64>,
        all: bool,
        label: String,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() && !all {
            return;
        }
        self.trash.retain(|task| !ids.contains(&task.id));
        self.trash_gen = self.trash_gen.wrapping_add(1);
        *self.trash_cache.borrow_mut() = None;
        self.trash_selected.clear();
        self.undo_seq += 1;
        let token = self.undo_seq;
        let entry = UndoEntry {
            kind: UndoKind::Purge {
                ids: ids.clone(),
                all,
                label,
            },
            token,
        };
        self.push_undo_stack(entry.clone());
        self.show_undo(entry);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                let found = this.undo_stack.position(|item| item.token == token);
                if let Some(index) = found
                    && let Some(entry) = this.undo_stack.remove(index)
                    && let UndoKind::Purge { ids, all, .. } = entry.kind
                {
                    this.commit_purge(ids, all, cx);
                }
                if this
                    .undo_delete
                    .as_ref()
                    .is_some_and(|entry| entry.token == token)
                {
                    this.retire_undo(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    /// 真正落库的彻底删除：批量逐条 `purge_task`，清空走 `purge_all_tasks`。
    pub(super) fn commit_purge(&mut self, ids: Vec<i64>, all: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        if ids.is_empty() && !all {
            return;
        }
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = if all {
                handle
                    .spawn(async move { service::purge_all_tasks(&pool).await })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
                    .map(|count| format!("已清空回收站（{count} 条）"))
            } else {
                let total = ids.len();
                let mut failed = 0usize;
                for id in ids {
                    let result = handle
                        .spawn({
                            let pool = pool.clone();
                            async move { service::purge_task(&pool, id).await }
                        })
                        .await;
                    if !matches!(result, Ok(Ok(()))) {
                        failed += 1;
                    }
                }
                if failed == 0 {
                    Ok(format!("已彻底删除 {total} 项"))
                } else {
                    Err(format!("有 {failed} 条删除失败"))
                }
            };
            this.update(cx, |this, cx| {
                match result {
                    Ok(message) => this.notice = Some(message.into()),
                    Err(message) => this.notice = Some(message.into()),
                }
                this.refresh_trash(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 撤销删除：恢复软删任务并清掉撤销条。
    /// 归档 / 恢复项目（`is_archived=1` 后不进默认任务列表，侧栏折叠区可见）。
    pub(super) fn archive_project(&mut self, id: i64, archived: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    service::update_project(
                        &pool,
                        id,
                        None,
                        None,
                        Some(if archived { 1 } else { 0 }),
                    )
                    .await
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(project) => {
                        this.notice = Some(
                            if archived {
                                "项目已归档"
                            } else {
                                "项目已恢复"
                            }
                            .into(),
                        );
                        // 归档正在查看的项目：切到下一个项目，没有则回「全部」。
                        if archived && this.selection == Selection::Project(id) {
                            let next = this.snapshot.as_ref().and_then(|snapshot| {
                                snapshot
                                    .projects
                                    .iter()
                                    .find(|project| project.id != id)
                                    .map(|project| project.id)
                            });
                            this.selection = next
                                .map(Selection::Project)
                                .unwrap_or(Selection::QuickView(QuickView::All));
                            this.remember_selection();
                            this.dismiss_details(cx);
                        }
                        this.apply_local_project_updated(project, cx);
                    }
                    Err(error) => this.notice = Some(format!("归档项目失败：{error}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 打开项目编辑弹层：写回名称输入框并聚焦（Tauri 项目编辑对话框同字段）。
    pub(super) fn open_project_edit(
        &mut self,
        project: &TodoProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_project = Some(EditProjectState {
            id: project.id,
            hex_color: project.hex_color.clone(),
            parent_uuid: project.parent_uuid.clone(),
            review_days: project.review_interval_days.unwrap_or(0),
            error: None,
            busy: false,
        });
        self.edit_project_leaving = false;
        self.edit_project_presence.open();
        self.edit_project_title.update(cx, |input, cx| {
            input.set_value(project.title.clone(), window, cx)
        });
        let handle = self.edit_project_title.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }
    /// 保存项目编辑：名称/颜色/上级一次写回，回顾节奏走 review API。
    pub(super) fn save_project_edit(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.edit_project.clone() else {
            return;
        };
        if state.busy || self.edit_project_leaving {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let title = logic::clamp_chars(
            self.edit_project_title.read(cx).value().trim(),
            logic::PROJECT_TITLE_MAX_CHARS,
        );
        if title.is_empty() {
            if let Some(edit) = self.edit_project.as_mut() {
                edit.error = Some("项目名称不能为空".into());
            }
            cx.notify();
            return;
        }
        if let Some(edit) = self.edit_project.as_mut() {
            edit.busy = true;
            edit.error = None;
        }
        cx.notify();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let project_id = state.id;
            let parent = state.parent_uuid.clone();
            let days = state.review_days;
            let hex_color = state.hex_color;
            let result = handle
                .spawn(async move {
                    service::edit_project(&pool, project_id, title, hex_color, parent, days).await
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| match result {
                Ok(project) => {
                    this.close_project_edit(cx);
                    this.notice = Some("项目已更新".into());
                    this.apply_local_project_updated(project, cx);
                }
                Err(error) => {
                    if let Some(edit) = this.edit_project.as_mut() {
                        edit.busy = false;
                        edit.error = Some(error);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    /// 删除项目前先查未完成任务数：有未完成任务时只提示、不进确认。
    ///
    /// 与 React 版「项目删除保护」同口径——确认区只告知无法删除，不给确认钮。
    pub(super) fn request_delete_project(
        &mut self,
        id: i64,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let count = handle
                .spawn(async move { service::project_undone_count(&pool, id).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match count {
                    Ok(0) => {
                        this.confirm = Some(Confirm {
                            title: "删除项目",
                            message: "项目会移入回收站，其下任务一并软删（保留 30 天）。".into(),
                            label: "删除",
                            kind: ConfirmKind::DeleteProject(id),
                            hold_seconds: 0,
                            danger: true,
                        });
                    }
                    Ok(count) => {
                        this.notice =
                            Some(format!("项目下还有 {count} 个未完成任务，无法删除").into());
                    }
                    Err(error) => {
                        this.notice = Some(format!("检查项目失败：{error}").into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 确认删除项目。
    /// A9：项目删除走 5 秒撤销窗——先本地移除 + Toast「撤销」，超时才落库。
    pub(super) fn delete_project_confirmed(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 上一个待删项目立即落库（单槽只保留最新撤销窗）。
        if let Some((previous, _, _)) = self.pending_project_delete.take() {
            let handle = self.service.handle();
            let previous_pool = pool.clone();
            cx.spawn(async move |this, cx| {
                let _ = handle
                    .spawn(
                        async move { service::delete_project(&previous_pool, previous.id).await },
                    )
                    .await;
                this.update(cx, |this, cx| {
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        let Some(index) = snapshot.project_index(id) else {
            return;
        };
        let project = snapshot.projects.remove(index);
        snapshot.archived_projects.retain(|item| item.id != id);
        let name = project.title.clone();
        if self.selection == Selection::Project(id) {
            self.selection = Selection::QuickView(QuickView::All);
            self.remember_selection();
        }
        self.delete_entity_seq = self.delete_entity_seq.wrapping_add(1);
        let seq = self.delete_entity_seq;
        self.pending_project_delete = Some((project, index, seq));
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.sync_views(cx);

        let weak = cx.entity().downgrade();
        let entry = crate::ui::toast::ToastEntry::new(
            0,
            format!("已删除项目「{name}」"),
            crate::ui::toast::ToastKind::Info,
        )
        .action(crate::ui::toast::ToastActionItem::new(
            "撤销",
            move |_window, cx| {
                weak.update(cx, |this, cx| this.undo_project_delete(seq, cx))
                    .ok();
            },
        ));
        self.push_toast_entry(entry, cx);

        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if !this
                    .pending_project_delete
                    .as_ref()
                    .is_some_and(|(_, _, pending)| *pending == seq)
                {
                    return;
                }
                this.pending_project_delete = None;
                let handle = handle.clone();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move { service::delete_project(&pool, id).await })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        if let Err(error) = result {
                            this.notice = Some(format!("删除项目失败：{error}").into());
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    /// A9：撤销项目删除（把本地移除的原记录按原索引放回，不触库）。
    pub(super) fn undo_project_delete(&mut self, seq: u64, cx: &mut Context<Self>) {
        if !self
            .pending_project_delete
            .as_ref()
            .is_some_and(|(_, _, pending)| *pending == seq)
        {
            return;
        }
        let Some((project, index, _)) = self.pending_project_delete.take() else {
            return;
        };
        if let Some(snapshot) = self.snapshot.as_mut() {
            let at = index.min(snapshot.projects.len());
            snapshot.projects.insert(at, project);
        }
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.sync_views(cx);
        self.notice = Some("已恢复项目".into());
        cx.notify();
    }
    /// A9：标签删除走 5 秒撤销窗——弹层先摘行，宿主本地隐藏 + Toast「撤销」，超时才落库。
    pub(super) fn request_label_delete(
        &mut self,
        label: orbit_core::models::business::TodoLabel,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 上一个待删标签立即落库（单槽只保留最新撤销窗）。
        if let Some((previous, _, _)) = self.pending_label_delete.take() {
            let handle = self.service.handle();
            let previous_pool = pool.clone();
            cx.spawn(async move |this, cx| {
                let _ = handle
                    .spawn(async move { service::delete_label(&previous_pool, previous.id).await })
                    .await;
                this.update(cx, |this, cx| {
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let label_id = label.id;
        if let Some(snapshot) = self.snapshot.as_mut() {
            snapshot.remove_label_local(label_id);
        }
        self.delete_entity_seq = self.delete_entity_seq.wrapping_add(1);
        let seq = self.delete_entity_seq;
        let title = label.title.clone();
        self.pending_label_delete = Some((label, index, seq));
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.sync_views(cx);

        let weak = cx.entity().downgrade();
        let entry = crate::ui::toast::ToastEntry::new(
            0,
            format!("已删除标签「{title}」"),
            crate::ui::toast::ToastKind::Info,
        )
        .action(crate::ui::toast::ToastActionItem::new(
            "撤销",
            move |_window, cx| {
                weak.update(cx, |this, cx| this.undo_label_delete(seq, cx))
                    .ok();
            },
        ));
        self.push_toast_entry(entry, cx);

        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if !this
                    .pending_label_delete
                    .as_ref()
                    .is_some_and(|(_, _, pending)| *pending == seq)
                {
                    return;
                }
                this.pending_label_delete = None;
                let handle = handle.clone();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move { service::delete_label(&pool, label_id).await })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        if let Err(error) = result {
                            this.notice = Some(format!("删除标签失败：{error}").into());
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    /// A9：撤销标签删除（放回快照与弹层列表，不触库）。
    pub(super) fn undo_label_delete(&mut self, seq: u64, cx: &mut Context<Self>) {
        if !self
            .pending_label_delete
            .as_ref()
            .is_some_and(|(_, _, pending)| *pending == seq)
        {
            return;
        }
        let Some((label, index, _)) = self.pending_label_delete.take() else {
            return;
        };
        if let Some(snapshot) = self.snapshot.as_mut() {
            let at = index.min(snapshot.labels.len());
            snapshot.labels.insert(at, label.clone());
        }
        if let Some(manager) = self.label_manager_view.clone() {
            manager.update(cx, |manager, cx| manager.restore_label(label, index, cx));
        }
        // 关联投影由 core 在 reload 时重建（DB 尚未删除）。
        self.reload(cx);
        self.notice = Some("已恢复标签".into());
        cx.notify();
    }
    pub(super) fn undo_last_delete(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.undo_stack.pop() else {
            return;
        };
        if self
            .undo_delete
            .as_ref()
            .is_some_and(|undo| undo.token == entry.token)
        {
            self.retire_undo(cx);
        }
        match entry.kind {
            UndoKind::RestoreTask { id, title } => {
                self.notice = Some(format!("已恢复「{title}」").into());
                self.restore_trash(id, cx);
            }
            UndoKind::Purge { label, .. } => {
                self.notice = Some(format!("已取消彻底删除 {label}").into());
                self.refresh_trash(cx);
            }
            UndoKind::BatchRestoreFields {
                patches,
                label,
                next_instances,
            } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            for (id, patch) in patches {
                                business_api::update_todo_task(&pool, id, &patch)
                                    .await
                                    .map_err(|error| error.to_string())?;
                            }
                            // 批量完成重复任务时派生的下一期一并软删（Tauri clones 同口径）。
                            for id in next_instances {
                                service::delete_task(&pool, id).await?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => this.notice = Some(format!("已撤销{label}").into()),
                            Err(error) => this.notice = Some(format!("撤销失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
            UndoKind::BatchRestoreDeleted { ids } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            for id in ids {
                                service::restore_task(&pool, id).await?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => this.notice = Some("已恢复批量删除的任务".into()),
                            Err(error) => this.notice = Some(format!("恢复失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
            UndoKind::BatchLabels {
                label_id,
                label,
                restores,
            } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            for (task_id, was_linked) in restores {
                                service::toggle_task_label(&pool, task_id, label_id, !was_linked)
                                    .await?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => this.notice = Some(format!("已撤销标签「{label}」").into()),
                            Err(error) => this.notice = Some(format!("撤销失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
            UndoKind::ToggleDone {
                id,
                prev_done,
                prev_done_at,
                next_instance,
            } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            let input = TodoTaskUpdateInput {
                                done: Some(prev_done),
                                done_at: Some(prev_done_at),
                                status: Some(
                                    if prev_done == 1 { "done" } else { "pending" }.into(),
                                ),
                                ..service::empty_task_update()
                            };
                            business_api::update_todo_task(&pool, id, &input)
                                .await
                                .map_err(|error| error.to_string())?;
                            if let Some(next) = next_instance {
                                service::delete_task(&pool, next).await?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => {
                                this.notice = Some(
                                    if prev_done == 1 {
                                        "已撤销取消完成"
                                    } else {
                                        "已撤销完成"
                                    }
                                    .into(),
                                );
                            }
                            Err(error) => this.notice = Some(format!("撤销失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
        }
        cx.notify();
    }
    /// 挂 5 秒撤销条（批量动作等新撤销类型的统一入口）。
    pub(super) fn arm_undo_entry(&mut self, kind: UndoKind, cx: &mut Context<Self>) {
        self.undo_seq += 1;
        let token = self.undo_seq;
        // 字段级撤销超过 5s 再执行会覆盖后续编辑（完成态还会连带软删新实例），
        // 因此这两类只保留 5s 窗口；软删恢复类留在栈里。
        let expires = matches!(
            kind,
            UndoKind::ToggleDone { .. }
                | UndoKind::BatchRestoreFields { .. }
                | UndoKind::BatchLabels { .. }
        );
        let entry = UndoEntry { kind, token };
        self.push_undo_stack(entry.clone());
        self.show_undo(entry);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if expires {
                    this.undo_stack.retain(|item| item.token != token);
                }
                if this
                    .undo_delete
                    .as_ref()
                    .is_some_and(|undo| undo.token == token)
                {
                    this.retire_undo(cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    pub(super) fn create_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_project_inflight {
            return;
        }
        let title = self.new_project.read(cx).value().to_string();
        let title = title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        self.new_project_inflight = true;
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::create_project(&pool, title).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(project) => {
                    this.update_in(cx, |this, window, cx| {
                        this.new_project_inflight = false;
                        this.new_project
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        this.show_new_project = false;
                        this.notice = Some("已创建项目".into());
                        this.apply_local_project_created(project, cx);
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.new_project_inflight = false;
                        this.notice = Some(format!("创建项目失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
        let _ = window;
    }
    /// 回收站 Shift 区间锚点 → 多选集合（同刻只允许一段区间）。
    pub(super) fn toggle_trash_selected(&mut self, id: i64, shift: bool, cx: &mut Context<Self>) {
        if shift
            && let Some(anchor) = self.trash_anchor
            && let Some(from) = self.trash.iter().position(|task| task.id == anchor)
            && let Some(to) = self.trash.iter().position(|task| task.id == id)
        {
            let (start, end) = if from <= to { (from, to) } else { (to, from) };
            for task in &self.trash[start..=end] {
                self.trash_selected.insert(task.id);
            }
            cx.notify();
            return;
        }
        if !self.trash_selected.remove(&id) {
            self.trash_selected.insert(id);
        }
        self.trash_anchor = Some(id);
        cx.notify();
    }
    /// 已过保留期的回收站条目 id（保留期 0 = 永久保留，恒空）。
    pub(super) fn expired_trash_ids(&self) -> Vec<i64> {
        if self.trash_retention <= 0 {
            return Vec::new();
        }
        let cutoff = self.now_ms() - self.trash_retention * DAY_MS;
        self.trash
            .iter()
            .filter(|task| task.deleted_at.is_some_and(|at| at < cutoff))
            .map(|task| task.id)
            .collect()
    }
    pub(super) fn restore_many(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        if ids.is_empty() {
            return;
        }
        self.trash_selected.clear();
        cx.spawn(async move |this, cx| {
            let mut failed = 0usize;
            for id in ids {
                let result = handle
                    .spawn({
                        let pool = pool.clone();
                        async move { service::restore_task(&pool, id).await }
                    })
                    .await;
                if !matches!(result, Ok(Ok(()))) {
                    failed += 1;
                }
            }
            this.update(cx, |this, cx| {
                this.notice = if failed == 0 {
                    Some("已恢复选中任务".into())
                } else {
                    Some(format!("有 {failed} 条恢复失败").into())
                };
                this.refresh_trash(cx);
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 彻底删除选中项：延迟 5 秒提交，撤销条可取消（Tauri 批量删除同口径）。
    pub(super) fn purge_many(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        let label = format!("{} 项", ids.len());
        self.arm_purge_undo(ids, false, label, cx);
    }
    pub(super) fn restore_trash(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::restore_task(&pool, id).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some("已恢复任务".into());
                        this.refresh_trash(cx);
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("恢复失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }
    /// 彻底删除单条：同样延迟 5 秒，撤销条可取消。
    pub(super) fn purge_task(&mut self, id: i64, cx: &mut Context<Self>) {
        let title = self
            .trash
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.title.clone())
            .unwrap_or_else(|| format!("#{id}"));
        self.arm_purge_undo(vec![id], false, format!("「{title}」"), cx);
    }
    /// 清理全部回收站：ids 同时用于乐观隐藏，提交时走单条 SQL `purge_all_tasks`。
    pub(super) fn purge_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self.trash.iter().map(|task| task.id).collect();
        if ids.is_empty() {
            self.notice = Some("回收站已是空的".into());
            cx.notify();
            return;
        }
        let label = format!("全部 {} 项", ids.len());
        self.arm_purge_undo(ids, true, label, cx);
    }
    /// 清理过期项：走 core `maybe_purge_expired`（与 60s 守护 tick、Tauri
    /// `trash_purge_expired` 同一入口）——含 24h 节流与「删除尚未上云」墓碑守卫，
    /// guarded 条数如实提示，不能由壳层用本地 id 预筛绕过去。
    pub(super) fn purge_expired(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::trash_api::maybe_purge_expired(&pool)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(stats) if stats.purged == 0 => {
                        let hint = if stats.guarded > 0 {
                            format!("（{} 条因删除尚未同步到云端而保留）", stats.guarded)
                        } else {
                            "，保留期内的任务不会被提前清除".to_string()
                        };
                        this.notice = Some(format!("没有可清理的过期任务{hint}").into());
                    }
                    Ok(stats) => {
                        let hint = if stats.guarded > 0 {
                            format!("；{} 条因删除尚未同步到云端而保留", stats.guarded)
                        } else {
                            String::new()
                        };
                        this.notice =
                            Some(format!("已清理 {} 条过期任务{hint}", stats.purged).into());
                    }
                    Err(error) => {
                        this.notice = Some(format!("清理过期任务失败：{error}").into());
                    }
                }
                this.refresh_trash(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn set_my_day(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let today = service::local_today_zero();
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            my_day_date: Some(Some(today)),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(id, &optimistic, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_my_day(&pool, id, today).await })
                .await;
            this.update(cx, |this, cx| {
                let success = matches!(result, Ok(Ok(())));
                match result {
                    Ok(Ok(())) => {
                        this.notice = Some("已加入我的一天".into());
                    }
                    Ok(Err(error)) => {
                        // 回滚乐观 patch。
                        this.notice = Some(format!("加入失败：{error}").into());
                    }
                    Err(error) => {
                        this.notice = Some(format!("加入失败：{error}").into());
                    }
                }
                // 成功走乐观快照；失败 reload 回滚（P1 审计）。
                if !success {
                    this.reload(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn clear_due(&mut self, id: i64, cx: &mut Context<Self>) {
        // 走通用字段 patch：乐观清空 + 写成功不再整快照 reload。
        self.patch_task(
            id,
            serde_json::json!({ "due_date": null }),
            "已清除截止日期",
            cx,
        );
    }
    /// 保存标题/描述（Enter 或「保存」按钮触发）。
    pub(super) fn save_detail(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected_task else {
            return;
        };
        let title = self.detail_title.read(cx).value().to_string();
        let title = title.trim().to_string();
        if title.is_empty() {
            self.notice = Some("任务标题不能为空".into());
            cx.notify();
            return;
        }
        let description = self.detail_desc.read(cx).value().to_string();
        let description = if description.trim().is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::Value::String(description)
        };
        let patch = serde_json::json!({ "title": title, "description": description });
        self.patch_task(id, patch, "已保存修改", cx);
    }
    /// 通用字段更新：写库后重载首屏快照。
    pub(super) fn patch_task(
        &mut self,
        id: i64,
        patch: serde_json::Value,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let message: SharedString = message.into();
        let Some(pool) = self.db.clone() else {
            return;
        };
        // P4：JSON patch 先同步落到快照（解析失败就不做乐观更新，等写库报错）。
        if let Ok(input) = serde_json::from_value::<orbit_core::models::business::TodoTaskUpdateInput>(
            patch.clone(),
        ) {
            self.apply_task_update_optimistic(id, &input, cx);
        }
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::update_task_patch(&pool, id, patch).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(message);
                        // P1 审计：纯字段写以乐观快照为准，不再成功后全量 reload；
                        // 失败分支仍 reload 回滚。
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("更新失败：{error}").into());
                        // 回滚乐观 patch。
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }
    /// 右键「设置提醒」相对档：直接写一条一次性提醒并刷新（detail 同路径）。
    pub(super) fn set_reminder_at(&mut self, id: i64, remind_at: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::create_reminder(&pool, id, remind_at).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(reminder_id) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some("已设置提醒".into());
                        this.apply_local_reminder_added(id, reminder_id, remind_at, cx);
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("设置提醒失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }
    pub(super) fn apply_picked_date(&mut self, value: Option<i64>, cx: &mut Context<Self>) {
        let Some(target) = self.picker_target.take() else {
            return;
        };
        match target {
            PickerTarget::TaskDue(id) => {
                if value.is_some() {
                    self.patch_task(
                        id,
                        serde_json::json!({ "due_date": value }),
                        "已更新截止日期",
                        cx,
                    );
                } else {
                    self.clear_due(id, cx);
                }
            }
            PickerTarget::QuickAddDue => {
                self.qa_due = value;
            }
            PickerTarget::QuickAddReminder => {
                self.qa_reminder = value;
            }
            PickerTarget::CreateReminder => {
                if let Some(view) = self.create_view.clone() {
                    view.update(cx, |view, cx| view.set_reminder_public(value, cx));
                }
            }
            PickerTarget::TaskReminder(id) => {
                let Some(remind_at) = value else {
                    return;
                };
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move { service::create_reminder(&pool, id, remind_at).await })
                        .await;
                    match result.unwrap_or_else(|error| Err(error.to_string())) {
                        Ok(reminder_id) => {
                            this.update(cx, |this, cx| {
                                this.notice = Some("已设置提醒".into());
                                this.apply_local_reminder_added(id, reminder_id, remind_at, cx);
                            })
                            .ok();
                        }
                        Err(error) => {
                            this.update(cx, |this, cx| {
                                this.notice = Some(format!("设置提醒失败：{error}").into());
                                cx.notify();
                            })
                            .ok();
                        }
                    }
                })
                .detach();
            }
        }
    }
    /// 右键「复制任务」：core 克隆字段与子任务，完成态重置。
    pub(super) fn duplicate_task(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::duplicate_task(&pool, id).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok((task, has_open_subtasks)) => {
                    let copy_title = task.title.clone();
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("已复制为「{copy_title}」").into());
                        this.apply_local_task_duplicated(task, has_open_subtasks, cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("复制失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }
    pub(super) fn toggle_task_label(
        &mut self,
        task_id: i64,
        label_id: i64,
        linked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result =
                handle
                    .spawn(async move {
                        service::toggle_task_label(&pool, task_id, label_id, linked).await
                    })
                    .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(
                            if linked {
                                "已移除标签"
                            } else {
                                "已添加标签"
                            }
                            .into(),
                        );
                        this.apply_local_label_change(task_id, label_id, linked, cx);
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("标签更新失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }
    /// 「我的一天」切换：已在今天则移出，否则加入。
    pub(super) fn toggle_my_day(&mut self, id: i64, in_my_day: bool, cx: &mut Context<Self>) {
        if in_my_day {
            self.patch_task(
                id,
                serde_json::json!({ "my_day_date": null }),
                "已移出我的一天",
                cx,
            );
        } else {
            self.set_my_day(id, cx);
        }
    }
    pub(super) fn save_comment(&mut self, cx: &mut Context<Self>) {
        let Some(task_id) = self.comment_target else {
            return;
        };
        if self.comment_saving || self.comment_leaving {
            return;
        }
        let content = self.comment_input.read(cx).value().trim().to_string();
        if content.is_empty() {
            self.comment_error = Some("请输入评论内容".into());
            cx.notify();
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        self.comment_saving = true;
        self.comment_error = None;
        cx.notify();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::create_comment(&pool, task_id, content).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.comment_saving = false;
                        this.close_comment(cx);
                        this.reload(cx);
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.comment_saving = false;
                        this.comment_error = Some(format!("评论保存失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }
    /// 日历拖拽改期：按当前日期口径改对应字段（按开始/截止），保留原时分
    /// （截止口径：零点/无截止归一到目标日 18:00；开始口径：无值归目标日零点）。
    pub(super) fn drop_task_on_day(
        &mut self,
        task_id: i64,
        target_day: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task(task_id))
        else {
            return;
        };
        let field = self.calendar_date_field;
        let next = match field {
            CalendarDateField::Start => logic::reschedule_start_date(task.start_date, target_day),
            CalendarDateField::Due => logic::reschedule_due(task.due_date, target_day),
        };
        let Some(next) = next else {
            return;
        };
        let message = format!(
            "已改{}至 {}",
            field.full_label(),
            date_utils::format_ymd(next)
        );
        let patch = match field {
            CalendarDateField::Start => serde_json::json!({ "start_date": next }),
            CalendarDateField::Due => serde_json::json!({ "due_date": next }),
        };
        self.patch_task(task_id, patch, message, cx);
    }
    /// 截止日期：相对今天偏移 offset_days 天（0=今天，1=明天）。
    pub(super) fn set_due_offset(&mut self, id: i64, offset_days: i64, cx: &mut Context<Self>) {
        let due = date_utils::start_of_day(Local::now().timestamp_millis()) + offset_days * DAY_MS;
        self.set_due_ms(id, due, cx);
    }
    /// 直接写绝对毫秒截止（右键图标行的「一小时后/今晚/明天 09:00/下周一 09:00」）。
    pub(super) fn set_due_ms(&mut self, id: i64, due: i64, cx: &mut Context<Self>) {
        self.patch_task(
            id,
            serde_json::json!({ "due_date": due }),
            "已更新截止日期",
            cx,
        );
    }
    /// 当前可见任务投影（Rc 缓存；非列表视图按引用迭代，不再每帧深拷贝）。
    /// 单行/小批量写路径的乐观 patch（P4）：先改快照让行立即重绘，写库成功后
    /// 的 reload 仍是真值收敛者（失败走 reload 回滚）。
    pub(super) fn apply_task_updates_optimistic(
        &mut self,
        ids: &[i64],
        input: &orbit_core::models::business::TodoTaskUpdateInput,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        let now = self.now_ms();
        // N2：只有命中当前排序键/搜索维度的字段才需要整表重投影；其余按 id patch。
        let order_dirty =
            logic::optimistic_patch_touches_order(input, &self.keyword, self.prefs.sort_key);
        {
            let Some(snapshot) = self.snapshot.as_mut() else {
                return;
            };
            let mut changed = false;
            let mut updated: Vec<orbit_core::models::business::TodoTaskListItem> = Vec::new();
            for id in ids {
                let Some(index) = snapshot.task_by_id.get(id).copied() else {
                    continue;
                };
                let Some(task) = snapshot.tasks.get(index) else {
                    continue;
                };
                let mut task = task.clone();
                if let Some(title) = &input.title {
                    task.title = title.clone();
                }
                if let Some(description) = &input.description {
                    task.description = description.clone();
                }
                if let Some(project_id) = input.project_id {
                    task.project_id = project_id;
                }
                if let Some(priority) = input.priority {
                    task.priority = priority.clamp(0, 5);
                }
                if let Some(status) = &input.status {
                    task.status = status.clone();
                }
                if let Some(done) = input.done {
                    task.done = done;
                }
                if let Some(done_at) = input.done_at {
                    task.done_at = done_at;
                }
                if let Some(due_date) = input.due_date {
                    task.due_date = due_date;
                }
                if let Some(start_date) = input.start_date {
                    task.start_date = start_date;
                }
                if let Some(repeat_mode) = input.repeat_mode {
                    task.repeat_mode = repeat_mode;
                }
                if let Some(percent_done) = input.percent_done {
                    task.percent_done = percent_done;
                }
                if let Some(position) = input.position {
                    task.position = position;
                }
                if let Some(is_favorite) = input.is_favorite {
                    task.is_favorite = is_favorite;
                }
                if let Some(my_day_date) = input.my_day_date {
                    task.my_day_date = my_day_date;
                }
                if let Some(duration_minutes) = input.duration_minutes {
                    task.duration_minutes = duration_minutes;
                }
                task.updated_at = now;
                updated.push(task);
                changed = true;
            }
            if !changed {
                return;
            }
            // 逐行差量替换：计数/截止索引/逾期边界 O(log N) 收敛，不再整表重扫。
            for task in updated {
                snapshot.replace_task_local(task, now);
            }
            self.next_overdue_ms.set(snapshot.next_overdue_ms);
        }
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.absorb_local_changes(self.snapshot_rev, cx);
        if !order_dirty {
            self.patch_rows_content(ids, cx);
        }
        {
            let now = std::time::Instant::now();
            let mut pending = self.self_events.borrow_mut();
            // bounded: 5s 时间窗 + 乐观写过的任务 id；reload 时整体清空。
            pending.retain(|_, at| {
                now.saturating_duration_since(*at) < std::time::Duration::from_secs(5)
            });
            for id in ids {
                pending.insert(*id, now);
            }
        }
        self.sync_views(cx);
        cx.notify();
    }
    /// 详情字段写成功后的主壳收敛：乐观 patch 快照并登记自写事件，
    /// 事件泵随即吞掉同批 `todo_tasks` Update，不再为一次字段写拉 50k 快照。
    pub fn apply_detail_write(
        &mut self,
        id: i64,
        input: &orbit_core::models::business::TodoTaskUpdateInput,
        cx: &mut Context<Self>,
    ) {
        self.apply_task_update_optimistic(id, input, cx);
    }
    pub(super) fn apply_task_update_optimistic(
        &mut self,
        id: i64,
        input: &orbit_core::models::business::TodoTaskUpdateInput,
        cx: &mut Context<Self>,
    ) {
        self.apply_task_updates_optimistic(&[id], input, cx);
    }
    /// 列表行拖拽落位：按目标行上下半区取中点 position 写库（手动排序档）。
    ///
    /// position 语义与 React `position.ts` 一致（prev 缺省 0 / next 缺省 100000），
    /// 拖拽期间不重排本地快照，写库后由 db-change → reload 收敛。
    /// 拖到空白区：落到当前可见序列的末尾（manual 档 only）。
    pub(super) fn drop_task_to_end(&mut self, dragged_id: i64, cx: &mut Context<Self>) {
        if self.prefs.sort_key != SortKey::Manual {
            return;
        }
        let indices = self.visible_indices_shared();
        let tasks = self.snapshot_tasks();
        let Some(last) = indices
            .iter()
            .rev()
            .filter_map(|index| tasks.get(*index))
            .find(|task| task.id != dragged_id)
            .map(|task| task.id)
        else {
            return;
        };
        self.drop_task_row(dragged_id, last, false, cx);
    }
    pub(super) fn drop_task_row(
        &mut self,
        dragged_id: i64,
        target_id: i64,
        above: bool,
        cx: &mut Context<Self>,
    ) {
        if dragged_id == target_id || self.prefs.sort_key != SortKey::Manual {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        let indices = self.visible_indices_shared();
        let tasks = self.snapshot_tasks();
        let Some(dragged_position) = indices
            .iter()
            .filter_map(|index| tasks.get(*index))
            .find(|task| task.id == dragged_id)
            .map(|task| task.position)
        else {
            return;
        };
        // 目标行从「已移除被拖行者」的序列里定位；prev/next 取该序列的邻居。
        let order: Vec<(i64, f64)> = indices
            .iter()
            .filter_map(|index| tasks.get(*index))
            .filter(|task| task.id != dragged_id)
            .map(|task| (task.id, task.position))
            .collect();
        let Some(target_index) = order.iter().position(|(id, _)| *id == target_id) else {
            return;
        };
        let insert = if above {
            target_index
        } else {
            target_index + 1
        };
        let prev = insert.checked_sub(1).map(|index| order[index].1);
        let next = order.get(insert).map(|(_, position)| *position);
        let position = logic::midpoint(prev, next);
        if (position - dragged_position).abs() < f64::EPSILON {
            return;
        }
        // R4 FLIP：记录落位前的行 Y，本地落位后按新旧位移做归位动画。
        self.pending_flip = Some(self.task_row_positions());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(
                    async move { service::update_task_position(&pool, dragged_id, position).await },
                )
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(task) => {
                        // 写后本地收敛：tasks 行（position/updated_at）替换后走统一
                        // 本地收口 + FLIP，不整快照 reload（20k/100k 拖拽落位零全量重拉）。
                        let item = service::task_list_item(&task);
                        let now = this.now_ms();
                        if let Some(snapshot) = this.snapshot.as_mut() {
                            snapshot.replace_task_local(item, now);
                        }
                        this.after_local_snapshot_change(cx);
                        this.prepare_flip();
                    }
                    Err(error) => {
                        this.notice = Some(format!("排序失败：{error}").into());
                        this.pending_flip = None;
                        this.rollback_after_write_error(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 「未分组」虚拟项拖拽落位：只记录前驱项目 id（None = 最前），
    /// 不参与项目 DFS 重编号；重启后按同一前驱恢复位置。
    pub(super) fn drop_ungrouped(&mut self, over_id: i64, above: bool, cx: &mut Context<Self>) {
        let rows = self.sidebar_project_rows();
        let visible_ids: Vec<i64> = rows.iter().map(|(project, ..)| project.id).collect();
        let Some(after) = crate::logic::ungrouped_predecessor(&visible_ids, over_id, above) else {
            return;
        };
        self.prefs.ungrouped_after = after;
        self.prefs.save();
        cx.notify();
    }

    /// 项目拖拽落库：全量 DFS 重编号 +（意图为嵌套/提升时）写父 uuid。
    ///
    /// 失败也要 reload：乐观视觉只存在于拖拽预览，真值收敛以服务端排序为准。
    pub(super) fn drop_project(
        &mut self,
        active_id: i64,
        over_id: i64,
        delta_x: f32,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let projects = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.clone())
            .unwrap_or_default();
        let Some(plan) =
            crate::project_tree::plan_project_drop(&projects, active_id, over_id, delta_x)
        else {
            return;
        };
        let parent_changed = plan.kind != crate::project_tree::ProjectDropKind::Reorder;
        let parent_uuid = plan.parent_uuid;
        let order = plan.order;
        // R4 FLIP：项目行落位前记录各行的 Y，reload 落地后按新旧位移滑回。
        self.pending_project_flip = Some(self.project_row_positions());
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for (index, id) in order.iter().enumerate() {
                        let parent = if parent_changed && *id == active_id {
                            Some(parent_uuid.clone())
                        } else {
                            None
                        };
                        service::update_project_layout(
                            &pool,
                            *id,
                            Some((index + 1) as f64),
                            parent,
                        )
                        .await?;
                    }
                    Ok::<(), String>(())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.push_toast(
                        format!("项目排序保存失败：{error}"),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    );
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
