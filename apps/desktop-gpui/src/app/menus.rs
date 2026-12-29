//! 菜单装配：任务右键菜单/筛选/同步入口（与 Tauri 动作集同源）。
//!
//! 拆自 `app.rs`（R5）：仅移动实现，不改逻辑。

use super::*;

impl OrbitApp {
    /// 打开根级 Argus 菜单（独立 overlay，不重渲整页）。
    pub fn open_menu_at(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<OrbitMenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = self.menu_host.clone();
        host.update(cx, |host, cx| host.open(anchor, items, window, cx));
    }
    /// 打开菜单并在关闭时回调（C6：表格右键行描边随菜单关闭清除）。
    pub fn open_menu_at_with_close(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<OrbitMenuItem>,
        on_close: crate::ui::menu::MenuClose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = self.menu_host.clone();
        host.update(cx, |host, cx| {
            host.open_with_close(anchor, items, Some(on_close), window, cx)
        });
    }
    /// 快速添加快捷工具菜单（日期/提醒/优先级/项目）：只在自身菜单打开期间
    /// 标记 `quick_add_menu_open`，关闭时清掉并通知，防止详情预览等其它菜单
    /// 被误判为快速添加的弹层。
    pub(super) fn open_quick_add_menu(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<OrbitMenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = cx.entity().downgrade();
        self.open_menu_at_with_close(
            anchor,
            items,
            std::rc::Rc::new(move |cx: &mut App| {
                let _ = owner.update(cx, |this, cx| {
                    if this.quick_add_menu_open {
                        this.quick_add_menu_open = false;
                        cx.notify();
                    }
                });
            }),
            window,
            cx,
        );
        // 放到 open 之后：替换旧快加快捷菜单时旧 on_close 会先清标记，新菜单确已
        // 打开再置 true，避免被旧回调覆盖；菜单为空未真正打开时保持 false。
        self.quick_add_menu_open = self.menu_host.read(cx).is_open();
        cx.notify();
    }
    /// 侧栏筛选器右键菜单：应用 / 管理 / 以该条件另存 / 删除（行内确认）。
    pub(super) fn open_filter_menu(
        &mut self,
        id: i64,
        name: String,
        conditions: Option<std::rc::Rc<logic::SavedFilterConditions>>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().downgrade();
        let mut menu = MenuItems::default();
        if let Some(conditions) = conditions.clone() {
            let apply = entity.clone();
            let apply_name = name.clone();
            menu = menu.item(
                OrbitMenuItem::new("应用筛选器").on_click(move |_window, cx| {
                    let _ = apply.update(cx, |app, cx| {
                        app.apply_saved_filter(id, apply_name.clone(), conditions.clone(), cx)
                    });
                }),
            );
        }
        let manage = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("管理筛选器…").on_click(move |window, cx| {
                let _ = manage.update(cx, |app, cx| app.open_saved_filter(window, cx));
            }),
        );
        if let Some(conditions) = conditions {
            let save_as = entity.clone();
            menu = menu.item(
                OrbitMenuItem::new("以该条件另存…").on_click(move |window, cx| {
                    let _ = save_as.update(cx, |app, cx| {
                        app.open_saved_filter_with_conditions(
                            conditions.as_ref().clone(),
                            window,
                            cx,
                        )
                    });
                }),
            );
        }
        let remove = entity;
        menu = menu.item(
            OrbitMenuItem::new("删除筛选器")
                .danger()
                .on_click(move |_window, cx| {
                    let _ = remove.update(cx, |app, cx| {
                        app.filter_delete_confirm = Some(id);
                        cx.notify();
                    });
                }),
        );
        self.open_menu_at(MenuAnchor::Point(position), menu.into_vec(), window, cx);
    }
    /// 右键「设置提醒」：同一选择器换标题，确认后写入一条一次性提醒。
    /// 云同步入口菜单：立即同步 / 取消 / 同步设置（未配置时直接进设置页）。
    pub(super) fn open_sync_menu(
        &mut self,
        anchor: MenuAnchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sync_configured {
            self.open_sync_settings(cx);
            return;
        }
        let Some(engine) = self.service.sync_engine().ok() else {
            self.open_sync_settings(cx);
            return;
        };
        let mut menu = MenuItems::default();
        let entity = cx.entity().downgrade();
        if self.syncing {
            let cancel = engine.clone();
            menu = menu.item(
                OrbitMenuItem::new("取消同步").on_click(move |_window, _cx| {
                    service::sync_cancel(&cancel);
                }),
            );
        } else {
            let sync = entity.clone();
            menu = menu.item(OrbitMenuItem::new("立即同步").on_click(move |_window, cx| {
                let _ = sync.update(cx, |this, cx| this.sync_now(cx));
            }));
        }
        let settings_entity = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("同步设置…").on_click(move |_window, cx| {
                let _ = settings_entity.update(cx, |this, cx| this.open_sync_settings(cx));
            }),
        );
        self.open_menu_at(anchor, menu.into_vec(), window, cx);
    }
    pub(super) fn open_sync_settings(&mut self, cx: &mut Context<Self>) {
        self.switch_page(Page::Settings, cx);
        self.ensure_settings(cx);
        let view = self.settings_view.clone();
        view.update(cx, |view, cx| view.open_sync_section(cx));
        cx.notify();
    }
    /// 任务右键菜单：列表 / 表格 / 看板 / 矩阵 / 日历共用同一动作集。
    ///
    /// 菜单数据在弹出时从快照一次性取（渲染路径不查库）；各视图只负责把
    /// `(task_id, anchor)` 交回来（右键传光标点、行尾「更多」传触发区右对齐），
    /// 动作全部走既有公开入口，避免多套菜单漂移。
    pub fn open_task_menu(
        &mut self,
        task_id: i64,
        anchor: MenuAnchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (
            p,
            done,
            favorite,
            in_my_day,
            current_project,
            task_due,
            has_due,
            task_priority,
            priority_name,
            project_options,
            label_options,
            reminder_presets,
        ) = {
            let Some(snapshot) = self.snapshot.as_ref() else {
                return;
            };
            let Some(task) = snapshot.tasks.iter().find(|task| task.id == task_id) else {
                return;
            };
            let today_zero = date_utils::start_of_day(self.now_ms());
            let in_my_day = task.my_day_date == Some(today_zero);
            let task_due = task.due_date;
            let project_options: Vec<(i64, String, Hsla)> = snapshot
                .projects
                .iter()
                .map(|project| {
                    (
                        project.id,
                        project.title.clone(),
                        theme::project_color(&project.hex_color),
                    )
                })
                .collect();
            let label_options: Vec<(i64, String, bool, Hsla)> = {
                let linked = snapshot
                    .task_label_index
                    .get(&task_id)
                    .cloned()
                    .unwrap_or_default();
                snapshot
                    .labels
                    .iter()
                    .map(|label| {
                        (
                            label.id,
                            label.title.clone(),
                            linked.contains(&label.id),
                            theme::project_color(&label.hex_color),
                        )
                    })
                    .collect()
            };
            (
                Palette::current(cx),
                task.done != 0,
                task.is_favorite != 0,
                in_my_day,
                task.project_id,
                task_due,
                task_due.is_some(),
                task.priority,
                crate::state::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize],
                project_options,
                label_options,
                logic::reminder_presets(task_due, task.start_date, task.duration_minutes),
            )
        };
        let menu_palette = p;
        let id = task_id;
        let entity = cx.entity().downgrade();
        let mut menu = MenuItems::default();

        // F27：顶部图标行（日期快捷档 + 优先级六档），对标 TickTick 右键顶部段。
        // 快捷日期直接落绝对毫秒（与 Tauri `buildQuickDateTimeOptions` 同口径）；
        // 22:00 后不再提供「今天晚些时候」。
        let now = Local::now().timestamp_millis();
        let today_start = date_utils::start_of_day(now);
        let mut date_icons = Vec::new();
        {
            let entity = entity.clone();
            date_icons.push(MenuIconButton::new("icons/clock.svg", "一小时后").on_click(
                move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| app.set_due_ms(id, now + 3_600_000, cx));
                },
            ));
        }
        let tonight = today_start + 22 * 3_600_000;
        if now < tonight {
            let entity = entity.clone();
            date_icons.push(MenuIconButton::new("icons/moon.svg", "今晚").on_click(
                move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| app.set_due_ms(id, tonight, cx));
                },
            ));
        }
        {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/sunrise.svg", "明天 9:00").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| {
                            app.set_due_ms(id, today_start + DAY_MS + 9 * 3_600_000, cx)
                        });
                    },
                ),
            );
        }
        {
            let entity = entity.clone();
            let days = match Local::now().weekday() {
                chrono::Weekday::Mon => 7,
                other => 7 - other.num_days_from_monday() as i64,
            };
            let next_monday = today_start + days * DAY_MS + 9 * 3_600_000;
            date_icons.push(
                MenuIconButton::new("icons/calendar-clock.svg", "下周一 9:00").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.set_due_ms(id, next_monday, cx));
                    },
                ),
            );
        }
        {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/calendar-days.svg", "选择日期…").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.open_due_picker(id, task_due, cx));
                    },
                ),
            );
        }
        if has_due {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/calendar-x.svg", "清除截止").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.clear_due(id, cx));
                    },
                ),
            );
        }
        menu = menu.item(OrbitMenuItem::new("快捷日期").icon_row(date_icons));

        let mut priority_icons = Vec::new();
        for level in 0..6i32 {
            let entity = entity.clone();
            priority_icons.push(
                MenuIconButton::new(
                    "icons/flag.svg",
                    crate::state::PRIORITY_LABELS[level as usize],
                )
                .color(theme::priority_color(level))
                .checked(level == task_priority)
                .on_click(move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| {
                        app.patch_task(
                            id,
                            serde_json::json!({ "priority": level }),
                            "已更新优先级",
                            cx,
                        );
                    });
                }),
            );
        }
        menu = menu.item(OrbitMenuItem::new("快捷优先级").icon_row(priority_icons));
        menu = menu.item(OrbitMenuItem::separator());

        let open = entity.clone();
        menu = menu.item(OrbitMenuItem::new("打开详情").on_click(move |window, cx| {
            let _ = open.update(cx, |app, cx| app.open_detail(id, window, cx));
        }));
        menu = menu.item(OrbitMenuItem::separator());
        let toggle = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new(if done { "取消完成" } else { "标记完成" }).on_click(
                move |_window, cx| {
                    let _ = toggle.update(cx, |app, cx| app.toggle_task_public(id, done, cx));
                },
            ),
        );
        let favorite_entity = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new(if favorite { "取消收藏" } else { "收藏" }).on_click(
                move |_window, cx| {
                    let _ = favorite_entity
                        .update(cx, |app, cx| app.set_favorite_public(id, !favorite, cx));
                },
            ),
        );
        let my_day = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new(if in_my_day {
                "移出我的一天"
            } else {
                "加入我的一天"
            })
            .on_click(move |_window, cx| {
                let _ = my_day.update(cx, |app, cx| app.toggle_my_day(id, in_my_day, cx));
            }),
        );
        let duplicate = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("复制任务")
                .icon(icons::COPY, menu_palette.muted)
                .on_click(move |_window, cx| {
                    let _ = duplicate.update(cx, |app, cx| app.duplicate_task(id, cx));
                }),
        );
        menu = menu.item(OrbitMenuItem::separator());

        // 日期：快捷档 + 选择日期和时间… + 清除截止日期
        let due_entity = entity.clone();
        menu = menu.submenu_with_icon(
            Some((icons::CALENDAR, menu_palette.muted)),
            "日期",
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                for (label, offset) in [("今天", 0i64), ("明天", 1), ("+7 天", 7)] {
                    let entity = due_entity.clone();
                    menu = menu.item(OrbitMenuItem::new(label).on_click(move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.set_due_offset(id, offset, cx));
                    }));
                }
                let pick = due_entity.clone();
                menu = menu.item(OrbitMenuItem::new("选择日期和时间…").on_click(
                    move |_window, cx| {
                        let _ = pick.update(cx, |app, cx| app.open_due_picker(id, task_due, cx));
                    },
                ));
                if has_due {
                    let clear = due_entity.clone();
                    menu = menu.item(OrbitMenuItem::new("清除截止日期").on_click(
                        move |_window, cx| {
                            let _ = clear.update(cx, |app, cx| app.clear_due(id, cx));
                        },
                    ));
                }
                menu
            },
        );

        // 优先级：六档，当前档打勾
        let priority_entity = entity.clone();
        menu = menu.submenu_with_icon(
            Some((icons::CLOCK, menu_palette.muted)),
            format!("优先级：{priority_name}"),
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                for level in 0..6i32 {
                    let entity = priority_entity.clone();
                    let label = crate::state::PRIORITY_LABELS[level as usize];
                    menu = menu.item(
                        OrbitMenuItem::new(label)
                            .icon("icons/flag.svg", theme::priority_color(level))
                            .checked(level == task_priority)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |app, cx| {
                                    app.patch_task(
                                        id,
                                        serde_json::json!({ "priority": level }),
                                        "已更新优先级",
                                        cx,
                                    )
                                });
                            }),
                    );
                }
                menu
            },
        );

        // 修改标签：已挂打勾，点击挂/卸
        let label_entity = entity.clone();
        let labels = label_options.clone();
        menu = menu.submenu_with_icon(
            Some((icons::TAG, menu_palette.muted)),
            "修改标签",
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                if labels.is_empty() {
                    menu = menu.item(OrbitMenuItem::new("还没有标签").disabled(true));
                }
                for (label_id, title, linked, color) in labels.iter() {
                    let entity = label_entity.clone();
                    let (label_id, linked) = (*label_id, *linked);
                    menu = menu.item(
                        OrbitMenuItem::new(title.clone())
                            .icon(icons::TAG, *color)
                            .checked(linked)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |app, cx| {
                                    app.toggle_task_label(id, label_id, linked, cx)
                                });
                            }),
                    );
                }
                menu
            },
        );

        // 更换项目：未分组 + 各项目，当前项 disabled
        let project_entity = entity.clone();
        let projects = project_options.clone();
        let palette = menu_palette;
        menu = menu.submenu_with_icon(
            Some((icons::FOLDER, menu_palette.muted)),
            "更换项目",
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                let entity = project_entity.clone();
                menu = menu.item(
                    OrbitMenuItem::new("未分组")
                        .icon(icons::INBOX, palette.muted)
                        .checked(current_project.is_none())
                        .disabled(current_project.is_none())
                        .on_click(move |_window, cx| {
                            let _ = entity.update(cx, |app, cx| {
                                app.patch_task(
                                    id,
                                    serde_json::json!({ "project_id": null }),
                                    "已更新所属项目",
                                    cx,
                                )
                            });
                        }),
                );
                for (project_id, title, color) in projects.iter() {
                    let entity = project_entity.clone();
                    let (project_id, is_current) =
                        (*project_id, current_project == Some(*project_id));
                    menu = menu.item(
                        OrbitMenuItem::new(title.clone())
                            .icon(icons::FOLDER, *color)
                            .checked(is_current)
                            .disabled(is_current)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |app, cx| {
                                    app.patch_task(
                                        id,
                                        serde_json::json!({ "project_id": project_id }),
                                        "已更新所属项目",
                                        cx,
                                    )
                                });
                            }),
                    );
                }
                menu
            },
        );

        menu = menu.item(OrbitMenuItem::separator());
        // F3：右键「设置提醒」直接给相对档（与详情面板同口径），自定义仍走 picker。
        let mut reminder_children: Vec<OrbitMenuItem> = reminder_presets
            .into_iter()
            .map(|(label, hint, at)| {
                let entity = entity.clone();
                let mut item = OrbitMenuItem::new(label).on_click(move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| app.set_reminder_at(id, at, cx));
                });
                if let Some(hint) = hint {
                    item = item.hint(hint);
                }
                item
            })
            .collect();
        if !reminder_children.is_empty() {
            reminder_children.push(OrbitMenuItem::separator());
        }
        let reminder_custom = entity.clone();
        reminder_children.push(OrbitMenuItem::new("自定义…").on_click(move |_window, cx| {
            let _ = reminder_custom.update(cx, |app, cx| app.open_reminder_picker(id, cx));
        }));
        menu = menu.item(
            OrbitMenuItem::new("设置提醒")
                .icon("icons/calendar-clock.svg", menu_palette.muted)
                .children(reminder_children),
        );
        let comment = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("添加评论")
                .icon(icons::MESSAGE, menu_palette.muted)
                .on_click(move |window, cx| {
                    let _ = comment.update(cx, |app, cx| app.open_comment(id, window, cx));
                }),
        );
        let select = entity.clone();
        menu = menu.item(OrbitMenuItem::new("多选").on_click(move |_window, cx| {
            let _ = select.update(cx, |app, cx| app.toggle_selected(id, cx));
        }));
        menu = menu.item(OrbitMenuItem::separator());
        let remove = entity.clone();
        menu = menu.item(OrbitMenuItem::new("删除任务").on_click(move |_window, cx| {
            let _ = remove.update(cx, |app, cx| {
                app.confirm = Some(Confirm {
                    title: "删除任务",
                    message: "任务会移入回收站，5 秒内可撤销。确定删除？".into(),
                    label: "删除",
                    kind: ConfirmKind::DeleteTask(id),
                    hold_seconds: 0,
                    danger: true,
                });
                cx.notify();
            });
        }));
        // C6：记录右键行；表格据此画 1px `selection` 描边，菜单关闭即清。
        self.context_row = Some(id);
        let clear_context = cx.entity().downgrade();
        self.open_menu_at_with_close(
            anchor,
            menu.into_vec(),
            std::rc::Rc::new(move |cx: &mut App| {
                let _ = clear_context.update(cx, |app, cx| {
                    if app.context_row.take().is_some() {
                        cx.notify();
                    }
                });
            }),
            window,
            cx,
        );
    }
}
