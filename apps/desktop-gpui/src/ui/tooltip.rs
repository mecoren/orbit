//! 系统提示浮层：Argus `widgets::tooltip` 口径。
//!
//! 12px 系统提示字体、行高 4/3、`tip` 底 + 1px `stroke`、圆角 4、
//! 内边距 6/4、500ms 悬停延迟、无投影（库默认投影由样式覆盖关闭）。

use std::time::Duration;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

/// 悬停多久后出现（Argus 菜单/表格一致 500ms）。
pub fn delay() -> Duration {
    Duration::from_millis(500)
}

/// 统一规格的提示浮层。
pub fn tooltip(palette: &Palette, text: impl Into<SharedString>) -> Tooltip {
    Tooltip::new(text.into())
        .font(theme::fonts::tooltip_font())
        .text_size(px(12.))
        .line_height(relative(4. / 3.))
        .bg(palette.tip)
        .border_color(palette.stroke)
        .rounded(px(theme::RADIUS))
        .py(px(4.))
        .px(px(6.))
}
