//! orbit 的 Rune 桌面壳入口。
//!
//! 窗口与 Tauri/GPUI 同尺寸（1280×832 / min 900×600）；标题栏 48 自绘，
//! Windows 叠 Mica（`ORBIT_OPAQUE_WINDOW=1` 强制不透明，便于截图/自动化）。
//! 业务数据直连 `orbit-core`（见 `service`），本壳只做 UI。

#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

use orbit_rune::{desktop_spec, state::State};
use rune::{App, ColorScheme, Titlebar, WindowBackdrop, WindowOptions};

fn main() {
    let _ = env_logger::try_init();
    rune::set_app_id("cn.wait.orbit");

    let opaque = std::env::var_os("ORBIT_OPAQUE_WINDOW").is_some();
    let mut app = App::new(desktop_spec())
        .titlebar(Titlebar::new(48.0))
        .color_scheme(ColorScheme::System)
        // 无头截图/脚本：等数据库 boot 出结果（Ready/Unlock/Failed）再落帧。
        .settle_ready(std::time::Duration::from_secs(20), |s: &State| {
            !matches!(s.boot, orbit_rune::state::Boot::Checking)
        });
    if !opaque {
        app = app
            .window_options(WindowOptions::default().transparent(true))
            .window_backdrop(WindowBackdrop::Mica);
    }
    app.run();
}

// 让 `State` 的默认构造在 bin 侧也有引用，避免仅 lib 使用时的 dead_code 噪声。
#[allow(dead_code)]
fn _state_is_used(_: State) {}
