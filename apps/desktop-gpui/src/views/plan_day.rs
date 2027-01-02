//! 「规划今天」弹层：core `day_planner_api` 的只读预览 + 勾选应用。
//!
//! 口径（与 React 版 `plan-day-dialog.tsx` 一致）：
//! 1. **预览只读**：`plan_day` 返回槽位（含可解释理由）与未排入项（含原因），
//!    不改库；用户在弹层里勾选后点「应用排程」才写库。
//! 2. **应用语义**：只写 `my_day_date = 今天零点` + `start_date = 槽起点`，
//!    **不动 `due_date`**（由 core `apply_day_plan` 保证单事务 + 回滚）。
//! 3. **容量警示不阻断**：候选总量超过今日剩余容量时给红字提示，仍允许应用。
//!
//! 本模块只做渲染与勾选状态；数据写路径一律走 core。

use std::collections::HashSet;

use gpui_kit::ScrollHandle;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent,
    Role, SharedString, Subscription, Window, div, px,
};
use orbit_core::api::day_planner_api;
use orbit_core::api::day_planner_api::{
    AppliedRow, ApplySlotInput, DayPlan, DayPlanPrefs, PlanSlot, UnscheduledTask,
};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::date_utils;
use crate::theme::Palette;
use crate::ui::modal::{self, ModalClose, ModalMotion};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

/// 弹层宽度（规格 520）。
const SHEET_WIDTH: f32 = 520.;
/// 弹层最大高度（视口 80%）。
const SHEET_MAX_HEIGHT_RATIO: f32 = 0.8;
/// 槽位行高。
const SLOT_ROW_HEIGHT: f32 = 44.;

/// 弹层对壳层的事件。
#[derive(Debug, Clone)]
pub enum PlanDayEvent {
    /// 已应用排程（宿主应 reload 并关闭弹层）。
    Applied(Vec<AppliedRow>),
    /// 用户关闭（取消 / 点遮罩 / Esc）。
    Closed,
}

/// 「规划今天」弹层状态。
pub struct PlanDayDialog {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    loading: bool,
    /// 预览结果（`None` = 还没取到或失败）。
    plan: Option<DayPlan>,
    /// 当前被勾选的槽位（默认全选，与 React 版一致）。
    selected: HashSet<i64>,
    /// 错误/提示文案。
    message: Option<SharedString>,
    /// 当前提示是否为错误（成功用 ok 色，错误用 danger 色）。
    message_error: bool,
    applying: bool,
    /// 工作窗开始/结束输入（分钟，展示为 HH:MM）。
    start_input: Entity<InputState>,
    end_input: Entity<InputState>,
    /// 午休开始/结束输入。
    lunch_start_input: Entity<InputState>,
    lunch_end_input: Entity<InputState>,
    /// 排程粒度与无时长兜底（分钟）。
    granularity_minutes: i64,
    default_task_minutes: i64,
    /// 是否把逾期任务纳入排程。
    include_overdue: bool,
    /// 是否已从 core 读到偏好（读到前不拿默认输入覆盖 core 值）。
    prefs_loaded: bool,
    /// 今日零点（毫秒）。
    day_start_ms: i64,
    /// 卡面焦点陷阱（Tab 循环不逃出弹层）。
    focus: FocusHandle,
    /// 内容纵向滚动句柄：低窗口/大字号下按钮行不被裁切。
    body_scroll: ScrollHandle,
    /// 已排槽位列表滚动句柄。
    slots_scroll: ScrollHandle,
    /// 未排入任务列表滚动句柄。
    unscheduled_scroll: ScrollHandle,
    /// R76：进出场姿态时钟（与根级对话框同源，退场窗结束后才释放数据）。
    motion: ModalMotion,
    /// R84：IME 组合态 Esc 守卫订阅（时间输入用）。
    _ime_sub: Option<Subscription>,
}

/// 排程粒度可选档（与 Tauri 同组）。
const GRANULARITY_CHOICES: [i64; 5] = [5, 10, 15, 30, 60];
/// 无时长兜底可选档（与 Tauri 同组）。
const DEFAULT_MINUTES_CHOICES: [i64; 6] = [15, 30, 45, 60, 90, 120];

impl PlanDayDialog {
    pub fn new(service: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let start = cx.new(|cx| InputState::new(window, cx).placeholder("09:00"));
        let end = cx.new(|cx| InputState::new(window, cx).placeholder("18:00"));
        let lunch_start = cx.new(|cx| InputState::new(window, cx).placeholder("12:00"));
        let lunch_end = cx.new(|cx| InputState::new(window, cx).placeholder("13:00"));
        let weak = cx.weak_entity();
        let ime_sub = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let consumed = weak
                .update(cx, |this, cx| {
                    if !this.open {
                        return false;
                    }
                    let mut hit =
                        crate::ui::field::cancel_input_composition(&this.start_input, window, cx);
                    hit |= crate::ui::field::cancel_input_composition(&this.end_input, window, cx);
                    hit |= crate::ui::field::cancel_input_composition(
                        &this.lunch_start_input,
                        window,
                        cx,
                    );
                    hit |= crate::ui::field::cancel_input_composition(
                        &this.lunch_end_input,
                        window,
                        cx,
                    );
                    hit
                })
                .unwrap_or(false);
            if consumed {
                cx.stop_propagation();
            }
        });
        Self {
            service,
            pool: None,
            open: false,
            loading: false,
            plan: None,
            selected: HashSet::new(),
            message: None,
            message_error: false,
            applying: false,
            start_input: start,
            end_input: end,
            lunch_start_input: lunch_start,
            lunch_end_input: lunch_end,
            granularity_minutes: 15,
            default_task_minutes: 30,
            include_overdue: true,
            prefs_loaded: false,
            day_start_ms: 0,
            focus: cx.focus_handle(),
            body_scroll: ScrollHandle::new(),
            slots_scroll: ScrollHandle::new(),
            unscheduled_scroll: ScrollHandle::new(),
            motion: ModalMotion::default(),
            _ime_sub: Some(ime_sub),
        }
    }

    /// 打开弹层并拉取预览（`pool` 由宿主在启动成功后注入）。
    pub fn open(
        &mut self,
        pool: SqlitePool,
        now_ms: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pool = Some(pool);
        self.motion.open();
        self.open = true;
        self.body_scroll = ScrollHandle::new();
        self.day_start_ms = date_utils::start_of_day(now_ms);
        self.plan = None;
        self.message = None;
        self.message_error = false;
        self.selected.clear();
        self.prefs_loaded = false;
        // 默认工作窗/午休回填到输入框；core 偏好到达后再覆盖成已保存值。
        let prefs_default = DayPlanPrefs::default();
        for (input, minute) in [
            (&self.start_input, prefs_default.work_start_minute),
            (&self.end_input, prefs_default.work_end_minute),
            (&self.lunch_start_input, prefs_default.lunch_start_minute),
            (&self.lunch_end_input, prefs_default.lunch_end_minute),
        ] {
            input.update(cx, |state, cx| {
                state.set_value(minutes_to_clock(minute), window, cx)
            });
        }
        self.granularity_minutes = prefs_default.granularity_minutes;
        self.default_task_minutes = prefs_default.default_task_minutes;
        self.include_overdue = prefs_default.include_overdue;
        self.refresh(cx);
        // 打开即接管焦点：focus_trap 激活，Esc 由卡片收到后再卸载。
        window.focus(&self.focus, cx);
        // 读取已保存偏好并回填控件，再刷新一次预览（首次预览已用 core 值，不会白屏）。
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let prefs = handle
                .spawn(async move {
                    day_planner_api::get_day_plan_prefs(&pool)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let Ok(prefs) = prefs else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                if !this.open {
                    return;
                }
                this.prefs_loaded = true;
                this.start_input.update(cx, |state, cx| {
                    state.set_value(minutes_to_clock(prefs.work_start_minute), window, cx)
                });
                this.end_input.update(cx, |state, cx| {
                    state.set_value(minutes_to_clock(prefs.work_end_minute), window, cx)
                });
                this.lunch_start_input.update(cx, |state, cx| {
                    state.set_value(minutes_to_clock(prefs.lunch_start_minute), window, cx)
                });
                this.lunch_end_input.update(cx, |state, cx| {
                    state.set_value(minutes_to_clock(prefs.lunch_end_minute), window, cx)
                });
                this.granularity_minutes = prefs.granularity_minutes;
                this.default_task_minutes = prefs.default_task_minutes;
                this.include_overdue = prefs.include_overdue;
                this.refresh(cx);
            })
            .ok();
        })
        .detach();
    }

    /// 关闭弹层（不写库）：进入 100ms 退场窗，到期后在 [`ModalClose::finish_modal_close`] 收口。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 拉取预览：先读 core 排程偏好，再用弹层里当前的工作窗覆盖。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.loading = true;
        cx.notify();

        let apply_ui = self.prefs_loaded;
        let start = parse_clock(&self.start_input.read(cx).value());
        let end = parse_clock(&self.end_input.read(cx).value());
        let lunch_start = parse_clock(&self.lunch_start_input.read(cx).value());
        let lunch_end = parse_clock(&self.lunch_end_input.read(cx).value());
        let granularity = self.granularity_minutes;
        let default_minutes = self.default_task_minutes;
        let include_overdue = self.include_overdue;
        let day_start_ms = self.day_start_ms;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    let mut prefs = day_planner_api::get_day_plan_prefs(&pool)
                        .await
                        .map_err(|error| error.to_string())?;
                    if apply_ui {
                        if let Some(minute) = start {
                            prefs.work_start_minute = minute;
                        }
                        if let Some(minute) = end {
                            prefs.work_end_minute = minute;
                        }
                        if let Some(minute) = lunch_start {
                            prefs.lunch_start_minute = minute;
                        }
                        if let Some(minute) = lunch_end {
                            prefs.lunch_end_minute = minute;
                        }
                        prefs.granularity_minutes = granularity;
                        prefs.default_task_minutes = default_minutes;
                        prefs.include_overdue = include_overdue;
                    }
                    day_planner_api::plan_day(&pool, &prefs, day_start_ms + 1)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.loading = false;
                match loaded {
                    Ok(plan) => {
                        // 默认全选：用户主要动作是「全部应用」，取消个别再点应用。
                        this.selected = plan.slots.iter().map(|slot| slot.task_id).collect();
                        this.plan = Some(plan);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 保存当前工作时段到 core 排程偏好（下次打开沿用）。
    fn save_prefs(&mut self, cx: &mut Context<Self>) {
        if self.motion.is_leaving() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let start = parse_clock(&self.start_input.read(cx).value());
        let end = parse_clock(&self.end_input.read(cx).value());
        let lunch_start = parse_clock(&self.lunch_start_input.read(cx).value());
        let lunch_end = parse_clock(&self.lunch_end_input.read(cx).value());
        let (Some(start), Some(end)) = (start, end) else {
            self.message = Some("工作时段格式应为 HH:MM".into());
            self.message_error = true;
            cx.notify();
            return;
        };
        let granularity = self.granularity_minutes;
        let default_minutes = self.default_task_minutes;
        let include_overdue = self.include_overdue;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let mut prefs = day_planner_api::get_day_plan_prefs(&pool)
                        .await
                        .map_err(|error| error.to_string())?;
                    prefs.work_start_minute = start;
                    prefs.work_end_minute = end;
                    if let Some(minute) = lunch_start {
                        prefs.lunch_start_minute = minute;
                    }
                    if let Some(minute) = lunch_end {
                        prefs.lunch_end_minute = minute;
                    }
                    prefs.granularity_minutes = granularity;
                    prefs.default_task_minutes = default_minutes;
                    prefs.include_overdue = include_overdue;
                    day_planner_api::set_day_plan_prefs(&pool, &prefs)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(prefs) => {
                        this.message = Some(
                            format!(
                                "作息已保存：{}–{}",
                                minutes_to_clock(prefs.work_start_minute),
                                minutes_to_clock(prefs.work_end_minute)
                            )
                            .into(),
                        );
                        this.message_error = false;
                        this.prefs_loaded = true;
                        this.refresh(cx);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 应用勾选的槽位（core 单事务；成功后发事件让宿主 reload）。
    fn apply(&mut self, cx: &mut Context<Self>) {
        if self.applying || self.motion.is_leaving() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(plan) = self.plan.clone() else {
            return;
        };
        let slots: Vec<ApplySlotInput> = plan
            .slots
            .iter()
            .filter(|slot| self.selected.contains(&slot.task_id))
            .map(|slot| ApplySlotInput {
                task_id: slot.task_id,
                start_ms: slot.start_ms,
            })
            .collect();
        if slots.is_empty() {
            self.message = Some("没有选中任何槽位".into());
            self.message_error = true;
            cx.notify();
            return;
        }

        self.applying = true;
        self.message = None;
        self.message_error = false;
        cx.notify();

        let day_start_ms = self.day_start_ms;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    day_planner_api::apply_day_plan(&pool, day_start_ms, &slots)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.applying = false;
                match result {
                    Ok(applied) => {
                        this.motion.settle();
                        this.open = false;
                        cx.emit(PlanDayEvent::Applied(applied.applied));
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 切换一个槽位的勾选。
    fn toggle_slot(&mut self, task_id: i64, cx: &mut Context<Self>) {
        if self.motion.is_leaving() {
            return;
        }
        if !self.selected.remove(&task_id) {
            self.selected.insert(task_id);
        }
        cx.notify();
    }
}

impl ModalClose for PlanDayDialog {
    fn modal_motion(&mut self) -> &mut ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P-P2-25：退场窗结束后释放排程预览与勾选集。
            self.plan = None;
            self.selected.clear();
            self.prefs_loaded = false;
            self.applying = false;
            self.message = None;
            self.message_error = false;
            self.pool = None;
            cx.emit(PlanDayEvent::Closed);
            cx.notify();
        }
    }
}

impl EventEmitter<PlanDayEvent> for PlanDayDialog {}

impl Render for PlanDayDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);

        let mut body = div().flex().flex_col().gap(px(SPACE_LG)).w_full();

        // 工作窗设置行
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("工作时段"),
                )
                .child(
                    div()
                        .w(px(88.))
                        .h(px(32.))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .px(px(SPACE_SM))
                        .flex()
                        .items_center()
                        .child(
                            crate::ui::field::input(&self.start_input)
                                .appearance(false)
                                .bordered(false),
                        ),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.faint)
                        .child("至"),
                )
                .child(
                    div()
                        .w(px(88.))
                        .h(px(32.))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .px(px(SPACE_SM))
                        .flex()
                        .items_center()
                        .child(
                            crate::ui::field::input(&self.end_input)
                                .appearance(false)
                                .bordered(false),
                        ),
                )
                .child(div().flex_1())
                .child(
                    widgets::button(&p, "plan-day-save-prefs", "保存作息", ButtonKind::Ghost)
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| this.save_prefs(cx)),
                        ),
                )
                .child(
                    widgets::button(&p, "plan-day-recompute", "重新排程", ButtonKind::Secondary)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.message = None;
                            this.message_error = false;
                            this.refresh(cx);
                        })),
                ),
        );

        // 作息细节：午休 / 排程粒度 / 无时长兜底 / 纳入逾期（Tauri 阶段三同组）。
        let mut prefs_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(SPACE_MD))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("午休"),
            );
        for input in [&self.lunch_start_input, &self.lunch_end_input] {
            prefs_row = prefs_row.child(
                div()
                    .w(px(72.))
                    .h(px(28.))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .px(px(SPACE_SM))
                    .flex()
                    .items_center()
                    .child(
                        crate::ui::field::input(input)
                            .appearance(false)
                            .bordered(false)
                            .text_size(crate::theme::font(FONT_XS)),
                    ),
            );
        }
        prefs_row = prefs_row.child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.faint)
                .child("粒度"),
        );
        for minutes in GRANULARITY_CHOICES {
            let active = self.granularity_minutes == minutes;
            prefs_row = prefs_row.child(
                widgets::button_small(
                    &p,
                    ("plan-granularity", minutes as usize),
                    format!("{minutes}m"),
                    if active {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Ghost
                    },
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.granularity_minutes = minutes;
                    cx.notify();
                })),
            );
        }
        prefs_row = prefs_row.child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.faint)
                .child("无时长"),
        );
        for minutes in DEFAULT_MINUTES_CHOICES {
            let active = self.default_task_minutes == minutes;
            prefs_row = prefs_row.child(
                widgets::button_small(
                    &p,
                    ("plan-default-minutes", minutes as usize),
                    format!("{minutes}m"),
                    if active {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Ghost
                    },
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.default_task_minutes = minutes;
                    cx.notify();
                })),
            );
        }
        prefs_row = prefs_row.child(
            widgets::button_small(
                &p,
                "plan-include-overdue",
                "逾期纳入排程",
                if self.include_overdue {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Ghost
                },
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.include_overdue = !this.include_overdue;
                cx.notify();
            })),
        );
        body = body.child(prefs_row);
        let preview: AnyElement = if self.loading {
            div()
                .h(px(160.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(crate::ui::spinner::spinner_text(&p, "正在计算今日排程…"))
                .into_any_element()
        } else if let Some(plan) = &self.plan {
            // 无任何可规划任务：整块空态（Tauri plan-day-dialog 同口径）。
            if plan.slots.is_empty() && plan.unscheduled.is_empty() {
                div()
                    .py(px(SPACE_XL))
                    .flex()
                    .justify_center()
                    .child(widgets::empty_state(
                        &p,
                        widgets::icons::CALENDAR_CLOCK,
                        "没有可规划的任务",
                        "给任务设置截止日期、加入我的一天或填写预计时长后，这里会给出排程建议",
                    ))
                    .into_any_element()
            } else {
                let cap = format!(
                    "剩余容量 {} · 候选 {} 分钟",
                    minutes_text(plan.capacity_minutes),
                    minutes_text(plan.load_minutes)
                );
                let mut column = div().flex().flex_col().gap(px(SPACE_SM)).w_full();
                column = column.child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if plan.overloaded { p.danger } else { p.muted })
                        .child(SharedString::from(cap)),
                );
                if plan.slots.is_empty() {
                    column = column.child(
                        div()
                            .py(px(SPACE_XL))
                            .flex()
                            .justify_center()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("今天没有可排入的任务"),
                    );
                } else {
                    let mut rows = div()
                        .id("plan-day-slots")
                        .flex()
                        .flex_col()
                        .max_h(px(280.))
                        .track_scroll(&self.slots_scroll)
                        .overflow_y_scroll();
                    for slot in &plan.slots {
                        rows = rows.child(self.render_slot(&p, slot, cx));
                    }
                    column = column.child(crate::ui::scrollbar::scrolled(
                        &self.slots_scroll,
                        crate::ui::smooth_scroll::glide_key("plan-day-slots"),
                        p.dark,
                        cx.entity().entity_id(),
                        "plan-day-slots-scrollbar",
                        rows,
                    ));
                }
                if !plan.unscheduled.is_empty() {
                    column = column.child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.faint)
                            .pt(px(SPACE_SM))
                            .child(format!("未排入 {} 项", plan.unscheduled.len())),
                    );
                    let mut rows = div()
                        .id("plan-day-unscheduled")
                        .flex()
                        .flex_col()
                        .max_h(px(120.))
                        .track_scroll(&self.unscheduled_scroll)
                        .overflow_y_scroll();
                    for task in &plan.unscheduled {
                        rows = rows.child(render_unscheduled(&p, task));
                    }
                    column = column.child(crate::ui::scrollbar::scrolled(
                        &self.unscheduled_scroll,
                        crate::ui::smooth_scroll::glide_key("plan-day-unscheduled"),
                        p.dark,
                        cx.entity().entity_id(),
                        "plan-day-unscheduled-scrollbar",
                        rows,
                    ));
                }
                column.into_any_element()
            }
        } else {
            div()
                .h(px(160.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child("暂无排程预览")
                .into_any_element()
        };
        body = body.child(preview);

        if let Some(message) = &self.message {
            body = body.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(if self.message_error { p.danger } else { p.ok })
                    .child(message.clone()),
            );
        }

        // 按钮行
        let selected_count = self.selected.len();
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(SPACE_MD))
                .child(
                    widgets::button(&p, "plan-day-cancel", "取消", ButtonKind::Secondary)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx))),
                )
                .child(
                    widgets::button_busy(
                        &p,
                        "plan-day-apply",
                        "应用排程",
                        "应用中…",
                        self.applying,
                        ButtonKind::Primary,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.apply(cx))),
                ),
        );
        if selected_count > 0 {
            body = body.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(format!("已选 {selected_count} 个槽位")),
            );
        }

        // 遮罩 + 居中卡片
        div()
            .id("plan-day-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：滚动事件不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(modal::scrim_bg(&p, &self.motion))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx)))
            .child(modal::animated_card(
                &self.motion,
                "plan-day-card",
                div()
                    .id("plan-day-card")
                    .focus_trap("plan-day-dialog", &self.focus)
                    .w(px(SHEET_WIDTH))
                    .max_h(px(
                        window.viewport_size().height.as_f32() * SHEET_MAX_HEIGHT_RATIO,
                    ))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .p(px(SPACE_XXL))
                    .track_scroll(&self.body_scroll)
                    .overflow_y_scroll()
                    .role(Role::Dialog)
                    .aria_label("规划今天")
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                        if event.keystroke.key == "escape" {
                            this.close(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_LG))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("规划今天"),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("按工作时长与优先级排出今天的开始时间；应用后只写「我的一天」与开始时间，不改截止日期。"),
                    )
                    .child(body),
            ))
            .into_any_element()
    }
}

impl PlanDayDialog {
    /// 单个槽位行：勾选框 + 开始时间 + 标题 + 理由。
    fn render_slot(&self, p: &Palette, slot: &PlanSlot, cx: &mut Context<Self>) -> AnyElement {
        let checked = self.selected.contains(&slot.task_id);
        let task_id = slot.task_id;
        div()
            .id(("plan-slot", task_id as usize))
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(SLOT_ROW_HEIGHT))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .cursor_pointer()
            .hover(|style| style.bg(p.hover))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _window, cx| this.toggle_slot(task_id, cx)),
            )
            .child(widgets::checkbox(p, checked, p.stroke_strong))
            .child(
                div()
                    .w(px(96.))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(SharedString::from(format!(
                        "{}–{}",
                        clock_text(slot.start_ms),
                        clock_text(slot.end_ms)
                    ))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.ink)
                    .child(SharedString::from(slot.title.clone())),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(SharedString::from(slot.reason.clone())),
            )
            .into_any_element()
    }
}

/// 未排入行：标题 + 原因（不可勾选）。
fn render_unscheduled(p: &Palette, task: &UnscheduledTask) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(SPACE_MD))
        .h(px(32.))
        .px(px(SPACE_SM))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.faint)
                .child(SharedString::from(task.title.clone())),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(SharedString::from(task.reason.clone())),
        )
        .into_any_element()
}

/// `HH:MM` → 相对今日零点的分钟数；非法输入返回 `None`。
fn parse_clock(text: &str) -> Option<i64> {
    let text = text.trim();
    let (hour, minute) = text.split_once(':')?;
    let hour: i64 = hour.trim().parse().ok()?;
    let minute: i64 = minute.trim().parse().ok()?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    Some(hour * 60 + minute)
}

/// 分钟数 → `HH:MM`。
fn minutes_to_clock(minutes: i64) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// 毫秒时间戳 → 本地 `HH:MM`。
fn clock_text(ms: i64) -> String {
    use chrono::{Local, TimeZone};
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|value| value.format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

/// 分钟数 → 「N 小时 M 分」。
fn minutes_text(minutes: i64) -> String {
    let minutes = minutes.max(0);
    if minutes < 60 {
        format!("{minutes} 分钟")
    } else if minutes % 60 == 0 {
        format!("{} 小时", minutes / 60)
    } else {
        format!("{} 小时 {} 分", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_clock_accepts_hh_mm() {
        assert_eq!(parse_clock("09:00"), Some(540));
        assert_eq!(parse_clock("18:30"), Some(1110));
        assert_eq!(parse_clock(" 7:5 "), Some(425));
    }

    #[test]
    fn parse_clock_rejects_out_of_range() {
        assert_eq!(parse_clock("24:00"), None);
        assert_eq!(parse_clock("09:60"), None);
        assert_eq!(parse_clock("nine"), None);
        assert_eq!(parse_clock(""), None);
    }

    #[test]
    fn minutes_to_clock_pads() {
        assert_eq!(minutes_to_clock(540), "09:00");
        assert_eq!(minutes_to_clock(1110), "18:30");
        assert_eq!(minutes_to_clock(5), "00:05");
    }

    #[test]
    fn minutes_text_forms() {
        assert_eq!(minutes_text(45), "45 分钟");
        assert_eq!(minutes_text(120), "2 小时");
        assert_eq!(minutes_text(135), "2 小时 15 分");
        assert_eq!(minutes_text(-5), "0 分钟");
    }
}
