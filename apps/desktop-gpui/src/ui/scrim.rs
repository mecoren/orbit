//! 对话框共享遮罩：Argus `dialogs/scrim.rs` 的 1:1 移植。
//!
//! 口径：
//! - 单条 167ms 线性双向时钟，所有根级对话框共用；关闭时从**当前不透明度**
//!   反向续播（同一速度），入场未播完就关闭不会跳回满不透明；
//! - 最后一个面板移除后遮罩继续画完剩余尾巴（本层常驻，不随面板卸载）；
//! - Mica + 合成层窗口走 `Window::paint_fading_overlay`（低透明度卡片底在
//!   淡变期间不重混），普通窗口画 div；
//! - 减少动效时只保留面板存续期间的固定暗度，不做淡变。

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui_kit::gpui::OverlayFade;
use gpui_kit::prelude::*;
use gpui_kit::*;

const SCRIM_FADE: Duration = Duration::from_millis(167);

/// 遮罩淡变时钟：面板存续 + 一条可反向的线性 ramp。
#[derive(Default)]
pub struct ScrimState {
    /// 任一面板仍在（含退场窗内）。
    panel: Cell<bool>,
    ramp: Cell<Option<OverlayFade>>,
}

impl ScrimState {
    /// 有新面板出现：从当前不透明度向 1 续播。返回是否新起了一条 ramp。
    pub fn show(&self, now: Instant) -> bool {
        self.panel.set(true);
        self.target(now, true)
    }

    /// 面板开始退场：从当前不透明度向 0 续播。
    pub fn start_exit(&self, now: Instant) {
        self.target(now, false);
    }

    /// 最后一个面板已移除；`immediate` 时直接归零（卸载/销毁路径）。
    pub fn remove_panel(&self, now: Instant, immediate: bool) {
        self.panel.set(false);
        if immediate {
            self.ramp.set(None);
        } else {
            self.start_exit(now);
        }
    }

    fn target(&self, now: Instant, showing: bool) -> bool {
        if self.ramp.get().is_some_and(|ramp| ramp.showing) == showing {
            return false;
        }
        let (level, _) = self.sample(now, true);
        self.ramp.set(Some(OverlayFade::from_level(
            now, SCRIM_FADE, showing, level,
        )));
        true
    }

    /// 当前不透明度（0..=1）与是否仍在动。`fade = false` 时按面板存续取 0/1。
    pub fn sample(&self, now: Instant, fade: bool) -> (f32, bool) {
        if !fade {
            return (f32::from(self.panel.get()), false);
        }
        self.ramp.get().map_or((0., false), |ramp| ramp.sample(now))
    }

    /// 当前 ramp（合成层重放需要原始时钟）。
    pub fn ramp(&self) -> Option<OverlayFade> {
        self.ramp.get()
    }
}

/// 渲染共享遮罩层（根级常驻；位于页面之上、对话框之下）。
///
/// 使用方每帧先按「有面板 / 全部退场 / 无面板」调 `show` / `start_exit` /
/// `remove_panel`，本函数只负责采样与绘制。
pub fn scrim_layer(
    state: &ScrimState,
    palette: &crate::theme::Palette,
    window: &mut Window,
) -> AnyElement {
    let mica = crate::theme::backdrop_enabled();
    let separate = mica && window.supports_composition_overlay();
    // Argus：Mica 单表面窗口不做淡变（低透明度层会随遮罩一起重混）。
    let fade = !crate::theme::reduced_motion() && (!mica || separate);
    let now = Instant::now();
    let (level, moving) = state.sample(now, fade);
    let color = palette.scrim;
    let ramp = state.ramp();
    let native_exit = separate
        && fade
        && ramp.is_some_and(|ramp| !ramp.showing)
        && window.composition_overlay_visible();
    if moving || native_exit {
        window.request_animation_frame();
    }
    if mica
        && (moving || level > 0. || native_exit)
        && let Some(mut ramp) = ramp
    {
        // 固定暗度也要留下可见值：动效/合成层在面板存续期间被打开时从满格接管。
        if !fade {
            ramp.showing = true;
            ramp.duration = Duration::ZERO;
        }
        return canvas(
            |_, _, _| {},
            move |bounds, _, window, _| window.paint_fading_overlay(bounds, color, ramp),
        )
        .absolute()
        .inset_0()
        .size_full()
        .into_any_element();
    }
    div()
        .absolute()
        .inset_0()
        .when(level > 0., |layer| {
            layer.bg(color.opacity(level))
        })
        .into_any_element()
}
