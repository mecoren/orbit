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

/// 品牌图原始字节（托盘图标解码用）。
pub const APP_ICON_BYTES: &[u8] = include_bytes!("../../desktop-tauri/public/app-icon.png");

/// 品牌 `.ico` 原始字节（Windows AUMID `IconUri` 用；任务栏/开始菜单要求 .ico）。
pub const APP_ICON_ICO_BYTES: &[u8] =
    include_bytes!("../../desktop-tauri/src-tauri/icons/icon.ico");

pub struct OrbitAssets;

impl AssetSource for OrbitAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_ICON {
            return Ok(Some(Cow::Borrowed(APP_ICON_BYTES)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if path.starts_with("orbit") {
            return Ok(vec![APP_ICON.into()]);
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
