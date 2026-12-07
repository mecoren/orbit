//! 忙态转圈：Argus `widgets.rs::spinner` 的同语义实现。
//!
//! lucide `loader-circle` 是一段弧；用 800ms 线性旋转播放（repeat 一圈复位，
//! 视觉无缝）。减少动效时 GPUI 直接渲染起始帧，弧保持静止。

use std::time::Duration;

use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

/// 忙态转圈（尺寸按调用方；颜色取主题强调色）。
pub fn spinner(palette: &Palette, size: f32) -> AnyElement {
    Icon::empty()
        .path("icons/loader-circle.svg")
        .size(px(size))
        .text_color(palette.accent)
        .with_animation(
            "spinner-rotate",
            Animation::new(Duration::from_millis(800)).repeat(),
            |icon, progress| {
                icon.transform(Transformation::rotate(radians(
                    progress * std::f32::consts::TAU,
                )))
            },
        )
        .into_any_element()
}

/// 转圈 + 文案（放进已有居中/占位行里用，不另设高度）。
pub fn spinner_text(palette: &Palette, label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(spinner(palette, 14.))
        .child(label.into())
}

/// 加载态行：转圈 + 文案（统计/设置/详情等占位统一口径）。
pub fn loading_row(palette: &Palette, label: impl Into<SharedString>, height: f32) -> Div {
    div()
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .text_size(crate::theme::font(crate::ui::tokens::FONT_XS))
        .text_color(palette.muted)
        .child(spinner(palette, 14.))
        .child(label.into())
}
