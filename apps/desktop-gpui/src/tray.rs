//! 系统托盘与「关闭到托盘」。
//!
//! Tauri 壳用 `tauri-plugin-tray` 提供托盘菜单（显示/退出）；GPUI 壳用
//! `tray-icon` 0.19 自建托盘，托盘事件在 GPUI 主线程用 100ms 轮询消费
//! （`tray-icon` 内部有自己的消息窗口，事件通过全局 channel 派发）。
//!
//! 关闭行为：点窗口 X 默认最小化到任务栏（不退出）；托盘菜单「退出」才真正退出。
//! 关闭拦截走 `Window::on_window_should_close`，用 [`ALLOW_CLOSE`] 放行。

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui_kit::{AnyWindowHandle, App};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// 是否允许窗口真正关闭（托盘「退出」时置 true）。
pub static ALLOW_CLOSE: AtomicBool = AtomicBool::new(false);

struct Tray {
    _icon: TrayIcon,
    show: MenuItem,
    hide: MenuItem,
    quit: MenuItem,
}

/// `tray-icon` 0.19 的 `TrayIcon` / `MenuItem` 内部持 `Rc`，本身不满足
/// `Send`/`Sync`；本壳只在 GPUI 主线程（foreground executor 的 `cx.spawn`
/// 轮询与窗口回调）访问托盘句柄，故用一层包装显式声明，避免 `Rc` 跨线程。
struct TrayHolder(Tray);

// SAFETY: TRAY 仅在 GPUI 主线程读写（见 `install` 的 spawn 轮询与 `activate`
// 回调），从不跨线程共享 `tray-icon` 的 Rc 句柄；`OnceLock` 的 Sync 约束
// 额外要求包装类型满足 Send。
unsafe impl Send for TrayHolder {}
unsafe impl Sync for TrayHolder {}

static TRAY: OnceLock<TrayHolder> = OnceLock::new();

/// 创建托盘图标并启动事件轮询。重复调用只会安装一次。
pub fn install(cx: &mut App, window: AnyWindowHandle) {
    if TRAY.get().is_some() {
        return;
    }

    let show = MenuItem::new("显示主窗口", true, None);
    let hide = MenuItem::new("隐藏主窗口", true, None);
    let quit = MenuItem::new("退出循迹", true, None);
    let menu = Menu::new();
    if menu
        .append_items(&[&show, &hide, &PredefinedMenuItem::separator(), &quit])
        .is_err()
    {
        log::warn!("tray: failed to build menu");
        return;
    }

    let Some(icon) = load_icon() else {
        log::warn!("tray: failed to decode app icon");
        return;
    };

    let tray = match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("循迹 · Orbit")
        .with_icon(icon)
        .build()
    {
        Ok(tray) => tray,
        Err(error) => {
            log::warn!("tray: build failed: {error}");
            return;
        }
    };

    let _ = TRAY.set(TrayHolder(Tray {
        _icon: tray,
        show,
        hide,
        quit,
    }));

    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;

            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    cx.update(|app| activate(app, window));
                }
            }

            while let Ok(event) = MenuEvent::receiver().try_recv() {
                let Some(tray) = TRAY.get().map(|holder| &holder.0) else {
                    continue;
                };
                if event.id == *tray.show.id() {
                    cx.update(|app| activate(app, window));
                } else if event.id == *tray.hide.id() {
                    cx.update(|app| {
                        let _ = window.update(app, |_view, window, _app| window.minimize_window());
                    });
                } else if event.id == *tray.quit.id() {
                    ALLOW_CLOSE.store(true, Ordering::SeqCst);
                    cx.update(|app| app.quit());
                }
            }
        }
    })
    .detach();
}

fn activate(app: &mut App, window: AnyWindowHandle) {
    let _ = window.update(app, |_view, window, _app| window.activate_window());
}

fn load_icon() -> Option<tray_icon::Icon> {
    let image = image::load_from_memory(crate::assets::APP_ICON_BYTES)
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    tray_icon::Icon::from_rgba(image.into_raw(), width, height).ok()
}
