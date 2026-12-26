//! 加载骨架原语：呼吸脉动块（减弱动效下为静态占位，读屏报「加载中」）。
//!
//! 用 `pulse` 包住一组静态 `block`，整个占位区只挂一条循环动画，
//! 避免每个骨架块各起一条 `with_animation`（加载期间逐帧动画数量线性增长）。

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{Palette, reduced_motion};
use crate::ui::motion;
use crate::ui::tokens::SPACE_XS;

/// 单个静态骨架块（宽/高由调用方按布局 token 给出）。
pub fn block(palette: &Palette, width: f32, height: f32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .rounded(px(crate::theme::radius_control()))
        .bg(palette.control)
}

/// 细条骨架（标题/说明行占位；更小圆角）。
pub fn line(palette: &Palette, width: f32, height: f32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .rounded(px(SPACE_XS))
        .bg(palette.control)
}

/// 给一组骨架块统一挂呼吸脉动（读屏标「加载中」；减弱动效静态占位）。
pub fn pulse(id: impl Into<SharedString>, content: impl IntoElement) -> AnyElement {
    let id: SharedString = id.into();
    let base = div()
        .id(ElementId::Name(format!("skeleton-wrap-{id}").into()))
        .aria_label("加载中")
        .child(content);
    if reduced_motion() {
        return base.into_any_element();
    }
    base.with_animation(
        ElementId::Name(format!("skeleton-{id}").into()),
        Animation::new(Duration::from_millis(motion::SKELETON_PULSE_MS)).repeat(),
        move |element, delta| element.opacity(motion::skeleton_opacity(delta)),
    )
    .into_any_element()
}
