//! orbit GPUI 桌面壳的库入口：承载全部模块与单测。
//!
//! 为什么要拆 lib：只保留 bin target 时，`cargo test` 必须为整份 UI 代码
//! （`app.rs` 5700 行 + 全部视图）重新做一次代码生成与链接，在本机实测
//! 会稳定卡住（rustc 长时间占满 CPU 却不产出产物）；拆出 lib 后，测试
//! 与可执行文件各自编译，UI 代码只编一遍。
//!
//! `main.rs` 只保留 `fn main()` 与窗口装配，其余模块全部从这里导出。

// `#[test]` 的属性宏展开在 gpui-kit 0.11 + Rust 1.96 下会撞到默认 128 层
// recursion limit；bin 里也有同名设置，但 lib 是独立的编译单元，必须各配一份。
#![recursion_limit = "8192"]

/// 进程启动时刻（`main` 第一行写入）。仅用于 `ORBIT_GEOMETRY_PROBE` 的
/// 「进程创建 → 首帧」耗时口径；生产环境不读它。
pub static PROCESS_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// 启动阶段留痕（`ORBIT_STARTUP_TRACE=1` 时写 `orbit::startup` 日志）。
///
/// 生产默认关闭；探针据此拆解 first_frame_ms 的构成（日志初始化、单实例、
/// GPU 初始化、窗口装配、首帧渲染），避免优化靠猜。
pub fn startup_trace(stage: &str) {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var_os("ORBIT_STARTUP_TRACE").is_some()) {
        return;
    }
    let ms = PROCESS_START
        .get()
        .map(|start| start.elapsed().as_millis())
        .unwrap_or(0);
    log::info!(target: "orbit::startup", "startup_ms={ms} stage={stage}");
}

/// 仅记录一次的启动阶段（首帧渲染等逐帧热路径用）。
pub fn startup_trace_once(stage: &'static str) {
    // 生产环境默认关闭：先查一次开关，避免每帧无谓地抢全局 Mutex。
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var_os("ORBIT_STARTUP_TRACE").is_some()) {
        return;
    }
    static SEEN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<&'static str>>> =
        std::sync::OnceLock::new();
    let seen = SEEN.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    let Ok(mut guard) = seen.lock() else {
        return;
    };
    if guard.insert(stage) {
        drop(guard);
        startup_trace(stage);
    }
}

pub mod about_data;
pub mod app;
pub mod assets;
pub mod aumid;
pub mod autostart;
pub mod date_utils;
pub mod hotkey;
pub mod i18n;
pub mod kanban_group;
pub mod keystore;
pub mod logging;
pub mod logic;
pub mod lunar;
pub mod mica;
pub mod project_tree;
pub mod quick_add;
pub mod reminder;
pub mod scheduled_toast;
pub mod scheduler;
pub mod search_index;
pub mod service;
pub mod settings;
pub mod single_instance;
pub mod skin;
pub mod state;
pub mod stats_data;
pub mod theme;
pub mod tray;
pub mod ui;
pub mod updater;
pub mod views;
pub mod window_pin;
pub mod window_state;
