//! orbit 的 GPUI 桌面壳入口。
//!
//! 视觉基线：Argus（48 标题栏 + 32 页签 + 侧导航 184 + 24 状态栏）。
//! 窗口与 Tauri 版同尺寸（1280×832 / min 900×600）的自绘标题栏窗口；
//! 标题栏的拖动/双击最大化/三键由 Windows 的 `WindowControlArea` 命中
//! 测试交给系统，GPUI 只负责 hover 观感。

// 测试构建保留控制台子系统：`windows_subsystem = "windows"` 会让 `cargo test`
// 的 libtest 输出（stdout）无处可去，测试结果完全不可见（实测只看到空输出）。
#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]
// gpui-kit 的 test-support 宏会展开出较深的派生链；`#[test]` 的属性宏展开
// 在 2048 层仍会撞限（实测 0.11 + Rust 1.96，位置随测试数量增长前移），
// 提到 4096 留出余量。
#![recursion_limit = "8192"]
use orbit_gpui::{
    app, assets, aumid, autostart, hotkey, i18n, mica, reminder, settings, single_instance, theme,
    tray, window_state,
};

use gpui_kit::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};

fn main() {
    orbit_gpui::PROCESS_START
        .set(std::time::Instant::now())
        .ok();
    orbit_gpui::startup_trace("main_enter");
    // 文件日志 + 崩溃留痕：{data}/logs/app_log.log（4MB×5）与 crash.log（1MB×2）。
    // 与 Tauri 壳的 tauri-plugin-log/panic hook 同口径；目录不可写时静默退化 stderr。
    orbit_gpui::logging::init(&orbit_gpui::service::resolve_data_dir());
    orbit_gpui::startup_trace("logging_done");

    // 单实例：第二个实例把已有窗口提到前台后直接退出（与 Tauri 壳 single_instance 插件同口径）。
    let Some(_single_instance) = single_instance::acquire() else {
        log::info!("orbit-gpui: another instance is running, activating it and exiting");
        return;
    };
    orbit_gpui::startup_trace("singleton_done");
    // 先写一次心跳，主循环随后每 2s 刷新（UI 卡死时心跳停走，供第二实例判活）。
    single_instance::heartbeat();

    gpui_kit::application()
        .with_assets(assets::OrbitAssets)
        .run(move |cx: &mut App| {
            orbit_gpui::startup_trace("app_run_enter");
            gpui_kit::init(cx);
            orbit_gpui::startup_trace("gpui_init_done");

            // 高对比度：调色板切最大对比档，窗口退 Mica（透壁纸会破坏对比度）。
            let high_contrast = theme::system_high_contrast();
            theme::set_high_contrast(high_contrast);
            if high_contrast {
                log::info!("orbit-gpui: high contrast mode on");
            }
            // 遮罩合成层与窗口背景同一判据（见下方 WindowOptions）。
            let opaque = high_contrast || std::env::var_os("ORBIT_OPAQUE_WINDOW").is_some();
            theme::set_backdrop(!opaque && mica::supported_on_this_machine());
            orbit_gpui::startup_trace("theme_env_done");

            // 恢复上次窗口位置/尺寸；没有存档或存档损坏时居中打开。
            // 存档可能来自更高分辨率的屏幕（或本机 175% DPI 下按物理像素存下的
            // 过高高度），必须先按当前主显示器的可见区钳一遍，否则窗口会顶到屏外。
            let restored = window_state::load()
                .map(|state| clamp_to_visible_display(state, cx))
                .and_then(window_state::WindowState::to_window_bounds);
            let fallback = WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(theme::WINDOW_WIDTH), px(theme::WINDOW_HEIGHT)),
                cx,
            ));
            log::info!("window bounds: restored={restored:?} fallback={fallback:?}");
            // 自启注册项注入 `--hidden`：静默驻留，不显示主窗（托盘/热键唤起）。
            let args: Vec<String> = std::env::args().collect();
            let launched_hidden = autostart::launched_hidden(&args);
            if launched_hidden {
                log::info!("orbit-gpui: launched hidden (autostart)");
            }
            // 截图/验收辅助：`ORBIT_START_WINDOW=900x600` 强制初始逻辑尺寸（高 DPI 矩阵用）。
            let forced_bounds = std::env::var("ORBIT_START_WINDOW").ok().and_then(|value| {
                let (width, height) = value.split_once('x')?;
                let width: f32 = width.trim().parse().ok()?;
                let height: f32 = height.trim().parse().ok()?;
                (width.is_finite() && height.is_finite() && width > 0. && height > 0.).then(|| {
                    WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))
                })
            });
            let options = WindowOptions {
                window_bounds: Some(forced_bounds.or(restored).unwrap_or(fallback)),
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
                show: !launched_hidden,
                focus: !launched_hidden,
                // Mica 走 DirectComposition；验收截图/Automation 需要不透明窗口时
                // 用 `ORBIT_OPAQUE_WINDOW=1` 强制 Opaque（与 omnipass 同口径）。
                window_background: if opaque {
                    WindowBackgroundAppearance::Opaque
                } else {
                    WindowBackgroundAppearance::MicaBackdrop
                },
                ..Default::default()
            };

            orbit_gpui::startup_trace("pre_open_window");
            // gpui 0.3 起 `open_window` 异步返回 Task；短命 Task 会被取消，
            // 必须持有并等待完成后再装托盘/热键（窗口句柄这时才存在）。
            let open = cx.open_window(options, |window, cx| {
                orbit_gpui::startup_trace("window_closure_enter");
                // 验收辅助：`ORBIT_FORCE_SCALE_FACTOR=1.75` 强制逻辑 DPI 倍率，
                // 在无硬件缩放切换的 CI/本机也能覆盖分数 DPI 的像素对齐路径。
                if let Ok(value) = std::env::var("ORBIT_FORCE_SCALE_FACTOR")
                    && let Ok(scale) = value.trim().parse::<f32>()
                    && scale.is_finite()
                    && scale > 0.
                {
                    window.set_scale_factor(scale);
                }
                window.set_window_title(i18n::window_title());
                // 关闭按钮默认收进托盘（最小化）；托盘「退出」才会真正退出。
                // 退出前同步（R10）：X / 托盘退出都只置请求，由 OrbitApp 决定
                // 「先同步再退出」；ALLOW_CLOSE 仅在真正退出前置 true。
                window.on_window_should_close(cx, |window, _cx| {
                    if tray::ALLOW_CLOSE.load(std::sync::atomic::Ordering::SeqCst) {
                        return true;
                    }
                    if tray::no_tray() {
                        // 没有托盘入口时，X 的语义就是退出应用。
                        tray::request_quit();
                        return false;
                    }
                    // 首次关闭到托盘：系统通知告知应用仍在后台（只提示一次）。
                    let mut hint = settings::load();
                    if !hint.tray_hint_shown {
                        hint.tray_hint_shown = true;
                        let _ = settings::save(&hint);
                        reminder::notify_tray_hint();
                    }
                    tray::set_window_visible(window, false);
                    false
                });
                orbit_gpui::startup_trace("before_app_new");
                let view = cx.new(|cx| app::OrbitApp::new(window, cx));
                orbit_gpui::startup_trace("after_app_new");
                // 窗口建好后再启动门控：解锁页需要已挂载的输入框实体。
                view.update(cx, |this, cx| this.start_boot(cx));
                cx.new(|cx| gpui_kit::component::Root::new(view, window, cx))
            });
            orbit_gpui::startup_trace("open_window_called");

            cx.spawn(async move |cx| {
                if let Err(err) = open.await {
                    log::error!("create orbit window failed: {err:#}");
                    return;
                }
                let tray_ok = cx.update(|cx| {
                    cx.windows()
                        .first()
                        .copied()
                        .is_some_and(|handle| tray::install(cx, handle))
                });
                if !tray_ok {
                    // 托盘装不上（权限受限会话实测 os error 5）时，X 语义改为退出：
                    // 走 OrbitApp 的「退出前同步」，而不是永远收不进托盘。
                    log::warn!("tray unavailable; close button will quit the app");
                    tray::mark_no_tray();
                }

                // 全局热键 Alt+Shift+O：唤起主窗并聚焦快速添加（07 #16 快速捕捉）。
                if !hotkey::register() {
                    log::warn!("global hotkey Alt+Shift+O unavailable (conflict or unsupported)");
                }

                // 隐藏启动 + 托盘不可用 = 没有任何唤起入口（幽灵进程）：
                // 直接显示主窗，宁可破坏一次静默驻留也不要用户找不到应用。
                if launched_hidden && !tray_ok {
                    log::warn!("hidden start without tray; showing main window");
                    cx.update(|cx| {
                        if let Some(handle) = cx.windows().first().copied() {
                            let _ =
                                handle.update(cx, |_view, window, _app| window.activate_window());
                        }
                    });
                }

                // 通知身份（AUMID 显示名/图标）：失败只影响横幅身份，不阻断启动。
                aumid::register_identity();
            })
            .detach();

            // 每 3 秒把窗口位置/尺寸落盘（关闭前最后一次也可能丢，属可接受近似；
            // 崩溃时也能保留最近一次）。Tauri 壳的 window-state 文件不共用。
            // M2：只在状态真的变化时写盘——空闲时不再每 3 秒一次原子写+rename。
            let mut last_saved = window_state::load();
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
                                if state.is_plausible() && last_saved != Some(state) {
                                    window_state::save(state);
                                    last_saved = Some(state);
                                }
                            });
                        }
                    });
                }
            })
            .detach();
        });
}

/// 把存档的窗口尺寸钳进主显示器的可见区（逻辑像素）。
///
/// 只影响恢复：主显示器缺失（无头/异常环境）时原样返回，交给
/// `to_window_bounds` 的既有下限校验兜底。
fn clamp_to_visible_display(
    state: window_state::WindowState,
    cx: &mut App,
) -> window_state::WindowState {
    let Some(display) = cx.primary_display() else {
        return state;
    };
    let bounds = display.visible_bounds();
    state.clamp_to((
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    ))
}
