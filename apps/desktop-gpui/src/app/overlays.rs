//! 门控页、确认/评论/快捷键帮助/项目编辑等浮层与 Toast 层。
//!
//! 拆自 `app.rs`（R5）：只搬运渲染与菜单动作，状态仍由 OrbitApp 持有。

use super::*;

/// 弹层遮罩：入场 167ms 淡入；退场 100ms 淡出（确认弹层同款）。
/// `scrim` 由调用方先挂 id / 点击处理（`with_animation` 之后再挂会丢样式）。
fn dialog_scrim<E>(
    scrim: E,
    leaving: bool,
    enter_id: &'static str,
    exit_id: &'static str,
) -> impl IntoElement
where
    E: AnimationExt + Element + Styled + 'static,
{
    if leaving {
        scrim.with_animation(
            exit_id,
            Animation::new(std::time::Duration::from_millis(100)),
            |layer, delta| layer.opacity(1. - delta),
        )
    } else {
        scrim.with_animation(
            enter_id,
            Animation::new(motion::duration(motion::FAST)),
            |layer, delta| layer.opacity(delta),
        )
    }
}

// 对话框卡面动效：入场 96%→100%（250ms settle，前 83ms 淡入）；退场回缩到
// 96%（167ms），前 100ms 淡出。与 `confirm_overlay` 同一口径；三个弹层的
// 卡面类型不同（`Div` / `FocusTrapContainer`），逐处就地套用。

impl OrbitApp {
    pub(super) fn toast_layer(
        &self,
        _p: &Palette,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = crate::ui::toast::stack_width(window.viewport_size().width);
        // 撤销条高约 50（py8/pb10 + 32 按钮），栈让到它上方。
        let bottom = if self.undo_delete.is_some() { 98. } else { 40. };
        // Toast 栈是独立 Entity：倒计时/退场只重绘它自己，不唤醒整棵树（P14）。
        div()
            .absolute()
            .right(px(20.))
            .bottom(px(bottom))
            .w(width)
            .child(self.toast_host.clone())
            .into_any_element()
    }
    pub(super) fn center_card(&self, p: &Palette, children: Vec<AnyElement>) -> AnyElement {
        div()
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .bg(p.background)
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
                .rounded(px(RADIUS_CARD))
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
                .rounded(px(RADIUS))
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
            .w(px(560.))
            .max_h(px(560.))
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .p(px(SPACE_XL))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout)
            .track_focus(&self.overlay_focus)
            .focus_trap("help-dialog", &self.overlay_focus);
        card = card.child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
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
        card = card.child(body);

        let leaving = self.help_leaving;
        let close = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_help(cx));
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(dialog_scrim(
                div()
                    .id("help-scrim")
                    .absolute()
                    .inset_0()
                    .bg(p.scrim)
                    .on_click(close),
                leaving,
                "help-scrim-in",
                "help-scrim-out",
            ))
            .child({
                let settle = motion::dialog_settle();
                if leaving {
                    card.with_animation(
                        "help-card-out",
                        Animation::new(motion::duration(motion::FAST)),
                        move |card, delta| {
                            let scale = 1. - 0.04 * settle(delta);
                            let opacity =
                                1. - (delta * motion::FAST.as_secs_f32() / 0.100).clamp(0., 1.);
                            card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                        },
                    )
                } else {
                    card.with_animation(
                        "help-card-in",
                        Animation::new(motion::duration(motion::SLOW)),
                        move |card, delta| {
                            let scale = 1. - 0.04 * (1. - settle(delta));
                            let opacity =
                                (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                            card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                        },
                    )
                }
            })
            .into_any_element()
    }
    /// 右键「添加评论」弹层（多行输入 + 取消/保存）。
    pub(super) fn comment_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.comment_target.is_none() {
            return div().into_any_element();
        }
        let input = self.comment_input.clone();
        let leaving = self.comment_leaving;
        let card = div()
            .id("comment-card")
            .w(px(420.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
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
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("添加评论"),
            )
            .child(
                div()
                    .rounded(px(RADIUS))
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
                        widgets::button(p, "comment-save", "保存", ButtonKind::Primary).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| this.save_comment(cx)),
                        ),
                    ),
            );
        div()
            .id("comment-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close_comment(cx)))
            .child(dialog_scrim(
                div().absolute().inset_0().bg(p.scrim),
                leaving,
                "comment-scrim-in",
                "comment-scrim-out",
            ))
            .child({
                let settle = motion::dialog_settle();
                if leaving {
                    card.with_animation(
                        "comment-card-out",
                        Animation::new(motion::duration(motion::FAST)),
                        move |card, delta| {
                            let scale = 1. - 0.04 * settle(delta);
                            let opacity =
                                1. - (delta * motion::FAST.as_secs_f32() / 0.100).clamp(0., 1.);
                            card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                        },
                    )
                } else {
                    card.with_animation(
                        "comment-card-in",
                        Animation::new(motion::duration(motion::SLOW)),
                        move |card, delta| {
                            let scale = 1. - 0.04 * (1. - settle(delta));
                            let opacity =
                                (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                            card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                        },
                    )
                }
            })
            .into_any_element()
    }
    /// 关闭确认弹层：先播 167ms 退场（卡片淡出 + 下移 6px、遮罩淡出），再清空。
    pub(super) fn close_confirm(&mut self, cx: &mut Context<Self>) {
        if self.confirm.is_none() || self.confirm_leaving {
            return;
        }
        self.confirm_leaving = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                // Argus presence.rs：卡片淡出 100ms 完成即移除（不再多拦 67ms）。
                .timer(std::time::Duration::from_millis(100))
                .await;
            this.update(cx, |this, cx| {
                if this.confirm_leaving {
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
                let ids = self.expired_trash_ids();
                self.purge_expired(ids, cx);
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

        let scrim = if self.confirm_leaving {
            // Argus dialogs/scrim.rs：线性 ramp；presence 100ms 后整体移除。
            div().absolute().inset_0().bg(p.scrim).with_animation(
                "confirm-scrim-exit",
                Animation::new(std::time::Duration::from_millis(100)),
                |layer, delta| layer.opacity(1. - delta),
            )
        } else {
            div().absolute().inset_0().bg(p.scrim).with_animation(
                "confirm-scrim-enter",
                Animation::new(motion::duration(motion::FAST)),
                |layer, delta| layer.opacity(delta),
            )
        };
        // Argus 对话框：420 宽，正文 pt22/px24/pb20/gap10，标题 20 display/500，
        // body 13；footer px24/py16 + 上边框 + layer 底；主按钮在前。
        let card = div()
            .id("confirm-card")
            .relative()
            .flex()
            .flex_col()
            .w(px(420.))
            .overflow_hidden()
            .rounded(px(RADIUS_CARD))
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
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => {
                        this.close_confirm(cx);
                        cx.stop_propagation();
                    }
                    "enter" => {
                        if remaining == 0 {
                            this.run_confirm(kind, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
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
                            .text_size(crate::theme::font(FONT_XXL))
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
            );
        // 入/退场按 Argus `dialogs/presence.rs`：96%→100% 落位（250ms，settle 曲线），
        // 淡入在前 83ms 完成；退场 167ms 回缩到 96%，淡出在前 100ms 完成。
        // vendor 的 live transform 让阴影/底/内容整体缩放，且不改变布局。
        let settle = motion::dialog_settle();
        let card = if self.confirm_leaving {
            card.with_animation(
                "confirm-card-exit",
                Animation::new(motion::duration(motion::FAST)),
                move |card, delta| {
                    let scale = 1. - 0.04 * settle(delta);
                    let opacity = 1. - (delta * motion::FAST.as_secs_f32() / 0.100).clamp(0., 1.);
                    card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                },
            )
        } else {
            card.with_animation(
                "confirm-card-enter",
                Animation::new(motion::duration(motion::SLOW)),
                move |card, delta| {
                    let scale = 1. - 0.04 * (1. - settle(delta));
                    let opacity = (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                    card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                },
            )
        };
        div()
            .id("confirm-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.close_confirm(cx);
            }))
            .child(scrim)
            .child(card)
            .into_any_element()
    }
    /// 项目编辑弹层：名称 / 颜色 / 上级文件夹 / 回顾节奏（Tauri 项目编辑同字段）。
    pub(super) fn project_edit_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.edit_project.clone() else {
            return div().into_any_element();
        };
        let projects = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.clone())
            .unwrap_or_default();
        let parent_title = state
            .parent_uuid
            .as_ref()
            .and_then(|uuid| {
                projects
                    .iter()
                    .find(|project| &project.uuid == uuid)
                    .map(|project| project.title.clone())
            })
            .unwrap_or_else(|| "顶层".to_string());

        // Argus 菜单项：顶层 + 候选项目（排除自身与全部后代，Tauri
        // `parentFolderCandidates` 同口径；core 会拒绝后代作父，菜单不应给出死选项）。
        let parent_entity = cx.entity().downgrade();
        let self_id = state.id;
        let current_parent = state.parent_uuid.clone();
        let self_uuid = projects
            .iter()
            .find(|project| project.id == self_id)
            .map(|project| project.uuid.clone());
        let mut excluded: std::collections::HashSet<String> = std::collections::HashSet::new();
        if let Some(root) = self_uuid.as_deref() {
            excluded.insert(root.to_string());
            let mut frontier = vec![root.to_string()];
            while let Some(parent_uuid) = frontier.pop() {
                for project in &projects {
                    if project.parent_uuid.as_deref() == Some(parent_uuid.as_str())
                        && excluded.insert(project.uuid.clone())
                    {
                        frontier.push(project.uuid.clone());
                    }
                }
            }
        }
        // 候选显示名带祖先路径（"父 / 子"），避免不同层级同名歧义
        // （Tauri `buildFolderPathLabels`）。
        let path_labels: std::collections::HashMap<String, String> = projects
            .iter()
            .map(|project| {
                let mut parts = vec![project.title.clone()];
                let mut cursor = project.parent_uuid.clone();
                let mut depth = 0;
                while let Some(uuid) = cursor {
                    let Some(parent) = projects.iter().find(|parent| parent.uuid == uuid) else {
                        break;
                    };
                    parts.push(parent.title.clone());
                    cursor = parent.parent_uuid.clone();
                    depth += 1;
                    if depth > 32 {
                        break;
                    }
                }
                parts.reverse();
                (project.uuid.clone(), parts.join(" / "))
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
        for project in projects
            .iter()
            .filter(|project| !excluded.contains(&project.uuid))
        {
            let parent = parent_entity.clone();
            let uuid = project.uuid.clone();
            let checked = current_parent
                .as_deref()
                .is_some_and(|current| current == project.uuid);
            let label = path_labels
                .get(&project.uuid)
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

        let mut card = div()
            .id("edit-project-card")
            .w(px(420.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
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
                    .text_size(crate::theme::font(FONT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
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
                            .rounded(px(RADIUS))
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
                                    .size(px(22.))
                                    .rounded(px(RADIUS))
                                    .border_2()
                                    .border_color(if selected { p.accent } else { p.stroke })
                                    .bg(project_color(color))
                                    .cursor_pointer()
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
                        Button::new("edit-project-parent")
                            .ghost()
                            .compact()
                            .rounded(px(RADIUS))
                            .label(parent_title)
                            .icon(widgets::icon(icons::CHEVRON_DOWN, 12., p.muted))
                            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_menu_at(
                                    crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                                    parent_items.clone(),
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
                                    .h(px(26.))
                                    .px(px(10.))
                                    .rounded(px(RADIUS))
                                    .border_1()
                                    .border_color(if selected { p.accent } else { p.stroke })
                                    .bg(if selected { p.accent_soft() } else { p.control })
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(if selected { p.accent } else { p.muted })
                                    .cursor_pointer()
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
                    widgets::button(p, "edit-project-save", "保存", ButtonKind::Primary).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.save_project_edit(window, cx)
                        }),
                    ),
                ),
        );

        let leaving = self.edit_project_leaving;
        div()
            .id("edit-project-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.close_project_edit(cx);
            }))
            .child(dialog_scrim(
                div().absolute().inset_0().bg(p.scrim),
                leaving,
                "edit-project-scrim-in",
                "edit-project-scrim-out",
            ))
            .child({
                let settle = motion::dialog_settle();
                if leaving {
                    card.with_animation(
                        "edit-project-card-out",
                        Animation::new(motion::duration(motion::FAST)),
                        move |card, delta| {
                            let scale = 1. - 0.04 * settle(delta);
                            let opacity =
                                1. - (delta * motion::FAST.as_secs_f32() / 0.100).clamp(0., 1.);
                            card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                        },
                    )
                } else {
                    card.with_animation(
                        "edit-project-card-in",
                        Animation::new(motion::duration(motion::SLOW)),
                        move |card, delta| {
                            let scale = 1. - 0.04 * (1. - settle(delta));
                            let opacity =
                                (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                            card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                        },
                    )
                }
            })
            .into_any_element()
    }
}
