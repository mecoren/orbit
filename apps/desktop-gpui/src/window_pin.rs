//! 窗口置顶：Argus 标题栏第 4 钮（`frontend/caption.rs::KEEP_ON_TOP`）。
//!
//! Argus 是 Windows 宿主，置顶直接对 HWND 调 `SetWindowPos`（`HWND_TOPMOST` /
//! `HWND_NOTOPMOST`，带 NOMOVE/NOSIZE/NOACTIVATE），与普通客户端按钮同层，
//! 不走系统 caption 命中测试。本壳沿用同一路径：`windows-sys` 已是既有依赖，
//! 不新增 crate；GPUI 未暴露置顶 API，故不经窗口抽象。
//!
//! 非 Windows 平台本壳不画该按钮（[`supported`]），保留 `apply` 空实现，
//! 避免跨平台构建分叉——Argus 的 1:1 基准本身只有 Windows 宿主。

/// 当前平台是否支持窗口置顶（标题栏据此决定是否画第 4 钮）。
pub fn supported() -> bool {
    cfg!(target_os = "windows")
}

/// 置顶开/关；失败只记日志，不阻断交互（与 Argus `keep_on_top` 返回 Err 同语义）。
#[cfg(target_os = "windows")]
pub fn apply(window: &mut gpui_kit::Window, on: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = win32.hwnd.get() as HWND;
    let insert_after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let ok = unsafe {
        SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
    if ok == 0 {
        log::warn!("窗口置顶切换失败：on={on}");
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply(_window: &mut gpui_kit::Window, _on: bool) {}
