//! 窗口位置/尺寸持久化。
//!
//! Tauri 壳用 `tauri-plugin-window-state` 把窗口状态写到
//! `<app_data_dir>/.window-state.json`；GPUI 壳从同一 app_data_dir 读取
//! `<app_data_dir>/gpui/window.json`，避免两壳状态互相覆盖。
//!
//! 布局：`x/y/width/height` 为逻辑像素（GPUI `Bounds` 本身是逻辑像素），
//! `maximized` 记录最大化状态。保存采用临时文件 + rename 的原子写。

use std::path::PathBuf;

use gpui_kit::{Bounds, Window, WindowBounds, px, size};
use serde::{Deserialize, Serialize};

/// 持久化的窗口状态。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl WindowState {
    /// 从窗口当前状态抓取。
    pub fn capture(window: &Window) -> Self {
        let bounds = window.bounds();
        WindowState {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
            maximized: matches!(window.window_bounds(), WindowBounds::Maximized(_))
                || window.is_maximized(),
        }
    }

    /// 还原成 GPUI 的窗口边界；尺寸小于最小窗口或原点是「最小化哨兵」
    /// （Windows 把最小化窗口放到 -32000）时忽略。
    pub fn to_window_bounds(self) -> Option<WindowBounds> {
        if self.width < 600. || self.height < 400. {
            return None;
        }
        if self.x <= -30_000. || self.y <= -30_000. {
            return None;
        }
        let bounds = Bounds {
            origin: gpui_kit::point(px(self.x), px(self.y)),
            size: size(px(self.width), px(self.height)),
        };
        Some(if self.maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        })
    }

    /// 是否值得落盘：最小化/收起时的 bounds 不是用户真实位置，
    /// 落盘会把下次启动带到 -32000。
    pub fn is_plausible(&self) -> bool {
        self.x > -30_000. && self.y > -30_000. && self.width >= 600. && self.height >= 400.
    }

    /// 把恢复的尺寸钳进某个显示区（逻辑像素）。屏幕比存档小时按屏幕收缩，
    /// 并把原点拉回可见范围——否则 175% DPI 的 1234 物理高屏幕会恢复出
    /// 1243 高的窗口，标题栏与底边都在屏外。
    ///
    /// `display` 为 `(x, y, width, height)` 的逻辑像素可见区。
    pub fn clamp_to(self, display: (f32, f32, f32, f32)) -> Self {
        let (dx, dy, dw, dh) = display;
        let width = self.width.min(dw).max(600.);
        let height = self.height.min(dh).max(400.);
        let max_x = (dx + dw - width).max(dx);
        let max_y = (dy + dh - height).max(dy);
        WindowState {
            x: self.x.clamp(dx, max_x),
            y: self.y.clamp(dy, max_y),
            width,
            height,
            maximized: self.maximized,
        }
    }
}

fn state_path() -> PathBuf {
    crate::service::resolve_data_dir()
        .join("gpui")
        .join("window.json")
}

/// 读取上次保存的窗口状态；文件缺失/损坏时返回 `None`。
pub fn load() -> Option<WindowState> {
    let path = state_path();
    let raw = std::fs::read_to_string(&path).ok()?;
    match serde_json::from_str::<WindowState>(&raw) {
        Ok(state) => Some(state),
        Err(error) => {
            log::warn!("window_state: ignore corrupt {}: {error}", path.display());
            None
        }
    }
}

/// 原子写入窗口状态（失败只记日志，不影响主流程）。
pub fn save(state: WindowState) {
    let path = state_path();
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let Ok(json) = serde_json::to_string_pretty(&state) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok()
        && let Err(error) = std::fs::rename(&tmp, &path)
    {
        log::warn!("window_state: rename failed: {error}");
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_small_bounds_are_rejected() {
        let state = WindowState {
            x: 0.,
            y: 0.,
            width: 100.,
            height: 100.,
            maximized: false,
        };
        assert!(state.to_window_bounds().is_none());
    }

    #[test]
    fn valid_bounds_round_trip() {
        let state = WindowState {
            x: 12.,
            y: 34.,
            width: 1280.,
            height: 832.,
            maximized: false,
        };
        let bounds = state.to_window_bounds().expect("valid bounds");
        match bounds {
            WindowBounds::Windowed(bounds) => {
                assert_eq!(bounds.origin.x.0, 12.);
                assert_eq!(bounds.size.width.0, 1280.);
            }
            _ => panic!("expected windowed bounds"),
        }
    }

    #[test]
    fn serde_round_trip() {
        let state = WindowState {
            x: 1.,
            y: 2.,
            width: 1280.,
            height: 832.,
            maximized: true,
        };
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(serde_json::from_str::<WindowState>(&json).unwrap(), state);
    }

    #[test]
    fn clamp_shrinks_to_smaller_display() {
        // 175% DPI 实测反例：存档 1186×1243，屏幕可见区只有 1254×705。
        let state = WindowState {
            x: 24.,
            y: 17.,
            width: 1186.,
            height: 1243.,
            maximized: false,
        };
        let clamped = state.clamp_to((0., 0., 1254., 705.));
        assert_eq!(clamped.width, 1186.);
        assert_eq!(clamped.height, 705.);
        assert_eq!(clamped.y, 0.);
    }

    #[test]
    fn clamp_pulls_offscreen_origin_back() {
        let state = WindowState {
            x: 2000.,
            y: 900.,
            width: 1280.,
            height: 832.,
            maximized: false,
        };
        let clamped = state.clamp_to((0., 0., 1254., 705.));
        assert!(clamped.x >= 0. && clamped.x + clamped.width <= 1254.);
        assert!(clamped.y >= 0. && clamped.y + clamped.height <= 705.);
    }

    #[test]
    fn clamp_keeps_smaller_window_untouched() {
        let state = WindowState {
            x: 100.,
            y: 50.,
            width: 900.,
            height: 600.,
            maximized: false,
        };
        assert_eq!(state.clamp_to((0., 0., 1254., 705.)), state);
    }
}
