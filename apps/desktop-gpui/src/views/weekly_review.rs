//! 任务级「周回顾」向导（G17）。
//!
//! 三步引导（逾期处置 → 无日期排期 → 停滞唤醒），与 Tauri
//! `weekly-review-dialog.tsx` 同口径：
//! 1. 逾期：逐条顺延今天/明天，或整批顺延；
//! 2. 无日期：逐条排今天/明天/下周一，或跳过；
//! 3. 停滞（>7 天未更新）：「动一动」touch `updated_at` 或跳过。
//!
//! 只渲染与收集交互；写路径走 core `business_api::update_todo_task`，
//! 成功后 emit [`WeeklyReviewEvent::Changed`] 让宿主 reload。

use chrono::{Datelike, Local, Weekday};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::base::VirtualListScrollHandle;
use gpui_kit::base::v_virtual_list;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClickEvent, Context, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, Role,
    SharedString, Window, div, px, size,
};
use orbit_core::models::business::{TodoTaskListItem, TodoTaskUpdateInput};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::date_utils;
use crate::logic;
use crate::theme::Palette;
use crate::ui::modal::{self, ModalClose, ModalMotion};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind, icons};

const CARD_WIDTH: f32 = 580.;
const ROW_HEIGHT: f32 = 40.;
const DAY_MS: i64 = 86_400_000;

/// 只改截止日期的最小更新载荷（`TodoTaskUpdateInput` 未实现 Default）。
fn due_update(due: Option<i64>) -> TodoTaskUpdateInput {
    TodoTaskUpdateInput {
        title: None,
        description: None,
        project_id: None,
        priority: None,
        status: None,
        done: None,
        done_at: None,
        due_date: due.map(Some),
        start_date: None,
        repeat_after: None,
        repeat_mode: None,
        repeat_weekdays: None,
        repeat_end_type: None,
        repeat_end_param: None,
        repeat_from_done: None,
        repeat_month_mode: None,
        repeat_nth_week: None,
        percent_done: None,
        position: None,
        is_favorite: None,
        my_day_date: None,
        duration_minutes: None,
    }
}

/// 排期快捷档。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DuePreset {
    Today,
    Tomorrow,
    NextWeek,
}

impl DuePreset {
    fn label(self) -> &'static str {
        match self {
            DuePreset::Today => "今天",
            DuePreset::Tomorrow => "明天",
            DuePreset::NextWeek => "下周一",
        }
    }
}

/// 向导三步。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Overdue,
    Undated,
    Stalled,
}

impl Step {
    fn index(self) -> usize {
        match self {
            Step::Overdue => 0,
            Step::Undated => 1,
            Step::Stalled => 2,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Step::Overdue => "逾期任务",
            Step::Undated => "无日期任务",
            Step::Stalled => "停滞任务",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Step::Overdue => "这些任务已过截止还没完成——顺延到今天/明天，或逐条决定去留",
            Step::Undated => "没有截止日的任务容易被遗忘——给它们排个日期，或先留着",
            Step::Stalled => "超过 7 天没动过的任务——碰一下表示「还在关注」，或跳过",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Step::Overdue => "icons/triangle-alert.svg",
            Step::Undated => icons::LIST,
            Step::Stalled => icons::CLOCK,
        }
    }

    fn next(self) -> Option<Step> {
        match self {
            Step::Overdue => Some(Step::Undated),
            Step::Undated => Some(Step::Stalled),
            Step::Stalled => None,
        }
    }
}

/// 向导对壳层的事件。
#[derive(Debug, Clone)]
pub enum WeeklyReviewEvent {
    /// 有任务被处置（宿主应 reload）。
    Changed,
    /// 用户关闭向导。
    Closed,
}

/// 三组桶的共享只读视图：`Rc` 让 render 只克隆指针；处置时就地 `make_mut`
/// + `retain` 摘除已处理任务，不再每次动作整桶 clone+filter（N6）。
struct ReviewBuckets {
    overdue: std::rc::Rc<Vec<TodoTaskListItem>>,
    undated: std::rc::Rc<Vec<TodoTaskListItem>>,
    stalled: std::rc::Rc<Vec<TodoTaskListItem>>,
}

impl ReviewBuckets {
    fn new(raw: logic::WeeklyReviewBuckets) -> Self {
        Self {
            overdue: std::rc::Rc::new(raw.overdue),
            undated: std::rc::Rc::new(raw.undated),
            stalled: std::rc::Rc::new(raw.stalled),
        }
    }

    fn list(&self, step: Step) -> std::rc::Rc<Vec<TodoTaskListItem>> {
        match step {
            Step::Overdue => self.overdue.clone(),
            Step::Undated => self.undated.clone(),
            Step::Stalled => self.stalled.clone(),
        }
    }

    fn total_len(&self) -> usize {
        self.overdue.len() + self.undated.len() + self.stalled.len()
    }

    fn remove(&mut self, ids: &[i64]) {
        for bucket in [&mut self.overdue, &mut self.undated, &mut self.stalled] {
            logic::remove_review_task_ids(std::rc::Rc::make_mut(bucket), ids);
        }
    }
}

pub struct WeeklyReviewDialog {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    /// 标题前缀：全局「周回顾」/ 项目「项目回顾 · X」。
    title: SharedString,
    /// 项目回顾的来源项目（完成向导时写 last_at；全局回顾为 None）。
    project_id: Option<i64>,
    step: Step,
    /// 打开时一次归集的三步桶（P11：不再持有整份快照副本；只存三组子集）。
    buckets: Option<ReviewBuckets>,
    /// 剩余条数：只在打开/处置时重算，render 不再每帧扫三桶（N6）。
    remaining_cache: usize,
    busy: bool,
    message: Option<SharedString>,
    /// 卡面焦点陷阱（Tab 循环不逃出弹层）。
    focus: FocusHandle,
    /// 列表滚动句柄（虚拟列表自绘滚动条 + 滑行）。
    scroll: VirtualListScrollHandle,
    /// R76：进出场姿态时钟（与根级对话框同源，退场窗结束后才释放桶）。
    motion: ModalMotion,
}

impl WeeklyReviewDialog {
    pub fn new(service: Handle, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            service,
            pool: None,
            open: false,
            title: "周回顾".into(),
            project_id: None,
            step: Step::Overdue,
            buckets: None,
            remaining_cache: 0,
            busy: false,
            message: None,
            focus: cx.focus_handle(),
            scroll: VirtualListScrollHandle::new(),
            motion: ModalMotion::default(),
        }
    }

    pub fn set_pool(&mut self, pool: SqlitePool) {
        self.pool = Some(pool);
    }

    /// 打开向导并注入当前全量任务（未完成项在三步里归集）。
    pub fn open(
        &mut self,
        buckets: logic::WeeklyReviewBuckets,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.title = "周回顾".into();
        self.project_id = None;
        self.open_inner(buckets, window, cx);
    }

    /// 项目回顾入口：同一向导按项目任务子集运行，标题带项目名；
    /// 向导完成时写 `review_last_at`（Tauri review-center 同语义）。
    pub fn open_for_project(
        &mut self,
        project_id: i64,
        title: impl Into<SharedString>,
        buckets: logic::WeeklyReviewBuckets,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.title = title.into();
        self.project_id = Some(project_id);
        self.open_inner(buckets, window, cx);
    }

    fn open_inner(
        &mut self,
        buckets: logic::WeeklyReviewBuckets,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // P11：调用方按快照直接归集三组子集，弹层不再持有整份任务副本。
        let buckets = ReviewBuckets::new(buckets);
        self.remaining_cache = buckets.total_len();
        self.buckets = Some(buckets);
        self.step = Step::Overdue;
        self.busy = false;
        self.message = None;
        self.motion.open();
        self.open = true;
        // 打开即接管焦点：focus_trap 才激活，Esc/快捷键不会落到背后列表。
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 当前步骤可见列表：直接共享桶的 Rc，render 零拷贝（处置时已就地摘除）。
    fn current_list_shared(&self) -> std::rc::Rc<Vec<TodoTaskListItem>> {
        self.buckets
            .as_ref()
            .expect("周回顾桶在打开时建立")
            .list(self.step)
    }

    fn remaining(&self) -> usize {
        self.remaining_cache
    }

    /// 本地「今天 + 18:00」等排期目标（与 Tauri `presetDueMs` 同口径）。
    fn preset_ms(preset: DuePreset) -> i64 {
        let now = Local::now();
        let today = date_utils::start_of_day(now.timestamp_millis());
        let evening = 18 * 3_600_000;
        match preset {
            DuePreset::Today => today + evening,
            DuePreset::Tomorrow => today + DAY_MS + evening,
            DuePreset::NextWeek => {
                let days = match now.weekday() {
                    Weekday::Mon => 7,
                    other => 7 - other.num_days_from_monday() as i64,
                };
                today + days * DAY_MS + evening
            }
        }
    }

    fn mark_handled(&mut self, ids: &[i64], label: &str, cx: &mut Context<Self>) {
        if self.motion.is_leaving() {
            return;
        }
        if !ids.is_empty() {
            if let Some(buckets) = self.buckets.as_mut() {
                buckets.remove(ids);
                self.remaining_cache = buckets.total_len();
            } else {
                self.remaining_cache = 0;
            }
            self.message = Some(format!("{label} {}", ids.len()).into());
        }
        cx.emit(WeeklyReviewEvent::Changed);
        cx.notify();
    }

    /// 批量改期（逾期顺延 / 无日期排期）。
    fn set_due(&mut self, ids: Vec<i64>, preset: DuePreset, cx: &mut Context<Self>) {
        if self.motion.is_leaving() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            self.message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        if ids.is_empty() || self.busy {
            return;
        }
        let handle = self.service.clone();
        let due = Self::preset_ms(preset);
        let write_ids = ids.clone();
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for id in &write_ids {
                        orbit_core::api::business_api::update_todo_task(
                            &pool,
                            *id,
                            &due_update(Some(due)),
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    }
                    Ok::<(), String>(())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => this.mark_handled(&ids, preset.label(), cx),
                    Err(error) => {
                        this.message = Some(format!("排期失败：{error}").into());
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// 唤醒停滞任务：空 patch 仍会刷新 `updated_at`。
    fn wake(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.motion.is_leaving() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            self.message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        if self.busy {
            return;
        }
        let handle = self.service.clone();
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::business_api::update_todo_task(&pool, id, &due_update(None))
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => this.mark_handled(&[id], "已唤醒", cx),
                    Err(error) => {
                        this.message = Some(format!("唤醒失败：{error}").into());
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// 项目回顾完成：写 `review_last_at`（core 语义化入口），完成后让宿主 reload。
    fn mark_project_reviewed(&mut self, project_id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::project_review_api::mark_project_reviewed(&pool, project_id)
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => cx.emit(WeeklyReviewEvent::Changed),
                    Err(error) => {
                        this.message = Some(format!("标记已回顾失败：{error}").into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn next_step(&mut self, cx: &mut Context<Self>) {
        if self.motion.is_leaving() {
            return;
        }
        match self.step.next() {
            Some(next) => {
                self.step = next;
                self.message = None;
                cx.notify();
            }
            None => {
                // 向导完成：桶立即释放（渲染期不再读桶），故不走退场窗，直接收口。
                self.open = false;
                self.motion.settle();
                self.buckets = None;
                self.remaining_cache = 0;
                self.message = Some("周回顾完成：清单已收拢".into());
                if let Some(project_id) = self.project_id.take() {
                    self.mark_project_reviewed(project_id, cx);
                }
                cx.emit(WeeklyReviewEvent::Changed);
                cx.emit(WeeklyReviewEvent::Closed);
                cx.notify();
            }
        }
    }

    fn row(&self, p: &Palette, task: &TodoTaskListItem, cx: &mut Context<Self>) -> AnyElement {
        let id = task.id;
        let step = self.step;
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(ROW_HEIGHT))
            .px(px(SPACE_MD))
            .rounded(px(crate::theme::radius_menu()))
            .hover(|style| style.bg(p.hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.ink)
                    .child(task.title.clone()),
            );
        let small = |label: &'static str, id: (&'static str, usize)| {
            widgets::button(p, id, label, ButtonKind::Ghost).h(px(24.))
        };
        match step {
            Step::Overdue => {
                row = row.child(
                    small("今天", ("wr-today", id as usize)).on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.set_due(vec![id], DuePreset::Today, cx)
                        },
                    )),
                );
            }
            Step::Undated => {
                row = row
                    .child(
                        small("今天", ("wr-today", id as usize)).on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_due(vec![id], DuePreset::Today, cx)
                            },
                        )),
                    )
                    .child(
                        small("明天", ("wr-tomorrow", id as usize)).on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_due(vec![id], DuePreset::Tomorrow, cx)
                            },
                        )),
                    )
                    .child(
                        small("下周一", ("wr-nextweek", id as usize)).on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.set_due(vec![id], DuePreset::NextWeek, cx)
                            },
                        )),
                    );
            }
            Step::Stalled => {
                row = row.child(small("动一动", ("wr-wake", id as usize)).on_click(
                    cx.listener(move |this, _: &ClickEvent, _window, cx| this.wake(id, cx)),
                ));
            }
        }
        row.child(
            small("跳过", ("wr-skip", id as usize)).on_click(cx.listener(
                move |this, _: &ClickEvent, _window, cx| {
                    this.mark_handled(&[id], "已跳过", cx);
                },
            )),
        )
        .into_any_element()
    }
}

impl ModalClose for WeeklyReviewDialog {
    fn modal_motion(&mut self) -> &mut ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P11：退场窗结束后释放桶/可见列表，不在后台占用任务副本。
            self.buckets = None;
            self.remaining_cache = 0;
            self.pool = None;
            cx.emit(WeeklyReviewEvent::Closed);
            cx.notify();
        }
    }
}

impl EventEmitter<WeeklyReviewEvent> for WeeklyReviewDialog {}

impl Render for WeeklyReviewDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);
        let list = self.current_list_shared();
        let remaining = self.remaining();
        let step_index = self.step.index();

        let mut card = div()
            .id("weekly-review-card")
            .focus_trap("weekly-review-dialog", &self.focus)
            .w(px(CARD_WIDTH))
            .max_h(px(620.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .role(Role::Dialog)
            .aria_label(format!("{} · {}", self.title, self.step.title()))
            // 卡片内点击/按键不得冒泡到遮罩：否则点正文空白或按 Esc 会关闭回顾。
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if event.keystroke.key == "escape" {
                    this.close(cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .child(widgets::icon(self.step.icon(), ICON_MD, p.accent))
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_MD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(format!("{} · {}", self.title, self.step.title())),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(format!("第 {} / 3 步", step_index + 1)),
                    ),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(self.step.description()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_XS))
                    .children((0..3).map(|index| {
                        div()
                            .flex_1()
                            .h(px(6.))
                            .rounded(px(crate::theme::radius_pill()))
                            .bg(if index <= step_index {
                                p.accent
                            } else {
                                p.stroke
                            })
                    })),
            );

        let body = if list.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(SPACE_MD))
                .py(px(32.))
                .child(widgets::icon(icons::CIRCLE_CHECK, 28., p.ok))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(format!("{}已处理完", self.step.title())),
                )
                .into_any_element()
        } else {
            // P11：虚拟列表只建可见行（原整列表建 Element）；外层给固定高度，
            // 让库内 `size_full` 的滚动容器拿到确定视口。
            const ROW_PITCH: f32 = ROW_HEIGHT + 2.;
            let height = (list.len() as f32 * ROW_PITCH).min(320.);
            let sizes = std::rc::Rc::new(
                (0..list.len())
                    .map(|_| size(px(CARD_WIDTH - 40.), px(ROW_PITCH)))
                    .collect::<Vec<_>>(),
            );
            let list_for_rows = list.clone();
            let content_height = list.len() as f32 * ROW_PITCH;
            let review_key = crate::ui::smooth_scroll::glide_key("weekly-review");
            let rows = v_virtual_list(
                cx.entity(),
                "weekly-review-list",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| this.row(&p, &list_for_rows[index], cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.scroll);
            div()
                .h(px(height))
                .w_full()
                .relative()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.scroll,
                    &self.scroll,
                    cx.entity().entity_id(),
                    review_key,
                ))
                .child(rows)
                .child(
                    crate::ui::scrollbar::scrollbar(
                        "weekly-review-scrollbar",
                        &self.scroll,
                        p.dark,
                    )
                    .content(px(content_height))
                    .glide_key(review_key),
                )
                .into_any_element()
        };
        card = card.child(body);

        let mut footer = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .child(div().flex_1());
        if self.step == Step::Overdue && !list.is_empty() {
            let ids: Vec<i64> = list.iter().map(|task| task.id).collect();
            let today_ids = ids.clone();
            footer = footer
                .child(
                    widgets::button(
                        &p,
                        "weekly-rollover-today",
                        "全部顺延到今天",
                        ButtonKind::Secondary,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.set_due(today_ids.clone(), DuePreset::Today, cx)
                        },
                    )),
                )
                .child(
                    widgets::button(
                        &p,
                        "weekly-rollover-tomorrow",
                        "全部顺延到明天",
                        ButtonKind::Secondary,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.set_due(ids.clone(), DuePreset::Tomorrow, cx)
                        },
                    )),
                );
        }
        footer = footer.child(
            widgets::button(
                &p,
                "weekly-next",
                if self.step.next().is_some() {
                    "下一步"
                } else {
                    "完成回顾"
                },
                ButtonKind::Primary,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.next_step(cx))),
        );
        card = card.child(footer);
        if self.step == Step::Stalled && remaining > 0 {
            card = card.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!(
                        "还有 {remaining} 条未处置（可在各步跳过保留）——回顾重在节奏，不必一次清零。"
                    )),
            );
        }
        if let Some(message) = &self.message {
            card = card.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.muted)
                    .child(message.clone()),
            );
        }

        div()
            .id("weekly-review-overlay")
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
                "weekly-review-card",
                card,
            ))
            .into_any_element()
    }
}
