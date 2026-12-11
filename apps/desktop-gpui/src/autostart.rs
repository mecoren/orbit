//! 开机自启（Windows：HKCU Run；macOS：LaunchAgent；Linux：XDG autostart）。
//!
//! 与 Tauri 壳的 `tauri-plugin-autostart` 同语义：入口注入 `--hidden`，
//! 自启拉起的进程静默驻留（窗口不显示，托盘/全局热键随时唤起）。

/// 自启注册项的命令行参数：与 `main.rs` 的隐藏启动判定单一同源。
pub const HIDDEN_FLAG: &str = "--hidden";

#[cfg(target_os = "windows")]
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(target_os = "windows")]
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
    #[cfg(target_os = "macos")]
    {
        macos_plist_path().is_some_and(|path| path.exists())
    }
    #[cfg(target_os = "linux")]
    {
        linux_desktop_path().is_some_and(|path| path.exists())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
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
    #[cfg(target_os = "macos")]
    {
        set_macos_enabled(enabled)
    }
    #[cfg(target_os = "linux")]
    {
        set_linux_enabled(enabled)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = enabled;
        Err("当前平台暂未接入开机自启".to_string())
    }
}

/// XML 文本转义（LaunchAgent plist 的 ProgramArguments）。
#[allow(dead_code)] // 仅 macOS 运行时使用；在其它目标上由单测覆盖。
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// macOS LaunchAgent plist（纯文本，便于跨平台单测）。
#[allow(dead_code)] // 仅 macOS 运行时使用；在其它目标上由单测覆盖。
fn macos_plist(exec: &str) -> String {
    let exec = xml_escape(exec);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>cn.wait.orbit</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exec}</string>
    <string>{HIDDEN_FLAG}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>ProcessType</key>
  <string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// Linux XDG autostart desktop entry（纯文本，便于跨平台单测）。
#[allow(dead_code)] // 仅 Linux 运行时使用；在其它目标上由单测覆盖。
fn linux_desktop_entry(exec: &str) -> String {
    // Desktop Entry 的 Exec 引号规则：含空格/特殊字符时整体加引号并转义反斜杠/引号。
    let quoted = format!("\"{}\"", exec.replace('\\', "\\\\").replace('"', "\\\""));
    format!(
        "[Desktop Entry]\nType=Application\nName=Orbit\nExec={quoted} {HIDDEN_FLAG}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// 自启入口：Linux AppImage 用 APPIMAGE 原路径，避免指向挂载点内的临时可执行文件。
#[allow(dead_code)] // Windows 走注册表命令行，不需要本函数。
fn launch_target() -> Result<String, String> {
    #[cfg(target_os = "linux")]
    if let Ok(appimage) = std::env::var("APPIMAGE")
        && !appimage.trim().is_empty()
    {
        return Ok(appimage);
    }
    let exe = std::env::current_exe().map_err(|error| format!("定位可执行文件失败：{error}"))?;
    Ok(exe.to_string_lossy().to_string())
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Option<std::path::PathBuf> {
    dirs::home_dir().map(|home| {
        home.join("Library")
            .join("LaunchAgents")
            .join("cn.wait.orbit.plist")
    })
}

#[cfg(target_os = "macos")]
fn set_macos_enabled(enabled: bool) -> Result<(), String> {
    let Some(path) = macos_plist_path() else {
        return Err("无法定位 LaunchAgents 目录".to_string());
    };
    if enabled {
        let exec = launch_target()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("创建 LaunchAgents 目录失败：{error}"))?;
        }
        std::fs::write(&path, macos_plist(&exec))
            .map_err(|error| format!("写入 LaunchAgent 失败：{error}"))?;
        // launchctl 失败不阻塞（登录时 launchd 仍会扫描该目录）；只留日志。
        if let Err(error) = std::process::Command::new("launchctl")
            .args(["load", "-w"])
            .arg(&path)
            .status()
        {
            log::warn!("autostart: launchctl load 失败: {error}");
        }
    } else {
        if path.exists()
            && let Err(error) = std::process::Command::new("launchctl")
                .args(["unload", "-w"])
                .arg(&path)
                .status()
        {
            log::warn!("autostart: launchctl unload 失败: {error}");
        }
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("删除 LaunchAgent 失败：{error}")),
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_desktop_path() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|config| config.join("autostart").join("cn.wait.orbit.desktop"))
}

#[cfg(target_os = "linux")]
fn set_linux_enabled(enabled: bool) -> Result<(), String> {
    let Some(path) = linux_desktop_path() else {
        return Err("无法定位 XDG autostart 目录".to_string());
    };
    if enabled {
        let exec = launch_target()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("创建 autostart 目录失败：{error}"))?;
        }
        std::fs::write(&path, linux_desktop_entry(&exec))
            .map_err(|error| format!("写入 autostart 条目失败：{error}"))?;
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("删除 autostart 条目失败：{error}")),
        }
    }
    Ok(())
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

    #[test]
    fn macos_plist_escapes_exec_and_includes_hidden() {
        let plist = macos_plist("/Applications/Orbit & Co/Orbit");
        assert!(plist.contains("<string>/Applications/Orbit &amp; Co/Orbit</string>"));
        assert!(plist.contains("<string>--hidden</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>"));
    }

    #[test]
    fn linux_desktop_entry_quotes_exec_and_includes_hidden() {
        let entry = linux_desktop_entry("/opt/Orbit GPUI/orbit-gpui");
        assert!(entry.contains("Exec=\"/opt/Orbit GPUI/orbit-gpui\" --hidden"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
        // 反斜杠/引号需要按 Desktop Entry 规则转义。
        let entry = linux_desktop_entry(r#"/tmp/a"b\c"#);
        assert!(entry.contains(r#"Exec="/tmp/a\"b\\c" --hidden"#));
    }
}
