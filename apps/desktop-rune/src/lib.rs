//! orbit Rune 桌面壳的库入口：模块导出 + 无头测试装配。
//!
//! 与 `apps/desktop-gpui/src/lib.rs` 同构：bin 只保留窗口装配，视图与状态放 lib，
//! 无头测试（`rune::Runtime`）直接驱动 `app::view`。

pub mod app;
pub mod aumid;
pub mod icon_motion;
pub mod keystore;
pub mod logic;
pub mod lunar;
pub mod notify;
pub mod quick_input;
pub mod scheduled_toast;
pub mod search_index;
pub mod service;
pub mod settings;
pub mod state;
pub mod theme;
pub mod theme_presets;
pub mod ui;
pub mod updater;
pub mod views;

use rune::AppSpec;

use crate::state::State;

/// 主窗口句柄（托盘/全局热键/系统通知点击共用；跨线程安全）。
pub static WINDOW: std::sync::OnceLock<rune::WindowHandle> = std::sync::OnceLock::new();
/// 托盘是否安装成功：失败时 X 的语义退回「退出」，避免幽灵进程。
pub static TRAY_AVAILABLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// 真正退出前的放行标记（托盘「退出」/系统会话结束）。
pub static ALLOW_CLOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// 托盘「新建任务」请求（poll 消费后聚焦快速添加输入框）。
pub static QUICK_ADD_REQUEST: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// 托盘「退出」请求：poll 启动退出前同步（15s 超时放行），完成后关窗。
pub static EXIT_SYNC_REQUEST: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// 唤起并聚焦主窗口（从后台线程调用时经 Rune 事件代理回 UI 线程）。
pub fn focus_main_window() {
    if let Some(window) = WINDOW.get() {
        window.show();
        window.focus();
    }
}

/// 关闭按钮语义：收进托盘（无托盘/主动退出时真正关闭）。
///
/// 无托盘时 X = 真退出：先走退出前同步（15s 超时放行），完成后 `finish_exit_sync`
/// 置 ALLOW_CLOSE 并关窗；否则请求直接返回后会丢同步。
pub fn on_close_request(s: &mut State, _tx: &mut rune::Tx) -> rune::CloseResponse {
    use std::sync::atomic::Ordering;
    save_window_placement(s);
    if ALLOW_CLOSE.load(Ordering::Relaxed) {
        return rune::CloseResponse::Close;
    }
    if !TRAY_AVAILABLE.load(Ordering::Relaxed) {
        EXIT_SYNC_REQUEST.store(true, Ordering::SeqCst);
        return rune::CloseResponse::Defer;
    }
    // 首次收进托盘：系统通知说明后台运行，只提示一次（落 rune_settings.json）。
    let mut prefs = crate::settings::load(&s.data_dir);
    if !prefs.tray_hint_shown.unwrap_or(false) {
        crate::notify::notify_tray_hint();
        prefs.tray_hint_shown = Some(true);
        crate::settings::save(&s.data_dir, &prefs);
    }
    if let Some(window) = WINDOW.get() {
        window.hide();
    }
    rune::CloseResponse::Defer
}

/// 窗口位置变化：异步节流落盘（物理像素；Wayland/无头不回调）。
pub fn on_placement(s: &mut State, placement: rune::WindowPlacement, _tx: &mut rune::Tx) -> bool {
    crate::settings::queue_placement(&s.data_dir, placement_from(placement));
    false
}

/// 立即保存当前窗口位置（关闭/退出时调用，绕过节流）。
pub fn save_window_placement(s: &State) {
    let Some(window) = WINDOW.get() else {
        return;
    };
    let Some(placement) = window.placement() else {
        return;
    };
    crate::settings::save_placement(&s.data_dir, placement_from(placement));
}

fn placement_from(placement: rune::WindowPlacement) -> crate::settings::Placement {
    let (w, h) = placement.content_size;
    crate::settings::Placement {
        x: placement.position.0,
        y: placement.position.1,
        w,
        h,
        scale: placement.scale,
        maximized: placement.maximized,
    }
}

/// 启动时恢复上次窗口位置（没有记录时返回 None，交系统默认定位）。
pub fn restored_placement(prefs: crate::settings::Placement) -> rune::WindowPlacement {
    rune::WindowPlacement {
        position: (prefs.x, prefs.y),
        content_position: (prefs.x, prefs.y),
        content_size: (prefs.w, prefs.h),
        scale: if prefs.scale > 0.0 { prefs.scale } else { 1.0 },
        maximized: prefs.maximized,
        ..Default::default()
    }
}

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
    use orbit_core::models::business::{TodoLabel, TodoProject, TodoTaskListItem};
    use rune::{Env, Runtime};

    fn task_item(id: i64, title: &str, done: i32) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: if done == 1 { "done" } else { "pending" }.to_string(),
            done,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    fn project(id: i64, uuid: &str, title: &str, parent: Option<&str>) -> TodoProject {
        TodoProject {
            id,
            uuid: uuid.to_string(),
            title: title.to_string(),
            description: None,
            hex_color: "#3b82f6".to_string(),
            sort_order: id as f64,
            parent_uuid: parent.map(str::to_string),
            review_interval_days: None,
            review_last_at: None,
            review_snooze_until: None,
            is_archived: 0,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: None,
            version: 1,
        }
    }

    fn boot() -> Runtime<State> {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn shell_renders_titlebar_sidebar_and_empty_list() {
        let rt = boot();
        assert!(rt.find("titlebar").is_some(), "titlebar");
        assert!(rt.find("sidebar").is_some(), "sidebar");
        // GPUI 已撤底部状态栏：壳层不再渲染 statusbar。
        assert!(rt.find("statusbar").is_none(), "statusbar 不应存在");
        assert!(rt.find("todo-card").is_some(), "todo card");
        assert!(rt.find("todo-empty").is_some(), "empty state");
        assert!(rt.find("nav-review").is_some(), "review entry");
    }

    #[test]
    fn titlebar_empty_band_drags_window_but_controls_do_not() {
        let mut rt = boot();
        // 搜索框左右两侧空白属于标题栏拖拽带（1280 宽：搜索框约 448..832）。
        for (x, y) in [(250.0, 24.0), (900.0, 24.0)] {
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            let action = rt.take_titlebar_action().or_else(|| {
                rt.pointer_move(x + 24.0, y);
                rt.take_titlebar_action()
            });
            assert_eq!(
                action,
                Some(rune::TitlebarAction::Drag),
                "blank titlebar ({x}, {y}) should drag window"
            );
            rt.pointer_up(x + 24.0, y);
            rt.frame(0.0);
        }

        // 搜索框与动作按钮保持交互，不触发拖窗。
        let (sx, sy) = rt.find("global-search").expect("search box");
        rt.pointer_move(sx, sy);
        rt.pointer_down(sx, sy);
        assert_eq!(
            rt.take_titlebar_action(),
            None,
            "search box must not start window drag"
        );
        rt.pointer_up(sx, sy);
        rt.frame(0.0);

        let (bx, by) = rt.find("theme").expect("theme button");
        rt.pointer_move(bx, by);
        rt.pointer_down(bx, by);
        assert_eq!(
            rt.take_titlebar_action(),
            None,
            "toolbar button must not start window drag"
        );
        rt.pointer_up(bx, by);
        rt.frame(0.0);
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

    /// GPUI 口径：外观页不再暴露主题预设/自定义主题，旧数据保留但不覆盖色板；
    /// 亮暗切换仍即时生效。
    #[test]
    fn legacy_theme_presets_are_ignored_by_palette() {
        let dir =
            std::env::temp_dir().join(format!("orbit-rune-theme-preset-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut rt = boot();
        rt.update(|s, _| {
            s.page = crate::state::Page::Settings;
            s.settings_section = 0;
            s.settings_data = Some(crate::service::SettingsData::default());
            s.data_dir = dir.clone();
        });
        rt.frame(0.0);
        assert!(
            rt.find("theme-preset-obsidian").is_none(),
            "外观页不应再出现主题预设卡片"
        );
        let base_light = crate::theme::Palette::of(false);
        let base_dark = crate::theme::Palette::of(true);
        // 旧预设只切亮暗基底（legacy 行为），色板不再被预设覆盖。
        rt.update(|s, _| s.apply_theme_preset("obsidian"));
        assert_eq!(
            rt.state.palette(false).background,
            base_dark.background,
            "legacy 预设切到深色基底，但不覆盖 Linear 令牌"
        );
        let _ = (base_light, base_dark);

        // 应用自定义主题：旧数据保留，但强调色/色板不再被覆盖。
        rt.update(|s, _| {
            s.custom_themes.push(crate::settings::CustomTheme {
                id: "c1".to_string(),
                name: "自定义".to_string(),
                accent: "#f5d90a".to_string(),
                dark: true,
            });
            s.apply_custom_theme("c1");
        });
        assert_eq!(
            rt.state.palette(true).accent,
            crate::theme::Palette::of(true).accent
        );
        assert_eq!(rt.state.palette(true).background, base_dark.background);

        rt.update(|s, _| s.set_theme_mode(crate::state::ThemeMode::Light));
        assert_eq!(rt.state.theme_mode, crate::state::ThemeMode::Light);
        assert_eq!(rt.state.palette(false).background, base_light.background);
        assert!(rt.state.custom_theme_id.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GPUI 表格口径：标题列弹性压缩，900×600 与 1280×832 都铺满可用宽度，
    /// 不包横向滚动容器（旧「固定最小宽 1020 + 横滚」布局随 Arke 侧栏 248 退场）。
    #[test]
    fn table_fills_width_without_horizontal_scroll() {
        let make = |width: f32, height: f32| {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(crate::service::Snapshot::default());
            state.page = crate::state::Page::Todo;
            state.view_mode = crate::state::ViewMode::Table;
            state.viewport_w = width;
            state.viewport_h = height;
            Runtime::new(state, app::view, (width, height), Env::new(false, 1.0))
        };
        for (width, height) in [(900.0, 600.0), (1280.0, 832.0)] {
            let mut rt = make(width, height);
            rt.update(|s, _| {
                s.viewport_w = width;
                s.viewport_h = height;
            });
            rt.frame(0.0);
            assert!(
                rt.find("table-x-scroll").is_none(),
                "{width} 宽不应出现表格横向滚动容器"
            );
            let (rect, _) = rt.presented("table-card").expect("table card");
            assert!(
                rect[2] > 0.0 && rect[2] <= width,
                "{width} 宽表格卡应铺满可用宽度而不溢出：{rect:?}"
            );
        }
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
    fn quick_add_resolves_project_and_label_ids_from_snapshot() {
        let mut rt = boot();
        rt.state.snapshot = Some(crate::service::Snapshot {
            projects: vec![project(7, "u7", "工作", None)],
            labels: vec![TodoLabel {
                id: 10,
                uuid: "l10".to_string(),
                title: "家人".to_string(),
                hex_color: "#3b82f6".to_string(),
                is_deleted: 0,
                created_at: 1_000,
                updated_at: 1_000,
                deleted_at: None,
                version: 1,
            }],
            ..Default::default()
        });
        rt.update(|s, _| s.quick_add = rune::TextEdit::new("开会 #工作 @家人"));
        let chips = rt.state.qa_chips();
        assert!(
            chips.iter().any(|(key, _)| key == "project:7"),
            "项目应按快照解析为 id: {chips:?}"
        );
        assert!(
            chips.iter().any(|(key, _)| key == "label:家人"),
            "标签 chip: {chips:?}"
        );
    }

    #[test]
    fn icon_motion_plays_once_then_rests() {
        let mut rt = boot();
        rt.state.anim_t = 10.0;
        rt.state
            .start_icon_play("theme", crate::icon_motion::Motion::Swing(180.0));
        assert!(rt.state.icon_pose("theme").is_some(), "进入时应处于播放中");
        assert!(rt.state.tick_icon_motions(), "播放中应续帧");
        // Swing 460ms：到期即静止，且 poll 不再续帧（静止后零开销）。
        rt.state.anim_t = 10.46;
        assert!(rt.state.icon_pose("theme").is_none());
        assert!(!rt.state.tick_icon_motions());
        assert!(rt.state.icon_plays.is_empty(), "结束条目应被清掉");
    }

    #[test]
    fn content_icon_buttons_play_hover_motion_once() {
        let mut rt = boot();
        // 视图段图标钮：指针进入播一次，播完自动清条目并静止（零续帧）。
        let (x, y) = rt.find("view-board").expect("view-board segment option");
        rt.pointer_move(x, y);
        rt.frame(0.0);
        let play = rt
            .state
            .icon_plays
            .get("view-board")
            .expect("视图段 hover 应触发动效");
        assert_eq!(play.motion, crate::icon_motion::Motion::of("view-board"));
        let since = play.since;
        assert!(
            rt.state.icon_pose("view-board").is_some(),
            "进入时应处于播放中"
        );
        rt.update(|s, _| s.anim_t = since + 0.5);
        assert!(rt.state.icon_pose("view-board").is_none(), "播完应静止");
        assert!(!rt.state.tick_icon_motions(), "静止后不再续帧");
        assert!(rt.state.icon_plays.is_empty(), "结束条目应被清掉");

        // 工具栏图标钮（此前 pose 传 None 的按钮也接入同一条回调）。
        let (x, y) = rt.find("multi-toggle").expect("multi toggle");
        rt.pointer_move(x, y);
        rt.frame(0.0);
        assert!(
            rt.state.icon_plays.contains_key("multi-toggle"),
            "工具栏 hover 应触发动效"
        );
    }

    #[test]
    fn quick_add_parses_duration_and_repeat_chips() {
        let mut rt = boot();
        rt.update(|s, _| {
            s.quick_add = rune::TextEdit::new("开会 30分钟 每周五 14:30");
        });
        let chips = rt.state.qa_chips();
        assert!(
            chips
                .iter()
                .any(|(key, label)| key == "duration:30" && label == "时长 30m"),
            "缺时长 chip: {chips:?}"
        );
        assert!(
            chips
                .iter()
                .any(|(key, label)| key.starts_with("repeat:") && label == "每周五"),
            "缺重复 chip: {chips:?}"
        );
        // 点掉重复 chip 后不再出现（改规则键变才重现）。
        rt.update(|s, _| s.dismiss_qa_chip("repeat:2/1/16".to_string()));
        let chips = rt.state.qa_chips();
        assert!(!chips.iter().any(|(key, _)| key.starts_with("repeat:")));
        assert!(chips.iter().any(|(key, _)| key == "duration:30"));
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
            s.push_toast(
                "提醒：批量操作",
                Some(task.id),
                crate::state::ToastKind::Info,
            );
        });
        rt.frame(0.0);
        assert!(rt.find("toast-stack").is_some(), "toast stack rendered");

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
        // 列显隐：点尾部列按钮请求锚定菜单（GPUI 同口径），再经状态动作隐藏「标签」列。
        let (x, y) = rt.find("table-columns").expect("columns button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.popup_menu().is_some(), "列显隐菜单已请求");
        rt.update(|_, tx| tx.resolve_popup_menu(None));
        rt.update(|s, _| s.toggle_table_column(1));
        rt.frame(0.0);
        assert!(rt.state.table_hidden[1], "标签列显隐");

        rt.update(|s, _| {
            s.view_mode = crate::state::ViewMode::Calendar;
            s.calendar_mode = crate::state::CalendarMode::Month;
        });
        rt.frame(0.0);
        let (x, y) = rt.find("cal-mode-segment-opt-1").expect("week mode");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.calendar_mode, crate::state::CalendarMode::Week);

        rt.update(|s, _| {
            s.snapshot = Some(crate::service::Snapshot {
                tasks: vec![task_item(1, "统计任务", 0)],
                all: 1,
                undone: 1,
                today: 1,
                ..crate::service::Snapshot::default()
            });
            s.page = crate::state::Page::Stats;
            s.rebuild_rows();
        });
        rt.frame(0.0);
        assert!(rt.find("stats-heatmap").is_some());
        assert!(rt.find("stats-heat-months").is_some());
        assert!(rt.find("stats-priority").is_some());
    }

    /// 看板对齐 Tauri：固定空列保留（可落卡）、已完成任务仍进列、优先级 P5→P0 列序。
    #[test]
    fn board_columns_are_fixed_and_keep_completed_tasks() {
        use crate::state::{BoardGroup, Page, QuickView, ViewMode};
        let today = crate::logic::day_start(crate::logic::now_ms());
        let mut snapshot = crate::service::Snapshot::default();
        let mut undone = task_item(1, "未完成任务", 0);
        undone.priority = 5;
        undone.due_date = Some(today);
        let mut done = task_item(2, "已完成任务", 1);
        done.priority = 0;
        done.due_date = Some(today - 86_400_000);
        snapshot.tasks = vec![undone, done];
        snapshot.projects.push(project(1, "p1", "项目一", None));
        snapshot.all = 2;
        snapshot.undone = 1;
        snapshot.done = 1;
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.view_mode = ViewMode::Board;
        state.board_group = BoardGroup::Status;
        state.hide_completed = false;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in ["status:pending", "status:doing", "status:done"] {
            assert!(
                rt.find(&format!("board-col-{key}")).is_some(),
                "状态列固定保留：{key}"
            );
        }
        assert!(
            rt.find("board-card-2").is_some(),
            "已完成任务应在看板卡片中可见"
        );
        rt.update(|s, _| s.board_group = BoardGroup::Label);
        rt.frame(0.0);
        assert!(
            rt.find("board-col-label:none").is_some(),
            "无标签兜底列恒保留"
        );
        rt.update(|s, _| s.board_group = BoardGroup::Priority);
        rt.frame(0.0);
        let (high, _) = rt.presented("board-col-priority:5").expect("P5 列");
        let (low, _) = rt.presented("board-col-priority:0").expect("P0 列");
        assert!(high[0] < low[0], "优先级列序应为 P5→P0（同 Tauri）");
        for priority in 0..=5 {
            assert!(
                rt.find(&format!("board-col-priority:{priority}")).is_some(),
                "优先级固定六列：{priority}"
            );
        }
    }

    /// 快速添加在项目视图下默认归属当前项目；显式选未分组后不再回落。
    #[test]
    fn quick_add_inherits_active_project_and_honors_explicit_ungrouped() {
        let mut snapshot = crate::service::Snapshot::default();
        snapshot.projects.push(project(1, "p1", "项目一", None));
        let mut state = State::default();
        state.snapshot = Some(snapshot);
        state.project_filter = Some(Some(1));
        state.quick_add = rune::TextEdit::new("写周报");
        let chips = state.qa_chips();
        assert!(
            chips
                .iter()
                .any(|(key, label)| key == "project:1" && label == "项目一"),
            "项目视图下快速添加应默认归属当前项目：{chips:?}"
        );
        state.qa_project_cleared = true;
        let chips = state.qa_chips();
        assert!(
            !chips.iter().any(|(key, _)| key == "project:1"),
            "显式选择未分组后不应再回落当前项目"
        );
    }

    /// 同步密钥不匹配：从任意页面直接落到设置「同步」分区恢复面板。
    #[test]
    fn sync_key_mismatch_opens_sync_recovery_section() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Todo;
        state.handle_sync_key_mismatch("同步密钥不匹配 [local_meta_exists]".to_string());
        assert_eq!(state.page, crate::state::Page::Settings);
        assert_eq!(state.settings_section, 5);
        assert!(state.sync_key_mismatch);
        assert!(state.sync_bundle_force);
        assert!(
            state
                .settings_message
                .as_ref()
                .is_some_and(|(ok, message)| !ok && message.contains("密钥不匹配"))
        );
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
        // GPUI 1:1 几何：输入行 / 分隔线 / 结果区 / 底栏齐全。
        assert!(rt.find("search-input-row").is_some(), "input row");
        assert!(rt.find("search-overlay-input").is_some(), "overlay input");
        assert!(rt.find("search-footer").is_some(), "footer");
        assert!(
            crate::state::COMMANDS.len() >= 35,
            "命令表应覆盖 GPUI 命令面板能力面"
        );
        assert!(
            rt.state.palette_rows().len() <= crate::state::COMMANDS.len(),
            "空查询命令行不超过命令表"
        );
    }

    /// Ctrl+K 空态浮层：没有结果也保留卡片（输入占位 + 底栏结果 0）。
    #[test]
    fn global_search_forced_open_renders_empty_card() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.search_forced = true;
        state.search_open = true;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("search-card").is_some(), "empty card");
        assert!(rt.find("search-status").is_some(), "status row");
        assert!(rt.find("search-footer").is_some(), "footer");
        // 清空关键字不收起强制浮层；Esc 关闭后恢复。
        rt.state.update_search();
        assert!(rt.state.search_open, "forced stays open");
        rt.state.close_search();
        assert!(!rt.state.search_open && !rt.state.search_forced);
    }

    /// 关键词高亮：大小写不敏感、多命中、空词与多字节安全。
    #[test]
    fn highlight_ranges_matches_case_insensitively_and_multiple() {
        let ranges = crate::logic::highlight_ranges("Hello HELLO 周报", "hello");
        assert_eq!(ranges.len(), 2);
        assert_eq!(&"Hello HELLO 周报"[ranges[0].clone()], "Hello");
        assert_eq!(&"Hello HELLO 周报"[ranges[1].clone()], "HELLO");
        let zh = crate::logic::highlight_ranges("写周报，再评审周报", "周报");
        assert_eq!(zh.len(), 2);
        assert_eq!(&"写周报，再评审周报"[zh[0].clone()], "周报");
        assert!(crate::logic::highlight_ranges("abc", "").is_empty());
        assert!(crate::logic::highlight_ranges("abc", "zzz").is_empty());
        assert!(crate::logic::highlight_ranges("", "a").is_empty());
    }

    /// 搜索 2.0：分类过滤计数、最近搜索清洗/记忆、持久化与列表查看全部。
    #[test]
    fn search_2_0_filters_recent_history_and_show_all() {
        use crate::state::{
            SearchFilter, SearchHit, filter_search_hits, remember_search, sanitize_recent_searches,
            search_filter_count,
        };
        let hits = [
            SearchHit::Task(1),
            SearchHit::Project(2),
            SearchHit::Comment(3),
            SearchHit::Label(4),
            SearchHit::Task(5),
        ];
        assert_eq!(search_filter_count(&hits, SearchFilter::All), 5);
        assert_eq!(search_filter_count(&hits, SearchFilter::Task), 2);
        assert_eq!(search_filter_count(&hits, SearchFilter::Label), 1);
        assert_eq!(
            filter_search_hits(&hits, SearchFilter::Project),
            vec![SearchHit::Project(2)]
        );
        let raw = vec![
            " 周报 ".to_string(),
            "".to_string(),
            "评审".to_string(),
            "周报".to_string(),
            "   ".to_string(),
        ];
        assert_eq!(
            sanitize_recent_searches(&raw),
            vec!["周报".to_string(), "评审".to_string()]
        );
        let next = remember_search(&["评审".to_string()], " 周报 ");
        assert_eq!(next, vec!["周报".to_string(), "评审".to_string()]);
        assert_eq!(remember_search(&next, "  "), next);
        let mut many: Vec<String> = (0..12).map(|index| format!("查询{index}")).collect();
        let trimmed = sanitize_recent_searches(&many);
        assert_eq!(trimmed.len(), crate::state::MAX_RECENT_SEARCHES);
        many.clear();

        let mut state = State::default();
        state.search = rune::TextEdit::new("周报");
        state.quick = crate::state::QuickView::Today;
        state.view_mode = crate::state::ViewMode::Board;
        state.page = crate::state::Page::Stats;
        state.label_filter = Some(10);
        state.priority_filter = Some(2);
        state.status_filter = 1;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task_item(1, "写周报", 0), task_item(2, "跑步", 0)],
            all: 2,
            undone: 2,
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        state.show_all_search_in_list();
        assert_eq!(state.page, crate::state::Page::Todo);
        assert_eq!(state.quick, crate::state::QuickView::All);
        assert_eq!(state.view_mode, crate::state::ViewMode::List);
        assert!(!state.search_open);
        assert_eq!(state.label_filter, None);
        assert_eq!(state.priority_filter, None);
        assert_eq!(state.status_filter, 0);
        assert_eq!(
            state.recent_searches.first().map(String::as_str),
            Some("周报")
        );
        assert_eq!(state.rows.len(), 1, "列表只保留命中关键词的任务");
        assert!(matches!(state.rows[0], crate::logic::ListRow::Task(0)));

        // 跨会话持久化：落盘 `rune_settings.json#recent_searches`，清空同步写回。
        let dir =
            std::env::temp_dir().join(format!("orbit-rune-recent-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        state.data_dir = dir.clone();
        state.recent_searches.clear();
        state.record_search("  周报 ");
        state.record_search("评审");
        state.record_search("周报");
        assert_eq!(
            state.recent_searches,
            vec!["周报".to_string(), "评审".to_string()]
        );
        assert_eq!(
            crate::settings::load(&dir).recent_searches,
            Some(vec!["周报".to_string(), "评审".to_string()])
        );
        state.clear_search_history();
        assert!(state.recent_searches.is_empty());
        assert!(
            crate::settings::load(&dir)
                .recent_searches
                .unwrap_or_default()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 搜索 2.0 渲染：分类过滤条/计数/行内动作/标签组/最近搜索历史。
    #[test]
    fn search_2_0_render_filters_history_and_inline_actions() {
        use crate::state::{Page, QuickView, SearchFilter};
        use orbit_core::api::business_api::{CommentSearchHit, GlobalSearchResult};
        use orbit_core::models::business::{TodoLabel, TodoTask};

        let task = TodoTask {
            id: 1,
            uuid: "t1".to_string(),
            title: "写周报".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: None,
            version: 1,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task_item(1, "写周报", 0)],
            labels: vec![TodoLabel {
                id: 10,
                uuid: "l10".to_string(),
                title: "周报标签".to_string(),
                hex_color: "#3b82f6".to_string(),
                is_deleted: 0,
                created_at: 1_000,
                updated_at: 1_000,
                deleted_at: None,
                version: 1,
            }],
            projects: vec![project(7, "p7", "周报项目", None)],
            ..crate::service::Snapshot::default()
        });
        state.search = rune::TextEdit::new("周报");
        state.search_open = true;
        state.search_results = Some(GlobalSearchResult {
            tasks: vec![task],
            projects: vec![project(7, "p7", "周报项目", None)],
            comments: vec![CommentSearchHit {
                comment_id: 9,
                task_id: 1,
                task_title: "写周报".to_string(),
                content: "周报评审意见".to_string(),
                created_at: 1_000,
            }],
        });
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "search-filter-row",
            "search-filter-0",
            "search-filter-1",
            "search-filter-2",
            "search-filter-3",
            "search-filter-4",
            "search-show-all",
            "search-task-1",
            "search-done-1",
            "search-delete-1",
            "search-project-7",
            "search-comment-9",
            "search-label-10",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        rt.update(|s, _| s.set_search_filter(SearchFilter::Label));
        rt.frame(0.0);
        assert!(rt.find("search-label-10").is_some());
        assert!(rt.find("search-task-1").is_none(), "标签分类隐藏任务行");
        assert!(rt.find("search-project-7").is_none());

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.recent_searches = vec!["周报".to_string(), "评审".to_string()];
        state.search_forced = true;
        state.search_open = true;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "search-history",
            "search-history-0",
            "search-history-1",
            "search-history-clear",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        assert!(rt.find("search-status").is_none(), "有历史时不显示空态提示");
    }

    /// Logbook 2.0：7/30/90 天范围、项目筛选、摘要与已完成行内恢复/删除动作。
    #[test]
    fn logbook_2_filters_summary_and_done_row_actions() {
        use crate::logic::ListRow;
        use crate::state::{Page, QuickView};
        let today = crate::logic::local_today_zero();
        let day = 86_400_000i64;
        let mut recent = task_item(1, "今天完成", 1);
        recent.done_at = Some(today + 3_600_000);
        recent.project_id = Some(7);
        let mut week = task_item(2, "十天内完成", 1);
        week.done_at = Some(today - 10 * day + 3_600_000);
        week.project_id = Some(7);
        let mut ancient = task_item(3, "四十天前完成", 1);
        ancient.done_at = Some(today - 45 * day + 3_600_000);
        ancient.project_id = Some(8);
        let snapshot = crate::service::Snapshot {
            tasks: vec![recent, week, ancient],
            projects: vec![
                project(7, "p7", "项目甲", None),
                project(8, "p8", "项目乙", None),
            ],
            all: 3,
            done: 3,
            undone: 0,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = Page::Todo;
        state.quick = QuickView::Done;
        state.snapshot = Some(snapshot);
        state.rebuild_rows();
        assert_eq!(
            crate::state::logbook_range_cutoff(today, 0),
            None,
            "全部档不裁切"
        );
        assert_eq!(
            crate::state::logbook_range_cutoff(today, 1),
            Some(today - 6 * day)
        );
        assert_eq!(
            crate::state::logbook_range_cutoff(today, 2),
            Some(today - 29 * day)
        );
        assert_eq!(
            crate::state::logbook_range_cutoff(today, 3),
            Some(today - 89 * day)
        );
        assert_eq!(state.visible_task_count(), 3);
        let summary = state.logbook_summary();
        assert_eq!(summary.active_days, 3);
        assert_eq!(summary.visible, 3);
        assert_eq!(summary.total_done, 3);
        assert_eq!(summary.recent_done_at, Some(today + 3_600_000));

        state.set_logbook_range(1);
        assert_eq!(state.visible_task_count(), 1);
        let ids: Vec<i64> = state
            .rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Task(index) => Some(state.task_refs[*index].id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![1]);
        let summary = state.logbook_summary();
        assert_eq!(summary.active_days, 1);
        assert_eq!(summary.visible, 1);
        assert_eq!(summary.total_done, 3);
        state.set_logbook_project(Some(8));
        assert_eq!(
            state.visible_task_count(),
            0,
            "7 天档 + 项目乙无近期完成任务应为 0"
        );
        state.set_logbook_range(0);
        assert_eq!(state.visible_task_count(), 1, "全部档 + 项目乙命中 1 条");
        assert_eq!(state.logbook_summary().visible, 1);
        state.reset_logbook_filters();
        assert_eq!(state.visible_task_count(), 3);

        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "logbook-filter-bar",
            "logbook-range",
            "logbook-range-opt-3",
            "logbook-project",
            "restore-1",
            "more-1",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        assert!(
            rt.find("myday-1").is_none(),
            "已完成行尾应为恢复/更多而非我的一天/收藏"
        );
        rt.update(|s, _| {
            s.set_logbook_range(2);
            s.set_logbook_project(Some(7));
        });
        rt.frame(0.0);
        assert!(rt.find("logbook-project-clear").is_some());
        assert!(rt.find("logbook-reset").is_some());
        assert_eq!(
            rt.state.visible_task_count(),
            2,
            "30 天档项目甲含今天+十天前"
        );
        assert_eq!(rt.state.logbook_summary().active_days, 2);
        rt.update(|s, _| s.set_quick(QuickView::All));
        rt.frame(0.0);
        assert!(rt.find("logbook-filter-bar").is_none());
        assert!(rt.find("myday-1").is_some(), "普通列表仍保留行尾动作");
        assert!(rt.find("restore-1").is_none());
    }

    /// 性能：标签反查索引候选裁剪（等价线性过滤、保持顺序、按快照代次缓存）。
    #[test]
    fn label_task_index_prunes_and_reuses_per_snapshot() {
        use crate::logic::{ListRow, build_label_task_index};
        use crate::state::{Page, QuickView};
        let task_label_index: std::collections::HashMap<i64, Vec<i64>> =
            [(1, vec![7, 8]), (2, vec![8]), (3, vec![7]), (4, vec![])]
                .into_iter()
                .collect();
        let pure = build_label_task_index(&[1, 2, 3, 4], &task_label_index);
        assert_eq!(pure.get(&7), Some(&vec![0, 2]));
        assert_eq!(pure.get(&8), Some(&vec![0, 1]));
        assert_eq!(pure.get(&99), None);

        let mut t1 = task_item(1, "任务1", 0);
        t1.priority = 3;
        let mut t2 = task_item(2, "任务2", 0);
        t2.priority = 1;
        let mut t3 = task_item(3, "任务3", 0);
        t3.priority = 3;
        let snapshot = crate::service::Snapshot {
            tasks: vec![t1, t2, t3, task_item(4, "任务4", 0)],
            task_label_index,
            all: 4,
            undone: 4,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.snapshot = Some(snapshot);
        state.label_filter = Some(7);
        state.rebuild_rows();
        let ids: Vec<i64> = state
            .rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Task(index) => Some(state.task_refs[*index].id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![1, 3], "标签 7 命中保持任务原序");
        assert_eq!(
            state.label_cache_generation(),
            Some(state.snapshot_gen),
            "索引缓存与当前快照代次一致"
        );
        state.priority_filter = Some(3);
        state.rebuild_rows();
        let ids: Vec<i64> = state
            .rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Task(index) => Some(state.task_refs[*index].id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![1, 3], "标签候选再叠加优先级保留校验");
        state.priority_filter = Some(1);
        state.rebuild_rows();
        assert!(state.rows.is_empty(), "标签 7 与优先级低无交集");
        state.label_filter = Some(8);
        state.priority_filter = None;
        state.rebuild_rows();
        let ids: Vec<i64> = state
            .rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Task(index) => Some(state.task_refs[*index].id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![1, 2]);
    }

    /// 性能：快速添加 chips 解析结果单条缓存命中零重解析、输入/取消即失效。
    #[test]
    fn qa_chips_cache_reuses_and_invalidates() {
        let mut state = State::default();
        state.snapshot = Some(crate::service::Snapshot {
            projects: vec![project(7, "p7", "工作", None)],
            labels: vec![orbit_core::models::business::TodoLabel {
                id: 10,
                uuid: "l10".to_string(),
                title: "家人".to_string(),
                hex_color: "#3b82f6".to_string(),
                is_deleted: 0,
                created_at: 1_000,
                updated_at: 1_000,
                deleted_at: None,
                version: 1,
            }],
            ..crate::service::Snapshot::default()
        });
        state.quick_add = rune::TextEdit::new("写周报 #工作 明天 !3");
        let first = state.qa_chips();
        let second = state.qa_chips();
        assert!(
            std::rc::Rc::ptr_eq(&first, &second),
            "相同输入/选项/快照应复用同一 Rc 结果"
        );
        assert!(first.iter().any(|(key, _)| key == "project:7"));
        assert!(first.iter().any(|(key, _)| key == "priority:3"));

        state.quick_add = rune::TextEdit::new("写周报 #工作 明天 !3 30分钟");
        let third = state.qa_chips();
        assert!(!std::rc::Rc::ptr_eq(&first, &third), "输入变化应失效缓存");
        assert!(
            third
                .iter()
                .any(|(key, label)| key == "duration:30" && label.contains("时长"))
        );
        let key = third
            .iter()
            .find(|(key, _)| key == "priority:3")
            .map(|(key, _)| key.clone())
            .expect("priority chip");
        state.dismiss_qa_chip(key);
        let fourth = state.qa_chips();
        assert!(
            !std::rc::Rc::ptr_eq(&third, &fourth),
            "取消 chip 应失效缓存"
        );
        assert!(!fourth.iter().any(|(key, _)| key == "priority:3"));
        let fifth = state.qa_chips();
        assert!(std::rc::Rc::ptr_eq(&fourth, &fifth));

        state.qa_due = Some(crate::logic::due_at_local(1, 18));
        let sixth = state.qa_chips();
        assert!(!std::rc::Rc::ptr_eq(&fifth, &sixth), "工具选项变化应失效");
        assert!(sixth.iter().any(|(key, _)| key.starts_with("due:")));
    }

    /// UI 打磨：搜索加载骨架（搜索防抖等待期）与窄窗详情覆盖 + 列表关键词高亮。
    #[test]
    fn search_loading_skeleton_and_narrow_detail_overlay_render() {
        use crate::state::{Page, QuickView};
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.search = rune::TextEdit::new("周报");
        state.search_forced = true;
        state.search_open = true;
        state.search_pending = Some(std::time::Instant::now());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("search-loading").is_some(), "等待搜索期应显示骨架");
        assert!(rt.find("search-status").is_none());
        rt.update(|s, _| s.search_pending = None);
        rt.frame(0.0);
        assert!(rt.find("search-status").is_some(), "非防抖等待回落文案占位");

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task_item(1, "写周报", 0), task_item(2, "跑步", 0)],
            all: 2,
            undone: 2,
            ..crate::service::Snapshot::default()
        });
        state.search = rune::TextEdit::new("周报");
        state.viewport_w = 900.0;
        state.sidebar_collapsed = true;
        state.detail_open = true;
        state.selected = None;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (900.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("detail-overlay-host").is_some(),
            "窄窗详情改右侧覆盖"
        );
        assert!(rt.find("detail-empty").is_some());
        assert!(
            rt.find("list-x-scroll").is_none(),
            "详情覆盖时列表保持全宽，不触发横向滚动"
        );
        assert!(rt.find("task-1").is_some(), "关键词命中的列表行保留");
        assert!(rt.find("task-2").is_none(), "列表按关键词过滤");
        assert!(
            rt.overflow_warnings()
                .iter()
                .all(|warning| !matches!(warning.kind, rune::OverflowKind::Escape)),
            "窄窗详情覆盖不得横向逃逸：{:?}",
            rt.overflow_warnings()
        );
        rt.update(|s, _| {
            s.viewport_w = 1280.0;
            s.sidebar_collapsed = false;
        });
        rt.frame(0.0);
        assert!(rt.find("detail-overlay-host").is_none(), "宽窗详情恢复并排");
        assert!(rt.find("detail-shell").is_some());
    }

    /// 界面密度三档 / 应用内减少动效三态 / 连续完成提示（R58，对齐 GPUI）。
    #[test]
    fn density_reduced_motion_and_streak_hint() {
        use crate::state::{Page, QuickView, ReduceMotionPref};
        use crate::theme::{DENSITY_LABELS, Density};
        assert_eq!(DENSITY_LABELS, ["紧凑", "标准", "宽松"]);
        assert_eq!(Density::ALL[0], Density::Compact);
        assert_eq!(Density::from_key(Some("compact")), Density::Compact);
        assert_eq!(Density::from_key(Some("spacious")), Density::Spacious);
        assert_eq!(Density::from_key(Some("weird")), Density::Standard);
        assert_eq!(Density::Compact.next(), Density::Standard);
        assert_eq!(Density::Standard.next(), Density::Spacious);
        assert_eq!(Density::Spacious.next(), Density::Compact);
        assert_eq!(Density::Compact.label(), "紧凑");
        assert_eq!(Density::Compact.index(), 0);

        crate::theme::set_density(Density::Standard);
        assert_eq!(
            crate::theme::list_row_height(),
            crate::ui::tokens::LIST_ROW_HEIGHT
        );
        assert_eq!(crate::theme::row_height(), crate::ui::tokens::ROW_HEIGHT);
        assert_eq!(
            crate::theme::group_header_height(),
            crate::ui::tokens::GROUP_HEADER_HEIGHT
        );
        assert_eq!(
            crate::theme::settings_row_height(),
            crate::ui::tokens::SETTINGS_ROW_HEIGHT
        );
        assert_eq!(crate::logic::streak_today_hint(true), "今天已完成 ✅");
        assert_eq!(
            crate::logic::streak_today_hint(false),
            "今天还没完成任何任务"
        );
        assert!(ReduceMotionPref::On.resolve(false));
        assert!(!ReduceMotionPref::Off.resolve(true));
        assert!(ReduceMotionPref::System.resolve(true));
        assert!(!ReduceMotionPref::System.resolve(false));
        assert_eq!(ReduceMotionPref::from_key(Some("on")), ReduceMotionPref::On);
        assert_eq!(
            ReduceMotionPref::from_key(Some("off")),
            ReduceMotionPref::Off
        );
        assert_eq!(
            ReduceMotionPref::from_key(Some("weird")),
            ReduceMotionPref::System
        );

        let dir = std::env::temp_dir().join(format!("orbit-rune-density-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.data_dir = dir.clone();
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task_item(1, "密度任务", 0)],
            all: 1,
            undone: 1,
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let standard_h = rt.presented("task-1").expect("标准档任务行").0[3];
        assert!(
            (standard_h - 56.0).abs() < 0.5,
            "标准档双行列表行高应为 56，实际 {standard_h}"
        );
        rt.update(|s, _| s.set_density(Density::Compact));
        rt.frame(0.0);
        let compact_h = rt.presented("task-1").expect("紧凑档任务行").0[3];
        assert!(
            (compact_h - 44.0).abs() < 0.5,
            "紧凑档双行列表行高应为 44，实际 {compact_h}"
        );
        assert_eq!(
            crate::settings::load(&dir).density.as_deref(),
            Some("compact")
        );
        rt.update(|s, _| s.set_density(Density::Spacious));
        rt.frame(0.0);
        let spacious_h = rt.presented("task-1").expect("宽松档任务行").0[3];
        assert!(
            (spacious_h - 64.0).abs() < 0.5,
            "宽松档双行列表行高应为 64，实际 {spacious_h}"
        );

        rt.update(|s, _| s.set_reduce_motion_pref(ReduceMotionPref::On));
        rt.frame(0.0);
        assert!(rt.state.reduced_motion.get(), "应用内开启应覆盖系统值");
        assert!(crate::theme::motion_reduced());
        assert_eq!(
            crate::settings::load(&dir).reduce_motion.as_deref(),
            Some("on")
        );
        rt.update(|s, _| s.set_reduce_motion_pref(ReduceMotionPref::Off));
        rt.frame(0.0);
        assert!(!rt.state.reduced_motion.get(), "应用内关闭应覆盖系统值");
        assert!(!crate::theme::motion_reduced());

        rt.update(|s, _| {
            s.set_density(Density::Standard);
            s.set_reduce_motion_pref(ReduceMotionPref::System);
            s.page = Page::Settings;
            s.settings_section = 0;
            s.settings_data = Some(crate::service::SettingsData::default());
        });
        rt.frame(0.0);
        assert!(rt.find("density-segment").is_some());
        assert!(rt.find("motion-segment").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 设置页 13 分区：每区都能渲染出各自的控件（不允许空壳）。
    #[test]
    fn settings_sections_render_real_controls() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-settings-ui-{}", std::process::id()));
        let expected: [(u8, &str); 13] = [
            (0, "theme-segment"),
            (1, "backup-schedule"),
            (2, "retention-segment"),
            (3, "week-start-segment"),
            (4, "setting-数据库加密"),
            (5, "sync-proto-segment"),
            (6, "backup-list"),
            (7, "shortcut-group-0"),
            (8, "template-list"),
            (9, "conflict-filter-pending"),
            (10, "digest-time-input"),
            (11, "setting-数据库体积"),
            (12, "setting-测试数据（仅开发构建）"),
        ];
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        for (section, key) in expected {
            rt.update(|s, _| s.settings_section = section);
            rt.frame(0.0);
            assert!(rt.find("settings-page").is_some(), "section {section}");
            assert!(rt.find(key).is_some(), "section {section}: {key}");
        }
    }

    /// 设置搜索（Argus `section_search` 口径）：跨分区命中 → 点开定位分区并高亮行。
    #[test]
    fn settings_search_locates_and_highlights_row() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-settings-search-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("settings-search-input").is_some(), "导航搜索框常驻");
        assert!(rt.find("setting-主题模式").is_some(), "默认分区设置行");

        rt.update(|s, _| s.settings_query = rune::TextEdit::new("同步密码"));
        rt.frame(0.0);
        assert!(rt.find("settings-page").is_some());
        assert!(rt.find("settings-search").is_some(), "搜索框有词时出结果页");
        assert!(rt.find("settings-hit-5-同步密码").is_some(), "同步分区命中");
        assert!(
            rt.find("field-同步密码").is_none(),
            "结果页不应同时渲染分区表单"
        );

        // 空结果页：给清空入口。
        rt.update(|s, _| s.settings_query = rune::TextEdit::new("绝对不存在的关键词"));
        rt.frame(0.0);
        assert!(rt.find("settings-search-empty").is_some());
        rt.update(|s, _| s.clear_settings_search());
        rt.frame(0.0);
        assert!(rt.find("settings-search").is_none());

        // 点搜索结果：切分区、清搜索、开始 1.8 秒定位高亮。
        rt.update(|s, _| {
            s.anim_t = 10.0;
            s.locate_setting(5, "同步密码");
        });
        rt.frame(10.0);
        assert_eq!(rt.state.page, crate::state::Page::Settings);
        assert_eq!(rt.state.settings_section, 5);
        assert!(rt.state.settings_query.text.is_empty());
        assert!(rt.find("field-同步密码").is_some());
        assert!(rt.find("settings-search").is_none());
        // 以帧后的实际 anim_t 重新起一次定位，验证 1.8 秒缓出曲线。
        rt.update(|s, _| s.locate_setting(5, "同步密码"));
        assert!(
            (rt.state.settings_located_tint("同步密码") - 1.0).abs() < 0.001,
            "定位起始满强度"
        );
        assert_eq!(rt.state.settings_located_tint("服务器地址"), 0.0);
        assert!(rt.state.tick_settings_located(), "1.8 秒内续帧");
        let start = rt.state.anim_t;
        rt.state.anim_t = start + 0.9;
        let mid = rt.state.settings_located_tint("同步密码");
        assert!(mid > 0.0 && mid < 1.0, "缓出中段：{mid}");
        rt.state.anim_t = start + 2.0;
        assert_eq!(rt.state.settings_located_tint("同步密码"), 0.0);
        assert!(!rt.state.tick_settings_located());
        assert!(rt.state.settings_located.is_none(), "走完自动清空");
    }

    /// 设置搜索动态目录：日志文件/模板等运行时行可检索并定位到对应分区行。
    #[test]
    fn settings_search_indexes_dynamic_rows() {
        let mut snapshot = crate::service::Snapshot::default();
        snapshot
            .templates
            .push(orbit_core::models::business::TodoTemplate {
                id: 1,
                uuid: "tpl-1".to_string(),
                name: "周报模板".to_string(),
                payload: r#"{"title":"周报"}"#.to_string(),
                sort_order: 0,
                is_deleted: 0,
                created_at: 0,
                updated_at: 0,
                deleted_at: None,
                version: 1,
            });
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.settings_data = Some(crate::service::SettingsData::default());
        state.log_overview = Some(crate::service::LogOverview {
            dir: "logs".to_string(),
            readable: true,
            reason: None,
            files: vec![crate::service::LogFileView {
                name: "orbit-rune-2026-12-19.log".to_string(),
                size_bytes: 2048,
                modified_ms: 0,
            }],
        });
        state.page = crate::state::Page::Settings;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-settings-dyn-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);

        rt.update(|s, _| s.settings_query = rune::TextEdit::new("orbit-rune-2026-12-19"));
        rt.frame(0.0);
        assert!(
            rt.find("settings-hit-11-orbit-rune-2026-12-19.log")
                .is_some(),
            "日志文件名应进入设置搜索"
        );

        rt.update(|s, _| s.settings_query = rune::TextEdit::new("周报模板"));
        rt.frame(0.0);
        assert!(
            rt.find("settings-hit-8-周报模板").is_some(),
            "模板名应进入设置搜索"
        );

        // 关于页条目已不在设置搜索目录中（关于页独立承载）。
        rt.update(|s, _| s.settings_query = rune::TextEdit::new("rune-kit"));
        rt.frame(0.0);
        assert!(
            rt.find("settings-search-empty").is_some(),
            "OSS 组件不再命中设置搜索"
        );
    }

    /// 字段级错误：顶部提示与错误同源，落在对应设置行；被成功消息替换即隐藏。
    #[test]
    fn settings_validation_error_renders_on_field_row() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 5;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-settings-error-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.update(|s, _| s.set_settings_error(Some("服务器地址"), "请填写服务器地址"));
        rt.frame(0.0);
        assert!(rt.find("settings-message").is_some());
        assert!(rt.find("field-服务器地址").is_some());
        assert_eq!(
            rt.state.settings_error_for("服务器地址"),
            Some("请填写服务器地址")
        );
        assert_eq!(rt.state.settings_error_for("同步密码"), None);

        // 成功消息替换顶部提示后字段错误自动隐藏（不需要逐处清状态）。
        rt.update(|s, _| s.settings_message = Some((true, "同步配置已保存".to_string())));
        assert_eq!(rt.state.settings_error_for("服务器地址"), None);
        // 重新进入分区清空错误与搜索。
        rt.update(|s, _| {
            s.settings_query = rune::TextEdit::new("密码");
            s.open_settings(5);
        });
        assert!(rt.state.settings_error.is_none());
        assert!(rt.state.settings_query.text.is_empty());
        assert!(rt.state.settings_message.is_none());

        // 备份路径错误按分区落到对应行（数据分区「从路径恢复」/ 备份分区「恢复备份」）。
        rt.update(|s, _| {
            s.settings_section = 1;
            s.import_backup();
        });
        assert_eq!(
            rt.state.settings_error_for("从路径恢复"),
            Some("请填写备份文件路径")
        );
        assert_eq!(rt.state.settings_error_for("恢复备份"), None);
        rt.update(|s, _| {
            s.settings_section = 6;
            s.import_backup();
        });
        assert_eq!(
            rt.state.settings_error_for("恢复备份"),
            Some("请填写备份文件路径")
        );
        assert_eq!(rt.state.settings_error_for("从路径恢复"), None);
    }

    /// 看板列虚拟化：单列 300 张卡只挂载视口附近，列头保留全量计数、无 60 张上限出口。
    #[test]
    fn board_virtualizes_large_columns_without_cap() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Todo;
        state.view_mode = crate::state::ViewMode::Board;
        state.quick = crate::state::QuickView::All;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-board-virtual-{}", std::process::id()));
        state.snapshot = Some(crate::service::Snapshot {
            tasks: (1..=300)
                .map(|id| task_item(id, &format!("看板任务 {id}"), 0))
                .collect(),
            all: 300,
            undone: 300,
            ..Default::default()
        });
        state.rebuild_rows();
        state.settings_data = Some(crate::service::SettingsData::default());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("board-card").is_some(), "看板卡容器");
        assert!(rt.find("board-card-1").is_some(), "首屏卡片应挂载");
        assert!(
            rt.find("board-card-300").is_none(),
            "第 300 张卡不在虚拟窗口内，不应构建"
        );
        assert!(
            rt.find("board-count-project:none").is_some(),
            "列头计数（全量 300）仍渲染"
        );
        assert!(
            rt.find("board-more-project:none").is_none(),
            "60 张上限出口已移除"
        );
    }

    /// 详情评论虚拟化：300 条评论全量可滚动，只构建视口附近行，无「显示更多」封顶。
    #[test]
    fn detail_comments_virtualize_large_lists() {
        use orbit_core::api::todo_api::TodoTaskDetail;
        use orbit_core::models::business::{TodoComment, TodoTask};

        let task = TodoTask {
            id: 1,
            uuid: "t1".to_string(),
            title: "大评论任务".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: None,
            version: 1,
        };
        let comments = (1..=300)
            .map(|id| TodoComment {
                id,
                uuid: format!("c{id}"),
                task_id: 1,
                content: format!("评论 {id}"),
                is_deleted: 0,
                created_at: 1_000 + id,
                updated_at: 1_000 + id,
                deleted_at: None,
                version: 1,
            })
            .collect();
        let data = crate::service::DetailData {
            task_id: 1,
            detail: Some(TodoTaskDetail {
                task,
                subtasks: Vec::new(),
                labels: Vec::new(),
                comments,
                relations: Vec::new(),
                reminders: Vec::new(),
            }),
            ..Default::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Todo;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.selected = Some(1);
        state.detail_open = true;
        state.detail_data = Some(data);
        state.data_dir = std::env::temp_dir().join(format!(
            "orbit-rune-comments-virtual-{}",
            std::process::id()
        ));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("detail-comments-section").is_some());
        assert!(
            rt.find("detail-comment-1").is_some(),
            "靠近视口的评论应挂载"
        );
        assert!(
            rt.find("detail-comment-300").is_none(),
            "第 300 条评论不在虚拟窗口内，不应构建"
        );
        assert!(rt.find("comments-more").is_none(), "不再有「显示更多」封顶");
    }

    /// 侧栏项目树跨快照复用：仅任务字段变化时不重建；计数或项目字段变化才重建。
    #[test]
    fn sidebar_project_tree_reuses_across_task_only_snapshots() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Todo;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-sidebar-tree-{}", std::process::id()));
        state.snapshot = Some(crate::service::Snapshot {
            projects: vec![project(7, "u7", "工作", None)],
            project_undone: std::collections::HashMap::from([(7i64, 1i64)]),
            ..Default::default()
        });
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let built = crate::app::project_tree_builds();
        assert!(rt.find("project-7").is_some(), "侧栏项目行渲染");

        // 仅任务字段变化的新快照（snapshot_gen 变，项目/计数未变）：复用旧树。
        rt.update(|s, _| {
            s.snapshot_gen = s.snapshot_gen.wrapping_add(1);
            if let Some(snap) = s.snapshot.as_mut() {
                snap.tasks.push(task_item(1, "新任务", 0));
                snap.all = 1;
            }
        });
        rt.frame(0.0);
        assert_eq!(
            crate::app::project_tree_builds(),
            built,
            "仅任务字段变化的快照不应重建项目树"
        );

        // 项目未完成计数变化 → 重建活动槽。
        rt.update(|s, _| {
            s.snapshot_gen = s.snapshot_gen.wrapping_add(1);
            if let Some(snap) = s.snapshot.as_mut() {
                snap.project_undone.insert(7, 2);
            }
        });
        rt.frame(0.0);
        let after_count = crate::app::project_tree_builds();
        assert!(after_count > built, "计数变化应重建项目树");

        // 项目改名 → 重建。
        rt.update(|s, _| {
            s.snapshot_gen = s.snapshot_gen.wrapping_add(1);
            if let Some(snap) = s.snapshot.as_mut() {
                snap.projects[0].title = "工作（改）".to_string();
            }
        });
        rt.frame(0.0);
        assert!(
            crate::app::project_tree_builds() > after_count,
            "项目改名应重建项目树"
        );
    }

    /// 详情写局部 patch 接入状态层：原地改快照任务行、推进代次、行表重建后投影生效；
    /// 任务不在快照时返回 false 且不动快照（调用方回落整量 reload）。
    #[test]
    fn detail_patch_updates_snapshot_without_full_reload() {
        use orbit_core::api::todo_api::TodoTaskDetail;
        use orbit_core::models::business::TodoTask;

        let task = TodoTask {
            id: 1,
            uuid: "t1".to_string(),
            title: "新标题".to_string(),
            description: Some("新描述".to_string()),
            project_id: None,
            priority: 2,
            status: "doing".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: Some(1_000),
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 25.0,
            position: 1.0,
            is_favorite: 1,
            my_day_date: None,
            duration_minutes: Some(30),
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 2_000,
            deleted_at: None,
            version: 2,
        };
        let data = crate::service::DetailData {
            task_id: 1,
            detail: Some(TodoTaskDetail {
                task,
                subtasks: Vec::new(),
                labels: Vec::new(),
                comments: Vec::new(),
                relations: Vec::new(),
                reminders: Vec::new(),
            }),
            ..Default::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task_item(1, "旧标题", 0)],
            task_by_id: std::collections::HashMap::from([(1i64, 0usize)]),
            all: 1,
            undone: 1,
            ungrouped_undone: 1,
            ..Default::default()
        });
        state.rebuild_rows();
        assert_eq!(&*state.task_refs[0].title, "旧标题");
        assert!(!state.task_refs[0].has_description);

        let generation = state.snapshot_gen;
        assert!(state.apply_detail_patch(&data));
        assert_eq!(state.snapshot_gen, generation.wrapping_add(1));
        let snapshot = state.snapshot.as_ref().unwrap();
        assert_eq!(snapshot.tasks[0].title, "新标题");
        assert_eq!(snapshot.tasks[0].description.as_deref(), Some("新描述"));
        assert_eq!(snapshot.tasks[0].status, "doing");
        assert_eq!(snapshot.tasks[0].percent_done, 25.0);
        assert_eq!(snapshot.tasks[0].start_date, Some(1_000));
        assert_eq!(snapshot.tasks[0].duration_minutes, Some(30));
        assert_eq!(snapshot.undone, 1);

        // 代次推进后 rebuild_rows 重建 TaskRef 投影（行表里能看到新值）。
        state.rebuild_rows();
        assert_eq!(&*state.task_refs[0].title, "新标题");
        assert_eq!(state.task_refs[0].status.as_ref(), "doing");
        assert!(state.task_refs[0].has_description);
        assert_eq!(state.task_refs[0].project, None);

        // 任务不在快照：返回 false 且快照/代次均不变。
        let mut missing = data.clone();
        missing.task_id = 999;
        let generation = state.snapshot_gen;
        assert!(!state.apply_detail_patch(&missing));
        assert_eq!(state.snapshot_gen, generation);
        assert_eq!(state.snapshot.as_ref().unwrap().tasks[0].title, "新标题");
    }

    /// 保存筛选器应用 + 标签/筛选器弹层渲染（R3-1/R3-2）。
    #[test]
    fn saved_filter_applies_and_editor_dialogs_render() {
        use orbit_core::models::business::{TodoSavedFilter, TodoTaskListItem};

        let task = |id: i64, title: &str, done: i32| TodoTaskListItem {
            id,
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 3,
            status: if done == 1 { "done" } else { "pending" }.to_string(),
            done,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        };
        let snapshot = crate::service::Snapshot {
            tasks: vec![task(1, "待处理", 0), task(2, "已完成", 1)],
            all: 2,
            undone: 1,
            done: 1,
            saved_filters: vec![TodoSavedFilter {
                id: 7,
                uuid: "filter-uuid".to_string(),
                name: "只看待处理".to_string(),
                conditions: r#"{"status":"pending"}"#.to_string(),
                sort_order: 1,
                is_deleted: 0,
                created_at: 1,
                updated_at: 1,
                deleted_at: None,
                version: 1,
            }],
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.rebuild_rows();

        state.apply_saved_filter(7);
        assert_eq!(state.task_refs.len(), 1, "筛选后仅剩待处理");
        assert_eq!(state.task_refs[0].title.as_ref(), "待处理");
        assert_eq!(state.view_title(), "只看待处理");

        state.clear_saved_filter();
        assert_eq!(state.task_refs.len(), 2);

        state.open_label_manager();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("label-manager").is_some(), "标签管理弹层");
        assert!(rt.find("label-swatches").is_some(), "色板");
    }

    /// 筛选器编辑弹层 14 键控件齐备，侧栏筛选器组可见。
    #[test]
    fn filter_editor_and_sidebar_render_condition_controls() {
        use orbit_core::models::business::TodoSavedFilter;

        let snapshot = crate::service::Snapshot {
            saved_filters: vec![TodoSavedFilter {
                id: 3,
                uuid: "f".to_string(),
                name: "我的筛选".to_string(),
                conditions: r#"{"priority_min":3,"due_within_days":7}"#.to_string(),
                sort_order: 1,
                is_deleted: 0,
                created_at: 1,
                updated_at: 1,
                deleted_at: None,
                version: 1,
            }],
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.open_filter_editor();
        assert!(state.filter_editor.open, "state open");
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "filter-editor",
            "filter-status",
            "filter-priority",
            "filter-due",
            "filter-projects",
            "filter-labels",
            "filter-has-reminder",
            "filter-has-attachment",
            "filter-has-subtask",
            "filter-project-any",
            "filter-label-any",
            "filter-due-from",
            "filter-due-until",
            "filter-created-from",
            "filter-done-from",
            "filter-save",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        assert!(rt.find("filter-3").is_some(), "侧栏筛选器行");
        assert!(rt.find("filter-edit-3").is_some(), "侧栏筛选器编辑入口");
    }

    /// 保存筛选器：项目候选全量（不截前 20）且「任意」chip 清空多选。
    #[test]
    fn filter_editor_lists_all_projects_and_any_chip_clears() {
        let mut snapshot = crate::service::Snapshot::default();
        for i in 1..=22 {
            snapshot
                .projects
                .push(project(i, &format!("u-{i}"), &format!("项目{i}"), None));
        }
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.open_filter_editor();
        state.filter_editor.projects.insert(1);
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("filter-project-22").is_some(), "项目候选不截前 20");
        let (x, y) = rt.find("filter-project-any").expect("任意项目 chip");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.state.filter_editor.projects.is_empty(),
            "任意应清空项目选择"
        );
    }

    /// 保存筛选器：四个日期字段走日期选择器（仅日期，写回 YYYY-MM-DD）并支持清除。
    #[test]
    fn filter_editor_date_picker_writes_back_local_date() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.open_filter_editor();
        state.set_filter_due_range(3);
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("filter-due-from").expect("截止起日期钮");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.find("date-picker-card").is_some(), "日期选择弹层应打开");
        assert!(
            rt.find("picker-hour-input").is_none(),
            "筛选器日期字段只取日期，不应渲染时分输入"
        );
        let (x, y) = rt.find("picker-confirm").expect("确定");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        let picked = rt.state.filter_editor.due_from.text.clone();
        assert!(
            crate::logic::parse_local_date(&picked).is_some(),
            "应写回 YYYY-MM-DD：{picked}"
        );
        assert_eq!(
            rt.state.filter_editor.due_range, 0,
            "自定义截止区间清空快捷档"
        );
        assert!(
            rt.find("filter-due-from-clear").is_some(),
            "有值时显示清除钮"
        );
        let (x, y) = rt.find("filter-due-from-clear").expect("清除日期");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.state.filter_editor.due_from.text.is_empty(),
            "清除日期字段"
        );
    }

    /// 列表行关联数量徽标：relation_counts 命中显示 LINK + 数量。
    #[test]
    fn list_row_renders_relation_count_badge() {
        let mut snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "有关联的任务", 0)],
            all: 1,
            undone: 1,
            ..crate::service::Snapshot::default()
        };
        snapshot.relation_task_ids.insert(1);
        snapshot.relation_counts.insert(1, 3);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("relation-1").is_some(), "列表行应显示关联数量徽标");
    }

    /// 侧栏已归档组默认折叠、点击展开；筛选器截止快捷档与自定义区间互斥。
    #[test]
    fn sidebar_archived_collapse_and_filter_due_exclusion() {
        let mut archived = project(9, "uuid-archived", "旧项目", None);
        archived.is_archived = 1;
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            archived_projects: vec![archived],
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("sidebar-archived-toggle").is_some(), "已归档组头");
        assert!(rt.find("project-9").is_none(), "默认折叠不渲染归档项目");
        let (x, y) = rt.find("sidebar-archived-toggle").expect("archived toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.find("project-9").is_some(), "展开后显示归档项目");

        let mut state = State::default();
        state.open_filter_editor();
        state.set_filter_due_range(3);
        state.filter_editor.due_from = rune::TextEdit::new("2026-01-01");
        state.filter_due_from();
        assert_eq!(state.filter_editor.due_range, 0, "自定义区间应清空快捷档");
        state.set_filter_due_range(2);
        assert_eq!(state.filter_editor.due_range, 2);
        assert!(
            state.filter_editor.due_from.text.is_empty()
                && state.filter_editor.due_until.text.is_empty(),
            "选择快捷档应清空自定义区间"
        );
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
            "detail-relations-section",
            "detail-reminder-presets",
        ] {
            assert!(rt.find(key).is_some(), "{key}");
        }
        rt.update(|s, _| {
            s.detail_repeat_open = true;
            s.repeat_draft_mode = 2;
        });
        rt.frame(0.0);
        for key in ["detail-repeat-editor", "repeat-mode-2", "repeat-save"] {
            assert!(rt.find(key).is_some(), "{key}");
        }

        tokio_rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 新建/快速添加共用日期选择器：提醒目标写回与清除（自定义提醒时刻）。
    #[test]
    fn reminder_date_picker_targets_write_back_and_clear() {
        let mut state = State::default();
        let tomorrow = crate::logic::day_start(crate::logic::now_ms()) + 86_400_000;
        state.open_date_picker(crate::state::DateTarget::QaReminder, None);
        state.date_picker_select(tomorrow);
        state.date_picker_hour(0);
        state.date_picker_minute(0);
        state.date_picker_confirm();
        let picked = state.qa_reminder.expect("快速添加提醒应写回");
        assert_eq!(picked, tomorrow + 18 * 3_600_000);
        state.open_date_picker(crate::state::DateTarget::QaReminder, Some(picked));
        state.date_picker_clear();
        assert!(state.qa_reminder.is_none(), "清除后快速添加提醒应为空");

        state.open_date_picker(crate::state::DateTarget::CreateReminder, None);
        state.date_picker_select(tomorrow);
        state.date_picker_confirm();
        let picked = state.create_reminder.expect("新建提醒应写回");
        assert_eq!(picked, tomorrow + 18 * 3_600_000);
        state.open_date_picker(crate::state::DateTarget::CreateReminder, Some(picked));
        state.date_picker_clear();
        assert!(state.create_reminder.is_none(), "清除后新建提醒应为空");
    }

    /// 新建抽屉内联新建标签：同名标签直接选中（不重复落库）。
    #[test]
    fn create_drawer_inline_label_selects_existing() {
        let mut state = State::default();
        state.snapshot = Some(crate::service::Snapshot {
            labels: vec![orbit_core::models::business::TodoLabel {
                id: 7,
                uuid: "u-7".to_string(),
                title: "工作".to_string(),
                hex_color: "#3b82f6".to_string(),
                is_deleted: 0,
                created_at: 0,
                updated_at: 0,
                deleted_at: None,
                version: 1,
            }],
            ..crate::service::Snapshot::default()
        });
        state.create_label_input = rune::TextEdit::new("工作");
        state.create_label_inline();
        assert!(state.create_labels.contains(&7), "同名标签应自动勾选");
        assert!(state.create_label_input.text.is_empty(), "输入框应清空");
    }

    /// 断开同步/明文导出走普通二次确认弹层（取消不触发任何写路径）。
    #[test]
    fn simple_confirm_gates_disconnect_and_plaintext_export() {
        let mut rt = boot();
        rt.update(|s, _| s.ask_disconnect_sync());
        rt.frame(0.0);
        assert!(
            rt.find("simple-confirm-modal").is_some(),
            "断开同步确认弹层"
        );
        assert!(rt.find("simple-confirm-ok").is_some());
        assert_eq!(
            rt.state.simple_confirm.as_ref().map(|confirm| confirm.kind),
            Some("disconnect")
        );
        let (x, y) = rt.find("simple-confirm-cancel").expect("cancel button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.simple_confirm.is_none(), "取消应关闭弹层");

        rt.update(|s, _| s.ask_plaintext_export(true));
        rt.frame(0.0);
        assert!(rt.find("simple-confirm-modal").is_some());
        assert_eq!(
            rt.state
                .simple_confirm
                .as_ref()
                .map(|confirm| (confirm.kind, confirm.aux)),
            Some(("plaintext-export", true))
        );
        rt.update(|s, _| s.cancel_simple_confirm());
        rt.frame(0.0);
        assert!(rt.find("simple-confirm-modal").is_none());
    }

    /// 诊断本地未使用附件逐项勾选与列表渲染；日历设置按年缓存分组。
    #[test]
    fn diagnostics_unused_attachments_and_holiday_cache_rows() {
        use orbit_core::api::asset_api::UnusedAttachmentView;
        use orbit_core::api::holiday_api::HolidayInfo;
        let items = vec![
            UnusedAttachmentView {
                hash: "hash-a".to_string(),
                original_name: "设计稿.png".to_string(),
                mime_type: "image/png".to_string(),
                size_bytes: 2048,
                is_uploaded: 1,
                is_local_cached: 1,
                created_at: 1,
            },
            UnusedAttachmentView {
                hash: "hash-b".to_string(),
                original_name: "报告.pdf".to_string(),
                mime_type: "application/pdf".to_string(),
                size_bytes: 4096,
                is_uploaded: 0,
                is_local_cached: 1,
                created_at: 2,
            },
        ];
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 11;
        state.unused_attachments = Some(items);
        state.select_all_unused_attachments();
        assert_eq!(state.unused_attachments_checked.len(), 2, "全选应覆盖全部");
        state.toggle_unused_attachment("hash-a");
        assert_eq!(state.unused_attachments_checked.len(), 1);
        assert!(!state.unused_attachments_checked.contains("hash-a"));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "action-本地未使用附件",
            "unused-att-hash-a",
            "unused-att-hash-b",
            "unused-att-check-hash-a",
        ] {
            assert!(rt.find(key).is_some(), "诊断分区缺少 {key}");
        }

        let mut holiday_state = State::default();
        holiday_state.boot = crate::state::Boot::Ready;
        holiday_state.snapshot = Some(crate::service::Snapshot::default());
        holiday_state.page = crate::state::Page::Settings;
        holiday_state.settings_section = 3;
        holiday_state.settings_data = Some(crate::service::SettingsData {
            holiday_cache: vec![HolidayInfo {
                date: "2026-01-01".to_string(),
                year: 2026,
                is_holiday: true,
                name: "元旦".to_string(),
            }],
            ..crate::service::SettingsData::default()
        });
        holiday_state.rebuild_rows();
        let mut rt = Runtime::new(
            holiday_state,
            app::view,
            (1280.0, 832.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.find("setting-缓存概览").is_some(), "节假日缓存概览");
        assert!(rt.find("action-2026 年").is_some(), "按年更新行");
    }

    /// 云端孤儿附件逐项勾选：列表渲染、勾选/全选汇总、5s 冷静期确认、删除后重扫保留横幅。
    #[test]
    fn diagnostics_cloud_orphans_select_delete_and_rescan() {
        use orbit_core::api::cloud_sync_api::{
            CloudUnusedAttachmentView, CloudUnusedDeleteResult, CloudUnusedScanResult,
        };

        let make = |hash: &str, cipher: u64, size: i64, kind: &str, name: &str| {
            CloudUnusedAttachmentView {
                hash: hash.to_string(),
                cipher_bytes: cipher,
                last_modified: 1_797_293_600,
                kind: kind.to_string(),
                original_name: name.to_string(),
                size_bytes: size,
                is_local_cached: i32::from(hash == "orphan-a"),
                is_uploaded: 1,
            }
        };
        let scan = CloudUnusedScanResult {
            items: vec![
                make("orphan-a", 2048, 4096, "whole", "设计稿.png"),
                make("orphan-b", 0, 1024, "chunked", ""),
            ],
            epoch: 7,
            min_age_secs: 30 * 86_400,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 11;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.cloud_orphans = Some(scan.clone());
        state.rebuild_rows();
        // 诊断分区行数较多：用加高视口让云端孤儿清单全部落在可点击区域。
        let mut rt = Runtime::new(state, app::view, (1280.0, 1600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "action-云端孤儿附件",
            "action-已选云端孤儿",
            "cloud-orphan-orphan-a",
            "cloud-orphan-orphan-b",
            "cloud-orphan-check-orphan-a",
            "cloud-orphan-check-orphan-b",
            "action-删除全部云端孤儿",
        ] {
            assert!(rt.find(key).is_some(), "诊断分区缺少 {key}");
        }
        assert!(
            rt.find("action-删除已选云端孤儿").is_none(),
            "未勾选时不显示删除已选行"
        );

        let (x, y) = rt
            .find("cloud-orphan-check-orphan-a")
            .expect("orphan checkbox");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.cloud_orphans_checked.contains("orphan-a"));
        assert_eq!(rt.state.cloud_orphans_selection(), (1, 2048, false));
        assert!(
            rt.find("action-删除已选云端孤儿").is_some(),
            "勾选后出现删除已选行"
        );

        rt.update(|s, _| s.toggle_all_cloud_orphans());
        assert_eq!(rt.state.cloud_orphans_selection(), (2, 3072, true));
        rt.update(|s, _| s.toggle_all_cloud_orphans());
        assert_eq!(rt.state.cloud_orphans_selection(), (0, 0, false));

        // 已选删除走 5 秒冷静期：标题/文案与 Tauri 同口径，取消不触发删除。
        rt.update(|s, _| {
            s.toggle_cloud_orphan("orphan-b");
            s.ask_delete_selected_cloud_orphans();
        });
        let danger = rt.state.danger.as_ref().expect("danger confirm");
        assert_eq!(danger.kind, "orphans");
        assert_eq!(danger.title, "永久删除云端附件");
        assert!(danger.message.contains("1 个附件对象"));
        assert!(danger.message.contains("1.0 KB"));
        assert!(danger.message.contains("永久丢失"));
        assert!(rt.state.danger_remaining() > 0, "确认钮在冷静期内禁用");
        rt.update(|s, _| s.cancel_danger());
        assert!(rt.state.danger.is_none());
        assert!(rt.state.cloud_orphans.is_some());

        rt.update(|s, _| s.ask_delete_all_cloud_orphans());
        let danger = rt.state.danger.as_ref().expect("danger confirm all");
        assert_eq!(danger.kind, "orphans-all");
        assert!(danger.message.contains("全部 2 个附件对象"));
        rt.update(|s, _| s.cancel_danger());

        // 删除成功：清空清单、横幅保留结果、随后重扫恢复。
        let requested = vec!["orphan-a".to_string()];
        let deleted = CloudUnusedDeleteResult {
            deleted_assets: 1,
            deleted_objects: 2,
            skipped_referenced: 0,
            local_rows_cleaned: 1,
            stale_manifest: false,
            errors: Vec::new(),
        };
        rt.update(|s, _| {
            s.cloud_orphans_checked.insert("orphan-a".to_string());
            s.apply(crate::service::Msg::CloudOrphansDeleted(Box::new((
                requested.clone(),
                Ok(deleted.clone()),
            ))));
        });
        assert!(rt.state.cloud_orphans.is_none(), "删除成功后清空旧清单");
        assert!(rt.state.cloud_orphans_checked.is_empty());
        assert_eq!(
            rt.state.cloud_orphans_rescan_notice,
            Some((true, rt.state.settings_message.clone().unwrap().1.clone()))
        );
        assert!(
            rt.state
                .settings_message
                .as_ref()
                .is_some_and(|(ok, message)| *ok && message.contains("已清理 1 个云端附件"))
        );
        rt.update(|s, _| {
            s.apply(crate::service::Msg::CloudOrphans(Box::new(
                Ok(scan.clone()),
            )));
        });
        assert!(rt.state.cloud_orphans.is_some(), "重扫后恢复清单");
        assert!(rt.state.cloud_orphans_rescan_notice.is_none());
        assert!(
            rt.state
                .settings_message
                .as_ref()
                .is_some_and(|(ok, message)| *ok && message.contains("已清理 1 个云端附件")),
            "重扫不覆盖删除结果横幅"
        );

        // stale manifest：标记失败并提示重扫，清单清空。
        rt.update(|s, _| {
            s.apply(crate::service::Msg::CloudOrphansDeleted(Box::new((
                vec!["orphan-b".to_string()],
                Ok(CloudUnusedDeleteResult {
                    stale_manifest: true,
                    ..deleted.clone()
                }),
            ))));
        });
        assert!(rt.state.cloud_orphans.is_none());
        assert!(
            rt.state
                .settings_message
                .as_ref()
                .is_some_and(|(ok, message)| !*ok && message.contains("云端清单已变化"))
        );
    }

    /// 外观页字体族：输入应用/清除、全局 sans 生效、落盘与共享镜像往返、搜索可命中。
    #[test]
    fn appearance_font_family_applies_clears_and_mirrors_shared() {
        let dir = std::env::temp_dir().join(format!(
            "orbit-rune-font-family-{}-{}",
            std::process::id(),
            crate::logic::now_ms()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 0;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.data_dir = dir.clone();
        state.font_family_input = rune::TextEdit::new("霞鹜文楷, Microsoft YaHei UI");
        state.apply_font_family_input();
        assert_eq!(state.font_family, "霞鹜文楷, Microsoft YaHei UI");
        assert_eq!(
            crate::theme::font_family(),
            rune::Family::Named("霞鹜文楷, Microsoft YaHei UI")
        );
        assert_eq!(
            crate::theme::style(crate::theme::TEXT_UI).family,
            rune::Family::Named("霞鹜文楷, Microsoft YaHei UI")
        );
        let prefs = crate::settings::load(&dir);
        assert_eq!(
            prefs.font_family.as_deref(),
            Some("霞鹜文楷, Microsoft YaHei UI")
        );
        let shared = orbit_core::api::ui_preferences_api::read(&dir)
            .expect("read shared")
            .expect("shared exists");
        assert_eq!(
            shared.values.get("font_family").map(String::as_str),
            Some("霞鹜文楷, Microsoft YaHei UI")
        );

        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "field-字体族",
            "font-family-input",
            "font-family-apply",
            "font-family-clear",
        ] {
            assert!(rt.find(key).is_some(), "外观页缺少 {key}");
        }
        let (x, y) = rt.find("font-family-clear").expect("clear button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.font_family.is_empty(), "清除后应回到系统默认");
        assert_eq!(crate::theme::font_family(), rune::Family::Sans);
        let prefs = crate::settings::load(&dir);
        assert_eq!(prefs.font_family.as_deref(), Some(""), "显式清空写空串镜像");
        let shared = orbit_core::api::ui_preferences_api::read(&dir)
            .expect("read shared")
            .expect("shared exists");
        assert_eq!(
            shared.values.get("font_family").map(String::as_str),
            Some("")
        );
        crate::theme::set_font_family("");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// DEV-only 测试数据区：规模分段/两步确认/取消；池未就绪时给出提示；清除需第二步。
    #[test]
    fn diagnostics_dev_seed_two_step_confirm_and_scale() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 12;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.set_dev_seed_tasks(5_000);
        state.rebuild_rows();
        // 诊断卡片在测试中行数较多，加高视口确保开发区整段可见。
        let mut rt = Runtime::new(state, app::view, (1280.0, 2200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "setting-测试数据（仅开发构建）",
            "setting-生成规模",
            "action-生成示例数据",
            "action-清除示例数据",
        ] {
            assert!(rt.find(key).is_some(), "诊断分区缺少 {key}");
        }
        assert!(
            rt.find("dev-seed-confirm-row").is_none(),
            "未发起操作时不应显示两步确认区"
        );
        assert_eq!(rt.state.dev_seed_tasks, 5_000);

        rt.update(|s, _| s.ask_dev_seed(false));
        rt.frame(0.0);
        assert!(rt.find("dev-seed-confirm-row").is_some());
        assert!(rt.find("dev-seed-cancel").is_some());
        assert!(rt.find("dev-seed-confirm").is_some());
        assert_eq!(rt.state.dev_seed_confirm, Some((false, 1)));
        rt.update(|s, _| s.confirm_dev_seed_step());
        assert_eq!(
            rt.state.dev_seed_confirm,
            Some((false, 2)),
            "第一步进第二步"
        );
        rt.update(|s, _| s.cancel_dev_seed_confirm());
        assert!(rt.state.dev_seed_confirm.is_none());

        // 第二步确认后执行：测试无数据库池 → 给出可读错误而不崩溃。
        rt.update(|s, _| {
            s.ask_dev_seed(true);
            s.confirm_dev_seed_step();
            s.confirm_dev_seed_step();
        });
        assert!(rt.state.dev_seed_confirm.is_none());
        assert!(!rt.state.dev_seed_busy);
        assert_eq!(
            rt.state.settings_message,
            Some((false, "数据库尚未就绪".to_string()))
        );

        // apply 结果消息格式化（成功/失败）。
        rt.update(|s, _| {
            s.apply(crate::service::Msg::DevSeedDone {
                clear: false,
                result: Ok((123, 45, 10)),
            });
        });
        assert!(
            rt.state
                .settings_message
                .as_ref()
                .is_some_and(|(ok, message)| *ok
                    && message.contains("已写入 123 行")
                    && message.contains("先清掉上一批 10 行"))
        );
        rt.update(|s, _| {
            s.apply(crate::service::Msg::DevSeedDone {
                clear: true,
                result: Err("boom".to_string()),
            });
        });
        assert!(
            rt.state
                .settings_message
                .as_ref()
                .is_some_and(|(ok, message)| !*ok && message.contains("清除测试数据失败：boom"))
        );
    }

    /// 表格排序方向/分组折叠/项目折叠跨 save_prefs → load_synced 与共享镜像一致性回归。
    #[test]
    fn preferences_persist_table_sort_and_collapsed_state() {
        let dir = std::env::temp_dir().join(format!(
            "orbit-rune-prefs-{}-{}",
            std::process::id(),
            crate::logic::now_ms()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut state = State::default();
        state.data_dir = dir.clone();
        state.table_sort_desc = true;
        state.collapsed = ["overdue", "planned-今天", "done-7"]
            .into_iter()
            .map(str::to_string)
            .collect();
        state.collapsed_projects = [3, 9].into_iter().collect();
        state.font_family = "霞鹜文楷".to_string();
        crate::state::save_prefs(&state);

        let prefs = crate::settings::load_synced(&dir);
        assert_eq!(prefs.table_sort_desc, Some(true));
        let groups = prefs.collapsed_groups.as_ref().expect("groups");
        for key in ["overdue", "planned-今天", "done-7"] {
            assert!(groups.iter().any(|item| item == key), "缺折叠组 {key}");
        }
        assert_eq!(prefs.collapsed_projects, Some(vec![3, 9]));
        assert_eq!(prefs.font_family.as_deref(), Some("霞鹜文楷"));

        let shared = orbit_core::api::ui_preferences_api::read(&dir)
            .expect("read shared")
            .expect("shared exists");
        assert_eq!(
            shared.values.get("todo_sort_dir").map(String::as_str),
            Some("desc")
        );
        assert_eq!(
            shared
                .values
                .get("todo_section_collapsed")
                .map(String::as_str),
            Some("overdue")
        );
        assert_eq!(
            shared
                .values
                .get("todo_planned_collapsed")
                .map(String::as_str),
            Some("today")
        );
        assert_eq!(
            shared.values.get("font_family").map(String::as_str),
            Some("霞鹜文楷")
        );

        // 重新读共享值能还原到 Prefs（跨壳另一方向）。
        let mut restored = crate::settings::Prefs::default();
        let values: std::collections::BTreeMap<String, String> =
            shared.values.into_iter().collect();
        crate::settings::apply_shared_values(&mut restored, &values);
        assert_eq!(restored.table_sort_desc, Some(true));
        assert!(
            restored
                .collapsed_groups
                .as_ref()
                .is_some_and(|groups| groups.iter().any(|g| g == "planned-今天"))
        );
        assert_eq!(restored.font_family.as_deref(), Some("霞鹜文楷"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 设置搜索缓存：同查询同数据复用，数据变化/清空失效；静态与动态目录均可命中。
    #[test]
    fn settings_search_cache_reuses_and_invalidates() {
        use orbit_core::full_sync_backup::backup_repository::BackupEntry;

        let backup = |name: &str, size: u64| BackupEntry {
            filename: name.to_string(),
            file_path: std::path::PathBuf::from(format!("/backups/{name}")),
            file_size: size,
            modified_at: 1,
        };
        let mut state = State::default();
        state.settings_query = rune::TextEdit::new("字体族");
        let hits = crate::views::settings::cached_settings_hits(&state);
        assert!(
            hits.iter()
                .any(|hit| hit.title == "字体族" && hit.section == 0),
            "字体族应出现在设置搜索静态目录"
        );
        assert!(state.settings_search_cache.borrow().is_some());

        let mut data = crate::service::SettingsData::default();
        data.backups.push(backup("alpha.orfullsync", 1024));
        state.settings_data = Some(data);
        state.settings_dynamic_gen = state.settings_dynamic_gen.wrapping_add(1);
        state.settings_query = rune::TextEdit::new("alpha");
        let first = crate::views::settings::cached_settings_hits(&state);
        assert!(first.iter().any(|hit| hit.title == "alpha.orfullsync"));
        assert_eq!(
            state
                .settings_search_cache
                .borrow()
                .as_ref()
                .map(|(query, _, _)| query.as_str()),
            Some("alpha")
        );

        // 同查询同数据：命中缓存，直接复用同一份 Rc（零克隆）。
        let cached = crate::views::settings::cached_settings_hits(&state);
        assert_eq!(cached.len(), first.len());
        assert_eq!(cached[0].title, first[0].title);
        assert!(
            std::rc::Rc::ptr_eq(&cached, &first),
            "同源同查询应复用命中 Rc"
        );

        // 数据变化（多一份备份）→ 动态目录代次变化，缓存失效并重建动态目录。
        if let Some(data) = state.settings_data.as_mut() {
            data.backups.push(backup("alpha-beta.orfullsync", 2048));
        }
        state.settings_dynamic_gen = state.settings_dynamic_gen.wrapping_add(1);
        let refreshed = crate::views::settings::cached_settings_hits(&state);
        assert!(
            refreshed
                .iter()
                .any(|hit| hit.title == "alpha-beta.orfullsync"),
            "动态目录变化后应重新命中新备份"
        );

        // 清空搜索同时丢弃缓存；空查询不命中也不写缓存。
        state.clear_settings_search();
        assert!(state.settings_search_cache.borrow().is_none());
        assert!(crate::views::settings::cached_settings_hits(&state).is_empty());
        assert!(state.settings_search_cache.borrow().is_none());
    }

    /// 恢复确认区渲染表计数与任务样例明细。
    #[test]
    fn restore_preview_shows_table_counts_and_samples() {
        use orbit_core::api::full_sync_backup_api::{BackupPreview, PreviewTask, TaskPreviewStats};
        use orbit_core::full_sync_backup::BackupManifest;
        let mut counts = std::collections::BTreeMap::new();
        counts.insert("todo_tasks".to_string(), 2usize);
        counts.insert("todo_projects".to_string(), 1);
        let manifest = BackupManifest {
            format_version: 1,
            created_at: "2026-12-19T00:00:00Z".to_string(),
            created_at_ts: 1_700_000_000,
            app_version: "0.1.4".to_string(),
            device_id: "dev-1".to_string(),
            device_name: None,
            schema_version: 30,
            table_counts: counts,
        };
        let preview = BackupPreview {
            manifest,
            sample_tasks: vec![PreviewTask {
                title: "样例任务".to_string(),
                status: "pending".to_string(),
                done: false,
                due_date: None,
                priority: 3,
                project: Some("收件箱".to_string()),
                is_deleted: false,
            }],
            task_stats: TaskPreviewStats {
                total: 2,
                alive: 2,
                done: 0,
                deleted: 0,
            },
            schema_mismatch: false,
            current_schema_version: 30,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Settings;
        state.settings_section = 1;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.pending_restore = Some(crate::state::PendingRestore {
            label: "demo.orfullsync".to_string(),
            source: crate::state::RestoreSource::Local(std::path::PathBuf::from("demo")),
            preview,
        });
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "restore-confirm-body",
            "restore-table-counts",
            "restore-sample",
            "restore-sample-tasks",
            "restore-cancel",
            "restore-confirm",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 完整新建抽屉：动作行/快捷键入口渲染表单，Esc 关闭。
    #[test]
    fn create_drawer_renders_full_form() {
        let mut rt = boot();
        rt.update(|s, tx| s.open_create(tx));
        rt.frame(0.0);
        for key in [
            "create-drawer",
            "create-title",
            "create-desc",
            "create-due",
            "create-priority-3",
            "create-project",
            "create-repeat",
            "create-subtasks",
            "create-label-input",
            "create-label-add",
            "create-submit",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        // 重复行展开完整编辑器（与详情同源；键带 create- 前缀避免同屏重键）。
        let (x, y) = rt.find("create-repeat").expect("repeat row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.find("create-repeat-editor").is_some(),
            "重复编辑器应展开"
        );
        assert!(rt.find("create-repeat-mode-2").is_some());
        let (x, y) = rt.find("create-repeat").expect("repeat row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.find("create-repeat-editor").is_none(),
            "重复编辑器应收起"
        );

        rt.update(|s, _| s.close_create());
        rt.frame(0.0);
        assert!(rt.find("create-drawer").is_none());
    }

    #[test]
    fn create_repeat_draft_maps_workday_to_weekly_columns() {
        let mut rt = boot();
        rt.update(|s, tx| s.open_create(tx));
        rt.update(|s, _| {
            s.toggle_create_repeat();
            s.set_repeat_draft_mode(3); // 工作日
            s.save_repeat_draft();
        });
        let columns = rt.state.create_repeat.columns();
        assert_eq!((columns.mode, columns.weekdays), (2, 0b0011111));
        assert_eq!(rt.state.create_repeat.summary(), "工作日");
        assert!(!rt.state.create_repeat_open, "保存后应收起编辑器");

        // 再次展开载入草稿 → 切到每月第 N 个周X → 收敛单 bit。
        rt.update(|s, _| {
            s.toggle_create_repeat();
            s.set_repeat_draft_mode(4);
            s.set_repeat_month_mode(1);
            s.toggle_repeat_weekday(2);
            s.set_repeat_nth_week(6);
        });
        let (slot, month_mode, weekdays, nth) = (
            rt.state.repeat_draft_mode,
            rt.state.repeat_draft_month_mode,
            rt.state.repeat_draft_weekdays,
            rt.state.repeat_draft_nth_week,
        );
        assert_eq!((slot, month_mode, weekdays, nth), (4, 1, 1 << 2, 6));
        rt.update(|s, _| s.save_repeat_draft());
        let columns = rt.state.create_repeat.columns();
        assert_eq!(
            (
                columns.mode,
                columns.weekdays,
                columns.month_mode,
                columns.nth_week
            ),
            (3, 1 << 2, 1, 6)
        );
    }

    /// 项目树：parent_uuid 嵌套 + 折叠隐藏子树 + 归档分区。
    #[test]
    fn sidebar_project_tree_nests_and_collapses() {
        let snapshot = crate::service::Snapshot {
            projects: vec![
                project(1, "uuid-parent", "父项目", None),
                project(2, "uuid-child", "子项目", Some("uuid-parent")),
            ],
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("project-1").is_some(), "父项目");
        assert!(rt.find("project-2").is_some(), "子项目");
        rt.update(|s, _| {
            s.collapsed_projects.insert(1);
        });
        rt.frame(0.0);
        assert!(rt.find("project-1").is_some(), "折叠后父项目仍在");
        assert!(rt.find("project-2").is_none(), "折叠后子项目隐藏");
    }

    /// 键盘导航：光标在可见行间移动并同步选中。
    #[test]
    fn keyboard_navigation_moves_cursor() {
        let snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "甲", 0), task_item(2, "乙", 0)],
            all: 2,
            undone: 2,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|s, tx| s.move_cursor(1, tx));
        assert_eq!(rt.state.cursor, Some(1));
        rt.update(|s, tx| s.move_cursor(1, tx));
        assert_eq!(rt.state.cursor, Some(2));
        assert_eq!(rt.state.selected, Some(2));
    }

    /// 设置「通知」分区：最近通知历史逐行 + 清空入口。
    #[test]
    fn notification_history_section_renders_rows() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 10;
        state.notifications = vec![orbit_core::api::notification_log_api::NotificationLogRow {
            id: 1,
            kind: "reminder_due".to_string(),
            task_id: Some(7),
            task_title: "提交周报".to_string(),
            reminder_id: None,
            payload: "{}".to_string(),
            created_at: 1_700_000_000_000,
        }];
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "notification-section",
            "notification-history",
            "notification-1",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        assert!(rt.find("notif-clear").is_some(), "清空入口");
    }

    /// CSV 导入弹层：四档预设 + 预览行 + 统计 + 确认/取消。
    #[test]
    fn csv_import_modal_renders_preview() {
        use orbit_core::api::csv_import_api::{CsvImportPreview, CsvImportRow, CsvImportStats};
        use orbit_core::models::business::TodoTaskCreateInput;

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 1;
        state.csv_import = crate::state::CsvImportState {
            open: true,
            file_name: "demo.csv".to_string(),
            content: "title\n示例任务".to_string(),
            preset: "orbit".to_string(),
            preview: Some(CsvImportPreview {
                preset: "orbit".to_string(),
                rows: vec![CsvImportRow {
                    source_line: 2,
                    project_title: None,
                    labels: vec!["工作".to_string()],
                    input: TodoTaskCreateInput {
                        title: "示例任务".to_string(),
                        ..Default::default()
                    },
                    skip_reason: None,
                }],
                stats: CsvImportStats {
                    success: 1,
                    notes: vec!["第 3 行：标题为空，已跳过".to_string()],
                    ..Default::default()
                },
            }),
            result: None,
            busy: false,
            error: None,
            job_id: None,
            processed: 0,
            total: None,
            cancelling: false,
        };
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "csv-import-modal",
            "csv-preset-opt-0",
            "csv-preset-opt-1",
            "csv-preset-opt-2",
            "csv-preset-opt-3",
            "csv-preview-stats",
            "csv-preview-notes",
            "csv-row-labels-2",
            "csv-confirm",
            "csv-cancel",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        rt.update(|s, _| s.close_csv_import());
        rt.frame(0.0);
        assert!(rt.find("csv-import-modal").is_none(), "关闭后弹层移除");
    }

    /// 同步 KeyMismatch 恢复面板：密钥包导入与以本机为准两个出口都在。
    #[test]
    fn sync_recovery_panel_renders_recovery_actions() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 5;
        state.sync_key_mismatch = true;
        state.sync_recovery_message = Some("[key_mismatch] 云端密钥不一致".to_string());
        state.sync_bundle_pending = Some(("bundle.json".to_string(), "{}".to_string()));
        state.sync_rekey_confirm = false;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "sync-recovery",
            "sync-bundle-pick",
            "sync-bundle-import",
            "sync-bundle-password",
            "sync-rekey",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 主密码启用/清除后的进程内重启：旧池丢弃，回到解锁页。
    #[test]
    fn reboot_message_discards_pool_and_returns_to_unlock() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.event_pump_started = true;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|s, _| {
            s.apply(crate::service::Msg::Reboot(Box::new(
                crate::service::BootOutcome::UnlockRequired,
            )))
        });
        rt.frame(0.0);
        assert_eq!(rt.state.boot, crate::state::Boot::Unlock);
        assert!(rt.state.pool.is_none());
        assert!(rt.state.snapshot.is_none());
        assert!(!rt.state.event_pump_started);
        assert!(rt.find("unlock-page").is_some());
    }

    /// `?` 快捷键手册弹层：列表与关闭路径。
    #[test]
    fn shortcut_help_modal_renders() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.shortcut_help_open = true;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in ["shortcut-help", "shortcut-help-list"] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        rt.update(|s, _| s.shortcut_help_open = false);
        rt.frame(0.0);
        assert!(rt.find("shortcut-help").is_none());
    }

    /// Shift 区间多选：从光标锚点按可见行序扩选。
    #[test]
    fn shift_range_selects_multiple_rows() {
        let snapshot = crate::service::Snapshot {
            tasks: vec![
                task_item(1, "甲", 0),
                task_item(2, "乙", 0),
                task_item(3, "丙", 0),
            ],
            all: 3,
            undone: 3,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|s, tx| s.move_cursor_shift(0, tx));
        rt.update(|s, tx| s.move_cursor_shift(1, tx));
        assert!(rt.state.multi_mode);
        assert!(
            rt.state.multi.len() >= 2,
            "至少两行被选中: {:?}",
            rt.state.multi
        );
    }

    /// 视图布局偏好：写 rune_settings.json 后原样读回（R-20）。
    #[test]
    fn layout_prefs_roundtrip() {
        let dir = std::env::temp_dir().join(format!("orbit-rune-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut prefs = crate::settings::Prefs {
            view_mode: Some("table".to_string()),
            quick_view: Some("week".to_string()),
            last_selection: Some("project:2".to_string()),
            board_group: Some("按标签".to_string()),
            table_sort: Some("优先级".to_string()),
            table_widths: Some(vec![96.0, 104.0, 96.0, 96.0, 58.0]),
            table_hidden: Some(vec![false, true, false, false, false]),
            calendar_mode: Some("时间轴".to_string()),
            calendar_span: Some(3),
            autostart: Some(true),
            ..Default::default()
        };
        crate::settings::save(&dir, &prefs);
        let loaded = crate::settings::load(&dir);
        assert_eq!(loaded.view_mode.as_deref(), Some("table"));
        assert_eq!(loaded.quick_view.as_deref(), Some("week"));
        assert_eq!(loaded.last_selection.as_deref(), Some("project:2"));
        assert_eq!(loaded.board_group.as_deref(), Some("按标签"));
        assert_eq!(loaded.table_sort.as_deref(), Some("优先级"));
        assert_eq!(loaded.table_hidden.as_ref().map(|v| v[1]), Some(true));
        assert_eq!(loaded.calendar_span, Some(3));
        assert_eq!(loaded.autostart, Some(true));
        prefs.autostart = Some(false);
        crate::settings::save(&dir, &prefs);
        assert_eq!(crate::settings::load(&dir).autostart, Some(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 退出前选中的项目：首个快照后恢复对应项目视图；项目已删/归档回落全部任务。
    #[test]
    fn last_selection_restores_project_and_falls_back_when_missing() {
        let mut state = State::default();
        state.pending_restore_selection = Some("project:2".to_string());
        state.apply(crate::service::Msg::Snapshot(Box::new(
            snapshot_with_projects(3),
        )));
        assert_eq!(state.project_filter, Some(Some(2)));
        assert_eq!(state.selection_key(), "project:2");
        assert!(
            state
                .project_scope
                .as_ref()
                .is_some_and(|scope| scope.contains(&2))
        );
        assert_eq!(state.page, crate::state::Page::Todo);

        let mut state = State::default();
        state.pending_restore_selection = Some("project:99".to_string());
        state.apply(crate::service::Msg::Snapshot(Box::new(
            snapshot_with_projects(3),
        )));
        assert_eq!(state.project_filter, None);
        assert_eq!(state.selection_key(), "quick:all");

        let mut state = State::default();
        state.pending_restore_selection = Some("ungrouped".to_string());
        state.apply(crate::service::Msg::Snapshot(Box::new(
            snapshot_with_projects(3),
        )));
        assert_eq!(state.project_filter, Some(None));
        assert_eq!(state.selection_key(), "ungrouped");
    }

    /// 日历时间轴档：跨度档、24 小时网格与带时刻任务块。
    #[test]
    fn calendar_timeline_renders_grid_and_blocks() {
        use chrono::TimeZone as _;
        let today = crate::logic::local_today_zero();
        let ten_am = chrono::Local
            .timestamp_millis_opt(today)
            .single()
            .expect("today")
            .date_naive()
            .and_hms_opt(10, 0, 0)
            .expect("10:00")
            .and_local_timezone(chrono::Local)
            .single()
            .expect("local")
            .timestamp_millis();
        let mut task = task_item(1, "十点会议", 0);
        task.start_date = Some(ten_am);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task],
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        state.page = crate::state::Page::Todo;
        state.view_mode = crate::state::ViewMode::Calendar;
        state.calendar_mode = crate::state::CalendarMode::Timeline;
        state.calendar_span = 7;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "cal-timeline-body",
            "cal-span-7",
            "cal-timeline-header",
            "cal-timeline-block-1",
            "cal-timeline-now",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        // 两周跨度 + 最小窗宽：列宽按可用宽自适应，不得横向溢出（表头固定可读）。
        rt.update(|s, _| {
            s.set_calendar_span(14);
            s.viewport_w = 900.0;
            s.viewport_h = 600.0;
        });
        rt.frame(0.0);
        assert!(rt.find("cal-timeline-header").is_some(), "日期表头固定");
        let escapes: Vec<_> = rt
            .overflow_warnings()
            .into_iter()
            .filter(|w| matches!(w.kind, rune::OverflowKind::Escape))
            .collect();
        assert!(
            escapes.is_empty(),
            "两周/900 宽时间轴不应横向溢出：{escapes:?}"
        );
        rt.update(|s, _| s.set_calendar_span(1));
        rt.frame(0.0);
        assert_eq!(rt.state.calendar_span, 1);
    }

    /// 月/周右栏按可见范围聚合（日头 + 任务行），空范围与时间轴空态有占位。
    #[test]
    fn calendar_range_panel_aggregates_month_and_week() {
        let today_due = crate::logic::due_at_local(0, 18);
        let today_day = crate::logic::day_start(today_due);
        let mut task = task_item(1, "今天任务", 0);
        task.due_date = Some(today_due);
        let mut later = task_item(2, "明天任务", 0);
        // 同一本地日两档时刻：避免「今天=月末」时 tomorrow 跨月落出月视图右栏，测试与日历日期脱钩。
        later.due_date = Some(crate::logic::due_at_local(0, 10));
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task, later],
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        state.page = crate::state::Page::Todo;
        state.quick = crate::state::QuickView::All;
        state.view_mode = crate::state::ViewMode::Calendar;
        state.calendar_mode = crate::state::CalendarMode::Month;
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let day_key = format!("cal-range-day-{today_day}");
        for key in [
            "cal-range-panel",
            day_key.as_str(),
            "cal-range-task-1",
            "cal-range-task-2",
            "cal-range-create",
        ] {
            assert!(rt.find(key).is_some(), "月右栏缺少 {key}");
        }
        rt.update(|s, _| s.calendar_mode = crate::state::CalendarMode::Week);
        rt.frame(0.0);
        assert!(rt.find("cal-range-panel").is_some(), "周右栏应存在");
        assert!(rt.find("cal-range-task-1").is_some(), "周右栏应含任务");
        // 空月：右栏显示空态占位；空时间轴显示空态提示。
        rt.update(|s, _| {
            s.snapshot = Some(crate::service::Snapshot::default());
            s.rebuild_rows();
            s.calendar_mode = crate::state::CalendarMode::Month;
        });
        rt.frame(0.0);
        assert!(rt.find("cal-range-empty").is_some(), "空月应显示空态");
        rt.update(|s, _| s.calendar_mode = crate::state::CalendarMode::Timeline);
        rt.frame(0.0);
        assert!(
            rt.find("cal-timeline-empty").is_some(),
            "空时间轴应显示空态提示"
        );
    }

    /// 周回顾：三步向导逐条顺延/整批顺延与完成入口。
    #[test]
    fn weekly_review_modal_renders_steps_and_rows() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.weekly_review = crate::state::WeeklyReviewState {
            open: true,
            step: 0,
            buckets: crate::logic::WeeklyReviewBuckets {
                overdue: vec![(1, "逾期任务".to_string())],
                undated: vec![(2, "无日期任务".to_string())],
                stalled: vec![(3, "停滞任务".to_string())],
            },
            ..crate::state::WeeklyReviewState::default()
        };
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "weekly-review",
            "weekly-row-1",
            "weekly-today-1",
            "weekly-tomorrow-1",
            "weekly-bulk-today",
            "weekly-next",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
        rt.update(|s, _| s.weekly_review_step(2));
        rt.frame(0.0);
        assert!(rt.find("weekly-wake-3").is_some(), "停滞步出动一动");
        assert!(rt.find("weekly-finish").is_some(), "末步为完成");
    }

    /// 规划今天：预览槽位勾选 + 应用/取消。
    #[test]
    fn plan_day_modal_renders_slots_and_apply() {
        use orbit_core::api::day_planner_api::{DayPlan, PlanSlot};
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.plan_day = crate::state::PlanDayState {
            open: true,
            plan: Some(DayPlan {
                slots: vec![PlanSlot {
                    task_id: 1,
                    title: "写周报".to_string(),
                    start_ms: 0,
                    end_ms: 1_800_000,
                    duration_minutes: 30,
                    reason: "高优先级".to_string(),
                }],
                unscheduled: Vec::new(),
                capacity_minutes: 480,
                load_minutes: 30,
                overloaded: false,
                day_start_ms: 0,
            }),
            selected: [1].into_iter().collect(),
            ..crate::state::PlanDayState::default()
        };
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "plan-day",
            "plan-slot-1",
            "plan-check-1",
            "plan-apply",
            "plan-cancel",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 分诊：未分组任务逐条处置的四动作齐备。
    #[test]
    fn triage_modal_renders_actions() {
        let snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "收件箱任务", 0)],
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        state.triage = crate::state::TriageState {
            open: true,
            queue: vec![1],
            ..crate::state::TriageState::default()
        };
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "triage",
            "triage-project",
            "triage-today",
            "triage-skip",
            "triage-delete",
            "triage-close",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 批量标签弹层渲染（空标签也给空态与取消/应用）。
    #[test]
    fn batch_labels_modal_renders() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.batch_labels_open = true;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "batch-labels-modal",
            "batch-labels-card",
            "batch-label-list",
            "batch-label-cancel",
            "batch-label-apply",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 时间轴拖拽纯逻辑：15 分钟吸附、跨列改日、改时长与落库字段口径。
    #[test]
    fn timeslot_drag_logic_snaps_and_patches() {
        use chrono::{Local, TimeZone};

        let at = |hour: u32, minute: u32| {
            Local
                .with_ymd_and_hms(2026, 1, 5, hour, minute, 0)
                .single()
                .expect("local time")
                .timestamp_millis()
        };
        let mut task = task_item(1, "显式排程", 0);
        task.start_date = Some(at(10, 0));
        task.duration_minutes = Some(30);
        let block = crate::logic::task_time_block(&task).expect("block");
        assert_eq!(block.start_ms, at(10, 0));

        // 右移一列 + 下移一小时：次日 11:00。
        let (start, index) =
            crate::logic::resolve_timeslot_move(&block, 0, 7, 120.0, 48.0, 48.0, 120.0);
        assert_eq!(index, 1);
        assert_eq!(start, at(11, 0) + 86_400_000);
        // 底边下拖 24px = +30 分钟。
        assert_eq!(crate::logic::resolve_timeslot_resize(30, 24.0, 48.0), 60);
        // 无变化不写库。
        assert!(crate::logic::timeslot_patch(&task, at(10, 0), 30).is_none());

        // 截止倒推块：只写 due（起点+时长），不种 start。
        let mut derived = task_item(2, "截止倒推", 0);
        derived.due_date = Some(at(18, 0));
        let patch = crate::logic::timeslot_patch(&derived, at(17, 0), 30).expect("patch");
        assert_eq!(patch.start_date, None);
        assert_eq!(patch.due_date, Some(at(17, 30)));

        assert!(!crate::logic::has_time_part(Some(at(0, 0))));
        assert!(crate::logic::has_time_part(Some(at(18, 0))));
    }

    /// 虚拟列表自绘滚动拇指：几何按可见窗比例换算。
    #[test]
    fn virtual_scroll_metrics_follow_visible_window() {
        let mut state = State::default();
        state.list_visible = (10, 30);
        let (offset, max, viewport, thumb) = state.virtual_scroll_metrics(0, 100, 30.0);
        assert!((offset - 300.0).abs() < 0.01);
        assert!((max - 2400.0).abs() < 0.01);
        assert!((viewport - 600.0).abs() < 0.01);
        assert!((thumb - 120.0).abs() < 0.01);
    }

    /// 批量标签：打开时取所选任务标签交集；应用差异不误删非交集项。
    #[test]
    fn batch_labels_seed_from_intersection() {
        let mut snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "A", 0), task_item(2, "B", 0)],
            ..crate::service::Snapshot::default()
        };
        snapshot.task_label_index.insert(1, vec![10, 11]);
        snapshot.task_label_index.insert(2, vec![11, 12]);
        let mut state = State::default();
        state.snapshot = Some(snapshot);
        state.multi.insert(1);
        state.multi.insert(2);
        state.open_batch_labels();
        assert!(state.batch_labels_open);
        assert_eq!(
            state.batch_labels,
            std::collections::HashSet::from([11]),
            "交集只有 11"
        );
        state.toggle_batch_label(12);
        assert!(state.batch_labels.contains(&12));
    }

    /// 日期选择弹层：月历网格、翻月、时分步进与清除/取消/确定齐备。
    #[test]
    fn date_picker_overlay_renders_grid_and_actions() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.open_date_picker(
            crate::state::DateTarget::DetailDue,
            Some(crate::logic::due_at_local(0, 18)),
        );
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "date-picker",
            "date-picker-card",
            "picker-day-0",
            "picker-day-41",
            "picker-prev",
            "picker-next",
            "picker-today",
            "picker-clear",
            "picker-cancel",
            "picker-confirm",
            "picker-hour-prev",
            "picker-hour-next",
            "picker-minute-prev",
            "picker-minute-next",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 批量条跨视图共享：看板多选态也能看到同一操作条。
    #[test]
    fn batch_bar_renders_across_views() {
        let snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "A", 0), task_item(2, "B", 0)],
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.view_mode = crate::state::ViewMode::Board;
        state.multi_mode = true;
        state.multi.insert(1);
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("batch-bar").is_some(), "看板多选态缺少批量条");
        assert!(rt.find("batch-complete").is_some());
        assert!(rt.find("batch-cancel").is_some());
    }

    /// 可见索引缓存随筛选更新，行表代次只增（虚拟行 version 的失效依据）。
    #[test]
    fn visible_indices_cache_tracks_filters_and_generation() {
        let snapshot = crate::service::Snapshot {
            tasks: vec![
                task_item(1, "A", 0),
                task_item(2, "B", 0),
                task_item(3, "C", 1),
            ],
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        assert_eq!(state.visible_task_indices(), &[0, 1, 2]);
        let generation = state.rows_gen;
        state.status_filter = 4;
        state.rebuild_rows();
        // 索引域 = 预过滤后的 task_refs 位置（任务 3 变成唯一元素）。
        assert_eq!(state.visible_task_indices(), &[0], "已完成筛选");
        assert!(state.rows_gen > generation, "行表代次递增");
    }

    /// 全局排序与快捷筛选：标题升序 + 状态筛选只留对应行。
    #[test]
    fn global_sort_and_filters_shape_visible_rows() {
        let mut snapshot = crate::service::Snapshot {
            tasks: vec![
                task_item(1, "B 任务", 0),
                task_item(2, "A 任务", 0),
                task_item(3, "C 任务", 1),
            ],
            ..crate::service::Snapshot::default()
        };
        snapshot.tasks[0].priority = 2;
        snapshot.tasks[1].priority = 1;
        let mut state = State::default();
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.table_sort = crate::state::TableSort::Title;
        state.rebuild_rows();
        let ids = |state: &State| -> Vec<i64> {
            state
                .rows
                .iter()
                .filter_map(|row| match row {
                    crate::logic::ListRow::Task(index) => Some(state.task_refs[*index].id),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(ids(&state), vec![2, 1, 3], "标题升序");
        state.status_filter = 1;
        state.rebuild_rows();
        assert_eq!(ids(&state), vec![2, 1], "未完成筛选");
        state.status_filter = 4;
        state.rebuild_rows();
        assert_eq!(ids(&state), vec![3], "已完成筛选");
        state.status_filter = 0;
        state.priority_filter = Some(2);
        state.rebuild_rows();
        assert_eq!(ids(&state), vec![1], "优先级筛选");
        state.priority_filter = None;
        state.table_sort = crate::state::TableSort::Manual;
        state.table_sort_desc = true;
        state.rebuild_rows();
        assert_eq!(ids(&state), vec![3, 2, 1], "手动降序");
    }

    /// 快加工具条：解析 chips 合并工具选择；取消 chip 后不再显示且不参与提交。
    #[test]
    fn quick_add_chips_merge_tools_and_dismiss() {
        let mut state = State::default();
        state.quick_add = rune::TextEdit::new("写周报");
        state.qa_due = Some(crate::logic::due_at_local(1, 18));
        state.qa_priority = Some(3);
        let chips = state.qa_chips();
        assert!(
            chips
                .iter()
                .any(|(key, text)| key.starts_with("due:") && text == "明天"),
            "日期 chip 缺失：{chips:?}"
        );
        assert!(chips.iter().any(|(key, _)| key == "priority:3"));
        let key = chips
            .iter()
            .find(|(key, _)| key == "priority:3")
            .map(|(key, _)| key.clone())
            .expect("priority chip");
        state.dismiss_qa_chip(key);
        let chips = state.qa_chips();
        assert!(!chips.iter().any(|(key, _)| key == "priority:3"));
        assert!(chips.iter().any(|(key, _)| key.starts_with("due:")));
    }

    /// 悬浮快加展开判定真值表 + 宽度进度边界。
    #[test]
    fn quick_add_floating_expanded_truth_table_and_progress() {
        use crate::state::{quick_add_floating_expanded, quick_add_reveal_progress};
        assert!(!quick_add_floating_expanded(false, false, false, false));
        for index in 0..4 {
            let mut args = [false; 4];
            args[index] = true;
            assert!(
                quick_add_floating_expanded(args[0], args[1], args[2], args[3]),
                "第 {index} 个触发条件应展开"
            );
        }
        assert_eq!(quick_add_reveal_progress(32.0, 32.0, 400.0), 0.0);
        assert_eq!(quick_add_reveal_progress(400.0, 32.0, 400.0), 1.0);
        assert!((quick_add_reveal_progress(216.0, 32.0, 400.0) - 0.5).abs() < 1e-4);
        assert_eq!(quick_add_reveal_progress(0.0, 32.0, 400.0), 0.0);
        assert_eq!(quick_add_reveal_progress(500.0, 32.0, 400.0), 1.0);
        assert_eq!(quick_add_reveal_progress(100.0, 100.0, 100.0), 1.0);
    }

    /// 悬浮快加：收起态 32×32 加号 / 展开态输入条；标题组进页工具行且无旧卡头；
    /// 批量条出现时隐藏；所有待办视图统一入口。
    #[test]
    fn floating_quick_add_and_toolbar_heading_render_across_views() {
        use crate::state::{DateTarget, Page, QuickView, ViewMode};
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Todo;
        state.quick = QuickView::All;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("selection-heading").is_some());
        assert!(rt.find("card-header").is_none(), "列表卡头已移除");
        assert!(rt.find("quick-add-floating-wrap").is_some());
        assert!(rt.find("quick-add-floating").is_some());
        assert!(
            rt.find("quick-add-floating-plus").is_some(),
            "收起态应露出居中加号"
        );
        assert!(rt.find("quick-add-input").is_some(), "收起态输入框仍在树内");
        assert!(rt.find("view-quick-add").is_none(), "旧底部常驻条已移除");

        // 触发条件任一成立即展开：悬停 / 聚焦 / 日期弹层打开。
        for (label, setup) in [("hover", 0u8), ("focus", 1), ("popup", 2)] {
            rt.update(|s, _| {
                s.quick_add_hovered = false;
                s.quick_add_focused = false;
                s.date_picker.open = false;
            });
            rt.update(|s, _| match setup {
                0 => s.quick_add_hovered = true,
                1 => s.quick_add_focused = true,
                _ => {
                    s.date_picker.open = true;
                    s.date_picker.target = DateTarget::QuickAdd;
                }
            });
            rt.frame(0.0);
            assert!(
                rt.find("quick-add-floating-plus").is_none(),
                "{label} 展开态不再渲染居中加号"
            );
            assert!(rt.find("quick-add-floating").is_some());
        }
        rt.update(|s, _| {
            s.quick_add_hovered = false;
            s.quick_add_focused = false;
            s.date_picker.open = false;
        });
        rt.frame(0.0);
        assert!(rt.find("quick-add-floating-plus").is_some());

        // 多选批量条出现时底部让位隐藏。
        rt.update(|s, _| s.multi_mode = true);
        rt.frame(0.0);
        assert!(rt.find("batch-bar").is_some());
        assert!(rt.find("quick-add-floating-wrap").is_none());
        rt.update(|s, _| s.multi_mode = false);

        for view in ViewMode::ALL {
            rt.update(|s, _| s.view_mode = view);
            rt.frame(0.0);
            assert!(
                rt.find("quick-add-floating-wrap").is_some(),
                "{view:?} 缺悬浮快加容器"
            );
            assert!(
                rt.find("quick-add-input").is_some(),
                "{view:?} 缺快速添加输入框"
            );
            assert!(
                rt.find("selection-heading").is_some(),
                "{view:?} 缺工具行标题组"
            );
            assert!(rt.find("card-header").is_none(), "{view:?} 不应有旧卡头");
        }

        // Esc 取消：清空输入/工具/取消态并失焦。
        rt.update(|s, tx| {
            s.quick_add = rune::TextEdit::new("写周报 明天 !3");
            s.qa_due = Some(1);
            s.quick_add_focused = true;
            s.cancel_quick_add(tx);
        });
        assert!(rt.state.quick_add.text.is_empty());
        assert!(rt.state.qa_due.is_none());
        assert!(!rt.state.quick_add_focused);
    }

    /// 菜单行图标/危险行映射（Argus 菜单视觉）。
    #[test]
    fn menu_rows_map_icons_and_danger() {
        use crate::ui::icons;
        assert!(std::ptr::eq(
            app::menu_icon("toggle", "完成").expect("toggle icon"),
            &icons::CIRCLE_CHECK
        ));
        assert!(std::ptr::eq(
            app::menu_icon("delete", "删除任务").expect("delete icon"),
            &icons::TRASH_2
        ));
        assert!(std::ptr::eq(
            app::menu_icon("due:clear", "清除日期").expect("due clear icon"),
            &icons::X
        ));
        assert!(app::menu_danger("delete"));
        assert!(!app::menu_danger("due:clear"));
    }

    /// 窗口位置落盘/恢复：独立 `window_placement.json`（物理像素），小于 min 尺寸拒收。
    #[test]
    fn window_placement_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "orbit-rune-placement-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let placement = crate::settings::Placement {
            x: -1200,
            y: 80,
            w: 1440,
            h: 900,
            scale: 1.5,
            maximized: false,
        };
        crate::settings::save_placement(&dir, placement);
        let loaded = crate::settings::load_placement(&dir).expect("placement");
        assert_eq!(loaded, placement);
        // 恢复成 Rune placement：位置/尺寸/scale 原样，maximized 透传。
        let restored = restored_placement(loaded);
        assert_eq!(restored.position, (-1200, 80));
        assert_eq!(restored.content_size, (1440, 900));
        assert!((restored.scale - 1.5).abs() < f64::EPSILON);
        // 过小窗口视为无效记录（不把窗口恢复到 0 尺寸）。
        crate::settings::save_placement(
            &dir,
            crate::settings::Placement {
                w: 320,
                h: 200,
                ..placement
            },
        );
        assert!(crate::settings::load_placement(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 字号/字重五档：字号与行高同步缩放；仅常规字重跟随全局字重档，
    /// 显式 MEDIUM/SEMIBOLD 保持绝对权重（与 CSS 显式 font-weight 覆盖根值同语义）。
    #[test]
    fn font_scale_and_weight_levels() {
        let base = crate::theme::TEXT_UI; // 14 / 400 / lh 22.4（Arke 正文档）
        let scale = crate::theme::FONT_SIZE_SCALES[3]; // 15/13
        let large = crate::theme::scaled(base, scale, 400.0);
        assert!((large.size - 14.0 * scale).abs() < 0.01);
        assert!((large.line_height - 22.4 * scale).abs() < 0.01);
        assert!((large.weight - 400.0).abs() < 0.01);

        let thin = crate::theme::scaled(base, 1.0, 300.0);
        assert!((thin.weight - 300.0).abs() < 0.01);

        let semibold = crate::theme::scaled(crate::theme::TEXT_UI_SEMIBOLD, 1.0, 700.0);
        assert!((semibold.weight - 600.0).abs() < 0.01);

        assert_eq!(crate::theme::FONT_SIZE_SCALES[1], 1.0);
        assert_eq!(crate::theme::FONT_WEIGHT_VALUES[1], 400.0);
        assert_eq!(crate::theme::FONT_SIZE_LABELS.len(), 5);
        assert_eq!(crate::theme::FONT_WEIGHT_LABELS.len(), 5);
    }

    /// GPUI `ui/segmented.rs` 同口径：选中块抬起（浮层面）上文字取 `ink`，未选保持 muted。
    #[test]
    fn segmented_active_label_uses_ink() {
        for dark in [false, true] {
            let p = crate::theme::Palette::of(dark);
            assert_eq!(crate::ui::widgets::segment_label_color(&p, true), p.ink);
            assert_ne!(p.ink, p.muted);
            assert_eq!(crate::ui::widgets::segment_label_color(&p, false), p.muted);
        }
    }

    /// 分段控件几何（Argus 口径）：选项宽 = 量宽 + 20 且下限 32；
    /// 胶囊 x = 2 + 前缀宽 + 间距 - 1、宽 = 选项宽 + 2。
    #[test]
    fn segment_geometry_matches_argus() {
        use crate::ui::widgets::{segment_option_width, segment_pill_rect};
        assert!((segment_option_width(0.0) - 32.0).abs() < 0.01);
        assert!((segment_option_width(46.0) - 66.0).abs() < 0.01);
        let (x, w) = segment_pill_rect(&[66.0, 50.0, 80.0], 1);
        assert!((x - 69.0).abs() < 0.01); // 2 + 66 + 2 - 1
        assert!((w - 52.0).abs() < 0.01);
        let (x0, _) = segment_pill_rect(&[66.0, 50.0], 0);
        assert!((x0 - 1.0).abs() < 0.01); // 2 - 1
    }

    /// 开关按压非等比档（Argus 12→hover 14→press 17×14）：由 `press_group` +
    /// `group_press_scale_xy` 驱动（1e27d303 新增），等比 hover 14×14 与之相乘得 17×14。
    #[test]
    fn toggle_knob_reaches_17x14_on_press() {
        fn view(_: &(), _: &mut rune::Cx<()>) -> rune::El {
            let p = crate::theme::Palette::of(false);
            crate::ui::widgets::toggle(&p, "toggle-test", false, "测试开关", |_: &mut ()| {})
        }
        let mut rt = Runtime::new((), view, (200.0, 80.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let knob_size = |rt: &Runtime<()>| {
            let (rect, _) = rt.presented("toggle-test-knob").expect("knob rect");
            (rect[2], rect[3])
        };
        let (w, h) = knob_size(&rt);
        assert!(
            (w - 12.0).abs() < 0.6 && (h - 12.0).abs() < 0.6,
            "静止应 12×12，实际 {w}×{h}"
        );

        let (x, y) = rt.find("toggle-test").expect("toggle");
        rt.pointer_move(x, y);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let (w, h) = knob_size(&rt);
        assert!(
            (w - 14.0).abs() < 0.6 && (h - 14.0).abs() < 0.6,
            "hover 应 14×14，实际 {w}×{h}"
        );

        rt.pointer_down(x, y);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let (w, h) = knob_size(&rt);
        assert!(
            (w - 17.0).abs() < 0.8 && (h - 14.0).abs() < 0.8,
            "按压应 17×14，实际 {w}×{h}"
        );

        rt.pointer_up(x, y);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let (w, h) = knob_size(&rt);
        assert!(
            (w - 14.0).abs() < 0.8 && (h - 14.0).abs() < 0.8,
            "松开回落 hover 14×14，实际 {w}×{h}"
        );
    }

    /// 全表面布局卫生：1280×832 亮/暗下 5 顶页 + 5 视图档（含日历五档）+ 设置 13 分区
    /// 不得出现元素横向逃逸父容器（Rune `Runtime::overflow_warnings` 的 Escape）。
    #[test]
    fn all_surfaces_have_no_overflow_escapes() {
        use crate::state::{CalendarMode, Page, QuickView, ViewMode};

        let today = crate::logic::day_start(crate::logic::now_ms());
        let mut snapshot = crate::service::Snapshot::default();
        for i in 1..=10 {
            let mut t = task_item(
                i,
                &format!("很长的任务标题用于检查截断与布局溢出处理 {i}"),
                i32::from(i % 4 == 0),
            );
            t.priority = (i % 4) as i32;
            t.due_date = Some(today + (i - 3) * 86_400_000);
            t.start_date = Some(today + (i - 2) * 86_400_000);
            t.duration_minutes = Some(45);
            t.is_favorite = i32::from(i <= 2);
            snapshot.tasks.push(t);
        }
        snapshot
            .projects
            .push(project(1, "p1", "很长的工作项目名字用于检查侧栏截断", None));
        snapshot.projects.push(project(2, "p2", "生活", None));
        snapshot.all = 10;
        snapshot.undone = 8;
        snapshot.done = 2;
        snapshot.today = 4;
        snapshot.week = 6;
        snapshot.favorite = 2;
        snapshot.myday = 2;
        snapshot.planned = 4;

        let make_state = |page: Page| {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(snapshot.clone());
            state.page = page;
            state.quick = QuickView::All;
            state.view_mode = ViewMode::List;
            state.data_dir =
                std::env::temp_dir().join(format!("orbit-rune-overflow-{}", std::process::id()));
            state.settings_data = Some(crate::service::SettingsData::default());
            state.rebuild_rows();
            state
        };

        let mut failures = Vec::<String>::new();
        // 1280×832 主窗 + 900×600 最小窗；最小窗叠加 1.5 / 1.75 缩放档（高 DPI 绘制）。
        let cases: [((f32, f32), f32, bool, &str); 7] = [
            ((1280.0, 832.0), 1.0, false, "1280x832/亮"),
            ((1280.0, 832.0), 1.0, true, "1280x832/暗"),
            ((900.0, 600.0), 1.0, false, "900x600/亮"),
            ((900.0, 600.0), 1.0, true, "900x600/暗"),
            ((900.0, 600.0), 1.5, false, "900x600@1.5/亮"),
            ((900.0, 600.0), 1.75, true, "900x600@1.75/暗"),
            ((1280.0, 832.0), 1.75, true, "1280x832@1.75/暗"),
        ];
        for ((width, height), scale, dark, theme) in cases {
            let mut rt = Runtime::new(
                make_state(Page::Todo),
                app::view,
                (width, height),
                Env::new(dark, scale),
            );
            // 无头 Runtime 不走窗口 poll：手动同步视口尺寸，供按可用宽自适应的视图
            // （时间轴列宽 / 统计指标列数）与真实窗口同口径。
            rt.update(|s, _| {
                s.viewport_w = width;
                s.viewport_h = height;
            });
            rt.frame(0.0);
            if width == 1280.0 && scale == 1.0 && !dark {
                // GPUI 平面侧栏：248 − 行左右 8 内缩 = 232。
                // 防止「修掉溢出却把行缩成内容宽」的回归。
                let (rect, _) = rt.presented("quick-all").expect("quick-all row");
                let expected = crate::ui::tokens::NAV_WIDTH - 2.0 * crate::ui::tokens::NAV_INSET;
                assert!(
                    (rect[2] - expected).abs() <= 1.0,
                    "侧栏行宽应为 {expected}，实际 {}",
                    rect[2]
                );
            }
            let check = |rt: &Runtime<State>, label: &str, failures: &mut Vec<String>| {
                for w in rt.overflow_warnings() {
                    if matches!(w.kind, rune::OverflowKind::Escape) {
                        failures.push(format!(
                            "[{theme}/{label}] {}（{:.1}pt）",
                            w.message, w.overflow_pt
                        ));
                    }
                }
            };
            for view in ViewMode::ALL {
                rt.update(|s, _| {
                    s.page = Page::Todo;
                    s.view_mode = view;
                });
                if view == ViewMode::Calendar {
                    for mode in CalendarMode::ALL {
                        rt.update(|s, _| s.calendar_mode = mode);
                        rt.frame(0.0);
                        check(&rt, view.key(), &mut failures);
                    }
                } else {
                    rt.frame(0.0);
                    check(&rt, view.key(), &mut failures);
                }
            }
            for page in [Page::Stats, Page::Trash, Page::About] {
                rt.update(|s, _| s.page = page);
                rt.frame(0.0);
                check(&rt, &format!("{page:?}"), &mut failures);
            }
            for section in 0..=12u8 {
                rt.update(|s, _| {
                    s.page = Page::Settings;
                    s.settings_section = section;
                });
                rt.frame(0.0);
                check(&rt, &format!("Settings/{section}"), &mut failures);
            }
            // 列表 + 详情抽屉并排（最窄内容区）：900 宽下也不得横向逃逸。
            rt.update(|s, _| {
                s.page = Page::Todo;
                s.view_mode = ViewMode::List;
                s.settings_query = rune::TextEdit::new("");
                s.selected = Some(1);
                s.detail_open = true;
            });
            rt.frame(0.0);
            check(&rt, "Todo/Detail", &mut failures);
            // 日历五档 + 详情并排（最窄内容区）：右栏隐藏/头部两行/时间轴纵滚均不得逃逸。
            rt.update(|s, _| {
                s.view_mode = ViewMode::Calendar;
                s.detail_open = true;
            });
            for mode in CalendarMode::ALL {
                rt.update(|s, _| s.calendar_mode = mode);
                rt.frame(0.0);
                check(
                    &rt,
                    &format!("Calendar/Detail/{}", mode.label()),
                    &mut failures,
                );
            }
            // 状态栏带删除撤销块（长标题）在最小窗/大字号下不得横向溢出。
            rt.update(|s, _| {
                s.view_mode = ViewMode::List;
                s.calendar_mode = CalendarMode::Month;
                s.last_deleted = Some((
                    1,
                    "这是一个非常长的任务标题用于检查状态栏撤销块在最小窗口与高字号下不溢出"
                        .to_string(),
                ));
            });
            rt.frame(0.0);
            check(&rt, "Status/Undo", &mut failures);
        }
        assert!(
            failures.is_empty(),
            "布局横向逃逸（{} 处）：\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// 提醒相对档：结束时优先、同刻去重；截止当天 09:00 与前三档按时间排序。
    #[test]
    fn reminder_presets_order_and_dedupe() {
        use chrono::TimeZone as _;
        let due = chrono::Local
            .with_ymd_and_hms(2026, 12, 31, 15, 0, 0)
            .single()
            .expect("local due")
            .timestamp_millis();
        let presets = crate::logic::reminder_presets(Some(due), None, None);
        assert_eq!(presets[0].0, "结束时");
        assert!(
            presets
                .iter()
                .any(|(label, _, _)| label == "截止当天 09:00")
        );
        assert!(
            presets
                .iter()
                .any(|(label, _, at)| label == "截止前 1 小时" && *at == due - 3_600_000)
        );

        let nine = chrono::Local
            .with_ymd_and_hms(2026, 12, 31, 9, 0, 0)
            .single()
            .expect("local nine")
            .timestamp_millis();
        let dedup = crate::logic::reminder_presets(Some(nine), None, None);
        assert_eq!(dedup.iter().filter(|(_, _, at)| *at == nine).count(), 1);
    }

    /// 提醒条正文：普通/持续两档文案与持续间隔格式。
    #[test]
    fn due_toast_text_variants() {
        let row = orbit_core::api::todo_api::DueReminderRow {
            id: 1,
            task_id: 2,
            title: "写周报".to_string(),
            remind_at: 0,
            is_constant: 0,
            constant_interval_ms: 300_000,
        };
        assert!(crate::logic::due_toast_text(&row).starts_with("待办提醒 · "));
        let constant = orbit_core::api::todo_api::DueReminderRow {
            is_constant: 1,
            constant_interval_ms: 600_000,
            ..row
        };
        let text = crate::logic::due_toast_text(&constant);
        assert!(text.contains("持续提醒 · 每 10 分钟 · 完成后停止"));
        assert_eq!(
            crate::logic::format_constant_interval(3_600_000),
            "每 1 小时"
        );
    }
    /// R10-2a：快照基线行缓存随快照替换/原地 patch 失效。
    #[test]
    fn task_ref_base_cache_invalidates() {
        use orbit_core::models::business::TodoTaskListItem;
        let task = |id: i64, title: &str, done: i32| TodoTaskListItem {
            id,
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 3,
            status: if done == 1 { "done" } else { "pending" }.to_string(),
            done,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.quick = crate::state::QuickView::All;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task(1, "甲", 0), task(2, "乙", 0)],
            all: 2,
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        assert_eq!(state.task_refs.len(), 2);
        assert_eq!(state.task_refs[0].title.as_ref(), "甲");

        // 直接替换快照（测试/外部路径）也必须重建基线行。
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task(3, "丙", 0)],
            all: 1,
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        assert_eq!(state.task_refs.len(), 1);
        assert_eq!(state.task_refs[0].title.as_ref(), "丙");
    }

    /// R10-2a：搜索输入走 120ms 行表防抖；清空立即恢复全量。
    #[test]
    fn search_edit_debounces_row_rebuild() {
        use orbit_core::models::business::TodoTaskListItem;
        let task = |id: i64, title: &str| TodoTaskListItem {
            id,
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 3,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.quick = crate::state::QuickView::All;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task(1, "写周报"), task(2, "开会")],
            all: 2,
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        assert_eq!(state.rows.len(), 2);

        state.search = rune::TextEdit::new("周报");
        state.search_edited();
        assert!(state.keyword_pending.is_some(), "输入后应挂起重建");
        assert_eq!(state.rows.len(), 2, "防抖期内不重建行表");

        state.rebuild_rows();
        assert!(state.keyword_pending.is_none(), "重建后清理挂起标记");
        assert_eq!(state.rows.len(), 1, "关键字过滤生效");

        state.search = rune::TextEdit::new("");
        state.search_edited();
        assert_eq!(state.rows.len(), 2, "清空搜索立即恢复全量");
    }
    /// R10-2b：议程走可见过滤并缓存拍平条目（日头 + 任务），月份外任务不出现。
    #[test]
    fn agenda_entries_respect_visible_filter() {
        use chrono::Datelike;
        use orbit_core::models::business::TodoTaskListItem;
        let now = chrono::Local::now();
        let first = now
            .with_day(1)
            .unwrap()
            .date_naive()
            .and_hms_opt(9, 0, 0)
            .unwrap()
            .and_local_timezone(chrono::Local)
            .single()
            .unwrap()
            .timestamp_millis();
        let task = |id: i64, title: &str, due: i64| TodoTaskListItem {
            id,
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 3,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.quick = crate::state::QuickView::All;
        state.view_mode = crate::state::ViewMode::Calendar;
        state.calendar_mode = crate::state::CalendarMode::Agenda;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![
                task(1, "本月三号", first + 2 * 86_400_000),
                task(2, "下月任务", first + 40 * 86_400_000),
            ],
            all: 2,
            ..crate::service::Snapshot::default()
        });
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|s, _| {
            let cache = s.agenda_cache.borrow();
            let entries = &cache.2;
            assert!(
                entries
                    .iter()
                    .any(|e| matches!(e, crate::state::AgendaEntry::Day(_))),
                "应含日头"
            );
            let ids: Vec<i64> = entries
                .iter()
                .filter_map(|e| match e {
                    crate::state::AgendaEntry::Task(idx) => Some(s.task_refs[*idx].id),
                    _ => None,
                })
                .collect();
            assert_eq!(ids, vec![1], "只含本月任务");
        });
    }
    /// 详情侧栏开合：首次点击打开（无选中任务时显示空态面板），
    /// 弹出后再次点击同一开关应收起回到原状。
    #[test]
    fn detail_sidebar_toggles_closed_on_second_click() {
        let mut rt = boot();
        assert!(rt.find("sidebar").is_some(), "侧栏存在");
        let (x, y) = rt.find("toggle-details").expect("详情开关");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.detail_open);
        assert!(
            rt.find("detail-empty").is_some(),
            "无选中任务时显示空态详情"
        );

        let (x, y) = rt.find("toggle-details").expect("详情开关");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.detail_open);
        assert!(rt.find("detail-empty").is_none(), "再次点击应收起侧栏");
    }

    /// 字段级撤销栈有界：30 条 LIFO，超出丢最旧。
    #[test]
    fn field_undo_stack_capped_at_thirty() {
        let mut state = State::default();
        for task_id in 0..35 {
            state.push_field_undo(crate::state::FieldUndo::Priority {
                task_id,
                previous: 0,
            });
        }
        assert_eq!(state.field_undo.len(), 30);
        match &state.field_undo[0] {
            crate::state::FieldUndo::Priority { task_id, .. } => assert_eq!(*task_id, 5),
            _ => panic!("栈内类型错误"),
        }
    }

    /// 命令面板：最近任务排在全部命令之后；查询同时过滤命令与最近任务。
    #[test]
    fn palette_pins_recent_tasks_and_groups_commands() {
        let mut state = State::default();
        state.palette_recent = vec![(7, "跑步".to_string()), (9, "读书".to_string())];
        state.palette_query = rune::TextEdit::new("跑");
        let rows = state.palette_rows();
        assert_eq!(rows.len(), 1);
        assert!(matches!(rows[0], crate::state::PaletteHit::Recent(7)));

        state.palette_query = rune::TextEdit::new("");
        let rows = state.palette_rows();
        assert_eq!(rows.len(), crate::state::COMMANDS.len() + 2);
        // 最近任务置顶（此前落在所有命令之后）。
        assert!(matches!(rows[0], crate::state::PaletteHit::Recent(7)));
        assert!(matches!(rows[1], crate::state::PaletteHit::Recent(9)));
        // 命令按组连续：动作（新建任务）先于视图，再页面、设置与导航。
        let first_command = match rows[2] {
            crate::state::PaletteHit::Command(idx) => idx,
            _ => panic!("第三条应为命令"),
        };
        assert_eq!(crate::state::COMMANDS[first_command].label, "新建任务");
        let mut last_group = 0u8;
        for hit in &rows[2..] {
            if let crate::state::PaletteHit::Command(idx) = hit {
                let group = crate::state::COMMANDS[*idx].group;
                assert!(group >= last_group, "命令分组必须按 0→3 连续");
                last_group = group;
            }
        }
    }

    /// 模糊匹配：标签命中优先于关键词别名命中；空查询返回空区间；无关词无命中。
    #[test]
    fn fuzzy_match_prefers_label_and_falls_back_to_keywords() {
        let label_hit = crate::logic::fuzzy_match("主题", "切换主题", "theme light dark").unwrap();
        assert!(label_hit.score >= 1000);
        assert!(!label_hit.label_ranges.is_empty());
        assert_eq!(&"切换主题"[label_hit.label_ranges[0].clone()], "主题");
        let keyword_hit =
            crate::logic::fuzzy_match("theme", "切换主题", "theme light dark").unwrap();
        assert!((400..1000).contains(&keyword_hit.score));
        assert!(keyword_hit.label_ranges.is_empty());
        assert!(crate::logic::fuzzy_match("zzzz", "切换主题", "theme").is_none());
        let empty = crate::logic::fuzzy_match("  ", "切换主题", "theme").unwrap();
        assert_eq!(empty.score, 0);
        assert!(empty.label_ranges.is_empty());
    }

    /// 命令面板 2.0：模糊过滤、最近命令清洗/持久化/置顶、扩展命令真实执行。
    #[test]
    fn command_palette_2_recent_fuzzy_and_dispatch() {
        use crate::state::{COMMANDS, PaletteHit, remember_command, sanitize_recent_commands};
        let sanitized = sanitize_recent_commands(&[
            "toggle_theme".to_string(),
            "unknown".to_string(),
            "view_list".to_string(),
            "toggle_theme".to_string(),
        ]);
        assert_eq!(sanitized, vec!["toggle_theme", "view_list"]);
        let remembered = remember_command(&["view_list".to_string()], "toggle_theme");
        assert_eq!(remembered, vec!["toggle_theme", "view_list"]);
        for index in 0..9 {
            let id = format!("bad{index}");
            let next = remember_command(&remembered, &id);
            assert_eq!(next, remembered, "未知 id 不入历史");
        }
        let capped = sanitize_recent_commands(&[
            "new_task".to_string(),
            "new_project".to_string(),
            "view_list".to_string(),
            "view_board".to_string(),
            "toggle_theme".to_string(),
            "reload".to_string(),
        ]);
        assert_eq!(capped.len(), crate::state::MAX_RECENT_COMMANDS);
        assert_eq!(capped[0], "new_task");

        let mut state = State::default();
        state.recent_commands = vec!["toggle_theme".to_string(), "view_list".to_string()];
        let rows = state.palette_rows();
        assert_eq!(rows.len(), COMMANDS.len());
        let first = match rows[0] {
            PaletteHit::Command(idx) => COMMANDS[idx].id,
            _ => panic!("空查询首行应为最近命令"),
        };
        assert_eq!(first, "toggle_theme");
        let second = match rows[1] {
            PaletteHit::Command(idx) => COMMANDS[idx].id,
            _ => panic!("第二条应为最近命令"),
        };
        assert_eq!(second, "view_list");
        let unique: std::collections::HashSet<usize> = rows
            .iter()
            .filter_map(|hit| match hit {
                PaletteHit::Command(idx) => Some(*idx),
                _ => None,
            })
            .collect();
        assert_eq!(unique.len(), COMMANDS.len(), "最近命令不得重复出现");

        state.palette_query = rune::TextEdit::new("theme");
        let rows = state.palette_rows();
        let top = match rows[0] {
            PaletteHit::Command(idx) => COMMANDS[idx],
            _ => panic!("应命中命令"),
        };
        assert_eq!(top.id, "toggle_theme", "英文别名应可检索");
        state.palette_query = rune::TextEdit::new("外观");
        let rows = state.palette_rows();
        let top = match rows[0] {
            PaletteHit::Command(idx) => COMMANDS[idx],
            _ => panic!("应命中命令"),
        };
        assert_eq!(top.id, "settings_appearance");
        state.palette_query = rune::TextEdit::new("zzzz");
        assert!(state.palette_rows().is_empty());

        let dir =
            std::env::temp_dir().join(format!("orbit-rune-recent-command-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        state.data_dir = dir.clone();
        state.palette_query = rune::TextEdit::new("");
        state.recent_commands.clear();
        state.palette_recent.clear();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        let appearance = COMMANDS
            .iter()
            .position(|spec| spec.id == "settings_appearance")
            .expect("settings_appearance");
        rt.update(|s, tx| s.run_command(appearance, tx));
        assert_eq!(rt.state.page, crate::state::Page::Settings);
        assert_eq!(rt.state.settings_section, 0);
        assert_eq!(
            rt.state.recent_commands.first().map(String::as_str),
            Some("settings_appearance")
        );
        assert_eq!(
            crate::settings::load(&dir).recent_commands,
            Some(vec!["settings_appearance".to_string()])
        );
        let sidebar = COMMANDS
            .iter()
            .position(|spec| spec.id == "toggle_sidebar")
            .expect("toggle_sidebar");
        rt.update(|s, tx| s.run_command(sidebar, tx));
        assert!(rt.state.sidebar_collapsed);
        let details = COMMANDS
            .iter()
            .position(|spec| spec.id == "toggle_details")
            .expect("toggle_details");
        rt.update(|s, tx| s.run_command(details, tx));
        assert!(rt.state.detail_open);
        let hide_done = COMMANDS
            .iter()
            .position(|spec| spec.id == "toggle_hide_done")
            .expect("toggle_hide_done");
        let before = rt.state.hide_completed;
        rt.update(|s, tx| s.run_command(hide_done, tx));
        assert_eq!(rt.state.hide_completed, !before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 命令面板 2.0 渲染：模糊命中行、分组头唯一键与无匹配空态。
    #[test]
    fn command_palette_2_renders_highlighted_rows_and_empty_state() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.palette_open = true;
        state.palette_query = rune::TextEdit::new("主题");
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let toggle = crate::state::COMMANDS
            .iter()
            .position(|spec| spec.id == "toggle_theme")
            .expect("toggle_theme");
        assert!(rt.find("palette-card").is_some());
        assert!(
            rt.find(&format!("palette-row-{toggle}")).is_some(),
            "关键词命中命令行应渲染"
        );
        rt.update(|s, _| s.palette_query = rune::TextEdit::new("zzzz"));
        rt.frame(0.0);
        assert!(rt.find("palette-empty").is_some());
    }

    /// 提醒/通知日志的后台写不得触发 50k 首屏快照重拉。
    #[test]
    fn reminder_only_db_change_skips_snapshot_reload() {
        let tables = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!crate::state::db_change_relevant(&tables(&[
            "todo_reminders"
        ])));
        assert!(!crate::state::db_change_relevant(&tables(&[
            "notification_log"
        ])));
        assert!(!crate::state::db_change_relevant(&tables(&[
            "todo_activity_log"
        ])));
        assert!(!crate::state::db_change_relevant(&tables(&[
            "todo_reminders",
            "notification_log",
            "todo_activity_log"
        ])));
        assert!(crate::state::db_change_relevant(&tables(&["todo_tasks"])));
        assert!(crate::state::db_change_relevant(&tables(&[
            "todo_reminders",
            "todo_projects"
        ])));
    }

    /// 彻底删除到期：只认当前代次；撤销/新一笔产生的旧定时器直接丢弃。
    #[test]
    fn purge_deadline_ignores_stale_generation() {
        let mut state = State::default();
        state.pending_purge = Some(crate::state::PendingPurge {
            ids: vec![1],
            generation: 3,
        });
        state.purge_deadline(2);
        assert!(state.pending_purge.is_some());
        state.purge_deadline(3);
        assert!(state.pending_purge.is_none());
    }

    /// 不可逆操作冷静期：倒计时未满时确认无效（UI 绕过也兜底）。
    #[test]
    fn danger_confirm_requires_full_countdown() {
        let mut state = State::default();
        state.anim_t = 10.0;
        state.ask_danger("rekey", "标题", "正文", "确认");
        state.anim_t = 12.5;
        state.confirm_danger();
        assert!(state.danger.is_some(), "倒计时未满不得执行");
        state.anim_t = 15.0;
        state.confirm_danger();
        assert!(state.danger.is_none(), "满 5 秒后应消费确认");
    }

    /// 日期选择器时分可键入：clamp 到 0–23 / 0–59，步进与文本双向同步。
    #[test]
    fn date_picker_time_typing_clamps_and_syncs() {
        let mut state = State::default();
        state.date_picker.hour_text = rune::TextEdit::new("25");
        state.date_picker_hour_typed();
        assert_eq!(state.date_picker.hour, 23);
        state.date_picker.minute_text = rune::TextEdit::new("99");
        state.date_picker_minute_typed();
        assert_eq!(state.date_picker.minute, 59);
        state.date_picker_sync_time_text();
        assert_eq!(state.date_picker.hour_text.text, "23");
        assert_eq!(state.date_picker.minute_text.text, "59");
        // 步进同时刷新文本（23 +1 跨日归零）。
        state.date_picker_hour(1);
        assert_eq!(state.date_picker.hour, 0);
        assert_eq!(state.date_picker.hour_text.text, "00");
    }

    /// 轻提示默认 5s 停留；同步历史四档 key 与默认值。
    #[test]
    fn toast_defaults_and_sync_scope_keys() {
        let mut state = State::default();
        state.push_toast("默认停留", None, crate::state::ToastKind::Info);
        let toast = state.toasts.last().expect("toast");
        let remaining = toast.until - crate::state::now_seconds();
        assert!(
            (4.8..=5.2).contains(&remaining),
            "默认停留应约 5s，实际 {remaining}"
        );
        assert_eq!(state.sync_history_scope_key(), "all");
        for (index, key) in [(1, "incremental"), (2, "push_only"), (3, "pull_only")] {
            state.sync_history_scope = index;
            assert_eq!(state.sync_history_scope_key(), key);
        }
        assert!(state.export_exclude_deleted);
    }

    /// 托盘首次提示标记随 rune_settings.json 往返。
    #[test]
    fn tray_hint_pref_roundtrip() {
        let dir = std::env::temp_dir().join(format!("orbit-rune-tray-hint-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut prefs = crate::settings::load(&dir);
        assert!(!prefs.tray_hint_shown.unwrap_or(false));
        prefs.tray_hint_shown = Some(true);
        crate::settings::save(&dir, &prefs);
        assert_eq!(crate::settings::load(&dir).tray_hint_shown, Some(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 折叠 rail 列出全部项目（不再截断前 4 个）且中段可滚动。
    #[test]
    fn rail_scroll_lists_all_projects() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.sidebar_collapsed = true;
        let projects: Vec<TodoProject> = (1..=6)
            .map(|id| project(id, &format!("uuid-{id}"), &format!("项目{id}"), None))
            .collect();
        state.snapshot = Some(crate::service::Snapshot {
            projects,
            ..Default::default()
        });
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("rail-scroll").is_some(), "rail scroll");
        assert!(rt.find("rail-project-6").is_some(), "第 6 个项目应可达");
    }

    /// 设置条件块折叠动效：展开时高度由 0 平滑长到实测高度（300ms 曲线），
    /// 折叠时收到 0 并卸载；静止后 poll 不再续帧。
    #[test]
    fn settings_conditional_block_folds_with_measured_height() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 5;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-fold-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("fold-sync-upgrade-confirm").is_none(),
            "关闭态不应挂载条件块"
        );

        rt.update(|s, _| {
            s.anim_t = 10.0;
            s.sync_upgrade_confirm = true;
        });
        rt.frame(0.0);
        let mut open_heights = Vec::new();
        for index in 1..=24 {
            let t = 10.0 + index as f64 * 0.016;
            rt.update(|s, _| s.anim_t = t);
            rt.frame(0.016);
            if let Some((rect, _)) = rt.presented("fold-sync-upgrade-confirm") {
                open_heights.push(rect[3]);
            }
        }
        let full = open_heights.iter().copied().fold(0.0f32, f32::max);
        assert!(full > 20.0, "展开应量到真实内容高度：{open_heights:?}");
        assert!(
            open_heights
                .iter()
                .any(|height| *height > 0.5 && *height < full - 0.5),
            "展开过程应有中间高度：{open_heights:?}"
        );
        let entry = *rt
            .state
            .fold_animations
            .borrow()
            .get("sync-upgrade-confirm")
            .expect("fold entry");
        assert!(
            (entry.measured - full).abs() < 2.0,
            "实测高度应与最终高度一致：{} vs {full}",
            entry.measured
        );
        assert!(entry.open);
        assert!(!rt.state.tick_folds(), "展开完成且无其它过渡后不再续帧");

        let close_start = 10.0 + 25.0 * 0.016;
        rt.update(|s, _| {
            s.anim_t = close_start;
            s.sync_upgrade_confirm = false;
        });
        let mut close_heights = Vec::new();
        for index in 1..=20 {
            let t = close_start + index as f64 * 0.016;
            rt.update(|s, _| s.anim_t = t);
            rt.frame(0.016);
            if let Some((rect, _)) = rt.presented("fold-sync-upgrade-confirm") {
                close_heights.push(rect[3]);
            }
        }
        assert!(
            close_heights.iter().any(|height| *height < full - 0.5),
            "折叠过程应有中间高度：{close_heights:?}"
        );
        assert!(
            rt.find("fold-sync-upgrade-confirm").is_none(),
            "折叠归零后应卸载条件块"
        );
        assert!(!rt.state.tick_folds(), "折叠完成后静止");
    }

    /// 冲突清空确认改用折叠原语：展开有中间高度，取消后高度收拢并卸载。
    #[test]
    fn settings_conflict_clear_confirm_folds_with_measured_height() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 9;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-fold-conflict-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("fold-conflict-clear-confirm").is_none());

        rt.update(|s, _| {
            s.anim_t = 10.0;
            s.conflict_clear_confirm = true;
        });
        rt.frame(0.0);
        let mut open_heights = Vec::new();
        for index in 1..=24 {
            let t = 10.0 + index as f64 * 0.016;
            rt.update(|s, _| s.anim_t = t);
            rt.frame(0.016);
            if let Some((rect, _)) = rt.presented("fold-conflict-clear-confirm") {
                open_heights.push(rect[3]);
            }
        }
        let full = open_heights.iter().copied().fold(0.0f32, f32::max);
        assert!(full > 20.0, "展开应量到真实高度：{open_heights:?}");
        assert!(
            open_heights
                .iter()
                .any(|height| *height > 0.5 && *height < full - 0.5),
            "展开过程应有中间高度：{open_heights:?}"
        );
        assert!(!rt.state.tick_folds(), "展开完成且无其它过渡后不再续帧");

        let close_start = 10.0 + 25.0 * 0.016;
        rt.update(|s, _| {
            s.anim_t = close_start;
            s.conflict_clear_confirm = false;
        });
        let mut close_heights = Vec::new();
        for index in 1..=20 {
            let t = close_start + index as f64 * 0.016;
            rt.update(|s, _| s.anim_t = t);
            rt.frame(0.016);
            if let Some((rect, _)) = rt.presented("fold-conflict-clear-confirm") {
                close_heights.push(rect[3]);
            }
        }
        assert!(
            close_heights.iter().any(|height| *height < full - 0.5),
            "折叠过程应有中间高度：{close_heights:?}"
        );
        assert!(
            rt.find("fold-conflict-clear-confirm").is_none(),
            "折叠归零后应卸载条件块"
        );
        assert!(!rt.state.tick_folds(), "折叠完成后静止");
    }

    /// 恢复确认：pending_restore 清空后仍用上一份预览播折叠收场，内容不瞬灭。
    #[test]
    fn settings_restore_confirm_folds_with_cached_preview() {
        use crate::state::{PendingRestore, RestoreSource};
        use orbit_core::api::full_sync_backup_api::{BackupPreview, TaskPreviewStats};
        use orbit_core::full_sync_backup::manifest::BackupManifest;

        let preview = |task_total: usize| BackupPreview {
            manifest: BackupManifest::new(
                "dev".to_string(),
                None,
                1,
                std::collections::BTreeMap::new(),
                1_700_000_000,
                "0.1.4".to_string(),
            ),
            sample_tasks: Vec::new(),
            task_stats: TaskPreviewStats {
                total: task_total,
                alive: task_total,
                done: 0,
                deleted: 0,
            },
            schema_mismatch: false,
            current_schema_version: 1,
        };
        let pending = |task_total: usize| PendingRestore {
            label: "backup.orfullsync".to_string(),
            source: RestoreSource::Local(std::path::PathBuf::from("backup.orfullsync")),
            preview: preview(task_total),
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.settings_data = Some(crate::service::SettingsData::default());
        state.page = crate::state::Page::Settings;
        state.settings_section = 1;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-fold-restore-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.016);
        assert!(rt.find("fold-restore-confirm").is_none());
        assert!(
            rt.state
                .fold_animations
                .borrow()
                .contains_key("restore-confirm"),
            "关闭态应先建立折叠槽位，后续展开才能播曲线"
        );

        rt.update(|s, _| {
            s.anim_t = 10.0;
            s.pending_restore_last = Some(pending(1));
            s.pending_restore = Some(pending(1));
        });
        rt.frame(0.0);
        let mut saw_mid_progress = false;
        for index in 1..=24 {
            let t = 10.0 + index as f64 * 0.016;
            rt.update(|s, _| s.anim_t = t);
            rt.frame(0.016);
            if let Some(entry) = rt.state.fold_animations.borrow().get("restore-confirm") {
                let progress = entry.progress_at(t);
                if progress > 0.01 && progress < 0.99 {
                    saw_mid_progress = true;
                }
            }
        }
        assert!(saw_mid_progress, "展开过程应有中间进度");
        let entry = *rt
            .state
            .fold_animations
            .borrow()
            .get("restore-confirm")
            .expect("fold entry");
        assert!(entry.open, "恢复确认应处于展开态");
        assert!(
            entry.measured > 40.0,
            "恢复确认应量到真实高度：{}",
            entry.measured
        );
        assert!(rt.find("restore-confirm").is_some(), "展开态应有确认按钮");

        let close_start = 10.0 + 25.0 * 0.016;
        rt.update(|s, _| {
            s.anim_t = close_start;
            s.pending_restore = None;
        });
        let mut stayed_mounted = 0;
        for index in 1..=20 {
            let t = close_start + index as f64 * 0.016;
            rt.update(|s, _| s.anim_t = t);
            rt.frame(0.016);
            if rt.find("fold-restore-confirm").is_some() && rt.find("restore-confirm").is_some() {
                stayed_mounted += 1;
            }
        }
        assert!(
            stayed_mounted > 0,
            "折叠期间应继续渲染缓存预览内容，不能先瞬灭"
        );
        assert!(
            rt.find("fold-restore-confirm").is_none(),
            "折叠归零后应卸载恢复确认块"
        );
        assert!(!rt.state.tick_folds(), "折叠完成后静止");
    }

    /// Shift 区间多选：以最近勾选为锚，按可见行序扩选并替换选区（R47）。
    #[test]
    fn shift_click_extends_multi_selection_from_anchor() {
        let snapshot = crate::service::Snapshot {
            tasks: vec![
                task_item(1, "甲", 0),
                task_item(2, "乙", 0),
                task_item(3, "丙", 0),
                task_item(4, "丁", 0),
            ],
            all: 4,
            undone: 4,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        state.toggle_multi(2);
        assert_eq!(state.multi_anchor, Some(2));
        assert_eq!(state.multi, [2].into_iter().collect());
        state.toggle_multi_shift(4);
        assert!(state.multi_mode);
        assert_eq!(state.multi, [2, 3, 4].into_iter().collect());
        assert_eq!(state.multi_anchor, Some(2), "Shift 不移动锚点");
        state.clear_multi();
        assert!(state.multi.is_empty());
        assert_eq!(state.multi_anchor, None);
    }

    /// 标签管理行内编辑：编辑态行内出保存/取消，隐藏底部新建行（R47）。
    #[test]
    fn label_manager_inline_edit_swaps_row_controls() {
        use orbit_core::models::business::TodoLabel;
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            labels: vec![TodoLabel {
                id: 5,
                uuid: "l5".to_string(),
                title: "工作".to_string(),
                hex_color: "#3b82f6".to_string(),
                is_deleted: 0,
                created_at: 1,
                updated_at: 1,
                deleted_at: None,
                version: 1,
            }],
            ..crate::service::Snapshot::default()
        });
        state.open_label_manager();
        state.begin_label_edit(5);
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("label-row-5").is_some());
        assert!(rt.find("label-save").is_some(), "编辑态应出现行内保存钮");
        assert!(rt.find("label-cancel").is_some(), "编辑态应出现取消钮");
        assert!(rt.find("label-add").is_none(), "编辑态不再显示底部新建行");
        rt.update(|s, _| s.cancel_label_edit());
        rt.frame(0.0);
        assert!(rt.find("label-edit").is_some(), "取消后恢复编辑入口");
        assert!(rt.find("label-add").is_some(), "取消后恢复新建行");
    }

    /// 侧栏折叠手动覆盖 + 未分组前驱偏好落盘（R47）。
    #[test]
    fn sidebar_toggle_records_manual_override_and_persists_ungrouped_anchor() {
        let mut state = State::default();
        assert!(!state.sidebar_collapsed);
        state.toggle_sidebar_collapsed();
        assert!(state.sidebar_collapsed);
        assert_eq!(state.sidebar_manual_collapsed, Some(true));
        state.toggle_sidebar_collapsed();
        assert!(!state.sidebar_collapsed);
        assert_eq!(state.sidebar_manual_collapsed, Some(false));
        let dir = std::env::temp_dir().join(format!("orbit-rune-sidebar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let prefs = crate::settings::Prefs {
            sidebar_collapsed: Some(true),
            sidebar_ungrouped_after: Some(42),
            ..Default::default()
        };
        crate::settings::save(&dir, &prefs);
        let loaded = crate::settings::load(&dir);
        assert_eq!(loaded.sidebar_collapsed, Some(true));
        assert_eq!(loaded.sidebar_ungrouped_after, Some(42));
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// 非列表四视图与列表统一使用底部悬浮快速添加（隐藏旧常驻条）。
    #[test]
    fn non_list_views_keep_quick_add_bar() {
        use crate::state::{Page, QuickView, ViewMode};
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Todo;
        state.quick = QuickView::All;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        for view in [
            ViewMode::Board,
            ViewMode::Calendar,
            ViewMode::Table,
            ViewMode::Matrix,
        ] {
            rt.update(|s, _| s.view_mode = view);
            rt.frame(0.0);
            assert!(
                rt.find("quick-add-floating-wrap").is_some(),
                "{:?} 缺底部悬浮快加容器",
                view
            );
            assert!(
                rt.find("view-quick-add").is_none(),
                "{:?} 仍残留旧底部快加条",
                view
            );
            assert!(rt.find("quick-add").is_some(), "{:?} 缺快速添加条", view);
            assert!(
                rt.find("quick-add-input").is_some(),
                "{:?} 缺快速添加输入框",
                view
            );
        }
    }

    /// 模态打开时列表快捷键与 `?`/Ctrl 全局键不得穿透；命令面板内 `?` 仅作为文本。
    #[test]
    fn modal_overlays_block_global_shortcuts() {
        use rune::{Key, KeyEvent, Mods};
        let snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "甲", 0), task_item(2, "乙", 0)],
            all: 2,
            undone: 2,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        state.cursor = Some(1);
        state.selected = Some(1);
        state.plan_day.open = true;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.update(|s, tx| {
            let down = KeyEvent {
                key: Key::Down,
                mods: Mods::NONE,
            };
            assert!(!crate::state::on_key(s, &down, tx));
            assert_eq!(s.cursor, Some(1), "规划今天打开时 Down 不得移动底层光标");
            let help = KeyEvent {
                key: Key::Text("?".to_string()),
                mods: Mods::NONE,
            };
            assert!(!crate::state::on_key(s, &help, tx));
            assert!(!s.shortcut_help_open, "模态打开时 ? 不得弹出帮助");
        });
        // 命令面板聚焦时 `?` 返回 false 交给输入框，不得触发帮助。
        rt.update(|s, tx| {
            s.plan_day.open = false;
            s.palette_open = true;
            let help = KeyEvent {
                key: Key::Text("?".to_string()),
                mods: Mods::NONE,
            };
            assert!(!crate::state::on_key(s, &help, tx));
            assert!(!s.shortcut_help_open);
            assert!(s.palette_open);
        });
        // Ctrl+Shift+M 切换多选模式（手册声明的快捷键）。
        rt.update(|s, tx| {
            s.palette_open = false;
            let ev = KeyEvent {
                key: Key::Command('m'),
                mods: Mods {
                    shift: true,
                    cmd: true,
                    ctrl: true,
                    ..Mods::NONE
                },
            };
            assert!(crate::state::on_key(s, &ev, tx));
            assert!(s.multi_mode);
        });
    }

    /// 回收站批量操作：3 秒冷静期（对齐 Tauri 3s 时停）内确认无效；满 3 秒后清空并保留 5s 撤销。
    #[test]
    fn trash_purge_requires_three_second_hold_and_keeps_undo() {
        use orbit_core::models::business::TodoTask;
        let mut state = State::default();
        state.trash.push(TodoTask {
            id: 7,
            uuid: "t7".to_string(),
            title: "过期任务".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 1,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: Some(2_000),
            version: 1,
        });
        state.anim_t = 10.0;
        state.ask_trash_purge_all();
        assert_eq!(state.danger_remaining(), 3);
        state.anim_t = 12.9;
        state.confirm_danger();
        assert_eq!(state.trash.len(), 1, "3 秒冷静期内不得清空");
        state.anim_t = 13.0;
        state.confirm_danger();
        assert!(state.trash.is_empty(), "满 3 秒后清空");
        assert!(state.pending_purge.is_some(), "清空后仍进入 5s 撤销窗口");
        state.anim_t = 20.0;
        state.ask_trash_purge_expired();
        assert!(
            state.danger.is_none(),
            "没有已过保留期的条目时不弹确认（GPUI 同口径）"
        );
        state.trash.push(TodoTask {
            id: 8,
            uuid: "t8".to_string(),
            title: "过期任务".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 1,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: Some(chrono::Local::now().timestamp_millis() - 40 * 86_400_000),
            version: 1,
        });
        state.ask_trash_purge_expired();
        assert_eq!(state.danger_remaining(), 3);
    }

    /// 进入回收站撤防行内确认与回收站危险弹层；虚拟行代次使用 trash_gen。
    #[test]
    fn open_trash_disarms_confirmations() {
        let mut state = State::default();
        state.purge_confirm = Some(7);
        state.ask_trash_purge_all();
        state.open_trash();
        assert_eq!(state.page, crate::state::Page::Trash);
        assert!(state.danger.is_none());
        assert_eq!(state.purge_confirm, None);
    }

    /// 回收站多选：Shift 区间按可见行扩选；批量彻底删除走 3s 冷静期并保留 5s 撤销窗。
    #[test]
    fn trash_multi_select_shift_and_batch_purge() {
        use orbit_core::models::business::TodoTask;
        let make = |id: i64, title: &str| TodoTask {
            id,
            uuid: format!("t{id}"),
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 1,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: Some(2_000),
            version: 1,
        };
        let mut state = State::default();
        state.trash = vec![make(1, "甲"), make(2, "乙"), make(3, "丙"), make(4, "丁")];
        state.toggle_trash_selected(2);
        state.toggle_trash_selected_shift(4);
        assert_eq!(state.trash_selected, [2, 3, 4].into_iter().collect());
        assert_eq!(state.trash_anchor, Some(2), "Shift 不移动锚点");
        state.ask_trash_purge_selected();
        assert_eq!(state.danger_remaining(), 3);
        state.anim_t = 2.9;
        state.confirm_danger();
        assert_eq!(state.trash.len(), 4, "冷静期内不得批量删除");
        state.anim_t = 3.0;
        state.confirm_danger();
        assert_eq!(
            state.trash.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![1]
        );
        assert!(state.trash_selected.is_empty());
        let pending = state.pending_purge.as_ref().expect("5s 撤销窗");
        let mut ids = pending.ids.clone();
        ids.sort_unstable();
        assert_eq!(ids, vec![2, 3, 4]);
    }

    /// 回收站保留期文案对齐 GPUI `trash_expires_label`。
    #[test]
    fn trash_expires_label_matches_gpui() {
        assert_eq!(crate::logic::trash_expires_label(None, 30, 0), "—");
        assert_eq!(
            crate::logic::trash_expires_label(Some(1_000), 7, 1_000),
            "7 天后自动清除"
        );
        assert_eq!(
            crate::logic::trash_expires_label(Some(1_000), 7, 1_000 + 8 * 86_400_000),
            "即将自动清除"
        );
        assert!(crate::logic::trash_expires_label(Some(1_000), 0, 1_000).starts_with("删除于 "));
    }

    /// 备份周期细项 UI：每周/每月/每年/每小时分别渲染对应配置控件。
    #[test]
    fn backup_schedule_detail_rows_render_per_kind() {
        use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
        let cases = [
            (ScheduleType::Hourly, "backup-minute"),
            (ScheduleType::Weekly, "backup-weekday"),
            (ScheduleType::Monthly, "backup-day"),
            (ScheduleType::Yearly, "backup-month"),
        ];
        for (kind, key) in cases {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(crate::service::Snapshot::default());
            let mut data = crate::service::SettingsData::default();
            data.backup_prefs.schedule_type = kind;
            state.settings_data = Some(data);
            state.page = crate::state::Page::Settings;
            state.settings_section = 1;
            state.data_dir =
                std::env::temp_dir().join(format!("orbit-rune-backup-ui-{}", std::process::id()));
            let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
            rt.frame(0.0);
            assert!(rt.find(key).is_some(), "{kind:?} 应渲染 {key}");
        }
    }

    /// 侧栏到期回顾项目行显示可点击「待回顾」徽标。
    #[test]
    fn sidebar_project_shows_review_due_badge() {
        let mut item = project(1, "p1", "季度复盘", None);
        item.review_interval_days = Some(7);
        let due = orbit_core::api::project_review_api::ProjectReviewStatus {
            project: item.clone(),
            due_day_index: 20_000,
            overdue_days: 2,
            open_task_count: 1,
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            projects: vec![item],
            review_due: vec![due],
            ..crate::service::Snapshot::default()
        });
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("project-review-1").is_some(), "待回顾徽标缺失");
    }

    /// 系统「减少动效」停播自定义图标动效；「提高对比度 / 文本缩放」接入主题并零逃逸。
    #[test]
    fn system_reduced_motion_and_contrast_are_honored() {
        use crate::state::{Page, QuickView, ViewMode};

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task_item(1, "高对比任务", 0), task_item(2, "已完成", 1)],
            all: 2,
            undone: 1,
            done: 1,
            today: 1,
            week: 1,
            projects: vec![project(1, "p1", "工作", None)],
            ..crate::service::Snapshot::default()
        });
        state.quick = QuickView::All;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-a11y-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (900.0, 600.0), Env::new(true, 1.0));
        rt.set_system_reduced_motion(true);
        rt.set_system_increased_contrast(true);
        rt.set_system_text_scale(1.25);
        rt.update(|s, _| s.start_icon_play("view-board", crate::icon_motion::Motion::Pop));
        rt.frame(0.0);
        assert!(rt.state.reduced_motion.get(), "视图应读取系统减少动效标志");
        assert!(
            rt.state.icon_pose("view-board").is_none(),
            "减少动效下不播自定义图标动效"
        );
        // 高对比 + 文本缩放 1.25：主视图与统计页在 900×600 下仍零横向逃逸。
        rt.update(|s, _| {
            s.page = Page::Todo;
            s.view_mode = ViewMode::Board;
        });
        rt.frame(0.0);
        rt.update(|s, _| s.page = Page::Stats);
        rt.frame(0.0);
        let escapes: Vec<String> = rt
            .overflow_warnings()
            .into_iter()
            .filter(|w| matches!(w.kind, rune::OverflowKind::Escape))
            .map(|w| format!("{}（{:.1}pt）", w.message, w.overflow_pt))
            .collect();
        assert!(
            escapes.is_empty(),
            "高对比/文本缩放下横向逃逸：{}",
            escapes.join("; ")
        );
        // 恢复系统文本缩放，避免全局原子影响后续用例。
        rt.set_system_text_scale(1.0);
        rt.frame(0.0);
    }

    /// 统计页空库走页面级空态（对齐 Tauri）；今日条有「每日容量 + min」控件且 900×600 零逃逸。
    #[test]
    fn stats_empty_and_today_capacity_controls_render() {
        use crate::state::{Page, QuickView};

        let mut empty = State::default();
        empty.boot = crate::state::Boot::Ready;
        empty.snapshot = Some(crate::service::Snapshot::default());
        empty.page = Page::Stats;
        empty.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-stats-empty-{}", std::process::id()));
        empty.rebuild_rows();
        let mut rt = Runtime::new(empty, app::view, (1280.0, 832.0), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(rt.find("stats-empty").is_some(), "空库统计页应走页面级空态");
        assert!(
            rt.find("stats-heatmap").is_none(),
            "空库不应渲染零值热力图卡片"
        );

        let today = crate::logic::local_today_zero();
        let mut task = task_item(1, "今日排程任务", 0);
        task.due_date = Some(today);
        task.duration_minutes = Some(60);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task],
            all: 1,
            undone: 1,
            today: 1,
            ..crate::service::Snapshot::default()
        });
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-today-strip-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (900.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(crate::logic::DEFAULT_CAPACITY_MINUTES, 480);
        assert!(rt.find("today-strip").is_some(), "今日条应渲染");
        assert!(
            rt.find("capacity-field").is_some(),
            "每日容量标签/单位行应渲染"
        );
        assert!(rt.find("capacity-budget").is_some(), "容量预算输入应渲染");
        let escapes: Vec<String> = rt
            .overflow_warnings()
            .into_iter()
            .filter(|w| matches!(w.kind, rune::OverflowKind::Escape))
            .map(|w| format!("{}（{:.1}pt）", w.message, w.overflow_pt))
            .collect();
        assert!(
            escapes.is_empty(),
            "900×600 今日条逃逸：{}",
            escapes.join("; ")
        );
    }

    /// 批量操作撤销载荷：状态流转 / 我的一天动态增删 / 项目移动（含旧位置）。
    #[test]
    fn batch_actions_record_status_myday_project_undo() {
        use crate::state::{BatchUndo, FieldUndo, Page, QuickView};
        use orbit_core::db::{lifecycle, pool::init_pool_unencrypted};

        let dir =
            std::env::temp_dir().join(format!("orbit-rune-batch-undo-{}", std::process::id()));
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

        let today = crate::logic::local_today_zero();
        let mut base = crate::service::Snapshot::default();
        let mut a = task_item(1, "甲", 0);
        a.project_id = Some(10);
        a.position = 1.0;
        let mut b = task_item(2, "乙", 0);
        b.position = 2.0;
        let mut c = task_item(3, "丙", 0);
        c.project_id = Some(20);
        c.position = 5.0;
        base.tasks = vec![a, b, c];
        for (index, task) in base.tasks.iter().enumerate() {
            base.task_by_id.insert(task.id, index);
        }
        base.all = 3;
        base.undone = 3;
        base.today = 3;

        let make = |snapshot: crate::service::Snapshot, multi: &[i64]| {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(snapshot);
            state.page = Page::Todo;
            state.quick = QuickView::All;
            state.pool = Some(pool.clone());
            state.multi_mode = true;
            state.multi = multi.iter().copied().collect();
            state.data_dir = dir.clone();
            state.rebuild_rows();
            state
        };

        // 全部未完成 → 目标 doing；撤销记录旧状态。
        let mut state = make(base.clone(), &[1, 2]);
        assert_eq!(state.batch_status_target(), "doing");
        state.batch_toggle_status();
        assert!(state.multi.is_empty(), "批量动作后退出多选");
        match state.field_undo.last() {
            Some(FieldUndo::Batch(BatchUndo::Status(items))) => {
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].previous_status, "pending");
                assert!(!items[0].previous_done);
            }
            _ => panic!("缺少批量状态撤销载荷"),
        }

        // 全部已完成 → 目标 pending；撤销保留 done/status/done_at。
        let mut done_snapshot = base.clone();
        done_snapshot.tasks[0].done = 1;
        done_snapshot.tasks[0].status = "done".to_string();
        done_snapshot.tasks[0].done_at = Some(77);
        let mut state = make(done_snapshot, &[1]);
        assert_eq!(state.batch_status_target(), "pending");
        state.batch_toggle_status();
        match state.field_undo.last() {
            Some(FieldUndo::Batch(BatchUndo::Status(items))) => {
                assert!(items[0].previous_done);
                assert_eq!(items[0].previous_status, "done");
                assert_eq!(items[0].previous_done_at, Some(77));
            }
            _ => panic!("缺少已完成任务的批量状态撤销载荷"),
        }

        // 我的一天：未加入 → 加入（撤销 None）；全部已在今天 → 移出（撤销保留原时间）。
        let mut state = make(base.clone(), &[1, 2]);
        assert!(!state.multi_all_my_day());
        state.batch_my_day();
        match state.field_undo.last() {
            Some(FieldUndo::Batch(BatchUndo::MyDay(items))) => {
                assert_eq!(items, &vec![(1, None), (2, None)]);
            }
            _ => panic!("缺少批量我的一天撤销载荷"),
        }
        let mut my_snapshot = base.clone();
        my_snapshot.tasks[0].my_day_date = Some(today);
        my_snapshot.tasks[1].my_day_date = Some(today);
        let mut state = make(my_snapshot, &[1, 2]);
        assert!(state.multi_all_my_day());
        state.batch_my_day();
        match state.field_undo.last() {
            Some(FieldUndo::Batch(BatchUndo::MyDay(items))) => {
                assert_eq!(items, &vec![(1, Some(today)), (2, Some(today))]);
            }
            _ => panic!("缺少移出我的一天的撤销载荷"),
        }

        // 批量移动项目：撤销记录旧 project_id + position；新位置由纯逻辑按目标项目尾序计算。
        let mut state = make(base.clone(), &[2]);
        state.batch_set_project(Some(20));
        match state.field_undo.last() {
            Some(FieldUndo::Batch(BatchUndo::Project(items))) => {
                assert_eq!(items, &vec![(2, None, 2.0)]);
            }
            _ => panic!("缺少批量移动项目撤销载荷"),
        }
        let plan = crate::logic::plan_batch_project_positions(&[2], Some(20), &base.tasks);
        assert!(
            plan[0].1 > 5.0,
            "移动后的位置应接在目标项目现有尾序 5.0 之后"
        );

        tokio_rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 服务层批量写入口径：项目+位置原子写、状态恢复、我的一天恢复均可往返。
    #[test]
    fn batch_service_helpers_round_trip() {
        use orbit_core::db::{lifecycle, pool::init_pool_unencrypted};
        use orbit_core::models::business::{TodoProjectCreateInput, TodoTaskCreateInput};

        let dir = std::env::temp_dir().join(format!("orbit-rune-batch-svc-{}", std::process::id()));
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
        let project = tokio_rt
            .block_on(orbit_core::api::business_api::create_todo_project(
                &pool,
                &TodoProjectCreateInput {
                    title: "目标项目".to_string(),
                    description: None,
                    hex_color: None,
                    sort_order: None,
                    parent_uuid: None,
                },
            ))
            .expect("project");
        let task = tokio_rt
            .block_on(orbit_core::api::business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "批处理任务".to_string(),
                    ..Default::default()
                },
            ))
            .expect("task");
        let task_row = |pool: &sqlx::SqlitePool| {
            let snapshot = tokio_rt
                .block_on(crate::service::load_snapshot(pool))
                .expect("snapshot");
            snapshot
                .tasks
                .into_iter()
                .find(|item| item.id == task.id)
                .expect("task row")
        };

        tokio_rt
            .block_on(crate::service::move_to_project(
                &pool,
                task.id,
                Some(project.id),
                123.5,
            ))
            .expect("move project");
        let row = task_row(&pool);
        assert_eq!(row.project_id, Some(project.id));
        assert!((row.position - 123.5).abs() < 1e-9);

        tokio_rt
            .block_on(crate::service::set_status(
                &pool,
                task.id,
                "doing".to_string(),
            ))
            .expect("set doing");
        let row = task_row(&pool);
        assert_eq!(row.status, "doing");
        assert_eq!(row.done, 0);

        tokio_rt
            .block_on(crate::service::restore_status(
                &pool,
                task.id,
                "done".to_string(),
                true,
                Some(777),
            ))
            .expect("restore status");
        let row = task_row(&pool);
        assert_eq!(row.status, "done");
        assert_eq!(row.done, 1);
        assert_eq!(row.done_at, Some(777));

        tokio_rt
            .block_on(crate::service::set_my_day(&pool, task.id, true))
            .expect("set my day");
        assert!(task_row(&pool).my_day_date.is_some());
        tokio_rt
            .block_on(crate::service::restore_my_day(&pool, task.id, None))
            .expect("restore my day");
        assert_eq!(task_row(&pool).my_day_date, None);

        tokio_rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 批量条（含新增状态按钮/动态标签）在 900×600 最小窗下不横向逃逸。
    #[test]
    fn batch_bar_fits_min_window() {
        use crate::state::{Page, QuickView};

        let snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "批量甲", 0), task_item(2, "批量乙", 0)],
            all: 2,
            undone: 2,
            today: 2,
            ..crate::service::Snapshot::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.multi_mode = true;
        state.multi.insert(1);
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-batch-bar-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (900.0, 600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "batch-status",
            "batch-myday",
            "batch-project-btn",
            "batch-duplicate",
            "batch-cancel",
        ] {
            assert!(rt.find(key).is_some(), "批量条缺少 {key}");
        }
        let escapes: Vec<String> = rt
            .overflow_warnings()
            .into_iter()
            .filter(|w| matches!(w.kind, rune::OverflowKind::Escape))
            .map(|w| format!("{}（{:.1}pt）", w.message, w.overflow_pt))
            .collect();
        assert!(
            escapes.is_empty(),
            "900×600 批量条逃逸：{}",
            escapes.join("; ")
        );
    }

    /// 全局搜索项目命中渲染项目色行；更新可用时关于页给复制下载链接动作。
    #[test]
    fn search_project_row_and_update_copy_link_render() {
        use crate::state::{Page, QuickView};
        use orbit_core::api::business_api::GlobalSearchResult;

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.search_open = true;
        state.search = rune::TextEdit::new("季度");
        state.search_results = Some(GlobalSearchResult {
            tasks: Vec::new(),
            projects: vec![project(7, "p7", "季度复盘项目", None)],
            comments: Vec::new(),
        });
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-search-color-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("search-project-7").is_some(),
            "全局搜索项目命中应渲染"
        );

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::About;
        state.about_tab = 0;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.update_available = Some(crate::updater::DesktopUpdate {
            version: "9.9.9".to_string(),
            notes: Some("测试更新".to_string()),
            url: "https://example.invalid/Orbit-Rune-setup.exe".to_string(),
            signature: String::new(),
        });
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-update-copy-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(false, 1.0));
        rt.frame(0.0);
        assert!(rt.find("action-发现新版本").is_some(), "发现新版本行");
        assert!(
            rt.find("action-复制下载链接").is_some(),
            "复制下载链接行（对齐 Tauri 手动下载回退）"
        );
    }

    /// 已归档项目可被 project_of 解析、可从归档区取消归档；归档当前项目退出过滤视图。
    #[test]
    fn archived_project_can_be_unarchived_and_clears_active_filter() {
        use crate::state::Page;

        let mut archived = project(7, "p7", "归档项目", None);
        archived.is_archived = 1;
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            archived_projects: vec![archived],
            ..crate::service::Snapshot::default()
        });
        state.archived_open = true;
        state.page = Page::Todo;
        state.quick = crate::state::QuickView::All;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-archive-{}", std::process::id()));
        assert!(state.project_of(7).is_some(), "归档项目应可按 id 解析");
        state.project_filter = Some(Some(7));
        state.project_scope = Some(std::collections::HashSet::from([7]));
        state.page = Page::Settings;
        state.set_project_archived(7, true);
        assert_eq!(state.page, Page::Todo, "归档当前项目应回待办页");
        assert!(state.project_filter.is_none(), "归档当前项目应清除过滤");
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("project-unarchive-7").is_some(),
            "归档区项目行应提供取消归档入口"
        );
    }

    /// 日历滚轮翻页（阈值 + 冷却）、年视图跳日与「+N 条」展开浮层。
    #[test]
    fn calendar_wheel_jump_and_day_popup_work() {
        use crate::state::{CalendarMode, Page, QuickView, ViewMode};

        let today = crate::logic::local_today_zero();
        let mut task = task_item(1, "溢出任务", 0);
        task.due_date = Some(today);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot {
            tasks: vec![task],
            all: 1,
            undone: 1,
            today: 1,
            ..crate::service::Snapshot::default()
        });
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.view_mode = ViewMode::Calendar;
        state.calendar_mode = CalendarMode::Month;
        state.anim_t = 1.0;
        assert!(state.calendar_wheel_step(10.0));
        assert_eq!(state.calendar_month, 0, "小位移不翻页");
        assert!(state.calendar_wheel_step(20.0));
        assert_eq!(state.calendar_month, 1, "累计 ≥24 翻到下月");
        assert!(state.calendar_wheel_step(40.0));
        assert_eq!(state.calendar_month, 1, "180ms 冷却内连滚不连跳");
        state.anim_t = 2.0;
        assert!(state.calendar_wheel_step(-30.0));
        assert_eq!(state.calendar_month, 0);

        let target = crate::logic::day_start(today + 40 * 86_400_000);
        state.jump_calendar_day(target);
        assert_eq!(state.calendar_mode, CalendarMode::Month);
        assert_eq!(state.calendar_selected_day, Some(target));

        state.calendar_mode = CalendarMode::Month;
        state.calendar_month = 0;
        state.calendar_day_popup = Some(today);
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-cal-popup-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("calendar-day-popup").is_some(), "展开浮层应渲染");
        assert!(rt.find("calendar-day-popup-card").is_some());
        assert!(
            rt.find("calendar-popup-task-1").is_some(),
            "浮层列出当天任务"
        );
    }

    /// 批量删除先弹确认（未确认不退出多选）；Esc 清空多选并退出多选模式。
    #[test]
    fn batch_delete_requires_confirmation() {
        use crate::state::{Page, QuickView};

        let mut snapshot = crate::service::Snapshot {
            tasks: vec![task_item(1, "批删甲", 0), task_item(2, "批删乙", 0)],
            all: 2,
            undone: 2,
            today: 2,
            ..crate::service::Snapshot::default()
        };
        for (index, task) in snapshot.tasks.iter().enumerate() {
            snapshot.task_by_id.insert(task.id, index);
        }
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.multi_mode = true;
        state.multi = [1, 2].into_iter().collect();
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-batch-del-{}", std::process::id()));
        state.rebuild_rows();
        state.batch_delete();
        assert!(!state.multi.is_empty(), "未确认前不执行删除");
        assert_eq!(
            state.simple_confirm.as_ref().map(|confirm| confirm.kind),
            Some("batch-delete")
        );
        state.cancel_simple_confirm();
        assert!(state.simple_confirm.is_none());
        assert_eq!(state.multi.len(), 2);
    }

    /// 关于页开源组件：查询/来源筛选/排序/详情展开均可交互。
    #[test]
    fn about_oss_filter_sort_and_detail_render() {
        use crate::state::Page;

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::About;
        state.about_tab = 3;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-about-oss-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "about-oss-query",
            "about-oss-filter",
            "about-oss-sort",
            "about-oss-dir",
            "setting-rune",
            "setting-tokio",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }

        rt.update(|s, _| s.about_oss_filter = 1);
        rt.frame(0.0);
        assert!(rt.find("setting-rune").is_some());
        assert!(rt.find("setting-rune-kit").is_some());
        assert!(
            rt.find("setting-tokio").is_none(),
            "来源筛选应隐藏第三方组件"
        );

        rt.update(|s, _| {
            s.about_oss_filter = 0;
            s.about_oss_query = rune::TextEdit::new("serde");
        });
        rt.frame(0.0);
        assert!(rt.find("setting-serde").is_some());
        assert!(rt.find("setting-serde_json").is_some());
        assert!(rt.find("setting-tokio").is_none(), "查询应过滤组件");

        rt.update(|s, _| {
            s.about_oss_filter = 1;
            s.about_oss_query = rune::TextEdit::new("");
            s.about_oss_sort = 0;
            s.about_oss_desc = false;
        });
        rt.frame(0.0);
        let (x, y) = rt
            .find("about-oss-toggle-rune")
            .expect("rune detail toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.find("about-oss-detail-rune").is_some(),
            "点击详情应展开组件明细"
        );
    }

    /// 诊断分区补齐运行环境与设备标识（可复制）行。
    #[test]
    fn diagnostics_shows_environment_and_device_id() {
        use crate::state::Page;

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Settings;
        state.settings_section = 11;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-diagnostics-{}", std::process::id()));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "setting-运行环境",
            "action-设备标识",
            "setting-数据库体积",
            "setting-附件缓存",
            "setting-墓碑行",
        ] {
            assert!(rt.find(key).is_some(), "缺少 {key}");
        }
    }

    /// 关于页更新日志：参考 Arke 折叠行，默认只展开最新版本；点击旧版本行可展开/收起（可多开）。
    #[test]
    fn about_changelog_accordion_defaults_to_latest_and_toggles() {
        use crate::state::Page;

        let versions = orbit_core::api::changelog_api::changelog_versions();
        assert!(versions.len() >= 2, "需要至少两个已发布版本");
        let latest = versions[0].version.clone();
        let older = versions[1].version.clone();

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::About;
        state.about_tab = 1;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-about-changelog-{}", std::process::id()));
        // 最高版本展开后内容较长：用高视口保证旧版本行在可点击区域内。
        let mut rt = Runtime::new(state, app::view, (1280.0, 1800.0), Env::new(true, 1.0));
        rt.frame(0.0);

        assert!(
            rt.find(&format!("about-changelog-{latest}")).is_some(),
            "最新版本行应常显"
        );
        assert!(
            rt.find(&format!("about-changelog-body-{latest}")).is_some(),
            "默认应展开最新版本"
        );
        assert!(
            rt.find(&format!("about-changelog-body-{older}")).is_none(),
            "旧版本默认应收起"
        );

        let (x, y) = rt
            .find(&format!("about-changelog-{older}"))
            .expect("旧版本行");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.find(&format!("about-changelog-body-{older}")).is_some(),
            "点击旧版本行应展开其内容"
        );
        assert!(
            rt.find(&format!("about-changelog-body-{latest}")).is_some(),
            "可多开：展开旧版本不应收起最新版本"
        );

        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.find(&format!("about-changelog-body-{older}")).is_none(),
            "再次点击应收起旧版本"
        );
    }

    /// 附件移除与子任务删除先走二次确认弹层（R52）。
    #[test]
    fn attachment_and_subtask_delete_require_confirmation() {
        let mut state = State::default();
        state.ask_remove_attachment(9);
        let confirm = state.simple_confirm.as_ref().expect("attachment confirm");
        assert_eq!(confirm.kind, "attachment-remove");
        assert_eq!(confirm.target, Some(9));
        state.cancel_simple_confirm();
        assert!(state.simple_confirm.is_none());

        state.ask_delete_subtask(7, "子任务甲");
        let confirm = state.simple_confirm.as_ref().expect("subtask confirm");
        assert_eq!(confirm.kind, "subtask-delete");
        assert_eq!(confirm.target, Some(7));
        assert!(confirm.message.contains("子任务甲"));
    }

    /// 列表分组头可点击折叠/展开：折叠后任务行隐藏，再点恢复。
    #[test]
    fn list_group_header_click_toggles_collapsed_rows() {
        use crate::state::{Page, QuickView};

        let mut task = task_item(1, "逾期任务", 0);
        task.due_date = Some(crate::logic::now_ms() - 3_600_000);
        let mut snapshot = crate::service::Snapshot {
            tasks: vec![task],
            all: 1,
            undone: 1,
            ..crate::service::Snapshot::default()
        };
        snapshot.task_by_id.insert(1, 0);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-group-toggle-{}", std::process::id()));
        state.rebuild_rows();
        assert!(!state.collapsed.contains("overdue"));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            matches!(
                rt.state.rows.first(),
                Some(crate::logic::ListRow::Header(header)) if header.key == "overdue"
            ),
            "首行应为逾期分组头：{:?}",
            rt.state.rows.len()
        );
        let (x, y) = rt.find("overdue").expect("overdue header");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.collapsed.contains("overdue"), "点击分组头应折叠");
        assert!(rt.find("task-1").is_none(), "折叠后任务行隐藏");
        let (x, y) = rt.find("overdue").expect("overdue header");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.collapsed.contains("overdue"), "再点应展开");
        assert!(rt.find("task-1").is_some(), "展开后任务行恢复");
    }

    /// 表格空库显示页面级 EmptyState（不再是一张空白卡）。
    #[test]
    fn table_empty_state_renders_inside_card() {
        use crate::state::{Page, ViewMode};

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.page = Page::Todo;
        state.view_mode = ViewMode::Table;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-table-empty-{}", std::process::id()));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("table-empty").is_some(), "空表应渲染 EmptyState");
        assert!(rt.find("table-card").is_some());
    }

    /// 跨字号几何：900×600 + 字号档 0/2/4 下主视图/页面/设置分区零横向逃逸；
    /// 夹具覆盖云端孤儿逐项清单、字体族清除钮与 DEV 测试数据确认条等新行。
    #[test]
    fn max_font_scale_surfaces_have_no_escape() {
        use crate::state::{CalendarMode, Page, QuickView, ViewMode};
        use orbit_core::api::cloud_sync_api::{CloudUnusedAttachmentView, CloudUnusedScanResult};

        let mut task = task_item(1, "超大字号任务标题用于检查换行与截断", 0);
        task.due_date = Some(crate::logic::local_today_zero());
        let mut snapshot = crate::service::Snapshot {
            tasks: vec![task],
            projects: vec![project(1, "p1", "工作项目", None)],
            all: 1,
            undone: 1,
            today: 1,
            ..crate::service::Snapshot::default()
        };
        snapshot.task_by_id.insert(1, 0);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.page = Page::Todo;
        state.quick = QuickView::All;
        state.data_dir =
            std::env::temp_dir().join(format!("orbit-rune-font-matrix-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&state.data_dir);
        state.settings_data = Some(crate::service::SettingsData::default());
        state.font_family_input = rune::TextEdit::new("霞鹜文楷, Microsoft YaHei UI");
        state.dev_seed_confirm = Some((false, 2));
        state.cloud_orphans = Some(CloudUnusedScanResult {
            items: vec![CloudUnusedAttachmentView {
                hash: "0123456789abcdef0123456789abcdef".to_string(),
                cipher_bytes: 2_097_152,
                last_modified: 1_797_293_600,
                kind: "both".to_string(),
                original_name:
                    "一个非常非常长的云端孤儿附件文件名用于验证在大字号与最小窗下不会横向逃逸.png"
                        .to_string(),
                size_bytes: 4_194_304,
                is_local_cached: 1,
                is_uploaded: 1,
            }],
            epoch: 1,
            min_age_secs: 30 * 86_400,
        });
        state
            .cloud_orphans_checked
            .insert("0123456789abcdef0123456789abcdef".to_string());
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (900.0, 600.0), Env::new(false, 1.0));
        rt.update(|s, _| {
            s.viewport_w = 900.0;
            s.viewport_h = 600.0;
        });
        rt.frame(0.0);
        let mut failures = Vec::new();
        let check = |rt: &Runtime<State>, label: &str, failures: &mut Vec<String>| {
            for warning in rt.overflow_warnings() {
                if matches!(warning.kind, rune::OverflowKind::Escape) {
                    failures.push(format!(
                        "[{label}] {}（{:.1}pt）",
                        warning.message, warning.overflow_pt
                    ));
                }
            }
        };
        for scale in [0u8, 2, 4] {
            rt.update(|s, _| {
                s.set_font_scale_level(scale as usize);
                s.rebuild_rows();
            });
            rt.frame(0.0);
            for view in ViewMode::ALL {
                rt.update(|s, _| {
                    s.page = Page::Todo;
                    s.view_mode = view;
                });
                if view == ViewMode::Calendar {
                    for mode in CalendarMode::ALL {
                        rt.update(|s, _| s.calendar_mode = mode);
                        rt.frame(0.0);
                        check(
                            &rt,
                            &format!("s{scale}/Calendar/{}", mode.label()),
                            &mut failures,
                        );
                    }
                } else {
                    rt.frame(0.0);
                    check(&rt, &format!("s{scale}/{}", view.key()), &mut failures);
                }
            }
            for page in [Page::Stats, Page::Trash, Page::About] {
                rt.update(|s, _| s.page = page);
                rt.frame(0.0);
                check(&rt, &format!("s{scale}/{page:?}"), &mut failures);
            }
            for section in 0..=12u8 {
                rt.update(|s, _| {
                    s.page = Page::Settings;
                    s.settings_section = section;
                });
                rt.frame(0.0);
                check(&rt, &format!("s{scale}/Settings/{section}"), &mut failures);
            }
        }
        rt.update(|s, _| s.set_font_scale_level(1));
        let _ = std::fs::remove_dir_all(&rt.state.data_dir);
        assert!(
            failures.is_empty(),
            "字号档 0/2/4 / 900×600 横向逃逸：{}",
            failures.join("; ")
        );
    }

    /// R55：150%/175% 渲染缩放 × 6 套主题预设 × 字号档 × 主视图/关于页签/
    /// 13 设置分区/20 种弹层的零横向 Escape 矩阵（高 DPI 与主题覆盖面守卫）。
    #[test]
    fn dpi_theme_overlay_matrix_have_no_escape() {
        use crate::state::{DateTarget, Page, PlanDayState, QuickView, SimpleConfirm, ViewMode};
        use orbit_core::api::cloud_sync_api::{CloudUnusedAttachmentView, CloudUnusedScanResult};
        use orbit_core::db::{lifecycle, pool::init_pool_unencrypted};
        use orbit_core::models::business::TodoTaskCreateInput;

        fn reset_overlays(s: &mut State) {
            s.page = Page::Todo;
            s.quick = QuickView::All;
            s.view_mode = ViewMode::List;
            s.detail_open = true;
            s.detail_project_open = false;
            s.detail_labels_open = false;
            s.detail_repeat_open = false;
            s.detail_delete_open = false;
            s.desc_preview_open = false;
            s.palette_open = false;
            s.search_open = false;
            s.shortcut_help_open = false;
            s.create_open = false;
            s.project_editor_open = false;
            s.label_editor.open = false;
            s.filter_editor.open = false;
            s.batch_labels_open = false;
            s.review_open = false;
            s.weekly_review.open = false;
            s.plan_day.open = false;
            s.triage.open = false;
            s.csv_import.open = false;
            s.date_picker.open = false;
            s.theme_editor_open = false;
            s.holiday_range_open = false;
            s.simple_confirm = None;
            s.cloud_orphans = None;
            s.settings_section = 0;
            s.about_tab = 0;
            s.multi_mode = false;
            s.multi.clear();
        }

        let dir =
            std::env::temp_dir().join(format!("orbit-rune-dpi-matrix-{}", std::process::id()));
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
        let today = crate::logic::local_today_zero();
        let make = |title: &str| TodoTaskCreateInput {
            title: title.to_string(),
            description: Some(
                "带一段很长中文描述用于检查详情描述区在 175% 缩放与最大字号下不横向逃逸与正确换行"
                    .to_string(),
            ),
            priority: Some(3),
            due_date: Some(today + 3_600_000),
            start_date: Some(today),
            duration_minutes: Some(45),
            ..Default::default()
        };
        let task = tokio_rt
            .block_on(orbit_core::api::business_api::create_todo_task(
                &pool,
                &make("高 DPI 矩阵主任务标题用于检查截断与换行行为是否正确"),
            ))
            .expect("task");
        let related = tokio_rt
            .block_on(orbit_core::api::business_api::create_todo_task(
                &pool,
                &make("关联任务名称也写得很长用于检查双向关联行在窄栏下的截断处理"),
            ))
            .expect("related");
        let label = tokio_rt
            .block_on(crate::service::create_label(
                &pool,
                "很长的标签名称用于检查标签芯片截断".to_string(),
                Some("#3b82f6".to_string()),
            ))
            .expect("label");
        tokio_rt
            .block_on(crate::service::toggle_task_label(
                &pool, task.id, label, false,
            ))
            .expect("attach label");
        tokio_rt
            .block_on(crate::service::create_subtask(
                &pool,
                task.id,
                "很长的子任务标题用于检查子任务行在高字号下的截断与换行".to_string(),
            ))
            .expect("subtask");
        tokio_rt
            .block_on(crate::service::create_comment(
                &pool,
                task.id,
                "很长的一条评论内容用于检查评论卡片在最小窗与最大字号下不横向逃逸".to_string(),
            ))
            .expect("comment");
        tokio_rt
            .block_on(crate::service::create_reminder(
                &pool,
                task.id,
                today + 3_600_000,
            ))
            .expect("reminder");
        tokio_rt
            .block_on(crate::service::create_relation(&pool, task.id, related.id))
            .expect("relation");
        let snapshot = tokio_rt
            .block_on(crate::service::load_snapshot(&pool))
            .expect("snapshot");
        let detail = tokio_rt
            .block_on(crate::service::load_detail(&pool, task.id))
            .expect("detail");

        // 用例：窗口尺寸、Env.scale、暗色、字号档、主题预设 id。
        type MatrixCase<'a> = ((f32, f32), f32, bool, usize, &'a str);
        let cases: [MatrixCase<'_>; 6] = [
            ((900.0, 600.0), 1.75, true, 4, "default"),
            ((900.0, 600.0), 1.75, false, 4, "daylight"),
            ((900.0, 600.0), 1.5, true, 2, "obsidian"),
            ((1280.0, 832.0), 1.75, false, 2, "deep-sea"),
            ((1280.0, 832.0), 1.5, true, 0, "twilight"),
            ((1280.0, 832.0), 1.0, false, 0, "emerald-night"),
        ];
        let mut failures = Vec::new();
        for ((width, height), env_scale, dark, font_level, preset) in cases {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(snapshot.clone());
            state.selected = Some(task.id);
            state.detail_open = true;
            state.detail_data = Some(detail.clone());
            state.data_dir = dir.clone();
            state.settings_data = Some(crate::service::SettingsData::default());
            state.apply_theme_preset(preset);
            state.set_font_scale_level(font_level);
            state.rebuild_rows();
            let case = format!(
                "{width:.0}x{height:.0}@{env_scale}/{preset}/s{font_level}/{}",
                if dark { "暗" } else { "亮" }
            );
            let mut rt = Runtime::new(state, app::view, (width, height), Env::new(dark, env_scale));
            rt.update(|s, _| {
                s.viewport_w = width;
                s.viewport_h = height;
            });
            rt.frame(0.0);
            let check = |rt: &Runtime<State>, label: &str, failures: &mut Vec<String>| {
                for warning in rt.overflow_warnings() {
                    if matches!(warning.kind, rune::OverflowKind::Escape) {
                        failures.push(format!(
                            "[{case}/{label}] {}（{:.1}pt）",
                            warning.message, warning.overflow_pt
                        ));
                    }
                }
            };

            for view in ViewMode::ALL {
                rt.update(|s, _| {
                    s.page = Page::Todo;
                    s.view_mode = view;
                });
                if view == ViewMode::Calendar {
                    for mode in crate::state::CalendarMode::ALL {
                        rt.update(|s, _| s.calendar_mode = mode);
                        rt.frame(0.0);
                        check(&rt, &format!("Calendar/{}", mode.label()), &mut failures);
                    }
                } else {
                    rt.frame(0.0);
                    check(&rt, &format!("View/{}", view.key()), &mut failures);
                }
            }
            rt.update(|s, _| s.view_mode = ViewMode::List);
            for quick in QuickView::ALL {
                rt.update(|s, _| {
                    s.page = Page::Todo;
                    s.quick = quick;
                });
                rt.frame(0.0);
                check(&rt, &format!("Quick/{}", quick.key()), &mut failures);
            }
            rt.update(|s, _| s.quick = QuickView::All);
            for page in [Page::Stats, Page::Trash, Page::Settings] {
                rt.update(|s, _| s.page = page);
                rt.frame(0.0);
                check(&rt, &format!("Page/{page:?}"), &mut failures);
            }
            // 关于页四页签（应用信息 / 更新日志 / 开源许可 / 开源组件）。
            for tab in 0..=3u8 {
                rt.update(|s, _| {
                    s.page = Page::About;
                    s.about_tab = tab;
                });
                rt.frame(0.0);
                check(&rt, &format!("About/{tab}"), &mut failures);
            }
            // 设置 13 分区。
            for section in 0..=12u8 {
                rt.update(|s, _| {
                    s.page = Page::Settings;
                    s.settings_section = section;
                });
                rt.frame(0.0);
                check(&rt, &format!("Settings/{section}"), &mut failures);
            }

            // 弹层表面逐个检查：每次先回到基线，防叠加遮挡与状态串扰。
            reset_overlays(&mut rt.state);
            rt.frame(0.0);

            rt.update(|s, _| {
                s.palette_open = true;
                s.palette_query = rune::TextEdit::new("任务");
            });
            rt.frame(0.0);
            check(&rt, "Overlay/Palette", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| {
                s.search_open = true;
                s.search = rune::TextEdit::new("周报");
                s.search_results = Some(Default::default());
            });
            rt.frame(0.0);
            check(&rt, "Overlay/Search", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| s.shortcut_help_open = true);
            rt.frame(0.0);
            check(&rt, "Overlay/ShortcutHelp", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, tx| s.open_create(tx));
            rt.frame(0.0);
            check(&rt, "Overlay/CreateDrawer", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, tx| s.open_project_editor(None, tx));
            rt.frame(0.0);
            check(&rt, "Overlay/ProjectEditor", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| s.open_label_manager());
            rt.frame(0.0);
            check(&rt, "Overlay/LabelManager", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| s.open_filter_editor());
            rt.frame(0.0);
            check(&rt, "Overlay/FilterEditor", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| {
                s.multi.insert(task.id);
                s.multi_mode = true;
                s.open_batch_labels();
            });
            rt.frame(0.0);
            check(&rt, "Overlay/BatchLabels", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, tx| s.open_review(tx));
            rt.frame(0.0);
            check(&rt, "Overlay/ReviewCenter", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| s.open_weekly_review());
            rt.frame(0.0);
            check(&rt, "Overlay/WeeklyReview", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| {
                s.plan_day = PlanDayState {
                    open: true,
                    loading: false,
                    ..PlanDayState::default()
                };
            });
            rt.frame(0.0);
            check(&rt, "Overlay/PlanDay", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| s.open_triage());
            rt.frame(0.0);
            check(&rt, "Overlay/Triage", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| s.csv_import.open = true);
            rt.frame(0.0);
            check(&rt, "Overlay/CsvImport", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| {
                s.open_date_picker(DateTarget::DetailDue, Some(crate::logic::now_ms()))
            });
            rt.frame(0.0);
            check(&rt, "Overlay/DatePicker", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, tx| s.open_theme_editor(None, tx));
            rt.frame(0.0);
            check(&rt, "Overlay/ThemeEditor", &mut failures);
            reset_overlays(&mut rt.state);

            rt.update(|s, _| {
                s.simple_confirm = Some(SimpleConfirm {
                    kind: "batch-delete",
                    title: "删除任务",
                    message: "确定删除所选任务吗？删除后可在 5 秒内撤销，之后进入回收站。"
                        .to_string(),
                    confirm_label: "删除",
                    aux: false,
                    target: None,
                });
            });
            rt.frame(0.0);
            check(&rt, "Overlay/Confirm", &mut failures);
            reset_overlays(&mut rt.state);

            // 详情抽屉内展开编辑态与描述悬浮预览。
            for (label, mode) in [
                ("Detail/ProjectMenu", "project"),
                ("Detail/LabelsMenu", "labels"),
                ("Detail/RepeatEditor", "repeat"),
                ("Detail/DeleteConfirm", "delete"),
                ("Detail/DescPreview", "desc"),
            ] {
                rt.update(|s, _| match mode {
                    "project" => s.detail_project_open = true,
                    "labels" => s.detail_labels_open = true,
                    "repeat" => s.detail_repeat_open = true,
                    "delete" => s.detail_delete_open = true,
                    _ => s.desc_preview_open = true,
                });
                rt.frame(0.0);
                check(&rt, label, &mut failures);
                reset_overlays(&mut rt.state);
            }

            // 云端孤儿诊断清单（长文件名 + 勾选态）在设置诊断分区。
            rt.update(|s, _| {
                s.page = Page::Settings;
                s.settings_section = 11;
                s.cloud_orphans = Some(CloudUnusedScanResult {
                    items: vec![CloudUnusedAttachmentView {
                        hash: "0123456789abcdef0123456789abcdef".to_string(),
                        cipher_bytes: 2_097_152,
                        last_modified: 1_797_293_600,
                        kind: "both".to_string(),
                        original_name:
                            "一个非常非常长的云端孤儿附件文件名用于验证在高 DPI 与最大字号下不会横向逃逸.png"
                                .to_string(),
                        size_bytes: 4_194_304,
                        is_local_cached: 1,
                        is_uploaded: 1,
                    }],
                    epoch: 1,
                    min_age_secs: 30 * 86_400,
                });
                s.cloud_orphans_checked
                    .insert("0123456789abcdef0123456789abcdef".to_string());
            });
            rt.frame(0.0);
            check(&rt, "Settings/CloudOrphans", &mut failures);
        }
        tokio_rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
        // 还原全局字号缩放，避免影响同进程并行/后续测试。
        crate::theme::set_font_scale(1.0);
        assert!(
            failures.is_empty(),
            "高 DPI/主题预设/弹层横向逃逸（{} 处）：\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    fn snapshot_with_projects(count: i64) -> crate::service::Snapshot {
        let projects: Vec<_> = (1..=count)
            .map(|id| project(id, &format!("u{id}"), &format!("项目{id}"), None))
            .collect();
        let project_index = projects
            .iter()
            .enumerate()
            .map(|(index, item)| (item.id, index))
            .collect();
        let mut snapshot = crate::service::Snapshot {
            projects,
            project_index,
            tasks: vec![task_item(1, "候选任务", 0)],
            task_by_id: [(1, 0)].into_iter().collect(),
            all: 1,
            undone: 1,
            ..Default::default()
        };
        snapshot.recompute_counts();
        snapshot
    }

    #[test]
    fn project_candidates_are_not_truncated_in_create_and_task_menus() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot_with_projects(45));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));

        rt.update(|s, tx| {
            s.open_create(tx);
            s.open_create_project_menu(tx);
        });
        rt.frame(0.0);
        let menu = rt.popup_menu().expect("create 项目菜单");
        assert!(
            menu.entries().iter().any(|entry| matches!(
                entry,
                rune::PopupEntry::Item(item) if item.id() == "project:45"
            )),
            "新建抽屉应列出全部项目（含第 45 个）"
        );
        rt.update(|_, tx| tx.resolve_popup_menu(None));
        rt.frame(0.0);
        drop(rt);

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Todo;
        state.quick = crate::state::QuickView::All;
        state.view_mode = crate::state::ViewMode::List;
        state.snapshot = Some(snapshot_with_projects(45));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("task-1").expect("task row");
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        rt.frame(0.0);
        let menu = rt.popup_menu().expect("task 右键菜单");
        let projects = menu
            .entries()
            .iter()
            .find_map(|entry| match entry {
                rune::PopupEntry::Submenu { title, menu, .. } if title == "移动到项目" => {
                    Some(menu)
                }
                _ => None,
            })
            .expect("移动到项目子菜单");
        assert!(
            projects.entries().iter().any(|entry| matches!(
                entry,
                rune::PopupEntry::Item(item) if item.id() == "project:45"
            )),
            "任务右键应能移动到第 45 个项目"
        );
    }

    #[test]
    fn project_menu_delete_requires_confirm_and_child_uses_clicked_project() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot_with_projects(3));
        state.project_filter = Some(Some(2));
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));

        rt.update(|s, tx| s.project_menu_pick(3, Some("child"), tx));
        assert_eq!(
            rt.state.project_parent_uuid.as_deref(),
            Some("u3"),
            "新建子项目父级应取右键点中的项目"
        );
        assert!(rt.state.project_editor_open);

        rt.update(|s, _| s.close_project_editor());
        rt.update(|s, tx| s.project_menu_pick(1, Some("delete"), tx));
        assert!(rt.state.project_editor_open);
        assert!(rt.state.project_confirm_delete, "第一次删除只进入确认态");
        assert!(
            rt.state
                .snapshot
                .as_ref()
                .is_some_and(|snap| snap.projects.iter().any(|item| item.id == 1)),
            "单次点击不得直接删除项目"
        );
    }

    #[test]
    fn detail_project_picker_lists_all_projects() {
        use orbit_core::api::todo_api::TodoTaskDetail;
        use orbit_core::models::business::TodoTask;

        let task = TodoTask {
            id: 1,
            uuid: "t1".to_string(),
            title: "详情候选任务".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 0,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
            deleted_at: None,
            version: 1,
        };
        let data = crate::service::DetailData {
            task_id: 1,
            detail: Some(TodoTaskDetail {
                task,
                subtasks: Vec::new(),
                labels: Vec::new(),
                comments: Vec::new(),
                relations: Vec::new(),
                reminders: Vec::new(),
            }),
            ..Default::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot_with_projects(45));
        state.selected = Some(1);
        state.detail_open = true;
        state.detail_project_open = true;
        state.detail_data = Some(data);
        let mut rt = Runtime::new(state, app::view, (1280.0, 1600.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("detail-project-项目45").is_some());
        assert!(
            rt.find("detail-duplicate").is_some(),
            "详情头部应提供复制任务动作"
        );
    }

    #[test]
    fn dialogs_parse_hex_uses_srgb_and_falls_back_safely() {
        let fallback = crate::theme::rgb(0x112233);
        assert_eq!(
            crate::views::dialogs::parse_hex("#3B82F6", fallback),
            crate::theme::rgb(0x3B82F6)
        );
        assert_eq!(
            crate::views::dialogs::parse_hex("3b82f6", fallback),
            crate::theme::rgb(0x3B82F6)
        );
        assert_eq!(
            crate::views::dialogs::parse_hex("这是一个非法颜色", fallback),
            fallback
        );
        assert_eq!(
            crate::views::dialogs::parse_hex("#12345", fallback),
            fallback
        );
    }

    #[test]
    fn shortcut_groups_drive_settings_card_and_help_modal() {
        let groups = crate::state::SHORTCUT_GROUPS;
        assert_eq!(groups.len(), 3, "全局 / 任务列表 / 任务详情三组");
        let keys: Vec<&str> = groups
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|(keys, _)| *keys))
            .collect();
        for required in [
            "?",
            "Ctrl+Enter",
            "Shift+点击勾选框",
            "Ctrl+Shift+M",
            "x",
            "Ctrl+P",
        ] {
            assert!(keys.contains(&required), "快捷键手册缺少 {required}");
        }

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Settings;
        state.settings_section = 7;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.snapshot = Some(crate::service::Snapshot::default());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "shortcut-group-0",
            "shortcut-group-1",
            "shortcut-group-2",
            "setting-打开本帮助面板",
            "setting-评论输入框内直接提交",
        ] {
            assert!(rt.find(key).is_some(), "设置快捷键分区缺少 {key}");
        }

        rt.update(|s, _| s.shortcut_help_open = true);
        rt.frame(0.0);
        assert!(rt.find("shortcut-help-group-0").is_some());
        assert!(rt.find("shortcut-help-group-1").is_some());
        assert!(rt.find("shortcut-help-group-2").is_some());
    }

    #[test]
    fn calendar_date_field_toggle_available_in_year_and_agenda() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Todo;
        state.view_mode = crate::state::ViewMode::Calendar;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        for mode in [
            crate::state::CalendarMode::Year,
            crate::state::CalendarMode::Agenda,
            crate::state::CalendarMode::Month,
            crate::state::CalendarMode::Week,
        ] {
            rt.update(|s, _| s.calendar_mode = mode);
            rt.frame(0.0);
            assert!(
                rt.find("cal-date-field").is_some(),
                "{} 应提供日期口径切换",
                mode.label()
            );
        }
        rt.update(|s, _| s.calendar_mode = crate::state::CalendarMode::Timeline);
        rt.frame(0.0);
        assert!(
            rt.find("cal-date-field").is_none(),
            "时间轴按块起点语义不提供日期口径切换"
        );
    }

    #[test]
    fn stats_priority_distribution_includes_zero_and_done_counts() {
        let mut snapshot = crate::service::Snapshot::default();
        let mut none = task_item(1, "无优先级待办", 0);
        none.priority = 0;
        let mut high_done = task_item(2, "高优先级已完成", 1);
        high_done.priority = 3;
        high_done.done_at = Some(crate::logic::now_ms());
        let mut urgent = task_item(3, "紧急待办", 0);
        urgent.priority = 4;
        snapshot.tasks = vec![none, high_done, urgent];
        snapshot.task_by_id.insert(1, 0);
        snapshot.task_by_id.insert(2, 1);
        snapshot.task_by_id.insert(3, 2);
        snapshot.all = 3;
        snapshot.undone = 2;
        snapshot.done = 1;

        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.page = crate::state::Page::Stats;
        state.snapshot = Some(snapshot);
        state.rebuild_rows();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let counts = rt.state.stats_priority_cache.borrow().1;
        assert_eq!(counts[0], [0, 1], "无优先级 0 档必须纳入分布");
        assert_eq!(counts[3], [1, 0], "优先级 3 档应计入已完成数");
        assert_eq!(counts[4], [0, 1]);
        assert!(rt.find("stats-priority-0").is_some());
        assert!(rt.find("stats-priority-3").is_some());
    }

    #[test]
    fn global_search_error_state_is_distinct_from_empty_results() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.search = rune::TextEdit::new("周报");
        state.search_forced = true;
        state.search_open = true;
        state.search_error = Some("database locked".to_string());
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("search-error").is_some(), "错误态应独立展示");
        assert!(rt.state.search_results.is_none());
        rt.update(|s, _| s.update_search());
        assert!(rt.state.search_error.is_none(), "重新输入应清除旧错误");
        rt.update(|s, _| s.close_search());
        assert!(rt.state.search_error.is_none());
    }

    #[test]
    fn command_palette_can_switch_back_to_list_and_cycle_views() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.view_mode = crate::state::ViewMode::Board;
        state.page = crate::state::Page::Settings;
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        let list_idx = crate::state::COMMANDS
            .iter()
            .position(|spec| spec.label == "切换到列表")
            .expect("切换到列表命令");
        let next_idx = crate::state::COMMANDS
            .iter()
            .position(|spec| spec.label == "切换视图（下一档）")
            .expect("切换视图命令");
        rt.update(|s, tx| s.run_command(list_idx, tx));
        assert_eq!(rt.state.page, crate::state::Page::Todo);
        assert_eq!(rt.state.view_mode, crate::state::ViewMode::List);
        rt.update(|s, tx| s.run_command(next_idx, tx));
        assert_eq!(rt.state.view_mode, crate::state::ViewMode::Board);
        rt.update(|s, tx| s.run_command(next_idx, tx));
        assert_eq!(rt.state.view_mode, crate::state::ViewMode::Calendar);
    }

    #[test]
    fn invalid_manual_reminder_time_is_rejected_without_fallback() {
        let mut state = State::default();
        state.reminder_input = rune::TextEdit::new("明天下午");
        state.add_reminder();
        assert_eq!(state.reminder_input.text, "明天下午", "非法输入应保留草稿");
        assert!(
            state
                .toasts
                .iter()
                .any(|toast| toast.message.contains("提醒时间格式不正确")),
            "应给出格式错误提示"
        );
    }

    #[test]
    fn csv_import_confirm_requires_positive_preview_and_shows_result_notes() {
        use orbit_core::api::csv_import_api::{CsvImportPreview, CsvImportStats};

        let base_state = || {
            let mut state = State::default();
            state.boot = crate::state::Boot::Ready;
            state.snapshot = Some(crate::service::Snapshot::default());
            state.page = crate::state::Page::Settings;
            state.settings_section = 1;
            state.csv_import = crate::state::CsvImportState {
                open: true,
                file_name: "demo.csv".to_string(),
                content: "title\n".to_string(),
                preset: "orbit".to_string(),
                preview: Some(CsvImportPreview {
                    preset: "orbit".to_string(),
                    rows: Vec::new(),
                    stats: CsvImportStats {
                        success: 0,
                        skipped: 2,
                        failed: 1,
                        notes: vec!["第 2 行：标题为空".to_string()],
                    },
                }),
                result: None,
                busy: false,
                error: None,
                job_id: None,
                processed: 0,
                total: None,
                cancelling: false,
            };
            state
        };
        let state = base_state();
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("csv-confirm").is_none(),
            "无可导入行时不得提供确认入口"
        );
        rt.update(|s, _| s.execute_csv_import());
        assert!(rt.state.csv_import.job_id.is_none());

        let mut state = base_state();
        state.csv_import.preview = None;
        state.csv_import.result = Some(CsvImportStats {
            success: 2,
            skipped: 1,
            failed: 3,
            notes: vec!["第 4 行：写入失败".to_string()],
        });
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("csv-import-result").is_some());
        assert!(rt.find("csv-result-notes").is_some());
        assert!(rt.find("csv-confirm").is_none(), "完成后只保留关闭入口");
        assert!(rt.find("csv-cancel").is_some());
    }

    #[test]
    fn restore_confirming_clears_on_operation_completion() {
        let mut state = State::default();
        state.restore_confirming = true;
        state.apply(crate::service::Msg::Operation {
            ok: false,
            message: "恢复失败".to_string(),
        });
        assert!(!state.restore_confirming, "恢复完成/失败后应结束恢复中态");
        assert!(!state.busy);
    }

    #[test]
    fn date_picker_large_font_keeps_controls_inside_card() {
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(crate::service::Snapshot::default());
        state.open_date_picker(crate::state::DateTarget::DetailDue, None);
        let mut rt = Runtime::new(state, app::view, (900.0, 600.0), Env::new(false, 1.0));
        rt.update(|s, _| {
            s.viewport_w = 900.0;
            s.viewport_h = 600.0;
            s.set_font_scale_level(4);
        });
        rt.frame(0.0);
        for key in [
            "date-picker-card",
            "picker-hour-input",
            "picker-minute-input",
            "picker-today",
            "picker-cancel",
            "picker-confirm",
        ] {
            assert!(rt.find(key).is_some(), "{key}");
        }
        let escapes: Vec<_> = rt
            .overflow_warnings()
            .into_iter()
            .filter(|warning| matches!(warning.kind, rune::OverflowKind::Escape))
            .collect();
        assert!(escapes.is_empty(), "日期选择器大字号横向逃逸：{escapes:?}");
    }

    #[test]
    fn leaving_settings_clears_fold_animation_and_reduced_motion_stops_highlights() {
        let mut state = State::default();
        state.page = crate::state::Page::Settings;
        state.anim_t = 1.0;
        state.fold_animations.borrow_mut().insert(
            "card".to_string(),
            crate::ui::fold::FoldEntry {
                open: false,
                from: 1.0,
                since: 1.0,
                delay_s: 0.0,
                measured: 80.0,
                rendered: true,
            },
        );
        assert!(state.tick_folds(), "设置页内折叠过渡应续帧");
        state.page = crate::state::Page::Todo;
        state.anim_t = 1.5;
        assert!(!state.tick_folds(), "离开设置页后不得永久续帧");
        assert!(state.fold_animations.borrow().is_empty());

        state.reduced_motion.set(true);
        state.settings_located = Some(("主题".to_string(), 0.0));
        assert_eq!(state.settings_located_tint("主题"), 0.0);
        assert!(!state.tick_settings_located());
        assert!(state.settings_located.is_none());
        state.reduced_motion.set(false);
    }

    #[test]
    fn group_collapse_fast_path_keeps_keyboard_rows_in_sync() {
        let past = crate::logic::now_ms() - 60_000;
        let mut a = task_item(1, "逾期甲", 0);
        a.due_date = Some(past);
        let mut b = task_item(2, "逾期乙", 0);
        b.due_date = Some(past);
        let snapshot = crate::service::Snapshot {
            tasks: vec![a, b],
            task_by_id: [(1, 0), (2, 1)].into_iter().collect(),
            all: 2,
            undone: 2,
            ..Default::default()
        };

        let dir =
            std::env::temp_dir().join(format!("orbit-rune-collapse-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut state = State::default();
        state.data_dir = dir.clone();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.hide_completed = false;
        state.rebuild_rows();
        assert_eq!(state.flat_rows.len(), 3, "逾期头 + 2 任务");
        assert_eq!(state.row_ids, vec![1, 2]);
        assert_eq!(state.visible_task_count(), 2);
        state.cursor = Some(1);

        state.toggle_group("overdue");
        assert_eq!(state.rows.len(), 1, "折叠后只剩分组头");
        assert!(state.row_ids.is_empty(), "键盘行索引不得包含隐藏任务");
        assert_eq!(state.visible_task_count(), 0);
        assert!(state.cursor.is_none(), "光标落在隐藏行时应清空");
        assert_eq!(state.flat_rows.len(), 3, "基线行缓存不变");

        state.toggle_group("overdue");
        assert_eq!(state.row_ids, vec![1, 2], "展开后键盘行索引恢复");
        assert_eq!(state.visible_task_count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timeline_cache_buckets_blocks_by_local_day() {
        let day = crate::logic::local_today_zero();
        let start_ms = day + 10 * 3_600_000;
        let mut task = task_item(1, "时间轴任务", 0);
        task.start_date = Some(start_ms);
        task.duration_minutes = Some(45);
        let snapshot = crate::service::Snapshot {
            tasks: vec![task],
            task_by_id: [(1, 0)].into_iter().collect(),
            all: 1,
            undone: 1,
            ..Default::default()
        };
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.snapshot = Some(snapshot);
        state.quick = crate::state::QuickView::All;
        state.rebuild_rows();
        let range_end = day + 2 * 86_400_000;
        let today = state.timeline_day_blocks(day, range_end, day);
        assert_eq!(today.len(), 1);
        assert_eq!(today[0].0, start_ms);
        assert_eq!(today[0].1, 45);
        assert!(
            state
                .timeline_day_blocks(day, range_end, day + 86_400_000)
                .is_empty(),
            "另一天桶不应包含今天任务"
        );
    }

    #[test]
    fn sync_crypto_render_uses_cached_status_not_live_disk_reads() {
        let dir = std::env::temp_dir().join(format!(
            "orbit-rune-sync-cache-missing-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut state = State::default();
        state.boot = crate::state::Boot::Ready;
        state.data_dir = dir;
        state.page = crate::state::Page::Settings;
        state.settings_section = 5;
        state.settings_data = Some(crate::service::SettingsData::default());
        state.snapshot = Some(crate::service::Snapshot::default());
        state.refresh_sync_crypto_cache();
        assert!(state.sync_crypto_cached.get().is_some());
        state.sync_crypto_cached.set(Some((true, false, 2)));
        let mut rt = Runtime::new(state, app::view, (1280.0, 832.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("setting-同步密钥").is_some());
        assert_eq!(
            rt.state.sync_crypto_cached.get(),
            Some((true, false, 2)),
            "渲染周期不得重读/覆盖同步加密缓存"
        );
    }
}
