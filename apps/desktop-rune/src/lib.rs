//! orbit Rune 桌面壳的库入口：模块导出 + 无头测试装配。
//!
//! 与 `apps/desktop-gpui/src/lib.rs` 同构：bin 只保留窗口装配，视图与状态放 lib，
//! 无头测试（`rune::Runtime`）直接驱动 `app::view`。

pub mod app;
pub mod logic;
pub mod lunar;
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

    /// 多选批量、右键菜单与 toast：真实任务行上手势/菜单/提示均可触发。
    #[test]
    fn multi_select_context_menu_and_toast() {
        use orbit_core::db::{lifecycle, pool::init_pool_unencrypted};
        use orbit_core::models::business::TodoTaskCreateInput;

        let dir = std::env::temp_dir().join(format!("orbit-rune-multi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let tokio_rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        let pool = tokio_rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let task = tokio_rt
            .block_on(orbit_core::api::business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "批量操作".to_string(),
                    ..Default::default()
                },
            ))
            .expect("task");
        let snapshot = tokio_rt
            .block_on(crate::service::load_snapshot(&pool))
            .expect("snapshot");

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.multi_mode = true;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find(&format!("task-{}", task.id)).expect("task row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.multi.contains(&task.id), "row toggles multi");
        assert!(rt.find("batch-complete").is_some(), "batch bar");
        assert!(rt.find("batch-delete").is_some(), "batch delete");

        rt.update(|s, _| s.multi_mode = false);
        rt.frame(0.0);
        let (x, y) = rt.find(&format!("task-{}", task.id)).expect("task row");
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        rt.frame(0.0);
        assert!(rt.popup_menu().is_some(), "context menu requested");

        rt.update(|s, _| {
            s.toast = Some(("提醒：批量操作".to_string(), Some(task.id)));
            s.toast_until = 1000.0;
        });
        rt.frame(0.0);
        assert!(rt.find("toast").is_some(), "toast rendered");

        tokio_rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 视图增强：看板分组循环、表格排序、日历四档、统计热力图。
    #[test]
    fn view_enhancements_are_interactive() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.view_mode = crate::state::ViewMode::Board;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("board-group").expect("board group");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.board_group, crate::state::BoardGroup::Label);

        rt.update(|s, _| s.view_mode = crate::state::ViewMode::Table);
        rt.frame(0.0);
        let (x, y) = rt.find("table-sort-due").expect("due sort");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.table_sort, crate::state::TableSort::Due);

        rt.update(|s, _| {
            s.view_mode = crate::state::ViewMode::Calendar;
            s.calendar_mode = crate::state::CalendarMode::Month;
        });
        rt.frame(0.0);
        let (x, y) = rt.find("cal-mode-周").expect("week mode");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.calendar_mode, crate::state::CalendarMode::Week);

        rt.update(|s, _| s.page = crate::state::Page::Stats);
        rt.frame(0.0);
        assert!(rt.find("stats-heatmap").is_some());
        assert!(rt.find("stats-priority").is_some());
    }

    /// 全局搜索面板：查询有结果时渲染分组卡；命令面板动作集扩容。
    #[test]
    fn global_search_panel_renders_and_commands_expand() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.search = rune::TextEdit::new("周报");
        state.search_open = true;
        state.search_results = Some(Default::default());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("search-card").is_some(), "search card");
        assert!(rt.find("search-scrim").is_some(), "scrim");
        assert_eq!(crate::state::COMMANDS.len(), 21);
        assert!(rt.state.palette_rows().len() <= 21);
    }

    /// 设置页 11 分区：每区都能渲染出各自的控件（不允许空壳）。
    #[test]
    fn settings_sections_render_real_controls() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-settings-ui-{}", std::process::id()));
        let expected: [(u8, &str); 11] = [
            (0, "theme-segment"),
            (1, "retention-segment"),
            (2, "week-start-segment"),
            (3, "digest-hour-segment"),
            (4, "sync-proto-segment"),
            (5, "backup-list"),
            (6, "template-list"),
            (7, "setting-命令面板"),
            (8, "setting-数据库体积"),
            (9, "setting-数据库加密"),
            (10, "setting-版本"),
        ];
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        for (section, key) in expected {
            rt.update(|s, _| s.settings_section = section);
            rt.frame(0.0);
            assert!(rt.find("settings-page").is_some(), "section {section}");
            assert!(rt.find(key).is_some(), "section {section}: {key}");
        }
    }

    /// 详情面板：真实库写入标签/子任务/评论/提醒后，六个分区全部渲染。
    #[test]
    fn detail_panel_renders_all_sections() {
        use orbit_core::db::{lifecycle, pool::init_pool_unencrypted};
        use orbit_core::models::business::TodoTaskCreateInput;

        let dir = std::env::temp_dir().join(format!("orbit-rune-detail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let tokio_rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        let pool = tokio_rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let task = tokio_rt
            .block_on(orbit_core::api::business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "详情渲染".to_string(),
                    ..Default::default()
                },
            ))
            .expect("task");
        let label = tokio_rt
            .block_on(crate::service::create_label(
                &pool,
                "工作".to_string(),
                Some("#3b82f6".to_string()),
            ))
            .expect("label");
        tokio_rt
            .block_on(crate::service::toggle_task_label(
                &pool, task.id, label, false,
            ))
            .expect("attach");
        tokio_rt
            .block_on(crate::service::create_subtask(
                &pool,
                task.id,
                "子任务".to_string(),
            ))
            .expect("subtask");
        tokio_rt
            .block_on(crate::service::create_comment(
                &pool,
                task.id,
                "评论".to_string(),
            ))
            .expect("comment");
        tokio_rt
            .block_on(crate::service::create_reminder(
                &pool,
                task.id,
                crate::logic::local_today_zero() + 3_600_000,
            ))
            .expect("reminder");
        let snapshot = tokio_rt
            .block_on(crate::service::load_snapshot(&pool))
            .expect("snapshot");
        let detail = tokio_rt
            .block_on(crate::service::load_detail(&pool, task.id))
            .expect("detail");

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.selected = Some(task.id);
        state.detail_open = true;
        state.detail_data = Some(detail);
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "detail-panel",
            "detail-properties",
            "detail-description",
            "detail-labels",
            "detail-subtasks-section",
            "detail-reminders-section",
            "detail-attachments-section",
            "detail-comments-section",
            "detail-activity-section",
        ] {
            assert!(rt.find(key).is_some(), "{key}");
        }

        tokio_rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
