//! 周回顾中心弹层：待回顾项目列表 + 三个处置动作。
//!
//! 口径（与 React 版 `review-center.tsx` / `weekly-review-dialog.tsx` 一致）：
//! 1. **只列已到期项目**：core `list_projects_due_for_review` 已按「周期开启且
//!    到期日 ≤ 今天」筛过，按逾期天数降序（最久没回顾的排最前）。
//! 2. **三个动作都是 core 语义化入口**：`mark_project_reviewed`（写 last_at）、
//!    `snooze_project_review`（暂缓到某个日期）、`set_project_review_interval`
//!    （改周期 / 关闭）。
//! 3. **不做批量**：回顾是逐个项目的决定，批量「全部标记已回顾」会让周期失去意义。

use gpui_kit::ScrollHandle;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, Role, SharedString, Window, div, px,
};
use orbit_core::api::project_review_api::{self, ProjectReviewStatus};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::theme::{Palette, project_color};
use crate::ui::modal::{self, ModalClose, ModalMotion};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

/// 弹层宽度。
const SHEET_WIDTH: f32 = 560.;
/// 项目行最小高度。
const REVIEW_ROW_HEIGHT: f32 = 64.;
/// 周期档位（值, 文案）：0 = 关闭。含「每天」，与项目编辑五档同集（另保留季度档）。
const INTERVALS: [(i64, &str); 6] = [
    (0, "关闭"),
    (1, "每天"),
    (7, "每周"),
    (14, "每两周"),
    (30, "每月"),
    (90, "每季度"),
];

/// 弹层事件。
#[derive(Debug, Clone)]
pub enum ReviewEvent {
    /// 有项目被处置（宿主应 reload 侧栏「待回顾」徽标）。
    Changed,
    /// 用户关闭。
    Closed,
    /// 开始按项目回顾：宿主打开周回顾向导（任务集已按项目收窄）。
    StartReview { id: i64, title: String },
}

/// 周回顾弹层。
pub struct ReviewCenter {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    loading: bool,
    /// 待回顾项目（已按逾期降序）。
    rows: Vec<ProjectReviewStatus>,
    message: Option<SharedString>,
    /// 正在展开周期选择的项目 id。
    editing_interval: Option<i64>,
    /// 行级写库在途锁：防连点「已回顾/暂缓/周期」重复提交。
    busy: bool,
    /// 列表滚动句柄（自绘滚动条 + 滑行）。
    scroll: ScrollHandle,
    /// 弹层焦点句柄（打开即聚焦 + Tab 圈定 + Esc 关闭）。
    focus: FocusHandle,
    /// R76：进出场姿态时钟（与根级对话框同源，退场窗结束后才释放清单）。
    motion: ModalMotion,
}

impl ReviewCenter {
    pub fn new(service: Handle, cx: &mut Context<Self>) -> Self {
        Self {
            service,
            pool: None,
            open: false,
            loading: false,
            rows: Vec::new(),
            message: None,
            editing_interval: None,
            busy: false,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            motion: ModalMotion::default(),
        }
    }

    /// 打开弹层并载入待回顾项目。
    pub fn open(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        self.pool = Some(pool);
        self.motion.open();
        self.open = true;
        self.editing_interval = None;
        self.message = None;
        self.refresh(cx);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 关闭弹层：进入 100ms 退场窗，到期后在 [`ModalClose::finish_modal_close`] 收口。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }

    /// 重新拉取待回顾清单。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.loading = true;
        cx.notify();
        let now = crate::date_utils::now_ms();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    project_review_api::list_projects_due_for_review(&pool, now)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.loading = false;
                match loaded {
                    Ok(rows) => this.rows = rows,
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 标记已回顾（写 last_at = now，到期日顺延一个周期）。
    fn mark_reviewed(&mut self, project_id: i64, cx: &mut Context<Self>) {
        if self.motion.is_leaving() || self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.busy = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    project_review_api::mark_project_reviewed(&pool, project_id)
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        // 已回顾的项目退出本次清单（下次到期才回来）。
                        this.rows.retain(|row| row.project.id != project_id);
                        cx.emit(ReviewEvent::Changed);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 暂缓到 7 天后。
    fn snooze(&mut self, project_id: i64, cx: &mut Context<Self>) {
        if self.motion.is_leaving() || self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.busy = true;
        let now = crate::date_utils::now_ms();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    project_review_api::snooze_project_review(&pool, project_id, 7, now)
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.rows.retain(|row| row.project.id != project_id);
                        cx.emit(ReviewEvent::Changed);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 改回顾周期（0 = 关闭）。
    fn set_interval(&mut self, project_id: i64, days: i64, cx: &mut Context<Self>) {
        if self.motion.is_leaving() || self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.busy = true;
        self.editing_interval = None;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    project_review_api::set_project_review_interval(
                        &pool,
                        project_id,
                        if days <= 0 { None } else { Some(days) },
                    )
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.rows.retain(|row| row.project.id != project_id);
                        cx.emit(ReviewEvent::Changed);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl ModalClose for ReviewCenter {
    fn modal_motion(&mut self) -> &mut ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P-P2-25：退场窗结束后释放待回顾清单。
            self.rows.clear();
            self.editing_interval = None;
            self.pool = None;
            cx.emit(ReviewEvent::Closed);
            cx.notify();
        }
    }
}

impl EventEmitter<ReviewEvent> for ReviewCenter {}

impl Focusable for ReviewCenter {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ReviewCenter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        // 打开即聚焦弹层并圈定 Tab，避免 Esc/键盘事件落到背后的列表。
        if !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        let p = Palette::current(cx);

        let mut list = div()
            .id("review-list")
            .flex()
            .flex_col()
            .max_h(px(360.))
            .track_scroll(&self.scroll)
            .overflow_y_scroll();
        if self.rows.is_empty() {
            let empty = div()
                .py(px(SPACE_XXL))
                .flex()
                .justify_center()
                .text_size(crate::theme::font(FONT_SM))
                .text_color(p.muted);
            list = list.child(if self.loading {
                empty.child(crate::ui::spinner::spinner_text(&p, "正在检查待回顾项目…"))
            } else {
                empty.child("没有到期的回顾项目")
            });
        } else {
            for row in &self.rows {
                list = list.child(self.render_row(&p, row, cx));
            }
        }

        div()
            .id("review-overlay")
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
                "review-card",
                div()
                    .id("review-card")
                    .track_focus(&self.focus)
                    .focus_trap("review-dialog", &self.focus)
                    .role(Role::Dialog)
                    .aria_label("项目回顾")
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                        if event.keystroke.key == "escape" {
                            this.close(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .w(px(SHEET_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(crate::theme::radius_card()))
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
                                    .text_size(crate::theme::font(FONT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child("项目回顾"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(
                                        "按项目周期检查进展：回顾过、暂缓一周，或调整回顾节奏。",
                                    ),
                            ),
                    )
                    .child(crate::ui::scrollbar::scrolled(
                        &self.scroll,
                        crate::ui::smooth_scroll::glide_key("review-list"),
                        p.dark,
                        cx.entity().entity_id(),
                        "review-scrollbar",
                        list,
                    ))
                    .child({
                        let mut footer = div().flex().items_center();
                        footer = footer.child(div().flex_1());
                        if let Some(message) = &self.message {
                            footer = footer.child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.danger)
                                    .child(message.clone()),
                            );
                        }
                        footer.child(
                            widgets::button(&p, "review-close", "关闭", ButtonKind::Secondary)
                                .on_click(
                                    cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx)),
                                ),
                        )
                    }),
            ))
            .into_any_element()
    }
}

impl ReviewCenter {
    /// 单个待回顾项目行。
    fn render_row(
        &self,
        p: &Palette,
        row: &ProjectReviewStatus,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let project_id = row.project.id;
        let title = row.project.title.clone();
        let color = project_color(&row.project.hex_color);
        let overdue = if row.overdue_days <= 0 {
            "今天到期".to_string()
        } else {
            format!("逾期 {} 天", row.overdue_days)
        };
        let detail = format!("{overdue} · {open} 件待处理", open = row.open_task_count);

        let line = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .min_h(px(REVIEW_ROW_HEIGHT))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .hover(|style| style.bg(p.hover))
            .child(div().size(px(8.)).rounded(px(4.)).bg(color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.ink)
                            .child(SharedString::from(title.clone())),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(if row.overdue_days > 0 {
                                p.danger
                            } else {
                                p.muted
                            })
                            .child(SharedString::from(detail)),
                    ),
            )
            .child(
                widgets::button(
                    p,
                    ("review-start", project_id as usize),
                    "开始回顾",
                    ButtonKind::Primary,
                )
                .on_click(cx.listener({
                    let title = title.clone();
                    move |_this, _: &ClickEvent, _window, cx| {
                        cx.emit(ReviewEvent::StartReview {
                            id: project_id,
                            title: title.clone(),
                        });
                    }
                })),
            )
            .child(
                widgets::button(
                    p,
                    ("review-done", project_id as usize),
                    "已回顾",
                    ButtonKind::Primary,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.mark_reviewed(project_id, cx)
                })),
            )
            .child(
                widgets::button(
                    p,
                    ("review-snooze", project_id as usize),
                    "暂缓 7 天",
                    ButtonKind::Secondary,
                )
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.snooze(project_id, cx)
                    }),
                ),
            )
            .child(
                widgets::button(
                    p,
                    ("review-interval", project_id as usize),
                    "周期",
                    ButtonKind::Ghost,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.editing_interval = if this.editing_interval == Some(project_id) {
                        None
                    } else {
                        Some(project_id)
                    };
                    cx.notify();
                })),
            );

        let mut row = div().flex().flex_col().gap(px(SPACE_XS)).child(line);
        if self.editing_interval == Some(project_id) {
            let mut choices = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(SPACE_SM))
                .pl(px(SPACE_XL))
                .pr(px(SPACE_SM));
            for (days, label) in INTERVALS {
                choices = choices.child(
                    widgets::button(
                        p,
                        ("review-int", days as usize),
                        label,
                        ButtonKind::Secondary,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.set_interval(project_id, days, cx)
                        },
                    )),
                );
            }
            row = row.child(choices);
        }

        row.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_choices_cover_common_cadences() {
        let days: Vec<i64> = INTERVALS.iter().map(|(days, _)| *days).collect();
        assert_eq!(days, vec![0, 1, 7, 14, 30, 90]);
    }
}
