//! 任务新建抽屉（M3）。
//!
//! 对齐 React 蓝本 `apps/desktop-tauri/src/features/todo/desktop/task-create-drawer.tsx`
//! 与规格 `docs/18a-2-ui-parity-inventory-content.md` §12；本批落地：
//! 标题（占位「准备做什么？」/autofocus/Enter 提交）、属性两行（优先级/状态/项目、
//! 截止/开始/预计时长，均就地弹菜单且未填时给虚线「+ 项目」式空态）、描述
//! （96px 多行）、标签 chip 多选、子任务/提醒、模板预填、底部取消 + 创建。
//!
//! 隐藏约束（GPUI Kit 0.11 口径，与 `views/detail.rs` 同源）：
//! - `InputEvent` 只有 Change / PressEnter / Focus / Blur，**没有 Escape**
//!   （gpui-base 里 escape 被 Input 内部消费），因此抽屉打开时会注册 App 级
//!   `intercept_keystrokes` 拦截器先于焦点链处理 Esc；根级 `on_key_down` 作兜底。
//! - 抽屉是 app 根 flex-col 的最后一个 child，自己用绝对定位从标题栏下沿铺满
//!   根级 overlay（遮罩/面板都让位 48px 工具栏，窗控与搜索始终可点）；右侧浮卡
//!   宽 560，右/下留 `paper_gap`，圆角/描边/纸面层/阴影与纸面及详情栏同源；
//! - 草稿只写本地 state：取消/关闭不产生行，创建成功才 `business_api::create_todo_task`
//!   并按选中顺序逐条 `create_todo_task_label`，最后 `app.request_reload` 收敛列表；
//! - 每次 `open` 重算默认值（跨零点正确），`close` 清空草稿（下一次打开是全新草稿）。

use crate::logic;
use crate::theme::{self, Palette, PaletteId};
use crate::ui::menu::{self as orbit_menu, MenuItem as OrbitMenuItem, MenuItems};
use crate::ui::motion;
use crate::ui::tokens::{
    FONT_LG, FONT_XS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, SPACE_XXL,
};
use crate::ui::widgets;
use gpui_kit::Role;
use gpui_kit::base::Disableable as _;
use gpui_kit::base::ElementExt as _;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::api::business_api;
use orbit_core::models::business::{
    TodoLabel, TodoLabelCreateInput, TodoProject, TodoReminderCreateInput, TodoSubtaskCreateInput,
    TodoTaskCreateInput, TodoTaskLabelCreateInput,
};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::views::date_picker::{DatePicker, DatePickerEvent};
use crate::views::repeat_editor::{RepeatDraft, RepeatEditor, RepeatEditorEvent};

/// 抽屉宽度：规格 max-w-xl = 576px，取 560 留出圆角观感（与详情抽屉同档）。
const DRAWER_WIDTH: f32 = 560.0;

/// 优先级六档文案（React PRIORITY_LABELS 同序）。
const PRIORITY_LABELS: [&str; 6] = ["无", "低", "中", "高", "紧急", "立即处理"];

/// 状态三档（键 + 中文文案，React STATUS_LABELS 同序）。
const STATUS_OPTIONS: [(&str, &str); 3] =
    [("pending", "待办"), ("doing", "进行中"), ("done", "已完成")];

fn mask_color() -> Hsla {
    crate::theme::modal_scrim()
}

fn hsla(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

/// 解析项目/标签的 `hex_color`（形如 `#3B82F6`），失败回落给定颜色。
fn project_color(hex: &str, fallback: Hsla) -> Hsla {
    hex.trim()
        .trim_start_matches('#')
        .parse::<u32>()
        .ok()
        .map(hsla)
        .unwrap_or(fallback)
}

/// 本地某天的整点（单测用；`day_offset` 相对今天）。
#[cfg(test)]
fn local_at(day_offset: i64, hour: u32, minute: u32) -> i64 {
    use chrono::TimeZone as _;
    let date = (chrono::Local::now() + chrono::Duration::days(day_offset)).date_naive();
    date.and_hms_opt(hour, minute, 0)
        .and_then(|naive| chrono::Local.from_local_datetime(&naive).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| chrono::Local::now().timestamp_millis() + 3_600_000)
}

/// 持续提醒间隔档位（分钟；与详情/设置同序）。
const REMINDER_INTERVAL_CHOICES: [i64; 6] = [1, 5, 10, 15, 30, 60];

/// 持续提醒间隔文案（每 N 分钟 / 每 N 小时）。
fn format_reminder_interval(minutes: i64) -> String {
    let minutes = minutes.max(1);
    if minutes % 60 == 0 {
        format!("每 {} 小时", minutes / 60)
    } else {
        format!("每 {} 分钟", minutes)
    }
}

/// 预计时长输入解析：正整数分钟才有效（React `parseDurationMinutes` 简化口径）。
fn parse_duration_minutes(value: &str) -> Option<i64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let minutes: i64 = value.parse().ok()?;
    (minutes > 0).then_some(minutes)
}

fn status_index(status: &str) -> usize {
    match status {
        "doing" => 1,
        "done" => 2,
        _ => 0,
    }
}

fn status_label(status: &str) -> &'static str {
    STATUS_OPTIONS
        .iter()
        .find(|(key, _)| *key == status)
        .map(|(_, label)| *label)
        .unwrap_or("待办")
}

fn status_colors(p: &Palette) -> [Hsla; 3] {
    [p.muted, p.accent, p.success()]
}

/// 新建抽屉日期选择器的本次写回目标（R60：开始/截止/重复结束）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum CreatePickerTarget {
    Start,
    Due,
    RepeatEnd,
}

/// 右侧任务新建抽屉（overlay 面板）。
pub struct CreateDrawer {
    handle: Handle,
    app: WeakEntity<crate::app::OrbitApp>,
    _palette: PaletteId,
    open: bool,
    /// 打开序号：每次 `open` 递增，作入场动效 key 重播（关闭即卸载，无退场保持）。
    open_seq: u64,
    pool: Option<SqlitePool>,
    projects: Vec<TodoProject>,
    labels: Vec<TodoLabel>,
    title: Entity<InputState>,
    description: Entity<TextareaState>,
    /// 描述编辑态（false = Markdown 展示态，点击进入编辑；Tauri 双态同口径）。
    desc_editing: bool,
    duration: Entity<InputState>,
    /// 选中的标签 id（提交时按此顺序逐条建 task_label）。
    selected_labels: Vec<i64>,
    /// 新建标签输入（回车即创建并选中；Tauri 标签弹层内的「新建标签」同入口）。
    new_label: Entity<InputState>,
    /// 草稿子任务标题（提交建任务后逐条落库，position 按顺序）。
    subtasks: Vec<String>,
    subtask_input: Entity<InputState>,
    /// 草稿提醒（绝对毫秒；None = 不提醒）。
    reminder_at: Option<i64>,
    /// 草稿提醒是否开启「持续提醒」（到期未完成按间隔再提醒）。
    reminder_constant: bool,
    /// 持续提醒间隔（分钟；开启持续提醒时生效）。
    reminder_interval_min: i64,
    /// 日期时间选择器（开始/截止/重复结束共用；`picker_target` 标记应用目标）。
    date_picker: Entity<DatePicker>,
    picker_target: CreatePickerTarget,
    project_id: Option<i64>,
    priority: i32,
    status: String,
    due_date: Option<i64>,
    start_date: Option<i64>,
    /// 视图默认注入：我的一天日期 / 收藏标记（Tauri view-create-defaults 同口径）。
    my_day_date: Option<i64>,
    is_favorite: bool,
    /// 重复规则：mode 0=不重复 / 1=天 / 2=周 / 3=月 / 4=年；weekdays 仅每周档。
    repeat_mode: i32,
    repeat_after: i64,
    repeat_weekdays: i32,
    repeat_end_type: i32,
    repeat_end_param: i64,
    repeat_from_done: i32,
    repeat_month_mode: i32,
    repeat_nth_week: i32,
    /// 完整重复规则编辑器（内联卡片；与详情共用）。
    repeat_editor: Entity<RepeatEditor>,
    repeat_open: bool,
    submitting: bool,
    error: Option<String>,
    confirm_discard: bool,
    /// 抽屉卡面焦点陷阱（Tab 循环不逃出抽屉）。
    focus: FocusHandle,
    /// 抽屉正文滚动句柄（Argus 自绘滚动条 + 滚轮滑行）。
    scroll: ScrollHandle,
    /// 打开期间的 App 级 Esc 拦截器：焦点在输入框内时 Input 会吞掉 escape，
    /// 根级 on_key_down 收不到；与命令面板/搜索浮层同口径先于焦点链处理。
    escape_interceptor: Option<Subscription>,
    subscriptions: Vec<Subscription>,
    /// 视觉退场起点（非阻塞残影）：`open` 已立即 false、草稿清空、根焦点立即恢复。
    leaving_at: Option<std::time::Instant>,
    /// 离场代次：窗内重开/再关时递增，旧定时器据此自弃不误拆新会话。
    leave_seq: u64,
    /// 关闭瞬间的标题文本快照（`reset_draft` 前捕获；残影不渲染 `self.title` 实体）。
    exit_title: String,
}

impl CreateDrawer {
    pub fn new(
        handle: Handle,
        app: WeakEntity<crate::app::OrbitApp>,
        palette: PaletteId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("准备做什么？"));
        let description = cx
            .new(|cx| TextareaState::new(window, cx).placeholder("补充背景、验收标准或参考链接…"));
        let duration = cx.new(|cx| InputState::new(window, cx).placeholder("未设置"));
        let subtask_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("添加子任务，回车确认"));
        let new_label = cx.new(|cx| InputState::new(window, cx).placeholder("新建标签，回车添加"));
        let date_picker = cx.new(|cx| DatePicker::new(window, cx));
        let repeat_editor = cx.new(|cx| RepeatEditor::new(window, cx));

        let mut this = Self {
            handle,
            app,
            _palette: palette,
            open: false,
            open_seq: 0,
            pool: None,
            projects: Vec::new(),
            labels: Vec::new(),
            title,
            description,
            desc_editing: false,
            duration,
            selected_labels: Vec::new(),
            new_label,
            subtasks: Vec::new(),
            subtask_input,
            reminder_at: None,
            reminder_constant: false,
            reminder_interval_min: logic::default_constant_interval_min(
                crate::settings::load().constant_interval_ms,
            ),
            date_picker: date_picker.clone(),
            picker_target: CreatePickerTarget::Due,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            due_date: None,
            start_date: None,
            my_day_date: None,
            is_favorite: false,
            repeat_mode: 0,
            repeat_after: 1,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            repeat_editor: repeat_editor.clone(),
            repeat_open: false,
            submitting: false,
            error: None,
            confirm_discard: false,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            escape_interceptor: None,
            subscriptions: Vec::new(),
            leaving_at: None,
            leave_seq: 0,
            exit_title: String::new(),
        };
        let subscription = cx.subscribe_in(
            &this.title,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    // 实时 200 字符上限（Tauri 新建抽屉 maxLength=200）：超限即钳回。
                    let value = input.read(cx).value().to_string();
                    if value.chars().count() > logic::TASK_TITLE_MAX_CHARS {
                        let clamped = logic::clamp_chars(&value, logic::TASK_TITLE_MAX_CHARS);
                        input.update(cx, |state, cx| state.set_value(clamped, window, cx));
                    }
                    // R84：开始修正输入即收起上一次校验/提交错误，避免过期红条滞留。
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.submit(window, cx);
                }
                _ => {}
            },
        );
        this.subscriptions.push(subscription);
        let sub_sub = cx.subscribe_in(
            &this.subtask_input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && !input.read(cx).is_composing()
                {
                    this.submit_subtask(window, cx);
                }
            },
        );
        this.subscriptions.push(sub_sub);
        let label_sub = cx.subscribe_in(
            &this.new_label,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && !input.read(cx).is_composing()
                {
                    this.create_label_from_input(window, cx);
                }
            },
        );
        this.subscriptions.push(label_sub);
        let desc_sub = cx.subscribe_in(
            &this.description,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    // 实时 5000 字符上限（Tauri textarea maxLength）：超限即钳回。
                    let value = input.read(cx).value().to_string();
                    if value.chars().count() > logic::DESCRIPTION_MAX_CHARS {
                        let clamped = logic::clamp_description(&value);
                        input.update(cx, |state, cx| state.set_value(clamped, window, cx));
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { secondary, .. }
                    if *secondary && !input.read(cx).is_composing() =>
                {
                    this.finish_desc_edit(cx);
                    let focus = this.focus.clone();
                    window.focus(&focus, cx);
                }
                _ => {}
            },
        );
        this.subscriptions.push(desc_sub);
        let picker_sub = cx.subscribe_in(
            &date_picker,
            window,
            |this, _, event: &DatePickerEvent, _window, cx| {
                if let DatePickerEvent::Picked(value) = event {
                    match this.picker_target {
                        CreatePickerTarget::Start => this.set_start_date(*value, cx),
                        CreatePickerTarget::Due => this.set_due_date(*value, cx),
                        CreatePickerTarget::RepeatEnd => {
                            let editor = this.repeat_editor.clone();
                            editor.update(cx, |editor, cx| editor.set_end_date(*value, cx));
                        }
                    }
                    cx.notify();
                }
            },
        );
        this.subscriptions.push(picker_sub);
        let repeat_sub = cx.subscribe_in(
            &repeat_editor,
            window,
            |this, _, event: &RepeatEditorEvent, _window, cx| match event {
                RepeatEditorEvent::Applied(draft) => {
                    this.repeat_open = false;
                    this.set_repeat_full(*draft, cx);
                    cx.notify();
                }
                RepeatEditorEvent::Cancelled => {
                    this.repeat_open = false;
                    cx.notify();
                }
                RepeatEditorEvent::RequestEndDate(current) => {
                    this.open_repeat_end_picker(*current, cx);
                }
            },
        );
        this.subscriptions.push(repeat_sub);
        this
    }

    /// 打开抽屉并按主壳传入的默认值重算草稿（跨零点时 start/due 默认值随打开时刻正确）。
    // 参数即抽屉的完整初始态（库/项目/标签/默认值/起点），拆结构体只会把组装推给调用点。
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        &mut self,
        pool: SqlitePool,
        projects: Vec<TodoProject>,
        labels: Vec<TodoLabel>,
        default_project: Option<i64>,
        default_due: Option<i64>,
        default_start: Option<i64>,
        default_my_day: Option<i64>,
        default_favorite: bool,
        preset: Option<logic::TemplatePayload>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_seq += 1;
        self.leaving_at = None;
        self.open = true;
        self.open_seq = self.open_seq.wrapping_add(1);
        self.escape_interceptor = None;
        self.install_escape_interceptor(cx);
        self.pool = Some(pool);
        self.projects = projects;
        self.labels = labels;
        self.project_id = default_project;
        self.due_date = default_due;
        self.start_date = default_start
            .map(crate::date_utils::start_of_day)
            .or_else(|| Some(logic::today_zero()));
        self.my_day_date = default_my_day;
        self.is_favorite = default_favorite;
        self.priority = 0;
        self.status = "pending".to_string();
        self.repeat_mode = 0;
        self.repeat_after = 1;
        self.repeat_weekdays = 0;
        self.repeat_end_type = 0;
        self.repeat_end_param = 0;
        self.repeat_from_done = 0;
        self.repeat_month_mode = 0;
        self.repeat_nth_week = 0;
        self.repeat_open = false;
        self.selected_labels.clear();
        self.subtasks.clear();
        self.reminder_at = None;
        self.reminder_constant = false;
        self.reminder_interval_min =
            logic::default_constant_interval_min(crate::settings::load().constant_interval_ms);
        self.desc_editing = false;
        self.submitting = false;
        self.error = None;
        self.confirm_discard = false;

        // 模板套用：模板 > 日历右键 > 视图默认（React `template-apply.ts` 同序）。
        // 缺键 = 保持表单默认，不把空值写回草稿。
        let (preset_title, preset_notes, preset_priority, preset_due, preset_subtasks) = preset
            .map_or_else(
                || (None, None, None, None, Vec::new()),
                |preset| {
                    (
                        preset.title,
                        preset.notes,
                        preset.priority,
                        preset.due_offset_days.map(logic::template_due_date),
                        preset.subtasks,
                    )
                },
            );
        if let Some(priority) = preset_priority {
            self.priority = priority.clamp(0, 5);
        }
        if let Some(due) = preset_due {
            self.due_date = Some(due);
        }
        self.subtasks = preset_subtasks;

        self.title.update(cx, |state, cx| {
            state.set_value(preset_title.unwrap_or_default(), window, cx)
        });
        self.description.update(cx, |state, cx| {
            state.set_value(preset_notes.unwrap_or_default(), window, cx)
        });
        self.duration
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.subtask_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.new_label
            .update(cx, |state, cx| state.set_value("", window, cx));
        let handle = self.title.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 打开期间注册 App 级 Esc 拦截器（先于 Input 的 escape 绑定）：
    /// 脏草稿先转内联放弃确认，否则直接关闭；日期选择器打开时让位给它。
    fn install_escape_interceptor(&mut self, cx: &mut Context<Self>) {
        if self.escape_interceptor.is_some() {
            return;
        }
        let this = cx.weak_entity();
        self.escape_interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            // R84：文案/标题等输入框处于 IME 组合态时，Esc 只取消候选（unmark），
            // 不得收起描述编辑、弹放弃确认或关闭抽屉。
            let composing = this
                .update(&mut *cx, |this, cx| {
                    let mut consumed =
                        crate::ui::field::cancel_input_composition(&this.title, window, cx);
                    consumed |= crate::ui::field::cancel_textarea_composition(
                        &this.description,
                        window,
                        cx,
                    );
                    consumed |=
                        crate::ui::field::cancel_input_composition(&this.duration, window, cx);
                    consumed |=
                        crate::ui::field::cancel_input_composition(&this.new_label, window, cx);
                    consumed |=
                        crate::ui::field::cancel_input_composition(&this.subtask_input, window, cx);
                    consumed
                })
                .unwrap_or(false);
            if composing {
                cx.stop_propagation();
                return;
            }
            // 描述编辑态优先收起（保留草稿）并把焦点还给抽屉根，避免隐藏
            // Textarea 继续吃键或阻塞 Ctrl+Z 让位判断。
            if this
                .upgrade()
                .is_some_and(|entity| entity.read(cx).desc_editing)
            {
                let _ = this.update(&mut *cx, |this, cx| this.finish_desc_edit(cx));
                if let Some(entity) = this.upgrade() {
                    let focus = entity.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.stop_propagation();
                return;
            }
            let handled = this
                .update(&mut *cx, |this, cx| {
                    if !this.open {
                        return false;
                    }
                    if this.date_picker.read(cx).is_open() {
                        return false;
                    }
                    if this.confirm_discard {
                        this.confirm_discard = false;
                        cx.notify();
                    } else {
                        this.request_close(window, cx);
                    }
                    true
                })
                .unwrap_or(false);
            if handled {
                cx.stop_propagation();
            }
        }));
    }

    /// 关闭并清空草稿（公共契约入口；提交成功与取消共用）。
    ///
    /// R75：交互态立即关闭（`is_open=false`、释放 Esc 拦截器、清草稿、恢复根焦点），
    /// 非减少动效下右侧浮卡保留 120ms 非阻塞滑出淡出残影，鼠标与滚轮立即穿透。
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        if !theme::reduced_motion() {
            self.exit_title = self.title.read(cx).value().to_string();
            self.leaving_at = Some(std::time::Instant::now());
        } else {
            self.leaving_at = None;
        }
        self.leave_seq += 1;
        let seq = self.leave_seq;
        self.open = false;
        self.escape_interceptor = None;
        self.reset_draft(window, cx);
        if self.leaving_at.is_some() {
            let exit_dur = motion::EXIT;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(exit_dur).await;
                this.update(cx, |this, cx| {
                    if this.leave_seq == seq && this.leaving_at.is_some() {
                        this.leaving_at = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
        // Esc 走 App 级拦截器关闭时，根节点并未收到按键；归还根焦点，
        // 否则关闭抽屉后的全局快捷键（Ctrl+Tab / Ctrl+, 等）失联。
        let _ = self
            .app
            .update(cx, |app, cx| app.restore_root_focus(window, cx));
    }

    /// 视觉残影是否仍在场（非交互态，与 `is_open` 区分）。
    pub fn is_leaving(&self) -> bool {
        self.leaving_at.is_some()
    }

    #[allow(dead_code)] // 公共契约方法，主壳按需读取。
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 任一新建输入框持有键盘焦点时返回 true（宿主根级 Ctrl+Z 让位给
    /// InputState 的字段级 undo）。
    pub fn has_text_focus(&self, window: &Window, cx: &App) -> bool {
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        if [
            &self.title,
            &self.duration,
            &self.subtask_input,
            &self.new_label,
        ]
        .iter()
        .any(|input| input.read(cx).focus_handle(cx) == focused)
        {
            return true;
        }
        self.description.read(cx).focus_handle(cx) == focused
            || self.date_picker.read(cx).has_text_focus(window, cx)
            || self.repeat_editor.read(cx).has_text_focus(window, cx)
    }

    /// 尝试关闭：脏草稿先转内联确认（规格「放弃这份草稿？」），否则直接关。
    pub fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        if self.is_dirty(cx) {
            self.confirm_discard = true;
            cx.notify();
            return;
        }
        self.close(window, cx);
    }

    /// 脏判定：只认用户输入（标题/描述/时长/标签/子任务/提醒），默认项目/日期
    /// 不算脏（规格 §12；Tauri `isDraftDirty` 同字段集）。
    fn is_dirty(&self, cx: &Context<Self>) -> bool {
        !self.title.read(cx).value().trim().is_empty()
            || !self.description.read(cx).value().trim().is_empty()
            || !self.duration.read(cx).value().trim().is_empty()
            || !self.new_label.read(cx).value().trim().is_empty()
            || !self.subtask_input.read(cx).value().trim().is_empty()
            || !self.selected_labels.is_empty()
            || !self.subtasks.iter().all(|item| item.trim().is_empty())
            || self.reminder_at.is_some()
    }

    fn reset_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.description
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.duration
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.subtask_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.new_label
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.subtasks.clear();
        self.selected_labels.clear();
        self.project_id = None;
        self.priority = 0;
        self.status = "pending".to_string();
        self.due_date = None;
        self.start_date = None;
        self.my_day_date = None;
        self.is_favorite = false;
        self.reminder_at = None;
        self.reminder_constant = false;
        self.reminder_interval_min =
            logic::default_constant_interval_min(crate::settings::load().constant_interval_ms);
        self.repeat_mode = 0;
        self.repeat_after = 1;
        self.repeat_weekdays = 0;
        self.repeat_end_type = 0;
        self.repeat_end_param = 0;
        self.repeat_from_done = 0;
        self.repeat_month_mode = 0;
        self.repeat_nth_week = 0;
        self.repeat_open = false;
        self.desc_editing = false;
        self.submitting = false;
        self.error = None;
        self.confirm_discard = false;
        self.pool = None;
        self.projects.clear();
        self.labels.clear();
    }

    /// 提交：组装 `TodoTaskCreateInput` -> tokio 建任务 -> 逐标签挂接 -> 通知主壳刷新。
    ///
    /// 失败只写 error、不清表单；成功后关闭抽屉（清草稿）。
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        let title = logic::clamp_chars(
            self.title.read(cx).value().trim(),
            logic::TASK_TITLE_MAX_CHARS,
        );
        if title.is_empty() {
            self.error = Some("请先填写标题，再创建任务".to_string());
            let handle = self.title.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let description = {
            let text = self.description.read(cx).value().trim().to_string();
            let text = logic::clamp_description(&text);
            if text.is_empty() { None } else { Some(text) }
        };
        // 「已完成」必须走完成引擎（写 done/done_at、重复任务滚下一期）；
        // 先按 pending 建任务，建完再 complete（与 Tauri 创建抽屉同口径）。
        let complete_after = self.status == "done";
        let input = TodoTaskCreateInput {
            title,
            description,
            project_id: self.project_id,
            priority: Some(self.priority),
            status: Some(if complete_after {
                "pending".to_string()
            } else {
                self.status.clone()
            }),
            due_date: self.due_date,
            start_date: self.start_date,
            duration_minutes: parse_duration_minutes(&self.duration.read(cx).value()),
            repeat_mode: (self.repeat_mode != 0).then_some(self.repeat_mode),
            repeat_after: (self.repeat_mode != 0).then_some(self.repeat_after.max(1)),
            repeat_weekdays: (self.repeat_mode == 2 || self.repeat_mode == 3)
                .then_some(self.repeat_weekdays),
            repeat_end_type: (self.repeat_mode != 0).then_some(self.repeat_end_type),
            repeat_end_param: (self.repeat_mode != 0).then_some(self.repeat_end_param),
            repeat_from_done: (self.repeat_mode != 0).then_some(self.repeat_from_done),
            repeat_month_mode: (self.repeat_mode == 3).then_some(self.repeat_month_mode),
            repeat_nth_week: (self.repeat_mode == 3).then_some(self.repeat_nth_week),
            my_day_date: self.my_day_date,
            is_favorite: self.is_favorite.then_some(1),
            ..Default::default()
        };
        let selected_labels = self.selected_labels.clone();
        let label_ids: Vec<i64> = selected_labels
            .iter()
            .copied()
            .filter(|id| *id > 0)
            .collect();
        let draft_labels: Vec<(String, String)> = selected_labels
            .iter()
            .filter(|id| **id < 0)
            .filter_map(|id| {
                self.labels
                    .iter()
                    .find(|label| label.id == *id)
                    .map(|label| (label.title.clone(), label.hex_color.clone()))
            })
            .collect();
        let subtasks = self.subtasks.clone();
        let reminder_at = self.reminder_at;
        let reminder_constant = self.reminder_constant;
        let constant_interval_ms = self.reminder_interval_min.max(1) * 60_000;
        let handle = self.handle.clone();
        let app = self.app.clone();
        self.submitting = true;
        self.error = None;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let task = business_api::create_todo_task(&pool, &input)
                        .await
                        .map_err(|error| error.to_string())?;
                    for (title, hex_color) in draft_labels {
                        let label = business_api::create_todo_label(
                            &pool,
                            &TodoLabelCreateInput {
                                title,
                                hex_color: Some(hex_color),
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                        business_api::create_todo_task_label(
                            &pool,
                            &TodoTaskLabelCreateInput {
                                task_id: task.id,
                                label_id: label.id,
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    }
                    for label_id in label_ids {
                        business_api::create_todo_task_label(
                            &pool,
                            &TodoTaskLabelCreateInput {
                                task_id: task.id,
                                label_id,
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    }
                    for (index, title) in subtasks.into_iter().enumerate() {
                        business_api::create_todo_subtask(
                            &pool,
                            &TodoSubtaskCreateInput {
                                task_id: task.id,
                                title,
                                position: Some(index as f64),
                                parent_uuid: None,
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    }
                    if let Some(remind_at) = reminder_at {
                        business_api::create_todo_reminder(
                            &pool,
                            &TodoReminderCreateInput {
                                task_id: task.id,
                                remind_at,
                                is_constant: i32::from(reminder_constant),
                                constant_interval_ms,
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    }
                    if complete_after {
                        orbit_core::api::todo_api::complete_todo_task(&pool, task.id)
                            .await
                            .map_err(|error| error.to_string())?;
                    }
                    Ok::<(), String>(())
                })
                .await
                .unwrap_or_else(|error| Err(format!("JoinError: {error}")));
            this.update_in(cx, |this, window, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        this.close(window, cx);
                        let _ = app.update(cx, |app, cx| app.request_reload(cx));
                    }
                    Err(error) => {
                        this.error = Some(format!("创建失败：{error}"));
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn set_priority(&mut self, priority: i32, cx: &mut Context<Self>) {
        self.priority = priority.clamp(0, 5);
        cx.notify();
    }

    fn set_status(&mut self, status: &str, cx: &mut Context<Self>) {
        self.status = status.to_string();
        cx.notify();
    }

    fn set_project(&mut self, project_id: Option<i64>, cx: &mut Context<Self>) {
        self.project_id = project_id;
        cx.notify();
    }

    /// 打开日期时间选择器（due = true 写截止，false 写开始纯日期）。
    fn open_date_picker(&mut self, due: bool, cx: &mut Context<Self>) {
        self.picker_target = if due {
            CreatePickerTarget::Due
        } else {
            CreatePickerTarget::Start
        };
        let current = if due { self.due_date } else { self.start_date };
        let title = if due { "截止日期" } else { "开始日期" };
        self.date_picker.update(cx, |picker, cx| {
            if due {
                picker.open(current, title, cx);
            } else {
                picker.open_date_only(current, title, cx);
            }
        });
        cx.notify();
    }

    /// 重复规则结束日期：纯日期选择器（落库 23:59:59 由编辑器归一）。
    fn open_repeat_end_picker(&mut self, current: Option<i64>, cx: &mut Context<Self>) {
        self.picker_target = CreatePickerTarget::RepeatEnd;
        self.date_picker.update(cx, |picker, cx| {
            picker.open_date_only(current, "结束日期", cx)
        });
        cx.notify();
    }

    /// 描述展示态 → 编辑态（聚焦多行输入；Tauri DescriptionDraft 同口径）。
    fn begin_desc_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.desc_editing = true;
        let handle = self.description.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 描述编辑态 → 展示态（保留草稿，不丢弃；Ctrl+Enter / Esc / 失焦共用）。
    fn finish_desc_edit(&mut self, cx: &mut Context<Self>) {
        if self.desc_editing {
            self.desc_editing = false;
            cx.notify();
        }
    }

    fn set_due_date(&mut self, due_date: Option<i64>, cx: &mut Context<Self>) {
        self.due_date = due_date;
        cx.notify();
    }

    fn set_start_date(&mut self, start_date: Option<i64>, cx: &mut Context<Self>) {
        self.start_date = start_date.map(crate::date_utils::start_of_day);
        cx.notify();
    }

    /// 设置页「持续提醒默认间隔」变更时同步到已打开的抽屉（仅改后续新增提醒初值）。
    pub fn apply_constant_interval_default(&mut self, minutes: i64, cx: &mut Context<Self>) {
        self.reminder_interval_min = minutes.clamp(1, 1440);
        cx.notify();
    }

    /// 重复规则：mode 0=不重复 / 1=天 / 2=周 / 3=月 / 4=年，
    /// weekdays 是 bit0=周一 … bit6=周日的掩码（仅每周档）。
    fn set_repeat(&mut self, mode: i32, after: i64, weekdays: i32, cx: &mut Context<Self>) {
        self.set_repeat_full(
            RepeatDraft {
                mode,
                after: after.max(1),
                weekdays,
                ..Default::default()
            },
            cx,
        );
    }

    fn set_repeat_full(&mut self, draft: RepeatDraft, cx: &mut Context<Self>) {
        self.repeat_mode = draft.mode;
        self.repeat_after = draft.after.max(1);
        self.repeat_weekdays = draft.weekdays;
        self.repeat_end_type = draft.end_type;
        self.repeat_end_param = draft.end_param;
        self.repeat_from_done = draft.from_done;
        self.repeat_month_mode = draft.month_mode;
        self.repeat_nth_week = draft.nth_week;
        cx.notify();
    }

    fn submit_subtask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.subtask_input.read(cx).value().trim().to_string();
        if title.is_empty() {
            return;
        }
        self.subtasks.push(title);
        self.subtask_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    fn remove_subtask(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.subtasks.len() {
            self.subtasks.remove(index);
            cx.notify();
        }
    }

    /// 外部（根级日期选择器）回写提醒时刻。
    pub fn set_reminder_public(&mut self, at: Option<i64>, cx: &mut Context<Self>) {
        self.set_reminder(at, cx);
    }

    fn set_reminder(&mut self, at: Option<i64>, cx: &mut Context<Self>) {
        self.reminder_at = at;
        cx.notify();
    }

    fn toggle_label(&mut self, label_id: i64, cx: &mut Context<Self>) {
        if let Some(index) = self.selected_labels.iter().position(|id| *id == label_id) {
            self.selected_labels.remove(index);
        } else {
            self.selected_labels.push(label_id);
        }
        cx.notify();
    }

    /// 新建标签：只进本地草稿（负 id），提交任务时才写库（Tauri 草稿语义；
    /// 取消抽屉不会在标签库留下孤儿行）。已存在的同名标签直接选中。
    fn create_label_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.new_label.read(cx).value().trim().to_string();
        if title.is_empty() {
            return;
        }
        self.new_label
            .update(cx, |state, cx| state.set_value("", window, cx));
        if let Some(label) = self
            .labels
            .iter()
            .find(|label| label.title.trim().eq_ignore_ascii_case(&title))
        {
            if !self.selected_labels.contains(&label.id) {
                self.selected_labels.push(label.id);
            }
            cx.notify();
            return;
        }
        // 与标签管理页同一套预设色板：按已有标签数轮换，避免新标签全是同色。
        const LABEL_COLORS: [&str; 8] = [
            "#3B82F6", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6", "#EC4899", "#14B8A6", "#F97316",
        ];
        let color = LABEL_COLORS[self.labels.len() % LABEL_COLORS.len()].to_string();
        let draft_id = -(self.labels.len() as i64 + 1);
        self.labels.push(TodoLabel {
            id: draft_id,
            uuid: String::new(),
            title,
            hex_color: color,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 0,
        });
        self.selected_labels.push(draft_id);
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 渲染辅助（纯样式，颜色/间距全取 Palette 与 tokens）
    // ------------------------------------------------------------------

    /// 属性网格单元格：图标 + 固定宽标签 + 右侧值。
    fn info_cell(
        p: &Palette,
        icon: &'static str,
        label: &'static str,
        value: AnyElement,
    ) -> AnyElement {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(SPACE_SM))
            .px(px(SPACE_SM))
            .child(widgets::icon(icon, 12., p.muted))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(label),
            )
            .child(div().flex_1().min_w_0().flex().justify_end().child(value))
            .into_any_element()
    }

    /// 有值时的值按钮（ghost 按钮 + dropdown_menu）。
    #[allow(clippy::too_many_arguments)]
    fn value_button<F>(
        _p: &Palette,
        id: &'static str,
        icon_path: Option<&'static str>,
        icon_color: Hsla,
        value: String,
        text_color: Hsla,
        builder: F,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        F: Fn(Entity<CreateDrawer>, MenuItems) -> MenuItems + 'static,
    {
        let mut button = Button::new(id)
            .ghost()
            .h(px(26.))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .text_size(crate::theme::font(13.))
            .text_color(text_color)
            .label(value);
        if let Some(icon_path) = icon_path {
            button = button.icon(widgets::icon(icon_path, 10., icon_color));
        }
        let items = builder(cx.entity(), MenuItems::default()).into_vec();
        let trigger_bounds = orbit_menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        button
            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
            .on_click(cx.listener(move |_this, _: &ClickEvent, window, cx| {
                orbit_menu::open_global(
                    orbit_menu::trigger_anchor_end(&trigger_bounds, window),
                    items.clone(),
                    window,
                    cx,
                );
            }))
            .into_any_element()
    }

    /// 未填时的虚线空态按钮（规格「+ 设置」样式，点击即触发对应菜单）。
    fn empty_button<F>(
        p: &Palette,
        id: &'static str,
        label: &'static str,
        builder: F,
        cx: &mut Context<Self>,
    ) -> AnyElement
    where
        F: Fn(Entity<CreateDrawer>, MenuItems) -> MenuItems + 'static,
    {
        let trigger_bounds = orbit_menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        Button::new(id)
            .ghost()
            .h(px(24.))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .border_1()
            .border_dashed()
            .border_color(p.muted.opacity(0.5))
            .label(label)
            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
            .on_click({
                let items = builder(cx.entity(), MenuItems::default()).into_vec();
                cx.listener(move |_this, _: &ClickEvent, window, cx| {
                    orbit_menu::open_global(
                        orbit_menu::trigger_anchor_end(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })
            })
            .into_any_element()
    }

    fn section_header(p: &Palette, icon: &'static str, title: &'static str) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .mb(px(SPACE_SM))
            .child(widgets::icon(icon, 14., p.muted))
            .child(
                div()
                    .text_size(crate::theme::font(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(title),
            )
            .into_any_element()
    }

    fn muted_hint(p: &Palette, text: impl Into<SharedString>) -> AnyElement {
        div()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted.opacity(0.8))
            .child(text.into())
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // 渲染：头部 / 错误条 / 属性 / 描述 / 标签 / 子任务与提醒 / 底部
    // ------------------------------------------------------------------

    fn render_header(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let accent = p.hover;
        let foreground = p.ink;
        let close = div()
            .id("create-close")
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.))
            .flex_shrink_0()
            .rounded(px(crate::theme::radius_control()))
            .cursor_pointer()
            .text_color(p.muted)
            .hover(move |style| style.bg(accent).text_color(foreground))
            .child(widgets::glyph("icons/x.svg", 16.))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.request_close(window, cx);
            }));

        div()
            .flex_shrink_0()
            .border_b_1()
            .border_color(p.stroke)
            .px(px(SPACE_XXL))
            .pt(px(20.))
            .pb(px(SPACE_LG))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(SPACE_LG))
                    .child(
                        div()
                            .mt(px(SPACE_XS))
                            .size(px(20.))
                            .flex_shrink_0()
                            .rounded(px(crate::theme::radius_checkbox()))
                            .border_2()
                            .border_color(p.muted.opacity(0.3)),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            crate::ui::field::input(&self.title)
                                .appearance(false)
                                .bordered(false)
                                .accessibility_id("create-title-input")
                                .aria_label("任务标题")
                                .text_size(crate::theme::font(FONT_LG))
                                .h(px(36.)),
                        ),
                    )
                    .child(close),
            )
            .child(
                div()
                    .pl(px(32.))
                    .pt(px(SPACE_MD))
                    .text_size(crate::theme::font(11.))
                    .text_color(p.muted)
                    .child("填写标题即可创建；日期、标签等其余字段可按需补充"),
            )
            .into_any_element()
    }

    fn render_error(&self, p: &Palette) -> Option<AnyElement> {
        let error = self.error.clone()?;
        Some(
            div()
                .flex_shrink_0()
                .px(px(SPACE_XXL))
                .pt(px(SPACE_MD))
                .child(
                    div()
                        .rounded(px(crate::theme::radius_control()))
                        .bg(p.danger.opacity(0.12))
                        .px(px(SPACE_MD))
                        .py(px(SPACE_SM))
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.danger)
                        .child(error),
                )
                .into_any_element(),
        )
    }

    fn render_properties(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let priority = self.priority.clamp(0, 5);
        let priority_cell = Self::info_cell(
            p,
            "icons/flag.svg",
            "优先级",
            Self::value_button(
                p,
                "create-priority",
                Some("icons/circle.svg"),
                theme::priority_color(priority),
                PRIORITY_LABELS[priority as usize].to_string(),
                p.ink,
                move |entity, mut menu| {
                    for index in 0..6i32 {
                        let entity = entity.clone();
                        menu = menu.item(
                            OrbitMenuItem::new(PRIORITY_LABELS[index as usize])
                                .icon("icons/circle.svg", theme::priority_color(index))
                                .checked(priority == index)
                                .on_click(move |_window, cx| {
                                    entity.update(cx, |this, cx| this.set_priority(index, cx));
                                }),
                        );
                    }
                    menu
                },
                cx,
            ),
        );

        let current_status = status_index(&self.status);
        let colors = status_colors(p);
        let status_cell = Self::info_cell(
            p,
            "icons/circle-dot.svg",
            "状态",
            Self::value_button(
                p,
                "create-status",
                Some("icons/circle.svg"),
                colors[current_status],
                status_label(&self.status).to_string(),
                p.ink,
                move |entity, mut menu| {
                    for (index, (key, label)) in STATUS_OPTIONS.into_iter().enumerate() {
                        let entity = entity.clone();
                        menu = menu.item(
                            OrbitMenuItem::new(label)
                                .icon("icons/circle.svg", colors[index])
                                .checked(current_status == index)
                                .on_click(move |_window, cx| {
                                    entity.update(cx, |this, cx| this.set_status(key, cx));
                                }),
                        );
                    }
                    menu
                },
                cx,
            ),
        );

        let project_entries: Vec<(Option<i64>, String, Hsla)> =
            std::iter::once((None, "未分组".to_string(), p.muted))
                .chain(self.projects.iter().map(|project| {
                    (
                        Some(project.id),
                        project.title.clone(),
                        project_color(&project.hex_color, p.muted),
                    )
                }))
                .collect();
        let current_project = self.project_id;
        let project_found = project_entries
            .iter()
            .find(|(id, _, _)| *id == current_project)
            .cloned();
        let project_menu_entries = project_entries.clone();
        let project_menu = move |entity: Entity<CreateDrawer>, mut menu: MenuItems| {
            for (id, title, color) in project_menu_entries.clone() {
                let entity = entity.clone();
                let is_current = current_project == id;
                menu = menu.item(
                    OrbitMenuItem::new(title)
                        .icon("icons/circle.svg", color)
                        .checked(is_current)
                        .on_click(move |_window, cx| {
                            entity.update(cx, |this, cx| this.set_project(id, cx));
                        }),
                );
            }
            menu
        };
        let project_cell = match project_found {
            Some((_, title, color)) => Self::info_cell(
                p,
                "icons/folder.svg",
                "项目",
                Self::value_button(
                    p,
                    "create-project",
                    Some("icons/circle.svg"),
                    color,
                    title,
                    p.ink,
                    project_menu,
                    cx,
                ),
            ),
            None => Self::info_cell(
                p,
                "icons/folder.svg",
                "项目",
                Self::empty_button(p, "create-project", "+ 项目", project_menu, cx),
            ),
        };

        let due_menu = move |entity: Entity<CreateDrawer>, mut menu: MenuItems| {
            // Tauri `kind="datetime"`：一小时后 / 今晚 22:00 / 明天 09:00 / 下周一 09:00。
            let now = chrono::Local::now().timestamp_millis();
            for option in logic::quick_datetime_options(now) {
                let entity = entity.clone();
                let value = option.value;
                menu = menu.item(OrbitMenuItem::new(option.label).hint(option.hint).on_click(
                    move |_window, cx| {
                        entity.update(cx, |this, cx| this.set_due_date(Some(value), cx));
                    },
                ));
            }
            let clear_entity = entity.clone();
            menu = menu.item(OrbitMenuItem::new("清除").on_click(move |_window, cx| {
                clear_entity.update(cx, |this, cx| this.set_due_date(None, cx));
            }));
            let entity = entity.clone();
            menu = menu.item(OrbitMenuItem::new("自定义…").on_click(move |_window, cx| {
                entity.update(cx, |this, cx| this.open_date_picker(true, cx));
            }));
            menu
        };
        let due_cell = {
            let cell = self.due_date.map(|due| {
                Self::value_button(
                    p,
                    "create-due",
                    Some("icons/calendar.svg"),
                    p.muted,
                    crate::date_utils::format_date_time(due),
                    p.ink,
                    due_menu,
                    cx,
                )
            });
            Self::info_cell(
                p,
                "icons/calendar.svg",
                "截止",
                cell.unwrap_or_else(|| {
                    Self::empty_button(p, "create-due", "+ 截止日期", due_menu, cx)
                }),
            )
        };

        let start_menu = move |entity: Entity<CreateDrawer>, mut menu: MenuItems| {
            // Tauri `kind="date"`：日期级字段落本地零点（今天/明天/下周一）。
            let now = chrono::Local::now().timestamp_millis();
            for option in logic::quick_date_options(now) {
                let entity = entity.clone();
                let value = option.value;
                menu = menu.item(OrbitMenuItem::new(option.label).hint(option.hint).on_click(
                    move |_window, cx| {
                        entity.update(cx, |this, cx| this.set_start_date(Some(value), cx));
                    },
                ));
            }
            let clear_entity = entity.clone();
            menu = menu.item(OrbitMenuItem::new("清除").on_click(move |_window, cx| {
                clear_entity.update(cx, |this, cx| this.set_start_date(None, cx));
            }));
            let entity = entity.clone();
            menu = menu.item(OrbitMenuItem::new("自定义…").on_click(move |_window, cx| {
                entity.update(cx, |this, cx| this.open_date_picker(false, cx));
            }));
            menu
        };
        let start_cell = {
            let cell = self.start_date.map(|start| {
                Self::value_button(
                    p,
                    "create-start",
                    Some("icons/calendar.svg"),
                    p.muted,
                    // 开始日期是日期级字段（本地零点），显示 yyyy-MM-dd（Tauri 同口径）。
                    crate::date_utils::format_ymd(start),
                    p.ink,
                    start_menu,
                    cx,
                )
            });
            Self::info_cell(
                p,
                "icons/clock.svg",
                "开始",
                cell.unwrap_or_else(|| {
                    Self::empty_button(p, "create-start", "+ 开始日期", start_menu, cx)
                }),
            )
        };

        let duration_cell = Self::info_cell(
            p,
            "icons/timer.svg",
            "时长",
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_XS))
                .child(
                    div().w(px(52.)).child(
                        crate::ui::field::input(&self.duration)
                            .appearance(false)
                            .bordered(false)
                            .text_size(crate::theme::font(13.))
                            .h(px(24.)),
                    ),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(11.))
                        .text_color(p.muted)
                        .child("分钟"),
                )
                .into_any_element(),
        );

        let repeat_mode = self.repeat_mode;
        let repeat_weekdays = self.repeat_weekdays;
        let repeat_draft = RepeatDraft {
            mode: self.repeat_mode,
            after: self.repeat_after,
            weekdays: self.repeat_weekdays,
            end_type: self.repeat_end_type,
            end_param: self.repeat_end_param,
            from_done: self.repeat_from_done,
            month_mode: self.repeat_month_mode,
            nth_week: self.repeat_nth_week,
        };
        let repeat_menu = move |entity: Entity<CreateDrawer>, mut menu: MenuItems| {
            for (mode, label) in [
                (0, "不重复"),
                (1, "每天"),
                (2, "每周"),
                (3, "每月"),
                (4, "每年"),
            ] {
                let entity = entity.clone();
                menu = menu.item(
                    OrbitMenuItem::new(label)
                        .checked(repeat_mode == mode)
                        .on_click(move |_window, cx| {
                            entity.update(cx, |this, cx| {
                                this.set_repeat(mode, 1, if mode == 2 { 1 } else { 0 }, cx)
                            });
                        }),
                );
            }
            menu = menu.item(OrbitMenuItem::separator());
            for (bit, label) in [
                (1, "每周一"),
                (2, "每周二"),
                (4, "每周三"),
                (8, "每周四"),
                (16, "每周五"),
                (32, "每周六"),
                (64, "每周日"),
            ] {
                let entity = entity.clone();
                menu = menu.item(
                    OrbitMenuItem::new(label)
                        .checked(repeat_mode == 2 && repeat_weekdays == bit)
                        .on_click(move |_window, cx| {
                            entity.update(cx, |this, cx| this.set_repeat(2, 1, bit, cx));
                        }),
                );
            }
            menu = menu.item(OrbitMenuItem::separator());
            let entity = entity.clone();
            let draft = repeat_draft;
            menu = menu.item(OrbitMenuItem::new("完整规则…").on_click(move |window, cx| {
                entity.update(cx, |this, cx| {
                    this.repeat_open = true;
                    let editor = this.repeat_editor.clone();
                    editor.update(cx, |editor, cx| editor.set_draft(draft, window, cx));
                    cx.notify();
                });
            }));
            menu
        };
        let repeat_text = repeat_draft.label();
        let repeat_value = Self::value_button(
            p,
            "create-repeat",
            Some("icons/repeat.svg"),
            p.muted,
            repeat_text.to_string(),
            if repeat_mode == 0 { p.muted } else { p.ink },
            repeat_menu,
            cx,
        );
        let mut repeat_row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .child(repeat_value);
        let repeat_preview_input = logic::RepeatLabelInput {
            mode: repeat_mode,
            after: self.repeat_after,
            weekdays: repeat_weekdays,
            end_type: self.repeat_end_type,
            end_param: self.repeat_end_param,
            from_done: self.repeat_from_done,
            month_mode: self.repeat_month_mode,
            nth_week: self.repeat_nth_week,
        };
        if let Some(next) = logic::next_repeat_preview(
            repeat_preview_input,
            self.due_date,
            chrono::Local::now().timestamp_millis(),
        ) {
            repeat_row = repeat_row.child(
                div()
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(crate::theme::radius_control()))
                    .bg(p.accent_soft())
                    .text_size(crate::theme::font(10.))
                    .text_color(p.accent)
                    .child(format!("下次 {next}")),
            );
        }
        let repeat_cell =
            Self::info_cell(p, "icons/repeat.svg", "重复", repeat_row.into_any_element());

        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_XS))
            .rounded(px(crate::theme::radius_card()))
            .bg(p.layer_strong)
            .p(px(SPACE_MD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_XS))
                    .child(priority_cell)
                    .child(status_cell)
                    .child(project_cell),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_XS))
                    .child(due_cell)
                    .child(start_cell)
                    .child(duration_cell),
            )
            .child({
                let editor = self.repeat_editor.clone();
                let open = self.repeat_open;
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_XS))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_XS))
                            .child(repeat_cell),
                    )
                    .when(open, |col| col.child(editor))
            })
            .into_any_element()
    }

    fn render_description(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let value = self.description.read(cx).value().to_string();
        let count = value.chars().count();
        let mut section =
            div()
                .flex()
                .flex_col()
                .child(Self::section_header(p, "icons/square-pen.svg", "描述"));
        if self.desc_editing {
            section = section
                .child(
                    div()
                        .rounded(px(crate::theme::radius_menu()))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .p(px(SPACE_SM))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                this.finish_desc_edit(cx);
                                let focus = this.focus.clone();
                                window.focus(&focus, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(
                            Textarea::new(&self.description)
                                .appearance(false)
                                .bordered(false)
                                .text_size(crate::theme::font(13.))
                                .h(px(96.)),
                        ),
                )
                .child(
                    div()
                        .mt(px(SPACE_XS))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(crate::theme::font(11.))
                        .text_color(p.muted)
                        .child("Ctrl+Enter 完成 · Esc 收起")
                        .child(format!("{count}/{}", logic::DESCRIPTION_MAX_CHARS)),
                );
        } else if value.trim().is_empty() {
            section = section.child(
                div()
                    .id("create-desc-empty")
                    .role(Role::Button)
                    .aria_label("添加描述")
                    .tab_index(0)
                    .cursor_pointer()
                    .rounded(px(crate::theme::radius_control()))
                    .px(px(SPACE_XS))
                    .py(px(SPACE_XS))
                    .text_size(crate::theme::font(13.))
                    .text_color(p.muted.opacity(0.6))
                    .hover(move |style| style.text_color(p.ink))
                    .focus_visible(move |style| style.text_color(p.ink))
                    .child("+ 添加描述")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.begin_desc_edit(window, cx)
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                            this.begin_desc_edit(window, cx);
                            cx.stop_propagation();
                        }
                    })),
            );
        } else {
            section = section.child(
                div()
                    .id("create-desc-preview")
                    .role(Role::Button)
                    .aria_label("点击编辑描述（支持 Markdown）")
                    .tab_index(0)
                    .cursor_pointer()
                    .rounded(px(crate::theme::radius_control()))
                    .px(px(SPACE_XS))
                    .py(px(SPACE_XS))
                    .max_h(px(256.))
                    .overflow_y_scroll()
                    .hover(move |style| style.bg(p.hover))
                    .focus_visible(move |style| style.bg(p.hover))
                    .child(crate::views::markdown::render_markdown(&value, p, 13.))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.begin_desc_edit(window, cx)
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                            this.begin_desc_edit(window, cx);
                            cx.stop_propagation();
                        }
                    })),
            );
        }
        section.into_any_element()
    }

    fn render_labels(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let labels = self.labels.clone();
        let selected = self.selected_labels.clone();
        let mut chips = div().flex().flex_wrap().items_center().gap(px(SPACE_SM));
        for label in labels {
            let id = label.id;
            let is_selected = selected.contains(&id);
            let color = project_color(&label.hex_color, p.muted);
            chips = chips.child(
                div()
                    .id(SharedString::from(format!("create-label-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_XS))
                    .cursor_pointer()
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(if is_selected { color } else { p.stroke })
                    .bg(if is_selected {
                        color.opacity(0.12)
                    } else {
                        p.card()
                    })
                    .hover(move |style| {
                        if is_selected {
                            style.bg(color.opacity(0.2))
                        } else {
                            style.bg(p.hover)
                        }
                    })
                    .px(px(SPACE_SM))
                    .py(px(1.))
                    .child(widgets::icon("icons/circle.svg", 8., color))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(if is_selected { p.ink } else { p.muted })
                            .child(label.title.clone()),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.toggle_label(id, cx);
                    })),
            );
        }
        if self.labels.is_empty() {
            chips = chips.child(Self::muted_hint(&p, "（暂无标签）"));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .child(Self::section_header(&p, "icons/tag.svg", "标签"))
            .child(chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(
                        div()
                            .w(px(220.))
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
                            .px(px(SPACE_SM))
                            .child(
                                crate::ui::field::input(&self.new_label)
                                    .appearance(false)
                                    .bordered(false)
                                    .text_size(crate::theme::font(13.))
                                    .h(px(26.)),
                            ),
                    )
                    .child(Self::muted_hint(&p, "回车创建并选中")),
            )
            .into_any_element()
    }

    /// 草稿子任务：列表 + 回车追加（提交任务后按顺序落库）。
    fn render_subtasks(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let subtasks = self.subtasks.clone();
        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .child(Self::section_header(p, "icons/list-checks.svg", "子任务"));
        for (index, title) in subtasks.iter().enumerate() {
            section = section.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .h(px(26.))
                    .child(widgets::icon("icons/circle.svg", 12., p.muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(13.))
                            .text_color(p.ink)
                            .child(title.clone()),
                    )
                    .child(
                        widgets::icon_button(
                            p,
                            ("create-subtask-del", index),
                            widgets::icons::X,
                            20.,
                            false,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| this.remove_subtask(index, cx),
                        )),
                    ),
            );
        }
        section
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px(px(SPACE_MD))
                    .rounded(px(crate::theme::radius_control()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .child(
                        div().flex_1().min_w_0().child(
                            crate::ui::field::input(&self.subtask_input)
                                .appearance(false)
                                .bordered(false),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// 草稿提醒：截止相对档（有截止时间时）+ 时间级快捷档（1 小时后 / 今晚
    /// 22:00 / 明天 09:00 / 下周一 09:00）+ 不提醒（Tauri `kind="datetime"`）。
    fn render_reminder(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let now = chrono::Local::now().timestamp_millis();
        let duration_value = self.duration.read(cx).value();
        let duration = parse_duration_minutes(duration_value.as_ref());
        // 相对档统一走 logic::reminder_presets（含结束时刻/截止 09:00/前推 1h·30m·15m）。
        let relative = logic::reminder_presets(self.due_date, self.start_date, duration);
        let has_relative = !relative.is_empty();
        let mut timing: Vec<(String, Option<i64>)> = logic::quick_datetime_options(now)
            .into_iter()
            .map(|option| (option.label, Some(option.value)))
            .collect();
        timing.push(("不提醒".to_string(), None));
        let text = self
            .reminder_at
            .map(crate::date_utils::format_date_time)
            .unwrap_or_else(|| "不提醒".to_string());
        let selected = self.reminder_at;
        let constant_checked = self.reminder_constant;
        let app = self.app.clone();
        let menu = move |entity: Entity<CreateDrawer>, mut menu: MenuItems| {
            for (label, hint, value) in relative.iter() {
                let entity = entity.clone();
                let label = label.clone();
                let hint = hint.clone();
                let value = *value;
                let mut item = OrbitMenuItem::new(label)
                    .checked(selected == Some(value))
                    .on_click(move |_window, cx| {
                        entity.update(cx, |this, cx| this.set_reminder(Some(value), cx));
                    });
                if let Some(hint) = hint {
                    item = item.hint(hint);
                }
                menu = menu.item(item);
            }
            if has_relative {
                menu = menu.item(OrbitMenuItem::separator());
            }
            for (label, value) in timing.iter() {
                let entity = entity.clone();
                let label = label.clone();
                let value = *value;
                menu = menu.item(
                    OrbitMenuItem::new(label)
                        .checked(selected == value)
                        .on_click(move |_window, cx| {
                            entity.update(cx, |this, cx| this.set_reminder(value, cx));
                        }),
                );
            }
            let entity = entity.clone();
            menu = menu.item(
                OrbitMenuItem::new("持续提醒")
                    .checked(constant_checked)
                    .on_click(move |_window, cx| {
                        entity.update(cx, |this, cx| {
                            this.reminder_constant = !this.reminder_constant;
                            cx.notify();
                        });
                    }),
            );
            let app = app.clone();
            menu = menu.item(OrbitMenuItem::new("自定义日期和时间…").on_click(
                move |_window, cx| {
                    if let Some(app) = app.upgrade() {
                        app.update(cx, |app, cx| app.open_create_reminder_picker(selected, cx));
                    }
                },
            ));
            menu
        };
        let mut column = div().flex().flex_col().gap(px(SPACE_SM));
        column = column.child(Self::info_cell(
            p,
            "icons/bell.svg",
            "提醒",
            Self::value_button(
                p,
                "create-reminder",
                Some("icons/bell.svg"),
                p.muted,
                text,
                if selected.is_some() { p.ink } else { p.muted },
                menu,
                cx,
            ),
        ));
        if self.reminder_constant {
            let current_min = self.reminder_interval_min;
            let interval_text = format_reminder_interval(current_min);
            let interval_menu = move |entity: Entity<CreateDrawer>, mut menu: MenuItems| {
                for choice in REMINDER_INTERVAL_CHOICES {
                    let entity = entity.clone();
                    menu = menu.item(
                        OrbitMenuItem::new(format_reminder_interval(choice))
                            .checked(current_min == choice)
                            .on_click(move |_window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.reminder_interval_min = choice;
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            };
            column = column.child(Self::info_cell(
                p,
                "icons/clock.svg",
                "提醒间隔",
                Self::value_button(
                    p,
                    "create-reminder-interval",
                    Some("icons/clock.svg"),
                    p.muted,
                    interval_text,
                    p.ink,
                    interval_menu,
                    cx,
                ),
            ));
        }
        column.into_any_element()
    }

    fn render_confirm(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .rounded(px(crate::theme::radius_menu()))
            .border_1()
            .border_color(p.danger.opacity(0.4))
            .bg(p.danger.opacity(0.08))
            .px(px(SPACE_LG))
            .py(px(SPACE_MD))
            .child(
                div()
                    .text_size(crate::theme::font(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child("放弃这份草稿？"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("标题、描述、标签等已填写的内容会全部丢失。"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_SM))
                    .child(
                        Button::new("create-keep-editing")
                            .ghost()
                            .h(px(28.))
                            .px(px(SPACE_LG))
                            .rounded(px(crate::theme::radius_control()))
                            .text_size(crate::theme::font(FONT_XS))
                            .label("继续编辑")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.confirm_discard = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("create-discard")
                            .ghost()
                            .h(px(28.))
                            .px(px(SPACE_LG))
                            .rounded(px(crate::theme::radius_control()))
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.danger)
                            .label("放弃")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.close(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_footer(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let title_empty = self.title.read(cx).value().trim().is_empty();
        let disabled = self.submitting || title_empty;
        let mut footer = div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(p.stroke)
            .px(px(SPACE_XXL))
            .py(px(SPACE_XL))
            .flex()
            .flex_col()
            .gap(px(SPACE_LG));
        if self.confirm_discard {
            footer = footer.child(self.render_confirm(p, cx));
        }
        footer
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(crate::theme::font(11.))
                            .text_color(p.muted)
                            .child("Esc 取消"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_MD))
                            .child(
                                Button::new("create-cancel")
                                    .ghost()
                                    .h(px(32.))
                                    .px(px(SPACE_XL))
                                    .rounded(px(crate::theme::radius_menu()))
                                    .text_size(crate::theme::font(13.))
                                    .label("取消")
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.request_close(window, cx);
                                    })),
                            )
                            .child({
                                // 提交中改用本仓 HyperOS 转圈（前景色），不再用 gpui-component
                                // 内置的 Loader 图标旋转；占位尺寸与「创建」保持一致。
                                let submit = Button::new("create-submit")
                                    .primary()
                                    .h(px(32.))
                                    .px(px(SPACE_XL))
                                    .rounded(px(crate::theme::radius_menu()))
                                    .text_size(crate::theme::font(13.))
                                    .accessibility_label(if self.submitting {
                                        "创建中…"
                                    } else {
                                        "创建"
                                    })
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.submit(window, cx);
                                    }));
                                if self.submitting {
                                    submit
                                        .child(crate::ui::spinner::spinner_colored(
                                            p.on_accent,
                                            14.,
                                        ))
                                        .child("创建中…")
                                } else {
                                    submit.label("创建")
                                }
                            }),
                    ),
            )
            .into_any_element()
    }
}

impl CreateDrawer {
    /// R75 抽屉非阻塞退场残影：纯静态 div/文本（不含输入实体、日期弹层、焦点陷阱、
    /// 滚动句柄或鼠标监听），120ms 内向右轻滑并淡出，遮罩同步减淡且可穿透点击。
    fn render_exit_ghost(&self, window: &mut Window, p: &Palette) -> AnyElement {
        let elapsed_ms = self
            .leaving_at
            .map(|at| at.elapsed().as_secs_f32() * 1000.)
            .unwrap_or(motion::OVERLAY_EXIT_MS as f32);
        let pose = motion::overlay_exit_pose(
            elapsed_ms,
            motion::ExitKind::Drawer,
            theme::reduced_motion(),
        );
        if pose.done {
            return div().into_any_element();
        }
        window.request_animation_frame();

        let title_empty = self.exit_title.trim().is_empty();
        let title_text = if title_empty {
            "准备做什么？".to_string()
        } else {
            self.exit_title.clone()
        };
        let panel = div()
            .relative()
            .h_full()
            .w(px(DRAWER_WIDTH))
            .flex()
            .flex_col()
            .rounded(px(theme::paper_radius()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .shadow(motion::paper_shadow(p.dark))
            .overflow_hidden()
            .text_color(p.ink)
            .left(px(pose.slide_x))
            .opacity(pose.opacity)
            .child(
                div()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(p.stroke)
                    .px(px(SPACE_XXL))
                    .pt(px(20.))
                    .pb(px(SPACE_LG))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(SPACE_LG))
                            .child(
                                div()
                                    .mt(px(SPACE_XS))
                                    .size(px(20.))
                                    .flex_shrink_0()
                                    .rounded(px(crate::theme::radius_checkbox()))
                                    .border_2()
                                    .border_color(p.muted.opacity(0.3)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h(px(36.))
                                    .text_size(crate::theme::font(FONT_LG))
                                    .text_color(if title_empty { p.faint } else { p.ink })
                                    .child(title_text),
                            )
                            .child(div().size(px(28.)).flex_shrink_0().child(widgets::icon(
                                "icons/x.svg",
                                16.,
                                p.muted,
                            ))),
                    )
                    .child(
                        div()
                            .pl(px(32.))
                            .pt(px(SPACE_MD))
                            .text_size(crate::theme::font(11.))
                            .text_color(p.muted)
                            .child("填写标题即可创建；日期、标签等其余字段可按需补充"),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(p.stroke)
                    .px(px(SPACE_XXL))
                    .py(px(SPACE_XL))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(crate::theme::font(11.))
                            .text_color(p.muted)
                            .child("Esc 取消"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .h(px(32.))
                                    .px(px(SPACE_XL))
                                    .rounded(px(crate::theme::radius_menu()))
                                    .text_size(crate::theme::font(13.))
                                    .text_color(p.muted)
                                    .child("取消"),
                            )
                            .child(
                                div()
                                    .h(px(32.))
                                    .px(px(SPACE_XL))
                                    .rounded(px(crate::theme::radius_menu()))
                                    .text_size(crate::theme::font(13.))
                                    .bg(p.accent.opacity(0.85))
                                    .text_color(p.flyout)
                                    .child("创建任务"),
                            ),
                    ),
            );

        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(theme::TOOLBAR_HEIGHT))
            .bottom_0()
            .flex()
            .justify_end()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(mask_color().opacity(pose.scrim)),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .pr(theme::paper_gap())
                    .pb(theme::paper_gap())
                    .child(panel),
            )
            .into_any_element()
    }
}

impl Render for CreateDrawer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            if self.leaving_at.is_some() {
                let p = Palette::current(cx);
                return self.render_exit_ghost(window, &p);
            }
            return div().into_any_element();
        }
        let p = Palette::current(cx);

        let mask = div()
            .id("create-mask")
            .absolute()
            .inset_0()
            // 遮罩必须 occlude：仅 on_mouse_down 的命中盒为 Normal，滚轮仍会穿透滚动背后列表。
            .occlude()
            .bg(mask_color())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.request_close(window, cx);
                }),
            );

        let header = self.render_header(&p, cx);
        let error = self.render_error(&p);
        let mut body = div()
            .id("create-scroll")
            .flex_1()
            .min_h_0()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(SPACE_XL))
            .px(px(SPACE_XXL))
            .py(px(SPACE_LG));
        body = body.child(self.render_properties(&p, cx));
        body = body.child(self.render_description(&p, cx));
        body = body.child(self.render_labels(&p, cx));
        body = body.child(self.render_subtasks(&p, cx));
        body = body.child(self.render_reminder(&p, cx));
        let body = crate::ui::scrollbar::scrolled(
            &self.scroll,
            crate::ui::smooth_scroll::glide_key("create"),
            p.dark,
            cx.entity().entity_id(),
            "create-scrollbar",
            body,
        )
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0();
        let footer = self.render_footer(&p, cx);

        let panel = div()
            .id("create-panel")
            .focus_trap("create-drawer", &self.focus)
            .relative()
            .h_full()
            .w(px(DRAWER_WIDTH))
            .flex()
            .flex_col()
            // Arke 浮卡口径（与右侧详情栏同源）：圆角/描边/纸面层/阴影，裁进圆角内。
            .rounded(px(theme::paper_radius()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .shadow(motion::paper_shadow(p.dark))
            .overflow_hidden()
            .text_color(p.ink)
            .role(Role::Dialog)
            .aria_label("新建任务")
            // 抽屉内部点击不得冒泡到遮罩（此前点面板空白会直接丢草稿关窗）。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()));
        let panel = panel.child(header);
        let panel = match error {
            Some(error) => panel.child(error),
            None => panel,
        };
        let panel = panel.child(body).child(footer);
        // 入场：从右侧 12px 滑入并淡入（180ms）；减弱动效不加动效直接落位。
        // open_seq 作 key，每次重新打开重播；关闭退场见 `render_exit_ghost`。
        let panel = if crate::theme::reduced_motion() {
            panel.into_any_element()
        } else {
            let scale = window.scale_factor();
            panel
                .with_animation(
                    ("create-drawer-enter", self.open_seq),
                    Animation::new(motion::SLOW).with_easing(motion::ease_out()),
                    move |element, delta| {
                        let local = delta.clamp(0., 1.);
                        let shift = f32::from(motion::drawer_slide_x(local, false));
                        let shift = (shift * scale).round() / scale;
                        element.opacity(local).left(px(shift))
                    },
                )
                .into_any_element()
        };
        // 右/下留纸面间距（与详情栏浮卡同口径），右缘对齐纸面右缘。
        let slot = div()
            .h_full()
            .flex()
            .pr(theme::paper_gap())
            .pb(theme::paper_gap())
            .child(panel);

        let mut root = div()
            .id("create-drawer-root")
            .absolute()
            .left_0()
            .right_0()
            // 让位标题栏：遮罩与抽屉都从 48px 工具栏下沿开始，窗控三键/置顶/搜索始终可点。
            .top(px(theme::TOOLBAR_HEIGHT))
            .bottom_0()
            .flex()
            .justify_end()
            .child(mask)
            .child(slot);
        // Esc 兜底（焦点不在输入框时的根级路径；输入框内由 App 级拦截器处理）。
        root = root
            .child(self.date_picker.clone())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    if this.confirm_discard {
                        this.confirm_discard = false;
                        cx.notify();
                    } else {
                        this.request_close(window, cx);
                    }
                    cx.stop_propagation();
                }
            }));
        root.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duration_minutes() {
        assert_eq!(parse_duration_minutes("90"), Some(90));
        assert_eq!(parse_duration_minutes(" 45 "), Some(45));
        assert_eq!(parse_duration_minutes(""), None);
        assert_eq!(parse_duration_minutes("   "), None);
        assert_eq!(parse_duration_minutes("abc"), None);
        assert_eq!(parse_duration_minutes("0"), None);
        assert_eq!(parse_duration_minutes("-5"), None);
        assert_eq!(parse_duration_minutes("1.5"), None);
    }

    #[test]
    fn formats_datetime_with_year() {
        use chrono::TimeZone as _;
        let ms = local_at(0, 18, 0);
        let text = crate::date_utils::format_date_time(ms);
        assert_eq!(text.len(), 16, "yyyy-MM-dd HH:mm 应固定 16 字符：{text}");
        let dt = chrono::Local.timestamp_millis_opt(ms).single().unwrap();
        assert_eq!(dt.format("%H:%M").to_string(), "18:00");
        assert_eq!(
            crate::date_utils::format_ymd(ms),
            dt.format("%Y-%m-%d").to_string()
        );
    }

    #[test]
    fn relative_reminder_options_follow_due_offsets() {
        let due = local_at(2, 18, 0);
        let options = logic::reminder_presets(Some(due), None, None);
        assert_eq!(options.len(), 4);
        assert_eq!(options[0].0, "截止当天 09:00");
        assert_eq!(options[1].2, due - 60 * 60_000);
        assert_eq!(options[2].2, due - 30 * 60_000);
        assert_eq!(options[3].2, due - 15 * 60_000);
        assert!(logic::reminder_presets(None, None, None).is_empty());
        // 结束时刻置组首（开始带时刻 + 正时长）。
        let start = local_at(2, 10, 0);
        let with_end = logic::reminder_presets(Some(due), Some(start), Some(90));
        assert_eq!(with_end[0].0, "结束时");
        assert_eq!(with_end[0].2, start + 90 * 60_000);
    }

    #[test]
    fn status_helpers_roundtrip() {
        assert_eq!(status_index("pending"), 0);
        assert_eq!(status_index("doing"), 1);
        assert_eq!(status_index("done"), 2);
        assert_eq!(status_label("doing"), "进行中");
        assert_eq!(status_label("unknown"), "待办");
    }

    #[test]
    fn priority_color_stays_in_range() {
        for priority in 0..=5 {
            let _ = theme::priority_color(priority);
        }
    }
}
