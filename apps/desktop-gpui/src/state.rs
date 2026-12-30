//! 桌面 UI 选中态与视图偏好（对齐 React 壳的 localStorage 键语义）。
//!
//! M2 先落「选中态四选一、五种视图、六种排序、偏好持久化」；筛选器/标签/
//! 保存筛选器在 M3/M4 扩展。所有键名与 `apps/desktop-tauri` 一致，双壳可读同一
//! 份语义（但存储介质是 GPUI 自己的 settings.json，见差异 D2）。

use crate::settings::Settings;

/// 待办模块强调色（Miuix UI 蓝 #3482FF；区别于全局 themeAccent）。
pub const TODO_ACCENT: u32 = 0x3482FF;
/// 优先级六档色（无→线灰、低→元信息灰、中→Miuix 主蓝、
/// 高→紫、紧急→橙、立即处理→红）。
///
/// 索引即优先级档位 0..=5；看板「按优先级」分组列头、优先级点、批量工具条共用。
pub const PRIORITY_COLOR: [u32; 6] = [0xDEE0E3, 0x8F959E, 0x3482FF, 0x7F3BF5, 0xDE7802, 0xD93025];
/// 优先级六档中文名（React `PRIORITY_LABELS`）。
pub const PRIORITY_LABELS: [&str; 6] = ["无", "低", "中", "高", "紧急", "立即处理"];
/// 状态三档色（pending/doing/done：Miuix 主蓝 / 橙标签 / 青深）。
pub const STATUS_COLOR: [u32; 3] = [0x3482FF, 0xDE7802, 0x00A28E];
/// 「我的一天」日出高亮色（飞书橙标签色）。
pub const MY_DAY_COLOR: u32 = 0xDE7802;
/// 项目/标签共用的 10 色预设（飞书三色品牌 + 标签色板扩展）。
pub const PRESET_10: [u32; 10] = [
    0x3370FF, 0x00A28E, 0x7F3BF5, 0xDE7802, 0xD93025, 0x00D6B9, 0x133C9A, 0x8F959E, 0x646A73,
    0x4E8CFF,
];

/// 侧栏快捷视图（顺序即展示顺序；「我的一天」置顶）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuickView {
    MyDay,
    #[default]
    All,
    Undone,
    Done,
    Today,
    Planned,
    Week,
    Favorite,
}

impl QuickView {
    pub const ALL: [QuickView; 8] = [
        QuickView::MyDay,
        QuickView::All,
        QuickView::Undone,
        QuickView::Done,
        QuickView::Today,
        QuickView::Planned,
        QuickView::Week,
        QuickView::Favorite,
    ];

    pub fn key(self) -> &'static str {
        match self {
            QuickView::MyDay => "my_day",
            QuickView::All => "all",
            QuickView::Undone => "undone",
            QuickView::Done => "done",
            QuickView::Today => "today",
            QuickView::Planned => "planned",
            QuickView::Week => "week",
            QuickView::Favorite => "favorite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            QuickView::MyDay => "我的一天",
            QuickView::All => "全部任务",
            QuickView::Undone => "未完成",
            QuickView::Done => "已完成",
            QuickView::Today => "今天",
            QuickView::Planned => "计划内",
            QuickView::Week => "近7天",
            QuickView::Favorite => "收藏",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            QuickView::MyDay => "icons/sunrise.svg",
            QuickView::All => "icons/list-todo.svg",
            QuickView::Undone => "icons/circle-dot.svg",
            QuickView::Done => "icons/circle-check-big.svg",
            QuickView::Today => "icons/calendar-days.svg",
            QuickView::Planned => "icons/calendar-clock.svg",
            QuickView::Week => "icons/calendar-range.svg",
            QuickView::Favorite => "icons/star.svg",
        }
    }

    pub fn color(self) -> u32 {
        let index = match self {
            QuickView::MyDay => 0,
            QuickView::All => 1,
            QuickView::Undone => 2,
            QuickView::Done => 3,
            QuickView::Today => 4,
            QuickView::Planned => 5,
            QuickView::Week => 6,
            QuickView::Favorite => 7,
        };
        crate::theme::quick_view_color_hex(index)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        QuickView::ALL.into_iter().find(|view| view.key() == key)
    }
}

/// 选中态四选一互斥：快捷视图 / 项目 / 未分组。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    QuickView(QuickView),
    Project(i64),
    Ungrouped,
}

impl Default for Selection {
    fn default() -> Self {
        Selection::QuickView(QuickView::All)
    }
}

impl Selection {
    pub fn quick_view(self) -> Option<QuickView> {
        match self {
            Selection::QuickView(view) => Some(view),
            _ => None,
        }
    }

    /// 退出前选中项的持久化键（`quick:<key>` / `project:<id>` / `ungrouped`）。
    pub fn key(self) -> String {
        match self {
            Selection::QuickView(view) => format!("quick:{}", view.key()),
            Selection::Project(id) => format!("project:{id}"),
            Selection::Ungrouped => "ungrouped".to_string(),
        }
    }

    /// 解析持久化键；无法识别返回 None（由调用方回落默认选中项）。
    pub fn from_key(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        if raw == "ungrouped" {
            return Some(Selection::Ungrouped);
        }
        if let Some(key) = raw.strip_prefix("quick:") {
            return QuickView::from_key(key).map(Selection::QuickView);
        }
        if let Some(id) = raw.strip_prefix("project:") {
            return id.parse::<i64>().ok().map(Selection::Project);
        }
        None
    }
}

/// 五种内容视图（工具栏单钮循环；M2 只落列表，其余在 M4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    List,
    Kanban,
    Calendar,
    Table,
    Matrix,
}

impl ViewMode {
    pub const ALL: [ViewMode; 5] = [
        ViewMode::List,
        ViewMode::Kanban,
        ViewMode::Calendar,
        ViewMode::Table,
        ViewMode::Matrix,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ViewMode::List => "list",
            ViewMode::Kanban => "kanban",
            ViewMode::Calendar => "calendar",
            ViewMode::Table => "table",
            ViewMode::Matrix => "matrix",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::List => "列表",
            ViewMode::Kanban => "看板",
            ViewMode::Calendar => "日历",
            ViewMode::Table => "表格",
            ViewMode::Matrix => "矩阵",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            ViewMode::List => "icons/list.svg",
            ViewMode::Kanban => "icons/columns-3.svg",
            ViewMode::Calendar => "icons/calendar.svg",
            ViewMode::Table => "icons/table.svg",
            ViewMode::Matrix => "icons/layout-grid.svg",
        }
    }

    pub fn from_key(key: &str) -> Self {
        ViewMode::ALL
            .into_iter()
            .find(|mode| mode.key() == key)
            .unwrap_or(ViewMode::List)
    }

    pub fn next(self) -> Self {
        let index = ViewMode::ALL
            .into_iter()
            .position(|mode| mode == self)
            .unwrap_or(0);
        ViewMode::ALL[(index + 1) % ViewMode::ALL.len()]
    }
}

/// 排序键（与 React `task-filters` 的 six 档一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Manual,
    Due,
    Start,
    Priority,
    Title,
    Created,
}

impl SortKey {
    pub const ALL: [SortKey; 6] = [
        SortKey::Manual,
        SortKey::Due,
        SortKey::Start,
        SortKey::Priority,
        SortKey::Title,
        SortKey::Created,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SortKey::Manual => "manual",
            SortKey::Due => "due",
            SortKey::Start => "start",
            SortKey::Priority => "priority",
            SortKey::Title => "title",
            SortKey::Created => "created",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Manual => "手动排序",
            SortKey::Due => "按截止日期",
            SortKey::Start => "按开始日期",
            SortKey::Priority => "按优先级",
            SortKey::Title => "按标题",
            SortKey::Created => "按创建时间",
        }
    }

    /// 各键的默认方向（React `BASE_SORT_DIR`）。
    pub fn default_dir(self) -> SortDir {
        match self {
            SortKey::Priority | SortKey::Created => SortDir::Desc,
            _ => SortDir::Asc,
        }
    }

    pub fn from_key(key: &str) -> Self {
        SortKey::ALL
            .into_iter()
            .find(|sort| sort.key() == key)
            .unwrap_or(SortKey::Manual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

impl SortDir {
    pub fn key(self) -> &'static str {
        match self {
            SortDir::Asc => "asc",
            SortDir::Desc => "desc",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "asc" => Some(SortDir::Asc),
            "desc" => Some(SortDir::Desc),
            _ => None,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            SortDir::Asc => SortDir::Desc,
            SortDir::Desc => SortDir::Asc,
        }
    }

    pub fn sign(self) -> i32 {
        match self {
            SortDir::Asc => 1,
            SortDir::Desc => -1,
        }
    }
}

/// UI 偏好（对应 `todo_view_mode` / `todo_sort_key` / `todo_sort_dir` /
/// `todo_hide_done` / `orbit.sidebar.manualCollapsed` 五个键，外加看板分组档
/// `todo_kanban_group`）。
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub view_mode: ViewMode,
    pub sort_key: SortKey,
    pub sort_dir: Option<SortDir>,
    pub hide_done: bool,
    pub sidebar_collapsed: Option<bool>,
    /// 看板分组维度（React 侧是组件 state，GPUI 单壳持久化更贴合
    /// 「关掉再开还是同一个分组」的使用预期）。
    pub kanban_group: crate::kanban_group::GroupBy,
    /// 侧栏展开宽度（150–320；None = 默认 184）。
    pub sidebar_width: Option<f32>,
    /// 「未分组」虚拟项的前驱项目 id（None = 最前）。
    pub ungrouped_after: Option<i64>,
    /// 表格列宽（项目/标签/开始/截止/时长；None = 默认常量）。
    pub table_column_widths: Option<Vec<f32>>,
    /// 表格列顺序（None = 默认顺序）。
    pub table_column_order: Option<Vec<String>>,
    /// 表格隐藏列（None = 全显示）。
    pub table_hidden_columns: Option<Vec<String>>,
    /// 退出前侧栏选中的位置（`Selection::key`；空串 = 未记录，默认「全部任务」）。
    pub last_selection: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            view_mode: ViewMode::List,
            sort_key: SortKey::Manual,
            sort_dir: None,
            hide_done: true,
            sidebar_collapsed: None,
            kanban_group: crate::kanban_group::GroupBy::Project,
            sidebar_width: None,
            ungrouped_after: None,
            table_column_widths: None,
            table_column_order: None,
            table_hidden_columns: None,
            last_selection: String::new(),
        }
    }
}

impl Prefs {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            view_mode: ViewMode::from_key(&settings.view_mode),
            sort_key: SortKey::from_key(&settings.sort_key),
            sort_dir: settings.sort_dir.as_deref().and_then(SortDir::from_key),
            hide_done: settings.hide_done,
            sidebar_collapsed: settings.sidebar_collapsed,
            kanban_group: crate::kanban_group::GroupBy::from_key(&settings.kanban_group),
            sidebar_width: settings.sidebar_width,
            ungrouped_after: settings.ungrouped_after,
            table_column_widths: settings.table_column_widths.clone(),
            table_column_order: settings.table_column_order.clone(),
            table_hidden_columns: settings.table_hidden_columns.clone(),
            last_selection: settings.last_selection.clone(),
        }
    }

    pub fn write_to(&self, settings: &mut Settings) {
        settings.view_mode = self.view_mode.key().to_string();
        settings.sort_key = self.sort_key.key().to_string();
        settings.sort_dir = self.sort_dir.map(|dir| dir.key().to_string());
        settings.hide_done = self.hide_done;
        settings.sidebar_collapsed = self.sidebar_collapsed;
        settings.kanban_group = self.kanban_group.key().to_string();
        settings.sidebar_width = self.sidebar_width;
        settings.ungrouped_after = self.ungrouped_after;
        settings.table_column_widths = self.table_column_widths.clone();
        settings.table_column_order = self.table_column_order.clone();
        settings.table_hidden_columns = self.table_hidden_columns.clone();
        settings.last_selection = self.last_selection.clone();
    }

    /// 持久化：只改偏好字段，保留外观字段。
    ///
    /// 走统一防抖写盘（250ms 合并；退出时 `flush_pending` 兜底），
    /// 拖拽列宽/切换视图这类高频动作不再每步同步序列化 + rename。
    pub fn save(&self) {
        let mut settings = crate::settings::load();
        self.write_to(&mut settings);
        crate::settings::save_debounced(&settings);
    }

    pub fn effective_sort_dir(&self) -> SortDir {
        self.sort_dir.unwrap_or_else(|| self.sort_key.default_dir())
    }

    /// 侧栏是否折叠（未手动设置时默认展开）。
    pub fn sidebar_is_collapsed(&self) -> bool {
        self.sidebar_collapsed.unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_view_keys_roundtrip() {
        for view in QuickView::ALL {
            assert_eq!(QuickView::from_key(view.key()), Some(view));
        }
    }

    #[test]
    fn selection_keys_roundtrip() {
        for view in QuickView::ALL {
            let selection = Selection::QuickView(view);
            assert_eq!(Selection::from_key(&selection.key()), Some(selection));
        }
        assert_eq!(
            Selection::from_key(&Selection::Project(42).key()),
            Some(Selection::Project(42))
        );
        assert_eq!(
            Selection::from_key(&Selection::Ungrouped.key()),
            Some(Selection::Ungrouped)
        );
        assert_eq!(Selection::from_key(""), None);
        assert_eq!(Selection::from_key("project:abc"), None);
    }

    #[test]
    fn last_selection_roundtrips_through_settings() {
        let mut settings = Settings::default();
        let prefs = Prefs {
            last_selection: Selection::Project(7).key(),
            ..Prefs::default()
        };
        prefs.write_to(&mut settings);
        let parsed = Prefs::from_settings(&settings);
        assert_eq!(parsed.last_selection, "project:7");
        assert_eq!(
            Selection::from_key(&parsed.last_selection),
            Some(Selection::Project(7))
        );
    }

    #[test]
    fn prefs_roundtrip_through_settings() {
        let mut settings = Settings::default();
        let prefs = Prefs {
            view_mode: ViewMode::Kanban,
            sort_key: SortKey::Due,
            sort_dir: Some(SortDir::Desc),
            hide_done: false,
            sidebar_collapsed: Some(true),
            ..Prefs::default()
        };
        prefs.write_to(&mut settings);
        let parsed = Prefs::from_settings(&settings);
        assert_eq!(parsed.view_mode, ViewMode::Kanban);
        assert_eq!(parsed.sort_key, SortKey::Due);
        assert_eq!(parsed.sort_dir, Some(SortDir::Desc));
        assert!(!parsed.hide_done);
        assert_eq!(parsed.sidebar_collapsed, Some(true));
    }

    #[test]
    fn default_dirs_match_react() {
        assert_eq!(SortKey::Due.default_dir(), SortDir::Asc);
        assert_eq!(SortKey::Priority.default_dir(), SortDir::Desc);
        assert_eq!(SortKey::Created.default_dir(), SortDir::Desc);
    }

    #[test]
    fn view_mode_cycles() {
        assert_eq!(ViewMode::List.next(), ViewMode::Kanban);
        assert_eq!(ViewMode::Matrix.next(), ViewMode::List);
    }
}

/// 时间戳移到当日 18:00（保留本地日期、替换时刻），对齐 Tauri `atViewDueHour`。
pub fn at_view_due_hour(ms: i64) -> i64 {
    use chrono::{Datelike as _, Local, TimeZone as _};
    let Some(local) = Local.timestamp_millis_opt(ms).single() else {
        return ms;
    };
    Local
        .with_ymd_and_hms(local.year(), local.month(), local.day(), 18, 0, 0)
        .earliest()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(ms)
}

/// 快速添加最终截止：NLP 显式值 > 手动选择 > 视图默认，按 `dismissed` 过滤取消项；
/// 返回（取消键用的原始值, 最终写入值）。今日/计划内/近7天视图内日期型截止
/// 统一归一到当日 18:00，仅 NLP 显式时刻（`parsed_has_time`）跳过归一。
pub fn resolve_quick_add_due(
    view: Option<QuickView>,
    parsed_due: Option<i64>,
    parsed_has_time: bool,
    manual_due: Option<i64>,
    view_due: Option<i64>,
    dismissed: &std::collections::HashSet<String>,
) -> Option<(i64, i64)> {
    let allowed = |due: i64| !dismissed.contains(&format!("due:{due}"));
    let parsed_due = parsed_due.filter(|due| allowed(*due));
    let manual_due = manual_due.filter(|due| allowed(*due));
    let view_due = view_due.filter(|due| allowed(*due));
    let raw = parsed_due.or(manual_due).or(view_due)?;
    let in_due_view = matches!(
        view,
        Some(QuickView::Today | QuickView::Planned | QuickView::Week)
    );
    let skip_view_hour = parsed_due.is_some() && parsed_has_time;
    let resolved = if in_due_view && !skip_view_hour {
        at_view_due_hour(raw)
    } else {
        raw
    };
    Some((raw, resolved))
}

/// 底部悬浮快速添加是否展开：悬停 / 有输入 / 已选日期或提醒等工具 / 聚焦 / 快捷弹层
/// 任一成立即展开，全不成立才允许回收（鼠标离开且空输入无焦点时收回 32×32 加号）。
pub fn quick_add_floating_expanded(
    hovered: bool,
    has_input: bool,
    has_tools: bool,
    focused: bool,
    popup_open: bool,
) -> bool {
    hovered || has_input || has_tools || focused || popup_open
}

/// 宽度过渡值 → 展开进度（0 = 收起 32，1 = 展开 400）。
/// 退化区间（expanded <= collapsed）直接返回终态 1，避免除零。
pub fn quick_add_reveal_progress(width: f32, collapsed: f32, expanded: f32) -> f32 {
    if expanded <= collapsed {
        return 1.;
    }
    ((width - collapsed) / (expanded - collapsed)).clamp(0., 1.)
}

/// 快捷视图新建默认值（截止 / 我的一天 / 收藏），对齐 Tauri
/// `shared/view-create-defaults.ts`：MyDay 只加标记；Today/Planned 落今天 18:00
/// （否则建完即从视图消失）；Week 落当周周五 18:00（周末落周日 18:00）；
/// Favorite 只加收藏标记。`now_ms` 为本机当前时刻。
pub fn quick_view_create_defaults(
    view: QuickView,
    now_ms: i64,
) -> (Option<i64>, Option<i64>, bool) {
    use chrono::{Datelike as _, Local, TimeZone as _};
    let day = 86_400_000;
    let midnight = crate::date_utils::start_of_day(now_ms);
    match view {
        QuickView::MyDay => (None, Some(midnight), false),
        QuickView::Today | QuickView::Planned => (Some(at_view_due_hour(midnight)), None, false),
        QuickView::Week => {
            let weekday = Local
                .timestamp_millis_opt(midnight)
                .single()
                .map(|dt| dt.weekday().num_days_from_monday())
                .unwrap_or(0);
            let offset = if weekday <= 4 { 4 } else { 6 };
            let day_ms = crate::date_utils::start_of_week(midnight) + offset as i64 * day;
            (Some(at_view_due_hour(day_ms)), None, false)
        }
        QuickView::Favorite => (None, None, true),
        _ => (None, None, false),
    }
}
