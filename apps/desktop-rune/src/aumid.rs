//! Windows Toast 通知身份（AUMID DisplayName + IconUri）。
//!
//! 与 GPUI 壳 `aumid.rs` 同口径：通知平台按 AUMID `cn.wait.orbit` 查
//! `HKCU\Software\Classes\AppUserModelId\cn.wait.orbit` 下的显示名/图标；
//! 未注册时横幅回退显示进程名。幂等写入，失败静默（只影响横幅身份）。

/// 应用 AUMID（系统通知归组身份；与 Tauri/GPUI 壳同一值）。
pub const APP_ID: &str = "cn.wait.orbit";

#[cfg(target_os = "windows")]
const AUMID_KEY: &str = r"Software\Classes\AppUserModelId\cn.wait.orbit";
#[cfg(target_os = "windows")]
const DISPLAY_NAME: &str = "循迹";
#[cfg(target_os = "windows")]
const ICON_FILE: &str = "app-icon.ico";

/// 注册通知身份。图标从内嵌品牌 ICO 导出到 `<data_dir>/cache/`（任务栏/开始菜单
/// 读同一 IconUri，必须给 `.ico`，PNG 会回落成系统占位图）。
pub fn register_identity() {
    #[cfg(target_os = "windows")]
    {
        if let Err(error) = register_windows() {
            log::warn!("aumid: notification identity registration failed: {error}");
        }
    }
}

#[cfg(target_os = "windows")]
fn register_windows() -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegCreateKeyW};

    let data_dir = crate::service::resolve_data_dir();
    let cache_dir = data_dir.join("cache");
    std::fs::create_dir_all(&cache_dir).map_err(|error| format!("创建缓存目录失败：{error}"))?;
    let icon_path = cache_dir.join(ICON_FILE);
    std::fs::write(&icon_path, APP_ICON_ICO_BYTES)
        .map_err(|error| format!("写入通知图标失败：{error}"))?;
    let icon_uri = format!("file:///{}", icon_path.to_string_lossy().replace('\\', "/"));

    let key_path = wide(AUMID_KEY);
    let mut key = std::ptr::null_mut();
    let status = unsafe { RegCreateKeyW(hkey_current_user(), key_path.as_ptr(), &mut key) };
    if status != ERROR_SUCCESS {
        return Err(format!("创建 AUMID 注册表项失败：错误码 {status}"));
    }
    let display_name = wide(DISPLAY_NAME);
    let icon_uri_value = wide(&icon_uri);
    let results = [
        write_string_value(key, "DisplayName", &display_name),
        write_string_value(key, "IconUri", &icon_uri_value),
    ];
    unsafe { RegCloseKey(key) };
    for result in results {
        result?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn hkey_current_user() -> windows_sys::Win32::System::Registry::HKEY {
    windows_sys::Win32::System::Registry::HKEY_CURRENT_USER
}

#[cfg(target_os = "windows")]
fn write_string_value(
    key: windows_sys::Win32::System::Registry::HKEY,
    name: &str,
    data: &[u16],
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{REG_SZ, RegSetValueExW};

    let name = wide(name);
    let bytes = std::mem::size_of_val(data) as u32;
    let status =
        unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, data.as_ptr().cast(), bytes) };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "写 AUMID 值「{}」失败：错误码 {status}",
            String::from_utf16_lossy(&name[..name.len().saturating_sub(1)])
        ));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 品牌 ICO（与 Tauri/GPUI 同源，`apps/desktop-tauri/src-tauri/icons/icon.ico`）。
const APP_ICON_ICO_BYTES: &[u8] = include_bytes!("../../desktop-tauri/src-tauri/icons/icon.ico");
