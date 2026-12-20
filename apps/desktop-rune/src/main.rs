//! orbit 的 Rune 桌面壳入口。
//!
//! 窗口与 Tauri/GPUI 同尺寸（1280×832 / min 900×600）；标题栏 48 自绘，
//! Windows 叠 Mica（`ORBIT_OPAQUE_WINDOW=1` 强制不透明，便于截图/自动化）。
//! 业务数据直连 `orbit-core`（见 `service`），本壳只做 UI。

#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

use orbit_rune::{desktop_spec, state::State};
use rune::{App, ColorScheme, Titlebar, WindowBackdrop, WindowOptions};

fn main() {
    // Rune b8a1011e57 起 `RUNE_SPATIAL_NODES` 默认开启（GPU 路径的 48B 空间偏移/纯滚动快路径）；
    // 但 Rune 的 CpuPainter 在 spatial 激活时会跳过 localized_patch 与 tile scroll::plan 快路径
    // （c5cfdca44d 复核仍适用）。
    // Windows 默认真窗走 CpuFirst::Only：在 Rune 首次读取该 OnceLock 前显式关闭以保住 CPU 局部更新
    // 与滚动优化；GPU/离屏（含无头工具与 ORBIT_RUNE_GPU=1）保持新默认。
    // SAFETY: 启动最早阶段、尚未创建任何 Rune runtime/线程，且只写一次进程环境变量。
    #[cfg(target_os = "windows")]
    if !is_headless_tool()
        && std::env::var_os("ORBIT_RUNE_GPU").is_none()
        && std::env::var_os("RUNE_SPATIAL_NODES").is_none()
    {
        unsafe { std::env::set_var("RUNE_SPATIAL_NODES", "0") };
    }
    init_logging();
    rune::set_app_id("cn.wait.orbit");
    // 通知身份（AUMID + 图标）：通知横幅/任务栏归组用。
    orbit_rune::aumid::register_identity();
    // 单实例：后启动的进程把链接/激活转交给已运行实例后退出。
    if !rune::single_instance("cn.wait.orbit") {
        return;
    }

    // Windows 默认不透明 + CPU-first：最新 Rune 的 DX12 sRGB/透明合成管线在当前 AMD 驱动上
    // 会让 amdxc64 着色器编译线程常驻 100% CPU；CpuPainter 保持空闲 0 CPU 且内存更低（约 123MB）。
    // 其它平台保留透明/Mica 与 GPU 路径；`ORBIT_OPAQUE_WINDOW=1` 仍可强制不透明（截图/自动化），
    // `ORBIT_RUNE_GPU=1` 可强制 Windows 真窗走 GPU 路径（非 AMD 驱动/上游修复后验证用）。
    let force_gpu = std::env::var_os("ORBIT_RUNE_GPU").is_some();
    let opaque = std::env::var_os("ORBIT_OPAQUE_WINDOW").is_some()
        || (cfg!(target_os = "windows") && !force_gpu);
    // 窗口位置恢复（物理像素）：上次退出/移动时落盘 `window_placement.json`。
    let data_dir = orbit_rune::service::resolve_data_dir();
    let saved_placement = orbit_rune::settings::load_placement(&data_dir);
    let mut app = App::new(desktop_spec())
        .titlebar(Titlebar::new(48.0).controls(false))
        .color_scheme(ColorScheme::System)
        // 帧率上限（参考 opencode：活跃 60fps / 失焦可见窗 30fps，输入或重新聚焦即时解除；
        // 空闲无动画时 runtime 自行停帧，不增加常驻功耗）。
        .ambient_fps(60.0)
        .unfocused_fps(30.0)
        // 键盘可达性：Tab 进入并遍历所有 focusable 控件（默认只在全键盘访问时启用）。
        .tab_visits_controls(true)
        // 全局热键：Alt+Shift+O 唤起主窗并聚焦快速添加（与 Tauri/GPUI 同档）。
        .global_shortcut("Alt+Shift+O", focus_quick_add)
        // 右键/下拉菜单走应用内浮层（Argus 同源卡面与行高），不用 Win32 原生菜单。
        .in_window_popup_menus(true)
        .on_popup_menu(orbit_rune::state::receive_popup)
        // 移动/缩放时观察位置（空闲合并 + 1s 节流落盘）。
        .on_placement(orbit_rune::on_placement)
        // 关闭按钮默认收进托盘；托盘不可用或托盘「退出」时才真正关闭。
        .on_close_request(orbit_rune::on_close_request)
        .on_ready(move |handle| {
            let _ = orbit_rune::WINDOW.set(handle.clone());
            // 有位置记录时尺寸随 placement 恢复；没有时退回尺寸偏好。
            if saved_placement.is_some() {
                return;
            }
            let prefs = orbit_rune::settings::load(&orbit_rune::service::resolve_data_dir());
            if let (Some(w), Some(h)) = (prefs.window_width, prefs.window_height)
                && w >= 900.0
                && h >= 600.0
            {
                handle.resize_instant((w, h));
            }
        })
        // 无头截图/脚本：等数据库 boot 出结果（Ready/Unlock/Failed）再落帧。
        .settle_ready(std::time::Duration::from_secs(20), |s: &State| {
            !matches!(s.boot, orbit_rune::state::Boot::Checking)
        });
    // 开机自启带 `--hidden`：窗口创建即隐藏，只留托盘。
    let hidden = std::env::args().any(|arg| arg == "--hidden");
    let mut window_options = WindowOptions::default().transparent(!opaque);
    if hidden {
        window_options = window_options.visible(false);
    }
    app = app.window_options(window_options);
    if let Some(saved) = saved_placement {
        app = app.window_placement(orbit_rune::restored_placement(saved));
    }
    if !opaque {
        app = app.window_backdrop(WindowBackdrop::Mica);
    }

    // 托盘：新建任务 / 显示 / 隐藏 / 退出；图标为品牌强调色圆形。
    let tray = rune::Tray::new(
        rune::TraySpec::new(
            "cn.wait.orbit",
            "循迹",
            rune::TrayIcon::rgba(32, 32, tray_icon_rgba()),
        )
        .tooltip("循迹 Orbit")
        .menu(vec![
            rune::TrayItem::action("new", "新建任务"),
            rune::TrayItem::action("show", "显示循迹"),
            rune::TrayItem::action("hide", "隐藏主窗口"),
            rune::TrayItem::Separator,
            rune::TrayItem::action("quit", "退出"),
        ]),
        |event| match event {
            rune::TrayEvent::Activate { .. } => orbit_rune::focus_main_window(),
            rune::TrayEvent::Menu(ref id) if id == "new" => {
                orbit_rune::QUICK_ADD_REQUEST.store(true, std::sync::atomic::Ordering::SeqCst);
                orbit_rune::focus_main_window();
            }
            rune::TrayEvent::Menu(ref id) if id == "show" => orbit_rune::focus_main_window(),
            rune::TrayEvent::Menu(ref id) if id == "hide" => {
                if let Some(window) = orbit_rune::WINDOW.get() {
                    window.hide();
                }
            }
            rune::TrayEvent::Menu(ref id) if id == "quit" => {
                // 退出前同步：唤起主窗 → poll 启动同步（15s 超时）→ 完成后关窗。
                orbit_rune::focus_main_window();
                orbit_rune::EXIT_SYNC_REQUEST.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            _ => {}
        },
    )
    .ok();
    orbit_rune::TRAY_AVAILABLE.store(tray.is_some(), std::sync::atomic::Ordering::SeqCst);
    // 自启隐藏 + 托盘注册失败（降权/沙箱拒绝 Shell_NotifyIcon）会留下无窗口无托盘的
    // 幽灵进程：与 Tauri 同口径直接退出，避免用户只能靠全局热键找回。
    if tray.is_none() && hidden {
        log::warn!("[tray] 托盘不可用且以 --hidden 启动，退出进程");
        return;
    }
    let _tray = tray;
    // 上次退出排过计划提醒时清掉旧计划（运行中由 20s 轮询接管，防双弹）。
    orbit_rune::scheduled_toast::clear_schedule_on_startup_async();
    #[cfg(target_os = "windows")]
    {
        // 无头截图/脚本（--snap / --script / --window-script 等）走 Rune 的 GPU 离屏/脚本路径
        // （GPU 离屏不会触发真实窗口的 AMD 编译线程问题，且脚本按键检索需要 GPU 路径）；
        // 仅真实交互窗口启用 CpuPainter + 关闭滚轮滑行（见上）。
        if !is_headless_tool() && !force_gpu {
            app = app.cpu_first(rune::CpuFirst::Only).wheel_glide(false);
        }
    }

    app.run();
}

/// 是否以无头工具参数启动（截图/脚本/检查帧需要 GPU 离屏路径）。
fn is_headless_tool() -> bool {
    std::env::args().any(|arg| {
        matches!(
            arg.as_str(),
            "--snap"
                | "--tree"
                | "--script"
                | "--plan"
                | "--window-script"
                | "--frames"
                | "--video"
                | "--list-scenes"
        )
    })
}

/// 日志：写数据目录 `logs/orbit.log`（诊断分区可打开）；不可写时退 stderr。
fn init_logging() {
    let dir = orbit_rune::service::log_dir(&orbit_rune::service::resolve_data_dir());
    let _ = std::fs::create_dir_all(&dir);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("orbit.log"));
    if let Ok(file) = file {
        let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
            .target(env_logger::Target::Pipe(Box::new(file)))
            .try_init();
    } else {
        let _ = env_logger::try_init();
    }
}

/// 全局热键处理：唤起主窗；列表视图聚焦快加框，其余视图开新建抽屉。
fn focus_quick_add(s: &mut State, tx: &mut rune::Tx) {
    orbit_rune::focus_main_window();
    s.open_quick_add(tx);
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
