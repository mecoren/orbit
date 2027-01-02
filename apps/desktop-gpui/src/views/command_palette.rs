//! 命令面板（Ctrl+P）：分组命令 + 模糊过滤 + 跨会话最近使用记忆。
//!
//! 口径：
//! 1. **命令是壳层动作**：切视图 / 切页签 / 新建任务或项目 / 打开各弹层 /
//!    切主题 / 直达设置分区，不在面板里复刻业务规则——选中一条就调用壳层
//!    已有方法。
//! 2. **过滤是纯函数**：命令名与关键词做大小写不敏感的子序列模糊匹配
//!    （前缀/词边界/连续命中加分，返回标签命中区间用于高亮）。
//! 3. **最近使用**记最近 5 条命令 id，执行即落盘 `settings.json`（跨会话）；
//!    载入时清洗未知/重复 id，最多保留 5 条。
//!
//! 快捷键分工与 Tauri 一致：Ctrl+P 开本面板，Ctrl+K 开全局搜索。

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Animation, ElementId};
use gpui_kit::{
    AnimationExt as _, AnyElement, ClickEvent, Context, Entity, EventEmitter, FocusHandle,
    Focusable, Role, ScrollHandle, SharedString, Subscription, Window, div, px,
};

use crate::theme::Palette;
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
    ReviewCenter,
    Triage,
    ViewList,
    ViewTable,
    ViewKanban,
    ViewCalendar,
    ViewMatrix,
    ViewLogbook,
    QuickViewMyDay,
    QuickViewToday,
    QuickViewWeek,
    QuickViewPlanned,
    QuickViewAll,
    QuickViewUndone,
    QuickViewDone,
    QuickViewFavorite,
    PageTodo,
    PageStats,
    PageTrash,
    PageSettings,
    PageAbout,
    ToggleTheme,
    ToggleSidebar,
    ToggleDetails,
    ToggleHideDone,
    ClearFilters,
    CycleDensity,
    ToggleReduceMotion,
    ToggleHelp,
    FocusSearch,
    Reload,
    NewProject,
    ToggleOnTop,
    SyncNow,
    SettingsAppearance,
    SettingsTodo,
    SettingsCalendar,
    SettingsSecurity,
    SettingsSync,
    SettingsBackup,
    SettingsShortcuts,
    SettingsTemplates,
    SettingsSyncConflicts,
    SettingsDiagnostics,
}

impl Command {
    /// 全部命令（分组顺序即展示顺序）。
    pub const ALL: [Command; 49] = [
        Command::NewTask,
        Command::NewProject,
        Command::PlanDay,
        Command::LabelManager,
        Command::SavedFilter,
        Command::WeeklyReview,
        Command::ReviewCenter,
        Command::Triage,
        Command::SyncNow,
        Command::ViewList,
        Command::ViewTable,
        Command::ViewKanban,
        Command::ViewCalendar,
        Command::ViewMatrix,
        Command::ViewLogbook,
        Command::QuickViewMyDay,
        Command::QuickViewToday,
        Command::QuickViewWeek,
        Command::QuickViewPlanned,
        Command::QuickViewAll,
        Command::QuickViewUndone,
        Command::QuickViewDone,
        Command::QuickViewFavorite,
        Command::PageTodo,
        Command::PageStats,
        Command::PageTrash,
        Command::PageSettings,
        Command::PageAbout,
        Command::ToggleTheme,
        Command::ToggleOnTop,
        Command::ToggleSidebar,
        Command::ToggleDetails,
        Command::ToggleHideDone,
        Command::ClearFilters,
        Command::CycleDensity,
        Command::ToggleReduceMotion,
        Command::ToggleHelp,
        Command::FocusSearch,
        Command::Reload,
        Command::SettingsAppearance,
        Command::SettingsTodo,
        Command::SettingsCalendar,
        Command::SettingsSecurity,
        Command::SettingsSync,
        Command::SettingsBackup,
        Command::SettingsShortcuts,
        Command::SettingsTemplates,
        Command::SettingsSyncConflicts,
        Command::SettingsDiagnostics,
    ];

    /// 稳定 id（最近使用记忆用）。
    pub fn id(self) -> &'static str {
        match self {
            Self::NewTask => "new_task",
            Self::PlanDay => "plan_day",
            Self::LabelManager => "label_manager",
            Self::SavedFilter => "saved_filter",
            Self::WeeklyReview => "weekly_review",
            Self::ReviewCenter => "review_center",
            Self::Triage => "triage",
            Self::ViewList => "view_list",
            Self::ViewTable => "view_table",
            Self::ViewKanban => "view_kanban",
            Self::ViewCalendar => "view_calendar",
            Self::ViewMatrix => "view_matrix",
            Self::ViewLogbook => "view_logbook",
            Self::QuickViewMyDay => "quick_view_my_day",
            Self::QuickViewToday => "quick_view_today",
            Self::QuickViewWeek => "quick_view_week",
            Self::QuickViewPlanned => "quick_view_planned",
            Self::QuickViewAll => "quick_view_all",
            Self::QuickViewUndone => "quick_view_undone",
            Self::QuickViewDone => "quick_view_done",
            Self::QuickViewFavorite => "quick_view_favorite",
            Self::PageTodo => "page_todo",
            Self::PageStats => "page_stats",
            Self::PageTrash => "page_trash",
            Self::PageSettings => "page_settings",
            Self::PageAbout => "page_about",
            Self::ToggleTheme => "toggle_theme",
            Self::ToggleSidebar => "toggle_sidebar",
            Self::ToggleDetails => "toggle_details",
            Self::ToggleHideDone => "toggle_hide_done",
            Self::ClearFilters => "clear_filters",
            Self::CycleDensity => "cycle_density",
            Self::ToggleReduceMotion => "toggle_reduce_motion",
            Self::ToggleHelp => "toggle_help",
            Self::FocusSearch => "focus_search",
            Self::Reload => "reload",
            Self::NewProject => "new_project",
            Self::ToggleOnTop => "toggle_on_top",
            Self::SyncNow => "sync_now",
            Self::SettingsAppearance => "settings_appearance",
            Self::SettingsTodo => "settings_todo",
            Self::SettingsCalendar => "settings_calendar",
            Self::SettingsSecurity => "settings_security",
            Self::SettingsSync => "settings_sync",
            Self::SettingsBackup => "settings_backup",
            Self::SettingsShortcuts => "settings_shortcuts",
            Self::SettingsTemplates => "settings_templates",
            Self::SettingsSyncConflicts => "settings_sync_conflicts",
            Self::SettingsDiagnostics => "settings_diagnostics",
        }
    }

    /// 由稳定 id 反查命令（最近使用记忆回载/清洗用）。
    pub fn from_id(id: &str) -> Option<Command> {
        Command::ALL.into_iter().find(|command| command.id() == id)
    }

    /// 分组标签。
    pub fn group(self) -> &'static str {
        match self {
            Self::NewTask
            | Self::NewProject
            | Self::PlanDay
            | Self::LabelManager
            | Self::SavedFilter
            | Self::WeeklyReview
            | Self::ReviewCenter
            | Self::Triage
            | Self::SyncNow => "动作",
            Self::ViewList
            | Self::ViewTable
            | Self::ViewKanban
            | Self::ViewCalendar
            | Self::ViewMatrix
            | Self::ViewLogbook
            | Self::QuickViewMyDay
            | Self::QuickViewToday
            | Self::QuickViewWeek
            | Self::QuickViewPlanned
            | Self::QuickViewAll
            | Self::QuickViewUndone
            | Self::QuickViewDone
            | Self::QuickViewFavorite => "视图",
            Self::PageTodo
            | Self::PageStats
            | Self::PageTrash
            | Self::PageSettings
            | Self::PageAbout => "页面",
            Self::ToggleTheme
            | Self::ToggleOnTop
            | Self::ToggleSidebar
            | Self::ToggleDetails
            | Self::ToggleHideDone
            | Self::ClearFilters
            | Self::CycleDensity
            | Self::ToggleReduceMotion
            | Self::ToggleHelp
            | Self::FocusSearch
            | Self::Reload => "设置与导航",
            Self::SettingsAppearance
            | Self::SettingsTodo
            | Self::SettingsCalendar
            | Self::SettingsSecurity
            | Self::SettingsSync
            | Self::SettingsBackup
            | Self::SettingsShortcuts
            | Self::SettingsTemplates
            | Self::SettingsSyncConflicts
            | Self::SettingsDiagnostics => "设置分区",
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
            Self::ReviewCenter => "打开回顾中心",
            Self::Triage => "分诊收件箱",
            Self::ViewList => "切换到列表视图",
            Self::ViewTable => "切换到表格视图",
            Self::ViewKanban => "切换到看板视图",
            Self::ViewCalendar => "切换到日历视图",
            Self::ViewMatrix => "切换到四象限",
            Self::ViewLogbook => "完成历史",
            Self::QuickViewMyDay => "我的一天",
            Self::QuickViewToday => "今天",
            Self::QuickViewWeek => "本周",
            Self::QuickViewPlanned => "计划内",
            Self::QuickViewAll => "全部任务",
            Self::QuickViewUndone => "未完成",
            Self::QuickViewDone => "已完成任务",
            Self::QuickViewFavorite => "收藏任务",
            Self::PageTodo => "打开待办",
            Self::PageStats => "打开统计",
            Self::PageTrash => "打开回收站",
            Self::PageSettings => "打开设置",
            Self::PageAbout => "打开关于",
            Self::ToggleTheme => "切换亮暗主题",
            Self::ToggleSidebar => "折叠 / 展开侧栏",
            Self::ToggleDetails => "显示 / 隐藏详情面板",
            Self::ToggleHideDone => "隐藏 / 显示已完成",
            Self::ClearFilters => "清除列表筛选",
            Self::CycleDensity => "切换界面密度",
            Self::ToggleReduceMotion => "切换减弱动态效果",
            Self::ToggleHelp => "快捷键面板",
            Self::FocusSearch => "聚焦搜索框",
            Self::Reload => "重新载入数据",
            Self::NewProject => "新建项目",
            Self::ToggleOnTop => "切换窗口置顶",
            Self::SyncNow => "立即云同步",
            Self::SettingsAppearance => "外观与主题设置",
            Self::SettingsTodo => "待办偏好设置",
            Self::SettingsCalendar => "日历设置",
            Self::SettingsSecurity => "安全与主密码",
            Self::SettingsSync => "云同步设置",
            Self::SettingsBackup => "备份与恢复",
            Self::SettingsShortcuts => "快捷键帮助",
            Self::SettingsTemplates => "任务模板设置",
            Self::SettingsSyncConflicts => "同步冲突记录",
            Self::SettingsDiagnostics => "诊断工具",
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
            Self::ReviewCenter => "review center project 回顾中心 项目回顾 回顾",
            Self::Triage => "triage inbox",
            Self::ViewList => "view list",
            Self::ViewTable => "view table",
            Self::ViewKanban => "view kanban board",
            Self::ViewCalendar => "view calendar",
            Self::ViewMatrix => "view matrix quadrant",
            Self::ViewLogbook => "logbook done history 完成历史 已完成 回顾",
            Self::QuickViewMyDay => "quick view my day 我的一天 快捷视图",
            Self::QuickViewToday => "quick view today 今天 快捷视图",
            Self::QuickViewWeek => "quick view week 本周 快捷视图",
            Self::QuickViewPlanned => "quick view planned 计划内 快捷视图",
            Self::QuickViewAll => "quick view all 全部任务 快捷视图",
            Self::QuickViewUndone => "quick view undone 未完成 快捷视图",
            Self::QuickViewDone => "quick view done completed 已完成 快捷视图",
            Self::QuickViewFavorite => "quick view favorite star 收藏 快捷视图",
            Self::PageTodo => "todo page",
            Self::PageStats => "stats statistics",
            Self::PageTrash => "trash page",
            Self::PageSettings => "settings page",
            Self::PageAbout => "about page 更新 版本 检查更新 重新启动 重启",
            Self::ToggleTheme => "theme light dark system",
            Self::ToggleSidebar => "sidebar toggle",
            Self::ToggleDetails => "details toggle panel",
            Self::ToggleHideDone => "hide done completed",
            Self::ClearFilters => "clear filters reset 清除 筛选 重置",
            Self::CycleDensity => "density compact standard spacious 密度 紧凑 标准 宽松",
            Self::ToggleReduceMotion => "reduce motion animation 减弱动态 动效 动画",
            Self::ToggleHelp => "shortcuts help panel keys 快捷键 帮助 面板",
            Self::FocusSearch => "search focus",
            Self::Reload => "reload refresh",
            Self::NewProject => "new project create project 项目",
            Self::ToggleOnTop => "pin always on top window 置顶",
            Self::SyncNow => "sync now cloud 同步",
            Self::SettingsAppearance => "settings appearance theme font 外观 主题 字体",
            Self::SettingsTodo => "settings todo preferences 待办 偏好",
            Self::SettingsCalendar => "settings calendar holiday 日历 节假日",
            Self::SettingsSecurity => "settings security master password 安全 主密码",
            Self::SettingsSync => "settings sync webdav s3 oss 同步 云端",
            Self::SettingsBackup => "settings backup restore 备份 恢复",
            Self::SettingsShortcuts => "settings shortcuts keys 快捷键",
            Self::SettingsTemplates => "settings templates template 模板 任务模板",
            Self::SettingsSyncConflicts => "settings sync conflicts conflict 冲突 同步冲突",
            Self::SettingsDiagnostics => "settings diagnostics logs 诊断 日志",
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

/// 模糊匹配结果：命中评分 + 标签上的命中字节区间（用于高亮）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzyMatch {
    pub score: i32,
    pub label_ranges: Vec<std::ops::Range<usize>>,
}

/// 大小写不敏感子序列匹配（字符级；返回评分与原文命中字节区间）。
fn match_subsequence(needle: &[char], text: &str) -> Option<(i32, Vec<std::ops::Range<usize>>)> {
    if needle.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut chars: Vec<(usize, usize, char)> = Vec::new();
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        let end = iter.peek().map(|(next, _)| *next).unwrap_or(text.len());
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        chars.push((start, end, lower));
    }
    let mut matched = 0usize;
    let mut score = 0i32;
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    let mut previous: Option<usize> = None;
    let mut first: Option<usize> = None;
    for (index, (start, end, ch)) in chars.iter().enumerate() {
        if needle.get(matched) != Some(ch) {
            continue;
        }
        if matched == 0 {
            first = Some(index);
        }
        let mut gain = 10;
        let boundary = index == 0
            || chars.get(index - 1).is_some_and(|(_, _, prev)| {
                prev.is_whitespace() || matches!(prev, '_' | '-' | '/')
            });
        if boundary {
            gain += 22;
        }
        if previous == Some(index.wrapping_sub(1)) && index > 0 {
            gain += 18;
        }
        score += gain;
        if let Some(last) = ranges.last_mut()
            && last.end == *start
        {
            last.end = *end;
        } else {
            ranges.push(*start..*end);
        }
        matched += 1;
        previous = Some(index);
        if matched == needle.len() {
            break;
        }
    }
    if matched != needle.len() {
        return None;
    }
    if first == Some(0) {
        score += 40;
    }
    if matched == chars.len() {
        score += 30;
    }
    if let (Some(first), Some(last)) = (first, previous) {
        let span = last - first + 1;
        score -= ((span.saturating_sub(matched)) as i32).min(20) * 2;
    }
    Some((score, ranges))
}

/// 纯函数：对命令名 + 关键词做子序列模糊匹配；标签命中优先于仅关键词命中。
pub fn fuzzy_match(needle: &str, label: &str, keywords: &str) -> Option<FuzzyMatch> {
    let needle: Vec<char> = needle.trim().chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Some(FuzzyMatch {
            score: 0,
            label_ranges: Vec::new(),
        });
    }
    if let Some((score, label_ranges)) = match_subsequence(&needle, label) {
        return Some(FuzzyMatch {
            score: 1000 + score,
            label_ranges,
        });
    }
    match_subsequence(&needle, keywords).map(|(score, _)| FuzzyMatch {
        score: 400 + score,
        label_ranges: Vec::new(),
    })
}

/// 过滤后的命令（含评分与标签命中区间）。
#[derive(Debug, Clone)]
pub struct FilteredCommand {
    pub command: Command,
    /// 命中前缀（命令名或关键词以关键词开头；仅排序/诊断用）。
    pub prefix_hit: bool,
    pub score: i32,
    pub label_ranges: Vec<std::ops::Range<usize>>,
}

/// 最近打开过的任务（命令面板「最近任务」组；会话级，最多 5 条）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentTask {
    pub id: i64,
    pub title: String,
}

/// 模糊匹配后的最近任务行（含标题命中区间）。
#[derive(Debug, Clone)]
pub struct RecentTaskMatch {
    pub task: RecentTask,
    pub score: i32,
    pub label_ranges: Vec<std::ops::Range<usize>>,
}

/// 面板结果行：最近任务在前，命令在后。
#[derive(Debug, Clone)]
pub enum PaletteRow {
    RecentTask(RecentTaskMatch),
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

    fn label_ranges(&self) -> &[std::ops::Range<usize>] {
        match self {
            Self::RecentTask(item) => &item.label_ranges,
            Self::Command(item) => &item.label_ranges,
        }
    }
}

/// 跨会话最近命令清洗：未知 id 丢弃、去重、最多 5 条、统一写规范 id。
pub fn sanitize_recent_commands(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let Some(command) = Command::from_id(id.trim()) else {
            continue;
        };
        let canonical = command.id().to_string();
        if !out.contains(&canonical) {
            out.push(canonical);
            if out.len() == 5 {
                break;
            }
        }
    }
    out
}

/// 纯函数：模糊过滤最近任务（空关键词保留原顺序；否则按评分降序，最多 5 条）。
pub fn filter_recent_tasks_scored(keyword: &str, tasks: &[RecentTask]) -> Vec<RecentTaskMatch> {
    let trimmed = keyword.trim();
    if trimmed.is_empty() {
        return tasks
            .iter()
            .take(5)
            .map(|task| RecentTaskMatch {
                task: task.clone(),
                score: 0,
                label_ranges: Vec::new(),
            })
            .collect();
    }
    let mut result: Vec<RecentTaskMatch> = tasks
        .iter()
        .filter_map(|task| {
            fuzzy_match(trimmed, &task.title, "").map(|matched| RecentTaskMatch {
                task: task.clone(),
                score: matched.score,
                label_ranges: matched.label_ranges,
            })
        })
        .collect();
    result.sort_by_key(|item| std::cmp::Reverse(item.score));
    result.truncate(5);
    result
}

/// 兼容入口：只返回任务本体（旧调用点/测试）。
pub fn filter_recent_tasks(keyword: &str, tasks: &[RecentTask]) -> Vec<RecentTask> {
    filter_recent_tasks_scored(keyword, tasks)
        .into_iter()
        .map(|item| item.task)
        .collect()
}

/// 纯函数：模糊过滤命令，并让「最近使用」在空关键词时优先。
///
/// 排序口径：关键词为空 → 最近使用的命令按 recency 排前，其余按原顺序；
/// 有关键词 → 按模糊评分降序（同分保持原顺序）。最近使用只在空关键词时
/// 参与排序，避免用户搜索时被历史顺序干扰。
pub fn filter_commands(keyword: &str, recent: &[&str]) -> Vec<FilteredCommand> {
    let trimmed = keyword.trim();
    if trimmed.is_empty() {
        let mut result: Vec<FilteredCommand> = Vec::new();
        for id in recent {
            if let Some(command) = Command::ALL.iter().find(|command| command.id() == *id) {
                result.push(FilteredCommand {
                    command: *command,
                    prefix_hit: true,
                    score: 0,
                    label_ranges: Vec::new(),
                });
            }
        }
        for command in Command::ALL {
            if !recent.contains(&command.id()) {
                result.push(FilteredCommand {
                    command,
                    prefix_hit: false,
                    score: 0,
                    label_ranges: Vec::new(),
                });
            }
        }
        return result;
    }

    let needle = trimmed.to_lowercase();
    let mut result: Vec<FilteredCommand> = Vec::new();
    for command in Command::ALL {
        let Some(matched) = fuzzy_match(trimmed, command.label(), command.keywords()) else {
            continue;
        };
        let prefix_hit = command.label().to_lowercase().starts_with(&needle)
            || command.keywords().to_lowercase().starts_with(&needle);
        result.push(FilteredCommand {
            command,
            prefix_hit,
            score: matched.score,
            label_ranges: matched.label_ranges,
        });
    }
    result.sort_by_key(|item| std::cmp::Reverse(item.score));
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
    /// 最近使用（最多 5 条；跨会话持久化到 settings.json，载入时清洗）。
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
    /// 视觉退场起点（非阻塞残影）：`open` 业务态已立即关闭，残影只播 120ms 淡出。
    leaving_at: Option<std::time::Instant>,
    /// 离场代次：窗内重开或再次关闭时递增，旧定时器据此自弃不误拆新会话。
    leave_seq: u64,
    /// 关闭瞬间的关键词与可见行快照：残影只画普通 div/文本，像素从关闭帧连续淡变。
    exit_keyword: String,
    exit_rows: Vec<ExitRowSnapshot>,
}

/// 退场残影的静态行快照（无回调、无 id 命中、无焦点）。
struct ExitRowSnapshot {
    group: Option<&'static str>,
    label: String,
    ranges: Vec<std::ops::Range<usize>>,
    highlighted: bool,
    shortcut: Option<&'static str>,
    is_task: bool,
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
            leaving_at: None,
            leave_seq: 0,
            exit_keyword: String::new(),
            exit_rows: Vec::new(),
        }
    }

    /// 注入本会话最近打开的任务（宿主维护；打开面板时刷新）。
    pub fn set_recent_tasks(&mut self, tasks: Vec<RecentTask>, cx: &mut Context<Self>) {
        self.recent_tasks = tasks;
        cx.notify();
    }

    /// 从 settings.json 注入跨会话最近命令（清洗未知/重复 id，最多 5 条）。
    pub fn set_recent_commands(&mut self, ids: &[String], cx: &mut Context<Self>) {
        self.recent = sanitize_recent_commands(ids)
            .iter()
            .filter_map(|id| Command::from_id(id))
            .map(|command| command.id())
            .collect();
        cx.notify();
    }

    /// 打开面板（清空关键词并聚焦输入框）。
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 先作废旧关闭定时器并摘残影：新会话从干净入场开始。
        self.leave_seq += 1;
        self.leaving_at = None;
        self.exit_rows.clear();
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
        self.interceptor = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            if !matches!(key, "escape" | "up" | "down" | "enter") {
                return;
            }
            let handled = this
                .update(&mut *cx, |this, cx| this.handle_key(key, window, cx))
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

    /// 测试用：暴露输入框实体（ui_behavior 以平台输入协议注入 IME 组合文本）。
    #[cfg(feature = "ui-test")]
    pub fn input_entity(&self) -> Entity<InputState> {
        self.input.clone()
    }

    /// 关闭面板：业务/焦点/快捷键立即恢复打开前状态（`is_open=false`、立即发
    /// `Closed` 归还根焦点、立即释放按键拦截器），仅视觉层保留 120ms 非阻塞
    /// 残影淡出。残影零交互实体、零监听、零遮罩命中，鼠标与滚轮立即穿透。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            if !crate::theme::reduced_motion() {
                self.exit_keyword = self.input.read(cx).value().to_string();
                self.exit_rows = self.capture_exit_rows(cx);
                self.leaving_at = Some(std::time::Instant::now());
            } else {
                self.leaving_at = None;
                self.exit_rows.clear();
            }
            self.leave_seq += 1;
            let seq = self.leave_seq;
            self.open = false;
            self.interceptor = None;
            // P-P2-25：最近任务由宿主每次打开注入，关闭即释放。
            self.recent_tasks.clear();
            self.cursor = 0;
            cx.emit(CommandEvent::Closed);
            if self.leaving_at.is_some() {
                let exit_dur = motion::EXIT;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(exit_dur).await;
                    this.update(cx, |this, cx| {
                        if this.leave_seq == seq && this.leaving_at.is_some() {
                            this.leaving_at = None;
                            this.exit_rows.clear();
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
            }
            cx.notify();
        }
    }

    /// 视觉残影是否还在场（测试与诊断用；不代表业务打开态）。
    pub fn is_leaving(&self) -> bool {
        self.leaving_at.is_some()
    }

    fn capture_exit_rows(&self, cx: &Context<Self>) -> Vec<ExitRowSnapshot> {
        let results = self.results(cx);
        let mut group_now = "";
        let mut out = Vec::new();
        for (index, item) in results.iter().take(8).enumerate() {
            let group = item.group();
            let header = if group != group_now {
                group_now = group;
                Some(group)
            } else {
                None
            };
            let (label, shortcut, is_task) = match item {
                PaletteRow::RecentTask(task) => (task.task.title.clone(), None, true),
                PaletteRow::Command(item) => (
                    item.command.label().to_string(),
                    item.command.shortcut(),
                    false,
                ),
            };
            out.push(ExitRowSnapshot {
                group: header,
                label,
                ranges: item.label_ranges().to_vec(),
                highlighted: index == self.cursor,
                shortcut,
                is_task,
            });
        }
        out
    }

    /// 当前过滤结果：最近任务（最多 5 条）在前，命令在后。
    fn results(&self, cx: &Context<Self>) -> Vec<PaletteRow> {
        let keyword = self.input.read(cx).value().to_string();
        let mut rows: Vec<PaletteRow> = filter_recent_tasks_scored(&keyword, &self.recent_tasks)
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

    /// 执行命令并记忆最近使用（跨会话落盘 settings.json）。
    fn execute(&mut self, command: Command, cx: &mut Context<Self>) {
        self.recent.retain(|id| *id != command.id());
        self.recent.insert(0, command.id());
        self.recent.truncate(5);
        let ids: Vec<String> = self.recent.iter().map(|id| (*id).to_string()).collect();
        let sanitized = sanitize_recent_commands(&ids);
        let mut settings = crate::settings::load();
        if settings.recent_commands != sanitized {
            settings.recent_commands = sanitized;
            crate::settings::save_debounced(&settings);
        }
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
    fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let results = self.results(cx);
        match key {
            // 焦点始终在输入框，j/k 会作为查询文本进入输入法；导航只认方向键，
            // 避免列表里出现永远触达不到的键位分支。
            "down" => {
                // R84：输入法组合期间方向键属于候选切换，不得移动命令高亮。
                if self.input.read(cx).is_composing() {
                    return false;
                }
                if !results.is_empty() {
                    self.cursor = (self.cursor + 1) % results.len();
                    self.scroll_to_cursor(&results);
                    cx.notify();
                }
                true
            }
            "up" => {
                if self.input.read(cx).is_composing() {
                    return false;
                }
                if !results.is_empty() {
                    self.cursor = (self.cursor + results.len() - 1) % results.len();
                    self.scroll_to_cursor(&results);
                    cx.notify();
                }
                true
            }
            "enter" => {
                // R83：输入法组合期间的回车属于候选提交（is_composing），不得执行当前高亮命令。
                if self.input.read(cx).is_composing() {
                    return false;
                }
                if let Some(item) = results.get(self.cursor) {
                    match item {
                        PaletteRow::Command(item) => self.execute(item.command, cx),
                        PaletteRow::RecentTask(task) => self.execute_task(task.task.id, cx),
                    }
                }
                true
            }
            "escape" => {
                // R84：输入法组合期间 Esc 先取消候选（unmark），不得关闭面板。
                if crate::ui::field::cancel_input_composition(&self.input, window, cx) {
                    return true;
                }
                self.close(cx);
                true
            }
            _ => false,
        }
    }
}

impl EventEmitter<CommandEvent> for CommandPalette {}

impl CommandPalette {
    /// 非阻塞退场残影：只含普通 div / 文本节点（无 id、occlude、监听器、焦点句柄、
    /// 滚动句柄或输入实体），命中测试完全不落在此层上。
    fn render_exit_ghost(&self, window: &mut Window, p: &Palette) -> AnyElement {
        let elapsed_ms = self
            .leaving_at
            .map(|at| at.elapsed().as_secs_f32() * 1000.)
            .unwrap_or(motion::OVERLAY_EXIT_MS as f32);
        let pose = motion::overlay_exit_pose(
            elapsed_ms,
            motion::ExitKind::Center,
            crate::theme::reduced_motion(),
        );
        if pose.done {
            return div().into_any_element();
        }
        window.request_animation_frame();

        let mut list = div()
            .flex()
            .flex_col()
            .max_h(px(RESULTS_MAX_HEIGHT))
            .overflow_hidden();
        for row in &self.exit_rows {
            if let Some(group) = row.group {
                list = list.child(
                    div()
                        .px(px(SPACE_LG))
                        .pt(px(SPACE_MD))
                        .pb(px(SPACE_SM))
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(group),
                );
            }
            let mut row_el = div()
                .relative()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .h(px(ITEM_HEIGHT))
                .px(px(SPACE_LG))
                .rounded(px(crate::theme::radius_control()))
                .when(row.highlighted, |style| style.bg(p.accent_soft()));
            if row.highlighted {
                row_el = row_el.child(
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
            row_el = row_el.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(if row.highlighted { p.accent } else { p.ink })
                    .child(widgets::highlighted_ranges(
                        &row.label,
                        &row.ranges,
                        if row.highlighted { p.accent } else { p.ink },
                        p.accent,
                        FONT_SM,
                        false,
                    )),
            );
            if row.is_task {
                row_el = row_el.child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child("任务"),
                );
            } else if let Some(shortcut) = row.shortcut {
                row_el = row_el.child(widgets::kbd(p, shortcut));
            }
            list = list.child(row_el);
        }
        if self.exit_rows.is_empty() {
            list = list.child(widgets::empty_state(
                p,
                widgets::icons::SEARCH,
                "没有匹配的命令",
                "试试输入动作、视图或设置名称",
            ));
        }

        let has_keyword = !self.exit_keyword.is_empty();
        let keyword_text = if has_keyword {
            self.exit_keyword.clone()
        } else {
            "输入命令或搜索…".to_string()
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(PANEL_TOP))
            .bg(p.scrim.opacity(pose.scrim))
            .child(
                div()
                    .w(px(PANEL_WIDTH))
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
                            .flex()
                            .items_center()
                            .gap(px(SPACE_MD))
                            .h(px(44.))
                            .px(px(SPACE_LG))
                            .border_b_1()
                            .border_color(p.stroke)
                            .child(widgets::icon(widgets::icons::SEARCH, 16., p.faint))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(if has_keyword { p.ink } else { p.faint })
                                    .child(keyword_text),
                            )
                            .child(widgets::kbd(p, "Esc")),
                    )
                    .child(list)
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
                    ),
            )
            .into_any_element()
    }
}

impl Render for CommandPalette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            if self.leaving_at.is_some() {
                let p = Palette::current(cx);
                return self.render_exit_ghost(window, &p);
            }
            return div().into_any_element();
        }
        let p = Palette::current(cx);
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
                PaletteRow::RecentTask(task) => {
                    ("最近任务", task.task.title.clone(), Some(task.task.id))
                }
                PaletteRow::Command(item) => {
                    (item.command.group(), item.command.label().to_string(), None)
                }
            };
            let ranges = item.label_ranges();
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
                .rounded(px(crate::theme::radius_control()))
                .cursor_pointer()
                .hover(|style| style.bg(p.hover))
                .when(highlighted, |row| {
                    // R79：选中行底色与左侧强调条随键盘上下移动 120ms 淡入（减弱动效 duration=0 直接落位）。
                    let fade_ms = motion::duration(std::time::Duration::from_millis(120));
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
                                    format!("command-item-hl-{index}-{}", self.cursor).into(),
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
                                    format!("command-item-bar-{index}-{}", self.cursor).into(),
                                ),
                                Animation::new(fade_ms),
                                |el, delta| el.opacity(delta),
                            ),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(if highlighted { p.accent } else { p.ink })
                        .child(widgets::highlighted_ranges(
                            &label,
                            ranges,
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
            list = list.child(widgets::empty_state(
                &p,
                widgets::icons::SEARCH,
                "没有匹配的命令",
                "试试输入动作、视图或设置名称",
            ));
        }

        // 输入行 + 结果
        div()
            .id("command-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：滚动事件不得穿透到背后列表。
            .occlude()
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
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .shadow(motion::popover_shadow(p.dark))
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .track_focus(&self.focus)
                    .focus_trap("command-palette", &self.focus)
                    .on_key_down(
                        cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                            if this.handle_key(event.keystroke.key.as_str(), window, cx) {
                                cx.stop_propagation();
                            }
                        }),
                    )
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
                        // R74：弹簧单次取用（线性时钟 + 闭包内 spring_progress）。
                        motion::spring_animation(motion::SPRING_MS),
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
