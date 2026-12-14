//! Mica 链路读数（诊断分区只读展示）。
//!
//! Tauri 壳用 DWM 直调读「请求前后背景类型」；GPUI 壳把窗口材质交给
//! `WindowBackgroundAppearance::MicaBackdrop`，拿不到合成后的实际类型。
//! 这里读能确定性验证的三项：Windows 版本 / Mica 支持（build ≥ 22000）/
//! 系统透明效果开关；再回报本壳请求的材质（`ORBIT_OPAQUE_WINDOW` 可强制
//! Opaque）。读注册表失败一律如实回报 `None`，不猜默认值。

/// 诊断分区展示的材质读数（全部字段只读，不上报）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MicaReadout {
    /// 平台名（Windows / macOS / Linux）。
    pub platform: String,
    /// Windows 版本串（major.minor.build；非 Windows 或读取失败为 None）。
    pub windows_version: Option<String>,
    /// build ≥ 22000 时 Mica 才可用（None = 非 Windows）。
    pub mica_supported: Option<bool>,
    /// 系统「透明效果」开关（HKCU Personalize；关时 Mica 不会渲染）。
    pub transparency_enabled: Option<bool>,
    /// 本次进程请求的窗口材质。
    pub requested: String,
    /// 说明（实际合成由系统决定；这里只报请求值）。
    pub note: String,
}

/// Mica 支持的最低 Windows build（Windows 11 21H2）。
pub const MICA_MIN_BUILD: u32 = 22000;

/// 纯函数：build 是否达到 Mica 门槛（单测注入固定值）。
pub fn mica_supported_for_build(build: u32) -> bool {
    build >= MICA_MIN_BUILD
}

/// 采集一次读数。进程内材质不变，设置页进入诊断分区时采一次即可。
pub fn collect() -> MicaReadout {
    let requested = if std::env::var_os("ORBIT_OPAQUE_WINDOW").is_some() {
        "Opaque（ORBIT_OPAQUE_WINDOW）".to_string()
    } else {
        "MicaBackdrop".to_string()
    };
    #[allow(unused_mut)]
    let mut readout = MicaReadout {
        platform: std::env::consts::OS.to_string(),
        requested,
        note: "GPUI 只回报请求的窗口材质；实际合成由系统/DWM 决定".to_string(),
        ..MicaReadout::default()
    };

    #[cfg(target_os = "windows")]
    {
        readout.platform = "Windows".to_string();
        let major = read_dword(
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentMajorVersionNumber",
        )
        .unwrap_or(10);
        let minor = read_dword(
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentMinorVersionNumber",
        )
        .unwrap_or(0);
        let build = windows_build();
        if let Some(build) = build {
            readout.windows_version = Some(format!("{major}.{minor}.{build}"));
            readout.mica_supported = Some(mica_supported_for_build(build));
        }
        readout.transparency_enabled = read_dword(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "EnableTransparency",
        )
        .map(|value| value != 0);
    }

    readout
}

/// Windows 版本串里的 build 号（非 Windows / 读取失败为 None）。
#[cfg(target_os = "windows")]
fn windows_build() -> Option<u32> {
    read_string(
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "CurrentBuildNumber",
    )
    .and_then(|value| value.parse::<u32>().ok())
    .or_else(|| {
        read_string(
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentBuild",
        )
        .and_then(|value| value.parse::<u32>().ok())
    })
}

/// 本机是否达到 Mica 合成背景门槛（主窗启动时据此固定背景）。
///
/// 非 Windows 恒 false：遮罩/多层背景走普通窗口路径。
pub fn supported_on_this_machine() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_build().is_some_and(mica_supported_for_build)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg(target_os = "windows")]
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn read_dword(subkey: &str, name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let subkey = wide(subkey);
    let name = wide(name);
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut value as *mut u32).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(value)
}

#[cfg(target_os = "windows")]
fn read_string(subkey: &str, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let subkey = wide(subkey);
    let name = wide(name);
    let mut size: u32 = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != 0 || size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize / 2).max(1)];
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let len = buffer.iter().position(|unit| *unit == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buffer[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mica_build_threshold_is_windows_11_21h2() {
        assert!(!mica_supported_for_build(21999));
        assert!(mica_supported_for_build(22000));
        assert!(mica_supported_for_build(26100));
    }

    #[test]
    fn collect_reports_platform_and_requested_material() {
        let readout = collect();
        assert!(!readout.platform.is_empty());
        assert!(readout.requested.contains("Opaque") || readout.requested.contains("Mica"));
    }
}
