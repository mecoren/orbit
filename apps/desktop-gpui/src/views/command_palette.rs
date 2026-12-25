//! 命令面板（Ctrl+P）：分组命令 + 模糊过滤 + 最近使用记忆。
//!
//! 口径（与 React 版 cmdk 等价）：
//! 1. **命令是壳层动作**：切视图 / 切页签 / 新建任务 / 打开各弹层 / 切主题，
//!    不在面板里复刻业务规则——选中一条就调用壳层已有的方法。
//! 2. **过滤是纯函数**：命令名与关键词做大小写不敏感的子串匹配，命中位置用于
//!    前缀排序（先按「以关键词开头」，再按原顺序），不引入模糊匹配库。
//! 3. **最近使用**只记最近 5 条命令 id，存在面板内存里（会话级）；跨会话记忆
//!    要写 settings.json，属独立改动，先不做。
//!
//! 快捷键分工与 Tauri 一致：Ctrl+P 开本面板，Ctrl+K 开全局搜索。

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, ClickEvent, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Role, ScrollHandle, SharedString, Subscription, Window, div, px,
};

use crate::theme::{Palette, RADIUS_CARD};
use crate::ui::motion;
use crate::ui::tokens::*;
use crate::ui::widgets;

/// 面板宽度（规格 560）。
const PANEL_WIDTH: f32 = 560.;
/// 面板距窗口顶部。
const PANEL_TOP: f32 = 96.;
/// 结果区最大高度。
const RESULTS_MAX_HEIGHT: f32 = 380.;
/// 单行高度。
const ITEM_HEIGHT: f32 = 36.;

/// 一条命令。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    NewTask,
    PlanDay,
    LabelManager,
    SavedFilter,
    WeeklyReview,
    Triage,
    ViewList,
    ViewTable,
    ViewKanban,
    ViewCalendar,
    ViewMatrix,
    PageTodo,
    PageStats,
    PageTrash,
    PageSettings,
    PageAbout,
    ToggleTheme,
    ToggleSidebar,
    ToggleDetails,
    ToggleHideDone,
    CycleDensity,
    FocusSearch,
    Reload,
}

impl Command {
    /// 全部命令（分组顺序即展示顺序）。
    pub const ALL: [Command; 23] = [
        Command::NewTask,
        Command::PlanDay,
        Command::LabelManager,
        Command::SavedFilter,
        Command::WeeklyReview,
        Command::Triage,
        Command::ViewList,
        Command::ViewTable,
        Command::ViewKanban,
        Command::ViewCalendar,
        Command::ViewMatrix,
        Command::PageTodo,
        Command::PageStats,
        Command::PageTrash,
        Command::PageSettings,
        Command::PageAbout,
        Command::ToggleTheme,
        Command::ToggleSidebar,
        Command::ToggleDetails,
        Command::ToggleHideDone,
        Command::CycleDensity,
        Command::FocusSearch,
        Command::Reload,
    ];

    /// 稳定 id（最近使用记忆用）。
    pub fn id(self) -> &'static str {
        match self {
            Self::NewTask => "new_task",
            Self::PlanDay => "plan_day",
            Self::LabelManager => "label_manager",
            Self::SavedFilter => "saved_filter",
            Self::WeeklyReview => "weekly_review",
            Self::Triage => "triage",
            Self::ViewList => "view_list",
            Self::ViewTable => "view_table",
            Self::ViewKanban => "view_kanban",
            Self::ViewCalendar => "view_calendar",
            Self::ViewMatrix => "view_matrix",
            Self::PageTodo => "page_todo",
            Self::PageStats => "page_stats",
            Self::PageTrash => "page_trash",
            Self::PageSettings => "page_settings",
            Self::PageAbout => "page_about",
            Self::ToggleTheme => "toggle_theme",
            Self::ToggleSidebar => "toggle_sidebar",
            Self::ToggleDetails => "toggle_details",
            Self::ToggleHideDone => "toggle_hide_done",
            Self::CycleDensity => "cycle_density",
            Self::FocusSearch => "focus_search",
            Self::Reload => "reload",
        }
    }

    /// 分组标签。
    pub fn group(self) -> &'static str {
        match self {
            Self::NewTask
            | Self::PlanDay
            | Self::LabelManager
            | Self::SavedFilter
            | Self::WeeklyReview
            | Self::Triage => "动作",
            Self::ViewList
            | Self::ViewTable
            | Self::ViewKanban
            | Self::ViewCalendar
            | Self::ViewMatrix => "视图",
            Self::PageTodo
            | Self::PageStats
            | Self::PageTrash
            | Self::PageSettings
            | Self::PageAbout => "页面",
            Self::ToggleTheme
            | Self::ToggleSidebar
            | Self::ToggleDetails
            | Self::ToggleHideDone
            | Self::CycleDensity
            | Self::FocusSearch
            | Self::Reload => "设置与导航",
        }
    }

    /// 命令名（同时作为搜索文本）。
    pub fn label(self) -> &'static str {
        match self {
            Self::NewTask => "新建任务",
            Self::PlanDay => "规划今天",
            Self::LabelManager => "标签管理",
            Self::SavedFilter => "保存为筛选器",
            Self::WeeklyReview => "周回顾",
            Self::Triage => "分诊收件箱",
            Self::ViewList => "切换到列表视图",
            Self::ViewTable => "切换到表格视图",
            Self::ViewKanban => "切换到看板视图",
            Self::ViewCalendar => "切换到日历视图",
            Self::ViewMatrix => "切换到四象限",
            Self::PageTodo => "打开待办",
            Self::PageStats => "打开统计",
            Self::PageTrash => "打开回收站",
            Self::PageSettings => "打开设置",
            Self::PageAbout => "打开关于",
            Self::ToggleTheme => "切换亮暗主题",
            Self::ToggleSidebar => "折叠 / 展开侧栏",
            Self::ToggleDetails => "显示 / 隐藏详情面板",
            Self::ToggleHideDone => "隐藏 / 显示已完成",
            Self::CycleDensity => "切换界面密度",
            Self::FocusSearch => "聚焦搜索框",
            Self::Reload => "重新载入数据",
        }
    }

    /// 英文/别名检索词（Tauri `command-palette.tsx` 的 `value` 英文别名同口径）。
    pub fn keywords(self) -> &'static str {
        match self {
            Self::NewTask => "new task create",
            Self::PlanDay => "plan day schedule",
            Self::LabelManager => "label labels",
            Self::SavedFilter => "saved filter filters",
            Self::WeeklyReview => "weekly review",
            Self::Triage => "triage inbox",
            Self::ViewList => "view list",
            Self::ViewTable => "view table",
            Self::ViewKanban => "view kanban board",
            Self::ViewCalendar => "view calendar",
            Self::ViewMatrix => "view matrix quadrant",
            Self::PageTodo => "todo page",
            Self::PageStats => "stats statistics",
            Self::PageTrash => "trash page",
            Self::PageSettings => "settings page",
            Self::PageAbout => "about page",
            Self::ToggleTheme => "theme light dark system",
            Self::ToggleSidebar => "sidebar toggle",
            Self::ToggleDetails => "details toggle panel",
            Self::ToggleHideDone => "hide done completed",
            Self::CycleDensity => "density compact standard spacious 密度 紧凑 标准 宽松",
            Self::FocusSearch => "search focus",
            Self::Reload => "reload refresh",
        }
    }

    /// 快捷键提示。
    pub fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::NewTask => Some("Ctrl+N"),
            Self::FocusSearch => Some("Ctrl+F"),
            Self::Reload => Some("Ctrl+R"),
            Self::PageSettings => Some("Ctrl+,"),
            _ => None,
        }
    }
}

/// 过滤后的命令（含是否命中最近使用）。
#[derive(Debug, Clone, Copy)]
pub struct FilteredCommand {
    pub command: Command,
    /// 命中前缀（关键词是命令名前缀时为 true，排序更靠前）。
    pub prefix_hit: bool,
}

/// 最近打开过的任务（命令面板「最近任务」组；会话级，最多 5 条）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentTask {
    pub id: i64,
    pub title: String,
}

/// 面板结果行：最近任务在前，命令在后。
#[derive(Debug, Clone)]
pub enum PaletteRow {
    RecentTask(RecentTask),
    Command(FilteredCommand),
}

impl PaletteRow {
    /// 分组名（渲染分组头与键盘滚动定位共用同一口径）。
    fn group(&self) -> &'static str {
        match self {
            Self::RecentTask(_) => "最近任务",
            Self::Command(item) => item.command.group(),
        }
    }
}

/// 纯函数：过滤最近任务（空关键词全部保留；否则标题子串命中）。
pub fn filter_recent_tasks(keyword: &str, tasks: &[RecentTask]) -> Vec<RecentTask> {
    let needle = keyword.trim().to_lowercase();
    tasks
        .iter()
        .filter(|task| needle.is_empty() || task.title.to_lowercase().contains(&needle))
        .take(5)
        .cloned()
        .collect()
}

/// 纯函数：按关键词过滤命令，并让「最近使用」优先。
///
/// 排序口径：关键词为空 → 最近使用的命令按 recency 排前，其余按原顺序；
/// 有关键词 → 先按前缀命中，再按原顺序。最近使用只在空关键词时参与排序，
/// 避免用户搜索时被历史顺序干扰。
pub fn filter_commands(keyword: &str, recent: &[&str]) -> Vec<FilteredCommand> {
    let needle = keyword.trim().to_lowercase();
    if needle.is_empty() {
        let mut result: Vec<FilteredCommand> = Vec::new();
        for id in recent {
            if let Some(command) = Command::ALL.iter().find(|command| command.id() == *id) {
                result.push(FilteredCommand {
                    command: *command,
                    prefix_hit: true,
                });
            }
        }
        for command in Command::ALL {
            if !recent.contains(&command.id()) {
                result.push(FilteredCommand {
                    command,
                    prefix_hit: false,
                });
            }
        }
        return result;
    }

    let mut result: Vec<FilteredCommand> = Vec::new();
    for command in Command::ALL {
        let label = command.label().to_lowercase();
        let keywords = command.keywords().to_lowercase();
        let label_hit = label.find(&needle);
        let keyword_hit = keywords.find(&needle);
        if label_hit.is_some() || keyword_hit.is_some() {
            let prefix_hit = label_hit == Some(0) || keyword_hit == Some(0);
            result.push(FilteredCommand {
                command,
                prefix_hit,
            });
        }
    }
    // 稳定排序：前缀命中优先，其余保持原顺序。
    result.sort_by_key(|item| !item.prefix_hit);
    result
}

/// 命令面板对壳层的事件。
#[derive(Debug, Clone)]
pub enum CommandEvent {
    /// 用户选中一条命令（面板已自行关闭）。
    Execute(Command),
    /// 用户选中一条最近任务（面板已自行关闭）。
    OpenTask(i64),
    /// 面板已关闭。
    Closed,
}

/// 命令面板。
pub struct CommandPalette {
    open: bool,
    focus: FocusHandle,
    input: Entity<InputState>,
    /// 最近使用（会话级，最多 5 条）。
    recent: Vec<&'static str>,
    /// 最近打开的任务（会话级，最多 5 条；宿主在打开面板前注入）。
    recent_tasks: Vec<RecentTask>,
    /// 当前高亮项（键盘上下移动）。
    cursor: usize,
    /// 结果区滚动句柄：↑↓ 移动高亮时必须把高亮行滚入可视区
    /// （Argus 列表惯例 `scroll_to_item`；否则超出可视区后高亮"消失"）。
    scroll: ScrollHandle,
    /// 打开期间的 App 级按键拦截器（Input 自带 ↑↓/Enter/Esc 键绑定，
    /// 焦点在输入框时根节点 on_key_down 收不到这些键，与 SearchOverlay 同口径）。
    interceptor: Option<Subscription>,
}

impl CommandPalette {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("输入命令或搜索…"));
        Self {
            open: false,
            focus: cx.focus_handle(),
            input,
            recent: Vec::new(),
            recent_tasks: Vec::new(),
            cursor: 0,
            scroll: ScrollHandle::new(),
            interceptor: None,
        }
    }

    /// 注入本会话最近打开的任务（宿主维护；打开面板时刷新）。
    pub fn set_recent_tasks(&mut self, tasks: Vec<RecentTask>, cx: &mut Context<Self>) {
        self.recent_tasks = tasks;
        cx.notify();
    }

    /// 打开面板（清空关键词并聚焦输入框）。
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.cursor = 0;
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        // 焦点必须落在真实输入框上（否则键入字符到不了 InputState）；
        // ↑↓/Enter/Esc 由 App 级拦截器先于 Input 键绑定处理（与 SearchOverlay 同口径），
        // 卡片根节点仍保留 on_key_down 兜底。
        let handle = self.input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.install_interceptor(cx);
        cx.notify();
    }

    /// 打开期间注册按键拦截器：焦点在输入框时也由面板接管导航键。
    fn install_interceptor(&mut self, cx: &mut Context<Self>) {
        if self.interceptor.is_some() {
            return;
        }
        let this = cx.weak_entity();
        self.interceptor = Some(cx.intercept_keystrokes(move |event, _window, cx| {
            let key = event.keystroke.key.as_str();
            if !matches!(key, "escape" | "up" | "down" | "enter") {
                return;
            }
            let handled = this
                .update(&mut *cx, |this, cx| this.handle_key(key, cx))
                .unwrap_or(false);
            if handled {
                cx.stop_propagation();
            }
        }));
    }

    /// 是否处于打开态（壳层据此遮蔽全局快捷键，避免叠出其他弹层）。
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// 关闭面板。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.interceptor = None;
            // P-P2-25：最近任务由宿主每次打开注入，关闭即释放。
            self.recent_tasks.clear();
            self.cursor = 0;
            cx.emit(CommandEvent::Closed);
            cx.notify();
        }
    }

    /// 当前过滤结果：最近任务（最多 5 条）在前，命令在后。
    fn results(&self, cx: &Context<Self>) -> Vec<PaletteRow> {
        let keyword = self.input.read(cx).value().to_string();
        let mut rows: Vec<PaletteRow> = filter_recent_tasks(&keyword, &self.recent_tasks)
            .into_iter()
            .map(PaletteRow::RecentTask)
            .collect();
        rows.extend(
            filter_commands(&keyword, &self.recent)
                .into_iter()
                .map(PaletteRow::Command),
        );
        rows
    }

    /// 执行命令并记忆最近使用。
    fn execute(&mut self, command: Command, cx: &mut Context<Self>) {
        self.recent.retain(|id| *id != command.id());
        self.recent.insert(0, command.id());
        self.recent.truncate(5);
        // 走统一关闭路径（发 Closed），宿主据此把焦点还给根节点；否则执行
        // 不接管焦点的命令后根级快捷键全部失联。
        self.close(cx);
        cx.emit(CommandEvent::Execute(command));
        cx.notify();
    }

    /// 打开最近任务（宿主负责打开详情；面板先关闭并归还焦点）。
    fn execute_task(&mut self, task_id: i64, cx: &mut Context<Self>) {
        self.close(cx);
        cx.emit(CommandEvent::OpenTask(task_id));
        cx.notify();
    }

    /// 把当前高亮行滚入可视区。
    ///
    /// `ScrollHandle::scroll_to_item` 的索引是**滚动容器直接子元素**序号，
    /// 结果列表里夹着分组头，故先按分组名变化累加子元素下标。
    fn scroll_to_cursor(&self, results: &[PaletteRow]) {
        let mut child = 0;
        let mut group = "";
        for (index, item) in results.iter().enumerate() {
            let item_group = item.group();
            if item_group != group {
                group = item_group;
                child += 1; // 分组头占一个子元素位
            }
            if index == self.cursor {
                self.scroll.scroll_to_item(child);
                return;
            }
            child += 1;
        }
    }

    /// 键盘：上下移动高亮、回车执行、Esc 关闭。
    fn handle_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let results = self.results(cx);
        match key {
            // 焦点始终在输入框，j/k 会作为查询文本进入输入法；导航只认方向键，
            // 避免列表里出现永远触达不到的键位分支。
            "down" => {
                if !results.is_empty() {
                    self.cursor = (self.cursor + 1) % results.len();
                    self.scroll_to_cursor(&results);
                    cx.notify();
                }
                true
            }
            "up" => {
                if !results.is_empty() {
                    self.cursor = (self.cursor + results.len() - 1) % results.len();
                    self.scroll_to_cursor(&results);
                    cx.notify();
                }
                true
            }
            "enter" => {
                if let Some(item) = results.get(self.cursor) {
                    match item {
                        PaletteRow::Command(item) => self.execute(item.command, cx),
                        PaletteRow::RecentTask(task) => self.execute_task(task.id, cx),
                    }
                }
                true
            }
            "escape" => {
                self.close(cx);
                true
            }
            _ => false,
        }
    }
}

impl EventEmitter<CommandEvent> for CommandPalette {}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);
        let keyword = self.input.read(cx).value().trim().to_string();
        let results = self.results(cx);
        if self.cursor >= results.len() {
            self.cursor = results.len().saturating_sub(1);
        }

        let mut list = div()
            .id("command-results")
            .max_h(px(RESULTS_MAX_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let mut current_group = "";
        for (index, item) in results.iter().enumerate() {
            // 行标题/副标题/点击动作按行类型分派；分组头只在组名变化时插入。
            let (group, label, task_id) = match item {
                PaletteRow::RecentTask(task) => ("最近任务", task.title.clone(), Some(task.id)),
                PaletteRow::Command(item) => {
                    (item.command.group(), item.command.label().to_string(), None)
                }
            };
            if group != current_group {
                current_group = group;
                list = list.child(
                    div()
                        .px(px(SPACE_LG))
                        .pt(px(SPACE_MD))
                        .pb(px(SPACE_SM))
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(current_group),
                );
            }
            let highlighted = index == self.cursor;
            let mut row = div()
                .id(("command-item", index))
                .relative()
                .role(Role::MenuItem)
                .aria_label(SharedString::from(label.clone()))
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .h(px(ITEM_HEIGHT))
                .px(px(SPACE_LG))
                .rounded(px(RADIUS))
                .cursor_pointer()
                .when(highlighted, |style| style.bg(p.accent_soft()))
                .hover(|style| style.bg(p.hover))
                .when(highlighted, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(SPACE_MD))
                            .bottom(px(SPACE_MD))
                            .w(px(SPACE_XXS))
                            .rounded(px(RADIUS_PILL))
                            .bg(p.accent),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(if highlighted { p.accent } else { p.ink })
                        .child(widgets::highlighted_text(
                            &label,
                            &keyword,
                            if highlighted { p.accent } else { p.ink },
                            p.accent,
                            FONT_SM,
                            false,
                        )),
                );
            if let Some(task_id) = task_id {
                row = row
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child("任务"),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.execute_task(task_id, cx)
                    }));
            } else if let PaletteRow::Command(item) = item {
                let command = item.command;
                row = row
                    .when_some(command.shortcut(), |style, shortcut| {
                        style.child(widgets::kbd(&p, shortcut))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.execute(command, cx)
                    }));
            }
            list = list.child(row);
        }
        if results.is_empty() {
            list = list.child(
                div()
                    .py(px(SPACE_XXL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child("没有匹配的命令"),
            );
        }

        // 输入行 + 结果
        div()
            .id("command-overlay")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(PANEL_TOP))
            .bg(p.scrim)
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx)))
            .child(
                div()
                    .id("command-panel")
                    .role(Role::Dialog)
                    .aria_label("命令面板")
                    .w(px(PANEL_WIDTH))
                    .flex()
                    .flex_col()
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .track_focus(&self.focus)
                    .focus_trap("command-palette", &self.focus)
                    .on_key_down(cx.listener(
                        |this, event: &gpui_kit::KeyDownEvent, _window, cx| {
                            if this.handle_key(event.keystroke.key.as_str(), cx) {
                                cx.stop_propagation();
                            }
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_MD))
                            .h(px(44.))
                            .px(px(SPACE_LG))
                            .border_b_1()
                            .border_color(p.stroke)
                            .child(widgets::icon(widgets::icons::SEARCH, 16., p.faint))
                            .child(
                                div().flex_1().min_w_0().child(
                                    crate::ui::field::input(&self.input)
                                        .appearance(false)
                                        .bordered(false)
                                        .accessibility_id("command-palette-input")
                                        .aria_label("命令面板输入"),
                                ),
                            )
                            .child(widgets::kbd(&p, "Esc")),
                    )
                    .child(crate::ui::scrollbar::scrolled(
                        &self.scroll,
                        crate::ui::smooth_scroll::glide_key("command-palette"),
                        p.dark,
                        cx.entity().entity_id(),
                        "command-palette-scrollbar",
                        list,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_LG))
                            .h(px(30.))
                            .px(px(SPACE_LG))
                            .border_t_1()
                            .border_color(p.stroke)
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child("↑↓ 选择")
                            .child("Enter 执行")
                            .child("Esc 关闭"),
                    )
                    .with_animation(
                        "command-panel-enter",
                        Animation::new(motion::duration(std::time::Duration::from_millis(
                            motion::SPRING_MS,
                        )))
                        .with_easing(motion::spring_ease()),
                        |panel, delta| {
                            let progress = motion::spring_progress(delta);
                            panel
                                .opacity(0.35 + 0.65 * progress)
                                .top(px((1. - progress) * 8.))
                        },
                    ),
            )
            .into_any_element()
    }
}

impl CommandPalette {
    /// 输入变化后把高亮复位到第一条，避免「搜索后高亮停在不存在的位置」。
    pub fn install_input_subscription(&mut self, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe(&self.input, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.cursor = 0;
                cx.notify();
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_keyword_lists_all_commands() {
        let result = filter_commands("", &[]);
        assert_eq!(result.len(), Command::ALL.len());
        assert_eq!(result[0].command, Command::NewTask);
    }

    #[test]
    fn recent_commands_come_first_when_keyword_empty() {
        let result = filter_commands("", &["triage", "new_task"]);
        assert_eq!(result[0].command, Command::Triage);
        assert_eq!(result[1].command, Command::NewTask);
        // 其余命令不重复出现。
        let triage_count = result
            .iter()
            .filter(|item| item.command == Command::Triage)
            .count();
        assert_eq!(triage_count, 1);
    }

    #[test]
    fn keyword_filters_and_ranks_prefix_hits_first() {
        let result = filter_commands("视图", &[]);
        assert!(!result.is_empty());
        // 「切换到…视图」都以「切换」开头，故都不是前缀命中；
        // 但每条都应包含关键词。
        for item in &result {
            assert!(item.command.label().contains("视图"));
        }
    }

    #[test]
    fn keyword_is_case_insensitive_for_ascii_and_matches_english_aliases() {
        // Tauri 命令面板的英文别名（new task / theme / kanban ...）同口径命中；
        // 快捷键提示不在检索文本内，保持不命中。
        assert!(filter_commands("CTRL", &[]).is_empty());
        assert!(!filter_commands("新建", &[]).is_empty());
        assert_eq!(
            filter_commands("new task", &[])[0].command,
            Command::NewTask
        );
        assert_eq!(
            filter_commands("theme", &[])[0].command,
            Command::ToggleTheme
        );
        assert!(
            filter_commands("kanban", &[])
                .iter()
                .any(|item| item.command == Command::ViewKanban)
        );
        assert!(
            filter_commands("dark", &[])
                .iter()
                .any(|item| item.command == Command::ToggleTheme)
        );
    }

    #[test]
    fn unknown_keyword_returns_empty() {
        assert!(filter_commands("zzzzzz", &[]).is_empty());
    }

    #[test]
    fn every_command_has_unique_id() {
        let mut ids: Vec<&str> = Command::ALL.iter().map(|c| c.id()).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count, "命令 id 必须唯一");
    }

    #[test]
    fn every_command_has_group_and_label() {
        for command in Command::ALL {
            assert!(!command.group().is_empty());
            assert!(!command.label().is_empty());
        }
    }
}
