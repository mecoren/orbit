//! 日期 + 时间选择弹层（新建/详情共用）。
//!
//! React 蓝本：`components/business/date-picker.tsx` + `picker-calendar.tsx`
//! （月历 + 时分选择 + 清除/确定）。GPUI 侧做成独立 Entity 浮层：
//! 宿主把 `DatePicker` 作为根级 overlay 的最后一个孩子渲染，选择结果经
//! `DatePickerEvent::Picked(Option<i64>)` 回传（`None` = 清除日期）。
//!
//! R60 对齐 Tauri 两处能力：
//! - 纯日期模式（`open_date_only`，开始日期 / 保存筛选器 / 重复结束日）：
//!   隐藏时分行，确定返回本地零点。
//! - 头部「‹ 月选择 年选择 ›」+ 滚轮分区（24px/150ms 节流，复用 `ui::wheel::WheelPager`）：
//!   月历/月钮/月面板切月、年钮 ±1 年、年面板翻 12 年页、时/分两组各自 ±1；
//!   各热点独立累积并吞掉滚轮事件，互不串扰。年面板 1900–2100 按 12 年分页。
//!
//! 交互口径：点日期只改日期、保留已有时分；确定才写回；遮罩/取消关闭不写回；
//! 今日高亮、选中主题色实心。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::date_utils;
use crate::theme::Palette;
use crate::ui::modal;
use crate::ui::tokens::{FONT_SM, FONT_TINY, FONT_XS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS};
use crate::ui::widgets::{self, ButtonKind};

/// 日格尺寸对齐 Tauri picker（368 宽 / 49 格宽档的 44px 紧凑档，容 4 字副标签）。
const CELL: f32 = 44.0;
const CELL_HEIGHT: f32 = 48.0;

/// 节假日表（快照装载时注入；日期弹层与日历视图共用同一份 holiday 数据）。
// bounded-by-data: core 内置节假日 + 本地缓存，数百行量级，随快照整体替换。
static HOLIDAYS: OnceLock<Mutex<HashMap<String, (bool, String)>>> = OnceLock::new();

/// 注入/替换节假日映射（`YYYY-MM-DD → (是否放假日, 名称)`）。
pub fn set_holidays(holidays: &HashMap<String, (bool, String)>) {
    let slot = HOLIDAYS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut guard) = slot.lock() {
        *guard = holidays.clone();
    }
}

fn holiday_for(key: &str) -> Option<(bool, String)> {
    let slot = HOLIDAYS.get()?;
    let guard = slot.lock().ok()?;
    guard.get(key).cloned()
}

/// 选择结果事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatePickerEvent {
    /// 确认：`Some(ms)` 写回，`None` 清除日期。
    Picked(Option<i64>),
    /// 取消/点遮罩关闭（不写回）。
    Closed,
}

impl EventEmitter<DatePickerEvent> for DatePicker {}

/// 日期精度：完整日期时间 / 纯日期（隐藏时分，确定回本地零点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatePickerMode {
    DateTime,
    DateOnly,
}

/// 卡片主体面板：月历 / 月选择 / 年选择（后两者就地替换月历，不另开浮层）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerPanel {
    Calendar,
    Month,
    Year,
}

/// 滚轮热点：每个区域独立累积与节流，互不串扰（下标即 `#[repr(usize)]` 判别值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum WheelZone {
    /// 月历/卡片空白：翻显示月。
    Calendar = 0,
    /// 头部月钮：±1 月。
    MonthTrigger,
    /// 月面板：±1 月（面板保持展开）。
    MonthPanel,
    /// 头部年钮：±1 年（1900–2100 钳制）。
    YearTrigger,
    /// 年面板：±12 年翻页。
    YearPanel,
    /// 小时组：每档 ±1 时。
    Hour,
    /// 分钟组：每档 ±1 分（± 按钮仍 15 分一档）。
    Minute,
}

impl WheelZone {
    const COUNT: usize = 7;
}

/// 单个滚轮热点的累积器与冷却期尾随任务。
#[derive(Default)]
struct WheelSlot {
    pager: crate::ui::wheel::WheelPager,
    task: Option<Task<()>>,
}

/// 单个时间单位组（`− [输入框] + 单位`）。
struct TimeUnitSpec {
    zone: WheelZone,
    unit: &'static str,
    group_id: &'static str,
    unit_debug: &'static str,
    input_debug: &'static str,
    prev_id: &'static str,
    next_id: &'static str,
    prev_aria: &'static str,
    next_aria: &'static str,
    /// ± 按钮一次步进（时 1 / 分 15）；滚轮恒定每档 1。
    button_step: i32,
}

/// 月历格预计算数据（同一显示月只算一次：本地日期、农历副标签、节假日）。
#[derive(Clone)]
struct PickerCell {
    day: i64,
    year: i32,
    month: u32,
    day_number: u32,
    in_month: bool,
    lunar_label: String,
    holiday: Option<(bool, String)>,
}

/// 日期时间选择器实体（每次打开装载一次状态）。
pub struct DatePicker {
    open: bool,
    mode: DatePickerMode,
    panel: PickerPanel,
    /// 年份面板分页起点（12 年一页，1900–2100）。
    year_page_start: i32,
    /// 当前显示月（本地月首零点毫秒）。
    month: i64,
    /// 选中日（本地零点毫秒）。
    day: i64,
    hour: u32,
    minute: u32,
    /// 时分直接键入（± 按钮之外的输入通道）。
    hour_input: Entity<InputState>,
    minute_input: Entity<InputState>,
    /// 打开时回填；InputState 写入需要 Window，统一在 render 帧消费。
    hour_prefill: Option<String>,
    minute_prefill: Option<String>,
    /// 标题（「截止日期」/「开始日期」）。
    title: String,
    /// 各滚轮热点独立的累积器与尾随任务（下标对应 `WheelZone`）。
    wheel_zones: [WheelSlot; WheelZone::COUNT],
    /// 当前显示月的 42 格预计算（键 = 月首毫秒；切月/打开时重建）。
    grid: Option<(i64, Vec<PickerCell>)>,
    /// 焦点陷阱容器与关闭后归还目标。
    focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
    was_open: bool,
    /// R76：进出场姿态时钟（入场 250ms 落位、退场 100ms 淡出，与根级对话框同源）。
    motion: modal::ModalMotion,
}

fn local_date(ms: i64) -> NaiveDate {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now)
        .date_naive()
}

fn at_midnight(date: NaiveDate) -> i64 {
    date.and_hms_opt(0, 0, 0)
        .and_then(|naive| Local.from_local_datetime(&naive).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(now_ms)
}

fn month_start(ms: i64) -> i64 {
    let date = local_date(ms);
    let first = date.with_day(1).unwrap_or(date);
    at_midnight(first)
}

/// 月首平移（负 delta 用 div_euclid，避免跨年借位错月）。
fn shift_month(ms: i64, delta: i32) -> i64 {
    let date = local_date(ms);
    let total = date.year() * 12 + date.month0() as i32 + delta;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    NaiveDate::from_ymd_opt(year, month, 1)
        .map(at_midnight)
        .unwrap_or(ms)
}

/// 显示月/年切换后把选中日重锚到目标月份的同号日；超出月长夹到月末
/// （如 1 月 31 日切到 2 月 → 2 月 28/29 日），避免确认仍写回旧日期。
fn reanchor_day_in_month(day_ms: i64, year: i32, month: u32) -> i64 {
    let desired = local_date(day_ms).day();
    (1..=desired)
        .rev()
        .find_map(|day| NaiveDate::from_ymd_opt(year, month, day))
        .map(at_midnight)
        .unwrap_or(day_ms)
}

impl DatePicker {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hour_input = cx.new(|cx| InputState::new(window, cx).placeholder("HH"));
        let minute_input = cx.new(|cx| InputState::new(window, cx).placeholder("MM"));
        let today = date_utils::start_of_day(now_ms());
        Self {
            open: false,
            mode: DatePickerMode::DateTime,
            panel: PickerPanel::Calendar,
            year_page_start: date_utils::picker_year_page_start(local_date(today).year()),
            month: month_start(today),
            day: today,
            hour: 18,
            minute: 0,
            hour_input,
            minute_input,
            hour_prefill: None,
            minute_prefill: None,
            title: "选择日期".to_string(),
            wheel_zones: std::array::from_fn(|_| WheelSlot::default()),
            grid: None,
            focus: cx.focus_handle(),
            previous_focus: None,
            was_open: false,
            motion: modal::ModalMotion::default(),
        }
    }

    /// 打开选择器（日期 + 时间）：`initial` 为当前值（None = 未设置，默认今天 18:00）。
    pub fn open(&mut self, initial: Option<i64>, title: &str, cx: &mut Context<Self>) {
        self.open_with(DatePickerMode::DateTime, initial, title, cx);
    }

    /// 打开纯日期选择器（无时分行，确定回本地零点；Tauri `DatePicker` 同口径）。
    pub fn open_date_only(&mut self, initial: Option<i64>, title: &str, cx: &mut Context<Self>) {
        self.open_with(DatePickerMode::DateOnly, initial, title, cx);
    }

    fn open_with(
        &mut self,
        mode: DatePickerMode,
        initial: Option<i64>,
        title: &str,
        cx: &mut Context<Self>,
    ) {
        let now = now_ms();
        let day =
            date_utils::start_of_day(initial.unwrap_or_else(|| date_utils::start_of_day(now)));
        let (hour, minute) = initial
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
            .map(|dt| (dt.hour(), dt.minute()))
            .unwrap_or((18, 0));
        self.motion.open();
        self.open = true;
        self.mode = mode;
        self.panel = PickerPanel::Calendar;
        self.day = day;
        self.month = month_start(day);
        self.year_page_start = date_utils::picker_year_page_start(local_date(day).year());
        self.hour = hour;
        // 保留原分钟（不静默取整）；步进按钮按 15 分钟走。
        self.minute = minute;
        self.hour_prefill = Some(format!("{hour:02}"));
        self.minute_prefill = Some(format!("{minute:02}"));
        self.title = title.to_string();
        self.reset_wheels();
        // 每次打开重新取样节假日/农历（快照可能刚刷新）。
        self.grid = None;
        cx.notify();
    }

    /// 清空所有滚轮累积器并取消冷却期尾随任务（开关/确认/清除时调用）。
    fn reset_wheels(&mut self) {
        for slot in &mut self.wheel_zones {
            *slot = WheelSlot::default();
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.begin_leave(DatePickerEvent::Closed, cx);
    }

    /// R76：逻辑关闭立即生效（`is_open()` 当帧 false、事件立即发出），视觉进入
    /// 100ms 退场窗（遮罩 + 卡面淡出、卡面轻收 8px），窗口结束后下一帧收口归焦点；
    /// 减弱动效即时收口不进入退场窗。退场窗内重开会作废旧定时器（`seq` 守卫）。
    fn begin_leave(&mut self, event: DatePickerEvent, cx: &mut Context<Self>) {
        // 未打开（或被关闭后进入退场窗再按 Esc/点遮罩）一律 no-op：
        // 既不重复发事件，也绝不凭空起一段退场残影。
        if !self.open {
            return;
        }
        self.open = false;
        self.reset_wheels();
        cx.emit(event);
        let reduced = crate::theme::reduced_motion();
        let Some(seq) = self.motion.begin_leave() else {
            cx.notify();
            return;
        };
        cx.notify();
        if reduced {
            self.motion.settle();
            self.panel = PickerPanel::Calendar;
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(modal::LEAVE_MS))
                .await;
            this.update(cx, |this, cx| {
                if this.motion.still_leaving(seq) {
                    this.motion.settle();
                    this.panel = PickerPanel::Calendar;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 根层 Esc 兜底：焦点不在弹层内时也能关闭（与遮罩点击同语义）。
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.close(cx);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// R76 视觉退场窗（诊断/测试用）：`is_open()` 已为 false，但残影仍在淡出。
    pub fn is_leaving_visual(&self) -> bool {
        self.motion.is_leaving()
    }

    /// 文本输入框是否持有键盘焦点（宿主根级 Ctrl+Z 据此让位给字段撤销）。
    pub fn has_text_focus(&self, window: &Window, cx: &App) -> bool {
        if self.mode == DatePickerMode::DateOnly {
            return false;
        }
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        self.hour_input.read(cx).focus_handle(cx) == focused
            || self.minute_input.read(cx).focus_handle(cx) == focused
    }

    /// 步进小时：同时回写输入框，避免确认时用旧文本覆盖（曾导致 ± 按钮无效）。
    fn step_hour(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let current = self
            .hour_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .map(|hour| hour.min(23))
            .unwrap_or(self.hour);
        let next = (current as i32 + delta).rem_euclid(24) as u32;
        self.hour = next;
        self.hour_input.update(cx, |state, cx| {
            state.set_value(format!("{next:02}"), window, cx)
        });
        cx.notify();
    }

    /// 步进分钟（± 按钮 15 分钟一档、滚轮 1 分钟一档）：同样回写输入框。
    fn step_minute(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let current = self
            .minute_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .map(|minute| minute.min(59))
            .unwrap_or(self.minute);
        let next = (current as i32 + delta).rem_euclid(60) as u32;
        self.minute = next;
        self.minute_input.update(cx, |state, cx| {
            state.set_value(format!("{next:02}"), window, cx)
        });
        cx.notify();
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.mode == DatePickerMode::DateOnly {
            let value = Some(date_utils::start_of_day(self.day));
            self.begin_leave(DatePickerEvent::Picked(value), cx);
            return;
        }
        // 键入优先，越界钳制到合法时分（空/非数字回落步进值）。
        self.hour = self
            .hour_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .map(|hour| hour.min(23))
            .unwrap_or(self.hour);
        self.minute = self
            .minute_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .map(|minute| minute.min(59))
            .unwrap_or(self.minute);
        let date = local_date(self.day);
        let value = date
            .and_hms_opt(self.hour, self.minute, 0)
            .and_then(|naive| Local.from_local_datetime(&naive).single())
            .map(|dt| dt.timestamp_millis());
        self.begin_leave(DatePickerEvent::Picked(value), cx);
    }

    /// 把选中日同步到当前显示月（保留日号，月长不足夹到月末）。
    fn reanchor_day_to_view(&mut self) {
        let view = local_date(self.month);
        self.day = reanchor_day_in_month(self.day, view.year(), view.month());
    }

    /// 按滚轮/按键步数平移显示月，并同步年份分页起点。
    fn shift_view_month(&mut self, steps: i32, cx: &mut Context<Self>) {
        if steps == 0 {
            return;
        }
        self.month = shift_month(self.month, steps);
        self.reanchor_day_to_view();
        self.year_page_start = date_utils::picker_year_page_start(local_date(self.month).year());
        cx.notify();
    }

    /// 按滚轮步数平移显示年（保留月份，钳制在 1900–2100）。
    fn shift_view_year(&mut self, steps: i32, cx: &mut Context<Self>) {
        if steps == 0 {
            return;
        }
        let date = local_date(self.month);
        let year = date
            .year()
            .saturating_add(steps)
            .clamp(date_utils::PICKER_YEAR_MIN, date_utils::PICKER_YEAR_MAX);
        if year == date.year() {
            return;
        }
        let Some(next) = NaiveDate::from_ymd_opt(year, date.month(), 1).map(at_midnight) else {
            return;
        };
        self.month = next;
        self.reanchor_day_to_view();
        self.year_page_start = date_utils::picker_year_page_start(year);
        cx.notify();
    }

    /// 滚轮事件 → 纵向优先的像素位移（行/页折算同月历滚轮口径）。
    fn wheel_delta_px(event: &ScrollEvent) -> f32 {
        use crate::ui::wheel::DeltaUnit;
        let (unit, x, y) = match event.delta {
            ScrollDelta::Pixels(point) => {
                (DeltaUnit::Pixels, f32::from(point.x), f32::from(point.y))
            }
            ScrollDelta::Lines(point) => {
                if crate::ui::smooth_scroll::is_page_scroll(point) {
                    (
                        DeltaUnit::Pages,
                        if point.x == 0. { 0. } else { point.x.signum() },
                        if point.y == 0. { 0. } else { point.y.signum() },
                    )
                } else {
                    (DeltaUnit::Lines, point.x, point.y)
                }
            }
        };
        crate::ui::wheel::delta_px(unit, x, y)
    }

    /// 各区域滚轮统一入口：24px 累积 + 150ms 前后沿节流（同月历滚轮口径）。
    ///
    /// 热点区域命中即吞掉事件，避免冒泡到卡片再触发全局翻月；各区域使用独立
    /// `WheelSlot`，在时/分/月/年之间快速切换滚动时余量与冷却互不影响。
    fn handle_zone_wheel(
        &mut self,
        zone: WheelZone,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if zone == WheelZone::Calendar && self.panel != PickerPanel::Calendar {
            return;
        }
        let delta = Self::wheel_delta_px(event);
        if delta.abs() < 0.5 {
            // 热点区域的小幅抖动也要拦截，不能穿透到卡片翻月。
            if zone != WheelZone::Calendar {
                cx.stop_propagation();
            }
            return;
        }
        cx.stop_propagation();
        use crate::ui::wheel::Outcome;
        let index = zone as usize;
        let outcome = self.wheel_zones[index]
            .pager
            .input(delta, std::time::Instant::now());
        match outcome {
            Outcome::Step(0) => {}
            Outcome::Step(steps) => self.apply_wheel_steps(zone, steps, window, cx),
            Outcome::Deferred(after) => {
                if self.wheel_zones[index].task.is_none() {
                    let task = cx.spawn_in(window, async move |this, cx| {
                        cx.background_executor().timer(after).await;
                        this.update_in(cx, |this, window, cx| {
                            let steps = {
                                let slot = &mut this.wheel_zones[index];
                                slot.task = None;
                                slot.pager.flush(std::time::Instant::now())
                            };
                            if steps != 0 && this.open {
                                this.apply_wheel_steps(zone, steps, window, cx);
                            }
                        })
                        .ok();
                    });
                    self.wheel_zones[index].task = Some(task);
                }
            }
        }
        cx.notify();
    }

    /// 按热点区域应用滚轮步数（每区只改自己的值）。
    fn apply_wheel_steps(
        &mut self,
        zone: WheelZone,
        steps: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match zone {
            WheelZone::Calendar | WheelZone::MonthTrigger | WheelZone::MonthPanel => {
                self.shift_view_month(steps, cx);
                return;
            }
            WheelZone::YearTrigger => {
                self.shift_view_year(steps, cx);
                return;
            }
            WheelZone::YearPanel => {
                self.year_page_start = self
                    .year_page_start
                    .saturating_add(steps.saturating_mul(12))
                    .clamp(
                        date_utils::PICKER_YEAR_MIN,
                        date_utils::PICKER_YEAR_MAX - 11,
                    );
            }
            WheelZone::Hour | WheelZone::Minute => {
                self.step_time_unit(zone, steps, window, cx);
                return;
            }
        }
        cx.notify();
    }

    /// 时间单位步进分派（按钮与滚轮共用；步长由调用方决定）。
    fn step_time_unit(
        &mut self,
        zone: WheelZone,
        delta: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if zone == WheelZone::Hour {
            self.step_hour(delta, window, cx);
        } else {
            self.step_minute(delta, window, cx);
        }
    }

    /// 单个日期格（月历 6×7）：公历日 + 农历/节气/节日副标签 + 休/班徽标（对齐 Tauri picker-calendar）。
    fn day_cell(
        &self,
        p: &Palette,
        index: usize,
        cell: &PickerCell,
        today: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let day = cell.day;
        let is_today = day == today;
        let is_selected = self.day == day;
        let lunar_label = &cell.lunar_label;
        let holiday = cell.holiday.as_ref();
        let is_off_day = holiday.is_some_and(|(is_holiday, _)| *is_holiday);
        let mut cell_el = div()
            .id(("picker-day", index))
            .debug_selector(move || format!("picker-day-{index}"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "{}年{}月{}日{}",
                cell.year,
                cell.month,
                cell.day_number,
                if lunar_label.is_empty() {
                    String::new()
                } else {
                    format!(" {lunar_label}")
                }
            )))
            .aria_toggled(is_selected.into())
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(1.))
            .w(px(CELL))
            .h(px(CELL_HEIGHT))
            .rounded(px(crate::theme::radius_control()))
            .cursor_pointer()
            .text_color(if is_selected {
                p.on_accent
            } else if is_today {
                p.accent
            } else if cell.in_month {
                p.ink
            } else {
                p.faint
            })
            .bg(if is_selected {
                p.accent
            } else if is_today || is_off_day {
                p.accent_soft()
            } else if holiday.is_some() {
                p.hover
            } else {
                p.hover.opacity(0.)
            })
            .hover(move |style| {
                if is_selected {
                    style
                } else {
                    style.bg(p.hover)
                }
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.day = day;
                cx.notify();
            }));
        if let Some((is_holiday, _)) = holiday {
            cell_el = cell_el.child(
                div()
                    .absolute()
                    .top(px(1.))
                    .right(px(1.))
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(crate::theme::radius_pill()))
                    .bg(if *is_holiday {
                        p.holiday_bg()
                    } else {
                        p.workday_bg()
                    })
                    .text_size(crate::theme::font(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.calendar_badge_fg())
                    .child(if *is_holiday { "休" } else { "班" }),
            );
        }
        cell_el
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .child(cell.day_number.to_string()),
            )
            .child(
                div()
                    .max_w(px(CELL - 2.))
                    .min_h(px(12.))
                    .truncate()
                    .text_size(crate::theme::font(10.))
                    .text_color(if is_selected {
                        p.on_accent.opacity(0.9)
                    } else if is_today {
                        p.accent
                    } else {
                        p.muted
                    })
                    .when(!cell.in_month, |style| style.opacity(0.5))
                    .child(lunar_label.clone()),
            )
            .into_any_element()
    }

    /// 头部月/年触发钮（当前值 + 下箭头；展开态强调描边）。
    fn header_trigger(
        &self,
        p: &Palette,
        kind: PickerPanel,
        label: String,
        aria: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.panel == kind;
        let debug_id = if kind == PickerPanel::Month {
            "picker-month-trigger"
        } else {
            "picker-year-trigger"
        };
        let zone = if kind == PickerPanel::Month {
            WheelZone::MonthTrigger
        } else {
            WheelZone::YearTrigger
        };
        div()
            .id(debug_id)
            .debug_selector(move || debug_id.to_string())
            .role(Role::Button)
            .aria_label(aria)
            .aria_toggled(active.into())
            .tab_index(0)
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .h(px(28.))
            .px(px(SPACE_MD))
            .rounded(px(crate::theme::radius_control()))
            .border_1()
            .border_color(if active { p.accent } else { p.stroke })
            .focus_visible(move |style| {
                if active {
                    style.border_color(p.ink)
                } else {
                    style.border_color(p.accent)
                }
            })
            .bg(if active { p.accent_soft() } else { p.control })
            .text_size(crate::theme::font(FONT_XS))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active { p.accent } else { p.ink })
            .cursor_pointer()
            .hover(move |style| style.bg(p.hover))
            .child(label)
            .child(widgets::icon(
                "icons/chevron-down.svg",
                12.,
                if active { p.accent } else { p.muted },
            ))
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.panel = if this.panel == kind {
                    PickerPanel::Calendar
                } else {
                    kind
                };
                cx.notify();
            }))
            // 悬停月/年钮滚轮仅调自己，吞掉事件不再冒泡到卡片翻月。
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, window, cx| {
                this.handle_zone_wheel(zone, event, window, cx)
            }))
            .into_any_element()
    }

    /// 月选择面板：12 个月 3×4 网格（Tauri `Select` 月份项同集）。
    fn month_panel(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let year = local_date(self.month).year();
        let current = local_date(self.month).month();
        let mut grid = div()
            .id("picker-month-panel")
            .debug_selector(|| "picker-month-panel".to_string())
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(SPACE_SM))
            // 月面板展开时滚轮切月（面板保持展开），不与时分/年钮串扰。
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.handle_zone_wheel(WheelZone::MonthPanel, event, window, cx)
            }));
        for row in 0..3 {
            let mut line = div().flex().justify_center().gap(px(SPACE_SM));
            for column in 0..4 {
                let m = row * 4 + column + 1;
                let active = m == current;
                line = line.child(
                    div()
                        .id(("picker-month-option", m))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("{m}月")))
                        .aria_toggled(active.into())
                        .tab_index(0)
                        .w(px(68.))
                        .h(px(38.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(if active { p.accent } else { p.stroke })
                        .focus_visible(move |style| {
                            if active {
                                style.border_color(p.ink)
                            } else {
                                style.border_color(p.accent)
                            }
                        })
                        .bg(if active { p.accent } else { p.control })
                        .text_size(crate::theme::font(FONT_XS))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active { p.on_accent } else { p.ink })
                        .cursor_pointer()
                        .hover(move |style| if active { style } else { style.bg(p.hover) })
                        .child(format!("{m}月"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.month = NaiveDate::from_ymd_opt(year, m, 1)
                                .map(at_midnight)
                                .unwrap_or(this.month);
                            this.reanchor_day_to_view();
                            this.year_page_start = date_utils::picker_year_page_start(year);
                            this.panel = PickerPanel::Calendar;
                            cx.notify();
                        })),
                );
            }
            grid = grid.child(line);
        }
        grid.into_any_element()
    }

    /// 年选择面板：1900–2100 按 12 年一页（Tauri `WaitVirtualizedSelect` 同范围）。
    fn year_panel(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let start = self.year_page_start;
        let end = (start + 11).min(date_utils::PICKER_YEAR_MAX);
        let current = local_date(self.month).year();
        let current_month = local_date(self.month).month();
        let mut nav = div().flex().items_center().justify_between().child(
            widgets::icon_button(
                p,
                "picker-year-prev-page",
                "icons/chevron-left.svg",
                16.,
                false,
            )
            .aria_label("上一页年份")
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.year_page_start = (this.year_page_start - 12).max(date_utils::PICKER_YEAR_MIN);
                cx.notify();
            })),
        );
        nav = nav
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(format!("{start} – {end}")),
            )
            .child(
                widgets::icon_button(
                    p,
                    "picker-year-next-page",
                    "icons/chevron-right.svg",
                    16.,
                    false,
                )
                .aria_label("下一页年份")
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.year_page_start =
                        (this.year_page_start + 12).min(date_utils::PICKER_YEAR_MAX - 11);
                    cx.notify();
                })),
            );
        let mut grid = div().flex().flex_col().gap(px(SPACE_SM));
        for row in 0..4 {
            let mut line = div().flex().justify_center().gap(px(SPACE_SM));
            for column in 0..3 {
                let year = start + row * 3 + column;
                if year > date_utils::PICKER_YEAR_MAX {
                    continue;
                }
                let active = year == current;
                line = line.child(
                    div()
                        .id(("picker-year-option", year as usize))
                        .debug_selector(move || format!("picker-year-option-{year}"))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("{year}年")))
                        .aria_toggled(active.into())
                        .tab_index(0)
                        .w(px(92.))
                        .h(px(38.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(if active { p.accent } else { p.stroke })
                        .focus_visible(move |style| {
                            if active {
                                style.border_color(p.ink)
                            } else {
                                style.border_color(p.accent)
                            }
                        })
                        .bg(if active { p.accent } else { p.control })
                        .text_size(crate::theme::font(FONT_XS))
                        .font_weight(if active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if active { p.on_accent } else { p.ink })
                        .cursor_pointer()
                        .hover(move |style| if active { style } else { style.bg(p.hover) })
                        .child(format!("{year}年"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.month = NaiveDate::from_ymd_opt(year, current_month, 1)
                                .map(at_midnight)
                                .unwrap_or(this.month);
                            this.reanchor_day_to_view();
                            this.year_page_start = date_utils::picker_year_page_start(year);
                            this.panel = PickerPanel::Calendar;
                            cx.notify();
                        })),
                );
            }
            grid = grid.child(line);
        }
        div()
            .id("picker-year-panel")
            .debug_selector(|| "picker-year-panel".to_string())
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            // 年面板展开时滚轮整页翻 12 年（与翻页按钮同边界）。
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.handle_zone_wheel(WheelZone::YearPanel, event, window, cx)
            }))
            .child(nav)
            .child(grid)
            .into_any_element()
    }

    /// 单个时间单位组：`− [输入框] + 单位`。
    ///
    /// 整组监听滚轮：悬停在按钮/输入框/单位任意处都按每档 1 步进本单位并吞掉事件，
    /// 不冒泡到卡片翻月；± 按钮仍按 `button_step`（时 1 / 分 15）步进。
    fn time_unit_group(
        p: &Palette,
        cx: &mut Context<Self>,
        spec: TimeUnitSpec,
        input: &Entity<InputState>,
    ) -> AnyElement {
        let zone = spec.zone;
        let button_step = spec.button_step;
        let group_id = spec.group_id;
        let unit_debug = spec.unit_debug;
        let input_debug = spec.input_debug;
        let prev_id = spec.prev_id;
        let next_id = spec.next_id;
        let prev_aria = spec.prev_aria;
        let next_aria = spec.next_aria;
        let unit = spec.unit;

        div()
            .id(group_id)
            .debug_selector(move || group_id.to_string())
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, window, cx| {
                this.handle_zone_wheel(zone, event, window, cx)
            }))
            .child(
                widgets::icon_button(p, prev_id, "icons/minus.svg", 24., false)
                    .debug_selector(move || prev_id.to_string())
                    .aria_label(prev_aria)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_time_unit(zone, -button_step, window, cx)
                    })),
            )
            .child(
                div()
                    .debug_selector(move || input_debug.to_string())
                    .w(px(44.))
                    .h(px(30.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .child(
                        div().flex().items_center().h_full().child(
                            crate::ui::field::input(input)
                                .appearance(false)
                                .bordered(false),
                        ),
                    ),
            )
            .child(
                widgets::icon_button(p, next_id, "icons/plus.svg", 24., false)
                    .debug_selector(move || next_id.to_string())
                    .aria_label(next_aria)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.step_time_unit(zone, button_step, window, cx)
                    })),
            )
            .child(
                div()
                    .debug_selector(move || unit_debug.to_string())
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(unit),
            )
            .into_any_element()
    }

    fn render_overlay(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let month = local_date(self.month);
        let needs_grid = self
            .grid
            .as_ref()
            .is_none_or(|(cached_month, _)| *cached_month != self.month);
        if needs_grid {
            let offset = month.weekday().num_days_from_monday() as i64;
            let grid_start = date_utils::add_days(self.month, -offset);
            let cells = (0..42)
                .map(|index| {
                    let day = date_utils::add_days(grid_start, index as i64);
                    let dt = local_date(day);
                    PickerCell {
                        day,
                        year: dt.year(),
                        month: dt.month(),
                        day_number: dt.day(),
                        in_month: dt.month() == month.month() && dt.year() == month.year(),
                        lunar_label: crate::lunar::day_sub_label(dt).unwrap_or_default(),
                        holiday: holiday_for(&date_utils::day_key(day)),
                    }
                })
                .collect();
            self.grid = Some((self.month, cells));
        }
        let today = date_utils::start_of_day(crate::logic::today_zero());
        let cells = &self
            .grid
            .as_ref()
            .expect("picker grid built for current month")
            .1;

        let mut grid = div().flex().flex_col().gap(px(2.));
        for row in 0..6 {
            let mut line = div().flex().justify_center().gap(px(2.));
            for column in 0..7 {
                let index = row * 7 + column;
                line = line.child(self.day_cell(p, index, &cells[index], today, cx));
            }
            grid = grid.child(line);
        }

        let mut weekday = div().flex().justify_center().gap(px(2.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekday = weekday.child(
                div()
                    .w(px(CELL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(label),
            );
        }

        // 时间行两组各自成块：`− [时] + 时` 与 `− [分] + 分`。
        let time_row = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SPACE_MD))
            .child(Self::time_unit_group(
                p,
                cx,
                TimeUnitSpec {
                    zone: WheelZone::Hour,
                    unit: "时",
                    group_id: "picker-hour-group",
                    unit_debug: "picker-hour-unit",
                    input_debug: "picker-hour-input",
                    prev_id: "picker-hour-prev",
                    next_id: "picker-hour-next",
                    prev_aria: "上一小时",
                    next_aria: "下一小时",
                    button_step: 1,
                },
                &self.hour_input,
            ))
            .child(Self::time_unit_group(
                p,
                cx,
                TimeUnitSpec {
                    zone: WheelZone::Minute,
                    unit: "分",
                    group_id: "picker-minute-group",
                    unit_debug: "picker-minute-unit",
                    input_debug: "picker-minute-input",
                    prev_id: "picker-minute-prev",
                    next_id: "picker-minute-next",
                    prev_aria: "减少 15 分钟",
                    next_aria: "增加 15 分钟",
                    button_step: 15,
                },
                &self.minute_input,
            ));

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(SPACE_SM))
            .child(
                widgets::icon_button(p, "picker-prev", "icons/chevron-left.svg", 16., false)
                    .aria_label("上个月")
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.shift_view_month(-1, cx);
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(self.header_trigger(
                        p,
                        PickerPanel::Month,
                        format!("{}月", month.month()),
                        "选择月份",
                        cx,
                    ))
                    .child(self.header_trigger(
                        p,
                        PickerPanel::Year,
                        format!("{}年", month.year()),
                        "选择年份",
                        cx,
                    )),
            )
            .child(
                widgets::icon_button(p, "picker-next", "icons/chevron-right.svg", 16., false)
                    .aria_label("下个月")
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.shift_view_month(1, cx);
                    })),
            );

        let body: AnyElement = match self.panel {
            PickerPanel::Month => self.month_panel(p, cx),
            PickerPanel::Year => self.year_panel(p, cx),
            PickerPanel::Calendar => div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(weekday)
                .child(grid)
                .into_any_element(),
        };

        let panel_key = match self.panel {
            PickerPanel::Calendar => "calendar",
            PickerPanel::Month => "month",
            PickerPanel::Year => "year",
        };
        // R76：面板切换（月历↔月选择↔年选择）轻过渡 160ms `switch_reveal`，与设置分区/
        // 日历密度档同档；按面板键重播。月份翻页/滚轮扫月保持即时（连续滚动不闪白）。
        let body = if crate::theme::reduced_motion() {
            body
        } else {
            div()
                .relative()
                .w_full()
                .child(body)
                .with_animation(
                    ElementId::Name(format!("date-picker-panel-{panel_key}").into()),
                    Animation::new(std::time::Duration::from_millis(
                        crate::ui::motion::SWITCH_MS,
                    )),
                    |panel, progress| {
                        let (opacity, offset) = crate::ui::motion::switch_reveal(progress);
                        panel.opacity(opacity).top(px(offset))
                    },
                )
                .into_any_element()
        };

        let date_only = self.mode == DatePickerMode::DateOnly;
        let card = widgets::card(p)
            .id("date-picker-card")
            .w(px(368.))
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .p(px(SPACE_LG))
            .when(!self.title.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.muted)
                        .child(self.title.clone()),
                )
            })
            .child(header)
            .child(body)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_MD))
                    .child(
                        widgets::button(p, "picker-today", "今天", ButtonKind::Ghost).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let today = date_utils::start_of_day(crate::logic::today_zero());
                                this.month = month_start(today);
                                this.year_page_start =
                                    date_utils::picker_year_page_start(local_date(today).year());
                                this.day = today;
                                this.panel = PickerPanel::Calendar;
                                cx.notify();
                            }),
                        ),
                    )
                    .when(!date_only, |row| row.child(time_row)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_SM))
                    .child(
                        widgets::button(p, "picker-clear", "清除", ButtonKind::Ghost).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.begin_leave(DatePickerEvent::Picked(None), cx);
                            }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .child(
                                widgets::button(p, "picker-cancel", "取消", ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.close(cx)
                                    })),
                            )
                            .child(
                                widgets::button(p, "picker-confirm", "确定", ButtonKind::Primary)
                                    .debug_selector(|| "picker-confirm".to_string())
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.confirm(cx)
                                    })),
                            ),
                    ),
            );

        div()
            .id("date-picker-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：滚动事件不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(modal::scrim_bg(p, &self.motion))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| this.close(cx)),
            )
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .child(
                div()
                    .id("date-picker-card-trap")
                    .focus_trap("date-picker-card-trap", &self.focus)
                    .role(Role::Dialog)
                    .aria_label(self.title.clone())
                    // 卡片内按下/按键不再冒泡到遮罩（此前空 listener 不是吞事件）。
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                        this.handle_zone_wheel(WheelZone::Calendar, event, window, cx)
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                        // 月历键盘：方向键按天/周移动（跨月自动翻月），Home/End 到
                        // 本周首末日，Enter 直接确定。与 Argus 模态层 Enter 应用、
                        // 列表方向键巡检同口径；Esc 先退月/年面板再关闭。
                        if event.keystroke.key == "escape" {
                            if this.panel != PickerPanel::Calendar {
                                this.panel = PickerPanel::Calendar;
                            } else {
                                this.close(cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        if this.panel != PickerPanel::Calendar {
                            return;
                        }
                        let day_step = match event.keystroke.key.as_str() {
                            "left" => -1,
                            "right" => 1,
                            "up" => -7,
                            "down" => 7,
                            "home" => {
                                this.day = date_utils::start_of_week(this.day);
                                this.month = month_start(this.day);
                                this.year_page_start =
                                    date_utils::picker_year_page_start(local_date(this.day).year());
                                cx.notify();
                                cx.stop_propagation();
                                return;
                            }
                            "end" => {
                                this.day =
                                    date_utils::add_days(date_utils::start_of_week(this.day), 6);
                                this.month = month_start(this.day);
                                this.year_page_start =
                                    date_utils::picker_year_page_start(local_date(this.day).year());
                                cx.notify();
                                cx.stop_propagation();
                                return;
                            }
                            "enter" => {
                                this.confirm(cx);
                                cx.stop_propagation();
                                return;
                            }
                            _ => return,
                        };
                        this.day = date_utils::add_days(this.day, day_step);
                        this.month = month_start(this.day);
                        this.year_page_start =
                            date_utils::picker_year_page_start(local_date(this.day).year());
                        cx.notify();
                        cx.stop_propagation();
                    }))
                    .child(modal::animated_card(&self.motion, "date-picker-card", card)),
            )
            .into_any_element()
    }
}

impl Render for DatePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            if self.motion.is_leaving() {
                // R76 退场窗：逻辑已关（is_open=false），继续按姿态绘制静态淡出帧；
                // 焦点归还推迟到退场结束后的下一帧。
                let p = Palette::current(cx);
                return self.render_overlay(&p, cx);
            }
            if self.was_open {
                self.was_open = false;
                if let Some(previous) = self.previous_focus.take() {
                    previous.focus(window, cx);
                }
            }
            return div().into_any_element();
        }
        if !self.was_open {
            self.was_open = true;
            self.previous_focus = window.focused(cx);
        }
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
        // 打开时回填时分输入（InputState 写入需要 Window，放渲染帧做一次）。
        if self.mode == DatePickerMode::DateTime {
            if let Some(text) = self.hour_prefill.take() {
                self.hour_input
                    .update(cx, |state, cx| state.set_value(&text, window, cx));
            }
            if let Some(text) = self.minute_prefill.take() {
                self.minute_input
                    .update(cx, |state, cx| state.set_value(&text, window, cx));
            }
        } else {
            self.hour_prefill = None;
            self.minute_prefill = None;
        }
        let p = Palette::current(cx);
        self.render_overlay(&p, cx)
    }
}

fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_default()
}
