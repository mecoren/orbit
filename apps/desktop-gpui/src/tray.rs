//! 系统托盘与「关闭到托盘」。
//!
//! Tauri 壳用 `tauri-plugin-tray` 提供托盘菜单（显示/退出）；GPUI 壳用
//! `tray-icon` 0.19 自建托盘。托盘事件由后台线程阻塞在 tray-icon 全局 channel
//! 上接收，事件到达才通过自建 waker 唤醒主线程 async 任务（取代 100ms 轮询，
//! 空闲时零定时器唤醒——G52 空闲 CPU 根因修复）。
//!
//! 关闭行为：点窗口 X 收进托盘（SW_HIDE，任务栏不残留）；托盘菜单「退出」才真正退出。
//! 关闭拦截走 `Window::on_window_should_close`，用 [`ALLOW_CLOSE`] 放行。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};

use gpui_kit::{AnyWindowHandle, App};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// 事件驱动的唤醒信号：跨线程 `notify` 只唤醒挂起的 waker，不轮询。
struct WakeSignal {
    notified: AtomicBool,
    waker: Mutex<Option<Waker>>,
}

impl WakeSignal {
    fn new() -> Self {
        Self {
            notified: AtomicBool::new(false),
            waker: Mutex::new(None),
        }
    }

    fn notify(&self) {
        self.notified.store(true, Ordering::Release);
        if let Ok(mut slot) = self.waker.lock()
            && let Some(waker) = slot.take()
        {
            waker.wake();
        }
    }

    fn poll_wait(&self, cx: &mut Context<'_>) -> Poll<()> {
        if self.notified.swap(false, Ordering::AcqRel) {
            return Poll::Ready(());
        }
        if let Ok(mut slot) = self.waker.lock() {
            *slot = Some(cx.waker().clone());
        }
        if self.notified.swap(false, Ordering::AcqRel) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

enum TrayEvent {
    Icon(TrayIconEvent),
    Menu(MenuEvent),
}

/// 托盘事件队列 + 唤醒信号：后台线程只入队与唤醒，主线程任务消费并操作窗口。
struct TrayQueue {
    events: Mutex<VecDeque<TrayEvent>>,
    signal: WakeSignal,
}

impl TrayQueue {
    fn new() -> Self {
        Self {
            events: Mutex::new(VecDeque::new()),
            signal: WakeSignal::new(),
        }
    }

    fn push(&self, event: TrayEvent) {
        if let Ok(mut queue) = self.events.lock() {
            queue.push_back(event);
        }
        self.signal.notify();
    }

    fn pop(&self) -> Option<TrayEvent> {
        self.events
            .lock()
            .ok()
            .and_then(|mut queue| queue.pop_front())
    }

    async fn wait(&self) {
        std::future::poll_fn(|cx| self.signal.poll_wait(cx)).await;
    }
}

/// 主窗口显示/隐藏：Tauri 壳 `window.hide()` 同口径，收起后任务栏不残留按钮。
///
/// gpui 只暴露 `minimize_window`（任务栏仍留最小化按钮），故 Windows 直接对
/// HWND 调 `ShowWindow`；托盘「显示」时再 `SW_SHOW` + 激活。
#[cfg(target_os = "windows")]
pub fn set_window_visible(window: &mut gpui_kit::Window, visible: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOW, ShowWindow};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    if let RawWindowHandle::Win32(win32) = handle.as_raw() {
        unsafe {
            ShowWindow(
                win32.hwnd.get() as HWND,
                if visible { SW_SHOW } else { SW_HIDE },
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_visible(window: &mut gpui_kit::Window, visible: bool) {
    // GPUI 未暴露跨平台 hide/show：隐藏退最小化，显示时重新激活并置前。
    if visible {
        window.activate_window();
    } else {
        window.minimize_window();
    }
}

/// 是否允许窗口真正关闭（`OrbitApp::request_quit` 完成退出前同步后才置 true）。
pub static ALLOW_CLOSE: AtomicBool = AtomicBool::new(false);
/// 托盘「新建任务」请求：托盘线程只置标记，主线程 200ms 轮询消费（同热键口径）。
static QUICK_CREATE: AtomicBool = AtomicBool::new(false);
/// 退出请求（托盘「退出」/无托盘时的窗口 X）：主线程轮询后走「退出前同步」。
static QUIT_REQUEST: AtomicBool = AtomicBool::new(false);
/// 托盘安装失败：窗口 X 不再「收进托盘」，而是直接走退出链路。
static NO_TRAY: AtomicBool = AtomicBool::new(false);

/// 取走一次「新建任务」请求（消费即清）。
pub fn take_quick_create_request() -> bool {
    QUICK_CREATE.swap(false, Ordering::SeqCst)
}

/// 托盘不可用（权限受限会话）：关闭按钮语义改为退出应用。
pub fn mark_no_tray() {
    NO_TRAY.store(true, Ordering::SeqCst);
}

pub fn no_tray() -> bool {
    NO_TRAY.load(Ordering::SeqCst)
}

/// 置一次退出请求（重复调用幂等）。
pub fn request_quit() {
    QUIT_REQUEST.store(true, Ordering::SeqCst);
}

/// 取走一次退出请求（消费即清）。
pub fn take_quit_request() -> bool {
    QUIT_REQUEST.swap(false, Ordering::SeqCst)
}

struct Tray {
    _icon: TrayIcon,
    show: MenuItem,
    hide: MenuItem,
    quick_create: MenuItem,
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
///
/// 返回是否真正装上了托盘：`false` 时调用方必须把 [`ALLOW_CLOSE`] 置 true，
/// 否则「关闭 = 收进托盘」的拦截会让窗口永远关不掉（托盘失败常见于
/// 权限受限会话，实测 `拒绝访问 (os error 5)`）。
pub fn install(cx: &mut App, window: AnyWindowHandle) -> bool {
    if TRAY.get().is_some() {
        return true;
    }

    // 顺序与文案对齐 Tauri 主线（显示循迹 / 快速新建任务 / 退出）；「隐藏主窗口」为
    // 本壳保留的常驻便捷项，放在快速新建与退出之间。
    let show = MenuItem::new("显示循迹", true, None);
    let hide = MenuItem::new("隐藏主窗口", true, None);
    let quick_create = MenuItem::new("快速新建任务", true, None);
    let quit = MenuItem::new("退出", true, None);
    let menu = Menu::new();
    if menu
        .append_items(&[
            &show,
            &quick_create,
            &PredefinedMenuItem::separator(),
            &hide,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .is_err()
    {
        log::warn!("tray: failed to build menu");
        return false;
    }

    let Some(icon) = load_icon() else {
        log::warn!("tray: failed to decode app icon");
        return false;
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
            return false;
        }
    };

    let _ = TRAY.set(TrayHolder(Tray {
        _icon: tray,
        show,
        hide,
        quick_create,
        quit,
    }));

    let queue = Arc::new(TrayQueue::new());
    let tray_rx = TrayIconEvent::receiver().clone();
    let menu_rx = MenuEvent::receiver().clone();
    {
        let queue = queue.clone();
        let _ = std::thread::Builder::new()
            .name("orbit-tray-icon".into())
            .spawn(move || {
                while let Ok(event) = tray_rx.recv() {
                    queue.push(TrayEvent::Icon(event));
                }
            });
    }
    {
        let queue = queue.clone();
        let _ = std::thread::Builder::new()
            .name("orbit-tray-menu".into())
            .spawn(move || {
                while let Ok(event) = menu_rx.recv() {
                    queue.push(TrayEvent::Menu(event));
                }
            });
    }

    cx.spawn(async move |cx| {
        loop {
            queue.wait().await;
            while let Some(event) = queue.pop() {
                match event {
                    TrayEvent::Icon(TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }) => {
                        cx.update(|app| activate(app, window));
                    }
                    TrayEvent::Icon(_) => {}
                    TrayEvent::Menu(event) => {
                        let Some(tray) = TRAY.get().map(|holder| &holder.0) else {
                            continue;
                        };
                        if event.id == *tray.show.id() {
                            cx.update(|app| activate(app, window));
                        } else if event.id == *tray.quick_create.id() {
                            // 先唤起窗口再置请求，由 OrbitApp 的轮询打开新建抽屉。
                            cx.update(|app| activate(app, window));
                            QUICK_CREATE.store(true, Ordering::SeqCst);
                        } else if event.id == *tray.hide.id() {
                            cx.update(|app| {
                                let _ = window.update(app, |_view, window, _app| {
                                    set_window_visible(window, false)
                                });
                            });
                        } else if event.id == *tray.quit.id() {
                            // 不立即 quit：交给 OrbitApp 的「退出前自动同步」（R10），
                            // 同步完成（或超时/未配置）后由它置 ALLOW_CLOSE 并退出。
                            cx.update(|app| activate(app, window));
                            request_quit();
                        }
                    }
                }
            }
        }
    })
    .detach();

    true
}

fn activate(app: &mut App, window: AnyWindowHandle) {
    let _ = window.update(app, |_view, window, _app| {
        // 窗口可能是 SW_HIDE 收起的（任务栏无按钮），先显形再激活。
        set_window_visible(window, true);
        window.activate_window();
    });
}

fn load_icon() -> Option<tray_icon::Icon> {
    let image = image::load_from_memory(crate::assets::APP_ICON_BYTES)
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    tray_icon::Icon::from_rgba(image.into_raw(), width, height).ok()
}
