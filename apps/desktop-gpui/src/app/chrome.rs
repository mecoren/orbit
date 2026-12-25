//! 壳层顶部/页签/状态栏渲染。
//!
//! 拆自 `app.rs`（R5 模块化）：只搬运渲染与菜单构建，状态仍由 `OrbitApp` 持有。

use super::*;

/// 标题栏同步 tooltip 的时间格式（本地时区，分钟精度）。
fn format_sync_time(ms: i64) -> String {
    use chrono::TimeZone as _;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|at| at.format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "未知时间".to_string())
}

impl OrbitApp {
    pub(super) fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let filled = !self.keyword.is_empty();
        let border = if filled {
            p.accent.opacity(0.55)
        } else {
            p.stroke
        };
        let bg = if filled {
            mix(p.control, p.accent, 0.09)
        } else if self.search_focused {
            p.layer_strong
        } else {
            p.control
        };
        // Argus 搜索框：30% 视口宽、上限 480；图标 10 内缩，文字 34 起。
        let width = (f32::from(window.viewport_size().width) * 0.3).clamp(280., 480.);

        let mut field = div()
            .relative()
            .flex()
            .items_center()
            .w(px(width))
            .h(px(32.))
            .rounded(px(RADIUS_PILL))
            .border_1()
            .border_color(border)
            .bg(bg)
            // Argus layout.rs 947-978：空闲未过滤时 hover 出 control_hover 面。
            .when(!self.search_focused && !filled, move |frame| {
                frame.hover(move |style| style.bg(p.control_hover))
            })
            .pl(px(10.))
            .pr(px(7.))
            .gap(px(8.))
            .child(widgets::icon(
                icons::SEARCH,
                16.,
                if filled { p.accent } else { p.muted },
            ))
            .child(
                div().flex_1().min_w_0().ml(px(0.)).child(
                    crate::ui::field::input(&self.search)
                        .appearance(false)
                        .bordered(false) // 清空钮（Argus `.cleanable(true)`）。
                        .cleanable(true)
                        .accessibility_id("search-input")
                        .aria_label("搜索任务"),
                ),
            );
        if !filled && !self.search_focused {
            // Argus layout.rs 986-997：搜索框提示是单个 11px 键帽，不按 `+` 拆分。
            field = field.child(crate::ui::field::search_hint(&p, "Ctrl+F"));
        }
        // 聚焦 2px / 过滤 1px 强调底线；空闲画 1px control_edge（Argus 搜索框口径）。
        // 底线画在「无 border 的外层」上（Argus layout.rs 1013-1019）：框自己的
        // border 会盖住内部 bottom_0 的线，聚焦底线只剩 1px 可见。空闲态
        // control_edge 仍贴框内下缘（bottom -1）盖住 1px 描边。
        if !self.search_focused && !filled {
            field = field.child(crate::ui::field::control_edge(&p));
        }
        let mut outer = div().relative().h(px(32.)).w(px(width)).child(field);
        if self.search_focused {
            outer = outer.child(crate::ui::field::accent_edge(&p));
        } else if filled {
            outer = outer.child(
                div()
                    .absolute()
                    .left(px(1.))
                    .right(px(1.))
                    .bottom_0()
                    .h(px(1.))
                    .bg(p.accent),
            );
        }
        let field = outer;

        let mut actions = div()
            .id("toolbar-actions")
            .flex()
            .items_center()
            .gap(px(2.))
            .pr(px(4.));
        {
            let entity = cx.entity();

            let sync = entity.clone();
            let sync_tip = if self.syncing {
                self.sync_progress_text
                    .as_ref()
                    .map_or_else(|| "正在同步…".to_string(), ToString::to_string)
            } else {
                let base = match &self.sync_badge {
                    Some(SyncBadge::Error(message)) => format!("同步失败：{message}"),
                    Some(SyncBadge::Success) => "上次同步成功".to_string(),
                    None if self.sync_configured => "云同步已配置".to_string(),
                    None => "云同步设置".to_string(),
                };
                if self.sync_configured {
                    let last = self
                        .sync_last_at
                        .map(format_sync_time)
                        .unwrap_or_else(|| "尚未同步".to_string());
                    let next = if !self.sync_auto {
                        "自动同步未开启".to_string()
                    } else if let Some(next) = self.sync_next_at {
                        format_sync_time(next)
                    } else {
                        format!("{} 分钟后（首次）", self.sync_interval_min)
                    };
                    format!("{base}\n上次：{last}\n下次：{next}")
                } else {
                    base
                }
            };
            // 成功对勾（1.8s）替换云朵；失败红点常驻在云朵右上角（Tauri 同口径）。
            let success = !self.syncing && matches!(self.sync_badge, Some(SyncBadge::Success));
            let failed = !self.syncing && matches!(self.sync_badge, Some(SyncBadge::Error(_)));
            let glyph = if success {
                widgets::icons::CHECK
            } else {
                "icons/cloud.svg"
            };
            let color = if self.sync_configured || self.syncing || success {
                p.accent
            } else {
                p.muted
            };
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            let slot = trigger_bounds.clone();
            let button = widgets::toolbar_icon_button(&p, "tb-sync", glyph)
                .text_color(color)
                .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                .on_click(move |_, window, cx: &mut App| {
                    let anchor = crate::ui::menu::trigger_anchor(&trigger_bounds, window);
                    sync.update(cx, |this, cx| this.open_sync_menu(anchor, window, cx));
                });
            // 失败红点在按钮右上角（套一层相对容器，不动按钮内部布局）。
            let button = div().relative().child(button).when(failed, |wrap| {
                wrap.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(px(6.))
                        .rounded_full()
                        .bg(p.danger),
                )
            });
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-sync",
                sync_tip,
                button,
                cx,
            ));

            let reload = entity.clone();
            let button = widgets::toolbar_icon_button(&p, "tb-reload", icons::REFRESH).on_click(
                move |_, _window, cx: &mut App| {
                    reload.update(cx, |this, cx| this.reload(cx));
                },
            );
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-reload",
                "刷新数据",
                button,
                cx,
            ));

            let theme_toggle = entity.clone();
            let theme_tip = if self.dark {
                "切换浅色"
            } else {
                "切换深色"
            };
            let button = widgets::toolbar_icon_button(
                &p,
                "tb-theme",
                if self.dark { icons::SUN } else { icons::MOON },
            )
            .on_click(move |_, window, cx: &mut App| {
                theme_toggle.update(cx, |this, cx| this.toggle_theme(window, cx));
            });
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-theme",
                theme_tip,
                button,
                cx,
            ));

            let sidebar = entity;
            let button = widgets::toolbar_icon_button(&p, "tb-sidebar", icons::PANEL).on_click(
                move |_, _window, cx: &mut App| {
                    sidebar.update(cx, |this, cx| this.toggle_sidebar(cx));
                },
            );
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-sidebar",
                "收起 / 展开侧栏",
                button,
                cx,
            ));
        }

        let brand_slot = self.toolbar_brand_bounds.clone();
        let actions_slot = self.toolbar_actions_bounds.clone();
        // 搜索框按**视口**居中（Argus layout.rs 1012-1033），再钳在品牌块与
        // 动作组之间；不再按中部剩余空间居中（1280 宽时会左偏约 76px）。
        let viewport_width = f32::from(window.viewport_size().width);
        let centered = (viewport_width - width) / 2.;
        let search_left = match (brand_slot.get(), actions_slot.get()) {
            (Some(brand), Some(actions)) => {
                let min = f32::from(brand.right()) + 8.;
                let max = (f32::from(actions.left()) - 8. - width).max(min);
                centered.clamp(min, max)
            }
            _ => centered,
        };

        div()
            .id("toolbar")
            .relative()
            .flex()
            .items_center()
            .h(px(theme::TOOLBAR_HEIGHT))
            .w_full()
            // Argus layout.rs：标题栏无底部分隔线（内容自身留白分层）。
            .bg(p.background)
            // 品牌块与中部空白都可拖动窗口（Argus caption.rs 46-90：标题行除
            // 控件外整条为 Drag 区）。caption 三键自己注册命中的区域。
            .child(
                div()
                    .id("toolbar-brand")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    // Argus layout.rs 853-868：标题行 pl12 + 品牌块 pl4，字 14px
                    // 常规字重（不是 semibold）。
                    .pl(px(16.))
                    .w(px(theme::NAV_WIDTH))
                    .window_control_area(WindowControlArea::Drag)
                    .on_prepaint(move |bounds, _window, _cx| brand_slot.set(Some(bounds)))
                    .child(img(APP_ICON).size(px(24.)).flex_shrink_0())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_MD))
                            .text_color(p.ink)
                            .child("循迹"),
                    ),
            )
            .child(
                // 中部空白：搜索框绝对定位盖在其上，其余位置整段可拖动。
                div()
                    .id("toolbar-drag")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(actions.on_prepaint(move |bounds, _window, _cx| actions_slot.set(Some(bounds))))
            .child(widgets::v_divider(&p))
            .child(shell::caption_buttons(
                &p,
                window.is_maximized(),
                self.caption_pin(&p, cx),
            ))
            .child(
                div()
                    .absolute()
                    .left(px(search_left))
                    .top(px((theme::TOOLBAR_HEIGHT - 32.) / 2.))
                    .w(px(width))
                    .child(field),
            )
    }

    /// 窗口置顶切换单点（标题栏按钮与命令面板共用）。
    pub(super) fn toggle_on_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_top = !self.on_top;
        crate::window_pin::apply(window, self.on_top);
        crate::settings::save_always_on_top(self.on_top);
        cx.notify();
    }

    /// 标题栏第 4 钮：窗口置顶（Argus `caption.rs`）。
    ///
    /// 非 Windows 宿主不画（GPUI 无跨平台置顶 API，`window_pin::supported`
    /// 与 `apply` 同口径）；tooltip 文案随状态切换，点击切 HWND 层级并落盘。
    fn caption_pin(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !crate::window_pin::supported() {
            return None;
        }
        let tip = if self.on_top {
            "取消窗口置顶"
        } else {
            "窗口置顶"
        };
        let button = shell::caption_pin(p, self.on_top).on_click(cx.listener(
            |this, _: &ClickEvent, window, cx| {
                this.toggle_on_top(window, cx);
            },
        ));
        Some(crate::ui::tooltip::trigger("tip-caption-pin", tip, button, cx).into_any_element())
    }

    pub(super) fn page_bar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = Palette::current(cx);
        // 顶部页签已撤：统计/回收站移入左下角（与设置/关于同组），
        // 本行只保留待办页的动作工具（新建/模板/视图/详情/更多）。
        let mut trailing: Vec<AnyElement> = Vec::new();
        if self.page == Page::Todo {
            trailing.push(
                widgets::button_with_icon(&p, "new-task", "新建", icons::PLUS, ButtonKind::Primary)
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_create(window, cx)
                        }),
                    )
                    .into_any_element(),
            );
            // 工具栏独立「模板」下拉（Tauri `task-panel.tsx` 同入口）。
            trailing.push({
                let trigger_bounds = crate::ui::menu::trigger_bounds();
                let slot = trigger_bounds.clone();
                widgets::button_with_icon(
                    &p,
                    "page-templates",
                    "模板",
                    "icons/layers.svg",
                    ButtonKind::Ghost,
                )
                .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let icon_color = p.muted;
                    let templates = this
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.templates.clone())
                        .unwrap_or_default();
                    let mut menu = MenuItems::default();
                    if templates.is_empty() {
                        menu = menu.item(OrbitMenuItem::new("暂无模板").disabled(true));
                    }
                    for template in templates {
                        let entity = cx.entity().downgrade();
                        let template_id = template.id;
                        menu = menu.item(
                            OrbitMenuItem::new(template.name.clone())
                                .icon("icons/layers.svg", icon_color)
                                .on_click(move |window, cx| {
                                    let _ = entity.update(cx, |this, cx| {
                                        this.open_create_with_template(template_id, window, cx);
                                    });
                                }),
                        );
                    }
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        menu.into_vec(),
                        window,
                        cx,
                    );
                }))
                .into_any_element()
            });
            // Argus 分段控件：五个视图是同一轨道里的选项，选中胶囊 250ms 滑动。
            let segments: Vec<crate::ui::segmented::SegmentItem> = ViewMode::ALL
                .into_iter()
                .map(|mode| {
                    crate::ui::segmented::SegmentItem::icon(
                        mode.icon(),
                        mode.label(),
                        self.prefs.view_mode == mode,
                    )
                })
                .collect();
            let views = cx.entity().downgrade();
            trailing.push(
                crate::ui::segmented::segments_at_epoch(
                    &p,
                    "view-modes",
                    &segments,
                    move |index, _: &ClickEvent, _window, cx| {
                        let mode = ViewMode::ALL[index];
                        views
                            .update(cx, |this, cx| this.set_view_mode(mode, cx))
                            .ok();
                    },
                    self.page_seq,
                    window,
                    cx,
                )
                .into_any_element(),
            );
            trailing.push(
                widgets::icon_button(&p, "details-toggle", icons::PANEL, 28., self.details_open)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.details_open = !this.details_open;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            trailing.push(widgets::v_divider(&p).mx(px(4.)).into_any_element());
            trailing.push(self.page_overflow_menu(&p, cx));
        }

        let mut bar = div()
            .flex()
            .items_center()
            .h(px(theme::TAB_BAR_HEIGHT))
            // 与上方标题栏拉开一条间距（用户口径：工具按钮不要贴着顶栏）。
            .mt(px(6.))
            .mb(px(theme::TAB_BAR_GAP))
            .w_full()
            .pl(px(12.))
            .pr(px(12.))
            .bg(p.background)
            .child(
                div()
                    .flex_1()
                    .min_w(px(16.))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            );
        if !trailing.is_empty() {
            // Argus `page_bar` 的 trailing：控件间距 8（`gap_2`），分隔线
            // 左右各 4（`mx_1`）；此前 2/6 整排偏挤（A33-3）。
            bar = bar.child(div().flex().items_center().gap(px(8.)).children(trailing));
        }
        bar
    }

    /// 页签栏右侧「⋯」：低频动作收进 Argus 规格菜单。
    /// 菜单内容在点击时按当前状态重建；宿主是独立 overlay，不重渲整页。
    fn page_overflow_menu(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let entity = cx.entity().downgrade();
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        // Argus `tool_face`：32 方形、1px stroke、控件面 + 底缘强边；菜单贴
        // 触发钮右下展开（`Side::Below`），不是无面 ghost。
        let button = widgets::toolbar_icon_button(&p, "page-more", icons::MORE)
            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let items = this.page_more_items(&p, entity.clone());
                let host = this.menu_host.clone();
                // 状态筛选多选：子项 keep_open，点击后按最新 status_filter 重建
                // 勾选态与父项文案（Tauri `onSelect preventDefault` 同口径）。
                let rebuild_app = entity.clone();
                let rebuild = std::rc::Rc::new(
                    move |_window: &mut Window, cx: &mut App| -> Vec<OrbitMenuItem> {
                        let Some(app) = rebuild_app.upgrade() else {
                            return Vec::new();
                        };
                        app.update(cx, |app, _cx| app.page_more_items(&p, rebuild_app.clone()))
                    },
                );
                host.update(cx, |host, cx| {
                    host.open_with_rebuild(
                        crate::ui::menu::trigger_anchor_below_right(&trigger_bounds, window),
                        items,
                        rebuild,
                        window,
                        cx,
                    )
                });
            }));
        crate::ui::tooltip::trigger("tip-page-more", "更多", button, cx).into_any_element()
    }

    /// 「⋯」菜单项（每次打开按当前筛选/排序/模板重建）。
    pub(super) fn page_more_items(
        &self,
        p: &Palette,
        entity: WeakEntity<Self>,
    ) -> Vec<OrbitMenuItem> {
        let now = self.now_ms();
        let sort_key = self.prefs.sort_key;
        let hide_done = self.prefs.hide_done;
        let ascending = self.prefs.effective_sort_dir() == SortDir::Asc;
        let templates = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.templates.clone())
            .unwrap_or_default();
        let status_current = self.status_filter;
        let priority_current = self.priority_filter;
        let label_filter_name = self.snapshot.as_ref().and_then(|snapshot| {
            self.label_filter.and_then(|id| {
                snapshot
                    .labels
                    .iter()
                    .find(|label| label.id == id)
                    .map(|label| label.title.clone())
            })
        });

        let mut items = Vec::new();
        let triage = entity.clone();
        items.push(
            OrbitMenuItem::new("分诊收件箱")
                .icon(icons::INBOX, p.muted)
                .on_click(move |window, cx| {
                    let _ = triage.update(cx, |this, cx| this.open_triage(window, cx));
                }),
        );
        let weekly = entity.clone();
        items.push(
            OrbitMenuItem::new("周回顾")
                .icon(icons::CLOCK, p.muted)
                .on_click(move |window, cx| {
                    let _ = weekly.update(cx, |this, cx| this.open_weekly_review(window, cx));
                }),
        );
        let review = entity.clone();
        items.push(
            OrbitMenuItem::new("项目回顾")
                .icon("icons/folder-sync.svg", p.muted)
                .on_click(move |window, cx| {
                    let _ = review.update(cx, |this, cx| this.open_review(window, cx));
                }),
        );
        let plan = entity.clone();
        items.push(
            OrbitMenuItem::new("规划今天")
                .icon(icons::CALENDAR_CLOCK, p.muted)
                .on_click(move |window, cx| {
                    let _ = plan.update(cx, |this, cx| {
                        this.open_plan_day(now, window, cx);
                    });
                }),
        );

        items.push(OrbitMenuItem::separator());
        let save_filter = entity.clone();
        items.push(
            OrbitMenuItem::new("保存当前筛选器")
                .icon(icons::FILTER, p.muted)
                .on_click(move |window, cx| {
                    let _ = save_filter.update(cx, |this, cx| {
                        this.open_saved_filter(window, cx);
                    });
                }),
        );
        // Tauri `toolbar-menus.tsx:394-400`：菜单内命令面板入口（键位同 Ctrl+P）。
        let command = entity.clone();
        items.push(
            OrbitMenuItem::new("搜索或跳转")
                .icon(icons::SEARCH, p.muted)
                .hint("Ctrl+P")
                .on_click(move |window, cx| {
                    let _ = command.update(cx, |this, cx| this.open_command_palette(window, cx));
                }),
        );
        for template in &templates {
            let template_entity = entity.clone();
            let template_id = template.id;
            let template_name = template.name.clone();
            items.push(
                OrbitMenuItem::new(format!("模板：{template_name}"))
                    .icon("icons/copy-plus.svg", p.muted)
                    .on_click(move |window, cx| {
                        let _ = template_entity.update(cx, |this, cx| {
                            this.open_create_with_template(template_id, window, cx);
                        });
                    }),
            );
        }
        if !templates.is_empty() {
            items.push(OrbitMenuItem::separator());
        }

        let labels = entity.clone();
        let label_count = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.labels.len())
            .unwrap_or(0);
        let mut label_item = OrbitMenuItem::new("标签管理").icon(icons::TAG, p.muted);
        if label_count > 0 {
            // B16：行尾 detail 第二列（Argus menus.rs 计数位）。
            label_item = label_item.detail(label_count.to_string());
        }
        items.push(label_item.on_click(move |window, cx| {
            let _ = labels.update(cx, |this, cx| {
                this.open_label_manager(window, cx);
            });
        }));
        items.push(OrbitMenuItem::separator());

        for key in SortKey::ALL {
            let sort = entity.clone();
            items.push(
                OrbitMenuItem::new(key.label())
                    .icon(icons::SORT, p.muted)
                    .checked(key == sort_key)
                    .on_click(move |_window, cx| {
                        let _ = sort.update(cx, |this, cx| this.set_sort_key(key, cx));
                    }),
            );
        }
        // Tauri：手动拖拽顺序没有「方向」语义，该档整行隐藏（切换无效果）。
        if sort_key != SortKey::Manual {
            let direction = entity.clone();
            items.push(
                OrbitMenuItem::new(if ascending {
                    "排序方向：升序 → 降序"
                } else {
                    "排序方向：降序 → 升序"
                })
                .on_click(move |_window, cx| {
                    let _ = direction.update(cx, |this, cx| this.toggle_sort_dir(cx));
                }),
            );
        }

        let mut status_items = vec![
            OrbitMenuItem::new("不限")
                .checked(status_current == 0)
                .keep_open()
                .on_click({
                    let status = entity.clone();
                    move |_window, cx| {
                        let _ = status.update(cx, |this, cx| {
                            this.status_filter = 0;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }
                }),
        ];
        for value in 0..3u8 {
            let next = logic::toggle_status_filter(status_current, value);
            let status = entity.clone();
            status_items.push(
                OrbitMenuItem::new(status_label(value))
                    .checked(status_current & status_bit(value) != 0)
                    .keep_open()
                    .on_click(move |_window, cx| {
                        let _ = status.update(cx, |this, cx| {
                            this.status_filter = next;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }),
            );
        }
        items.push(
            OrbitMenuItem::new(format!("状态筛选：{}", status_filter_label(status_current)))
                .icon(icons::FILTER, p.muted)
                .children(status_items),
        );
        // 优先级筛选取值六档 + 不限：单选子菜单（Tauri 侧同口径），不再循环切换。
        let priority_text = match priority_current {
            Some(priority) => format!(
                "优先级筛选：{}",
                state::PRIORITY_LABELS
                    .get(priority as usize)
                    .copied()
                    .unwrap_or("无")
            ),
            None => "优先级筛选：不限".to_string(),
        };
        let mut priority_items = vec![
            OrbitMenuItem::new("不限")
                .checked(priority_current.is_none())
                .on_click({
                    let priority = entity.clone();
                    move |_window, cx| {
                        let _ = priority.update(cx, |this, cx| {
                            this.priority_filter = None;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }
                }),
        ];
        for value in 0..6i32 {
            let label = state::PRIORITY_LABELS
                .get(value as usize)
                .copied()
                .unwrap_or("无");
            let priority = entity.clone();
            priority_items.push(
                OrbitMenuItem::new(label)
                    .checked(priority_current == Some(value))
                    .on_click(move |_window, cx| {
                        let _ = priority.update(cx, |this, cx| {
                            this.priority_filter = Some(value);
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }),
            );
        }
        items.push(
            OrbitMenuItem::new(priority_text)
                .icon(icons::FILTER, p.muted)
                .children(priority_items),
        );
        if let Some(label_name) = label_filter_name {
            let label = entity.clone();
            items.push(
                OrbitMenuItem::new(format!("清除标签筛选：{label_name}")).on_click(
                    move |_window, cx| {
                        let _ = label.update(cx, |this, cx| {
                            this.label_filter = None;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    },
                ),
            );
        }
        items.push(OrbitMenuItem::separator());
        let hidden = entity;
        // Tauri `hideDoneDisabled`：完成历史/计划内按定义就带已完成语义；状态
        // 筛选已勾选「已完成」时同样禁用（否则勾选后列表会直接清空）。
        let hide_done_disabled = matches!(
            self.selection.quick_view(),
            Some(QuickView::Done) | Some(QuickView::Planned)
        ) || self.status_filter & (1 << 2) != 0;
        items.push(
            OrbitMenuItem::new("隐藏已完成")
                .icon(icons::CIRCLE_CHECK, p.muted)
                .checked(hide_done)
                .disabled(hide_done_disabled)
                .on_click(move |_window, cx| {
                    let _ = hidden.update(cx, |this, cx| this.toggle_hide_done(cx));
                }),
        );
        items
    }

    pub(super) fn status_bar(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current(cx);
        let (total, undone, done, today) = self
            .snapshot
            .as_ref()
            .map(|snapshot| (snapshot.all, snapshot.undone, snapshot.done, snapshot.today))
            .unwrap_or((0, 0, 0, 0));

        let mut left = div().flex().items_center().gap(px(SPACE_XXL));
        // Argus 版本徽标：20 高胶囊、1px stroke、点击进「关于 · 更新日志」，
        // 悬停显示完整版本/构建提示，右键复制版本号。
        let version_tip = format!("版本 v{VERSION}\n{}", crate::about_data::TECH_STACK_LABEL);
        let version_badge = div()
            .id("version-badge")
            .flex()
            .items_center()
            .justify_center()
            .h(px(20.))
            .my(px(-2.))
            .px(px(8.))
            .border_1()
            .border_color(p.stroke)
            .rounded(px(RADIUS_PILL))
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(|style| style.bg(p.hover).text_color(p.ink))
            .active(|style| style.bg(p.press))
            .aria_label("版本与更新日志")
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.about_tab = AboutTab::Changelog;
                this.switch_page(Page::About, cx);
            }))
            .on_mouse_down(MouseButton::Right, |_, _, cx| {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(format!("v{VERSION}")));
                cx.stop_propagation();
            })
            .child(format!("v{VERSION}"));
        left = left.child(crate::ui::tooltip::trigger(
            "tip-version-badge",
            version_tip,
            version_badge,
            cx,
        ));
        left = left
            .child(shell::status_figure(&p, "任务", total.to_string()))
            .child(shell::status_figure(&p, "未完成", undone.to_string()))
            .child(shell::status_figure(&p, "已完成", done.to_string()))
            .child(shell::status_figure(&p, "今日", today.to_string()));
        if self.trash_loaded {
            left = left.child(shell::status_figure(
                &p,
                "回收站",
                self.trash.len().to_string(),
            ));
        }

        let right = div()
            .flex()
            .items_center()
            .gap(px(SPACE_XXL))
            .child(shell::status_item(&p, "本地优先 · 无遥测"))
            .child(shell::status_item(
                &p,
                if self.dark { "深色" } else { "浅色" },
            ))
            .child(shell::status_badge(
                &p,
                if self.encrypted {
                    "SQLCipher 加密"
                } else {
                    "SQLite 明文"
                },
                self.encrypted,
            ));

        div()
            .h(theme::status_height())
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px(px(16.))
            .pt(px(6.))
            .pb(px(8.))
            .bg(p.background)
            .child(left)
            .child(right)
    }
}
