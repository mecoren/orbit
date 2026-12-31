//! 看板视图：列分组、卡片渲染与跨列拖拽。
//!
//! 拆自 `app.rs`（R5）：分组键由 kanban_group 提供，写回走 OrbitApp。

use super::*;

impl OrbitApp {
    /// 看板：五档分组（按项目 / 状态 / 优先级 / 标签 / 截止日期）。
    ///
    /// 分列定义与任务归属键全部取自 `crate::kanban_group` 纯函数——与 React
    /// `shared/kanban-group.ts` 同一口径（空列保留、脏值回落、多标签取最小 id）。
    /// 列内顺序沿用父层已排序序（`visible_tasks` 已按工具栏排序档排过），
    /// 与 React「本视图不再 position 重排」一致，避免截止/优先级档在看板失效。
    /// 看板跨列拖拽：按当前分组维度改写归属字段（与 React `moveAcross` 同口径）。
    ///
    /// - project：写 project_id（未分组列显式清空）；
    /// - status：写 status，done 列同时置 done/done_at；
    /// - priority：写 priority；
    /// - due：写桶代表时刻（18:00，各桶恒落自家桶）；
    /// - label：换主标签（解挂源、挂目标；其余标签不动）。
    ///
    /// A3：卡片级落点（Tauri 看板同口径）。
    ///
    /// 同列：仅 manual 排序档写 position 中值（落在目标卡上/下方）；
    /// 异列：改归属并同时插到目标位置。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn kanban_card_drop(
        &mut self,
        dragged: i64,
        group_by: kanban_group::GroupBy,
        from_column: String,
        target: i64,
        to_column: String,
        target_pos: f64,
        prev_pos: Option<f64>,
        next_pos: Option<f64>,
        above: bool,
        cx: &mut Context<Self>,
    ) {
        if dragged == target || group_by != self.prefs.kanban_group {
            return;
        }
        let position = if above {
            logic::midpoint(prev_pos, Some(target_pos))
        } else {
            logic::midpoint(Some(target_pos), next_pos)
        };
        if from_column != to_column {
            // 异列：改归属后按目标位置插入（非 manual 档也允许改归属）。
            self.kanban_move_task(dragged, to_column, group_by, Some(position), cx);
            return;
        }
        if self.prefs.sort_key != SortKey::Manual {
            self.push_toast(
                "列内顺序由当前排序档决定".to_string(),
                crate::ui::toast::ToastKind::Info,
                cx,
            );
            return;
        }
        // 同列 manual：先乐观改 position，再写库并 reload 收敛。
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            position: Some(position),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(dragged, &optimistic, cx);
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let patch = serde_json::json!({ "position": position });
            let result = handle
                .spawn(async move { service::update_task_patch(&pool, dragged, patch).await })
                .await;
            this.update(cx, |this, cx| {
                if let Err(error) = result.unwrap_or_else(|error| Err(error.to_string())) {
                    this.notice = Some(format!("移动失败：{error}").into());
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn kanban_move_task(
        &mut self,
        task_id: i64,
        to_key: String,
        group_by: kanban_group::GroupBy,
        position: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        use kanban_group::GroupBy;
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        let now = self.now_ms();
        let today_zero = date_utils::start_of_day(now);
        let from_label = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task_primary_label.get(&task_id).copied());
        let to_label = to_key
            .strip_prefix("label:")
            .filter(|suffix| *suffix != "none")
            .and_then(|suffix| suffix.parse::<i64>().ok());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let result = match group_by {
                        GroupBy::Project => {
                            let project_id = to_key
                                .strip_prefix("project:")
                                .filter(|suffix| *suffix != "none")
                                .and_then(|suffix| suffix.parse::<i64>().ok());
                            business_api::update_todo_task(
                                &pool,
                                task_id,
                                &TodoTaskUpdateInput {
                                    project_id: Some(project_id),
                                    position,
                                    ..service::empty_task_update()
                                },
                            )
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                        }
                        GroupBy::Status => {
                            let status = to_key
                                .strip_prefix("status:")
                                .unwrap_or("pending")
                                .to_string();
                            if status == "done" {
                                // 拖入「已完成」列必须走完成引擎（重复任务滚下一期）。
                                orbit_core::api::todo_api::complete_todo_task(&pool, task_id)
                                    .await
                                    .map(|_| ())
                                    .map_err(|error| error.to_string())
                            } else {
                                business_api::update_todo_task(
                                    &pool,
                                    task_id,
                                    &TodoTaskUpdateInput {
                                        status: Some(status),
                                        done: Some(0),
                                        done_at: Some(None),
                                        position,
                                        ..service::empty_task_update()
                                    },
                                )
                                .await
                                .map(|_| ())
                                .map_err(|error| error.to_string())
                            }
                        }
                        GroupBy::Priority => {
                            let priority = to_key
                                .strip_prefix("priority:")
                                .and_then(|suffix| suffix.parse::<i32>().ok())
                                .unwrap_or(0)
                                .clamp(0, 5);
                            business_api::update_todo_task(
                                &pool,
                                task_id,
                                &TodoTaskUpdateInput {
                                    priority: Some(priority),
                                    position,
                                    ..service::empty_task_update()
                                },
                            )
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                        }
                        GroupBy::Due => {
                            let due = match to_key.strip_prefix("due:").unwrap_or("none") {
                                "overdue" => Some(today_zero - DAY_MS + 18 * 3_600_000),
                                "today" => Some(today_zero + 18 * 3_600_000),
                                "week" => Some(today_zero + 3 * DAY_MS + 18 * 3_600_000),
                                "later" => Some(today_zero + 14 * DAY_MS + 18 * 3_600_000),
                                _ => None,
                            };
                            business_api::update_todo_task(
                                &pool,
                                task_id,
                                &TodoTaskUpdateInput {
                                    due_date: Some(due),
                                    ..service::empty_task_update()
                                },
                            )
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                        }
                        GroupBy::Label => {
                            if from_label != to_label {
                                if let Some(from_id) = from_label {
                                    let links = business_api::list_todo_task_labels(
                                        &pool,
                                        &orbit_core::models::business::ListFilter {
                                            page: 1,
                                            page_size: 1000,
                                            ..Default::default()
                                        },
                                    )
                                    .await
                                    .unwrap_or_default();
                                    if let Some(link) = links.iter().find(|link| {
                                        link.task_id == task_id
                                            && link.label_id == from_id
                                            && link.is_deleted == 0
                                    }) {
                                        let _ =
                                            business_api::delete_todo_task_label(&pool, link.id)
                                                .await;
                                    }
                                }
                                if let Some(to_id) = to_label {
                                    business_api::create_todo_task_label(
                                        &pool,
                                        &TodoTaskLabelCreateInput {
                                            task_id,
                                            label_id: to_id,
                                        },
                                    )
                                    .await
                                    .map(|_| ())
                                    .map_err(|error| error.to_string())?;
                                }
                            }
                            Ok(())
                        }
                    };
                    if result.is_ok()
                        && let Some(position) = position
                    {
                        // Due/Label 分支的归属写与落位同一轮完成，只 reload 一次。
                        business_api::update_todo_task(
                            &pool,
                            task_id,
                            &TodoTaskUpdateInput {
                                position: Some(position),
                                ..service::empty_task_update()
                            },
                        )
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())?;
                    }
                    result
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.notice = Some(format!("移动任务失败：{error}").into());
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    /// 看板外壳：今日条 + 独立缓存的板面（`ChromeView::KanbanBoard`）。
    ///
    /// 板面滚轮/滑行帧只通知板面子视图重建，不再连带 `OrbitApp` 根视图、
    /// 工具条、今日条与待办页外壳逐帧重建。
    pub(super) fn kanban_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let app_entity = cx.entity();
        let view = self
            .kanban_board_view
            .get_or_init(|| {
                cx.new(|cx| {
                    chrome::ChromeView::new(chrome::ChromeKind::KanbanBoard, app_entity.clone(), cx)
                })
            })
            .clone();
        widgets::sheet()
            .min_w_0()
            .child(self.today_strip(p, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(view.cached(gpui::StyleRefinement::default().size_full())),
            )
            .into_any_element()
    }
    /// 看板板面：空态或「横向板面 + 各列纵向滚动」，由 `ChromeView::KanbanBoard` 渲染。
    pub(super) fn kanban_board(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let view_id = window.current_view();
        let indices = self.visible_indices_shared();
        // 视图级空态：无任务时不再铺空列（Tauri 看板同口径）。
        if indices.is_empty() {
            return widgets::empty_state(
                &p,
                icons::KANBAN,
                "还没有任务",
                "新建第一条任务后，可按项目、优先级或状态分列查看",
            )
            // Tauri `kanban-view.tsx:385-400`：空态给「新建任务」入口。
            .child(
                widgets::button(&p, "kanban-empty-create", "新建任务", ButtonKind::Primary)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_create(window, cx);
                    })),
            )
            .into_any_element();
        }
        let group_by = self.prefs.kanban_group;
        let today_zero = date_utils::start_of_day(self.now_ms());
        let week_end = today_zero + 7 * DAY_MS;

        let empty_projects: Vec<TodoProject> = Vec::new();
        let projects: &[TodoProject] = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.as_slice())
            .unwrap_or(&empty_projects);
        let empty_task_label = HashMap::new();
        let task_label = self
            .snapshot
            .as_ref()
            .map(|snapshot| &snapshot.task_primary_label)
            .unwrap_or(&empty_task_label);

        // P7：分桶与列定义只在可见下标换代 / 分组档 / 日界变化时重算（持有 Rc
        // 防地址复用）；分桶存快照下标，渲染直接按快照借任务，不 clone 整表。
        {
            let mut cache = self.kanban_cache.borrow_mut();
            let stale = !cache.as_ref().is_some_and(|cached| {
                std::rc::Rc::ptr_eq(&cached.indices, &indices)
                    && cached.group_by == group_by
                    && cached.today_zero == today_zero
            });
            if stale {
                let labels: HashMap<i64, (String, String)> = self
                    .snapshot
                    .as_ref()
                    .map(|snapshot| {
                        snapshot
                            .labels
                            .iter()
                            .map(|label| (label.id, (label.title.clone(), label.hex_color.clone())))
                            .collect()
                    })
                    .unwrap_or_default();
                // P5 审计：按项目分组用 id 集 O(1) 判定，避免 N×P 线性扫描。
                let project_ids: std::collections::HashSet<i64> =
                    projects.iter().map(|project| project.id).collect();
                let context = kanban_group::GroupContext {
                    projects,
                    project_ids: &project_ids,
                    task_label,
                    labels: &labels,
                    today_zero,
                    week_end,
                };
                let defs = kanban_group::columns(group_by, &context);
                let label_chips: HashMap<i64, (SharedString, Hsla)> = self
                    .snapshot
                    .as_ref()
                    .map(|snapshot| {
                        snapshot
                            .labels
                            .iter()
                            .map(|label| {
                                (
                                    label.id,
                                    (
                                        SharedString::from(label.title.clone()),
                                        crate::theme::project_color(&label.hex_color),
                                    ),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let tasks = self.snapshot_tasks();
                let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
                for &task_index in indices.iter() {
                    let Some(task) = tasks.get(task_index) else {
                        continue;
                    };
                    let key = kanban_group::task_column_key(task, group_by, &context);
                    buckets.entry(key).or_default().push(task_index);
                }
                *cache = Some(KanbanCache {
                    indices: indices.clone(),
                    group_by,
                    today_zero,
                    buckets,
                    columns: std::rc::Rc::new(defs),
                    label_chips,
                });
            }
        }
        let kanban_cache = self.kanban_cache.borrow();
        let kanban_cache = kanban_cache.as_ref().expect("看板分桶缓存已建立");
        let defs = kanban_cache.columns.clone();
        let tasks = self.snapshot_tasks();
        {
            let mut scrolls = self.kanban_column_scrolls.borrow_mut();
            scrolls.retain(|key, _| defs.iter().any(|def| &def.key == key));
        }

        let now = self.now_ms();
        let card_shadow = crate::ui::motion::card_shadow(p.dark, false);
        // 卡片共用项提到循环外：滚轮滑行帧会重渲整块板面，避免每张卡重复算阴影/多选/快照查找。
        let card_hover_shadow = crate::ui::motion::card_shadow(p.dark, true);
        let multi = !self.selected_ids.is_empty();
        let snapshot = self.snapshot.as_ref();
        let mut columns: Vec<AnyElement> = Vec::new();
        for (column_index, def) in defs.iter().enumerate() {
            let card_column = def.key.clone();
            let items = kanban_cache
                .buckets
                .get(&def.key)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            // 看板不虚拟化（列内自由滚动），全量卡片在万级数据下会打满 CPU；
            // 与 React 看板同口径只渲染每列前 60 条，剩余数量在列头标出。
            let shown = items.len().min(Self::KANBAN_PAGE_LIMIT);
            let cards: Vec<AnyElement> = items
                .iter()
                .take(shown)
                .enumerate()
                .map(|(card_index, item_index)| {
                    let Some(task) = tasks.get(*item_index) else {
                        return div().into_any_element();
                    };
                    let id = task.id;
                    let done = task.done != 0;
                    // A8：多选态（与列表/表格同口径）：卡片换多选框、选中底色、左缘优先级条。
                    let selected = self.selected_ids.contains(&id);
                    let priority = task.priority;
                    let target_pos = task.position;
                    let prev_pos = card_index
                        .checked_sub(1)
                        .and_then(|index| items.get(index))
                        .map(|index| tasks[*index].position);
                    let next_pos = items
                        .get(card_index + 1)
                        .map(|index| tasks[*index].position);
                    let drop_column = card_column.clone();
                    let favorite = task.is_favorite != 0;
                    let due = task.due_date;
                    let overdue = !done && due.is_some_and(|due| due < now);
                    let percent = task.percent_done;
                    let reminder = snapshot
                        .and_then(|snapshot| snapshot.task_reminders.get(&id))
                        .and_then(|rows| crate::logic::display_reminder(rows, now, done));
                    let chips: Vec<(SharedString, Hsla)> = snapshot
                        .and_then(|snapshot| snapshot.task_label_index.get(&id))
                        .map(|ids| {
                            ids.iter()
                                .filter_map(|label_id| kanban_cache.label_chips.get(label_id))
                                .take(2)
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    let hover_shadow = card_hover_shadow.clone();
                    let mut card = div()
                        .id(("kanban-card", id as usize))
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(10.))
                        .rounded(px(crate::theme::radius_card()))
                        .border_1()
                        .border_color(if selected { p.accent } else { p.stroke })
                        .bg(if selected { p.accent_soft() } else { p.card() })
                        .shadow(card_shadow.clone())
                        .cursor_pointer()
                        // 看板卡语义 + Tab 焦点：Enter 打开、Space 切换完成、x 多选。
                        .role(Role::ListItem)
                        .aria_label(SharedString::from(format!(
                            "{}任务：{}",
                            if done { "已完成" } else { "未完成" },
                            task.title
                        )))
                        .aria_selected(selected)
                        .tab_index(0)
                        .focus_visible(move |style| style.bg(p.accent_soft()))
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            let handled = match event.keystroke.key.as_str() {
                                "enter" => {
                                    this.select_task(id, window, cx);
                                    true
                                }
                                "space" => {
                                    this.toggle_task(id, done, cx);
                                    true
                                }
                                "x" => {
                                    this.toggle_selected(id, cx);
                                    true
                                }
                                "escape" => {
                                    if !this.selected_ids.is_empty() {
                                        this.selected_ids.clear();
                                        this.sync_views(cx);
                                        cx.notify();
                                    }
                                    true
                                }
                                _ => false,
                            };
                            if handled {
                                cx.notify();
                                // 阻止冒泡到根层列表导航，避免点击聚焦后二次触发开关详情。
                                cx.stop_propagation();
                            }
                        }))
                        .hover(move |style| {
                            style
                                .border_color(if selected { p.accent } else { p.stroke_strong })
                                .shadow(hover_shadow.clone())
                        })
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            let (shift, control) = match event {
                                ClickEvent::Mouse(click) => {
                                    (click.down.modifiers.shift, click.down.modifiers.control)
                                }
                                _ => (false, false),
                            };
                            this.cursor = Some(id);
                            if shift {
                                this.select_range(id, cx);
                            } else if control || !this.selected_ids.is_empty() {
                                this.toggle_selected(id, cx);
                                this.sync_views(cx);
                            } else {
                                this.select_task(id, window, cx);
                            }
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                this.open_task_menu(
                                    id,
                                    MenuAnchor::Point(event.position),
                                    window,
                                    cx,
                                );
                                cx.stop_propagation();
                            }),
                        )
                        .on_drag(
                            KanbanDrag {
                                task_id: id,
                                title: task.title.clone(),
                                group_by,
                                column: card_column.clone(),
                            },
                            move |drag, _, _, cx| {
                                let title = drag.title.clone();
                                cx.new(move |_| CalendarDragPreview { title })
                            },
                        )
                        .drag_over::<KanbanDrag>(move |style, drag, _, _| {
                            if drag.task_id == id {
                                style
                            } else {
                                style.border_color(p.accent)
                            }
                        })
                        .on_drag_move::<KanbanDrag>(cx.listener(
                            move |this, event: &DragMoveEvent<KanbanDrag>, _window, cx| {
                                if event.drag(cx).task_id == id {
                                    return;
                                }
                                let middle = event.bounds.origin.y + event.bounds.size.height / 2.;
                                let above = event.event.position.y < middle;
                                if this.kanban_drop_hint != Some((id, above)) {
                                    this.kanban_drop_hint = Some((id, above));
                                    cx.notify();
                                }
                            },
                        ))
                        .on_drop(cx.listener(move |this, drag: &KanbanDrag, _window, cx| {
                            let above = this
                                .kanban_drop_hint
                                .filter(|(target, _)| *target == id)
                                .map(|(_, above)| above)
                                .unwrap_or(true);
                            this.kanban_drop_hint = None;
                            this.kanban_card_drop(
                                drag.task_id,
                                drag.group_by,
                                drag.column.clone(),
                                id,
                                drop_column.clone(),
                                target_pos,
                                prev_pos,
                                next_pos,
                                above,
                                cx,
                            );
                        }));
                    // A8：多选态左缘优先级条（Tauri 仅多选态显示）。
                    if multi {
                        card = card.child(
                            div()
                                .absolute()
                                .left(px(0.))
                                .top(px(6.))
                                .bottom(px(6.))
                                .w(px(3.))
                                .rounded(px(crate::theme::radius_pill()))
                                .bg(crate::theme::priority_color(priority)),
                        );
                    }
                    let check = if multi {
                        div()
                            .id(("kanban-check", id as usize))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded(px(crate::theme::radius_checkbox()))
                            .border_1()
                            .border_color(if selected {
                                p.accent
                            } else {
                                p.muted.opacity(0.35)
                            })
                            .cursor_pointer()
                            .hover(move |style| {
                                if selected {
                                    style
                                } else {
                                    style.border_color(p.accent)
                                }
                            })
                            .when(selected, |style| {
                                style.bg(p.accent).child(
                                    widgets::glyph("icons/check.svg", 12.).text_color(p.on_accent),
                                )
                            })
                            .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                let shift = match event {
                                    ClickEvent::Mouse(click) => click.down.modifiers.shift,
                                    _ => false,
                                };
                                if shift {
                                    this.select_range(id, cx);
                                } else {
                                    this.toggle_selected(id, cx);
                                }
                                this.sync_views(cx);
                                cx.notify();
                            }))
                    } else {
                        div()
                            .id(("kanban-check", id as usize))
                            .child(widgets::checkbox(&p, done, p.accent))
                            .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                                // 勾选不冒泡到卡片 on_click 打开详情（多选态同口径）；
                                // Shift+点击 = 以最近一次勾选为锚做区间多选。
                                cx.stop_propagation();
                                let shift = match event {
                                    ClickEvent::Mouse(click) => click.down.modifiers.shift,
                                    _ => false,
                                };
                                if shift {
                                    this.select_range(id, cx);
                                    this.sync_views(cx);
                                    cx.notify();
                                } else {
                                    this.toggle_task(id, done, cx)
                                }
                            }))
                    };
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(check)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .when(done, |style| style.line_through().text_color(p.faint))
                                    .child(task.title.clone()),
                            )
                            .when(favorite, |row| {
                                row.child(widgets::icon(
                                    widgets::icons::STAR,
                                    13.,
                                    p.kanban_favorite(),
                                ))
                            }),
                    );
                    // A2: card meta line (Tauri kanban parity): labels left,
                    // percent/reminder/due right group pinned to bottom-right.
                    if !chips.is_empty() || percent > 0. || reminder.is_some() || due.is_some() {
                        let mut meta = div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .min_w_0()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted);
                        if !chips.is_empty() {
                            let mut chip_row = div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .gap(px(4.))
                                .min_w_0()
                                .overflow_hidden();
                            for (title, color) in chips {
                                chip_row = chip_row.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .min_w_0()
                                        .child(div().size(px(6.)).rounded_full().bg(color))
                                        .child(div().truncate().text_color(p.muted).child(title)),
                                );
                            }
                            meta = meta.child(chip_row);
                        }
                        let mut right = div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(6.))
                            .ml_auto();
                        if percent > 0. {
                            right = right.child(format!("{:.0}%", percent));
                        }
                        if let Some(reminder) = reminder {
                            let color = if reminder.fired { p.danger } else { p.muted };
                            right = right.child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .gap(px(2.))
                                    .text_size(crate::theme::font(11.))
                                    .text_color(color)
                                    .child(widgets::icon(
                                        if reminder.fired {
                                            "icons/bell-ring.svg"
                                        } else {
                                            "icons/bell.svg"
                                        },
                                        11.,
                                        color,
                                    ))
                                    .child(reminder.clock),
                            );
                        }
                        if let Some(due) = due {
                            let color = if overdue { p.danger } else { p.muted };
                            let mut chip = div()
                                .flex()
                                .items_center()
                                .flex_shrink_0()
                                .gap(px(3.))
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(crate::theme::radius_control()))
                                .text_size(crate::theme::font(11.))
                                .text_color(color);
                            if overdue {
                                chip = chip.bg(p.danger.opacity(0.1));
                            }
                            chip = chip
                                .child(widgets::icon(widgets::icons::CALENDAR, 11., color))
                                .child(date_utils::format_mm_dd(due));
                            // docs/04 §3.4：卡片只放得下 MM-dd，完整截止时刻挂悬浮提示
                            // （「已逾期 · 截止 M月d日 HH:mm」/「截止 M月d日 HH:mm」）。
                            let tip = chrono::Local
                                .timestamp_millis_opt(due)
                                .single()
                                .map(|dt| {
                                    format!(
                                        "{}截止 {}月{}日 {:02}:{:02}",
                                        if overdue { "已逾期 · " } else { "" },
                                        dt.month(),
                                        dt.day(),
                                        dt.hour(),
                                        dt.minute()
                                    )
                                })
                                .unwrap_or_else(|| "截止时间".to_string());
                            right = right.child(crate::ui::tooltip::trigger(
                                ("kanban-due-tip", id as usize),
                                tip,
                                chip,
                                cx,
                            ));
                        }
                        card = card.child(meta.child(right));
                    }
                    // R72 跨视图完成反馈：刚完成的看板卡片与列表行同口径浅底淡出一次。
                    if let Some(seq) = self.completion_flash_seq(id, done) {
                        let selected_bg = selected.then(|| p.accent_soft());
                        let accent = p.accent;
                        return card
                            .with_animation(
                                ("kanban-completion-flash", seq),
                                // R74：浅底淡出是单调衰减，用一次 ease_out（原先弹簧二次套用）。
                                Animation::new(motion::duration(std::time::Duration::from_millis(
                                    motion::POP_MS,
                                )))
                                .with_easing(motion::ease_out()),
                                move |card, progress| {
                                    let base = selected_bg.unwrap_or_else(|| {
                                        accent.opacity(0.20 * motion::flash_opacity(progress))
                                    });
                                    card.bg(base).border_color(accent)
                                },
                            )
                            .into_any_element();
                    }
                    card.into_any_element()
                })
                .collect();

            let mut header = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .size(px(7.))
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(Hsla::from(rgb(def.color))),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(def.title.clone()),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(if shown < items.len() {
                            format!("{shown} / {}", items.len())
                        } else {
                            items.len().to_string()
                        }),
                );
            // 列内超过上限（shown < total）时给出出口：切回列表看全量。
            if shown < items.len() {
                header = header.child(div().flex_1()).child(
                    widgets::link_button(
                        &p,
                        format!("kanban-view-all-{}", def.key),
                        "在列表中查看",
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.set_view_mode(ViewMode::List, cx);
                        },
                    )),
                );
            }

            let column_scroll = self
                .kanban_column_scrolls
                .borrow_mut()
                .entry(def.key.clone())
                .or_default()
                .clone();
            columns.push(
                div()
                    .w(px(248.))
                    .h_full()
                    .min_h_0()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(header)
                    .child({
                        let column_key = def.key.clone();
                        let column_glide =
                            crate::ui::smooth_scroll::glide_key(&format!("kanban-column:{}", def.key));
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .rounded(px(crate::theme::radius_card()))
                            .drag_over::<KanbanDrag>(move |style, _, _, _| {
                                style.bg(p.accent_soft())
                            })
                            .on_drop(cx.listener(move |this, drag: &KanbanDrag, _window, cx| {
                                if drag.group_by == group_by {
                                    this.kanban_move_task(
                                        drag.task_id,
                                        column_key.clone(),
                                        group_by,
                                        None,
                                        cx,
                                    );
                                }
                            }))
                            .child(crate::ui::scrollbar::wheel_glide_vertical(
                                &column_scroll,
                                view_id,
                                column_glide,
                            ))
                            .child(
                                div()
                                    .id(("kanban-column", column_index))
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .gap(px(8.))
                                    .track_scroll(&column_scroll)
                                    .overflow_y_scroll()
                                    // 关闭 GPUI 原生「横向增量兜底映射到纵向」：Shift+滚轮/横向
                                    // 触控板滑动要滚板面，不得把列带成纵向滚动。
                                    .restrict_scroll_to_axis()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            // 卡片容器必须不收缩：默认 flex_shrink=1 会被压回列高，
                                            // 内容高度塌陷导致 max_offset.y=0，列内根本滚不动。
                                            .flex_shrink_0()
                                            .gap(px(8.))
                                            .min_h(px(80.))
                                            .children(cards)
                                            // 列满 60 条：给出与 Tauri 看板一致的出口（剩余条目在列表视图全量可见）。
                                            // A7：能映射到工具栏筛选的分组档带上条件。
                                            .when(shown < items.len(), |column| {
                                                let hidden = items.len() - shown;
                                                let more_priority =
                                                    if group_by == kanban_group::GroupBy::Priority {
                                                        def.key
                                                            .strip_prefix("priority:")
                                                            .and_then(|suffix| suffix.parse::<i32>().ok())
                                                            .map(|value| value.clamp(0, 5))
                                                    } else {
                                                        None
                                                    };
                                                let more_status =
                                                    if group_by == kanban_group::GroupBy::Status {
                                                        match def.key.as_str() {
                                                            "status:pending" => 1u8,
                                                            "status:doing" => 2,
                                                            "status:done" => 4,
                                                            _ => 0,
                                                        }
                                                    } else {
                                                        0
                                                    };
                                                column.child(
                                                    div()
                                                        .id(("kanban-more", column_index))
                                                        .px(px(8.))
                                                        .py(px(6.))
                                                        .rounded(px(crate::theme::radius_control()))
                                                        .text_size(crate::theme::font(FONT_CAPTION))
                                                        .text_color(p.accent)
                                                        .cursor_pointer()
                                                        .hover(move |style| style.bg(p.hover))
                                                        .child(format!("还有 {hidden} 条 · 在列表查看"))
                                                        .on_click(cx.listener(
                                                            move |this, _: &ClickEvent, _window, cx| {
                                                                if let Some(priority) = more_priority {
                                                                    this.priority_filter = Some(priority);
                                                                }
                                                                if more_status != 0 {
                                                                    this.status_filter = more_status;
                                                                }
                                                                this.prefs.view_mode = ViewMode::List;
                                                                this.prefs.save();
                                                                this.sync_views(cx);
                                                                cx.notify();
                                                            },
                                                        )),
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                crate::ui::scrollbar::scrollbar(
                                    ("kanban-column-scrollbar", column_index),
                                    &column_scroll,
                                    p.dark,
                                )
                                .glide_key(column_glide),
                            )
                    })
                    .into_any_element(),
            );
        }

        let board_key = crate::ui::smooth_scroll::glide_key("kanban");
        crate::ui::scrollbar::scrolled_horizontal(
            &self.kanban_scroll,
            board_key,
            p.dark,
            view_id,
            "kanban-scrollbar",
            div()
                .id("kanban-scroll")
                .flex()
                .gap(px(10.))
                .p(px(12.))
                .flex_1()
                .min_h_0()
                .track_scroll(&self.kanban_scroll)
                .overflow_x_scroll()
                // 关闭 GPUI 原生「纵向增量兜底映射到横向」：普通滚轮/触控板纵向滑动
                // 只滚列内，Shift+滚轮（横向 delta）才滚板面。
                .restrict_scroll_to_axis()
                .children(columns),
        )
        .flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .into_any_element()
    }
    /// 看板分组下拉：原先挂在卡片头 `extra`，卡头并入页工具行后由 `page_bar` 在
    /// 看板视图下渲染（紧邻视图切换之前）。
    pub(super) fn kanban_group_button(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        widgets::button_with_icon(
            p,
            "kanban-group",
            self.prefs.kanban_group.label(),
            icons::KANBAN,
            ButtonKind::Ghost,
        )
        .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                let current = this.prefs.kanban_group;
                let app = cx.entity().downgrade();
                let items: Vec<OrbitMenuItem> = kanban_group::GroupBy::ALL
                    .into_iter()
                    .map(|group| {
                        let app = app.clone();
                        OrbitMenuItem::new(group.label())
                            .checked(group == current)
                            .on_click(move |_window, cx| {
                                let _ = app.update(cx, |this, cx| {
                                    this.prefs.kanban_group = group;
                                    this.prefs.save();
                                    cx.notify();
                                });
                            })
                    })
                    .collect();
                this.open_menu_at(
                    crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                    items,
                    window,
                    cx,
                );
                cx.stop_propagation();
            }),
        )
        .into_any_element()
    }
}
