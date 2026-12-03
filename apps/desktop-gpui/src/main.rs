//! orbit 的 GPUI 桌面壳入口。
//!
//! 视觉基线：Argus（48 标题栏 + 32 页签 + 侧导航 184 + 24 状态栏）。
//! 窗口与 Tauri 版同尺寸（1280×832 / min 900×600）的自绘标题栏窗口；
//! 标题栏的拖动/双击最大化/三键由 Windows 的 `WindowControlArea` 命中
//! 测试交给系统，GPUI 只负责 hover 观感。

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
// gpui-kit 的 test-support 宏会展开出较深的派生链；默认 128 层在
// `#[test]` 模块里会撞到 recursion limit（实测 0.11 + Rust 1.96）。
#![recursion_limit = "2048"]

mod app;
mod assets;
mod date_utils;
mod i18n;
mod logic;
mod project_tree;
mod quick_add;
mod service;
mod settings;
mod single_instance;
mod state;
mod stats_data;
mod theme;
mod tray;
mod ui;
mod views;
mod window_state;

use gpui_kit::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};

fn main() {
    let _ = env_logger::try_init();

    // 单实例：第二个实例把已有窗口提到前台后直接退出（与 Tauri 壳 single_instance 插件同口径）。
    let Some(_single_instance) = single_instance::acquire() else {
        log::info!("orbit-gpui: another instance is running, activating it and exiting");
        return;
    };

    gpui_kit::application()
        .with_assets(assets::OrbitAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);

            // 恢复上次窗口位置/尺寸；没有存档或存档损坏时居中打开。
            let restored =
                window_state::load().and_then(window_state::WindowState::to_window_bounds);
            let fallback = WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(theme::WINDOW_WIDTH), px(theme::WINDOW_HEIGHT)),
                cx,
            ));
            log::info!("window bounds: restored={restored:?} fallback={fallback:?}");
            let options = WindowOptions {
                window_bounds: Some(restored.unwrap_or(fallback)),
                window_min_size: Some(size(
                    px(theme::WINDOW_MIN_WIDTH),
                    px(theme::WINDOW_MIN_HEIGHT),
                )),
                titlebar: Some(TitlebarOptions {
                    title: None,
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_id: Some("cn.wait.orbit".into()),
                show: true,
                focus: true,
                // Mica 走 DirectComposition；验收截图/Automation 需要不透明窗口时
                // 用 `ORBIT_OPAQUE_WINDOW=1` 强制 Opaque（与 omnipass 同口径）。
                window_background: if std::env::var_os("ORBIT_OPAQUE_WINDOW").is_some() {
                    WindowBackgroundAppearance::Opaque
                } else {
                    WindowBackgroundAppearance::MicaBackdrop
                },
                ..Default::default()
            };

            cx.open_window(options, |window, cx| {
                window.set_window_title(i18n::window_title());
                // 关闭按钮默认收进托盘（最小化）；托盘「退出」才会真正退出。
                window.on_window_should_close(cx, |window, _cx| {
                    log::warn!(
                        "on_window_should_close: allow={}",
                        tray::ALLOW_CLOSE.load(std::sync::atomic::Ordering::SeqCst)
                    );
                    if tray::ALLOW_CLOSE.load(std::sync::atomic::Ordering::SeqCst) {
                        true
                    } else {
                        window.minimize_window();
                        false
                    }
                });
                let view = cx.new(|cx| app::OrbitApp::new(window, cx));
                // 窗口建好后再启动门控：解锁页需要已挂载的输入框实体。
                view.update(cx, |this, cx| this.start_boot(cx));
                cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
            })
            .expect("create orbit window");

            if let Some(handle) = cx.windows().first().copied() {
                tray::install(cx, handle);
            }

            // 每 3 秒把窗口位置/尺寸落盘（关闭前最后一次也可能丢，属可接受近似；
            // 崩溃时也能保留最近一次）。Tauri 壳的 window-state 文件不共用。
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(3))
                        .await;
                    cx.update(|app| {
                        for handle in app.windows() {
                            let _ = handle.update(app, |_view, window, _app| {
                                // 最小化时 bounds 是 -32000 哨兵，落盘会污染下次启动。
                                let state = window_state::WindowState::capture(window);
                                if state.is_plausible() {
                                    window_state::save(state);
                                }
                            });
                        }
                    });
                }
            })
            .detach();
        });
}
