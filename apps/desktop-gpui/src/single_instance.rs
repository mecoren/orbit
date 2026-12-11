//! 单实例守卫（Windows 命名互斥量）。
//!
//! 与 Tauri 壳的 `single_instance` 插件同口径：同一用户会话只允许一个实例。
//! 第二个实例启动时不创建窗口，而是把已存在的主窗口提到前台后退出。
//! 非 Windows 平台退化为 no-op（GPUI 壳当前只在 Windows 验收）。

/// 单实例守卫。进程存活期间一直持有，Drop 时释放互斥量。
pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    handle: usize,
}

/// 尝试成为唯一实例。
///
/// 返回 `Some(guard)` 表示当前进程是唯一实例，`guard` 需存活到进程结束；
/// 返回 `None` 表示已有实例在运行（本进程应尽快退出）。
pub fn acquire() -> Option<SingleInstanceGuard> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        // Local\ 前缀：同一登录会话内唯一，不跨 RDP 会话冲突。
        let name: Vec<u16> = "Local\\OrbitGpui.SingleInstance\0".encode_utf16().collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            // 创建失败时放行，宁可多开也不要拒绝启动。
            log::warn!("single_instance: CreateMutexW failed; allowing multiple instances");
            return Some(SingleInstanceGuard { handle: 0 });
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            activate_existing_window();
            return None;
        }
        Some(SingleInstanceGuard {
            handle: handle as usize,
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        Some(SingleInstanceGuard {})
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if self.handle != 0 {
            use windows_sys::Win32::Foundation::CloseHandle;
            unsafe { CloseHandle(self.handle as _) };
        }
    }
}

/// 把已存在实例的主窗口恢复并提到前台。
#[cfg(target_os = "windows")]
pub(crate) fn activate_existing_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };

    // GPUI Windows 后端把主窗口平台类名固定为 `Zed::Window`（与 omnipass 实测一致）。
    let class: Vec<u16> = "Zed::Window\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if hwnd.is_null() {
        return;
    }
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
}

/// 非 Windows 暂无窗口枚举 API；请求标记仍由主线程轮询消费，这里留空实现。
#[cfg(not(target_os = "windows"))]
pub(crate) fn activate_existing_window() {}
