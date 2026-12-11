//! 忙态转圈：Argus `widgets.rs::spinner` 的同语义实现。
//!
//! Argus 画「22% 淡色整圈轨道 + 90° 强调弧」并按 800ms 线性旋转；此前用
//! lucide `loader-circle`（约 292° 弧、无轨道）整体自转，观感不同。这里用
//! 两条环形路径（annulus）自绘：轨道 `accent@22%`，弧 `accent`，旋转角由
//! `with_animation` 逐帧写入 Cell 后重绘。减少动效时只渲染起始帧。

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

/// 忙态转圈（尺寸按调用方；颜色取主题强调色）。
pub fn spinner(palette: &Palette, size: f32) -> AnyElement {
    let accent = palette.accent;
    // Argus widgets.rs 1139：描边 = size/8（下限 1.5）。
    let stroke = (size / 8.).max(1.5);
    let progress = Rc::new(Cell::new(0f32));
    let paint_progress = progress.clone();
    let motion = !crate::theme::reduced_motion();
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let center = bounds.center();
            let radius =
                (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) - stroke) / 2.;
            if radius <= 0. {
                return;
            }
            if let Some(path) = ring_path(center, radius, stroke, 0., TAU) {
                window.paint_path(path, accent.opacity(0.22));
            }
            let spin = if motion {
                paint_progress.get() * TAU
            } else {
                0.
            };
            if let Some(path) = ring_path(
                center,
                radius,
                stroke,
                spin - FRAC_PI_2,
                spin - FRAC_PI_2 + FRAC_PI_2,
            ) {
                window.paint_path(path, accent);
            }
        },
    )
    .size(px(size))
    .with_animation(
        "spinner-rotate",
        Animation::new(Duration::from_millis(800)).repeat(),
        move |element, delta| {
            progress.set(delta);
            element
        },
    )
    .into_any_element()
}

/// 环形扇段（外圈正向、内圈反向形成中空）；`from..to` 用弧度，正方向为顺时针。
fn ring_path(center: Point<Pixels>, radius: f32, stroke: f32, from: f32, to: f32) -> Option<Path> {
    let outer = radius + stroke / 2.;
    let inner = (radius - stroke / 2.).max(0.);
    let at = |r: f32, angle: f32| {
        point(
            center.x + px(r * angle.cos()),
            center.y + px(r * angle.sin()),
        )
    };
    let mut builder = PathBuilder::default();
    builder.move_to(at(outer, from));
    arc_segments(&mut builder, outer, from, to, true);
    builder.line_to(at(inner, to));
    arc_segments(&mut builder, inner, from, to, false);
    builder.close();
    builder.build().ok()
}

/// 用 ≤180° 的 SVG 弧逼近一整段（lyon 的单次 arc_to 不跨半圈）。
fn arc_segments(builder: &mut PathBuilder, radius: f32, from: f32, to: f32, forward: bool) {
    let delta = to - from;
    let steps = (delta.abs() / PI).ceil().max(1.) as usize;
    for step in 1..=steps {
        let angle = from + delta * step as f32 / steps as f32;
        let at = point(px(radius * angle.cos()), px(radius * angle.sin()));
        builder.arc_to(point(px(radius), px(radius)), px(0.), false, forward, at);
    }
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
