//! 内嵌资产：GPUI Kit 的 Lucide 图标集 + orbit 品牌图。
//!
//! GPUI 的 `AssetSource` 只有单一来源，这里把品牌 PNG 叠加在
//! `gpui_kit::assets::AllAssets`（1830 个 lucide SVG）之前。
//! 品牌图与 Tauri 壳同源：`apps/desktop-tauri/public/app-icon.png`（256×256）。

use std::borrow::Cow;

use anyhow::Result;
use gpui_kit::AssetSource;
use gpui_kit::SharedString;

/// 品牌图在资产命名空间中的路径。
pub const APP_ICON: &str = "orbit/app-icon.png";

/// 窗控图标路径（Arke 同款 16 视窗细描边；`currentColor` 随按钮文字色切换）。
pub const WIN_MIN: &str = "orbit/win-min.svg";
pub const WIN_MAX: &str = "orbit/win-max.svg";
pub const WIN_RESTORE: &str = "orbit/win-restore.svg";
pub const WIN_CLOSE: &str = "orbit/win-close.svg";

/// 品牌图原始字节（托盘图标解码用）。
pub const APP_ICON_BYTES: &[u8] = include_bytes!("../../desktop-tauri/public/app-icon.png");

/// 品牌 `.ico` 原始字节（Windows AUMID `IconUri` 用；任务栏/开始菜单要求 .ico）。
pub const APP_ICON_ICO_BYTES: &[u8] =
    include_bytes!("../../desktop-tauri/src-tauri/icons/icon.ico");

// 窗控图标按 Arke `assets/icons/win-*.svg` 几何内嵌（stroke 1.3，16×16 视窗）；
// 改 `stroke="black"` 为 `currentColor`，GPUI 才能按按钮文字色渲染。
const WIN_MIN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h8"/></svg>"#;
const WIN_MAX_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="8" height="8" rx="2"/></svg>"#;
const WIN_RESTORE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5.5" width="7" height="7" rx="1.8"/><path d="M6 3.5h4.5a2 2 0 0 1 2 2V10"/></svg>"#;
const WIN_CLOSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/></svg>"#;

pub struct OrbitAssets;

impl AssetSource for OrbitAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes = match path {
            APP_ICON => Some(APP_ICON_BYTES),
            WIN_MIN => Some(WIN_MIN_SVG),
            WIN_MAX => Some(WIN_MAX_SVG),
            WIN_RESTORE => Some(WIN_RESTORE_SVG),
            WIN_CLOSE => Some(WIN_CLOSE_SVG),
            _ => None,
        };
        if let Some(bytes) = bytes {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if path.starts_with("orbit") {
            return Ok(vec![
                APP_ICON.into(),
                WIN_MIN.into(),
                WIN_MAX.into(),
                WIN_RESTORE.into(),
                WIN_CLOSE.into(),
            ]);
        }
        gpui_kit::assets::AllAssets.list(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_icon_is_embedded() {
        let bytes = OrbitAssets.load(APP_ICON).unwrap().unwrap();
        assert!(bytes.len() > 1024, "app-icon.png should not be empty");
        assert_eq!(&bytes[1..4], b"PNG");
    }

    #[test]
    fn lucide_icons_still_resolve() {
        let bytes = OrbitAssets.load("icons/list-todo.svg").unwrap().unwrap();
        assert!(bytes.starts_with(b"<svg"));
    }
}
