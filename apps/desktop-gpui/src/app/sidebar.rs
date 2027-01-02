//! 壳层侧栏：视图 / 项目树 / 归档项目 / rail 折叠。
//!
//! 拆自 `app.rs`（R5 模块化第一步）：只搬运渲染，状态与写路径仍由 `OrbitApp` 持有。

use super::*;

impl OrbitApp {
    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let counts = self.quick_counts();
        let mut children: Vec<AnyElement> = Vec::new();
        let mut view_header = shell::nav_section(&p, "视图");
        view_header = view_header.child(
            widgets::icon_button(
                &p,
                "sidebar-collapse",
                "icons/panel-left-close.svg",
                22.,
                false,
            )
            .aria_label("收起 / 展开侧栏")
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_sidebar(cx))),
        );
        children.push(view_header.into_any_element());

        for (index, view) in QuickView::ALL.iter().enumerate() {
            let selected = self.selection == Selection::QuickView(*view);
            children.push(
                shell::nav_row(
                    &p,
                    ("quick-view", index),
                    view.icon(),
                    view.label(),
                    // Tauri 侧栏同口径：0 不渲染徽标（不再显示「0」）。
                    (counts[index] > 0).then_some(counts[index]),
                    selected,
                    None,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.select_quick_view(*view, cx);
                }))
                .into_any_element(),
            );
        }

        // 项目回顾入口：待回顾项目数即徽标（Tauri 侧栏「回顾」同口径）。
        let review_due = self.review_due_count();
        children.push(
            shell::nav_row(
                &p,
                "nav-review",
                "icons/folder-sync.svg",
                "回顾",
                (review_due > 0).then_some(review_due),
                false,
                None,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_review(window, cx)))
            .into_any_element(),
        );

        // 保存筛选器：条件损坏的条目保留可见（不能静默消失），点击给出提示。
        let saved_filters = self.parsed_saved_filters();
        if !saved_filters.is_empty() {
            let mut filter_header = shell::nav_section(&p, "筛选器");
            filter_header = filter_header.child(
                widgets::icon_button(&p, "new-saved-filter", icons::PLUS, 22., false)
                    .aria_label("保存当前筛选")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_saved_filter(window, cx);
                    })),
            );
            children.push(filter_header.into_any_element());
            for (id, name, conditions) in saved_filters.iter().cloned() {
                // F18：侧栏行内删除确认（不跳外部弹窗）。
                if self.filter_delete_confirm == Some(id) {
                    let confirm_id = id;
                    children.push(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(SPACE_XS))
                            .px(px(SPACE_SM))
                            .py(px(4.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.danger)
                                    .child(SharedString::from(format!("删除「{name}」？"))),
                            )
                            .child(
                                widgets::button_small(
                                    &p,
                                    "filter-delete-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.filter_delete_confirm = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button_small(
                                    &p,
                                    "filter-delete-confirm",
                                    "删除",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.delete_saved_filter(confirm_id, cx)
                                    },
                                )),
                            )
                            .into_any_element(),
                    );
                    continue;
                }
                let active = self
                    .active_filter
                    .as_ref()
                    .is_some_and(|(active_id, _, _)| *active_id == id);
                let broken = conditions.is_none();
                let label = if broken {
                    format!("{name}（条件损坏）")
                } else {
                    name.clone()
                };
                let click_conditions = conditions.clone();
                let click_name = name.clone();
                let menu_conditions = conditions.clone();
                let menu_name = name.clone();
                children.push(
                    shell::nav_row(
                        &p,
                        ("saved-filter", id as usize),
                        icons::FILTER,
                        label,
                        None,
                        active,
                        None,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        let Some(conditions) = click_conditions.clone() else {
                            this.notice = Some(
                                format!("筛选器「{click_name}」的条件无法解析，请重新保存").into(),
                            );
                            cx.notify();
                            return;
                        };
                        this.apply_saved_filter(id, click_name.clone(), conditions, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.open_filter_menu(
                                id,
                                menu_name.clone(),
                                menu_conditions.clone(),
                                event.position,
                                window,
                                cx,
                            );
                            cx.stop_propagation();
                        }),
                    )
                    .into_any_element(),
                );
            }
        }

        let mut project_header = shell::nav_section(&p, "项目");
        project_header = project_header.child(
            widgets::icon_button(&p, "new-project", icons::PLUS, 22., self.show_new_project)
                .aria_label("新建项目")
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.show_new_project = !this.show_new_project;
                    if this.show_new_project {
                        let handle = this.new_project.read(cx).focus_handle(cx);
                        window.focus(&handle, cx);
                    }
                    cx.notify();
                })),
        );
        children.push(project_header.into_any_element());

        // 项目树：parent_uuid 嵌套（防环/孤儿回落由 project_tree 纯函数兜底），
        // 折叠集合按项目本地 id 存；展平结果按 (快照, 折叠集) 缓存。
        // 「未分组」是与项目同序列的虚拟项（Tauri `UNGROUPED_ID` 同口径）：
        // 位置 = 前驱项目 id（None = 最前），可拖拽重排。
        let project_rows = self.sidebar_project_rows();
        let visible_project_ids: Vec<i64> = project_rows
            .iter()
            .map(|(project, ..)| project.id)
            .collect();
        let ungrouped_index =
            crate::logic::ungrouped_insert_index(&visible_project_ids, self.prefs.ungrouped_after);
        for (index, (project, depth, has_children, expanded)) in project_rows.iter().enumerate() {
            if index == ungrouped_index {
                children.push(self.ungrouped_row(&p, cx));
            }
            children.push(self.project_tree_row(&p, project, *depth, *has_children, *expanded, cx));
        }
        if ungrouped_index >= project_rows.len() {
            children.push(self.ungrouped_row(&p, cx));
        }

        if self.show_new_project {
            children.push(
                div()
                    .id("new-project-input")
                    .mx(px(theme::NAV_INSET))
                    .my(px(4.))
                    .h(px(32.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.accent)
                    .bg(p.control)
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    // Esc = 取消（清空草稿并收起行），与 Tauri `project-sidebar.tsx`
                    // 一致；此前误接成提交，按 Esc 会直接建项目。
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key.as_str() == "escape" {
                            this.new_project
                                .update(cx, |state, cx| state.set_value("", window, cx));
                            this.show_new_project = false;
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        crate::ui::field::input(&self.new_project)
                            .appearance(false)
                            .bordered(false)
                            .accessibility_id("new-project-input")
                            .aria_label("新项目名称"),
                    )
                    .into_any_element(),
            );
        }

        // 已归档项目（Tauri `project-sidebar.tsx` 同款）：仅非空时渲染；
        // 默认收起，展开后行可选中读任务，行尾/右键可恢复。
        let archived: &[TodoProject] = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.archived_projects.as_slice())
            .unwrap_or_default();
        if !archived.is_empty() {
            let open = self.archived_open;
            children.push(
                div()
                    .id("archived-toggle")
                    .flex_shrink_0()
                    .mx(px(theme::NAV_INSET))
                    .mt(px(4.))
                    .h(px(28.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_menu()))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.archived_open = !this.archived_open;
                        cx.notify();
                    }))
                    .child(widgets::icon(icons::ARCHIVE, 14., p.muted))
                    .child("已归档")
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(archived.len().to_string()),
                    )
                    .child(widgets::icon(
                        if open {
                            icons::CHEVRON_DOWN
                        } else {
                            icons::CHEVRON_RIGHT
                        },
                        12.,
                        p.faint,
                    ))
                    .into_any_element(),
            );
            if open {
                for project in archived {
                    children.push(self.archived_project_row(&p, project, cx));
                }
            }
        }

        // 侧栏页脚（Arke `sidebar/foot.rs`）：底部一行 32×32 纯图标钮，
        // 左组依次为设置 / 关于 / 统计，右端对齐回收站；每枚均带悬停提示。
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .px(px(theme::NAV_INSET))
            .pt(px(SPACE_XS))
            // 底边与纸面底边对齐（Arke 口径：纸面外留白即页脚底距）。
            .pb(theme::paper_gap())
            .child(crate::ui::tooltip::trigger(
                "tip-nav-settings",
                "设置",
                shell::nav_foot_button(
                    &p,
                    "nav-settings",
                    icons::SETTINGS,
                    "设置",
                    self.page == Page::Settings,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::Settings, cx);
                })),
                cx,
            ))
            .child(crate::ui::tooltip::trigger(
                "tip-nav-about",
                "关于",
                shell::nav_foot_button(
                    &p,
                    "nav-about",
                    icons::INFO,
                    "关于",
                    self.page == Page::About,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::About, cx);
                })),
                cx,
            ))
            .child(crate::ui::tooltip::trigger(
                "tip-nav-stats",
                "统计",
                shell::nav_foot_button(
                    &p,
                    "nav-stats",
                    "icons/chart-column.svg",
                    "统计",
                    self.page == Page::Stats,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::Stats, cx);
                })),
                cx,
            ))
            .child(div().flex_1())
            .child(crate::ui::tooltip::trigger(
                "tip-nav-trash",
                "回收站",
                shell::nav_foot_button(
                    &p,
                    "nav-trash",
                    icons::TRASH,
                    "回收站",
                    self.page == Page::Trash,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::Trash, cx);
                })),
                cx,
            ));

        // 侧栏滚动条：内容溢出时才出现（Argus layout.rs 滚动时给右内边距让位）。
        let sidebar_scrollable = f32::from(self.sidebar_scroll.max_offset().y) > 0.5;
        // 滚轮命中只通知侧栏视图自身（不显式 notify 宿主）：宿主观察者不触发，
        // 工具栏/页头等同级缓存子树在侧栏滚动帧保持命中。
        let scroll_target = self
            .sidebar_view
            .as_ref()
            .map(|view| view.entity_id())
            .unwrap_or_else(|| cx.entity().entity_id());
        // 侧栏直接铺在窗口 frame 色上（Arke 口径）：无外层卡片、无外边距，
        // 导航行自带左右 8 内缩；选中态走中性纸面填充 + hairline。
        div()
            .relative()
            .w(px(self.sidebar_width))
            .h_full()
            .flex()
            .flex_col()
            .on_prepaint(|bounds, _window, _cx| shell::record_nav_container_top(bounds))
            .child(
                // 必须是 flex 列容器：R69 去掉外层 `widgets::card`（自带 flex/flex_col）
                // 后这里漏了 `.flex().flex_col()`，内层 flex_1 失效 → 列表高度随内容
                // 撑开、max_offset 恒 0，滚轮滑不动（2026-12-27 修复）。
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .child(crate::ui::scrollbar::wheel_instant(
                                &self.sidebar_scroll,
                                &self.sidebar_scroll,
                                scroll_target,
                            ))
                            .child(
                                div()
                                    .h_full()
                                    .w_full()
                                    .id("sidebar-scroll")
                                    .overflow_y_scroll()
                                    .track_scroll(&self.sidebar_scroll)
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .pt(px(SPACE_SM))
                                    .pb(px(SPACE_XS))
                                    .when(sidebar_scrollable, |list| {
                                        list.pr(px(crate::ui::scrollbar::SIZE))
                                    })
                                    .children(children),
                            )
                            .child(crate::ui::scrollbar::scrollbar(
                                "sidebar-scrollbar",
                                &self.sidebar_scroll,
                                p.dark,
                            )),
                    )
                    .child(footer),
            )
            .into_any_element()
    }

    /// 「未分组」虚拟项：与项目同序列渲染，可拖拽重排（前驱项目 id 落盘）。
    fn ungrouped_row(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let ungrouped = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.ungrouped_undone)
            .unwrap_or(0);
        let selected = self.selection == Selection::Ungrouped;
        let palette = *p;
        let mut row = shell::nav_row(
            p,
            "nav-ungrouped",
            "icons/inbox.svg",
            "未分组",
            None,
            selected,
            None,
        )
        .group("nav-ungrouped-group")
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.selection = Selection::Ungrouped;
            this.remember_selection();
            this.active_filter = None;
            this.page = Page::Todo;
            this.dismiss_details(cx);
            this.sync_views(cx);
            cx.notify();
        }))
        .on_drag(UngroupedDrag, move |_, _, _, cx| {
            cx.new(|_| CalendarDragPreview {
                title: "未分组".to_string(),
            })
        });
        if let Some(hover) = self.ungrouped_drag_hover {
            row = row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(2.))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(p.accent)
                    .when(hover.above, |style| style.top(px(0.)))
                    .when(!hover.above, |style| style.bottom(px(0.))),
            );
        }
        if ungrouped > 0 {
            row = row.child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if selected {
                        palette.accent.opacity(0.78)
                    } else {
                        palette.faint
                    })
                    // 悬停时让位给分诊钮（Tauri `SortableUngroupedRow` 同口径：按钮不占常态行宽）。
                    .group_hover("nav-ungrouped-group", |style| style.opacity(0.))
                    .child(ungrouped.to_string()),
            );
        }
        row.child(crate::ui::tooltip::trigger_styled(
            "nav-ungrouped-triage-tip",
            "分诊未分组（逐条决定归属）",
            None,
            |wrap| {
                wrap.absolute()
                    .right(px(12.))
                    .top(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .opacity(0.)
                    .group_hover("nav-ungrouped-group", |style| style.opacity(1.))
            },
            div()
                .id("nav-ungrouped-triage")
                .flex()
                .items_center()
                .justify_center()
                .size_full()
                .rounded(px(crate::theme::radius_control()))
                .role(Role::Button)
                .aria_label("分诊未分组")
                .cursor_pointer()
                .when(selected, |button| button.text_color(palette.accent))
                .hover(move |style| {
                    style.bg(if selected {
                        palette.accent.opacity(0.10)
                    } else {
                        palette.hover_strong
                    })
                })
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_triage(window, cx);
                }))
                .child(widgets::icon(
                    "icons/inbox.svg",
                    14.,
                    if selected {
                        palette.accent
                    } else {
                        palette.muted
                    },
                )),
            cx,
        ))
        .into_any_element()
    }

    /// 侧栏项目行（项目树）：深度缩进 + 折叠箭头 + 项目色文件夹 + 未完成计数。
    /// 选中项目视图（行点击与键盘 Enter/Space 共用）。
    fn activate_project(&mut self, id: i64, cx: &mut Context<Self>) {
        self.selection = Selection::Project(id);
        self.remember_selection();
        self.active_filter = None;
        self.page = Page::Todo;
        self.dismiss_details(cx);
        self.sync_views(cx);
        cx.notify();
    }

    /// 折叠/展开项目子项（箭头点击与键盘 Enter/Space 共用）。
    fn toggle_project_collapsed(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.collapsed_projects.contains(&id) {
            self.collapsed_projects.remove(&id);
        } else {
            self.collapsed_projects.insert(id);
        }
        self.persist_collapsible_state();
        cx.notify();
    }

    fn project_tree_row(
        &self,
        p: &Palette,
        project: &TodoProject,
        depth: usize,
        has_children: bool,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = project.id;
        let selected = self.selection == Selection::Project(id);
        let color = project_color(&project.hex_color);
        // 父项目计数含全部后代（与列表聚合同口径）；N4 快照期已预算，行内 O(1)。
        let count = self.project_undone_total(id);
        // 待回顾角标：到期集合按 (snapshot_rev, 今天) 缓存，行内 O(1) 查。
        let review_due = self.review_due_projects().contains(&id);
        let fg = if selected { p.accent } else { p.ink };

        let mut row = div()
            .id(("project", id as usize))
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .h(px(30.))
            .mx(px(theme::NAV_INSET))
            .pl(px(6. + depth as f32 * 16.))
            .pr(px(8.))
            .rounded(px(crate::theme::radius_control()))
            .bg(if selected {
                p.accent_soft()
            } else {
                p.hover.opacity(0.)
            })
            .text_color(fg)
            .text_size(crate::theme::font(FONT_SM))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "项目 {}，{} 项未完成",
                project.title, count
            )))
            .aria_selected(selected)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
            .hover(move |style| {
                style
                    .bg(if selected { p.accent_soft() } else { p.hover })
                    .text_color(if selected { p.accent } else { p.ink })
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.activate_project(id, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    this.activate_project(id, cx);
                }
            }));

        if selected {
            // R87：项目行选中底色 120ms 淡入（与 nav_row R81 / 日历选中日 R82 同源；
            // 减弱动效 duration=0 直接落位）。覆盖层以侧栏底色从实心淡出，终帧 opacity=0
            // → 静态像素与旧版一致。
            let fade_ms = motion::duration(std::time::Duration::from_millis(120));
            let cover = p.background;
            row = row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .rounded(px(crate::theme::radius_control()))
                    .bg(cover)
                    .with_animation(
                        ElementId::Name(format!("project-row-hl-{id}").into()),
                        Animation::new(fade_ms),
                        |el, delta| el.opacity(1. - delta),
                    ),
            );
        }

        if has_children {
            row = row.child(
                div()
                    .id(("project-toggle", id as usize))
                    // 24×24 热区（图标仍 12px）：原 16×16 命中面过小。
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(crate::theme::radius_control()))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{}子项目 {}",
                        if expanded { "折叠" } else { "展开" },
                        project.title
                    )))
                    .aria_expanded(expanded)
                    .tab_index(0)
                    .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
                    .hover(move |style| style.bg(p.hover_strong))
                    .text_color(if selected { p.accent } else { p.faint })
                    .child(widgets::glyph(
                        if expanded {
                            icons::CHEVRON_DOWN
                        } else {
                            icons::CHEVRON_RIGHT
                        },
                        12.,
                    ))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.toggle_project_collapsed(id, cx);
                        }
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        // 折叠箭头只切展开态，不触发整行的「选中项目」。
                        cx.stop_propagation();
                        this.toggle_project_collapsed(id, cx);
                    })),
            );
        } else {
            row = row.child(div().w(px(16.)));
        }

        row = row
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(22.))
                    .rounded(px(crate::theme::radius_control()))
                    .bg(if selected {
                        p.accent.opacity(0.10)
                    } else {
                        p.on_card(p.hover)
                    })
                    .child(widgets::icon(
                        icons::FOLDER,
                        14.,
                        if selected { p.accent } else { color },
                    )),
            )
            .child(crate::ui::tooltip::trigger_styled(
                ("project-title-tip", id as usize),
                SharedString::from(format!("{} · {} 项未完成", project.title, count)),
                None,
                |inner| inner.flex_1().min_w_0(),
                div().min_w_0().truncate().child(project.title.clone()),
                cx,
            ));
        if review_due {
            row = row.child(
                div()
                    .id(("review-dot", id as usize))
                    // 20×20 热区包 6px 圆点（原 6px 命中面几乎不可点）。
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(crate::theme::radius_control()))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("{} 待回顾", project.title)))
                    .tab_index(0)
                    .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
                    .hover(move |style| style.bg(p.hover_strong))
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(6.))
                            .rounded(px(crate::theme::radius_pill()))
                            .bg(p.accent),
                    )
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.open_review(window, cx);
                        }
                    }))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_review(window, cx);
                    })),
            );
        }
        if count > 0 {
            // R89：项目行计数变更 160ms 淡入（与 nav_row 同源；减弱动效直接落位）。
            let settle_ms = motion::duration(std::time::Duration::from_millis(160));
            let settle_id = ElementId::Name(format!("project-count-{id}-{count}").into());
            row = row.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if selected {
                        p.accent.opacity(0.78)
                    } else {
                        p.faint
                    })
                    .with_animation(settle_id, Animation::new(settle_ms), |el, delta| {
                        el.opacity(0.35 + 0.65 * delta)
                    })
                    .child(count.to_string()),
            );
        }

        // C5：选中条由侧栏外层共享指示条绘制；项目行登记自己的实测位置。
        let bounds_key = format!("project-{id}");
        row =
            row.on_prepaint(move |bounds, _window, _cx| shell::record_nav_row(&bounds_key, bounds));

        let entity = cx.entity().downgrade();
        let project_title = project.title.clone();
        let project_for_edit = project.clone();
        // R1：项目拖拽。横移量按「当前指针 x - 按下时 x」计算，落点行即目标；
        // 嵌套/提升/重排三态由 `plan_project_drop` 纯函数判定（预览与落库同源）。
        let drag_entity = cx.entity().downgrade();
        let drag_title = project.title.clone();
        row = row
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, _cx| {
                    this.project_drag_origin_x = Some(event.position.x.into());
                    this.project_drag_hover = None;
                    this.project_drag_delta_x = 0.;
                }),
            )
            .on_drag(
                ProjectDrag {
                    project_id: id,
                    title: drag_title,
                },
                move |drag, _, _, cx| {
                    let title = drag.title.clone();
                    cx.new(move |_| CalendarDragPreview { title })
                },
            )
            .on_drag_move::<ProjectDrag>({
                let hover_entity = drag_entity.clone();
                move |event: &DragMoveEvent<ProjectDrag>, _window, cx| {
                    let active = event.drag(cx).project_id;
                    let bounds = event.bounds;
                    let above = event.event.position.y < bounds.origin.y + bounds.size.height / 2.;
                    let _ = hover_entity.update(cx, |this, _cx| {
                        let x: f32 = event.event.position.x.into();
                        let origin = this.project_drag_origin_x.unwrap_or(x);
                        let delta = x - origin;
                        this.project_drag_delta_x = delta;
                        let kind = this
                            .snapshot
                            .as_ref()
                            .and_then(|snapshot| {
                                crate::project_tree::plan_project_drop(
                                    &snapshot.projects,
                                    active,
                                    id,
                                    delta,
                                )
                            })
                            .map(|plan| plan.kind)
                            .unwrap_or(crate::project_tree::ProjectDropKind::Reorder);
                        let hover = ProjectDragHover {
                            over_id: id,
                            kind,
                            above,
                        };
                        if this.project_drag_hover != Some(hover) {
                            this.project_drag_hover = Some(hover);
                            _cx.notify();
                        }
                    });
                }
            })
            .on_drop({
                let drop_entity = drag_entity.clone();
                move |drag: &ProjectDrag, _window, cx| {
                    let active = drag.project_id;
                    let _ = drop_entity.update(cx, |this, cx| {
                        let delta = this.project_drag_delta_x;
                        this.project_drag_hover = None;
                        this.project_drag_origin_x = None;
                        this.project_drag_delta_x = 0.;
                        this.drop_project(active, id, delta, cx);
                    });
                }
            })
            .on_drag_move::<UngroupedDrag>({
                let hover_entity = drag_entity.clone();
                move |event: &DragMoveEvent<UngroupedDrag>, _window, cx| {
                    let bounds = event.bounds;
                    let above = event.event.position.y < bounds.origin.y + bounds.size.height / 2.;
                    let _ = hover_entity.update(cx, |this, cx| {
                        let hover = UngroupedDragHover { over_id: id, above };
                        if this.ungrouped_drag_hover != Some(hover) {
                            this.ungrouped_drag_hover = Some(hover);
                            cx.notify();
                        }
                    });
                }
            })
            .on_drop::<UngroupedDrag>({
                let drop_entity = drag_entity.clone();
                move |_drag: &UngroupedDrag, _window, cx| {
                    let _ = drop_entity.update(cx, |this, cx| {
                        let hover = this.ungrouped_drag_hover;
                        this.ungrouped_drag_hover = None;
                        if let Some(hover) = hover.filter(|hover| hover.over_id == id) {
                            this.drop_ungrouped(id, hover.above, cx);
                        }
                    });
                }
            });
        if let Some(hover) = self.project_drag_hover.filter(|hover| hover.over_id == id) {
            row = match hover.kind {
                crate::project_tree::ProjectDropKind::Nest => {
                    row.bg(p.accent_soft()).border_1().border_color(p.accent)
                }
                crate::project_tree::ProjectDropKind::Outdent => row.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(3.))
                        .bottom(px(3.))
                        .w(px(3.))
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(p.accent),
                ),
                crate::project_tree::ProjectDropKind::Reorder => row.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .right(px(0.))
                        .h(px(2.))
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(p.accent)
                        .when(hover.above, |style| style.top(px(0.)))
                        .when(!hover.above, |style| style.bottom(px(0.))),
                ),
            };
        }
        if let Some(hover) = self
            .ungrouped_drag_hover
            .filter(|hover| hover.over_id == id)
        {
            row = row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(2.))
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(p.accent)
                    .when(hover.above, |style| style.top(px(0.)))
                    .when(!hover.above, |style| style.bottom(px(0.))),
            );
        }
        row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                let mut menu = MenuItems::default();
                let edit = entity.clone();
                let edit_target = project_for_edit.clone();
                menu = menu.item(OrbitMenuItem::new("编辑项目…").on_click(move |window, cx| {
                    let _ = edit.update(cx, |this, cx| {
                        this.open_project_edit(&edit_target, window, cx)
                    });
                }));
                // 归档可逆但会移出当前列表：菜单内联二级确认（保持菜单展开，
                // 不先收菜单再弹外部小窗），确认后若正在看该项目则跳走。
                let open_project = entity.clone();
                menu = menu.item(OrbitMenuItem::new("归档项目").children(vec![
                    OrbitMenuItem::new("确认归档").on_click(move |_window, cx| {
                        let _ =
                            open_project.update(cx, |this, cx| this.archive_project(id, true, cx));
                    }),
                ]));
                menu = menu.separator();
                let delete = entity.clone();
                let label = format!("删除「{project_title}」");
                menu = menu.item(
                    OrbitMenuItem::new(label)
                        .danger()
                        .on_click(move |window, cx| {
                            let _ = delete
                                .update(cx, |this, cx| this.request_delete_project(id, window, cx));
                        }),
                );
                this.open_menu_at(
                    MenuAnchor::Point(event.position),
                    menu.into_vec(),
                    window,
                    cx,
                );
                cx.stop_propagation();
            }),
        );
        // R4 FLIP：项目拖拽落位后，行从旧 Y 滑到新 Y（相对 top 偏移；官方 GPUI
        // 无绘制期变换，动画期命中区跟随绘制位置，边界见 docs/20）。
        let now = std::time::Instant::now();
        let offset = self.project_flip.offset(&id.to_string(), now);
        if offset.abs() > 0.01 {
            let key = self
                .project_flip_generation
                .wrapping_mul(1_000_003)
                .wrapping_add(id as u64);
            return row
                .with_animation(
                    ("project-flip-settle", key),
                    Animation::new(motion::duration(std::time::Duration::from_millis(220)))
                        .with_easing(motion::ease_out()),
                    move |row, progress| row.top(px(offset * (1.0 - progress))),
                )
                .into_any_element();
        }
        row.into_any_element()
    }

    /// 已归档项目行：与项目行同版式（缩进一档），行尾常驻「恢复」图标。
    ///
    /// 归档区的行不参与项目树拖拽与折叠；点击只切选中态读任务。
    fn archived_project_row(
        &self,
        p: &Palette,
        project: &TodoProject,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = project.id;
        let selected = self.selection == Selection::Project(id);
        let color = project_color(&project.hex_color);
        let title = project.title.clone();
        let confirming = self.pending_restore_project == Some(id);
        let entity = cx.entity().downgrade();
        let mut row = div()
            .id(("archived-project", id as usize))
            .flex_shrink_0()
            .mx(px(theme::NAV_INSET))
            .h(px(30.))
            // 确认态左侧不留 22px 图标位，给「恢复？」+ 取消/确认钮让出宽度。
            .pl(px(if confirming { 10. } else { 22. }))
            .pr(px(4.))
            .rounded(px(crate::theme::radius_control()))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(SharedString::from(format!("已归档项目 {}", project.title)))
            .aria_selected(selected)
            .tab_index(0)
            .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
            .when(selected, |style| style.bg(p.accent_soft()))
            .hover(move |style| {
                style
                    .bg(if selected { p.accent_soft() } else { p.hover })
                    .text_color(if selected { p.accent } else { p.ink })
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.activate_project(id, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    this.activate_project(id, cx);
                }
            }));
        if !confirming {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(22.))
                    .rounded(px(crate::theme::radius_control()))
                    .bg(if selected {
                        p.accent.opacity(0.10)
                    } else {
                        p.on_card(p.hover)
                    })
                    .child(widgets::icon(
                        icons::FOLDER,
                        14.,
                        if selected { p.accent } else { color },
                    )),
            );
        }
        row = row.child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(if selected { p.accent } else { p.muted })
                .child(if confirming {
                    "恢复？".to_string()
                } else {
                    title.clone()
                }),
        );
        if confirming {
            // 取消归档是改变项目可见性的操作：与 Tauri ConfirmPopover 同语义，
            // 先出「确认恢复 / 取消」，不一点就恢复。
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        widgets::button_small(
                            &p,
                            ("archived-confirm", id as usize),
                            "确认恢复",
                            ButtonKind::Primary,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.pending_restore_project = None;
                                this.archive_project(id, false, cx);
                            },
                        )),
                    )
                    .child(
                        widgets::button_small(
                            &p,
                            ("archived-cancel", id as usize),
                            "取消",
                            ButtonKind::Ghost,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.pending_restore_project = None;
                                cx.notify();
                            },
                        )),
                    ),
            );
        } else {
            row = row.child(
                widgets::icon_button(
                    &p,
                    ("archived-restore", id as usize),
                    icons::ARCHIVE_RESTORE,
                    22.,
                    false,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    cx.stop_propagation();
                    this.pending_restore_project = Some(id);
                    cx.notify();
                })),
            );
        }
        row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                let restore = entity.clone();
                let mut menu = MenuItems::default();
                menu = menu.item(OrbitMenuItem::new("恢复项目").on_click(move |_window, cx| {
                    let _ = restore.update(cx, |this, cx| this.archive_project(id, false, cx));
                }));
                this.open_menu_at(
                    MenuAnchor::Point(event.position),
                    menu.into_vec(),
                    window,
                    cx,
                );
                cx.stop_propagation();
            }),
        )
        .into_any_element()
    }

    pub(super) fn sidebar_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let mut children: Vec<AnyElement> = Vec::new();
        for (index, view) in QuickView::ALL.iter().enumerate() {
            let selected = self.selection == Selection::QuickView(*view);
            let button = widgets::rail_item(&p, ("rail-view", index), view.icon(), selected)
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.selection = Selection::QuickView(*view);
                    this.remember_selection();
                    this.page = Page::Todo;
                    this.sync_views(cx);
                    cx.notify();
                }));
            children.push(
                div()
                    .flex_shrink_0()
                    .my(px(2.))
                    // Argus 侧导航每项带页面名 tooltip（折叠态只剩图标）。
                    .child(crate::ui::tooltip::trigger(
                        ("rail-tip-view", index),
                        view.label(),
                        button,
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        // A18：折叠条补未分组 / 保存筛选器 / 项目直达（Tauri rail 同口径）。
        if let Some(snapshot) = self.snapshot.as_ref() {
            if snapshot.ungrouped_undone > 0 {
                let button = widgets::rail_item(
                    &p,
                    "rail-ungrouped",
                    icons::INBOX,
                    self.selection == Selection::Ungrouped,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.selection = Selection::Ungrouped;
                    this.remember_selection();
                    this.active_filter = None;
                    this.page = Page::Todo;
                    this.sync_views(cx);
                    cx.notify();
                }));
                children.push(
                    div()
                        .flex_shrink_0()
                        .my(px(2.))
                        .child(crate::ui::tooltip::trigger(
                            "rail-tip-ungrouped",
                            format!("未分组 · {}", snapshot.ungrouped_undone),
                            button,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
            // 保存当前筛选：与侧栏展开态同名同动作（Tauri rail 同口径）。
            let save_filter = widgets::rail_item(&p, "rail-save-filter", icons::PLUS, false)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_saved_filter(window, cx);
                }));
            children.push(
                div()
                    .flex_shrink_0()
                    .my(px(2.))
                    .child(crate::ui::tooltip::trigger(
                        "rail-tip-save-filter",
                        "保存当前筛选",
                        save_filter,
                        cx,
                    ))
                    .into_any_element(),
            );
            for (id, name, conditions) in self.parsed_saved_filters().iter().cloned() {
                let active = self
                    .active_filter
                    .as_ref()
                    .is_some_and(|(active_id, _, _)| *active_id == id);
                let tip_name = name.clone();
                let button =
                    widgets::rail_item(&p, ("rail-filter", id as usize), icons::FILTER, active)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let Some(conditions) = conditions.clone() else {
                                this.notice = Some(
                                    format!("筛选器「{name}」的条件无法解析，请重新保存").into(),
                                );
                                cx.notify();
                                return;
                            };
                            this.apply_saved_filter(id, name.clone(), conditions, cx);
                        }));
                children.push(
                    div()
                        .flex_shrink_0()
                        .my(px(2.))
                        .child(crate::ui::tooltip::trigger(
                            ("rail-tip-filter", id as usize),
                            tip_name,
                            button,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
            for project in &snapshot.projects {
                let id = project.id;
                let title = project.title.clone();
                let color = project_color(&project.hex_color);
                let count = snapshot.project_undone.get(&id).copied().unwrap_or(0);
                let selected = self.selection == Selection::Project(id);
                let button =
                    widgets::rail_item(&p, ("rail-project", id as usize), icons::FOLDER, selected)
                        .text_color(color)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.selection = Selection::Project(id);
                            this.remember_selection();
                            this.active_filter = None;
                            this.page = Page::Todo;
                            this.dismiss_details(cx);
                            this.sync_views(cx);
                            cx.notify();
                        }));
                children.push(
                    div()
                        .flex_shrink_0()
                        .my(px(2.))
                        .child(crate::ui::tooltip::trigger(
                            ("rail-tip-project", id as usize),
                            format!("{title} · {count}"),
                            button,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
        }

        // 折叠条常驻入口：项目（展开侧栏）/ 回收站 / 统计 / 回顾（Tauri 折叠条同组）。
        for (id, icon, tip, action) in [
            (
                "rail-projects",
                "icons/folder.svg",
                "项目",
                RailAction::Expand,
            ),
            ("rail-trash", icons::TRASH, "回收站", RailAction::Trash),
            (
                "rail-stats",
                "icons/chart-column.svg",
                "统计",
                RailAction::Stats,
            ),
            (
                "rail-review",
                "icons/folder-sync.svg",
                "回顾",
                RailAction::Review,
            ),
        ] {
            children.push(
                div()
                    .flex_shrink_0()
                    .my(px(2.))
                    .child(crate::ui::tooltip::trigger(
                        id,
                        tip,
                        widgets::rail_item(&p, id, icon, false).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| match action {
                                RailAction::Expand => this.toggle_sidebar(cx),
                                // 统一走 switch_page：回收站懒加载、离开 Todo/Stats 的
                                // 清理与过渡动效都只有这一条入口（rail 直接赋值会漏）。
                                RailAction::Trash => this.switch_page(Page::Trash, cx),
                                RailAction::Stats => this.switch_page(Page::Stats, cx),
                                RailAction::Review => this.open_review(window, cx),
                            },
                        )),
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        div()
            .w(px(theme::NAV_RAIL))
            .h_full()
            .flex()
            .flex_col()
            .p(px(SPACE_XS))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .pt(px(SPACE_SM))
                    .pb(px(SPACE_SM))
                    .gap(px(2.))
                    .child(
                        widgets::rail_item(&p, "rail-expand", "icons/panel-left-open.svg", false)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.toggle_sidebar(cx)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .relative()
                            .child(crate::ui::scrollbar::wheel_instant(
                                &self.rail_scroll,
                                &self.rail_scroll,
                                cx.entity().entity_id(),
                            ))
                            .child(
                                div()
                                    .id("rail-scroll")
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .track_scroll(&self.rail_scroll)
                                    .overflow_y_scroll()
                                    .children(children),
                            )
                            .child(crate::ui::scrollbar::scrollbar(
                                "rail-scrollbar",
                                &self.rail_scroll,
                                p.dark,
                            )),
                    ),
            )
            .into_any_element()
    }
}

/// 侧栏缓存视图：把整棵侧栏（视图 / 筛选器 / 项目树 / 归档 / 页脚）挂到独立
/// `ViewElement`，宿主以 `.cached(size_full)` 嵌入。侧栏自身状态不变时（表格滚动、
/// 页面内动画帧）直接复用上一帧 prepaint/paint，不再每帧重建 50+ 行元素树。
///
/// 失效契约：侧栏读取的全是 `OrbitApp` 状态，因此观察宿主 `notify`——任何显式
/// 状态变化（选中、折叠、计数快照、拖拽悬停、输入框文本…）都会让宿主 notify，
/// 观察者随之 `cx.notify()` 使缓存失效；`Window::refresh`（hover/主题切换）本身
/// 也会绕过缓存。滚动动画帧由侧栏内部 canvas 的 `request_animation_frame`
/// 通知的是本视图（当前 view 栈），不会惊动宿主。
pub(super) struct SidebarView {
    app: WeakEntity<OrbitApp>,
    /// 订阅必须持有：drop 即退订。
    _app_sub: gpui::Subscription,
}

impl SidebarView {
    pub(super) fn new(app: Entity<OrbitApp>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&app, |_, _, cx| cx.notify());
        Self {
            app: app.downgrade(),
            _app_sub: sub,
        }
    }
}

impl Render for SidebarView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(app) = self.app.upgrade() else {
            return div().into_any_element();
        };
        // 侧栏元素树与全部回调仍由宿主构建（`Context<OrbitApp>::listener` 绑定宿主
        // 实体）；这里只借一次 `update` 取回元素，不触发 notify。
        app.update(cx, |app, cx| app.sidebar(cx))
    }
}
