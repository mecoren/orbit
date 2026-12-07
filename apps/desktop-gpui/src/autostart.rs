//! 开机自启（Windows：HKCU Run 注册项）。
//!
//! 与 Tauri 壳的 `tauri-plugin-autostart` 同语义：注册项注入 `--hidden`，
//! 自启拉起的进程静默驻留（窗口不显示，托盘/全局热键随时唤起）。
//! 非 Windows 平台暂未接入（菜单只读展示「未接入」）。

/// 自启注册项的命令行参数：与 `main.rs` 的隐藏启动判定单一同源。
pub const HIDDEN_FLAG: &str = "--hidden";

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "Orbit";

/// 命令行是否含隐藏启动标记（精确匹配，`--hidden=1` 不算）。
pub fn launched_hidden(args: &[String]) -> bool {
    args.iter().any(|arg| arg == HIDDEN_FLAG)
}

/// 开机自启是否已注册。
pub fn is_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        registry_value().is_some()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// 注册 / 取消开机自启。返回可读错误供设置页提示。
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if enabled {
            write_registry_value()
        } else {
            delete_registry_value()
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Err("当前平台暂未接入开机自启".to_string())
    }
}

#[cfg(target_os = "windows")]
fn executable_command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|error| format!("定位可执行文件失败：{error}"))?;
    let exe = exe.to_string_lossy();
    // 路径带空格时必须加引号（tauri-plugin-autostart 的 auto-launch 底层
    // 曾因不加引号把 `Program Files` 路径解析坏）。
    Ok(format!("\"{exe}\" {HIDDEN_FLAG}"))
}

#[cfg(target_os = "windows")]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn open_run_key(write: bool) -> Result<windows_sys::Win32::System::Registry::HKEY, String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SAM_FLAGS, RegOpenKeyExW,
    };
    let mut access: REG_SAM_FLAGS = KEY_QUERY_VALUE;
    if write {
        access |= KEY_SET_VALUE;
    }
    let subkey = wide(RUN_KEY);
    let mut key = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut key) };
    if status != ERROR_SUCCESS {
        return Err(format!("打开自启注册表项失败：错误码 {status}"));
    }
    Ok(key)
}

#[cfg(target_os = "windows")]
fn write_registry_value() -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{REG_SZ, RegCloseKey, RegSetValueExW};
    let key = open_run_key(true)?;
    let command = wide(&executable_command()?);
    let value_name = wide(VALUE_NAME);
    let bytes = (command.len() * std::mem::size_of::<u16>()) as u32;
    let status = unsafe {
        RegSetValueExW(
            key,
            value_name.as_ptr(),
            0,
            REG_SZ,
            command.as_ptr().cast(),
            bytes,
        )
    };
    unsafe { RegCloseKey(key) };
    if status != ERROR_SUCCESS {
        return Err(format!("写自启注册表项失败：错误码 {status}"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn delete_registry_value() -> Result<(), String> {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegDeleteValueW};
    let key = open_run_key(true)?;
    let value_name = wide(VALUE_NAME);
    let status = unsafe { RegDeleteValueW(key, value_name.as_ptr()) };
    unsafe { RegCloseKey(key) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        return Err(format!("删除自启注册表项失败：错误码 {status}"));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn registry_value() -> Option<String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegQueryValueExW};
    let key = open_run_key(false).ok()?;
    let value_name = wide(VALUE_NAME);
    let mut kind = 0u32;
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        unsafe { RegCloseKey(key) };
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    let status = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            buffer.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(key) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let wide: Vec<u16> = buffer
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|ch| *ch != 0)
        .collect();
    Some(String::from_utf16_lossy(&wide))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_flag_is_exact_match() {
        let args = |raw: &[&str]| raw.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(launched_hidden(&args(&["orbit-gpui.exe", "--hidden"])));
        assert!(!launched_hidden(&args(&["orbit-gpui.exe"])));
        assert!(!launched_hidden(&args(&["orbit-gpui.exe", "--hidden=1"])));
        assert!(!launched_hidden(&args(&["orbit-gpui.exe", "--hiddenish"])));
    }
}
