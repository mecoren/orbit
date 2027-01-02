//! 全局搜索浮层（Ctrl+K 语义）。
//!
//! 只负责「输入 → 查询 → 选一条」，不自己打开任务详情：选中任务时发出
//! [`SearchEvent::OpenTask`]，由壳层决定去哪个视图落地；关闭时发 [`SearchEvent::Closed`]。
//!
//! 四条口径：
//! 1. **300ms 防抖 + 代际号**：每次 `InputEvent::Change` 递增 `query_generation`，延时任务醒来后
//!    只有代际仍是最新的那次才允许查询/回填，避免旧请求（含已取消的抖动）覆盖新结果。
//! 2. **三组走核心聚合搜索、标签组走列表查询**：任务/项目/评论统一调
//!    `business_api::search_all`（与 Tauri 版同一条命令：FTS5 trigram + 拼音 + LIKE 兜底），
//!    评论命中自带 `task_id`，点开落到任务详情；标签组是 Tauri 没有的本壳补充项，
//!    仍走 `ListFilter.keyword` 列表查询 + 标题收敛。各组按 12/6/6/6 截断。
//! 3. **键盘拦截器而不是 `on_key_down`**：Input 自带 escape/↑/↓/enter 键绑定，且
//!    gpui 的派发顺序是「拦截器 → 键绑定 → 捕获/冒泡监听」，焦点在输入框里时根节点
//!    `on_key_down` 收不到这些键。因此打开期间向 `App::intercept_keystrokes` 注册拦截器
//!    （关闭即 drop 退订），拦截命中后 `cx.stop_propagation()` 阻止 Input 自己消费；卡片根节点
//!    仍保留 `on_key_down` 作为兜底（焦点不在输入框时也走同一套 `handle_key`）。
//! 4. **搜索 2.0**：结果分类过滤（全部/任务/项目/评论/标签，Ctrl+1–5 或点分类标签切换）+ 跨会话
//!    最近搜索（空输入时展示、点击/Enter 直接重搜、可清空，落盘 `settings.json`）+
//!    「在列表中查看全部」入口（发 [`SearchEvent::ShowAll`] 由壳层写回列表关键词）。

// 长挂在 OrbitApp 根视图里，Ctrl+K 调 `open()`；未打开时 `render()` 返回空 div。
// 公开接口成套保留（focus_handle/is_open 等），按壳层后续接线逐项消费。
#![allow(dead_code)]

use std::time::Duration;

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, ClickEvent, Context, Div, ElementId, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, Role, ScrollHandle, SharedString, Stateful, Subscription, Task, Window, div,
    px, rgb,
};
use orbit_core::api::business_api;
use orbit_core::models::business::ListFilter;
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::theme::{self, Palette, PaletteId};
use crate::ui::motion;
use crate::ui::skeleton;
use crate::ui::tokens::{
    FONT_MD, FONT_SM, FONT_TINY, ICON_MD, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, SPACE_XXS,
};
use crate::ui::widgets;

/// 卡片宽度（规格 560px）。
const CARD_WIDTH: f32 = 560.;
/// 卡片距窗口顶部的距离（浮在窗口上缘偏上，不压住标题栏）。
const CARD_TOP: f32 = 84.;
/// 输入行高度（规格 44px）。
const INPUT_HEIGHT: f32 = 44.;
/// 结果行高度。
const RESULT_HEIGHT: f32 = 40.;
/// 结果区最大高度，超出后滚动。
const RESULTS_MAX_HEIGHT: f32 = 360.;
/// 底部提示行高度（规格 32px）。
const FOOTER_HEIGHT: f32 = 32.;
/// 输入防抖 300ms。
const DEBOUNCE_MS: u64 = 300;
/// 每类查询的页大小（一次扫够三组候选）。
const QUERY_PAGE_SIZE: u32 = 30;
/// 任务组最多展示条数。
const MAX_TASKS: usize = 12;
/// 项目组最多展示条数。
const MAX_PROJECTS: usize = 6;
/// 标签组最多展示条数。
const MAX_LABELS: usize = 6;
/// 评论组最多展示条数（与项目/标签同档）。
const MAX_COMMENTS: usize = 6;
/// 最近搜索最多保留条数（跨会话落盘 `settings.json`）。
pub const MAX_RECENT_SEARCHES: usize = 8;
/// 分类标签行纵向内边距 / 标签高度 / 标签水平内边距 / 标签间距。
const FILTER_ROW_PAD_Y: f32 = SPACE_SM;
const FILTER_CHIP_HEIGHT: f32 = 22.;
const FILTER_CHIP_PAD_X: f32 = SPACE_MD;
const FILTER_GAP: f32 = SPACE_XS;

/// 结果分类过滤（搜索 2.0）：全部 / 任务 / 项目 / 评论 / 标签。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchFilter {
    #[default]
    All,
    Task,
    Project,
    Comment,
    Label,
}

impl SearchFilter {
    /// 分类顺序 = 界面标签顺序 = Ctrl+1…5 序号。
    pub const ALL: [SearchFilter; 5] = [
        SearchFilter::All,
        SearchFilter::Task,
        SearchFilter::Project,
        SearchFilter::Comment,
        SearchFilter::Label,
    ];

    /// 分类标签文案。
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Task => "任务",
            Self::Project => "项目",
            Self::Comment => "评论",
            Self::Label => "标签",
        }
    }

    /// 该结果类别是否命中当前过滤。
    pub fn matches(self, kind: SearchKind) -> bool {
        match self {
            Self::All => true,
            Self::Task => kind == SearchKind::Task,
            Self::Project => kind == SearchKind::Project,
            Self::Comment => kind == SearchKind::Comment,
            Self::Label => kind == SearchKind::Label,
        }
    }
}

/// 过滤后的结果下标（保持原始分组顺序；过滤切换时高亮复位到 0）。
pub fn filter_indices(results: &[SearchHit], filter: SearchFilter) -> Vec<usize> {
    results
        .iter()
        .enumerate()
        .filter_map(|(index, hit)| filter.matches(hit.kind).then_some(index))
        .collect()
}

/// 某分类在结果中的条数（「全部」= 总数）。
pub fn filter_count(results: &[SearchHit], filter: SearchFilter) -> usize {
    match filter {
        SearchFilter::All => results.len(),
        other => results.iter().filter(|hit| other.matches(hit.kind)).count(),
    }
}

/// 分类滑块几何：返回相对标签行内轨道的 `(x, width)`；空表返回 `(0, 0)`，
/// 越界下标夹紧到末项（与 `segmented` 滑块口径一致）。
pub fn filter_pill_rect(widths: &[f32], selected: usize, gap: f32) -> (f32, f32) {
    if widths.is_empty() {
        return (0., 0.);
    }
    let selected = selected.min(widths.len() - 1);
    let prefix: f32 = widths[..selected].iter().sum::<f32>() + selected as f32 * gap;
    (prefix, widths[selected].max(0.))
}

/// 清洗最近搜索：去首尾空白、去空串、保序去重、截断到 [`MAX_RECENT_SEARCHES`]。
pub fn sanitize_recent_searches(terms: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for term in terms {
        let trimmed = term.trim();
        if trimmed.is_empty() || out.iter().any(|existing| existing == trimmed) {
            continue;
        }
        out.push(trimmed.to_string());
        if out.len() >= MAX_RECENT_SEARCHES {
            break;
        }
    }
    out
}

/// 记录一次搜索：当前关键词置顶、去重后截断（空关键词不改历史）。
pub fn remember_search(terms: &[String], query: &str) -> Vec<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return sanitize_recent_searches(terms);
    }
    let mut next: Vec<String> = Vec::with_capacity(terms.len() + 1);
    next.push(trimmed.to_string());
    next.extend(terms.iter().cloned());
    sanitize_recent_searches(&next)
}

/// 结果类别（决定分组标题、图标与点击语义）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    Task,
    /// 评论命中：`id` 存的是所属任务 id（与 Tauri 版一致，点开进任务详情）。
    Comment,
    Project,
    Label,
}

impl SearchKind {
    /// 分组标题文案。
    fn group_label(self) -> &'static str {
        match self {
            Self::Task => "任务",
            Self::Comment => "评论",
            Self::Project => "项目",
            Self::Label => "标签",
        }
    }

    /// 行前置图标路径（gpui-kit-assets 内的 lucide）。
    fn icon(self) -> &'static str {
        match self {
            Self::Task => widgets::icons::CIRCLE_CHECK,
            Self::Comment => widgets::icons::MESSAGE,
            Self::Project => widgets::icons::FOLDER,
            Self::Label => widgets::icons::TAG,
        }
    }
}

/// 一条搜索结果。
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub kind: SearchKind,
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
    pub color: Option<Hsla>,
    /// 任务结果当前是否已完成（行内完成/取消完成动作与按钮文案用）。
    pub task_done: bool,
}

/// 搜索浮层对壳层的事件。
#[derive(Debug, Clone)]
pub enum SearchEvent {
    /// 用户选中一条任务（Enter 或点击），浮层已自行关闭。
    OpenTask(i64),
    /// 用户选中一个项目：壳层切到该项目的任务视图。
    OpenProject(i64),
    /// 用户选中一个标签：壳层以该标签过滤任务列表。
    OpenLabel(i64),
    /// 结果行内切换任务完成态（浮层保持打开，壳层刷新命中）。
    ToggleTask(i64),
    /// 结果行内删除任务（软删 + 撤销条；浮层保持打开）。
    DeleteTask(i64),
    /// 用户要求把当前关键词的全部命中落到列表视图（「在列表中查看」）。
    ShowAll(String),
    /// 浮层已关闭（Esc / 点遮罩）。
    Closed,
}

/// 全局搜索浮层。
///
/// `open()` / `close()` 由壳层调用（Ctrl+K、Esc 之外的外部关闭）；
/// `render()` 在未打开时返回空 div，可以长期挂在根视图里。
pub struct SearchOverlay {
    /// 核心服务运行时句柄：每次查询都 spawn 到 tokio 上，不阻塞 UI 线程。
    service: Handle,
    /// 当前配色（bool，true = dark）。
    palette: PaletteId,
    /// 输入框状态。
    input: Entity<InputState>,
    /// 浮层自身的焦点句柄（预留给壳层 focus 切换；输入框另有自己的句柄）。
    focus: FocusHandle,
    /// 打开时由壳层注入的数据库连接池。
    pool: Option<SqlitePool>,
    /// 是否处于打开态。
    open: bool,
    /// 当前结果（任务 → 项目 → 评论 → 标签顺序）。
    results: Vec<SearchHit>,
    /// 当前结果分类过滤（搜索 2.0）。
    filter: SearchFilter,
    /// 跨会话最近搜索（空输入时展示；最多 [`MAX_RECENT_SEARCHES`] 条）。
    recent_searches: Vec<String>,
    /// 键盘高亮下标（空输入时 = 最近搜索下标，否则 = 过滤后结果下标）。
    selected: usize,
    /// 是否正在查询。
    loading: bool,
    /// 最近一次查询失败的原因。
    error: Option<String>,
    /// 查询代际号：防抖回调只在代际仍是最新时才回填。
    query_generation: u64,
    /// 打开期间注册的 App 级按键拦截器；drop 即退订。
    interceptor: Option<Subscription>,
    /// 待执行的防抖任务；重新输入或关闭时 drop（取消）。
    debounce: Option<Task<()>>,
    /// 输入框事件订阅（drop 即退订）。
    subscriptions: Vec<Subscription>,
    /// 结果区滚动句柄：↑↓ 移动高亮时把高亮行滚入可视区（Argus 列表惯例）。
    scroll: ScrollHandle,
    /// 视觉退场起点（非阻塞残影）：`open` 已立即 false，焦点与快捷键立即交还宿主。
    leaving_at: Option<std::time::Instant>,
    /// 离场代次：重开/再关时递增，旧到期定时器据此自弃。
    leave_seq: u64,
    /// 关闭瞬间的静态画面快照（残影不读 `input`/`results` 实时实体）。
    exit_keyword: String,
    exit_hits: Vec<SearchHit>,
    exit_selected: usize,
    exit_filter_labels: Vec<String>,
    exit_filter_active: usize,
    exit_recent: Vec<String>,
    exit_show_all: bool,
    exit_footer_count: Option<String>,
}

impl SearchOverlay {
    /// 创建浮层。`palette` 与其它视图一致用 bool（true = dark）传入，接线前不读主题。
    pub fn new(
        service: Handle,
        palette: PaletteId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索任务、项目或标签"));
        let focus = cx.focus_handle();
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.schedule_search(cx),
                InputEvent::PressEnter { .. } if !input.read(cx).is_composing() => {
                    this.activate_selected(window, cx)
                }
                InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
            },
        );

        Self {
            service,
            palette,
            input,
            focus,
            pool: None,
            open: false,
            results: Vec::new(),
            filter: SearchFilter::All,
            recent_searches: Vec::new(),
            selected: 0,
            loading: false,
            error: None,
            query_generation: 0,
            interceptor: None,
            debounce: None,
            subscriptions: vec![subscription],
            scroll: ScrollHandle::new(),
            leaving_at: None,
            leave_seq: 0,
            exit_keyword: String::new(),
            exit_hits: Vec::new(),
            exit_selected: 0,
            exit_filter_labels: Vec::new(),
            exit_filter_active: 0,
            exit_recent: Vec::new(),
            exit_show_all: false,
            exit_footer_count: None,
        }
    }

    /// 打开浮层：清空输入、聚焦、注册按键拦截，并按当前（空）关键字复位结果。
    pub fn open(&mut self, pool: SqlitePool, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_seq += 1;
        self.leaving_at = None;
        self.pool = Some(pool);
        self.open = true;
        self.results.clear();
        self.filter = SearchFilter::All;
        self.recent_searches = sanitize_recent_searches(&crate::settings::load().recent_searches);
        self.selected = 0;
        self.loading = false;
        self.error = None;
        self.query_generation = self.query_generation.wrapping_add(1);
        self.debounce = None;

        self.input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        let handle = self.input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.install_interceptor(cx);
        cx.notify();
    }

    /// 关闭浮层（不触发查询清理之外的副作用）。
    pub fn close(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.close_impl(cx);
    }

    /// 测试用：暴露输入框实体（ui_behavior 以平台输入协议注入 IME 组合文本）。
    #[cfg(feature = "ui-test")]
    pub fn input_entity(&self) -> Entity<InputState> {
        self.input.clone()
    }

    /// 是否处于打开态（壳层据此决定是否遮蔽全局快捷键）。
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 视觉残影是否仍在场（非交互态，与 `is_open` 区分）。
    pub fn is_leaving(&self) -> bool {
        self.leaving_at.is_some()
    }

    /// 焦点句柄（预留：壳层可据此把焦点拉回浮层）。
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// 关闭并复位：清结果、退订拦截器、取消防抖，向壳层发 [`SearchEvent::Closed`]。
    ///
    /// R75：交互与状态立即关闭；非减少动效下额外保留 120ms 纯静态残影淡出，
    /// 解决此前「开屏 195ms 过渡、关闭 1 帧瞬拆」的开闭不对称。
    fn close_impl(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        if !theme::reduced_motion() {
            self.snapshot_for_exit(cx);
            self.leaving_at = Some(std::time::Instant::now());
        } else {
            self.leaving_at = None;
        }
        self.leave_seq += 1;
        let seq = self.leave_seq;
        self.open = false;
        self.results.clear();
        self.selected = 0;
        self.loading = false;
        self.error = None;
        self.query_generation = self.query_generation.wrapping_add(1);
        self.debounce = None;
        self.interceptor = None;
        self.pool = None;
        cx.emit(SearchEvent::Closed);
        if self.leaving_at.is_some() {
            let exit_dur = Duration::from_millis(motion::EXIT.as_millis() as u64);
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
    }

    fn snapshot_for_exit(&mut self, cx: &Context<Self>) {
        let keyword = self.input.read(cx).value().trim().to_string();
        let indices = filter_indices(&self.results, self.filter);
        // `selected` 本身即过滤后位置序号（与 render_hits 的 `position` 同口径）。
        self.exit_selected = self.selected.min(indices.len().saturating_sub(1));
        self.exit_hits = indices
            .iter()
            .filter_map(|i| self.results.get(*i).cloned())
            .take(8)
            .collect();
        self.exit_keyword = keyword;
        self.exit_filter_labels = SearchFilter::ALL
            .into_iter()
            .map(|f| format!("{} {}", f.label(), filter_count(&self.results, f)))
            .collect();
        self.exit_filter_active = SearchFilter::ALL
            .iter()
            .position(|f| *f == self.filter)
            .unwrap_or(0);
        self.exit_recent = self.recent_searches.iter().take(5).cloned().collect();
        self.exit_show_all = !self.results.is_empty() && !self.exit_keyword.is_empty();
        self.exit_footer_count = if self.results.is_empty() {
            None
        } else {
            let filtered = filter_count(&self.results, self.filter);
            Some(if filtered == self.results.len() {
                format!("{} 个结果", self.results.len())
            } else {
                format!("{filtered} / {} 个结果", self.results.len())
            })
        };
    }

    /// 打开期间注册 App 级按键拦截器（见模块头注释第 3 条）。
    fn install_interceptor(&mut self, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        self.interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            let control = event.keystroke.modifiers.control;
            let handled = if control && key == "enter" {
                this.update(&mut *cx, |this, cx| {
                    // R83：IME 组合期间不把 Ctrl/Cmd+Enter 当作「查看全部」。
                    if this.input.read(cx).is_composing() {
                        return false;
                    }
                    this.show_all_in_list(cx);
                    true
                })
                .unwrap_or(false)
            } else if control && matches!(key, "1" | "2" | "3" | "4" | "5") {
                let index = key.as_bytes().first().copied().unwrap_or(b'1') - b'1';
                match SearchFilter::ALL.get(index as usize).copied() {
                    Some(filter) => this
                        .update(&mut *cx, |this, cx| {
                            this.set_filter(filter, cx);
                            true
                        })
                        .unwrap_or(false),
                    None => false,
                }
            } else if matches!(key, "escape" | "up" | "down" | "enter") {
                this.update(&mut *cx, |this, cx| this.handle_key(key, window, cx))
                    .unwrap_or(false)
            } else {
                false
            };
            if handled {
                cx.stop_propagation();
            }
        }));
    }

    /// 壳层完成行内动作后重跑当前查询（保留输入与浮层焦点）。
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if !self.open || self.input.read(cx).value().trim().is_empty() {
            return;
        }
        self.schedule_search(cx);
    }

    /// 输入变更：递增代际、复位结果，300ms 后若是代际最新者才真正查询。
    fn schedule_search(&mut self, cx: &mut Context<Self>) {
        let keyword = self.input.read(cx).value().trim().to_string();
        self.query_generation = self.query_generation.wrapping_add(1);
        let generation = self.query_generation;
        self.debounce = None;
        self.results.clear();
        self.selected = 0;
        self.scroll.scroll_to_item(0);
        self.error = None;

        if keyword.is_empty() {
            self.filter = SearchFilter::All;
            self.loading = false;
            cx.notify();
            return;
        }

        self.loading = true;
        cx.notify();

        let Some(pool) = self.pool.clone() else {
            self.loading = false;
            cx.notify();
            return;
        };
        let service = self.service.clone();

        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(DEBOUNCE_MS))
                .await;

            // 醒来先看代际：期间又输入过就不再发请求。
            let latest = this
                .update(&mut *cx, |this, _| this.query_generation == generation)
                .unwrap_or(false);
            if !latest {
                return;
            }

            let result = service
                .spawn(async move { query(&pool, &keyword).await })
                .await
                .unwrap_or_else(|error| Err(format!("搜索失败：{error}")));

            this.update(cx, |this, cx| {
                if this.query_generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(hits) => {
                        this.results = hits;
                        this.selected = 0;
                        this.error = None;
                    }
                    Err(message) => {
                        this.results.clear();
                        this.selected = 0;
                        this.error = Some(message);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// 键盘动作统一入口（拦截器与卡片兜底 on_key_down 共用）。
    fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "escape" => {
                // R84：输入法组合期间 Esc 先取消候选（unmark），不得关闭搜索浮层。
                if crate::ui::field::cancel_input_composition(&self.input, window, cx) {
                    return true;
                }
                self.close_impl(cx);
                true
            }
            "up" => {
                // R84：输入法组合期间方向键属于候选切换，不得移动结果高亮。
                if self.input.read(cx).is_composing() {
                    return false;
                }
                let len = self.display_len(cx);
                self.move_selection(len, -1);
                self.scroll_to_selected(cx);
                cx.notify();
                true
            }
            "down" => {
                if self.input.read(cx).is_composing() {
                    return false;
                }
                let len = self.display_len(cx);
                self.move_selection(len, 1);
                self.scroll_to_selected(cx);
                cx.notify();
                true
            }
            "enter" => {
                // R83：输入法组合期间的回车属于候选提交（is_composing），不得打开/完成选中结果。
                if self.input.read(cx).is_composing() {
                    return false;
                }
                self.activate_selected(window, cx);
                true
            }
            _ => false,
        }
    }

    /// 当前可选中行数：空输入 = 最近搜索条数；有输入 = 当前分类过滤后的结果数。
    fn display_len(&self, cx: &Context<Self>) -> usize {
        if self.input.read(cx).value().trim().is_empty() {
            self.recent_searches.len()
        } else {
            filter_count(&self.results, self.filter)
        }
    }

    /// 把当前高亮行滚入可视区。
    ///
    /// `ScrollHandle::scroll_to_item` 的索引是滚动容器直接子元素序号：
    /// 历史列表 = 1 个分组头 + 行；结果列表按类型夹着分组头，故按类型变化累加子元素下标。
    fn scroll_to_selected(&self, cx: &Context<Self>) {
        if self.input.read(cx).value().trim().is_empty() {
            if !self.recent_searches.is_empty() {
                self.scroll.scroll_to_item(self.selected + 1);
            }
            return;
        }
        let indices = filter_indices(&self.results, self.filter);
        let mut child = 0;
        let mut current: Option<SearchKind> = None;
        for (position, result_index) in indices.into_iter().enumerate() {
            let Some(hit) = self.results.get(result_index) else {
                continue;
            };
            if current != Some(hit.kind) {
                current = Some(hit.kind);
                child += 1; // 分组头占一个子元素位
            }
            if position == self.selected {
                self.scroll.scroll_to_item(child);
                return;
            }
            child += 1;
        }
    }

    /// 上下移动高亮（越界夹紧）。
    fn move_selection(&mut self, len: usize, delta: isize) {
        if len == 0 {
            return;
        }
        let last = len - 1;
        self.selected = if delta < 0 {
            self.selected.saturating_sub(1)
        } else {
            (self.selected + 1).min(last)
        };
    }

    /// 切换结果分类：高亮复位到首行并回到列表顶部。
    fn set_filter(&mut self, filter: SearchFilter, cx: &mut Context<Self>) {
        if self.filter == filter {
            return;
        }
        self.filter = filter;
        self.selected = 0;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// 记录当前关键词到跨会话最近搜索并落盘（空关键词不改历史）。
    fn record_current_search(&mut self, cx: &mut Context<Self>) {
        let keyword = self.input.read(cx).value().trim().to_string();
        if keyword.is_empty() {
            return;
        }
        let next = remember_search(&self.recent_searches, &keyword);
        if next == self.recent_searches {
            return;
        }
        self.recent_searches = next.clone();
        let mut settings = crate::settings::load();
        if settings.recent_searches != next {
            settings.recent_searches = next;
            crate::settings::save_debounced(&settings);
        }
    }

    /// 清空最近搜索历史并落盘。
    fn clear_history(&mut self, cx: &mut Context<Self>) {
        if self.recent_searches.is_empty() {
            return;
        }
        self.recent_searches.clear();
        self.selected = 0;
        let mut settings = crate::settings::load();
        if !settings.recent_searches.is_empty() {
            settings.recent_searches.clear();
            crate::settings::save_debounced(&settings);
        }
        cx.notify();
    }

    /// 点击/Enter 选中一条最近搜索：写回输入框（触发查询）并复位分类过滤。
    fn apply_history_term(&mut self, term: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.filter = SearchFilter::All;
        self.selected = 0;
        self.scroll.scroll_to_item(0);
        self.input.update(cx, |state, cx| {
            state.set_value(term, window, cx);
        });
        let handle = self.input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 选中第 `index` 条最近搜索。
    fn apply_history(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(term) = self.recent_searches.get(index).cloned() else {
            return;
        };
        self.apply_history_term(&term, window, cx);
    }

    /// 把当前搜索词的全部命中交给列表视图过滤（记录历史并关闭浮层）。
    fn show_all_in_list(&mut self, cx: &mut Context<Self>) {
        let keyword = self.input.read(cx).value().trim().to_string();
        if keyword.is_empty() {
            return;
        }
        self.record_current_search(cx);
        self.close_impl(cx);
        cx.emit(SearchEvent::ShowAll(keyword));
    }

    /// 激活当前高亮项：空输入时选中最近搜索；有输入时任务发 OpenTask 后关闭，
    /// 项目/标签只关闭。
    fn activate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).value().trim().is_empty() {
            self.apply_history(self.selected, window, cx);
            return;
        }
        let indices = filter_indices(&self.results, self.filter);
        let Some(&result_index) = indices.get(self.selected) else {
            return;
        };
        let Some(hit) = self.results.get(result_index).cloned() else {
            return;
        };
        self.record_current_search(cx);
        match hit.kind {
            SearchKind::Task | SearchKind::Comment => {
                self.close_impl(cx);
                cx.emit(SearchEvent::OpenTask(hit.id));
            }
            SearchKind::Project => {
                self.close_impl(cx);
                cx.emit(SearchEvent::OpenProject(hit.id));
            }
            SearchKind::Label => {
                self.close_impl(cx);
                cx.emit(SearchEvent::OpenLabel(hit.id));
            }
        }
    }

    /// 结果区：加载 / 错误 / 空输入（最近搜索）/ 空结果 / 分类过滤 + 分组结果列表。
    fn render_body(
        &self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.loading {
            return self.render_loading(palette);
        }
        if let Some(error) = &self.error {
            return widgets::empty_state(palette, widgets::icons::INFO, "搜索失败", error.clone())
                .into_any_element();
        }
        let keyword = self.input.read(cx).value().trim().to_string();
        if keyword.is_empty() {
            return self.render_history(palette, cx);
        }
        if self.results.is_empty() {
            return widgets::empty_state(
                palette,
                widgets::icons::SEARCH,
                SharedString::from(format!("未找到「{keyword}」")),
                "试试更短的关键词，或按 Ctrl+Enter 在列表中查看全部",
            )
            .into_any_element();
        }
        let mut body = div()
            .flex()
            .flex_col()
            .child(self.render_filter_chips(palette, window, cx));
        let indices = filter_indices(&self.results, self.filter);
        if indices.is_empty() {
            body = body.child(widgets::empty_state(
                palette,
                widgets::icons::FILTER,
                SharedString::from(format!("「{}」分类下没有匹配结果", self.filter.label())),
                "按 Ctrl+1 查看全部分类",
            ));
        } else {
            body = body.child(self.render_hits(palette, &keyword, &indices, cx));
        }
        body.child(self.render_show_all(palette, &keyword, cx))
            .into_any_element()
    }

    /// 加载骨架：分组头 + 三行「图标块 + 标题条」，整体一条呼吸脉动。
    fn render_loading(&self, palette: &Palette) -> AnyElement {
        let p = *palette;
        let mut rows = div().flex().flex_col().child(
            div()
                .h(px(crate::theme::group_header_height()))
                .flex()
                .items_center()
                .px(px(SPACE_XL))
                .child(skeleton::line(&p, 56., 10.)),
        );
        for width in [220., 168., 252.] {
            rows = rows.child(
                div()
                    .h(px(RESULT_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_XL))
                    .child(skeleton::block(&p, ICON_MD, ICON_MD))
                    .child(skeleton::line(&p, width, 12.)),
            );
        }
        skeleton::pulse("search-loading", rows)
    }

    /// 空输入时展示最近搜索：分组头（含清空）+ 可点/可选的历史行。
    fn render_history(&self, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.recent_searches.is_empty() {
            return widgets::empty_state(
                palette,
                widgets::icons::SEARCH,
                "输入关键词开始搜索",
                "支持任务 / 项目 / 评论 / 标签",
            )
            .into_any_element();
        }
        let p = *palette;
        let clear = widgets::keyboard_focus(
            div()
                .id("search-history-clear")
                .role(Role::Button)
                .aria_label("清空搜索历史")
                .px(px(6.))
                .py(px(2.))
                .rounded(px(crate::theme::radius_control()))
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.muted)
                .cursor_pointer()
                .hover(move |style| style.bg(p.hover).text_color(p.ink))
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.clear_history(cx)))
                .child("清空"),
            p.accent,
        );
        let mut list = div()
            .id("search-history-list")
            .max_h(px(RESULTS_MAX_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .h(px(crate::theme::group_header_height()))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(SPACE_XL))
                    .text_size(crate::theme::font(FONT_TINY))
                    .font_weight(FontWeight(600.))
                    .text_color(p.muted)
                    .child("最近搜索")
                    .child(clear),
            );
        for (index, term) in self.recent_searches.iter().enumerate() {
            let selected = self.selected == index;
            let row = div()
                .id(("search-history", index))
                .relative()
                .h(px(RESULT_HEIGHT))
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .px(px(SPACE_XL))
                .cursor_pointer()
                .when(selected, |row| row.bg(p.hover_strong))
                .hover(move |style| style.bg(p.hover))
                .when(selected, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(SPACE_MD))
                            .bottom(px(SPACE_MD))
                            .w(px(SPACE_XXS))
                            .rounded(px(crate::theme::radius_pill()))
                            .bg(p.accent),
                    )
                })
                .child(widgets::icon(widgets::icons::CLOCK, ICON_MD, p.faint))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.ink)
                        .child(term.clone()),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.apply_history(index, window, cx);
                }));
            list = list.child(row);
        }
        crate::ui::scrollbar::scrolled(
            &self.scroll,
            crate::ui::smooth_scroll::glide_key("search-overlay"),
            palette.dark,
            cx.entity().entity_id(),
            "search-overlay-scrollbar",
            list,
        )
        .into_any_element()
    }

    /// 分类过滤标签行（全部/任务/项目/评论/标签 + 计数；点击或 Ctrl+1–5 切换）。
    ///
    /// 选中底由一条绝对定位滑块承担，分类切换时按宽度/目标位置做 180ms 滑动，
    /// 与 `segmented` 同一动效口径；减弱动效由 `transition_slow` 内部归零落位。
    fn render_filter_chips(
        &self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *palette;
        let labels: Vec<String> = SearchFilter::ALL
            .into_iter()
            .map(|filter| format!("{} {}", filter.label(), filter_count(&self.results, filter)))
            .collect();
        let widths: Vec<f32> = labels
            .iter()
            .map(|label| {
                f32::from(theme::text_width(label, theme::font(FONT_TINY), window, cx))
                    + FILTER_CHIP_PAD_X * 2.
            })
            .collect();
        let selected = SearchFilter::ALL
            .iter()
            .position(|filter| *filter == self.filter)
            .unwrap_or(0);
        let (target_x, target_width) = filter_pill_rect(&widths, selected, FILTER_GAP);
        let x = gpui_kit::base::motion::transition(
            SharedString::from("search-filter-pill-x"),
            target_x,
            motion::transition_slow(),
            window,
            cx,
        );
        let pill_width = gpui_kit::base::motion::transition(
            SharedString::from("search-filter-pill-width"),
            target_width,
            motion::transition_slow(),
            window,
            cx,
        );
        let mut chips = div()
            .id("search-filter-chips")
            .relative()
            .flex()
            .items_center()
            .gap(px(FILTER_GAP))
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(px(x))
                    .w(px(pill_width))
                    .rounded(px(theme::radius_chip()))
                    .bg(p.accent_soft()),
            );
        for (index, filter) in SearchFilter::ALL.into_iter().enumerate() {
            let active = self.filter == filter;
            let count = filter_count(&self.results, filter);
            let chip = widgets::keyboard_focus(
                div()
                    .id(("search-filter", index))
                    .role(Role::Tab)
                    .aria_label(format!("{}（{} 条）", filter.label(), count))
                    .aria_selected(active)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(FILTER_CHIP_HEIGHT))
                    .w(px(widths[index]))
                    .rounded(px(theme::radius_chip()))
                    .text_size(theme::font(FONT_TINY))
                    .when(active, |chip| {
                        chip.text_color(p.accent).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |chip| {
                        chip.text_color(p.muted)
                            .cursor_pointer()
                            .hover(move |style| style.bg(p.hover).text_color(p.ink))
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_filter(filter, cx);
                    }))
                    .child(SharedString::from(labels[index].clone())),
                p.accent,
            );
            chips = chips.child(chip);
        }
        div()
            .border_b_1()
            .border_color(p.stroke)
            .child(div().px(px(SPACE_XL)).py(px(FILTER_ROW_PAD_Y)).child(chips))
            .into_any_element()
    }

    /// 「在列表中查看全部」入口：写回列表关键词过滤（Ctrl+Enter 同语义）。
    fn render_show_all(
        &self,
        palette: &Palette,
        keyword: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *palette;
        widgets::keyboard_focus(
            div()
                .id("search-show-all")
                .role(Role::Button)
                .aria_label(format!("在列表中查看「{keyword}」的全部结果"))
                .h(px(RESULT_HEIGHT))
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .px(px(SPACE_XL))
                .border_t_1()
                .border_color(p.stroke)
                .cursor_pointer()
                .hover(move |style| style.bg(p.hover))
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.show_all_in_list(cx);
                }))
                .child(widgets::icon(widgets::icons::LIST, ICON_MD, p.muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.ink)
                        .child(SharedString::from(format!(
                            "在列表中查看「{keyword}」的全部结果"
                        ))),
                )
                .child(widgets::kbd(&p, "Ctrl+Enter")),
            p.accent,
        )
        .into_any_element()
    }

    /// 分组结果列表（任务 → 项目 → 评论 → 标签，组间插分组头；只渲染过滤后的行）。
    ///
    /// 返回 `AnyElement`：行带 `.id()` 后是 `Stateful<Div>`，与分组头 `Div` 不同型，
    /// 统一擦除成 `AnyElement` 才能放进同一个滚动容器。
    fn render_hits(
        &self,
        palette: &Palette,
        keyword: &str,
        indices: &[usize],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut list = div()
            .id("search-results")
            .max_h(px(RESULTS_MAX_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let mut current_kind: Option<SearchKind> = None;
        for (position, result_index) in indices.iter().copied().enumerate() {
            let Some(hit) = self.results.get(result_index) else {
                continue;
            };
            if current_kind != Some(hit.kind) {
                current_kind = Some(hit.kind);
                list = list.child(self.render_group_header(hit.kind, palette));
            }
            list = list.child(self.render_hit(position, hit, palette, keyword, cx));
        }
        crate::ui::scrollbar::scrolled(
            &self.scroll,
            crate::ui::smooth_scroll::glide_key("search-overlay"),
            palette.dark,
            cx.entity().entity_id(),
            "search-overlay-scrollbar",
            list,
        )
        .into_any_element()
    }

    /// 分组头（30px，小号弱化字）。
    fn render_group_header(&self, kind: SearchKind, palette: &Palette) -> Div {
        div()
            .h(px(crate::theme::group_header_height()))
            .flex()
            .items_center()
            .px(px(SPACE_XL))
            .text_size(crate::theme::font(FONT_TINY))
            .font_weight(FontWeight(600.))
            .text_color(palette.muted)
            .child(kind.group_label())
    }

    /// 单条结果行：图标 + 标题 + 可选副标题，悬停/高亮变色，点击即激活。
    fn render_hit(
        &self,
        index: usize,
        hit: &SearchHit,
        palette: &Palette,
        keyword: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = *palette;
        let kind = hit.kind;
        let title = widgets::highlighted_text(&hit.title, keyword, p.ink, p.accent, FONT_SM, false);
        let subtitle = hit.subtitle.clone();
        let icon_color = match kind {
            SearchKind::Task | SearchKind::Comment => p.muted,
            SearchKind::Project | SearchKind::Label => hit.color.unwrap_or(p.faint),
        };
        let selected = self.selected == index;

        let row = div()
            .id(("search-hit", index))
            .relative()
            .h(px(RESULT_HEIGHT))
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .px(px(SPACE_XL))
            .cursor_pointer()
            .hover(move |style| style.bg(p.hover))
            .when(selected, |row| {
                // R80：选中行底色与左侧强调条随键盘上下移动 120ms 淡入（与命令面板 R79 同源，
                // 减弱动效 duration=0 直接落位）。
                let fade_ms = motion::duration(Duration::from_millis(120));
                row.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .right(px(0.))
                        .bottom(px(0.))
                        .rounded(px(crate::theme::radius_control()))
                        .bg(p.accent_soft())
                        .with_animation(
                            ElementId::Name(
                                format!("search-hit-hl-{index}-{}", self.selected).into(),
                            ),
                            Animation::new(fade_ms),
                            |el, delta| el.opacity(delta),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(SPACE_MD))
                        .bottom(px(SPACE_MD))
                        .w(px(SPACE_XXS))
                        .rounded(px(crate::theme::radius_pill()))
                        .bg(p.accent)
                        .with_animation(
                            ElementId::Name(
                                format!("search-hit-bar-{index}-{}", self.selected).into(),
                            ),
                            Animation::new(fade_ms),
                            |el, delta| el.opacity(delta),
                        ),
                )
            })
            .child(widgets::icon(kind.icon(), ICON_MD, icon_color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.ink)
                    .child(title),
            );
        let task_done = hit.task_done;
        let toggle_id = hit.id;
        let delete_id = hit.id;
        let actions = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(
                div()
                    .id(("search-toggle", index))
                    .role(Role::Button)
                    .aria_label(if task_done {
                        "取消完成"
                    } else {
                        "标记完成"
                    })
                    .tab_index(0)
                    .size(px(24.))
                    .rounded(px(crate::theme::radius_control()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover_strong))
                    .focus_visible(move |style| style.bg(p.hover_strong))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        this.selected = index;
                        cx.emit(SearchEvent::ToggleTask(toggle_id));
                        cx.notify();
                    }))
                    .on_key_down(
                        cx.listener(move |_this, event: &KeyDownEvent, _window, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                cx.stop_propagation();
                                cx.emit(SearchEvent::ToggleTask(toggle_id));
                            }
                        }),
                    )
                    .child(widgets::icon(
                        widgets::icons::CIRCLE_CHECK,
                        ICON_MD,
                        if task_done { p.ok } else { p.muted },
                    )),
            )
            .child(
                div()
                    .id(("search-delete", index))
                    .role(Role::Button)
                    .aria_label("删除任务")
                    .tab_index(0)
                    .size(px(24.))
                    .rounded(px(crate::theme::radius_control()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.danger.opacity(0.12)))
                    .focus_visible(move |style| style.bg(p.danger.opacity(0.12)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        this.selected = index;
                        cx.emit(SearchEvent::DeleteTask(delete_id));
                        cx.notify();
                    }))
                    .on_key_down(
                        cx.listener(move |_this, event: &KeyDownEvent, _window, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                cx.stop_propagation();
                                cx.emit(SearchEvent::DeleteTask(delete_id));
                            }
                        }),
                    )
                    .child(widgets::icon(widgets::icons::TRASH, ICON_MD, p.muted)),
            );
        row.when_some(subtitle, |row, subtitle| {
            row.child(
                div()
                    .max_w(px(180.))
                    .truncate()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(widgets::highlighted_text(
                        &subtitle, keyword, p.faint, p.accent, FONT_TINY, false,
                    )),
            )
        })
        .when(kind == SearchKind::Task, |row| row.child(actions))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.selected = index;
            this.activate_selected(window, cx);
        }))
    }

    /// 遮罩：铺满窗口，点击关闭。
    fn render_scrim(&self, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("search-scrim")
            .absolute()
            .inset_0()
            // 全窗遮罩必须 occlude：截断命中测试，避免滚轮穿透滚动背后列表。
            .occlude()
            .bg(motion::scrim(palette))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| this.close_impl(cx)),
            )
            .with_animation(
                "search-scrim-enter",
                Animation::new(motion::duration(motion::BASE)).with_easing(motion::ease_out()),
                |element, delta| element.opacity(delta),
            )
            .into_any_element()
    }

    /// 卡片：输入行 + 分隔线 + 结果区 + 分隔线 + 底部提示。
    fn render_card(
        &self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = *palette;
        let footer = div()
            .h(px(FOOTER_HEIGHT))
            .flex()
            .items_center()
            .justify_between()
            .px(px(SPACE_XL))
            .border_t_1()
            .border_color(p.stroke)
            .text_size(crate::theme::font(FONT_TINY))
            .text_color(p.muted)
            .child(SharedString::from(
                "↑↓ 选择 · Enter 打开 · Ctrl+1–5 分类 · Esc 关闭",
            ))
            .when(!self.results.is_empty(), |footer| {
                let filtered = filter_count(&self.results, self.filter);
                let label = if filtered == self.results.len() {
                    format!("{} 个结果", self.results.len())
                } else {
                    format!("{} / {} 个结果", filtered, self.results.len())
                };
                footer.child(SharedString::from(label))
            });

        div()
            .id("search-card")
            .w(px(CARD_WIDTH))
            .flex()
            .flex_col()
            .rounded(px(crate::theme::radius_card()))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout)
            .shadow(motion::popover_shadow(p.dark))
            .overflow_hidden()
            .role(Role::Dialog)
            .aria_label("全局搜索")
            // 卡片内按下不再冒泡到遮罩的 on_mouse_down，否则点击结果会先关浮层。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .track_focus(&self.focus)
            .focus_trap("search-overlay", &self.focus)
            .child(
                div()
                    .h(px(INPUT_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_XL))
                    .child(widgets::icon(widgets::icons::SEARCH, ICON_MD, p.faint))
                    .child(
                        div().flex_1().min_w_0().child(
                            crate::ui::field::input(&self.input)
                                .appearance(false)
                                .bordered(false)
                                .text_size(crate::theme::font(FONT_MD)),
                        ),
                    )
                    .child(widgets::kbd(&p, "Esc")),
            )
            .child(widgets::divider(&p))
            .child(self.render_body(&p, window, cx))
            .child(widgets::divider(&p))
            .child(footer)
            .with_animation(
                "search-card-enter",
                // R74：弹簧单次取用（线性时钟 + 闭包内 spring_progress）。
                motion::spring_animation(motion::SPRING_MS),
                |card, delta| {
                    let progress = motion::spring_progress(delta);
                    card.opacity(0.35 + 0.65 * progress)
                        .top(px((1. - progress) * 8.))
                },
            )
    }

    /// R75 非阻塞退场残影：纯静态 div/文本（无 id、occlude、鼠标监听、焦点、滚动
    /// 句柄与输入实体），120ms 内遮罩与卡面同步淡出，点击与滚轮立即穿透底层。
    fn render_exit_ghost(&self, window: &mut Window, p: &Palette) -> AnyElement {
        let elapsed_ms = self
            .leaving_at
            .map(|at| at.elapsed().as_secs_f32() * 1000.)
            .unwrap_or(motion::OVERLAY_EXIT_MS as f32);
        let pose = motion::overlay_exit_pose(
            elapsed_ms,
            motion::ExitKind::Center,
            theme::reduced_motion(),
        );
        if pose.done {
            return div().into_any_element();
        }
        window.request_animation_frame();

        let body: AnyElement = if self.exit_keyword.is_empty() {
            if self.exit_recent.is_empty() {
                widgets::empty_state(
                    p,
                    widgets::icons::SEARCH,
                    "输入关键词开始搜索",
                    "支持任务 / 项目 / 评论 / 标签",
                )
                .into_any_element()
            } else {
                let mut list = div().flex().flex_col();
                for item in &self.exit_recent {
                    list = list.child(
                        div()
                            .h(px(RESULT_HEIGHT))
                            .flex()
                            .items_center()
                            .gap(px(SPACE_MD))
                            .px(px(SPACE_XL))
                            .child(widgets::icon(widgets::icons::SEARCH, ICON_MD, p.faint))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child(item.clone()),
                            ),
                    );
                }
                list.into_any_element()
            }
        } else if self.exit_hits.is_empty() {
            widgets::empty_state(
                p,
                widgets::icons::SEARCH,
                SharedString::from(format!("未找到「{}」", self.exit_keyword)),
                "试试更短的关键词，或按 Ctrl+Enter 在列表中查看全部",
            )
            .into_any_element()
        } else {
            let chips: Vec<AnyElement> = self
                .exit_filter_labels
                .iter()
                .enumerate()
                .map(|(index, label)| {
                    let active = index == self.exit_filter_active;
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(FILTER_CHIP_HEIGHT))
                        .px(px(FILTER_CHIP_PAD_X))
                        .rounded(px(theme::radius_chip()))
                        .text_size(theme::font(FONT_TINY))
                        .when(active, |chip| {
                            chip.bg(p.accent_soft())
                                .text_color(p.accent)
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |chip| chip.text_color(p.muted))
                        .child(SharedString::from(label.clone()))
                        .into_any_element()
                })
                .collect();
            let mut list = div()
                .flex()
                .flex_col()
                .max_h(px(RESULTS_MAX_HEIGHT))
                .overflow_hidden();
            let mut kind_now: Option<SearchKind> = None;
            for (index, hit) in self.exit_hits.iter().enumerate() {
                if kind_now != Some(hit.kind) {
                    kind_now = Some(hit.kind);
                    list = list.child(
                        div()
                            .h(px(crate::theme::group_header_height()))
                            .flex()
                            .items_center()
                            .px(px(SPACE_XL))
                            .text_size(crate::theme::font(FONT_TINY))
                            .font_weight(FontWeight(600.))
                            .text_color(p.muted)
                            .child(hit.kind.group_label()),
                    );
                }
                let selected = index == self.exit_selected;
                let icon_color = match hit.kind {
                    SearchKind::Task | SearchKind::Comment => p.muted,
                    SearchKind::Project | SearchKind::Label => hit.color.unwrap_or(p.faint),
                };
                let mut row = div()
                    .relative()
                    .h(px(RESULT_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_XL))
                    .when(selected, |row| row.bg(p.hover_strong));
                if selected {
                    row = row.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(SPACE_MD))
                            .bottom(px(SPACE_MD))
                            .w(px(SPACE_XXS))
                            .rounded(px(crate::theme::radius_pill()))
                            .bg(p.accent),
                    );
                }
                row = row
                    .child(widgets::icon(hit.kind.icon(), ICON_MD, icon_color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.ink)
                            .child(widgets::highlighted_text(
                                &hit.title,
                                &self.exit_keyword,
                                p.ink,
                                p.accent,
                                FONT_SM,
                                false,
                            )),
                    );
                list = list.child(row);
            }

            let mut body = div()
                .flex()
                .flex_col()
                .child(
                    div().border_b_1().border_color(p.stroke).child(
                        div()
                            .px(px(SPACE_XL))
                            .py(px(FILTER_ROW_PAD_Y))
                            .flex()
                            .items_center()
                            .gap(px(FILTER_GAP))
                            .children(chips),
                    ),
                )
                .child(list);
            if self.exit_show_all {
                body = body.child(
                    div()
                        .h(px(RESULT_HEIGHT))
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .px(px(SPACE_XL))
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.accent)
                        .child(format!("在列表中查看「{}」的全部结果", self.exit_keyword)),
                );
            }
            body.into_any_element()
        };

        let keyword_text = if self.exit_keyword.is_empty() {
            "搜索任务、项目或标签".to_string()
        } else {
            self.exit_keyword.clone()
        };
        let mut footer = div()
            .h(px(FOOTER_HEIGHT))
            .flex()
            .items_center()
            .justify_between()
            .px(px(SPACE_XL))
            .border_t_1()
            .border_color(p.stroke)
            .text_size(crate::theme::font(FONT_TINY))
            .text_color(p.muted)
            .child("↑↓ 选择 · Enter 打开 · Ctrl+1–5 分类 · Esc 关闭");
        if let Some(count_label) = &self.exit_footer_count {
            footer = footer.child(SharedString::from(count_label.clone()));
        }

        div()
            .absolute()
            .inset_0()
            .font(theme::fonts::ui_font())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(motion::scrim(p).opacity(pose.scrim)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(px(CARD_TOP))
                    .child(
                        div()
                            .w(px(CARD_WIDTH))
                            .flex()
                            .flex_col()
                            .rounded(px(crate::theme::radius_card()))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.flyout)
                            .shadow(motion::popover_shadow(p.dark))
                            .overflow_hidden()
                            .relative()
                            .top(px(pose.rise))
                            .opacity(pose.opacity)
                            .child(
                                div()
                                    .h(px(INPUT_HEIGHT))
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_MD))
                                    .px(px(SPACE_XL))
                                    .child(widgets::icon(widgets::icons::SEARCH, ICON_MD, p.faint))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(crate::theme::font(FONT_MD))
                                            .text_color(if self.exit_keyword.is_empty() {
                                                p.faint
                                            } else {
                                                p.ink
                                            })
                                            .child(keyword_text),
                                    )
                                    .child(widgets::kbd(p, "Esc")),
                            )
                            .child(widgets::divider(p))
                            .child(body)
                            .child(widgets::divider(p))
                            .child(footer),
                    ),
            )
            .into_any_element()
    }
}

impl EventEmitter<SearchEvent> for SearchOverlay {}

impl Render for SearchOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            if self.leaving_at.is_some() {
                let palette = Palette::current(cx);
                return self.render_exit_ghost(window, &palette);
            }
            return div().into_any_element();
        }

        let palette = Palette::current(cx);
        let scrim = self.render_scrim(&palette, cx);
        let card = div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(CARD_TOP))
            .child(self.render_card(&palette, window, cx));

        div()
            .id("search-overlay")
            .absolute()
            .inset_0()
            .font(theme::fonts::ui_font())
            .child(scrim)
            .child(card)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.handle_key(event.keystroke.key.as_str(), window, cx) {
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }
}

/// 标题是否包含关键字（大小写不敏感；核心侧 keyword 走 SQL LIKE，项目/标签再按标题收敛）。
fn matches_needle(title: &str, needle: &str) -> bool {
    title.to_lowercase().contains(needle)
}

/// `#RRGGBB` → Hsla；非法值返回 None 走弱化兜底色。
fn hex_color(hex: &str) -> Option<Hsla> {
    u32::from_str_radix(hex.trim().trim_start_matches('#'), 16)
        .ok()
        .map(|value| Hsla::from(rgb(value)))
}

/// 跨表聚合搜索：任务/项目/评论一组走核心 `search_all`（FTS5 trigram + 拼音 + LIKE 兜底，
/// 与 Tauri 版 `global_search` 同一条核心路径），标签是本壳补充项，仍走列表查询。
/// 截断后按 任务 → 项目 → 评论 → 标签 的顺序拼成统一结果序列。
async fn query(pool: &SqlitePool, keyword: &str) -> Result<Vec<SearchHit>, String> {
    let needle = keyword.to_lowercase();
    let mut hits = Vec::new();

    let result = business_api::search_all(pool, keyword, QUERY_PAGE_SIZE as i32)
        .await
        .map_err(|error| error.to_string())?;

    for task in result.tasks.into_iter().take(MAX_TASKS) {
        let subtitle = (task.done != 0).then(|| "已完成".to_string());
        hits.push(SearchHit {
            kind: SearchKind::Task,
            id: task.id,
            title: task.title,
            subtitle,
            color: None,
            task_done: task.done != 0,
        });
    }

    for project in result.projects.into_iter().take(MAX_PROJECTS) {
        hits.push(SearchHit {
            kind: SearchKind::Project,
            id: project.id,
            title: project.title,
            subtitle: None,
            color: hex_color(&project.hex_color),
            task_done: false,
        });
    }

    for comment in result.comments.into_iter().take(MAX_COMMENTS) {
        hits.push(SearchHit {
            kind: SearchKind::Comment,
            id: comment.task_id,
            title: comment.content,
            subtitle: Some(comment.task_title),
            color: None,
            task_done: false,
        });
    }

    let filter = ListFilter {
        keyword: Some(keyword.to_string()),
        page: 1,
        page_size: QUERY_PAGE_SIZE,
        ..Default::default()
    };
    let labels = business_api::list_todo_labels(pool, &filter)
        .await
        .map_err(|error| error.to_string())?;
    for label in labels
        .into_iter()
        .filter(|label| matches_needle(&label.title, &needle))
        .take(MAX_LABELS)
    {
        hits.push(SearchHit {
            kind: SearchKind::Label,
            id: label.id,
            title: label.title,
            subtitle: None,
            color: hex_color(&label.hex_color),
            task_done: false,
        });
    }

    Ok(hits)
}
