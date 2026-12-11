//! orbit 的 Rune 桌面壳入口。
//!
//! 窗口与 Tauri/GPUI 同尺寸（1280×832 / min 900×600）；标题栏 48 自绘，
//! Windows 叠 Mica（`ORBIT_OPAQUE_WINDOW=1` 强制不透明，便于截图/自动化）。
//! 业务数据直连 `orbit-core`（见 `service`），本壳只做 UI。

#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

use orbit_rune::{desktop_spec, state::State};
use rune::{App, ColorScheme, Titlebar, WindowBackdrop, WindowOptions};

static WINDOW: std::sync::OnceLock<rune::WindowHandle> = std::sync::OnceLock::new();

fn main() {
    let _ = env_logger::try_init();
    rune::set_app_id("cn.wait.orbit");
    // 单实例：后启动的进程把链接/激活转交给已运行实例后退出。
    if !rune::single_instance("cn.wait.orbit") {
        return;
    }

    let opaque = std::env::var_os("ORBIT_OPAQUE_WINDOW").is_some();
    let mut app = App::new(desktop_spec())
        .titlebar(Titlebar::new(48.0))
        .color_scheme(ColorScheme::System)
        // 全局热键：Alt+Shift+O 唤起主窗并聚焦快速添加（与 Tauri/GPUI 同档）。
        .global_shortcut("Alt+Shift+O", focus_quick_add)
        .on_ready(|handle| {
            let _ = WINDOW.set(handle.clone());
        })
        // 无头截图/脚本：等数据库 boot 出结果（Ready/Unlock/Failed）再落帧。
        .settle_ready(std::time::Duration::from_secs(20), |s: &State| {
            !matches!(s.boot, orbit_rune::state::Boot::Checking)
        });
    if !opaque {
        app = app
            .window_options(WindowOptions::default().transparent(true))
            .window_backdrop(WindowBackdrop::Mica);
    }

    // 托盘：显示主窗 / 退出；图标为品牌强调色圆形（与壳内品牌标记同色）。
    let _tray = rune::Tray::new(
        rune::TraySpec::new(
            "cn.wait.orbit",
            "循迹",
            rune::TrayIcon::rgba(32, 32, tray_icon_rgba()),
        )
        .tooltip("循迹 Orbit")
        .menu(vec![
            rune::TrayItem::action("show", "显示循迹"),
            rune::TrayItem::Separator,
            rune::TrayItem::action("quit", "退出"),
        ]),
        |event| match event {
            rune::TrayEvent::Activate { .. } => {
                if let Some(window) = WINDOW.get() {
                    window.show();
                    window.focus();
                }
            }
            rune::TrayEvent::Menu(ref id) if id == "show" => {
                if let Some(window) = WINDOW.get() {
                    window.show();
                    window.focus();
                }
            }
            rune::TrayEvent::Menu(ref id) if id == "quit" => {
                if let Some(window) = WINDOW.get() {
                    window.close();
                }
            }
            _ => {}
        },
    )
    .ok();

    app.run();
}

/// 全局热键处理：唤起主窗并聚焦快速添加输入框。
fn focus_quick_add(_s: &mut State, tx: &mut rune::Tx) {
    if let Some(window) = WINDOW.get() {
        window.show();
        window.focus();
    }
    tx.focus("quick-add-input", false);
    tx.request_poll();
}

/// 32×32 品牌色圆点（RGBA，透明底）。
fn tray_icon_rgba() -> Vec<u8> {
    let mut out = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let inside = dx * dx + dy * dy <= 13.5 * 13.5;
            if inside {
                out.extend_from_slice(&[78, 140, 255, 255]);
            } else {
                out.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    out
}

// 让 `State` 的默认构造在 bin 侧也有引用，避免仅 lib 使用时的 dead_code 噪声。
#[allow(dead_code)]
fn _state_is_used(_: State) {}
