//! orbit Rune 桌面壳的库入口：模块导出 + 无头测试装配。
//!
//! 与 `apps/desktop-gpui/src/lib.rs` 同构：bin 只保留窗口装配，视图与状态放 lib，
//! 无头测试（`rune::Runtime`）直接驱动 `app::view`。

pub mod app;
pub mod logic;
pub mod service;
pub mod settings;
pub mod state;
pub mod theme;
pub mod ui;
pub mod views;

use rune::AppSpec;

use crate::state::State;

/// 桌面窗口装配（尺寸/最小尺寸/字体族与 GPUI 壳一致）。
pub fn desktop_spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some((900.0, 600.0)),
        families: (theme::FAMILY_UI, theme::FAMILY_MONO),
        setup: Some(state::setup),
        poll: Some(state::poll),
        on_key: Some(state::on_key),
        ..AppSpec::new("循迹", (1280.0, 832.0), State::default, app::view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn boot() -> Runtime<State> {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn shell_renders_titlebar_sidebar_statusbar_and_empty_list() {
        let rt = boot();
        assert!(rt.find("titlebar").is_some(), "titlebar");
        assert!(rt.find("sidebar").is_some(), "sidebar");
        assert!(rt.find("statusbar").is_some(), "statusbar");
        assert!(rt.find("todo-card").is_some(), "todo card");
        assert!(rt.find("todo-empty").is_some(), "empty state");
    }

    #[test]
    fn theme_toggle_cycles_system_light_dark() {
        let mut rt = boot();
        let start = rt.state.theme_mode;
        let (x, y) = rt.find("theme").expect("theme button");
        for _ in 0..3 {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
        }
        assert_eq!(rt.state.theme_mode, start);
        assert_eq!(rt.state.theme_mode.cycle().cycle().cycle(), start);
    }

    #[test]
    fn sidebar_navigation_switches_pages_and_rail_toggles() {
        let mut rt = boot();
        let (x, y) = rt.find("footer-settings").expect("settings row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.page, crate::state::Page::Settings);
        assert!(rt.find("settings-page").is_some());

        let (x, y) = rt.find("sidebar-toggle").expect("sidebar toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.sidebar_collapsed);
        assert!(rt.find("sidebar-rail").is_some());
    }

    #[test]
    fn quick_view_click_updates_state() {
        let mut rt = boot();
        let (x, y) = rt.find("quick-week").expect("week row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.quick, crate::state::QuickView::Week);
    }
}
