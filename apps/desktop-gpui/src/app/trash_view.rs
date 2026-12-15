//! 回收站页。
//!
//! 拆自 `app.rs`（R5）：行渲染与恢复/彻底删除入口。

use super::*;

impl OrbitApp {
    pub(super) fn trash_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let retention = match self.trash_retention {
            0 => "永久保留（不自动清理）".to_string(),
            days => format!("{days} 天后自动清理"),
        };

        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(widgets::icon(icons::TRASH, 16., p.danger))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("回收站"),
            )
            .child(widgets::count_pill(&p, self.trash.len().to_string()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(retention),
            )
            .child(div().flex_1())
            .child(
                widgets::button(&p, "trash-refresh", "刷新", ButtonKind::Ghost).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.refresh_trash(cx)),
                ),
            )
            .when(self.trash_retention > 0, |header| {
                header.child(
                    widgets::button(&p, "trash-clean-expired", "清理已过期", ButtonKind::Ghost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.expired_trash_ids().is_empty() {
                                this.notice = Some("没有已过保留期的条目".into());
                                cx.notify();
                                return;
                            }
                            this.confirm = Some(Confirm {
                                title: "清理过期任务",
                                message: format!(
                                    "立即执行一次保留期清理（等价于后台守护每 60 秒的一轮）。只物理删除已超过 {} 天保留期的任务。确认后还需再确认一次才会真正执行。",
                                    this.trash_retention
                                ),
                                label: "继续",
                                kind: ConfirmKind::PurgeExpired,
                                hold_seconds: 3,
                    danger: true,
                            });
                            cx.notify();
                        })),
                )
            });
        let mut header = header;
        if !self.trash.is_empty() {
            header = header.child(
                widgets::button(&p, "trash-purge-all", "清空回收站", ButtonKind::DangerGhost)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.confirm = Some(Confirm {
                            title: "清空回收站",
                            message: format!(
                                "确定要清空回收站中的 {} 个任务吗？任务及其子任务、评论、提醒将一并被清除。确认后还需再确认一次才会真正执行。",
                                this.trash.len()
                            ),
                            label: "继续",
                            kind: ConfirmKind::PurgeAll,
                            hold_seconds: 3,
                    danger: true,
                        });
                        cx.notify();
                    })),
            );
        }

        let batch_bar: Option<AnyElement> = if self.trash_selected.is_empty() {
            None
        } else {
            let count = self.trash_selected.len();
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(p.stroke)
                    .bg(p.accent_soft())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .child(format!("已选 {count} 项")),
                    )
                    .child(div().flex_1())
                    .child(
                        widgets::button(
                            &p,
                            "trash-restore-selected",
                            "恢复选中",
                            ButtonKind::Ghost,
                        )
                        .h(px(26.))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                let count = this.trash_selected.len();
                                this.confirm = Some(Confirm {
                                    title: "恢复所选任务",
                                    message: format!("{count} 个任务会回到列表。确定恢复？"),
                                    label: "恢复",
                                    kind: ConfirmKind::RestoreTrashSelected,
                                    hold_seconds: 0,
                                    danger: false,
                                });
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        widgets::button(
                            &p,
                            "trash-purge-selected",
                            "彻底删除",
                            ButtonKind::DangerGhost,
                        )
                        .h(px(26.))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.confirm = Some(Confirm {
                                    title: "彻底删除选中项",
                                    message: "选中条目将被彻底删除，无法恢复。确定继续？".into(),
                                    label: "彻底删除",
                                    kind: ConfirmKind::PurgeSelected,
                                    hold_seconds: 3,
                                    danger: true,
                                });
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        widgets::button(&p, "trash-clear-selected", "取消", ButtonKind::Ghost)
                            .h(px(26.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.trash_selected.clear();
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            )
        };

        let body: AnyElement = if self.trash.is_empty() {
            widgets::empty_state(
                &p,
                icons::TRASH,
                "回收站是空的",
                "删除的任务会先来到这里，保留期内可以随时恢复。",
            )
            .into_any_element()
        } else {
            let (tasks, sizes) = {
                if let Some((cached_gen, tasks, sizes)) = self.trash_cache.borrow().as_ref()
                    && *cached_gen == self.trash_gen
                {
                    (tasks.clone(), sizes.clone())
                } else {
                    let tasks = std::rc::Rc::new(self.trash.clone());
                    let sizes = std::rc::Rc::new(
                        (0..tasks.len())
                            .map(|_| size(px(1280.), px(44.)))
                            .collect::<Vec<_>>(),
                    );
                    *self.trash_cache.borrow_mut() =
                        Some((self.trash_gen, tasks.clone(), sizes.clone()));
                    (tasks, sizes)
                }
            };
            let tasks_for_render = tasks.clone();
            // 行高固定 44：总高按行数直接算，不再遍历 sizes。
            let content_height = tasks.len() as f32 * 44.;
            let list = v_virtual_list(
                cx.entity(),
                "trash-rows",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| this.render_trash_row(&tasks_for_render, index, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.trash_scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            div()
                .flex_1()
                .min_h_0()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.trash_scroll,
                    &self.trash_scroll,
                    cx.entity().entity_id(),
                    crate::ui::smooth_scroll::glide_key("trash"),
                ))
                .child(list)
                .child(
                    crate::ui::scrollbar::scrollbar("trash-scrollbar", &self.trash_scroll, p.dark)
                        .content(px(content_height))
                        .glide_key(crate::ui::smooth_scroll::glide_key("trash")),
                )
                .into_any_element()
        };

        let mut card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(header);
        if let Some(batch_bar) = batch_bar {
            card = card.child(batch_bar);
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(12.))
            .py(px(12.))
            .child(card.child(body))
            .into_any_element()
    }
    /// 回收站虚拟列表单行（44 高；保留期/过期态按当前时间计算）。
    pub(super) fn render_trash_row(
        &self,
        tasks: &[TodoTask],
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        let Some(task) = tasks.get(index) else {
            return div().into_any_element();
        };
        let id = task.id;
        let deleted = task
            .deleted_at
            .map(date_utils::format_date_time)
            .unwrap_or_else(|| "—".into());
        let selected = self.trash_selected.contains(&id);
        let expired = self.trash_retention > 0
            && task
                .deleted_at
                .is_some_and(|at| at < self.now_ms() - self.trash_retention * DAY_MS);
        div()
            .id(("trash-row", id as usize))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(44.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .when(selected, |row| row.bg(p.accent_soft()))
            .hover(move |style| style.bg(p.hover))
            .child(
                div()
                    .id(("trash-check", id as usize))
                    .w(px(24.))
                    .child(widgets::checkbox(&p, selected, p.accent))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                        let shift = match event {
                            ClickEvent::Mouse(click) => click.down.modifiers.shift,
                            _ => false,
                        };
                        this.toggle_trash_selected(id, shift, cx);
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child(task.title.clone()),
            )
            .child(
                div()
                    .w(px(150.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if expired { p.danger } else { p.faint })
                    .child(if self.trash_retention <= 0 {
                        deleted
                    } else if expired {
                        format!("{deleted} · 已过期")
                    } else {
                        let remaining = task
                            .deleted_at
                            .map(|at| self.trash_retention - (self.now_ms() - at) / DAY_MS);
                        match remaining {
                            Some(days) if days > 0 => format!("{deleted} · 剩 {days} 天"),
                            _ => deleted,
                        }
                    }),
            )
            .child(
                widgets::button(
                    &p,
                    ("trash-restore", id as usize),
                    "恢复",
                    ButtonKind::Ghost,
                )
                .h(px(28.))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.confirm = Some(Confirm {
                        title: "恢复任务",
                        message: "恢复后任务回到原列表与回收站之外的位置。确定恢复？".into(),
                        label: "恢复",
                        kind: ConfirmKind::RestoreTrash(id),
                        hold_seconds: 0,
                        danger: false,
                    });
                    cx.notify();
                })),
            )
            .child(
                widgets::button(
                    &p,
                    ("trash-purge", id as usize),
                    "彻底删除",
                    ButtonKind::DangerGhost,
                )
                .h(px(28.))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.confirm = Some(Confirm {
                        title: "彻底删除",
                        message: "彻底删除后无法恢复，也不会再进入同步墓碑。确定继续？".into(),
                        label: "彻底删除",
                        kind: ConfirmKind::Purge(id),
                        hold_seconds: 0,
                        danger: true,
                    });
                    cx.notify();
                })),
            )
            .into_any_element()
    }
}
