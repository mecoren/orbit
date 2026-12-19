//! 构建脚本：把品牌 `.ico` 嵌入 exe（Windows 任务栏/资源管理器图标）。
//!
//! GPUI 的 `WindowOptions` 没有 icon 字段，未嵌入资源时任务栏显示系统
//! 占位图标；图标源与 Tauri/移动端同一枚（`apps/desktop-tauri/src-tauri/icons/icon.ico`）。

fn main() {
    // winresource 只在 Windows target 的 build-dependencies 里：用 cfg 隔离，
    // 否则非 Windows 目标上 build script 会因 unresolved crate 直接失败。
    #[cfg(target_os = "windows")]
    {
        let icon = std::path::Path::new("../desktop-tauri/src-tauri/icons/icon.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        let icon_path = icon.to_string_lossy().into_owned();
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(&icon_path);
        if let Err(error) = resource.compile() {
            panic!("embed Windows icon failed: {error}");
        }
    }
}
