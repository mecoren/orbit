//! 全局热键：Alt+Shift+O 唤起主窗并聚焦快速添加（对齐 Tauri 壳的
//! `tauri-plugin-global-shortcut` 注册项与 React `use-global-quick-add`）。
//!
//! 实现：Windows `RegisterHotKey` 挂在独立线程的消息队列上（hwnd = null，
//! 线程级热键），收到 `WM_HOTKEY` 后置位请求标记并激活主窗；GPUI 侧
//! 200ms 轮询标记、聚焦快速添加输入框。热键随进程存活，无需注销。
//! 非 Windows 平台为 no-op（返回 false，不影响启动）。

use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "windows")]
const HOTKEY_ID: i32 = 0x4F52; // "OR"

/// 全局热键请求标记（只置位，不排队；连续按键合并为一次聚焦）。
static QUICK_ADD_REQUESTED: AtomicBool = AtomicBool::new(false);

/// 取走一次热键请求（swap 语义，天然去重）。
pub fn take_request() -> bool {
    QUICK_ADD_REQUESTED.swap(false, Ordering::SeqCst)
}

/// 注册全局热键。返回是否注册成功（失败只记日志，不阻塞启动）。
#[cfg(target_os = "windows")]
pub fn register() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    // 热键必须与消息循环同线程：注册与 GetMessage 都放在这个专用线程。
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();
    std::thread::Builder::new()
        .name("orbit-hotkey".into())
        .spawn(move || {
            // MOD_NOREPEAT 避免长按连续触发。
            let ok = unsafe {
                RegisterHotKey(
                    std::ptr::null_mut(),
                    HOTKEY_ID,
                    MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                    'O' as u32,
                )
            } != 0;
            if !ok {
                let error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
                log::warn!("hotkey: RegisterHotKey failed with error {error}");
            }
            let _ = ready_tx.send(ok);
            if !ok {
                return;
            }
            loop {
                let mut message: MSG = unsafe { std::mem::zeroed() };
                let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
                if result <= 0 {
                    break;
                }
                if message.message == WM_HOTKEY {
                    QUICK_ADD_REQUESTED.store(true, Ordering::SeqCst);
                    crate::single_instance::activate_existing_window();
                }
            }
        })
        .ok();

    ready_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap_or(false)
}

/// 非 Windows：macOS / Linux(X11) 走 `global-hotkey`。
///
/// manager 必须在有事件循环的线程创建（macOS 要求主线程），因此存放在主线程
/// thread-local 保活；事件监听放在独立线程，收到 Pressed 后置位同一请求标记。
#[cfg(not(target_os = "windows"))]
pub fn register() -> bool {
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    thread_local! {
        static MANAGER: std::cell::RefCell<Option<GlobalHotKeyManager>> =
            const { std::cell::RefCell::new(None) };
    }

    let hotkey = HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyO);
    let id = hotkey.id();
    let manager = match GlobalHotKeyManager::new() {
        Ok(manager) => manager,
        Err(error) => {
            log::warn!("hotkey: manager init failed: {error}");
            return false;
        }
    };
    if let Err(error) = manager.register(hotkey) {
        log::warn!("hotkey: register Alt+Shift+O failed: {error}");
        return false;
    }
    MANAGER.with(|slot| *slot.borrow_mut() = Some(manager));
    std::thread::Builder::new()
        .name("orbit-hotkey".into())
        .spawn(move || {
            let receiver = GlobalHotKeyEvent::receiver();
            while let Ok(event) = receiver.recv() {
                if event.id == id && event.state == HotKeyState::Pressed {
                    QUICK_ADD_REQUESTED.store(true, Ordering::SeqCst);
                    crate::single_instance::activate_existing_window();
                }
            }
        })
        .ok();
    true
}
