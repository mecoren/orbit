//! 重复规则完整编辑器（详情 / 新建共用）。
//!
//! 字段与 `todo_tasks.repeat_*` 一一对应：模式 / 间隔 / 星期掩码 / 结束方式
//! （永不 / 次数 / 日期）/ 按完成日 / 月高级语义（日号或第 N 个星期 X）。
//! 与 Tauri `task-detail-drawer.tsx::RepeatEditor` 的动作集一致；这里以内联卡片
//! 承载（GPUI 无 Radix Popover，直接展开在触发点下方，避免再造弹层原语）。
//!
//! 事件：应用 → `Applied(draft)`；取消 → `Cancelled`，父视图负责收起。

use chrono::{Local, TimeZone as _};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::models::business::TodoTask;

use crate::logic;
use crate::theme::Palette;
use crate::ui::field;
use crate::ui::tokens::*;

/// 重复规则草稿（与 core `repeat_*` 字段同口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RepeatDraft {
    pub mode: i32,
    pub after: i64,
    pub weekdays: i32,
    pub end_type: i32,
    pub end_param: i64,
    pub from_done: i32,
    pub month_mode: i32,
    pub nth_week: i32,
}

impl RepeatDraft {
    pub fn from_task(task: &TodoTask) -> Self {
        Self {
            mode: task.repeat_mode,
            after: task.repeat_after.max(1),
            weekdays: task.repeat_weekdays,
            end_type: task.repeat_end_type,
            end_param: task.repeat_end_param,
            from_done: task.repeat_from_done,
            month_mode: task.repeat_month_mode,
            nth_week: task.repeat_nth_week,
        }
    }

    pub fn label(&self) -> String {
        logic::repeat_label(logic::RepeatLabelInput {
            mode: self.mode,
            after: self.after,
            weekdays: self.weekdays,
            end_type: self.end_type,
            end_param: self.end_param,
            from_done: self.from_done,
            month_mode: self.month_mode,
            nth_week: self.nth_week,
        })
    }
}

pub enum RepeatEditorEvent {
    Applied(RepeatDraft),
    Cancelled,
    /// 请求宿主打开根级纯日期选择器（结束=日期档）；`Some(ms)` 为当前结束值。
    RequestEndDate(Option<i64>),
}

impl EventEmitter<RepeatEditorEvent> for RepeatEditor {}

pub struct RepeatEditor {
    draft: RepeatDraft,
    interval: Entity<InputState>,
    end_count: Entity<InputState>,
    error: Option<SharedString>,
}

impl RepeatEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let interval = cx.new(|cx| InputState::new(window, cx).placeholder("1"));
        let end_count = cx.new(|cx| InputState::new(window, cx).placeholder("次数"));
        Self {
            draft: RepeatDraft::default(),
            interval,
            end_count,
            error: None,
        }
    }

    /// 打开编辑器：从任务（或草稿）回填全部字段。
    pub fn set_draft(&mut self, draft: RepeatDraft, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = draft;
        self.error = None;
        self.interval.update(cx, |state, cx| {
            state.set_value(draft.after.max(1).to_string(), window, cx)
        });
        let count = if draft.end_type == 2 {
            draft.end_param.max(1).to_string()
        } else {
            String::new()
        };
        self.end_count
            .update(cx, |state, cx| state.set_value(count, window, cx));
        cx.notify();
    }

    /// 结束日期选定（宿主根级纯日期选择器回写）：落库口径为当日 23:59:59。
    pub fn set_end_date(&mut self, picked_ms: Option<i64>, cx: &mut Context<Self>) {
        if let Some(ms) = picked_ms {
            self.draft.end_type = 1;
            self.draft.end_param = crate::date_utils::end_of_day(ms);
            self.error = None;
        } else {
            // 选择器中「清除」：结束日期归零，由应用时提示重新选择。
            self.draft.end_param = 0;
        }
        cx.notify();
    }

    pub fn draft(&self) -> RepeatDraft {
        self.draft
    }

    /// 任一重复规则输入框持有键盘焦点时返回 true（宿主 Ctrl+Z 让位给字段撤销）。
    pub fn has_text_focus(&self, window: &Window, cx: &App) -> bool {
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        [&self.interval, &self.end_count]
            .iter()
            .any(|input| input.read(cx).focus_handle(cx) == focused)
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        if self.draft.mode == 0 {
            cx.emit(RepeatEditorEvent::Applied(RepeatDraft::default()));
            return;
        }
        let mut draft = self.draft;
        draft.after = self
            .interval
            .read(cx)
            .value()
            .trim()
            .parse::<i64>()
            .unwrap_or(1)
            .max(1);
        match draft.end_type {
            2 => {
                let count = self
                    .end_count
                    .read(cx)
                    .value()
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(1)
                    .max(1);
                draft.end_param = count;
            }
            1 => {
                if draft.end_param <= 0 {
                    self.error = Some("请选择结束日期".into());
                    cx.notify();
                    return;
                }
                draft.end_param = crate::date_utils::end_of_day(draft.end_param);
            }
            _ => draft.end_param = 0,
        }
        if draft.mode != 2 && draft.mode != 3 {
            draft.weekdays = 0;
        }
        if draft.mode != 3 {
            draft.month_mode = 0;
            draft.nth_week = 0;
        }
        if draft.mode == 3 && draft.month_mode == 1 {
            if draft.weekdays.count_ones() != 1 {
                draft.weekdays = 1;
            }
            if draft.nth_week == 0 {
                draft.nth_week = 1;
            }
        }
        self.error = None;
        cx.emit(RepeatEditorEvent::Applied(draft));
    }

    fn mode_chip(
        &self,
        p: &Palette,
        label: &'static str,
        mode: i32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.draft.mode == mode;
        chip(p, ("repeat-mode", mode as usize), label, active)
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.draft.mode = mode;
                if mode == 3 && this.draft.month_mode == 1 && this.draft.weekdays == 0 {
                    this.draft.weekdays = 1;
                    this.draft.nth_week = 1;
                }
                if mode != 3 {
                    this.draft.month_mode = 0;
                    this.draft.nth_week = 0;
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn weekday_chips(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let single = self.draft.mode == 3 && self.draft.month_mode == 1;
        let mut row = div().flex().items_center().gap(px(4.));
        for (bit, label) in [
            (1, "一"),
            (2, "二"),
            (4, "三"),
            (8, "四"),
            (16, "五"),
            (32, "六"),
            (64, "日"),
        ] {
            let active = self.draft.weekdays & bit != 0;
            row = row.child(
                chip(p, ("repeat-weekday", bit as usize), label, active).on_click(cx.listener(
                    move |this, _: &ClickEvent, _window, cx| {
                        if single {
                            this.draft.weekdays = bit;
                        } else {
                            this.draft.weekdays ^= bit;
                        }
                        cx.notify();
                    },
                )),
            );
        }
        row.into_any_element()
    }

    fn end_chip(
        &self,
        p: &Palette,
        label: &'static str,
        end_type: i32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.draft.end_type == end_type;
        chip(p, ("repeat-end", end_type as usize), label, active)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.draft.end_type = end_type;
                if end_type != 2 {
                    this.end_count
                        .update(cx, |state, cx| state.set_value("", window, cx));
                }
                this.error = None;
                if end_type == 1 && this.draft.end_param <= 0 {
                    cx.emit(RepeatEditorEvent::RequestEndDate(None));
                }
                cx.notify();
            }))
            .into_any_element()
    }
}

impl Render for RepeatEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let mut card = div()
            .id("repeat-editor")
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("重复规则"),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(self.draft.label()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(self.mode_chip(&p, "不重复", 0, cx))
                    .child(self.mode_chip(&p, "天", 1, cx))
                    .child(self.mode_chip(&p, "周", 2, cx))
                    .child(self.mode_chip(&p, "月", 3, cx))
                    .child(self.mode_chip(&p, "年", 4, cx)),
            );

        if self.draft.mode != 0 {
            let unit = match self.draft.mode {
                1 => "天",
                2 => "周",
                3 => "个月",
                _ => "年",
            };
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child("每"),
                    )
                    // 数字步进：重复间隔除键入外可 ±（等价 NumberInput 的步进钮）。
                    .child(
                        crate::ui::widgets::icon_button(
                            &p,
                            "repeat-interval-minus",
                            crate::ui::widgets::icons::MINUS,
                            22.,
                            false,
                        )
                        .aria_label("减少重复间隔")
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                let current = this
                                    .interval
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse::<i64>()
                                    .unwrap_or(1);
                                let next = (current - 1).max(1);
                                this.interval.update(cx, |state, cx| {
                                    state.set_value(next.to_string(), window, cx)
                                });
                            },
                        )),
                    )
                    .child(div().w(px(56.)).child(field::input(&self.interval)))
                    .child(
                        crate::ui::widgets::icon_button(
                            &p,
                            "repeat-interval-plus",
                            crate::ui::widgets::icons::PLUS,
                            22.,
                            false,
                        )
                        .aria_label("增加重复间隔")
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                let current = this
                                    .interval
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse::<i64>()
                                    .unwrap_or(1);
                                let next = current.saturating_add(1).min(999);
                                this.interval.update(cx, |state, cx| {
                                    state.set_value(next.to_string(), window, cx)
                                });
                            },
                        )),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(unit),
                    ),
            );
        }

        if self.draft.mode == 2 || (self.draft.mode == 3 && self.draft.month_mode == 1) {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(if self.draft.mode == 2 {
                                "星期几"
                            } else {
                                "星期"
                            }),
                    )
                    .child(self.weekday_chips(&p, cx)),
            );
        }

        if self.draft.mode == 3 {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child("按"),
                    )
                    .child(
                        chip(
                            &p,
                            ("repeat-month-mode", 0),
                            "日号",
                            self.draft.month_mode == 0,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.draft.month_mode = 0;
                                this.draft.nth_week = 0;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        chip(
                            &p,
                            ("repeat-month-mode", 1),
                            "第 N 个星期",
                            self.draft.month_mode == 1,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.draft.month_mode = 1;
                                if this.draft.weekdays.count_ones() != 1 {
                                    this.draft.weekdays = 1;
                                }
                                if this.draft.nth_week == 0 {
                                    this.draft.nth_week = 1;
                                }
                                cx.notify();
                            },
                        )),
                    ),
            );
            if self.draft.month_mode == 1 {
                let mut nth = div().flex().items_center().gap(px(4.));
                for value in 1..=6 {
                    let label = logic::nth_week_label(value).unwrap_or("—");
                    nth = nth.child(
                        chip(
                            &p,
                            ("repeat-nth", value as usize),
                            label,
                            self.draft.nth_week == value,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.draft.nth_week = value;
                                cx.notify();
                            },
                        )),
                    );
                }
                card = card.child(nth);
            }
        }

        if self.draft.mode != 0 {
            let mut end = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child("结束"),
                )
                .child(self.end_chip(&p, "永不", 0, cx))
                .child(self.end_chip(&p, "次数", 2, cx))
                .child(self.end_chip(&p, "日期", 1, cx));
            if self.draft.end_type == 2 {
                end = end.child(div().w(px(72.)).child(field::input(&self.end_count)));
            }
            if self.draft.end_type == 1 {
                let end_text = if self.draft.end_param > 0 {
                    Local
                        .timestamp_millis_opt(self.draft.end_param)
                        .single()
                        .map(|dt| dt.format("%Y-%m-%d").to_string())
                        .unwrap_or_else(|| "选择日期".into())
                } else {
                    "选择日期".to_string()
                };
                let has_value = self.draft.end_param > 0;
                end = end.child(
                    div()
                        .id("repeat-end-date")
                        .role(Role::Button)
                        .aria_label("选择结束日期")
                        .tab_index(0)
                        .flex()
                        .items_center()
                        .gap(px(SPACE_XS))
                        .h(px(28.))
                        .px(px(SPACE_SM))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(p.stroke)
                        .focus_visible(move |style| style.border_color(p.accent))
                        .bg(p.control)
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if has_value { p.ink } else { p.muted })
                        .cursor_pointer()
                        .hover(move |style| style.bg(p.hover))
                        .child(crate::ui::widgets::icon("icons/calendar.svg", 13., p.muted))
                        .child(end_text)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            let current =
                                (this.draft.end_param > 0).then_some(this.draft.end_param);
                            cx.emit(RepeatEditorEvent::RequestEndDate(current));
                        })),
                );
            }
            card = card.child(end);
            card = card.child(
                div().flex().items_center().gap(px(6.)).child(
                    crate::ui::tooltip::trigger(
                        "tip-repeat-from-done",
                        "默认按原定日期推进（节奏恒定）；勾选后按实际完成日推进（迟到完成，下次顺延一个完整周期）",
                        chip(
                            &p,
                            ("repeat-from-done", 0),
                            "按完成日推进",
                            self.draft.from_done != 0,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.draft.from_done =
                                    if this.draft.from_done != 0 { 0 } else { 1 };
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                        cx,
                    ),
                ),
            );
        }

        if let Some(error) = &self.error {
            card = card.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.danger)
                    .child(error.clone()),
            );
        }

        card.child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(6.))
                .child(
                    div()
                        .id("repeat-cancel")
                        .role(Role::Button)
                        .aria_label("取消重复规则编辑")
                        .tab_index(0)
                        .h(px(28.))
                        .px(px(10.))
                        .rounded(px(crate::theme::radius_control()))
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .cursor_pointer()
                        .hover(move |style| style.bg(p.hover))
                        .focus_visible(move |style| style.bg(p.hover))
                        .child("取消")
                        .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                            cx.emit(RepeatEditorEvent::Cancelled)
                        })),
                )
                .child(
                    div()
                        .id("repeat-apply")
                        .role(Role::Button)
                        .aria_label("应用重复规则")
                        .tab_index(0)
                        .h(px(28.))
                        .px(px(12.))
                        .rounded(px(crate::theme::radius_control()))
                        .bg(p.accent)
                        .text_color(p.on_accent)
                        .text_size(crate::theme::font(FONT_XS))
                        .cursor_pointer()
                        .focus_visible(move |style| style.bg(p.accent.opacity(0.85)))
                        .child("应用")
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.apply(cx))),
                ),
        )
    }
}

fn chip(
    p: &Palette,
    id: (impl Into<SharedString>, usize),
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let prefix: SharedString = id.0.into();
    let label: SharedString = label.into();
    div()
        .id(SharedString::from(format!("{}-{}", prefix, id.1)))
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_toggled(active.into())
        .tab_index(0)
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(if active { p.accent } else { p.stroke })
        .bg(if active {
            p.accent_soft()
        } else {
            p.hover.opacity(0.)
        })
        .text_size(crate::theme::font(FONT_TINY))
        .text_color(if active { p.accent } else { p.muted })
        .cursor_pointer()
        .hover(move |style| style.bg(p.hover))
        .focus_visible(move |style| {
            if active {
                style.border_color(p.ink)
            } else {
                style.border_color(p.accent)
            }
        })
        .child(label)
}
