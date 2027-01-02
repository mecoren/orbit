//! 统计页：完成趋势与分布。
//!
//! Argus 视觉语言：页头 + 5 张 vitals 卡 + 完成热力图 + 项目分布，内容区 1200×800 可滚动。
//! 数据来自 core 只读聚合 [`orbit_core::api::stats_api::aggregate`]，SQL 投递到进程内唯一的
//! tokio runtime（`service::CoreService::handle`），UI 线程不做 block_on。
//! 热力图铺格/色阶/分布条宽等纯函数在 `crate::stats_data`，本文件只负责编排与绘制。

#![allow(dead_code)] // 视图接线由并发会话推进，公共入口先按契约保留。

use std::collections::HashMap;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate};
use gpui_kit::base::ElementExt as _;
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::api::stats_api::{
    self, ProjectDistRow, StatsAggregate, StatsIndex, StatsOverview, StatsTaskChange, StreakData,
};
use sqlx::SqlitePool;

use crate::logic;
use crate::stats_data::{HeatmapLayout, dist_bar_segments, done_percent, layout_heatmap};
use crate::theme::{self, Palette};
use crate::ui::motion;
use crate::ui::skeleton;
use crate::ui::tokens::{
    FONT_MD, FONT_SM, FONT_TINY, FONT_XS, FONT_XXL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL,
    SPACE_XS, SPACE_XXL, SPACE_XXS, SPACE_XXXL,
};
use crate::ui::widgets::{self, ButtonKind};

/// 热力图单格边长（px）。
const HEATMAP_CELL: f32 = 11.;
/// 热力图格间距（px）。
const HEATMAP_GAP: f32 = 2.;
/// 热力图格圆角（px）。
const HEATMAP_RADIUS: f32 = 2.;
/// 热力图列距 = 格边 + 格间距（月份标签按列对齐用）。
const HEATMAP_PITCH: f32 = HEATMAP_CELL + HEATMAP_GAP;
/// 热力图行数：周一至周日。
const HEATMAP_ROWS: usize = 7;
/// 项目名最大字符数（超出截断并补省略号）。
const PROJECT_TITLE_MAX_CHARS: usize = 16;
/// 项目分布双段条高度（px）。
const DIST_BAR_HEIGHT: f32 = 6.;
/// vitals 卡数字字号（px）。
const METRIC_VALUE_SIZE: f32 = 28.;

/// 待办页移入的摘要卡数据（App 从首屏快照派生，不参与 core 聚合）。
///
/// 与 `stats_api::StatsAggregate` 分开：这些指标含「今日/逾期/收藏」等
/// 列表态语义，core 只读聚合不提供，由宿主在进入统计页时注入。
#[derive(Debug, Clone, Default)]
pub struct SummaryStats {
    pub today: i64,
    pub done_today: i64,
    pub overdue: i64,
    pub total: i64,
    pub undone: i64,
    pub projects: i64,
    pub done: i64,
    pub week: i64,
    pub favorite: i64,
    /// 近 7 天每日新建/完成条数（vitals 卡底部迷你柱）。
    pub daily_created: Vec<(String, i64)>,
    pub daily_done: Vec<(String, i64)>,
}

#[derive(Clone)]
struct CachedAggregate {
    aggregate: StatsAggregate,
    index: StatsIndex,
}

/// 「统计」页视图实体。
pub struct StatsPage {
    /// Argus 基线：true = 深色（实际绘制跟随全局 theme，见 [`StatsPage::render`]）。
    palette: bool,
    /// core 进程内 tokio runtime 句柄，用于把 SQL 聚合投递到后台线程。
    handle: tokio::runtime::Handle,
    /// 首屏/切年份时的加载态。
    loading: bool,
    /// 最近一次聚合失败的可读错误。
    error: Option<SharedString>,
    /// 当前渲染用的聚合结果；None = 尚未拉到数据。
    data: Option<StatsAggregate>,
    /// 待办页摘要卡（宿主注入；未注入时退回 core 聚合的 5 张概览卡）。
    summary: Option<SummaryStats>,
    /// 用户选择的年份；None = core 按当前年返回。
    year: Option<i64>,
    /// 首次 [`StatsPage::refresh`] 缓存的连接池，供年份切换与「重试」复用。
    pool: Option<SqlitePool>,
    /// 热力图铺格缓存（P13：data 换代/切年后重算，不再每帧重建 HashMap）。
    heatmap_layout: std::cell::RefCell<Option<HeatmapLayout>>,
    /// 年概览缓存（365 天计数 + 12 个月峰值；data 换代才重算）。
    year_counts: std::cell::RefCell<Option<std::rc::Rc<YearCounts>>>,
    /// 聚合请求代次：旧响应（切年/重试/刷新交叉）不得覆盖新数据。
    fetch_seq: u64,
    /// 宿主快照代次（缓存键之一；宿主每次 refresh 前注入）。
    data_rev: u64,
    /// 缓存对应的快照代次：代次变化时整体清空，避免陈旧趋势被复用。
    cache_rev: u64,
    // bounded: 同一快照代次最多保留 8 个年份的聚合 + 增量索引（超出整体清空），
    // 整快照 reload 代次变化立即清空；本地写走 `apply_local_changes` 原地增量并续期。
    aggregate_cache: HashMap<i64, CachedAggregate>,
    /// 主内容区滚动句柄（Argus 自绘滚动条 + 滚轮滑行）。
    scroll: ScrollHandle,
}

impl StatsPage {
    /// 创建视图实体。首帧为空态，调用方拿到实体后立刻 `refresh(pool, cx)` 拉数据。
    pub fn new(handle: tokio::runtime::Handle, palette: bool, _cx: &mut Context<Self>) -> Self {
        Self {
            palette,
            handle,
            loading: false,
            error: None,
            data: None,
            summary: None,
            year: None,
            pool: None,
            heatmap_layout: std::cell::RefCell::new(None),
            year_counts: std::cell::RefCell::new(None),
            fetch_seq: 0,
            data_rev: 0,
            cache_rev: 0,
            aggregate_cache: HashMap::new(),
            scroll: ScrollHandle::new(),
        }
    }

    /// 宿主注入当前快照代次（整快照变化后缓存自动失效）。
    pub fn set_data_rev(&mut self, rev: u64) {
        self.data_rev = rev;
    }

    /// 项目元数据/整快照变化时显式失效缓存（下次进入或留在统计页时重拉）。
    pub fn invalidate_cache(&mut self, cx: &mut Context<Self>) {
        self.fetch_seq = self.fetch_seq.wrapping_add(1);
        self.aggregate_cache.clear();
        self.loading = false;
        self.data = None;
        self.error = None;
        *self.heatmap_layout.borrow_mut() = None;
        *self.year_counts.borrow_mut() = None;
        cx.notify();
    }

    /// 本地任务补丁后原地增量更新全部年份缓存并续期到 `new_rev`。
    ///
    /// 返回 true 表示缓存仍自洽（含空变更/无缓存）；返回 false 表示无法精确
    /// 增量（跨日、缺项目元数据、在途请求等），宿主在统计页可见时应重拉。
    pub fn apply_local_changes(
        &mut self,
        new_rev: u64,
        changes: &[StatsTaskChange],
        cx: &mut Context<Self>,
    ) -> bool {
        if changes.is_empty() {
            if self.cache_rev != self.data_rev {
                self.aggregate_cache.clear();
                self.data = None;
                *self.heatmap_layout.borrow_mut() = None;
                *self.year_counts.borrow_mut() = None;
            }
            self.data_rev = new_rev;
            if !self.aggregate_cache.is_empty() {
                self.cache_rev = new_rev;
            }
            return true;
        }
        if self.cache_rev != self.data_rev {
            self.aggregate_cache.clear();
            self.data = None;
        }
        self.fetch_seq = self.fetch_seq.wrapping_add(1);
        let was_loading = self.loading;
        self.loading = false;
        self.error = None;
        if self.aggregate_cache.is_empty() {
            self.data_rev = new_rev;
            self.cache_rev = new_rev;
            cx.notify();
            return false;
        }
        let mut ok = true;
        for entry in self.aggregate_cache.values_mut() {
            for change in changes {
                if !entry.index.apply_task_change(&mut entry.aggregate, change) {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
        }
        if !ok {
            self.aggregate_cache.clear();
            self.data = None;
            *self.heatmap_layout.borrow_mut() = None;
            *self.year_counts.borrow_mut() = None;
            self.cache_rev = new_rev;
            self.data_rev = new_rev;
            cx.notify();
            return false;
        }
        self.cache_rev = new_rev;
        self.data_rev = new_rev;
        if let Some(year) = self.data.as_ref().map(|data| data.heatmap.year) {
            self.data = self
                .aggregate_cache
                .get(&year)
                .map(|entry| entry.aggregate.clone());
        }
        *self.heatmap_layout.borrow_mut() = None;
        *self.year_counts.borrow_mut() = None;
        cx.notify();
        !was_loading
    }

    /// 离开统计页时释放聚合结果（下次进入由宿主 `ensure_stats` 重拉）。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.data.is_some() || self.summary.is_some() {
            self.data = None;
            self.summary = None;
            self.error = None;
            self.loading = false;
            *self.heatmap_layout.borrow_mut() = None;
            *self.year_counts.borrow_mut() = None;
            cx.notify();
        }
    }

    /// 注入待办页摘要卡数据（宿主在进入统计页/快照刷新后调用）。
    pub fn set_summary(&mut self, summary: SummaryStats, cx: &mut Context<Self>) {
        self.summary = Some(summary);
        cx.notify();
    }

    /// 同步 Argus 色板基线（true = 深色）。实际颜色取全局 theme，
    /// 调用方在切换主题后需让本实体重绘（`cx.notify()` 或全局重绘）。
    pub fn set_palette(&mut self, palette: bool) {
        self.palette = palette;
    }

    /// 切换热力图年份；已缓存连接池时立即重拉，否则等调用方的下一次 `refresh`。
    pub fn set_year(&mut self, year: Option<i64>, cx: &mut Context<Self>) {
        if self.year == year {
            return;
        }
        self.year = year;
        // 切年立即丢弃上一年的聚合与派生布局，避免请求在途/失败时
        // 新标题下继续展示旧年份数据。
        self.data = None;
        *self.heatmap_layout.borrow_mut() = None;
        *self.year_counts.borrow_mut() = None;
        match self.pool.clone() {
            Some(pool) => self.fetch(pool, cx),
            None => cx.notify(),
        }
    }

    /// 拉取一次聚合（页面打开/数据变更后的入口）。
    ///
    /// core 侧没有 `open_pool_for_read` 的读路径封装，连接池由调用方传入，
    /// 本视图会缓存它供后续年份切换与重试使用。
    pub fn refresh(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        self.pool = Some(pool.clone());
        self.fetch(pool, cx);
    }

    /// 实际发起异步聚合：`cx.spawn` 回 UI 线程，SQL 走 core runtime。
    ///
    /// 同一快照代次内按 `(rev, year)` 命中缓存（切年回退/离页重进不重扫全表）；
    /// 快照代次变化自动清空缓存。
    fn fetch(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        let year = self.year;
        let key_year = year.unwrap_or_else(|| Local::now().year() as i64);
        self.fetch_seq = self.fetch_seq.wrapping_add(1);
        let seq = self.fetch_seq;
        self.error = None;
        if self.cache_rev != self.data_rev {
            self.aggregate_cache.clear();
            self.cache_rev = self.data_rev;
        }
        if let Some(cached) = self.aggregate_cache.get(&key_year) {
            self.loading = false;
            self.data = Some(cached.aggregate.clone());
            *self.heatmap_layout.borrow_mut() = None;
            *self.year_counts.borrow_mut() = None;
            cx.notify();
            return;
        }
        self.loading = true;
        let handle = self.handle.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move { stats_api::aggregate_with_index(&pool, year).await })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            this.update(cx, move |this, cx| {
                // 代次 + 年份双守卫：旧响应不得覆盖新数据，也不得提前清 loading。
                if this.fetch_seq != seq || this.year != year {
                    return;
                }
                this.loading = false;
                match loaded {
                    Ok((data, index)) => {
                        if !this.aggregate_cache.contains_key(&key_year)
                            && this.aggregate_cache.len() >= 8
                        {
                            this.aggregate_cache.clear();
                        }
                        this.aggregate_cache.insert(
                            key_year,
                            CachedAggregate {
                                aggregate: data.clone(),
                                index,
                            },
                        );
                        this.data = Some(data);
                        this.error = None;
                        *this.heatmap_layout.borrow_mut() = None;
                        *this.year_counts.borrow_mut() = None;
                    }
                    Err(error) => this.error = Some(SharedString::from(error)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 年概览缓存：按 data 换代构建一次（日计数数组 + 月峰值），渲染只读。
    fn year_counts(&self, data: &StatsAggregate) -> std::rc::Rc<YearCounts> {
        if let Some(counts) = self.year_counts.borrow().as_ref() {
            return counts.clone();
        }
        let counts = std::rc::Rc::new(YearCounts::build(data));
        *self.year_counts.borrow_mut() = Some(counts.clone());
        counts
    }

    /// 当前热力图年份：优先用户选择，其次本次聚合回显年份，最后系统当前年。
    fn heatmap_year(&self) -> i64 {
        self.year
            .or_else(|| self.data.as_ref().map(|data| data.heatmap.year))
            .unwrap_or_else(|| Local::now().year() as i64)
    }

    /// 年份步进目标：只在 `available_years` 内移动，越界返回 None（按钮置灰）。
    fn year_step(&self, delta: i64) -> Option<i64> {
        let data = self.data.as_ref()?;
        let current = self.heatmap_year();
        let years = data.available_years.iter().copied();
        if delta < 0 {
            years.filter(|year| *year < current).max()
        } else {
            years.filter(|year| *year > current).min()
        }
    }

    /// 完成热力图卡：标题行（年份切换）+ 7 行年历网格 + 月份标签 + 色阶图例。
    fn heatmap_card(
        &self,
        p: &Palette,
        data: &StatsAggregate,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let year = self.heatmap_year();
        let prev = self.year_step(-1);
        let next = self.year_step(1);

        // A14：年份标签点开全部可用年份（原只能 ◀/▶ 步进）。
        let years = data.available_years.clone();
        let year_entity = cx.entity().downgrade();
        let mut year_pick = div()
            .id("stats-year-pick")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .min_w(px(64.))
            .text_center()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.ink)
            .child(format_year_label(year));
        if years.len() > 1 {
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            let slot = trigger_bounds.clone();
            let year_hover = p.hover;
            year_pick = widgets::keyboard_focus(
                year_pick
                    .cursor_pointer()
                    .rounded(px(crate::theme::radius_control()))
                    .hover(move |style| style.bg(year_hover))
                    .child(widgets::glyph(widgets::icons::CHEVRON_DOWN, 11.))
                    .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                    .on_click(move |_: &ClickEvent, window, cx: &mut App| {
                        let entity = year_entity.clone();
                        let years_for_menu = years.clone();
                        let items: Vec<crate::ui::menu::MenuItem> = years_for_menu
                            .iter()
                            .rev()
                            .map(|target| {
                                let entity = entity.clone();
                                let target = *target;
                                crate::ui::menu::MenuItem::new(format!("{target} 年")).on_click(
                                    move |_window, cx| {
                                        entity
                                            .update(cx, |this, cx| this.set_year(Some(target), cx))
                                            .ok();
                                    },
                                )
                            })
                            .collect();
                        crate::ui::menu::open_global(
                            crate::ui::menu::trigger_anchor_center(&trigger_bounds, window),
                            items,
                            window,
                            cx,
                        );
                    }),
                p.accent,
            )
            .role(Role::Button)
            .aria_label(format!("切换年份，当前 {} 年", year));
        }
        let header = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("完成热力图"),
            )
            .child(div().flex_1())
            .child(year_button(p, "stats-year-prev", "◀", "上一年", prev, cx))
            .child(year_pick)
            .child(year_button(p, "stats-year-next", "▶", "下一年", next, cx));

        // P13：铺格只在 data 换代/切年时重算一次（渲染不再逐帧重建 HashMap）。
        if self.heatmap_layout.borrow().is_none() {
            let mut counts: HashMap<String, i64> = HashMap::with_capacity(data.heatmap.cells.len());
            for cell in &data.heatmap.cells {
                counts.insert(cell.date.clone(), cell.count);
            }
            let layout = parse_day(&data.heatmap.start_date)
                .zip(parse_day(&data.heatmap.end_date))
                .map(|(start, end)| layout_heatmap(start, end, &counts));
            *self.heatmap_layout.borrow_mut() = layout;
        }
        let layout = self.heatmap_layout.borrow();
        let body = match layout.as_ref() {
            Some(layout) => heatmap_body(p, layout, cx),
            None => div()
                .py(px(SPACE_XXL))
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child("热力图数据不可用")
                .into_any_element(),
        };

        let card = widgets::card(p)
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .p(px(SPACE_XL))
            .w_full()
            .child(header)
            .child(body);
        reveal_card(self.fetch_seq, "heatmap", 0, card)
    }

    /// 错误态：红字 + 「重试」按钮（仅无数据时占满内容区）。
    fn render_error(&self, p: &Palette, error: SharedString, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(SPACE_LG))
            .w_full()
            .py(px(96.))
            .child(
                div()
                    .max_w(px(520.))
                    .text_center()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.danger)
                    .child(error),
            )
            .child(retry_button(p, cx))
            .into_any_element()
    }

    /// 有旧数据时的刷新失败横幅：不遮挡已渲染的统计内容。
    fn render_error_banner(
        &self,
        p: &Palette,
        error: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .w_full()
            .p(px(SPACE_LG))
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.danger.alpha(0.35))
            .bg(p.danger.alpha(0.08))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(error),
            )
            .child(retry_button(p, cx))
            .into_any_element()
    }
}

impl Render for StatsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        // Argus 基线字段与全局主题对齐：真实配色始终跟随 theme。
        self.palette = p.dark;

        let header = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_XS))
            .px(px(SPACE_XXXL))
            .pt(px(SPACE_XXL))
            .pb(px(SPACE_XL))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .text_size(crate::theme::font(p.page_title_size()))
                    .font_weight(p.page_title_weight())
                    .text_color(p.ink)
                    .child("统计"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child("完成趋势与分布"),
            );

        let content: AnyElement = match self.data.as_ref() {
            Some(data) => {
                let mut column = div().flex().flex_col().gap(px(SPACE_XXXL)).w_full();
                if let Some(error) = self.error.clone() {
                    column = column.child(self.render_error_banner(&p, error, cx));
                }
                if self.loading {
                    column = column.child(
                        crate::ui::spinner::spinner_text(&p, "刷新中…")
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted),
                    );
                }
                column
                    .child(match self.summary.as_ref() {
                        Some(summary) => summary_cards(&p, summary, data, self.fetch_seq),
                        None => metric_cards(&p, &data.overview, &data.streak, self.fetch_seq),
                    })
                    .child(self.heatmap_card(&p, data, cx))
                    .child(year_overview_card(&p, &self.year_counts(data)))
                    .child(projects_card(&p, data, self.fetch_seq))
                    .child(priority_card(&p, data, self.fetch_seq))
                    .child(weekday_card(&p, data, self.fetch_seq))
                    .into_any_element()
            }
            None => {
                if let Some(error) = self.error.clone() {
                    self.render_error(&p, error, cx)
                } else if self.loading {
                    loading_view(&p)
                } else {
                    empty_view(&p)
                }
            }
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .overflow_hidden()
            .child(header)
            .child(
                crate::ui::scrollbar::scrolled(
                    &self.scroll,
                    crate::ui::smooth_scroll::glide_key("stats"),
                    p.dark,
                    cx.entity().entity_id(),
                    "stats-scrollbar",
                    div()
                        .id("stats-scroll")
                        .flex()
                        .flex_col()
                        .w_full()
                        .h_full()
                        .track_scroll(&self.scroll)
                        .overflow_y_scroll()
                        .px(px(SPACE_XXXL))
                        .py(px(SPACE_XL))
                        .child(content),
                )
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full(),
            )
    }
}

// ============================================================================
// 纯逻辑辅助（无 I/O，单测覆盖）
// ============================================================================

/// 热力图单格尺寸（格边, 格间距），供绘制与单测共用。
fn heatmap_cell_size() -> (f32, f32) {
    (HEATMAP_CELL, HEATMAP_GAP)
}

/// 年份标题文案，如 `2026 年`。
fn format_year_label(year: i64) -> String {
    format!("{year} 年")
}

/// 解析 core 回传的 `YYYY-MM-DD` 日期；非法值返回 None（视图降级为占位文案）。
fn parse_day(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

/// 百分比（0-100）转 0-1 比例，越界夹取。
fn pct_ratio(percent: f64) -> f32 {
    (percent / 100.).clamp(0., 1.) as f32
}

/// 项目名截断：最多 16 字符，超出补省略号。
fn truncate_project_title(title: &str) -> String {
    let mut chars = title.chars();
    let head: String = chars.by_ref().take(PROJECT_TITLE_MAX_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

// ============================================================================
// 绘制辅助
// ============================================================================

/// 数值滚动文本（进度 0..1；减弱动效直接终态）。
fn animated_counter(raw: &str, id: String, epoch: u64) -> AnyElement {
    let raw = raw.to_string();
    if crate::theme::reduced_motion() {
        return div().child(raw).into_any_element();
    }
    div()
        .with_animation(
            ElementId::Name(format!("stat-count-{epoch}-{id}").into()),
            Animation::new(Duration::from_millis(motion::COUNT_MS)).with_easing(motion::ease_out()),
            move |el, delta| el.child(motion::count_text(&raw, delta, false)),
        )
        .into_any_element()
}

/// 分布条增长（宽度 0→ratio；减弱动效直接终态）。
fn grow_bar(ratio: f32, height: f32, color: Hsla, id: String, epoch: u64) -> AnyElement {
    let ratio = ratio.clamp(0., 1.);
    if crate::theme::reduced_motion() {
        return div()
            .h(px(height))
            .w(relative(ratio))
            .bg(color)
            .into_any_element();
    }
    div()
        .h(px(height))
        .bg(color)
        .with_animation(
            ElementId::Name(format!("stat-bar-{epoch}-{id}").into()),
            // R74：错峰时钟线性，缓动只加在单项局部进度上（见 motion::reveal_ease）。
            Animation::new(motion::duration(Duration::from_millis(
                motion::REVEAL_TOTAL_MS,
            ))),
            move |el, delta| {
                let local = motion::reveal_progress_or(delta, 0, false);
                el.w(relative(ratio * motion::reveal_ease(local)))
            },
        )
        .into_any_element()
}

/// 卡片/热力图揭示（淡入 + 6px 上移；减弱动效直接终态）。
fn reveal_card(epoch: u64, id: &'static str, index: usize, element: Div) -> AnyElement {
    if crate::theme::reduced_motion() {
        return element.into_any_element();
    }
    element
        .with_animation(
            ElementId::Name(format!("stat-reveal-{epoch}-{id}").into()),
            // R74：错峰时钟线性（每项局部进度自带 ease-out）。
            Animation::new(motion::duration(Duration::from_millis(
                motion::REVEAL_TOTAL_MS,
            ))),
            move |el, delta| {
                let local = motion::reveal_progress_or(delta, index, false);
                el.opacity(motion::reveal_opacity(local))
                    .top(px(motion::reveal_offset(local)))
            },
        )
        .into_any_element()
}

/// 5 张 vitals 卡：总任务 / 已完成 / 完成率 / 连续完成 / 近 30 天完成。
fn metric_cards(
    p: &Palette,
    overview: &StatsOverview,
    streak: &StreakData,
    epoch: u64,
) -> AnyElement {
    let rate = done_percent(overview.done, overview.total);
    div()
        .flex()
        .flex_row()
        .gap(px(SPACE_LG))
        .w_full()
        .child(metric_card(
            p,
            "metric-total",
            "总任务",
            overview.total.to_string(),
            format!("未完成 {}", overview.pending),
            p.accent,
            epoch,
        ))
        .child(metric_card(
            p,
            "metric-done",
            "已完成",
            overview.done.to_string(),
            format!("近 7 天 {}", overview.done_last_7d),
            p.success(),
            epoch,
        ))
        .child(metric_card(
            p,
            "metric-rate",
            "完成率",
            format!("{rate:.0}%"),
            "已完成 / 总任务".to_string(),
            p.warn,
            epoch,
        ))
        .child(metric_card(
            p,
            "metric-streak",
            "连续完成",
            format!("{} 天", streak.current),
            format!(
                "最长 {} 天 · {}",
                streak.best,
                logic::streak_today_hint(streak.done_today)
            ),
            p.fav,
            epoch,
        ))
        .child(metric_card(
            p,
            "metric-30d",
            "近 30 天完成",
            overview.done_last_30d.to_string(),
            format!("近 7 天 {}", overview.done_last_7d),
            p.accent,
            epoch,
        ))
        .into_any_element()
}

/// 单张 vitals 卡：色点 + 名称（12px muted）+ display 数字 + 次行说明（11px faint）。
fn metric_card(
    p: &Palette,
    id: &'static str,
    label: &'static str,
    value: String,
    hint: String,
    dot: Hsla,
    epoch: u64,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(SPACE_XS))
        .p(px(SPACE_XL))
        .rounded(px(crate::theme::radius_card()))
        .border_1()
        .border_color(p.stroke)
        .bg(p.card())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_SM))
                .child(
                    div()
                        .size(px(6.))
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(dot),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(label),
                ),
        )
        .child(
            div()
                .font_family(theme::fonts::display())
                .text_size(crate::theme::font(METRIC_VALUE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(animated_counter(&value, id.to_string(), epoch)),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(hint),
        )
        .into_any_element()
}

/// 待办页移入的摘要卡：今日 / 全部任务 / 完成率 / 逾期 / 收藏 + 连续完成条。
///
/// 卡面、数值字号与迷你柱和原待办页 vitals 行一致；仅位置从列表页顶部
/// 移到统计页首屏（2026-12-07 用户要求）。
fn summary_cards(
    p: &Palette,
    summary: &SummaryStats,
    data: &StatsAggregate,
    epoch: u64,
) -> AnyElement {
    let p = *p;
    let rate = done_percent(summary.done, summary.total);
    let chart = p.chart_colors();
    let row = div()
        .flex()
        .flex_row()
        .gap(px(SPACE_LG))
        .h(px(theme::VITALS_HEIGHT * theme::font_scale()))
        .w_full()
        .child(vital_card(
            &p,
            "vital-today",
            "今日",
            chart[0],
            &summary.today.to_string(),
            "项",
            &format!("已完成 {} · 逾期 {}", summary.done_today, summary.overdue),
            &summary.daily_done,
            false,
            epoch,
        ))
        .child(vital_card(
            &p,
            "vital-all",
            "全部任务",
            chart[3],
            &summary.total.to_string(),
            "项",
            &format!("未完成 {} · 项目 {}", summary.undone, summary.projects),
            &summary.daily_created,
            false,
            epoch,
        ))
        .child(vital_card(
            &p,
            "vital-rate",
            "完成率",
            chart[1],
            &format!("{}", rate.round() as i64),
            "%",
            &format!("已完成 {} · 本周 {}", summary.done, summary.week),
            &summary.daily_done,
            false,
            epoch,
        ))
        .child(vital_card(
            &p,
            "vital-overdue",
            "逾期",
            p.danger,
            &summary.overdue.to_string(),
            "项",
            "需要尽快处理",
            &summary.daily_done,
            true,
            epoch,
        ))
        .child(vital_card(
            &p,
            "vital-favorite",
            "收藏",
            chart[4],
            &summary.favorite.to_string(),
            "项",
            "标记为星标的关注任务",
            &summary.daily_done,
            false,
            epoch,
        ));

    let secondary = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XXL))
        .px(px(SPACE_XL))
        .py(px(SPACE_MD))
        .rounded(px(crate::theme::radius_card()))
        .border_1()
        .border_color(p.stroke)
        .bg(p.card())
        .child(stat_pair(
            &p,
            "streak-current",
            "连续完成",
            format!("{} 天", data.streak.current),
            format!(
                "最长 {} 天 · {}",
                data.streak.best,
                logic::streak_today_hint(data.streak.done_today)
            ),
            epoch,
        ))
        .child(div().w(px(1.)).h(px(24.)).bg(p.stroke))
        .child(stat_pair(
            &p,
            "streak-30d",
            "近 30 天完成",
            data.overview.done_last_30d.to_string(),
            format!("近 7 天 {}", data.overview.done_last_7d),
            epoch,
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(SPACE_LG))
        .w_full()
        .child(row)
        .child(secondary)
        .into_any_element()
}

/// 摘要条里的「标签 + 数值 + 补充」一组。
fn stat_pair(
    p: &Palette,
    id: &'static str,
    label: &'static str,
    value: String,
    hint: String,
    epoch: u64,
) -> AnyElement {
    div()
        .flex()
        .items_baseline()
        .gap(px(SPACE_SM))
        .child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(label),
        )
        .child(
            div()
                .font_family(theme::fonts::display())
                .text_size(crate::theme::font(FONT_XXL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(animated_counter(&value, id.to_string(), epoch)),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(hint),
        )
        .into_any_element()
}

/// 单张摘要卡（原待办页 `vital_card` 的统计页版本）：色点 + 数值 + 副文 + 迷你柱。
#[allow(clippy::too_many_arguments)] // 固定视觉件：点名/数值/单位/副文/曲线/危险色。
fn vital_card(
    p: &Palette,
    id: &'static str,
    label: &'static str,
    color: Hsla,
    value: &str,
    unit: &'static str,
    sub: &str,
    series: &[(String, i64)],
    danger: bool,
    epoch: u64,
) -> AnyElement {
    let p = *p;
    let max = series
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut bars = div()
        .flex()
        .items_end()
        .gap(px(3.))
        .h(px(22.))
        .w_full()
        .flex_shrink_0();
    for (_, count) in series {
        let ratio = *count as f32 / max as f32;
        bars = bars.child(
            div()
                .flex_1()
                .h(px(2. + ratio * 20.))
                .rounded(px(1.))
                .bg(color.opacity(0.25 + ratio * 0.75)),
        );
    }
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(12.))
        .rounded(px(crate::theme::radius_card()))
        .border_1()
        .border_color(p.stroke)
        .bg(p.card())
        .hover(move |style| style.border_color(p.stroke_strong))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .size(px(6.))
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(color),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.muted)
                        .child(label),
                ),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(4.))
                .mt(px(2.))
                .flex_shrink_0()
                .child(
                    div()
                        .font_family(theme::fonts::display())
                        .text_size(crate::theme::font(p.stat_size()))
                        .line_height(crate::theme::font(p.stat_size() * 1.2))
                        .font_weight(p.stat_weight())
                        .text_color(if danger && value != "0" {
                            p.danger
                        } else {
                            p.ink
                        })
                        .child(animated_counter(value, id.to_string(), epoch)),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(unit),
                ),
        )
        .child(
            div()
                .truncate()
                .line_height(crate::theme::font(14.))
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(sub.to_string()),
        )
        .child(div().flex_1().min_h(px(2.)))
        .child(bars)
        .into_any_element()
}

/// 热力图主体：7 行年历网格 + 月份标签行 + 「少 → 多」图例。
///
/// A14：每格挂 500ms 悬停提示（日期 + 完成数），图例不挂。
fn heatmap_body(p: &Palette, layout: &HeatmapLayout, cx: &mut Context<StatsPage>) -> AnyElement {
    let columns = layout.total_columns.max(1);
    let mut meta: HashMap<(usize, usize), (&str, i64)> = HashMap::new();
    for cell in &layout.cells {
        meta.insert((cell.col, cell.row), (cell.day.as_str(), cell.value));
    }
    let mut levels = vec![0u8; columns * HEATMAP_ROWS];
    for cell in &layout.cells {
        if cell.col == 0 || cell.row == 0 || cell.col > columns || cell.row > HEATMAP_ROWS {
            continue;
        }
        levels[(cell.col - 1) * HEATMAP_ROWS + (cell.row - 1)] = cell.level;
    }

    let mut grid = div().flex().flex_row().gap(px(HEATMAP_GAP));
    for column in 0..columns {
        let mut cells = div().flex().flex_col().gap(px(HEATMAP_GAP));
        for row in 0..HEATMAP_ROWS {
            let level = levels[column * HEATMAP_ROWS + row];
            let cell = heatmap_cell(p, level);
            let element: AnyElement =
                if let Some((day, value)) = meta.get(&(column + 1, row + 1)).copied() {
                    crate::ui::tooltip::trigger(
                        ("heat-cell", column * HEATMAP_ROWS + row),
                        format!("{day} · 完成 {value} 项"),
                        cell,
                        cx,
                    )
                    .into_any_element()
                } else {
                    cell.into_any_element()
                };
            cells = cells.child(element);
        }
        grid = grid.child(cells);
    }

    let mut legend = div().flex().items_center().gap(px(SPACE_XS)).child(
        div()
            .text_size(crate::theme::font(FONT_TINY))
            .text_color(p.faint)
            .child("少"),
    );
    for level in 0..=4u8 {
        legend = legend.child(heatmap_cell(p, level));
    }
    let legend = legend.child(
        div()
            .text_size(crate::theme::font(FONT_TINY))
            .text_color(p.faint)
            .child("多"),
    );

    // 行标：周一/周三/周五，7 槽与网格行精确对位（其余槽留空）。
    let mut weekday_labels = div().flex().flex_col().gap(px(HEATMAP_GAP)).w(px(30.));
    for label in ["周一", "", "周三", "", "周五", "", ""] {
        weekday_labels = weekday_labels.child(
            div()
                .flex()
                .h(px(HEATMAP_CELL))
                .items_center()
                .justify_end()
                .pr(px(SPACE_XXS))
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(label),
        );
    }

    div()
        .flex()
        .flex_row()
        .gap(px(SPACE_SM))
        .w_full()
        .child(weekday_labels)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_SM))
                .flex_1()
                .min_w_0()
                .child(grid)
                .child(month_labels_row(p, layout))
                .child(legend),
        )
        .into_any_element()
}

/// 单个热力图格：level 0 为描边半透明底（空），1..4 为 accent 逐级加深。
fn heatmap_cell(p: &Palette, level: u8) -> Div {
    let fill = match level {
        0 => p.stroke,
        1 => p.accent.alpha(0.22),
        2 => p.accent.alpha(0.45),
        3 => p.accent.alpha(0.68),
        _ => p.accent.alpha(0.90),
    };
    div()
        .size(px(HEATMAP_CELL))
        .rounded(px(HEATMAP_RADIUS))
        .bg(fill)
}

/// 月份标签行：按列号留白，标签起点对齐到对应列（列距 = 格边 + 格间距）。
fn month_labels_row(p: &Palette, layout: &HeatmapLayout) -> Div {
    let columns = layout.total_columns.max(1);
    let mut row = div().flex().flex_row();
    let mut cursor = 1usize;
    for (index, label) in layout.month_labels.iter().enumerate() {
        if label.col < cursor || label.col > columns {
            continue;
        }
        if label.col > cursor {
            let spacer_columns = (label.col - cursor) as f32;
            row = row.child(div().w(px(HEATMAP_PITCH * spacer_columns)).flex_shrink_0());
        }
        let next_col = layout
            .month_labels
            .iter()
            .skip(index + 1)
            .map(|next| next.col)
            .find(|col| *col > label.col)
            .unwrap_or(columns + 1);
        let slot_columns = next_col.saturating_sub(label.col).max(1) as f32;
        row = row.child(
            div()
                .w(px(HEATMAP_PITCH * slot_columns))
                .flex_shrink_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(label.text.clone()),
        );
        cursor = label.col + slot_columns as usize;
    }
    row
}

/// 项目分布卡：标题行 + 每项目一行（名称、完成/总数、双段条）。
fn projects_card(p: &Palette, data: &StatsAggregate, epoch: u64) -> AnyElement {
    let rows = &data.by_project;
    let max_total = rows
        .iter()
        .map(|row| row.done_count + row.pending_count)
        .max()
        .unwrap_or(0);

    let header = div()
        .flex()
        .items_center()
        .gap(px(SPACE_MD))
        .child(
            div()
                .text_size(crate::theme::font(FONT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child("项目分布"),
        )
        .child(div().flex_1())
        .child(widgets::count_pill(p, format!("{} 个项目", rows.len())));

    let body = if rows.is_empty() || max_total <= 0 {
        div()
            .py(px(SPACE_XXL))
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .child("暂无项目分布")
            .into_any_element()
    } else {
        let mut list = div().flex().flex_col().gap(px(SPACE_LG)).w_full();
        for row in rows {
            if row.done_count + row.pending_count <= 0 {
                continue;
            }
            list = list.child(project_row(
                p,
                row,
                max_total,
                format!("proj-{}", row.project_uuid.as_deref().unwrap_or("none")),
                epoch,
            ));
        }
        list.into_any_element()
    };

    let card = widgets::card(p)
        .flex()
        .flex_col()
        .gap(px(SPACE_LG))
        .p(px(SPACE_XL))
        .w_full()
        .child(header)
        .child(body);
    reveal_card(epoch, "projects", 1, card)
}

/// 优先级分布卡：六档的完成/未完成双段条（Tauri `stats-page.tsx` 同字段）。
fn priority_card(p: &Palette, data: &StatsAggregate, epoch: u64) -> AnyElement {
    let mut counts = [(0i64, 0i64); 6];
    for row in &data.by_priority {
        if let Some(slot) = counts.get_mut(row.priority as usize) {
            *slot = (row.done_count, row.pending_count);
        }
    }
    let max_total = counts
        .iter()
        .map(|(done, pending)| done + pending)
        .max()
        .unwrap_or(0)
        .max(1);
    let total: i64 = counts.iter().map(|(done, pending)| done + pending).sum();

    let mut list = div().flex().flex_col().gap(px(SPACE_MD)).w_full();
    for (priority, (done, pending)) in counts.into_iter().enumerate() {
        let sum = done + pending;
        if sum == 0 {
            continue;
        }
        let color = theme::priority_color(priority as i32);
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .w(px(96.))
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.ink)
                        .child(crate::state::PRIORITY_LABELS[priority]),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .h(px(DIST_BAR_HEIGHT))
                        .rounded(px(crate::theme::radius_pill()))
                        .overflow_hidden()
                        .bg(p.stroke.alpha(0.25))
                        .child(grow_bar(
                            done as f32 / max_total as f32,
                            DIST_BAR_HEIGHT,
                            color,
                            format!("priority-{priority}-done"),
                            epoch,
                        ))
                        .child(grow_bar(
                            pending as f32 / max_total as f32,
                            DIST_BAR_HEIGHT,
                            color.opacity(0.28),
                            format!("priority-{priority}-pending"),
                            epoch,
                        )),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(format!("{done}/{sum}")),
                ),
        );
    }
    let body = if total == 0 {
        div()
            .py(px(SPACE_XXL))
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .child("暂无优先级分布")
            .into_any_element()
    } else {
        list.into_any_element()
    };
    let card = widgets::card(p)
        .flex()
        .flex_col()
        .gap(px(SPACE_LG))
        .p(px(SPACE_XL))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child("优先级分布"),
                )
                .child(div().flex_1())
                .child(widgets::count_pill(p, format!("{total} 个任务"))),
        )
        .child(body);
    reveal_card(epoch, "priority", 2, card)
}

/// 星期分布卡：周一至周日的完成数柱状（Tauri `stats-page.tsx` 同字段）。
fn weekday_card(p: &Palette, data: &StatsAggregate, epoch: u64) -> AnyElement {
    let mut counts = [0i64; 7];
    for row in &data.by_weekday {
        if let Some(slot) = counts.get_mut(row.weekday as usize) {
            *slot = row.done_count;
        }
    }
    let max = counts.iter().copied().max().unwrap_or(0).max(1);
    let total: i64 = counts.iter().sum();
    let labels = ["一", "二", "三", "四", "五", "六", "日"];
    let mut bars = div()
        .flex()
        .items_end()
        .gap(px(SPACE_SM))
        .h(px(96.))
        .w_full();
    for (index, count) in counts.into_iter().enumerate() {
        let height = 8. + 72. * (count as f32 / max as f32);
        bars = bars.child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(SPACE_XS))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(if count > 0 {
                            count.to_string()
                        } else {
                            String::new()
                        }),
                )
                .child(
                    div()
                        .w(px(18.))
                        .h(px(height))
                        .rounded(px(crate::theme::radius_control()))
                        .bg(if count > 0 {
                            p.accent
                        } else {
                            p.stroke.alpha(0.35)
                        }),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child(labels[index]),
                ),
        );
    }
    let card = widgets::card(p)
        .flex()
        .flex_col()
        .gap(px(SPACE_LG))
        .p(px(SPACE_XL))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child("星期分布"),
                )
                .child(div().flex_1())
                .child(widgets::count_pill(p, format!("已完成 {total}"))),
        )
        .child(bars);
    reveal_card(epoch, "weekday", 3, card)
}

/// 一行项目分布：名称（16 字符截断）+ 完成/总数 + 双段条。
fn project_row(
    p: &Palette,
    row: &ProjectDistRow,
    max_total: i64,
    id: String,
    epoch: u64,
) -> AnyElement {
    let total = row.done_count + row.pending_count;
    let (done_pct, pending_pct) = dist_bar_segments(row.done_count, row.pending_count, max_total);
    let name = row
        .project_title
        .as_deref()
        .map(truncate_project_title)
        .unwrap_or_else(|| "未分组".to_string());

    let bar = div()
        .flex()
        .flex_row()
        .h(px(DIST_BAR_HEIGHT))
        .w_full()
        .rounded(px(crate::theme::radius_pill()))
        .overflow_hidden()
        .child(grow_bar(
            pct_ratio(done_pct),
            DIST_BAR_HEIGHT,
            p.accent,
            format!("{id}-done"),
            epoch,
        ))
        .child(grow_bar(
            pct_ratio(pending_pct),
            DIST_BAR_HEIGHT,
            p.stroke.alpha(0.3),
            format!("{id}-pending"),
            epoch,
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(SPACE_XS))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.ink)
                        .child(name),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child(format!("{}/{total}", row.done_count)),
                ),
        )
        .child(bar)
        .into_any_element()
}

/// 年份步进钮（◀/▶）：无可切换年份时置灰且点击无效果。
fn year_button(
    p: &Palette,
    id: &'static str,
    glyph: &'static str,
    aria: &'static str,
    target: Option<i64>,
    cx: &mut Context<StatsPage>,
) -> AnyElement {
    let enabled = target.is_some();
    let ink = p.ink;
    let hover = p.hover;
    let mut element = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(crate::theme::radius_control()))
        .text_size(crate::theme::font(FONT_TINY))
        .text_color(if enabled { p.muted } else { p.faint })
        .child(glyph);
    if enabled {
        element = element
            .cursor_pointer()
            .hover(move |style| style.bg(hover).text_color(ink));
    }
    let element = if enabled {
        widgets::keyboard_focus(element, p.accent)
    } else {
        element
    };
    element
        .role(Role::Button)
        .aria_label(aria)
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            if let Some(target) = target {
                this.set_year(Some(target), cx);
            }
        }))
        .into_any_element()
}

/// 「重试」按钮：复用缓存的连接池重拉当前年份。
fn retry_button(p: &Palette, cx: &mut Context<StatsPage>) -> AnyElement {
    widgets::button(p, "stats-retry", "重试", ButtonKind::Secondary)
        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
            if let Some(pool) = this.pool.clone() {
                this.refresh(pool, cx);
            }
        }))
        .into_any_element()
}

/// 居中空态：还没有任何统计数据。
fn empty_view(p: &Palette) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .py(px(96.))
        .child(widgets::empty_state(
            p,
            widgets::icons::CALENDAR_DAYS,
            "暂无统计数据",
            "创建并完成一些任务后，这里会展示你的完成情况",
        ))
        .into_any_element()
}

/// 加载中占位：骨架卡（呼吸脉动 + 读屏「加载中」；减弱动效静态占位）。
fn loading_view(p: &Palette) -> AnyElement {
    let p = *p;
    let mut cards = div().flex().flex_row().gap(px(SPACE_LG)).w_full();
    for _ in 0..5 {
        cards = cards.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(SPACE_LG))
                .p(px(SPACE_XL))
                .rounded(px(crate::theme::radius_card()))
                .border_1()
                .border_color(p.stroke)
                .bg(p.card())
                .child(skeleton::line(&p, SPACE_XXXL * 2., SPACE_MD))
                .child(skeleton::block(&p, SPACE_XXXL * 3., SPACE_XXL * 1.6))
                .child(skeleton::line(&p, SPACE_XXXL * 3., SPACE_MD)),
        );
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(SPACE_XXXL))
        .w_full()
        .child(cards)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_LG))
                .p(px(SPACE_XL))
                .rounded(px(crate::theme::radius_card()))
                .border_1()
                .border_color(p.stroke)
                .bg(p.card())
                .child(skeleton::line(&p, SPACE_XXXL * 2., SPACE_MD))
                .child(skeleton::block(&p, SPACE_XXXL * 14., SPACE_XXXL * 5.)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_LG))
                .p(px(SPACE_XL))
                .rounded(px(crate::theme::radius_card()))
                .border_1()
                .border_color(p.stroke)
                .bg(p.card())
                .child(skeleton::line(&p, SPACE_XXXL * 2., SPACE_MD))
                .child(skeleton::line(&p, SPACE_XXXL * 10., SPACE_XL))
                .child(skeleton::line(&p, SPACE_XXXL * 8., SPACE_XL)),
        );
    skeleton::pulse("stats-loading", body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_label_uses_chinese_suffix() {
        assert_eq!(format_year_label(2026), "2026 年");
        assert_eq!(format_year_label(1900), "1900 年");
    }

    #[test]
    fn heatmap_cell_metrics_match_argus_grid() {
        assert_eq!(heatmap_cell_size(), (11.0, 2.0));
    }

    #[test]
    fn project_title_truncates_at_sixteen_chars() {
        assert_eq!(truncate_project_title("短项目"), "短项目");
        assert_eq!(
            truncate_project_title("abcdefghijklmnop"),
            "abcdefghijklmnop"
        );
        let long = "一二三四五六七八九十一二三四五六七";
        let expected = format!("{}…", long.chars().take(16).collect::<String>());
        assert_eq!(truncate_project_title(long), expected);
    }

    #[test]
    fn parse_day_reads_iso_dates_only() {
        assert_eq!(
            parse_day("2026-09-10"),
            NaiveDate::from_ymd_opt(2026, 9, 10)
        );
        assert_eq!(parse_day("2026/09/10"), None);
    }

    #[test]
    fn percent_ratio_stays_within_unit_range() {
        assert_eq!(pct_ratio(50.), 0.5);
        assert_eq!(pct_ratio(-10.), 0.);
        assert_eq!(pct_ratio(250.), 1.);
    }
}

// ============================================================================
// 年概览：12 个迷你月历（复用热力图逐日计数）
// ============================================================================

/// 迷你月历单元格边长。
const YEAR_CELL: f32 = 9.;
/// 迷你月历单元格间距。
const YEAR_GAP: f32 = 1.5;

/// 年概览卡：一年 12 个月的完成密度总览。
///
/// 数据完全来自 `heatmap.cells`（按年逐日计数），不额外查库；每格按当月
/// 最大完成数归一成 4 档色阶（与主热力图同一套 `heat_level` 口径）。
/// 年概览缓存：按 ordinal0 索引的日完成数 + 12 个月峰值。
struct YearCounts {
    year: i64,
    days: Vec<i64>,
    month_max: [i64; 12],
}

impl YearCounts {
    fn build(data: &StatsAggregate) -> Self {
        let year = data.heatmap.year;
        let mut days = vec![0i64; 366];
        for cell in &data.heatmap.cells {
            if let Ok(date) = chrono::NaiveDate::parse_from_str(&cell.date, "%Y-%m-%d") {
                let index = date.ordinal0() as usize;
                if let Some(slot) = days.get_mut(index) {
                    *slot = cell.count;
                }
            }
        }
        let mut month_max = [0i64; 12];
        for month in 1..=12u32 {
            let Some(first) = chrono::NaiveDate::from_ymd_opt(year as i32, month, 1) else {
                continue;
            };
            let start = first.ordinal0() as usize;
            let end = (start + days_in_month_util(year, month) as usize).min(days.len());
            month_max[month as usize - 1] = days[start..end].iter().copied().max().unwrap_or(0);
        }
        Self {
            year,
            days,
            month_max,
        }
    }
}

fn year_overview_card(p: &Palette, counts: &YearCounts) -> AnyElement {
    let year = counts.year;

    let mut grid = div().flex().flex_wrap().gap(px(SPACE_XL));
    for month in 1..=12u32 {
        grid = grid.child(mini_month(p, year, month, counts));
    }

    widgets::card(p)
        .flex()
        .flex_col()
        .gap(px(SPACE_LG))
        .p(px(SPACE_XL))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child("年概览"),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(format_year_label(year)),
                ),
        )
        .child(grid)
        .into_any_element()
}

/// 单个月份的迷你月历：月标题 + 7 列 × 最多 6 行。
fn mini_month(p: &Palette, year: i64, month: u32, counts: &YearCounts) -> AnyElement {
    let today = chrono::Local::now().date_naive();
    let first = match chrono::NaiveDate::from_ymd_opt(year as i32, month, 1) {
        Some(date) => date,
        None => return div().into_any_element(),
    };
    // 当月最大完成数（年概览缓存里已按月算好，不再逐日格式化查表）。
    let month_max = counts
        .month_max
        .get(month as usize - 1)
        .copied()
        .unwrap_or(0);

    let offset = first.format("%u").to_string().parse::<u32>().unwrap_or(1) - 1;
    let mut cells: Vec<AnyElement> = Vec::new();
    for _ in 0..offset {
        cells.push(div().size(px(YEAR_CELL)).into_any_element());
    }
    for day in 1..=days_in_month_util(year, month) {
        let date = chrono::NaiveDate::from_ymd_opt(year as i32, month, day);
        let count = date
            .and_then(|date| counts.days.get(date.ordinal0() as usize).copied())
            .unwrap_or(0);
        let level = crate::stats_data::heat_level(count, month_max.max(1));
        let is_today = date == Some(today);
        let color = match level {
            0 => p.control,
            1 => p.accent.opacity(0.22),
            2 => p.accent.opacity(0.45),
            3 => p.accent.opacity(0.68),
            _ => p.accent.opacity(0.9),
        };
        cells.push(
            div()
                .size(px(YEAR_CELL))
                .rounded(px(2.))
                .bg(color)
                .when(is_today, |style| style.border_1().border_color(p.ink))
                .into_any_element(),
        );
    }

    let mut rows = div().flex().flex_col().gap(px(YEAR_GAP));
    let mut iter = cells.into_iter();
    loop {
        let mut row = div().flex().gap(px(YEAR_GAP));
        let mut filled = 0;
        for _ in 0..7 {
            if let Some(cell) = iter.next() {
                row = row.child(cell);
                filled += 1;
            }
        }
        if filled == 0 {
            break;
        }
        rows = rows.child(row);
    }

    div()
        .flex()
        .flex_col()
        .gap(px(SPACE_SM))
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.muted)
                .child(format!("{month} 月")),
        )
        .child(rows)
        .into_any_element()
}

/// 该月天数（含闰年 2 月）。
fn days_in_month_util(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
    }
}

#[cfg(test)]
mod year_overview_tests {
    use super::*;

    #[test]
    fn days_in_month_handles_leap_years() {
        assert_eq!(days_in_month_util(2024, 2), 29);
        assert_eq!(days_in_month_util(2025, 2), 28);
        assert_eq!(days_in_month_util(2000, 2), 29);
        assert_eq!(days_in_month_util(1900, 2), 28);
        assert_eq!(days_in_month_util(2025, 4), 30);
        assert_eq!(days_in_month_util(2025, 12), 31);
    }
}
