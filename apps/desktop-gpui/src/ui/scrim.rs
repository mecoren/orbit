//! 对话框共享遮罩：Argus `dialogs/scrim.rs` 的移植。
//!
//! 口径：
//! - 单条 167ms 线性双向时钟，所有根级对话框共用；关闭时从**当前不透明度**
//!   反向续播（同一速度），入场未播完就关闭不会跳回满不透明；
//! - 最后一个面板移除后遮罩继续画完剩余尾巴（本层常驻，不随面板卸载）；
//! - 减少动效时只保留面板存续期间的固定暗度，不做淡变；
//! - GPUI Kit 1.0 起后端换成官方 GPUI，vendor 的合成层
//!   （`paint_fading_overlay` / `supports_composition_overlay`）退出构建链；
//!   这里统一画 div 遮罩，Mica 窗口同样走 167ms 双向淡变（Argus 在
//!   Windows 11 默认合成层下的观感），不再按 Mica 硬切。

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::*;

/// 遮罩淡变时长（毫秒，Argus 单条 167ms 线性双向）；二级模态遮罩同速淡入。
pub const FADE_MS: u64 = 167;
const SCRIM_FADE: Duration = Duration::from_millis(167);

/// 线性淡变 ramp：vendor `OverlayFade` 的最小等价物。
#[derive(Clone, Copy)]
pub struct FadeRamp {
    start: Instant,
    duration: Duration,
    from: f32,
    to: f32,
}

impl FadeRamp {
    /// 从当前不透明度向目标续播：时长按剩余距离缩放，保证往返速度一致
    /// （vendor `OverlayFade::from_level` 同口径）。
    fn from_level(now: Instant, duration: Duration, showing: bool, level: f32) -> Self {
        let to = f32::from(showing);
        Self {
            start: now,
            duration: duration.mul_f32((to - level).abs()),
            from: level,
            to,
        }
    }

    fn sample(&self, now: Instant) -> (f32, bool) {
        if self.duration.is_zero() {
            return (self.to, false);
        }
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32();
        let t = (elapsed / self.duration.as_secs_f32()).clamp(0., 1.);
        (self.from + (self.to - self.from) * t, t < 1.)
    }
}

/// 遮罩淡变时钟：面板存续 + 一条可反向的线性 ramp。
#[derive(Default)]
pub struct ScrimState {
    /// 任一面板仍在（含退场窗内）。
    panel: Cell<bool>,
    ramp: Cell<Option<FadeRamp>>,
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
        if self
            .ramp
            .get()
            .is_some_and(|ramp| ramp.to == f32::from(showing))
        {
            return false;
        }
        let (level, _) = self.sample(now, true);
        self.ramp
            .set(Some(FadeRamp::from_level(now, SCRIM_FADE, showing, level)));
        true
    }

    /// 当前不透明度（0..=1）与是否仍在动。`fade = false` 时按面板存续取 0/1。
    pub fn sample(&self, now: Instant, fade: bool) -> (f32, bool) {
        if !fade {
            return (f32::from(self.panel.get()), false);
        }
        self.ramp.get().map_or((0., false), |ramp| ramp.sample(now))
    }

    /// 当前 ramp（测试与诊断需要）。
    pub fn ramp(&self) -> Option<FadeRamp> {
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
    let fade = !crate::theme::reduced_motion();
    let now = Instant::now();
    let (level, moving) = state.sample(now, fade);
    if moving {
        window.request_animation_frame();
    }
    div()
        .absolute()
        .inset_0()
        .when(level > 0., |layer| layer.bg(palette.scrim.opacity(level)))
        .into_any_element()
}
