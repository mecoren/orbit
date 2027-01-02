//! 重复规则完整编辑器（详情 / 新建共用）。
//!
//! 字段与 `todo_tasks.repeat_*` 一一对应：模式 / 间隔 / 星期掩码 / 结束方式
//! （永不 / 次数 / 日期）/ 按完成日 / 月高级语义（日号或第 N 个星期 X）。
//! 与 Tauri `task-detail-drawer.tsx::RepeatEditor` 的动作集一致；这里以内联卡片
//! 承载（GPUI 无 Radix Popover，直接展开在触发点下方，避免再造弹层原语）。
//!
//! 事件：应用 → `Applied(draft)`；取消 → `Cancelled`，父视图负责收起。

use chrono::{Local, TimeZone as _};
use gpui_kit::Subscription;
use gpui_kit::component::input::{InputEvent, InputState};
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
    _interval_sub: Option<Subscription>,
    _end_count_sub: Option<Subscription>,
}

impl RepeatEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let interval = cx.new(|cx| InputState::new(window, cx).placeholder("1"));
        let end_count = cx.new(|cx| InputState::new(window, cx).placeholder("次数"));
        let mut this = Self {
            draft: RepeatDraft::default(),
            interval,
            end_count,
            error: None,
            _interval_sub: None,
            _end_count_sub: None,
        };
        let interval_sub = cx.subscribe_in(
            &this.interval,
            window,
            |this, input, event: &InputEvent, _window, cx| match event {
                InputEvent::Change => {
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.apply(cx);
                }
                _ => {}
            },
        );
        let end_sub = cx.subscribe_in(
            &this.end_count,
            window,
            |this, input, event: &InputEvent, _window, cx| match event {
                InputEvent::Change => {
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.apply(cx);
                }
                _ => {}
            },
        );
        this._interval_sub = Some(interval_sub);
        this._end_count_sub = Some(end_sub);
        this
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

/// 规则行左侧标签列宽：固定列宽让「每 / 按 / 序数 / 星期几 / 结束」各行控件左缘对齐。
const ROW_LABEL_W: f32 = 42.;

/// 规则表单行：左侧固定标签列 + 右侧自适应控件区。
///
/// 标签列定宽并压到 24 高首行中线，控件区 `flex_1 + min_w_0` 占满剩余宽度，
/// 让各行控件左缘对齐且不随标签字数左右漂移。
fn rule_row(p: &Palette, label: &'static str, control: Div) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(SPACE_SM))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .flex_shrink_0()
                .w(px(ROW_LABEL_W))
                .h(px(CONTROL_XS))
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.muted)
                .child(label),
        )
        .child(control.flex_1().min_w_0())
}

impl Render for RepeatEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let mut card = div()
            .id("repeat-editor")
            .flex()
            .flex_col()
            .gap(px(SPACE_MD))
            .p(px(SPACE_LG))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(crate::theme::font(FONT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("重复规则"),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(self.draft.label()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(SPACE_XS))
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
            // 数字步进：重复间隔除键入外可 ±（等价 NumberInput 的步进钮）。
            let interval = div()
                .flex()
                .items_center()
                .gap(px(SPACE_XS))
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
                .child(
                    div()
                        .id("repeat-interval-field")
                        .debug_selector(|| "repeat-interval-field".into())
                        .w(px(56.))
                        .child(field::input(&self.interval)),
                )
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
                );
            card = card.child(rule_row(&p, "每", interval));
        }

        // 月档先选「按日号 / 第 N 个星期」，再按需展开序数网格与星期单选；
        // 顺序对齐阅读路径（每 N 个月 → 按 → 序数 → 星期）。
        if self.draft.mode == 3 {
            let month_mode = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(SPACE_XS))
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
                );
            card = card.child(rule_row(&p, "按", month_mode));
            if self.draft.month_mode == 1 {
                // 6 档按 3 列 × 2 行等宽铺开：详情栏 348 宽下「最后一个」
                // 不再被右侧裁切，标签完整可读且点击区整齐。
                let mut nth = div().flex().flex_col().gap(px(SPACE_XS));
                for chunk in [1..=3, 4..=6] {
                    let mut row = div().flex().items_center().gap(px(SPACE_XS));
                    for value in chunk {
                        let label = logic::nth_week_label(value).unwrap_or("—");
                        row = row.child(
                            chip(
                                &p,
                                ("repeat-nth", value as usize),
                                label,
                                self.draft.nth_week == value,
                            )
                            .flex_1()
                            .min_w_0()
                            .px(px(SPACE_XS))
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.draft.nth_week = value;
                                    cx.notify();
                                },
                            )),
                        );
                    }
                    nth = nth.child(row);
                }
                card = card.child(rule_row(&p, "序数", nth));
            }
        }

        if self.draft.mode == 2 || (self.draft.mode == 3 && self.draft.month_mode == 1) {
            let single = self.draft.mode == 3;
            let mut weekdays = div().flex().items_center().gap(px(SPACE_XS));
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
                weekdays = weekdays.child(
                    chip(&p, ("repeat-weekday", bit as usize), label, active)
                        .flex_1()
                        .min_w_0()
                        .px(px(0.))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if single {
                                this.draft.weekdays = bit;
                            } else {
                                this.draft.weekdays ^= bit;
                            }
                            cx.notify();
                        })),
                );
            }
            card = card.child(rule_row(
                &p,
                if self.draft.mode == 2 {
                    "星期几"
                } else {
                    "星期"
                },
                weekdays,
            ));
        }

        if self.draft.mode != 0 {
            let mut end = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(SPACE_XS))
                .child(self.end_chip(&p, "永不", 0, cx))
                .child(self.end_chip(&p, "次数", 2, cx))
                .child(self.end_chip(&p, "日期", 1, cx));
            if self.draft.end_type == 2 {
                end = end.child(
                    div()
                        .id("repeat-end-count-field")
                        .debug_selector(|| "repeat-end-count-field".into())
                        .w(px(72.))
                        .child(field::input(&self.end_count)),
                );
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
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(SPACE_XS))
                        .h(px(CONTROL_XS))
                        .px(px(SPACE_SM))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(p.stroke)
                        .focus_visible(move |style| style.border_color(p.accent))
                        .bg(p.control)
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if has_value { p.ink } else { p.muted })
                        .whitespace_nowrap()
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
            card = card.child(rule_row(&p, "结束", end));
            // 无行标签的开关项保持与上方控件同列缩进。
            card = card.child(rule_row(
                &p,
                "",
                div().flex().items_center().child(crate::ui::tooltip::trigger(
                    "tip-repeat-from-done",
                    "默认按原定日期推进（节奏恒定）；勾选后按实际完成日推进（迟到完成，下次顺延一个完整周期）",
                    chip(
                        &p,
                        ("repeat-from-done", 0),
                        "按完成日推进",
                        self.draft.from_done != 0,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.draft.from_done = if this.draft.from_done != 0 { 0 } else { 1 };
                        cx.notify();
                    }))
                    .into_any_element(),
                    cx,
                )),
            ));
        }

        if let Some(error) = &self.error {
            card = card.child(rule_row(
                &p,
                "",
                div().flex().items_center().child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.danger)
                        .child(error.clone()),
                ),
            ));
        }

        // 底部动作统一走共享小按钮：文字水平/垂直居中、高 26 与悬停/按压/焦点环同全站口径。
        card.child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(SPACE_MD))
                .pt(px(SPACE_XS))
                .child(
                    crate::ui::widgets::button_small(
                        &p,
                        "repeat-cancel",
                        "取消",
                        crate::ui::widgets::ButtonKind::Ghost,
                    )
                    .aria_label("取消重复规则编辑")
                    .on_click(cx.listener(
                        |_this, _: &ClickEvent, _window, cx| cx.emit(RepeatEditorEvent::Cancelled),
                    )),
                )
                .child(
                    crate::ui::widgets::button_small(
                        &p,
                        "repeat-apply",
                        "应用",
                        crate::ui::widgets::ButtonKind::Primary,
                    )
                    .aria_label("应用重复规则")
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
        .justify_center()
        .whitespace_nowrap()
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
