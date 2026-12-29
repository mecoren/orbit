//! 加载指示器：澎湃 OS（HyperOS / Miuix `InfiniteProgressIndicator`）同款
//! 「静止细环 + 环内绕行实心点」，与移动端 `orbit_spinner.dart` 同源。
//!
//! 几何（全部按边长 `size` 比例推导，任意尺寸观感一致）：
//! - 描边宽 = 边长 × 8%，环半径 = (边长 − 描边) / 2；
//! - 绕行点半径 = 边长 × 10%，点心轨道半径 = 环半径 − 2 × 点半径（同 miuix painter）；
//! - 点自 3 点方向起顺时针匀速绕行，一圈固定 800ms、线性无缓动；减少动效时只画首帧。
//!
//! 为什么不用 SVG `arc_to`：lyon 的 SVG 弧在终点距离超过 `2r` 时会按规范把半径
//! 放大到半弦长——旧实现拼弧时漏加圆心，14px 转圈因此被放大成覆盖窗口的巨型蓝盘。
//! 这里所有圆都用四段三次贝塞尔在 canvas 内闭合绘制，坐标由 `bounds` 显式推导，
//! 天然收在 `size × size` 占位内。

use std::cell::Cell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

/// 环描边宽 / 边长（Miuix 默认 0.1，本仓取 0.08 对齐移动端 `OrbitSpinner`）。
pub const STROKE_RATIO: f32 = 0.08;
/// 绕行点半径 / 边长（Miuix 默认 2/20 = 0.10）。
pub const DOT_RATIO: f32 = 0.10;
/// 绕行一圈周期（HyperOS InfiniteProgressIndicator 固定 800ms）。
pub const PERIOD_MS: u64 = 800;
/// 三次贝塞尔逼近整圆的控制点比例：k = 4/3 · tan(π/8)。
const CIRCLE_KAPPA: f32 = 0.552_284_8;

/// 指示器几何（全部由边长按比例推导，不写裸像素）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinnerMetrics {
    /// 环描边宽。
    pub stroke: f32,
    /// 环中心线半径。
    pub ring: f32,
    /// 绕行点半径。
    pub dot: f32,
    /// 绕行点圆心轨道半径。
    pub orbit: f32,
}

/// 边长 → 几何；极小 / 非法尺寸钳到 0，不产生负半径。
pub fn metrics(size: f32) -> SpinnerMetrics {
    let side = if size.is_finite() { size.max(0.) } else { 0. };
    let stroke = side * STROKE_RATIO;
    let ring = ((side - stroke) / 2.).max(0.);
    let dot = side * DOT_RATIO;
    let orbit = (ring - 2. * dot).max(0.);
    SpinnerMetrics {
        stroke,
        ring,
        dot,
        orbit,
    }
}

/// 进度（0..1）→ 绕行点圆心相对指示器中心的偏移（y 向下，屏幕顺时针，3 点方向起）。
pub fn dot_offset(size: f32, progress: f32) -> (f32, f32) {
    let orbit = metrics(size).orbit;
    let turns = if progress.is_finite() { progress } else { 0. };
    let angle = turns * TAU;
    (orbit * angle.cos(), orbit * angle.sin())
}

/// 加载指示器（尺寸按调用方；颜色取主题强调色）。
pub fn spinner(palette: &Palette, size: f32) -> AnyElement {
    spinner_colored(palette.accent, size)
}

/// 指定前景色的加载指示器：主题色实心按钮 / 深底遮罩内传前景色，避免与底色撞色。
pub fn spinner_colored(color: Hsla, size: f32) -> AnyElement {
    let progress = Rc::new(Cell::new(0f32));
    let paint_progress = progress.clone();
    let motion = !crate::theme::reduced_motion();
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let side = f32::from(bounds.size.width)
                .min(f32::from(bounds.size.height))
                .min(size);
            if side <= 0. {
                return;
            }
            let m = metrics(side);
            let center = bounds.center();
            // 静止细环：只作轨道，不画进度弧（有确定进度语义的场景继续用进度条）。
            if m.ring > 0.
                && m.stroke > 0.
                && let Some(path) = circle_path(center, m.ring, Some(m.stroke))
            {
                window.paint_path(path, color);
            }
            if m.dot <= 0. {
                return;
            }
            let turns = if motion { paint_progress.get() } else { 0. };
            let (ox, oy) = dot_offset(side, turns);
            let dot_center = point(center.x + px(ox), center.y + px(oy));
            if let Some(path) = circle_path(dot_center, m.dot, None) {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(size))
    .with_animation(
        "spinner-orbit",
        Animation::new(Duration::from_millis(PERIOD_MS)).repeat_synced(),
        move |element, delta| {
            progress.set(delta);
            element
        },
    )
    .into_any_element()
}

/// 圆路径：四段三次贝塞尔闭合（径向误差 < 0.03% 半径）；`stroke` 给出时按描边
/// 展开成环，否则返回可填充实心圆。坐标全部以 `center` 显式相加，不依赖 SVG 弧换算。
fn circle_path(center: Point<Pixels>, radius: f32, stroke: Option<f32>) -> Option<Path> {
    if radius <= 0. || !radius.is_finite() {
        return None;
    }
    let k = radius * CIRCLE_KAPPA;
    let cx = f32::from(center.x);
    let cy = f32::from(center.y);
    let at = |x: f32, y: f32| point(px(x), px(y));
    let mut builder = match stroke {
        Some(width) if width > 0. => PathBuilder::stroke(px(width)),
        _ => PathBuilder::fill(),
    };
    builder.move_to(at(cx + radius, cy));
    builder.cubic_bezier_to(
        at(cx, cy + radius),
        at(cx + radius, cy + k),
        at(cx + k, cy + radius),
    );
    builder.cubic_bezier_to(
        at(cx - radius, cy),
        at(cx - k, cy + radius),
        at(cx - radius, cy + k),
    );
    builder.cubic_bezier_to(
        at(cx, cy - radius),
        at(cx - radius, cy - k),
        at(cx - k, cy - radius),
    );
    builder.cubic_bezier_to(
        at(cx + radius, cy),
        at(cx + k, cy - radius),
        at(cx + radius, cy - k),
    );
    builder.close();
    builder.build().ok()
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
