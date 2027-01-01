//! 门控页、确认/评论/快捷键帮助/项目编辑等浮层与 Toast 层。
//!
//! 拆自 `app.rs`（R5）：只搬运渲染与菜单动作，状态仍由 OrbitApp 持有。
//! 四个根级对话框共用 `ui::scrim` 的单一遮罩层（167ms 双向/反向续播），
//! 不再各自挂遮罩动画。

use super::*;

// 对话框卡面动效：入场 96%→100%（250ms settle，前 83ms 淡入）；退场回缩到
// 96%（167ms），前 100ms 淡出。姿态由 `ui::presence` 的时钟计算——入场未播完
// 就关闭时从当前姿态继续收（A29-8），四层统一走 [`dialog_card`]。

impl OrbitApp {
    pub(super) fn toast_layer(
        &self,
        _p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = crate::ui::toast::stack_width(window.viewport_size().width);
        // 撤销条在场或处于 120ms 退场窗时，Toast 栈让到其上方（底距 40 → 98）；
        // 经 180ms ease_move 连续让位，不再随撤销条出现/消失瞬跳 58px。
        let undo_visible = self.undo_delete.is_some() || self.undo_exit.is_some();
        let bottom_target = if undo_visible { 98. } else { 40. };
        let bottom = gpui_kit::base::motion::transition(
            "undo-toast-stack-bottom",
            bottom_target,
            motion::transition_ms(180, motion::ease_move()),
            window,
            cx,
        );
        // Toast 栈是独立 Entity：倒计时/退场只重绘它自己，不唤醒整棵树（P14）。
        div()
            .absolute()
            .right(px(20.))
            .bottom(px(bottom))
            .w(width)
            .child(self.toast_host.clone())
            .into_any_element()
    }

    /// 撤销条卡面：`live` 为真挂「撤销」按钮与 180ms 上移淡入；假值为
    /// 120ms 退场窗内的纯静态残影（无 id / role / 监听，不拦点击）。
    ///
    /// 宽度由外层 380 容器决定（与 Toast 栈同右缘 20）。借用而非克隆
    /// `UndoEntry`：批量撤销载荷可能含数千 patch，5s 提示期每帧深拷贝代价高。
    pub(super) fn undo_bar(
        &self,
        p: &Palette,
        undo: &UndoEntry,
        live: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = match &undo.kind {
            UndoKind::RestoreTask { title, .. } => format!("已删除「{title}」"),
            UndoKind::Purge { label, .. } => format!("已彻底删除 {label}"),
            UndoKind::BatchRestoreFields { patches, label, .. } => {
                format!("已{label} {} 条", patches.len())
            }
            UndoKind::BatchRestoreDeleted { ids } => {
                format!("已删除 {} 个任务", ids.len())
            }
            UndoKind::ToggleDone { prev_done, .. } => {
                if *prev_done == 1 {
                    "已取消完成".to_string()
                } else {
                    "已完成任务".to_string()
                }
            }
            UndoKind::BatchLabels {
                label, restores, ..
            } => {
                format!("已更新标签「{label}」{} 条", restores.len())
            }
        };
        let card = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(12.))
            .pr(px(8.))
            .py(px(10.))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout.opacity(1.))
            .child(widgets::icon(icons::CHECK, 16., p.accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.ink)
                    .child(text),
            );
        if live {
            let token = undo.token;
            card.child(
                widgets::button_small(p, "undo-delete", "撤销", ButtonKind::Secondary).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.undo_last_delete(cx)),
                ),
            )
            .with_animation(
                ("undo-enter", token),
                Animation::new(motion::duration(motion::SLOW)).with_easing(motion::ease_out()),
                move |toast, delta| toast.relative().top(px(-(1. - delta) * 16.)).opacity(delta),
            )
            .into_any_element()
        } else {
            card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(CONTROL_SMALL))
                    .px(px(SPACE_LG))
                    .rounded(px(p.radius_button()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.ink)
                    .child("撤销"),
            )
            .into_any_element()
        }
    }
    pub(super) fn center_card(&self, p: &Palette, children: Vec<AnyElement>) -> AnyElement {
        div()
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .child(
                widgets::card(p)
                    .w(px(380.))
                    .p(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(children),
            )
            .into_any_element()
    }
    pub(super) fn checking_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        self.center_card(
            &p,
            vec![
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(img(APP_ICON).size(px(28.)))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child("正在打开本地数据库…"),
                    )
                    .child(crate::ui::spinner::spinner(&p, 18.))
                    .into_any_element(),
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("首次启动需要解密并加载 SQLCipher 数据库。")
                    .into_any_element(),
            ],
        )
    }
    pub(super) fn unlock_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let mut children: Vec<AnyElement> = vec![
            div()
                .size(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(crate::theme::radius_card()))
                .bg(p.accent_soft())
                .child(widgets::icon("icons/lock.svg", 20., p.accent))
                .into_any_element(),
            div()
                .text_size(crate::theme::font(FONT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child("解锁循迹")
                .into_any_element(),
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child("输入主密码以解密本地数据库。密码只在本机校验。")
                .into_any_element(),
            div()
                .h(px(32.))
                .rounded(px(crate::theme::radius_control()))
                .border_1()
                .border_color(p.stroke)
                .bg(p.control)
                .px(px(8.))
                .flex()
                .items_center()
                .child(
                    crate::ui::field::input(&self.password)
                        .appearance(false)
                        .bordered(false),
                )
                .into_any_element(),
        ];
        if let Some(error) = &self.error {
            children.push(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(error.clone())
                    .into_any_element(),
            );
        }
        children.push(
            div()
                .flex()
                .justify_end()
                .child(
                    widgets::button(&p, "unlock-button", "解锁", ButtonKind::Primary).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.attempt_unlock(window, cx)
                        }),
                    ),
                )
                .into_any_element(),
        );
        self.center_card(&p, children)
    }
    pub(super) fn boot_failed_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        self.center_card(
            &p,
            vec![
                widgets::icon("icons/triangle-alert.svg", 24., p.danger).into_any_element(),
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("启动失败")
                    .into_any_element(),
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(self.error.clone().unwrap_or_else(|| "未知错误".into()))
                    .into_any_element(),
                div()
                    .flex()
                    .justify_end()
                    .child(
                        widgets::button(&p, "boot-retry", "重试", ButtonKind::Primary).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| this.start_boot(cx)),
                        ),
                    )
                    .into_any_element(),
            ],
        )
    }
    /// 快捷键帮助面板（`?` 呼出；Esc / 点遮罩关闭）。
    pub(super) fn shortcut_help_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if !self.help_open {
            return div().into_any_element();
        }
        let p = *p;

        let mut card = div()
            .relative()
            .w(px(780.))
            .max_h(px(560.))
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .p(px(SPACE_XL))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            .track_focus(&self.overlay_focus)
            .focus_trap("help-dialog", &self.overlay_focus)
            // 卡内点击不冒泡到遮罩（点正文/滚动区不得关窗）。
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .child(crate::ui::scrollbar::wheel_glide(
                &self.help_scroll,
                &self.help_scroll,
                cx.entity().entity_id(),
                crate::ui::smooth_scroll::glide_key("help"),
            ));
        card = card.child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .font(theme::fonts::display_font())
                        .text_size(crate::theme::font(p.dialog_title_size()))
                        .font_weight(FontWeight(500.))
                        .text_color(p.ink)
                        .child("键盘快捷键"),
                )
                .child(
                    widgets::icon_button(&p, "help-close", icons::X, 24., false).on_click(
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.close_help(cx)),
                    ),
                ),
        );
        // 条目多或字号档位放大时内容会超过卡面：body 必须自己滚动（Argus
        // dialogs/frame.rs 的 body 限高滚动同口径），否则溢出/裁切。
        let mut body = div()
            .id("help-body")
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .min_h_0()
            // Argus dialogs/frame.rs 514-570：正文可滚时右侧让出 10px 滚动槽，
            // 由卡面叠加共享自绘滚动条，用户才知道还能继续滚。
            .pr(px(crate::ui::scrollbar::SIZE))
            .track_scroll(&self.help_scroll)
            .overflow_y_scroll();
        for (title, entries) in logic::SHORTCUT_GROUPS {
            let mut group = div().flex().flex_col().gap(px(2.)).child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.faint)
                    .child(*title),
            );
            for (keys, action) in *entries {
                group = group.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_LG))
                        .h(px(26.))
                        .child(div().w(px(148.)).child(widgets::kbd(&p, *keys)))
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(*action),
                        ),
                );
            }
            body = body.child(group);
        }
        card = card.child(body).child(
            crate::ui::scrollbar::scrollbar("help-scrollbar", &self.help_scroll, p.dark)
                .glide_key(crate::ui::smooth_scroll::glide_key("help")),
        );

        let close = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_help(cx));
        div()
            .id("help-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：点击落在本层关闭，滚轮不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .on_click(close)
            .child(dialog_card("help-card", card, self.help_presence))
            .into_any_element()
    }
    /// 右键「添加评论」弹层（多行输入 + 取消/保存）。
    pub(super) fn comment_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.comment_target.is_none() {
            return div().into_any_element();
        }
        let input = self.comment_input.clone();
        let card = div()
            .id("comment-card")
            .w(px(420.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            .focus_trap("comment-dialog", &self.overlay_focus)
            .role(Role::Dialog)
            .aria_label("添加评论")
            // 卡片内点击/按键不再冒泡到遮罩：否则点正文或按 Esc 都会误关。
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_comment(cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .font(theme::fonts::display_font())
                    .text_size(crate::theme::font(p.dialog_title_size()))
                    .font_weight(FontWeight(500.))
                    .text_color(p.ink)
                    .child("添加评论"),
            )
            .child(
                div()
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .p(px(8.))
                    .child(
                        Textarea::new(&input)
                            .appearance(false)
                            .bordered(false)
                            .text_size(crate::theme::font(FONT_SM))
                            .h(px(96.)),
                    ),
            )
            .when_some(self.comment_error.clone(), |card, error| {
                card.child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.danger)
                        .child(error),
                )
            })
            .child(
                div()
                    .mt(px(4.))
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        widgets::button(p, "comment-cancel", "取消", ButtonKind::Secondary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.close_comment(cx)
                            })),
                    )
                    .child(
                        widgets::button_busy(
                            p,
                            "comment-save",
                            "保存",
                            "保存中…",
                            self.comment_saving || self.comment_leaving,
                            ButtonKind::Primary,
                        )
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| this.save_comment(cx)),
                        ),
                    ),
            );
        div()
            .id("comment-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：点击落在本层关闭，滚轮不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close_comment(cx)))
            .child(dialog_card("comment-card", card, self.comment_presence))
            .into_any_element()
    }
    /// 关闭确认弹层：先播 167ms 退场（卡片淡出 + 下移 6px、遮罩淡出），再清空。
    pub(super) fn close_confirm(&mut self, cx: &mut Context<Self>) {
        if self.confirm.is_none() || self.confirm_leaving {
            return;
        }
        self.confirm_leaving = true;
        self.confirm_presence.begin_leave();
        crate::ui::smooth_scroll::cancel(crate::ui::smooth_scroll::glide_key("confirm"));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                // Argus presence.rs：卡片淡出 100ms 完成即移除（不再多拦 67ms）。
                .timer(std::time::Duration::from_millis(
                    crate::ui::presence::EXIT_FADE_MS,
                ))
                .await;
            this.update(cx, |this, cx| {
                if this.confirm_leaving && this.confirm_presence.is_leaving() {
                    this.confirm = None;
                    this.confirm_leaving = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    /// 执行确认动作（按钮与 Enter 共用）。
    pub(super) fn run_confirm(&mut self, kind: ConfirmKind, cx: &mut Context<Self>) {
        // R86：取消/Esc 进入退场窗后，残留的 OK/Enter 不得再执行破坏性动作。
        if self.confirm_leaving {
            return;
        }
        self.confirm = None;
        match kind {
            ConfirmKind::DeleteTask(id) => self.delete_task(id, cx),
            ConfirmKind::DeleteSelected => self.delete_selected(cx),
            ConfirmKind::Purge(id) => self.purge_task(id, cx),
            // 清空回收站两段：第一段只读后果，倒计时走完才进第二段（真删）。
            ConfirmKind::PurgeAll => {
                self.confirm = Some(Confirm {
                    title: "再次确认：清空回收站",
                    message: format!(
                        "即将永久删除 {} 个任务及其子任务、评论、提醒。执行后仅剩 5 秒撤销窗口。",
                        self.trash.len()
                    ),
                    label: "清空回收站",
                    kind: ConfirmKind::PurgeAllFinal,
                    hold_seconds: 3,
                    danger: true,
                });
                // 第二段重新起算冷静期（open 转变检测会重置起点并挂走字计时器）。
                self.confirm_was_open = false;
            }
            ConfirmKind::PurgeAllFinal => self.purge_all(cx),
            ConfirmKind::PurgeSelected => {
                let ids: Vec<i64> = self.trash_selected.iter().copied().collect();
                self.purge_many(ids, cx);
            }
            ConfirmKind::PurgeExpired => {
                self.confirm = Some(Confirm {
                    title: "再次确认：清理过期任务",
                    message: format!(
                        "确认后将物理删除已超过 {} 天保留期的任务，该操作不可撤销。",
                        self.trash_retention
                    ),
                    label: "立即清理",
                    kind: ConfirmKind::PurgeExpiredFinal,
                    hold_seconds: 3,
                    danger: true,
                });
                self.confirm_was_open = false;
            }
            ConfirmKind::PurgeExpiredFinal => {
                self.purge_expired(cx);
            }
            ConfirmKind::RestoreTrash(id) => self.restore_trash(id, cx),
            ConfirmKind::RestoreTrashSelected => {
                let ids: Vec<i64> = self.trash_selected.iter().copied().collect();
                self.restore_many(ids, cx);
            }
            ConfirmKind::DeleteProject(id) => self.delete_project_confirmed(id, cx),
        }
        cx.notify();
    }
    pub(super) fn confirm_overlay(
        &self,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(confirm) = &self.confirm else {
            return div().into_any_element();
        };
        // Argus dialogs/frame.rs 662-707：卡片随视口限高，body 超出滚动。
        let body_max = (f32::from(window.viewport_size().height) - 180.).max(120.);
        let kind = confirm.kind;
        let title = confirm.title;
        let message = confirm.message.clone();
        let label = confirm.label;
        // 冷静期剩余秒数（0 = 可确认）。按四舍五入向上取整，开层即显示满格秒数。
        let hold = confirm.hold_seconds;
        let elapsed = self.confirm_started.elapsed().as_secs_f32();
        let remaining = (f32::from(hold) - elapsed).ceil().max(0.) as u8;

        // Argus 对话框：420 宽，正文 pt22/px24/pb20/gap10，标题 20 display/500，
        // body 13；footer px24/py16 + 上边框 + layer 底；主按钮在前。
        let card = div()
            .id("confirm-card")
            .relative()
            .flex()
            .flex_col()
            .w(px(420.))
            .overflow_hidden()
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            // K12：容器级焦点圈定（Tab/Shift+Tab 只在取消/确认两钮间循环），
            // 并按 AccessKit 标注 AlertDialog 语义与标题。
            .focus_trap("confirm-dialog", &self.confirm_focus)
            .role(Role::AlertDialog)
            .aria_label(title)
            // 卡片内点击不得冒泡到遮罩（否则点正文空白也会关窗）。
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => {
                        this.close_confirm(cx);
                        cx.stop_propagation();
                    }
                    "enter" => {
                        // Argus dialogs.rs 630-651：焦点落在任一按钮上时 Enter 交给
                        // 按钮自己处理（key-down 早于按钮 key-up 激活，卡片级直接
                        // 确认会把「取消」按成删除）。仅弹层自身持有焦点（或无人
                        // 聚焦）时才由这里执行主动作。
                        let on_shell = window
                            .focused(cx)
                            .is_none_or(|handle| handle == this.confirm_focus);
                        if on_shell {
                            if remaining == 0 {
                                this.run_confirm(kind, cx);
                            }
                            cx.stop_propagation();
                        } else {
                            cx.propagate();
                        }
                    }
                    _ => {}
                }
            }))
            .child(crate::ui::scrollbar::wheel_glide(
                &self.confirm_scroll,
                &self.confirm_scroll,
                cx.entity().entity_id(),
                crate::ui::smooth_scroll::glide_key("confirm"),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .pt(px(22.))
                    .px(px(24.))
                    .pb(px(20.))
                    .child(
                        div()
                            .font(theme::fonts::display_font())
                            .text_size(crate::theme::font(p.dialog_title_size()))
                            .font_weight(FontWeight(500.))
                            .text_color(p.ink)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("confirm-body")
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.muted)
                            .max_h(px(body_max))
                            .pr(px(crate::ui::scrollbar::SIZE))
                            .track_scroll(&self.confirm_scroll)
                            .overflow_y_scroll()
                            .child(message),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(24.))
                    .py(px(16.))
                    .border_t_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .child(if remaining > 0 {
                        widgets::button(
                            p,
                            "confirm-ok",
                            format!("请阅读后果（{remaining}s）"),
                            ButtonKind::Secondary,
                        )
                        .min_w(px(96.))
                        .opacity(0.55)
                    } else {
                        let button_kind = if confirm.danger {
                            ButtonKind::Danger
                        } else {
                            ButtonKind::Primary
                        };
                        widgets::button(p, "confirm-ok", label, button_kind)
                            .min_w(px(96.))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.run_confirm(kind, cx)
                            }))
                    })
                    .child(
                        widgets::button(p, "confirm-cancel", "取消", ButtonKind::Secondary)
                            .min_w(px(96.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.close_confirm(cx);
                            })),
                    ),
            )
            // 长正文（批量删除清单等）可滚时叠加共享滚动条，槽位已由正文右侧让出。
            .child(
                crate::ui::scrollbar::scrollbar("confirm-scrollbar", &self.confirm_scroll, p.dark)
                    .glide_key(crate::ui::smooth_scroll::glide_key("confirm")),
            );
        // 入/退场按 Argus `dialogs/presence.rs`：96%→100% 落位（250ms，settle 曲线），
        // 淡入在前 83ms 完成；退场 167ms 回缩到 96%，淡出在前 100ms 完成。
        // vendor 的 live transform 让阴影/底/内容整体缩放，且不改变布局。
        let card = dialog_card("confirm-card", card, self.confirm_presence);
        div()
            .id("confirm-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：点击落在本层关闭，滚轮不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.close_confirm(cx);
            }))
            .child(card)
            .into_any_element()
    }
    /// 项目编辑弹层：名称 / 颜色 / 上级文件夹 / 回顾节奏（Tauri 项目编辑同字段）。
    pub(super) fn project_edit_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.edit_project.clone() else {
            return div().into_any_element();
        };
        let snapshot_projects: &[TodoProject] = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.as_slice())
            .unwrap_or(&[]);
        // 一次构建 uuid 索引与子表：父级候选/路径名/排除后代都在 O(P) 内完成，
        // 不再每帧克隆项目表并做 O(P²) 扫描（输入时每键都会重绘弹层）。
        let by_uuid: std::collections::HashMap<&str, &TodoProject> = snapshot_projects
            .iter()
            .map(|project| (project.uuid.as_str(), project))
            .collect();
        let mut children: std::collections::HashMap<&str, Vec<&str>> =
            std::collections::HashMap::new();
        for project in snapshot_projects {
            if let Some(parent) = project.parent_uuid.as_deref() {
                children
                    .entry(parent)
                    .or_default()
                    .push(project.uuid.as_str());
            }
        }
        let parent_title = state
            .parent_uuid
            .as_deref()
            .and_then(|uuid| by_uuid.get(uuid))
            .map(|project| project.title.clone())
            .unwrap_or_else(|| "顶层".to_string());

        // Argus 菜单项：顶层 + 候选项目（排除自身与全部后代，Tauri
        // `parentFolderCandidates` 同口径；core 会拒绝后代作父，菜单不应给出死选项）。
        let parent_entity = cx.entity().downgrade();
        let self_id = state.id;
        let current_parent = state.parent_uuid.clone();
        let self_uuid = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.project(self_id))
            .map(|project| project.uuid.as_str());
        let mut excluded: std::collections::HashSet<&str> = std::collections::HashSet::new();
        if let Some(root) = self_uuid {
            excluded.insert(root);
            let mut frontier = vec![root];
            while let Some(parent_uuid) = frontier.pop() {
                if let Some(kids) = children.get(parent_uuid) {
                    for kid in kids {
                        if excluded.insert(*kid) {
                            frontier.push(*kid);
                        }
                    }
                }
            }
        }
        // 候选显示名带祖先路径（"父 / 子"），避免不同层级同名歧义
        // （Tauri `buildFolderPathLabels`）。
        let path_labels: std::collections::HashMap<&str, String> = snapshot_projects
            .iter()
            .map(|project| {
                let mut parts = vec![project.title.clone()];
                let mut cursor = project.parent_uuid.as_deref();
                let mut depth = 0;
                while let Some(uuid) = cursor {
                    let Some(parent) = by_uuid.get(uuid) else {
                        break;
                    };
                    parts.push(parent.title.clone());
                    cursor = parent.parent_uuid.as_deref();
                    depth += 1;
                    if depth > 32 {
                        break;
                    }
                }
                parts.reverse();
                (project.uuid.as_str(), parts.join(" / "))
            })
            .collect();
        let mut parent_items = Vec::new();
        {
            let top = parent_entity.clone();
            parent_items.push(
                OrbitMenuItem::new("顶层")
                    .checked(current_parent.is_none())
                    .on_click(move |_window, cx| {
                        let _ = top.update(cx, |this, cx| {
                            if let Some(edit) = this.edit_project.as_mut() {
                                edit.parent_uuid = None;
                            }
                            cx.notify();
                        });
                    }),
            );
        }
        for project in snapshot_projects
            .iter()
            .filter(|project| !excluded.contains(project.uuid.as_str()))
        {
            let parent = parent_entity.clone();
            let uuid = project.uuid.clone();
            let checked = current_parent
                .as_deref()
                .is_some_and(|current| current == project.uuid);
            let label = path_labels
                .get(project.uuid.as_str())
                .cloned()
                .unwrap_or_else(|| project.title.clone());
            parent_items.push(OrbitMenuItem::new(label).checked(checked).on_click(
                move |_window, cx| {
                    let uuid = uuid.clone();
                    let _ = parent.update(cx, |this, cx| {
                        if let Some(edit) = this.edit_project.as_mut() {
                            edit.parent_uuid = Some(uuid.clone());
                        }
                        cx.notify();
                    });
                },
            ));
        }
        let parent_items = std::rc::Rc::new(parent_items);

        let mut card = div()
            .id("edit-project-card")
            .w(px(420.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            .focus_trap("project-edit-dialog", &self.overlay_focus)
            .role(Role::Dialog)
            .aria_label("编辑项目")
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_project_edit(cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .font(theme::fonts::display_font())
                    .text_size(crate::theme::font(p.dialog_title_size()))
                    .font_weight(FontWeight(500.))
                    .text_color(p.ink)
                    .child("编辑项目"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(widgets::section_label(p, "名称"))
                    .child(
                        div()
                            .h(px(CONTROL_HEIGHT))
                            .px(px(8.))
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.control)
                            .flex()
                            .items_center()
                            .child(
                                crate::ui::field::input(&self.edit_project_title)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(widgets::section_label(p, "颜色"))
                    .child({
                        let mut swatches = div().flex().items_center().gap(px(6.));
                        for (index, color) in PROJECT_COLORS.iter().enumerate() {
                            let selected = state.hex_color.eq_ignore_ascii_case(color);
                            swatches = swatches.child(
                                div()
                                    .id(("project-color", index))
                                    .role(Role::Button)
                                    .aria_label(SharedString::from(format!("项目颜色 {color}")))
                                    .aria_toggled(selected.into())
                                    .tab_index(0)
                                    .size(px(22.))
                                    .rounded(px(crate::theme::radius_control()))
                                    .border_2()
                                    .border_color(if selected { p.accent } else { p.stroke })
                                    .bg(project_color(color))
                                    .cursor_pointer()
                                    .focus_visible(move |style| style.border_color(p.accent))
                                    .hover(move |style| style.border_color(p.accent))
                                    .on_key_down(cx.listener(
                                        move |this, event: &gpui_kit::KeyDownEvent, _window, cx| {
                                            if matches!(
                                                event.keystroke.key.as_str(),
                                                "enter" | "space"
                                            ) {
                                                cx.stop_propagation();
                                                if let Some(edit) = this.edit_project.as_mut() {
                                                    edit.hex_color = color.to_string();
                                                    cx.notify();
                                                }
                                            }
                                        },
                                    ))
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            if let Some(edit) = this.edit_project.as_mut() {
                                                edit.hex_color = color.to_string();
                                                cx.notify();
                                            }
                                        },
                                    )),
                            );
                        }
                        swatches
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(widgets::section_label(p, "上级文件夹"))
                    .child({
                        let trigger_bounds = crate::ui::menu::trigger_bounds();
                        let slot = trigger_bounds.clone();
                        let menu_items = parent_items.clone();
                        Button::new("edit-project-parent")
                            .ghost()
                            .compact()
                            .rounded(px(crate::theme::radius_control()))
                            .label(parent_title)
                            .icon(widgets::icon(icons::CHEVRON_DOWN, 12., p.muted))
                            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_menu_at(
                                    crate::ui::menu::trigger_anchor_end(&trigger_bounds, window),
                                    (*menu_items).clone(),
                                    window,
                                    cx,
                                );
                            }))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(widgets::section_label(p, "回顾节奏"))
                    .child({
                        let mut choices = div().flex().items_center().gap(px(4.));
                        for (days, label) in REVIEW_CHOICES {
                            let selected = state.review_days == days;
                            choices = choices.child(
                                div()
                                    .id(("review-choice", days as usize))
                                    .role(Role::Button)
                                    .aria_label(label)
                                    .aria_toggled(selected.into())
                                    .tab_index(0)
                                    .h(px(26.))
                                    .px(px(10.))
                                    .rounded(px(crate::theme::radius_control()))
                                    .border_1()
                                    .border_color(if selected { p.accent } else { p.stroke })
                                    .bg(if selected { p.accent_soft() } else { p.control })
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(if selected { p.accent } else { p.muted })
                                    .cursor_pointer()
                                    .focus_visible(move |style| style.border_color(p.accent))
                                    .hover(
                                        move |style| {
                                            if selected { style } else { style.bg(p.hover) }
                                        },
                                    )
                                    .on_key_down(cx.listener(
                                        move |this, event: &gpui_kit::KeyDownEvent, _window, cx| {
                                            if matches!(
                                                event.keystroke.key.as_str(),
                                                "enter" | "space"
                                            ) {
                                                cx.stop_propagation();
                                                if let Some(edit) = this.edit_project.as_mut() {
                                                    edit.review_days = days;
                                                    cx.notify();
                                                }
                                            }
                                        },
                                    ))
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            if let Some(edit) = this.edit_project.as_mut() {
                                                edit.review_days = days;
                                                cx.notify();
                                            }
                                        },
                                    ))
                                    .child(label),
                            );
                        }
                        choices
                    }),
            );

        if let Some(error) = &state.error {
            card = card.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(error.clone()),
            );
        }
        card = card.child(
            div()
                .mt(px(4.))
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    widgets::button(p, "edit-project-cancel", "取消", ButtonKind::Secondary)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.close_project_edit(cx);
                        })),
                )
                .child(
                    widgets::button_busy(
                        p,
                        "edit-project-save",
                        "保存",
                        "保存中…",
                        state.busy,
                        ButtonKind::Primary,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| this.save_project_edit(window, cx),
                    )),
                ),
        );

        div()
            .id("edit-project-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：点击落在本层关闭，滚轮不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.close_project_edit(cx);
            }))
            .child(dialog_card(
                "edit-project-card",
                card,
                self.edit_project_presence,
            ))
            .into_any_element()
    }
}

/// 根级对话框卡面：按共享 presence 时钟套入场/退场透明度动画。
///
/// `with_animation` 只负责持续出帧；姿态每帧从时钟重算，关闭发生在入场
/// 250ms 窗内时从当前不透明度继续收场（Argus `dialogs/presence.rs`）。
/// 官方 GPUI 0.3.0 无任意子树绘制期缩放（vendor `paint_transform` 已退出），
/// 因此 96%↔100% 缩放暂不可 1:1 呈现，仅保留 opacity；scale 字段仍由
/// `ui::presence` 计算与测试，待上游提供子树变换后一行接回（docs/20 登记边界）。
fn dialog_card<T>(id: &'static str, card: T, presence: crate::ui::presence::Presence) -> AnyElement
where
    T: gpui::Element + gpui::Styled + 'static,
{
    if crate::theme::reduced_motion() {
        return card.into_any_element();
    }
    // R74：入场/退场时长与 `presence::pose` 的缩放窗一致（250/167ms），
    // 逐帧覆盖整段姿态；闭包里同时应用 8px→0 上浮（映射 pose.scale，
    // 官方 GPUI 无绘制期缩放，用短距上浮承担同样的「落位」体感）。
    let (anim_id, length) = if presence.is_leaving() {
        (
            format!("{id}-out"),
            motion::duration(std::time::Duration::from_millis(
                crate::ui::presence::EXIT_SCALE_MS,
            )),
        )
    } else {
        (
            format!("{id}-in"),
            motion::duration(std::time::Duration::from_millis(
                crate::ui::presence::ENTER_SCALE_MS,
            )),
        )
    };
    card.with_animation(anim_id, Animation::new(length), move |card, _delta| {
        let pose = presence.pose();
        card.opacity(pose.opacity)
            .top(px(motion::dialog_rise(pose.scale)))
    })
    .into_any_element()
}
