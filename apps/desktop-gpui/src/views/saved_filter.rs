//! 「保存为筛选器」与「筛选器管理」弹层。
//!
//! 口径（与 React 版 `saved-filter-dialog.tsx` + 侧栏筛选器组一致）：
//! 1. **条件是 JSON**：core `validate_conditions` 只允许
//!    `status / priority_min / project_ids / label_ids / due_within_days /
//!    due_overdue / favorite_only` 这些键，缺键即不过滤。本弹层用勾选与数字
//!    输入拼这份 JSON，不让用户手写。
//! 2. **保存即新建**：从当前列表条件「另存为」一条新筛选器；已存在的条目可在
//!    管理区改名与删除（改名走 update，条件保持不动）。
//! 3. **删除是软删**：core 走通用 soft delete，不进回收站列表。

use serde_json::json;

use gpui_kit::ScrollHandle;
use gpui_kit::base::ElementExt as _;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight,
    KeyDownEvent, Role, SharedString, Stateful, Subscription, Window, div, px,
};
use orbit_core::api::{business_api, saved_filter_api};
use orbit_core::models::business::{
    ListFilter, TodoLabel, TodoProject, TodoSavedFilter, TodoSavedFilterCreateInput,
    TodoSavedFilterUpdateInput,
};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::theme::Palette;
use crate::ui::menu::{self as orbit_menu, MenuItem as OrbitMenuItem};
use crate::ui::modal::{self, ModalClose, ModalMotion};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};
use crate::views::date_picker::{DatePicker, DatePickerEvent};

/// 弹层宽度。
const SHEET_WIDTH: f32 = 520.;
/// 筛选器行高。
const FILTER_ROW_HEIGHT: f32 = 40.;

/// 弹层事件。
#[derive(Debug, Clone)]
pub enum SavedFilterEvent {
    /// 筛选器集合发生变化（宿主应 reload 侧栏）。
    Changed,
    /// 用户关闭。
    Closed,
}

/// 待保存的筛选条件（拼 JSON 用；与 core 白名单键一一对应）。
#[derive(Default, Clone)]
struct Conditions {
    status: Option<String>,
    priority_min: Option<i32>,
    due_within_days: Option<i32>,
    due_overdue: Option<bool>,
    favorite_only: Option<bool>,
    project_ids: Vec<i64>,
    label_ids: Vec<i64>,
    due_from: Option<i64>,
    due_until: Option<i64>,
    created_from: Option<i64>,
    done_from: Option<i64>,
    has_reminder: Option<bool>,
    has_attachment: Option<bool>,
    has_open_subtask: Option<bool>,
}

impl Conditions {
    /// 拼成 core 认的 JSON（只写已设置的键，缺键 = 不过滤）。
    fn to_json(&self) -> String {
        let mut map = serde_json::Map::new();
        if let Some(status) = &self.status {
            map.insert("status".into(), json!(status));
        }
        if let Some(priority) = self.priority_min {
            map.insert("priority_min".into(), json!(priority));
        }
        if let Some(days) = self.due_within_days {
            map.insert("due_within_days".into(), json!(days));
        }
        if let Some(overdue) = self.due_overdue {
            map.insert("due_overdue".into(), json!(overdue));
        }
        if let Some(favorite) = self.favorite_only {
            map.insert("favorite_only".into(), json!(favorite));
        }
        if !self.project_ids.is_empty() {
            map.insert("project_ids".into(), json!(self.project_ids));
        }
        if !self.label_ids.is_empty() {
            map.insert("label_ids".into(), json!(self.label_ids));
        }
        if let Some(value) = self.due_from {
            map.insert("due_from".into(), json!(value));
        }
        if let Some(value) = self.due_until {
            map.insert("due_until".into(), json!(value));
        }
        if let Some(value) = self.created_from {
            map.insert("created_from".into(), json!(value));
        }
        if let Some(value) = self.done_from {
            map.insert("done_from".into(), json!(value));
        }
        if let Some(value) = self.has_reminder {
            map.insert("has_reminder".into(), json!(value));
        }
        if let Some(value) = self.has_attachment {
            map.insert("has_attachment".into(), json!(value));
        }
        if let Some(value) = self.has_open_subtask {
            map.insert("has_open_subtask".into(), json!(value));
        }
        serde_json::Value::Object(map).to_string()
    }

    /// 严格解析：JSON 损坏/不是对象 → Err（编辑入口据此提示，不静默丢条件）。
    fn parse_json(raw: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(raw).map_err(|error| format!("条件 JSON 损坏：{error}"))?;
        if !value.is_object() {
            return Err("条件 JSON 不是对象".to_string());
        }
        Ok(Self::from_value(&value))
    }

    fn from_value(value: &serde_json::Value) -> Self {
        let object = value.as_object();
        let number = |key: &str| object.and_then(|map| map.get(key)).and_then(|v| v.as_i64());
        let boolean = |key: &str| {
            object
                .and_then(|map| map.get(key))
                .and_then(|v| v.as_bool())
        };
        let ids = |key: &str| {
            object
                .and_then(|map| map.get(key))
                .and_then(|v| v.as_array())
                .map(|items| items.iter().filter_map(|item| item.as_i64()).collect())
                .unwrap_or_default()
        };
        Self {
            status: object
                .and_then(|map| map.get("status"))
                .and_then(|v| v.as_str())
                .map(str::to_string),
            priority_min: number("priority_min").map(|value| value as i32),
            due_within_days: number("due_within_days").map(|value| value as i32),
            due_overdue: boolean("due_overdue"),
            favorite_only: boolean("favorite_only"),
            project_ids: ids("project_ids"),
            label_ids: ids("label_ids"),
            due_from: number("due_from"),
            due_until: number("due_until"),
            created_from: number("created_from"),
            done_from: number("done_from"),
            has_reminder: boolean("has_reminder"),
            has_attachment: boolean("has_attachment"),
            has_open_subtask: boolean("has_open_subtask"),
        }
    }
}

/// 条件档位行：标签 + 当前值 + 下拉箭头，整行可点并循环到下一档。
fn cycle_row(
    p: &Palette,
    label: &'static str,
    value: String,
    id: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let aria = SharedString::from(format!("{label}：{value}，点击切换"));
    widgets::keyboard_focus(
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(aria)
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(30.))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .cursor_pointer()
            .hover(|style| style.bg(p.hover))
            .on_click(on_click)
            .child(
                div()
                    .w(px(88.))
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.ink)
                    .child(value),
            )
            .child(widgets::icon(widgets::icons::CHEVRON_DOWN, 12., p.faint)),
        p.accent,
    )
}

/// 条件编辑里用菜单选档的三行（其余行仍循环/多选）。
#[derive(Clone, Copy)]
enum ConditionField {
    Status,
    Priority,
    Due,
}

/// 本地毫秒 → `YYYY-MM-DD`（编辑回填用）。
fn date_text(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|value| {
            value
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d")
                .to_string()
        })
        .unwrap_or_default()
}

/// 筛选器弹层。
pub struct SavedFilterDialog {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    filters: Vec<TodoSavedFilter>,
    loading: bool,
    message: Option<SharedString>,
    /// 名称输入（新建与改名共用）。
    name_input: Entity<InputState>,
    conditions: Conditions,
    /// 项目/标签全集（多选行渲染用）。
    projects: Vec<TodoProject>,
    labels: Vec<TodoLabel>,
    /// 日期范围（纯日期选择器；截止起/止、创建起、完成起）。
    date_picker: Entity<DatePicker>,
    /// 当前选择器写回字段：0=截止起 1=截止止 2=创建起 3=完成起。
    picker_field: usize,
    picker_sub: Option<Subscription>,
    /// 正在编辑的筛选器 id（改名 + 改条件）。
    renaming: Option<i64>,
    /// 条件 JSON 损坏：禁止保存，绝不能用空条件覆盖原筛选器（不可逆）。
    conditions_broken: bool,
    /// 待删除筛选器的行内二次确认（None = 无）。
    confirm_delete: Option<i64>,
    /// 卡面焦点陷阱（Tab 循环不逃出弹层）。
    focus: FocusHandle,
    /// 筛选器列表滚动句柄。
    list_scroll: ScrollHandle,
    /// 条件编辑区滚动句柄。
    form_scroll: ScrollHandle,
    /// R76：进出场姿态时钟（与根级对话框同源，退场窗结束后才释放数据）。
    motion: ModalMotion,
    /// 保存在途锁：提交期间忽略重复点击/回车，防止重复创建或重复更新。
    busy: bool,
    /// 名称输入订阅（输入即清过期错误、回车提交）。
    _name_sub: Option<Subscription>,
    /// R84：IME 组合态 Esc 守卫订阅（筛选器名称输入用）。
    _ime_sub: Option<Subscription>,
}

impl SavedFilterDialog {
    pub fn new(service: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("筛选器名称"));
        let date_picker = cx.new(|cx| DatePicker::new(window, cx));
        let mut this = Self {
            service,
            pool: None,
            motion: ModalMotion::default(),
            open: false,
            filters: Vec::new(),
            loading: false,
            message: None,
            name_input: name,
            conditions: Conditions::default(),
            projects: Vec::new(),
            labels: Vec::new(),
            date_picker: date_picker.clone(),
            picker_field: 0,
            picker_sub: None,
            renaming: None,
            conditions_broken: false,
            confirm_delete: None,
            focus: cx.focus_handle(),
            list_scroll: ScrollHandle::new(),
            form_scroll: ScrollHandle::new(),
            busy: false,
            _name_sub: None,
            _ime_sub: None,
        };
        let name_input = this.name_input.clone();
        this._name_sub = Some(cx.subscribe_in(
            &name_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if this.message.take().is_some() {
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.submit(window, cx);
                }
                _ => {}
            },
        ));
        let ime_weak = cx.weak_entity();
        this._ime_sub = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let consumed = ime_weak
                .update(cx, |this, cx| {
                    this.open
                        && crate::ui::field::cancel_input_composition(&this.name_input, window, cx)
                })
                .unwrap_or(false);
            if consumed {
                cx.stop_propagation();
            }
        }));
        this.picker_sub = Some(cx.subscribe_in(
            &date_picker,
            window,
            |this, _, event: &DatePickerEvent, _window, cx| {
                if let DatePickerEvent::Picked(value) = event {
                    match this.picker_field {
                        0 => this.conditions.due_from = *value,
                        1 => this.conditions.due_until = *value,
                        2 => this.conditions.created_from = *value,
                        _ => this.conditions.done_from = *value,
                    }
                    // 截止区间一选即接管该维度（Tauri 同口径：清相对窗口/仅逾期互斥）。
                    if this.picker_field <= 1 {
                        this.conditions.due_within_days = None;
                        this.conditions.due_overdue = None;
                    }
                    cx.notify();
                }
            },
        ));
        this
    }

    /// 根级挂载的日期选择器实体（宿主把它作为全窗 overlay 渲染）。
    pub fn date_picker_overlay(&self) -> Entity<DatePicker> {
        self.date_picker.clone()
    }

    pub fn date_picker_open(&self, cx: &App) -> bool {
        self.date_picker.read(cx).is_open()
    }

    pub fn cancel_date_picker(&mut self, cx: &mut Context<Self>) {
        self.date_picker.update(cx, |picker, cx| picker.cancel(cx));
    }

    /// 把既有筛选器的名称与条件一起回填表单（改名/编辑共用）：避免改名时拿上一次
    /// 编辑残留的条件整表覆盖目标筛选器。
    fn load_filter_into_form(
        &mut self,
        id: i64,
        name: String,
        conditions_raw: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.renaming = Some(id);
        match Conditions::parse_json(conditions_raw) {
            Ok(conditions) => {
                self.conditions = conditions;
                self.conditions_broken = false;
                self.message = None;
            }
            Err(error) => {
                self.conditions = Conditions::default();
                self.conditions_broken = true;
                self.message = Some(
                    format!("{error}；为避免用空条件覆盖原设置，已禁止保存，请删除后重新创建")
                        .into(),
                );
            }
        }
        self.name_input
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.date_picker.update(cx, |picker, cx| picker.cancel(cx));
        cx.notify();
    }

    /// 打开弹层；`preset` 是「从当前列表条件另存」的初始条件。
    pub fn open(
        &mut self,
        pool: SqlitePool,
        preset: ConditionsPreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pool = Some(pool);
        self.motion.open();
        self.open = true;
        self.renaming = None;
        self.message = None;
        self.conditions_broken = false;
        self.conditions = Conditions {
            status: preset.status,
            priority_min: preset.priority_min,
            due_within_days: preset.due_within_days,
            due_overdue: preset.due_overdue,
            favorite_only: preset.favorite_only,
            project_ids: preset.project_ids,
            label_ids: preset.label_ids,
            ..Default::default()
        };
        self.name_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        // 打开即关闭残留的日期选择器（条件已重置为空）。
        self.date_picker.update(cx, |picker, cx| picker.cancel(cx));
        self.refresh(cx);
        // 打开即接管焦点：focus_trap 激活，Esc 由卡片收到后再卸载。
        window.focus(&self.focus, cx);
    }

    /// 关闭弹层：进入 100ms 退场窗，到期后在 [`ModalClose::finish_modal_close`] 收口。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 载入筛选器列表。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.loading = true;
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let (filters, projects, labels) = handle
                .spawn(async move {
                    let filters = saved_filter_api::list_saved_filters(&pool)
                        .await
                        .map_err(|error| error.to_string());
                    let projects = business_api::list_todo_projects(
                        &pool,
                        &ListFilter {
                            page: 1,
                            page_size: 500,
                            ..Default::default()
                        },
                    )
                    .await
                    .unwrap_or_default();
                    let labels = business_api::list_todo_labels(
                        &pool,
                        &ListFilter {
                            page: 1,
                            page_size: 500,
                            ..Default::default()
                        },
                    )
                    .await
                    .unwrap_or_default();
                    (filters, projects, labels)
                })
                .await
                .unwrap_or_else(|error| (Err(error.to_string()), Vec::new(), Vec::new()));
            this.update(cx, |this, cx| {
                this.loading = false;
                match filters {
                    Ok(list) => this.filters = list,
                    Err(error) => this.message = Some(error.into()),
                }
                this.projects = projects;
                this.labels = labels;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 保存：新建或改名。在途防重入，失败保留名称与编辑态便于重试。
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let name = self.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.message = Some("请输入筛选器名称".into());
            cx.notify();
            return;
        }
        // 条件损坏 → 禁止保存（Tauri `conditionsBroken` 同口径）：空表单拼出的
        // "{}" 会把原条件不可逆清空。
        if self.conditions_broken {
            self.message = Some("筛选条件数据损坏，已禁止保存；请删除后重新创建该筛选器".into());
            cx.notify();
            return;
        }
        if crate::logic::due_range_is_inverted(self.conditions.due_from, self.conditions.due_until)
        {
            self.message = Some("截止区间起始日必须早于结束日（左闭右开）".into());
            cx.notify();
            return;
        }
        // 截止区间与「相对窗口/仅逾期」互斥（Tauri 同口径）：区间一旦填写即接管该维度。
        if self.conditions.due_from.is_some() || self.conditions.due_until.is_some() {
            self.conditions.due_within_days = None;
            self.conditions.due_overdue = None;
        }
        let conditions = self.conditions.to_json();
        let renaming = self.renaming;
        self.busy = true;
        self.message = None;
        cx.notify();

        let handle = self.service.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = handle
                .spawn(async move {
                    match renaming {
                        Some(id) => saved_filter_api::update_saved_filter(
                            &pool,
                            id,
                            &TodoSavedFilterUpdateInput {
                                name: Some(name),
                                conditions: Some(conditions),
                                sort_order: None,
                            },
                        )
                        .await
                        .map(|_| ()),
                        None => saved_filter_api::create_saved_filter(
                            &pool,
                            &TodoSavedFilterCreateInput {
                                name,
                                conditions,
                                sort_order: None,
                            },
                        )
                        .await
                        .map(|_| ()),
                    }
                    .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.message = None;
                        this.renaming = None;
                        this.name_input
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        cx.emit(SavedFilterEvent::Changed);
                        this.refresh(cx);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 删除筛选器（软删）。
    fn delete(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    saved_filter_api::delete_saved_filter(&pool, id)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.filters.retain(|filter| filter.id != id);
                        cx.emit(SavedFilterEvent::Changed);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 把当前列表条件带入弹层（「保存为筛选器」入口用）。
    pub fn set_preset(&mut self, preset: ConditionsPreset, cx: &mut Context<Self>) {
        self.conditions = Conditions {
            status: preset.status,
            priority_min: preset.priority_min,
            due_within_days: preset.due_within_days,
            due_overdue: preset.due_overdue,
            favorite_only: preset.favorite_only,
            project_ids: preset.project_ids,
            label_ids: preset.label_ids,
            ..Default::default()
        };
        cx.notify();
    }

    /// 条件档位选项（显示文案 + 是否当前档）。
    fn condition_options(&self, field: ConditionField) -> Vec<(&'static str, bool)> {
        match field {
            ConditionField::Status => {
                let current = self.conditions.status.as_deref();
                vec![
                    ("不限", current.is_none()),
                    ("待处理", current == Some("pending")),
                    ("进行中", current == Some("doing")),
                    ("已完成", current == Some("done")),
                ]
            }
            ConditionField::Priority => {
                let mut options = vec![("不限", self.conditions.priority_min.is_none())];
                for (index, label) in crate::state::PRIORITY_LABELS.iter().enumerate() {
                    options.push((label, self.conditions.priority_min == Some(index as i32)));
                }
                options
            }
            ConditionField::Due => {
                let current = if self.conditions.due_overdue == Some(true) {
                    Some(0)
                } else {
                    self.conditions.due_within_days
                };
                let mut options = vec![("不限", current.is_none())];
                for (days, label) in crate::logic::DUE_WINDOW_CHOICES {
                    options.push((label, current == Some(days)));
                }
                options.push(("仅逾期", current == Some(0)));
                options
            }
        }
    }

    fn apply_condition(
        &mut self,
        field: ConditionField,
        index: usize,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        match field {
            ConditionField::Status => {
                self.conditions.status = match index {
                    1 => Some("pending".into()),
                    2 => Some("doing".into()),
                    3 => Some("done".into()),
                    _ => None,
                };
            }
            ConditionField::Priority => {
                self.conditions.priority_min = (index > 0).then_some(index as i32 - 1);
            }
            ConditionField::Due => {
                // 选相对窗口/仅逾期时清空绝对区间（三互斥，Tauri 同口径）。
                self.conditions.due_from = None;
                self.conditions.due_until = None;
                let windows = crate::logic::DUE_WINDOW_CHOICES.len();
                if index == 0 {
                    self.conditions.due_overdue = None;
                    self.conditions.due_within_days = None;
                } else if index <= windows {
                    self.conditions.due_overdue = None;
                    self.conditions.due_within_days =
                        Some(crate::logic::DUE_WINDOW_CHOICES[index - 1].0);
                } else {
                    self.conditions.due_overdue = Some(true);
                    self.conditions.due_within_days = None;
                }
            }
        }
    }

    /// 档位行：点击贴行下沿弹出玻璃菜单，当前档打勾（Tauri 下拉同口径）。
    fn condition_menu_row(
        &self,
        p: &Palette,
        label: &'static str,
        value: String,
        id: &'static str,
        field: ConditionField,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let trigger_bounds = orbit_menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        let aria = SharedString::from(format!("{label}：{value}，点击选择"));
        widgets::keyboard_focus(
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(aria)
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .h(px(30.))
                .px(px(SPACE_SM))
                .rounded(px(crate::theme::radius_control()))
                .cursor_pointer()
                .hover(|style| style.bg(p.hover))
                .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let dialog = cx.entity().downgrade();
                    let items: Vec<OrbitMenuItem> = this
                        .condition_options(field)
                        .into_iter()
                        .enumerate()
                        .map(|(index, (label, checked))| {
                            let dialog = dialog.clone();
                            OrbitMenuItem::new(label).checked(checked).on_click(
                                move |window, cx| {
                                    let _ = dialog.update(cx, |this, cx| {
                                        this.apply_condition(field, index, window, cx);
                                        cx.notify();
                                    });
                                },
                            )
                        })
                        .collect();
                    orbit_menu::open_global(
                        orbit_menu::trigger_anchor(&trigger_bounds, window),
                        items,
                        window,
                        cx,
                    );
                }))
                .child(
                    div()
                        .w(px(88.))
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.ink)
                        .child(value),
                )
                .child(widgets::icon(widgets::icons::CHEVRON_DOWN, 12., p.faint)),
            p.accent,
        )
        .into_any_element()
    }

    /// 单个绝对日期字段（纯日期选择器触发钮 + 清空；无自由文本，非法输入不可产生）。
    fn date_field_row(
        &self,
        p: &Palette,
        label: &'static str,
        field: usize,
        value: Option<i64>,
        title: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let display = value.map(date_text).unwrap_or_default();
        let has_value = value.is_some();
        let trigger = div()
            .id(SharedString::from(format!("filter-date-{field}")))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("选择{label}")))
            .tab_index(0)
            .flex_1()
            .min_w_0()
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
            .child(widgets::icon("icons/calendar.svg", 13., p.muted))
            .child(if has_value {
                display
            } else {
                "选择日期".to_string()
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.picker_field = field;
                let current = match field {
                    0 => this.conditions.due_from,
                    1 => this.conditions.due_until,
                    2 => this.conditions.created_from,
                    _ => this.conditions.done_from,
                };
                this.date_picker.update(cx, |picker, cx| {
                    picker.open_date_only(current, title, cx);
                });
                cx.notify();
            }));
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(32.))
            .child(
                div()
                    .w(px(88.))
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_XS))
                    .child(trigger),
            );
        if has_value {
            row = row.child(
                div()
                    .id(SharedString::from(format!("filter-date-clear-{field}")))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!("清除{label}")))
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded(px(crate::theme::radius_control()))
                    .cursor_pointer()
                    .text_color(p.muted)
                    .hover(move |style| style.bg(p.hover).text_color(p.ink))
                    .focus_visible(move |style| style.bg(p.hover).text_color(p.ink))
                    .child(widgets::icon(widgets::icons::X, 12., p.muted))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        match field {
                            0 => this.conditions.due_from = None,
                            1 => this.conditions.due_until = None,
                            2 => this.conditions.created_from = None,
                            _ => this.conditions.done_from = None,
                        }
                        if field <= 1 {
                            this.conditions.due_within_days = None;
                            this.conditions.due_overdue = None;
                        }
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    /// 14 键条件编辑区：状态/优先级/截止预设/收藏/项目/标签/日期/存在性。
    fn conditions_form(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        // 14 键条件编辑区（点行循环档位；项目/标签为多选 chips）。
        let mut form = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_XS))
            .id("saved-filter-form")
            .max_h(px(360.))
            .track_scroll(&self.form_scroll)
            .overflow_y_scroll();
        form = form.child(
            self.condition_menu_row(
                p,
                "状态",
                match self.conditions.status.as_deref() {
                    Some("pending") => "待处理",
                    Some("doing") => "进行中",
                    Some("done") => "已完成",
                    _ => "不限",
                }
                .to_string(),
                "filter-status",
                ConditionField::Status,
                cx,
            ),
        );
        form = form.child(
            self.condition_menu_row(
                p,
                "优先级下限",
                self.conditions
                    .priority_min
                    .map(|priority| {
                        crate::state::PRIORITY_LABELS
                            .get(priority as usize)
                            .copied()
                            .unwrap_or("无")
                            .to_string()
                    })
                    .unwrap_or_else(|| "不限".to_string()),
                "filter-priority",
                ConditionField::Priority,
                cx,
            ),
        );
        let due_label = if self.conditions.due_overdue == Some(true) {
            "仅逾期"
        } else {
            self.conditions
                .due_within_days
                .and_then(crate::logic::due_window_label)
                .unwrap_or("不限")
        };
        form = form.child(self.condition_menu_row(
            p,
            "截止范围",
            due_label.to_string(),
            "filter-due-preset",
            ConditionField::Due,
            cx,
        ));
        form = form.child(cycle_row(
            p,
            "仅收藏",
            if self.conditions.favorite_only == Some(true) {
                "是"
            } else {
                "否"
            }
            .to_string(),
            "filter-favorite",
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.conditions.favorite_only =
                    (this.conditions.favorite_only != Some(true)).then_some(true);
                cx.notify();
            }),
        ));

        // 项目多选。
        let mut projects_row = div()
            .flex()
            .items_start()
            .gap(px(SPACE_MD))
            .py(px(SPACE_XS))
            .child(
                div()
                    .w(px(88.))
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("项目"),
            );
        let mut project_chips = div().flex_1().flex().flex_wrap().gap(px(SPACE_XS));
        if self.projects.is_empty() {
            project_chips = project_chips.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("暂无项目"),
            );
        } else {
            for project in &self.projects {
                let id = project.id;
                let selected = self.conditions.project_ids.contains(&id);
                let title = project.title.clone();
                let hover_bg = if selected {
                    p.accent.opacity(0.18)
                } else {
                    p.hover
                };
                project_chips = project_chips.child(
                    div()
                        .id(("filter-project", id as usize))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("按项目筛选：{title}")))
                        .aria_toggled(selected.into())
                        .tab_index(0)
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(if selected { p.accent } else { p.stroke })
                        .focus_visible(move |style| style.border_color(p.ink))
                        .bg(if selected { p.accent_soft() } else { p.control })
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if selected { p.accent } else { p.muted })
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover_bg))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if let Some(index) = this
                                .conditions
                                .project_ids
                                .iter()
                                .position(|value| *value == id)
                            {
                                this.conditions.project_ids.remove(index);
                            } else {
                                this.conditions.project_ids.push(id);
                            }
                            cx.notify();
                        }))
                        .child(title),
                );
            }
        }
        projects_row = projects_row.child(project_chips);

        // 标签多选。
        let mut labels_row = div()
            .flex()
            .items_start()
            .gap(px(SPACE_MD))
            .py(px(SPACE_XS))
            .child(
                div()
                    .w(px(88.))
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("标签"),
            );
        let mut label_chips = div().flex_1().flex().flex_wrap().gap(px(SPACE_XS));
        if self.labels.is_empty() {
            label_chips = label_chips.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("暂无标签"),
            );
        } else {
            for label in &self.labels {
                let id = label.id;
                let selected = self.conditions.label_ids.contains(&id);
                let title = label.title.clone();
                let hover_bg = if selected {
                    p.accent.opacity(0.18)
                } else {
                    p.hover
                };
                label_chips = label_chips.child(
                    div()
                        .id(("filter-label", id as usize))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("按标签筛选：{title}")))
                        .aria_toggled(selected.into())
                        .tab_index(0)
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(if selected { p.accent } else { p.stroke })
                        .focus_visible(move |style| style.border_color(p.ink))
                        .bg(if selected { p.accent_soft() } else { p.control })
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if selected { p.accent } else { p.muted })
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover_bg))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if let Some(index) = this
                                .conditions
                                .label_ids
                                .iter()
                                .position(|value| *value == id)
                            {
                                this.conditions.label_ids.remove(index);
                            } else {
                                this.conditions.label_ids.push(id);
                            }
                            cx.notify();
                        }))
                        .child(title),
                );
            }
        }
        labels_row = labels_row.child(label_chips);

        form = form.child(projects_row).child(labels_row);

        form = form
            .child(self.date_field_row(p, "截止起", 0, self.conditions.due_from, "截止起始日", cx))
            .child(self.date_field_row(
                p,
                "截止止",
                1,
                self.conditions.due_until,
                "截止结束日（不含）",
                cx,
            ))
            .child(self.date_field_row(
                p,
                "创建起",
                2,
                self.conditions.created_from,
                "创建晚于",
                cx,
            ))
            .child(self.date_field_row(p, "完成起", 3, self.conditions.done_from, "完成晚于", cx));
        if self.conditions.due_from.is_some() || self.conditions.due_until.is_some() {
            form = form.child(
                div().flex().justify_end().child(
                    widgets::button(p, "filter-clear-due-range", "清除区间", ButtonKind::Ghost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.conditions.due_from = None;
                            this.conditions.due_until = None;
                            cx.notify();
                        })),
                ),
            );
        }
        if crate::logic::due_range_is_inverted(self.conditions.due_from, self.conditions.due_until)
        {
            form = form.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child("截止区间起始不早于结束，该维度恒无命中（左闭右开）"),
            );
        }

        for (label, value, id) in [
            (
                "有提醒",
                self.conditions.has_reminder,
                "filter-has-reminder",
            ),
            (
                "有附件",
                self.conditions.has_attachment,
                "filter-has-attachment",
            ),
            (
                "有未完成子任务",
                self.conditions.has_open_subtask,
                "filter-has-subtask",
            ),
        ] {
            let text = match value {
                Some(true) => "有",
                Some(false) => "无",
                None => "不限",
            };
            form = form.child(cycle_row(
                p,
                label,
                text.to_string(),
                id,
                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    match id {
                        "filter-has-reminder" => {
                            this.conditions.has_reminder = match this.conditions.has_reminder {
                                None => Some(true),
                                Some(true) => Some(false),
                                _ => None,
                            };
                        }
                        "filter-has-attachment" => {
                            this.conditions.has_attachment = match this.conditions.has_attachment {
                                None => Some(true),
                                Some(true) => Some(false),
                                _ => None,
                            };
                        }
                        _ => {
                            this.conditions.has_open_subtask =
                                match this.conditions.has_open_subtask {
                                    None => Some(true),
                                    Some(true) => Some(false),
                                    _ => None,
                                };
                        }
                    }
                    cx.notify();
                }),
            ));
        }
        crate::ui::scrollbar::scrolled(
            &self.form_scroll,
            crate::ui::smooth_scroll::glide_key("saved-filter-form"),
            p.dark,
            cx.entity().entity_id(),
            "saved-filter-form-scrollbar",
            form,
        )
        .into_any_element()
    }
}

/// 「从当前列表条件另存」的初始条件（由壳层从筛选状态构造）。
#[derive(Debug, Clone, Default)]
pub struct ConditionsPreset {
    pub status: Option<String>,
    pub priority_min: Option<i32>,
    pub due_within_days: Option<i32>,
    pub due_overdue: Option<bool>,
    pub favorite_only: Option<bool>,
    pub project_ids: Vec<i64>,
    pub label_ids: Vec<i64>,
}

impl ModalClose for SavedFilterDialog {
    fn modal_motion(&mut self) -> &mut ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P-P2-25：退场窗结束后释放筛选器/项目/标签全集，输入框实体保留复用。
            self.filters.clear();
            self.projects.clear();
            self.labels.clear();
            self.renaming = None;
            self.confirm_delete = None;
            self.conditions_broken = false;
            self.pool = None;
            self.date_picker.update(cx, |picker, cx| picker.cancel(cx));
            cx.emit(SavedFilterEvent::Closed);
            cx.notify();
        }
    }
}

impl EventEmitter<SavedFilterEvent> for SavedFilterDialog {}

impl Render for SavedFilterDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);

        let mut list = div()
            .id("saved-filter-list")
            .flex()
            .flex_col()
            .max_h(px(200.))
            .track_scroll(&self.list_scroll)
            .overflow_y_scroll();
        if self.filters.is_empty() {
            list = list.child(
                div()
                    .py(px(SPACE_XL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(if self.loading {
                        crate::ui::spinner::spinner_text(&p, "正在载入筛选器…")
                    } else {
                        div().child("还没有保存的筛选器")
                    }),
            );
        } else {
            for filter in self.filters.clone() {
                let id = filter.id;
                let name = filter.name.clone();
                let rename_name = name.clone();
                let rename_conditions = filter.conditions.clone();
                let conditions_raw = filter.conditions.clone();
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .h(px(FILTER_ROW_HEIGHT))
                        .px(px(SPACE_SM))
                        .rounded(px(crate::theme::radius_control()))
                        .hover(|style| style.bg(p.hover))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.ink)
                                .child(SharedString::from(name.clone())),
                        )
                        .child(
                            widgets::button(
                                &p,
                                ("filter-rename", id as usize),
                                "改名",
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, window, cx| {
                                    this.load_filter_into_form(
                                        id,
                                        rename_name.clone(),
                                        &rename_conditions,
                                        window,
                                        cx,
                                    );
                                },
                            )),
                        )
                        .child(
                            widgets::button(
                                &p,
                                ("filter-edit", id as usize),
                                "编辑",
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, window, cx| {
                                    this.load_filter_into_form(
                                        id,
                                        name.clone(),
                                        &conditions_raw,
                                        window,
                                        cx,
                                    );
                                },
                            )),
                        )
                        .child(if self.confirm_delete == Some(id) {
                            let cancel: SharedString = format!("filter-del-cancel-{id}").into();
                            let confirm: SharedString = format!("filter-del-ok-{id}").into();
                            let cancel_click = cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.confirm_delete = None;
                                cx.notify();
                            });
                            let confirm_click =
                                cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.confirm_delete = None;
                                    this.delete(id, cx);
                                });
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SPACE_XS))
                                .child(
                                    widgets::button_small(&p, cancel, "取消", ButtonKind::Ghost)
                                        .on_click(cancel_click),
                                )
                                .child(
                                    widgets::button_small(&p, confirm, "删除", ButtonKind::Danger)
                                        .on_click(confirm_click),
                                )
                                .into_any_element()
                        } else {
                            widgets::button(
                                &p,
                                ("filter-del", id as usize),
                                "删除",
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.confirm_delete = Some(id);
                                cx.notify();
                            }))
                            .into_any_element()
                        }),
                );
            }
        }

        // 条件摘要
        let summary = condition_summary(&self.conditions);
        let mut body = div().flex().flex_col().gap(px(SPACE_LG)).w_full();
        body = body.child(crate::ui::scrollbar::scrolled(
            &self.list_scroll,
            crate::ui::smooth_scroll::glide_key("saved-filter-list"),
            p.dark,
            cx.entity().entity_id(),
            "saved-filter-list-scrollbar",
            list,
        ));
        body = body.child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(SharedString::from(format!("条件：{summary}"))),
        );

        body = body.child(self.conditions_form(&p, cx));
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .flex_1()
                        .h(px(32.))
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .px(px(SPACE_SM))
                        .flex()
                        .items_center()
                        .child(
                            crate::ui::field::input(&self.name_input)
                                .appearance(false)
                                .bordered(false),
                        ),
                )
                .child(
                    widgets::button_busy(
                        &p,
                        "filter-submit",
                        if self.renaming.is_some() {
                            "保存名称"
                        } else {
                            "保存筛选器"
                        },
                        "保存中…",
                        self.busy,
                        ButtonKind::Primary,
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)),
                    ),
                ),
        );
        if let Some(message) = &self.message {
            body = body.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(message.clone()),
            );
        }
        body = body.child(
            div().flex().justify_end().child(
                widgets::button(&p, "filter-close", "关闭", ButtonKind::Secondary)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx))),
            ),
        );

        div()
            .id("saved-filter-overlay")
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
                "saved-filter-card",
                div()
                    .id("saved-filter-card")
                    .focus_trap("saved-filter-dialog", &self.focus)
                    .w(px(SHEET_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .p(px(SPACE_XXL))
                    .role(Role::Dialog)
                    .aria_label("保存筛选器")
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                        if event.keystroke.key == "escape" {
                            this.close(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child("保存筛选器"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("把当前列表条件存成侧栏可一键切回的筛选器。"),
                            ),
                    )
                    .child(body),
            ))
            .into_any_element()
    }
}

/// 条件摘要文案（给用户确认保存的是哪一组条件）。
fn condition_summary(conditions: &Conditions) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(status) = &conditions.status {
        let label = match status.as_str() {
            "pending" => "待处理",
            "doing" => "进行中",
            "done" => "已完成",
            other => other,
        };
        parts.push(format!("状态={label}"));
    }
    if conditions.due_from.is_some() || conditions.due_until.is_some() {
        parts.push("截止区间".into());
    }
    if conditions.created_from.is_some() {
        parts.push("创建时间".into());
    }
    if conditions.done_from.is_some() {
        parts.push("完成时间".into());
    }
    if let Some(value) = conditions.has_reminder {
        parts.push(if value { "有提醒" } else { "无提醒" }.into());
    }
    if let Some(value) = conditions.has_attachment {
        parts.push(if value { "有附件" } else { "无附件" }.into());
    }
    if let Some(value) = conditions.has_open_subtask {
        parts.push(
            if value {
                "有未完成子任务"
            } else {
                "无未完成子任务"
            }
            .into(),
        );
    }
    if let Some(priority) = conditions.priority_min {
        parts.push(format!("优先级≥{priority}"));
    }
    if let Some(days) = conditions.due_within_days {
        parts.push(format!("{days} 天内到期"));
    }
    if conditions.due_overdue == Some(true) {
        parts.push("仅逾期".into());
    }
    if conditions.favorite_only == Some(true) {
        parts.push("仅收藏".into());
    }
    if !conditions.project_ids.is_empty() {
        parts.push(format!("{} 个项目", conditions.project_ids.len()));
    }
    if !conditions.label_ids.is_empty() {
        parts.push(format!("{} 个标签", conditions.label_ids.len()));
    }
    if parts.is_empty() {
        "全部任务（无条件）".into()
    } else {
        parts.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_conditions_serialize_to_empty_object() {
        let conditions = Conditions::default();
        assert_eq!(conditions.to_json(), "{}");
    }

    #[test]
    fn conditions_only_emit_set_keys() {
        let conditions = Conditions {
            status: Some("doing".into()),
            priority_min: Some(3),
            due_within_days: None,
            due_overdue: Some(true),
            favorite_only: None,
            project_ids: vec![2, 5],
            label_ids: vec![],
            ..Default::default()
        };
        let json: serde_json::Value = serde_json::from_str(&conditions.to_json()).unwrap();
        assert_eq!(json["status"], "doing");
        assert_eq!(json["priority_min"], 3);
        assert_eq!(json["due_overdue"], true);
        assert_eq!(json["project_ids"], serde_json::json!([2, 5]));
        assert!(json.get("due_within_days").is_none());
        assert!(json.get("label_ids").is_none());
    }

    #[test]
    fn summary_handles_empty_and_multi() {
        assert_eq!(
            condition_summary(&Conditions::default()),
            "全部任务（无条件）"
        );
        let conditions = Conditions {
            priority_min: Some(3),
            due_overdue: Some(true),
            ..Default::default()
        };
        let summary = condition_summary(&conditions);
        assert!(summary.contains("优先级≥3"));
        assert!(summary.contains("仅逾期"));
    }
}
