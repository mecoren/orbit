//! UI 状态：主题档、当前页面、侧栏/视图模式。
//!
//! 业务数据（任务/项目/标签）不放这里——它们由 `service` 装载、页面按需读取；
//! 这里只保存跨帧需要保留的交互状态（与 GPUI `state.rs` 同口径）。

use crate::theme::{self, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

impl ThemeMode {
    /// 三态循环：跟随系统 → 浅色 → 深色 → 跟随系统。
    pub fn cycle(self) -> Self {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "跟随系统",
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
        }
    }

    pub fn resolve(self, system_dark: bool) -> bool {
        match self {
            ThemeMode::System => system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Todo,
    Stats,
    Trash,
    Settings,
    About,
}

/// 侧栏快捷视图（与 GPUI `QuickView` 同序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickView {
    MyDay,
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

    pub fn label(self) -> &'static str {
        match self {
            QuickView::MyDay => "我的一天",
            QuickView::All => "全部任务",
            QuickView::Undone => "未完成",
            QuickView::Done => "已完成",
            QuickView::Today => "今天",
            QuickView::Planned => "计划内",
            QuickView::Week => "近 7 天",
            QuickView::Favorite => "收藏",
        }
    }
}

pub struct State {
    pub theme_mode: ThemeMode,
    pub page: Page,
    pub quick: QuickView,
    pub sidebar_collapsed: bool,
    /// 最近一次渲染用的亮暗判定（标题栏主题按钮显示三态图标用）。
    pub system_dark: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            page: Page::Todo,
            quick: QuickView::Today,
            sidebar_collapsed: false,
            system_dark: false,
        }
    }
}

impl State {
    pub fn palette(&self) -> Palette {
        theme::Palette::of(self.theme_mode.resolve(self.system_dark))
    }
}
