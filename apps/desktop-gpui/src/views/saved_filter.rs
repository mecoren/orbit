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

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, Entity, EventEmitter, FontWeight, SharedString, Window, div, px,
};
use orbit_core::api::saved_filter_api;
use orbit_core::models::business::{
    TodoSavedFilter, TodoSavedFilterCreateInput, TodoSavedFilterUpdateInput,
};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::theme::{Palette, RADIUS_CARD};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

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
    status: Option<i32>,
    priority_min: Option<i32>,
    due_within_days: Option<i32>,
    due_overdue: Option<bool>,
    favorite_only: Option<bool>,
    project_ids: Vec<i64>,
    label_ids: Vec<i64>,
}

impl Conditions {
    /// 拼成 core 认的 JSON（只写已设置的键，缺键 = 不过滤）。
    fn to_json(&self) -> String {
        let mut map = serde_json::Map::new();
        if let Some(status) = self.status {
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
        serde_json::Value::Object(map).to_string()
    }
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
    /// 正在改名的筛选器 id。
    renaming: Option<i64>,
}

impl SavedFilterDialog {
    pub fn new(service: Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("筛选器名称"));
        Self {
            service,
            pool: None,
            open: false,
            filters: Vec::new(),
            loading: false,
            message: None,
            name_input: name,
            conditions: Conditions::default(),
            renaming: None,
        }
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
        self.open = true;
        self.renaming = None;
        self.message = None;
        self.conditions = Conditions {
            status: preset.status,
            priority_min: preset.priority_min,
            due_within_days: preset.due_within_days,
            due_overdue: preset.due_overdue,
            favorite_only: preset.favorite_only,
            project_ids: preset.project_ids,
            label_ids: preset.label_ids,
        };
        self.name_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.refresh(cx);
    }

    /// 关闭弹层。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            cx.emit(SavedFilterEvent::Closed);
            cx.notify();
        }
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
            let loaded = handle
                .spawn(async move {
                    saved_filter_api::list_saved_filters(&pool)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.loading = false;
                match loaded {
                    Ok(list) => this.filters = list,
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 保存：新建或改名。
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let name = self.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.message = Some("请输入筛选器名称".into());
            cx.notify();
            return;
        }
        let conditions = self.conditions.to_json();
        let renaming = self.renaming;
        self.name_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.renaming = None;

        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    match renaming {
                        Some(id) => saved_filter_api::update_saved_filter(
                            &pool,
                            id,
                            &TodoSavedFilterUpdateInput {
                                name: Some(name),
                                conditions: None,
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
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.message = None;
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
        };
        cx.notify();
    }
}

/// 「从当前列表条件另存」的初始条件（由壳层从筛选状态构造）。
#[derive(Debug, Clone, Default)]
pub struct ConditionsPreset {
    pub status: Option<i32>,
    pub priority_min: Option<i32>,
    pub due_within_days: Option<i32>,
    pub due_overdue: Option<bool>,
    pub favorite_only: Option<bool>,
    pub project_ids: Vec<i64>,
    pub label_ids: Vec<i64>,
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
            .overflow_y_scroll();
        if self.filters.is_empty() {
            list = list.child(
                div()
                    .py(px(SPACE_XL))
                    .flex()
                    .justify_center()
                    .text_size(px(FONT_XS))
                    .text_color(p.muted)
                    .child(if self.loading {
                        "正在载入筛选器…"
                    } else {
                        "还没有保存的筛选器"
                    }),
            );
        } else {
            for filter in self.filters.clone() {
                let id = filter.id;
                let name = filter.name.clone();
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .h(px(FILTER_ROW_HEIGHT))
                        .px(px(SPACE_SM))
                        .rounded(px(RADIUS))
                        .hover(|style| style.bg(p.hover))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(FONT_SM))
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
                                    this.renaming = Some(id);
                                    this.name_input.update(cx, |state, cx| {
                                        state.set_value(name.clone(), window, cx)
                                    });
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            widgets::button(
                                &p,
                                ("filter-del", id as usize),
                                "删除",
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| this.delete(id, cx),
                            )),
                        ),
                );
            }
        }

        // 条件摘要
        let summary = condition_summary(&self.conditions);
        let mut body = div().flex().flex_col().gap(px(SPACE_LG)).w_full();
        body = body.child(list);
        body = body.child(
            div()
                .text_size(px(FONT_XS))
                .text_color(p.muted)
                .child(SharedString::from(format!("条件：{summary}"))),
        );
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .flex_1()
                        .h(px(32.))
                        .rounded(px(RADIUS))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .px(px(SPACE_SM))
                        .flex()
                        .items_center()
                        .child(
                            Input::new(&self.name_input)
                                .appearance(false)
                                .bordered(false),
                        ),
                )
                .child(
                    widgets::button(
                        &p,
                        "filter-submit",
                        if self.renaming.is_some() {
                            "保存名称"
                        } else {
                            "保存筛选器"
                        },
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
                    .text_size(px(FONT_XS))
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
            .flex()
            .items_center()
            .justify_center()
            .bg(p.scrim)
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx)))
            .child(
                div()
                    .id("saved-filter-card")
                    .w(px(SHEET_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .p(px(SPACE_XXL))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(FONT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child("保存筛选器"),
                            )
                            .child(
                                div()
                                    .text_size(px(FONT_XS))
                                    .text_color(p.muted)
                                    .child("把当前列表条件存成侧栏可一键切回的筛选器。"),
                            ),
                    )
                    .child(body),
            )
            .into_any_element()
    }
}

/// 条件摘要文案（给用户确认保存的是哪一组条件）。
fn condition_summary(conditions: &Conditions) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(status) = conditions.status {
        parts.push(format!("状态={status}"));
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
            status: Some(1),
            priority_min: Some(3),
            due_within_days: None,
            due_overdue: Some(true),
            favorite_only: None,
            project_ids: vec![2, 5],
            label_ids: vec![],
        };
        let json: serde_json::Value = serde_json::from_str(&conditions.to_json()).unwrap();
        assert_eq!(json["status"], 1);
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
