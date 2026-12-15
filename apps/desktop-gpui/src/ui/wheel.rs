//! 滚轮步进累积器（Tauri `features/todo/shared/wheel-nav.ts` 同口径）。
//!
//! 日历月/周/年视图共用一套语义，纯数据便于 `pure_logic` 注入 `Instant` 断言：
//! - **24px 阈值**：鼠标一刻度（约 100px）必触发；触控板慢滑攒几次才翻档；
//! - **单次位移只吐一步**：超大位移的余量留在累积器里，由后续事件/节流拆步；
//! - **换向清零**：余量与本次位移反号时先清零再累积，避免来回滚方向错乱；
//! - **150ms 前后沿节流**：冷却期外立即翻档（单击无延迟），冷却期内累积，
//!   期满一次性触发合计（快速连滑不丢档）。
//!
//! 单位折算与 Tauri `wheelDeltaPx` 一致：行模式 ×16；页模式（官方 GPUI
//! `ScrollDelta` 无 Pages 变体，由 `smooth_scroll::is_page_scroll` 识别
//! `WHEEL_PAGESCROLL` 超大行增量）按一屏 320px 估算，保证「滚一页 = 翻一档」。

use std::time::{Duration, Instant};

/// 累积满多少 px 翻一档。
pub const STEP_THRESHOLD_PX: f32 = 24.;
/// 翻档后的冷却时长（防一次手势连翻）。
pub const STEP_COOLDOWN: Duration = Duration::from_millis(150);
/// 行模式折算：Firefox 行增量按 16px/行（与 Tauri 同值）。
const LINE_PX: f32 = 16.;
/// 页模式折算：一屏滚轮按 320px 记，跨过阈值即一步。
const PAGE_PX: f32 = 320.;

/// 单次位移的原始单位（调用方从 `ScrollDelta` 映射，保持本模块不依赖 GPUI）。
#[derive(Debug, Clone, Copy)]
pub enum DeltaUnit {
    Pixels,
    Lines,
    Pages,
}

/// 原始位移 → 主轴像素（纵轴优先，纵轴为 0 时取横轴；与 Tauri 同）。
pub fn delta_px(unit: DeltaUnit, x: f32, y: f32) -> f32 {
    let raw = if y != 0. { y } else { x };
    match unit {
        DeltaUnit::Pixels => raw,
        DeltaUnit::Lines => raw * LINE_PX,
        DeltaUnit::Pages => raw * PAGE_PX,
    }
}

/// 纯累积：返回（是否触发, 方向, 余量）。单次位移最多一步。
pub fn consume(acc: f32, delta: f32, threshold: f32) -> (bool, i32, f32) {
    let base = if acc * delta < 0. { 0. } else { acc };
    let next = base + delta;
    if next.abs() < threshold {
        return (false, 0, next);
    }
    let dir = if next > 0. { 1 } else { -1 };
    (true, dir, next - dir as f32 * threshold)
}

/// 一次输入的结局。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 立即翻 `n` 档（n 可为负；0 表示无动作）。
    Step(i32),
    /// 冷却期内已累积，`after` 后由调用方 `flush`。
    Deferred(Duration),
}

/// 滚轮步进状态机（每个滚动容器一个实例）。
#[derive(Default)]
pub struct WheelPager {
    acc: f32,
    pending: i32,
    last_flush: Option<Instant>,
}

impl WheelPager {
    /// 并入一次位移（像素），返回立即步数或需要延迟的剩余冷却。
    pub fn input(&mut self, delta_px: f32, now: Instant) -> Outcome {
        let (fire, dir, rest) = consume(self.acc, delta_px, STEP_THRESHOLD_PX);
        self.acc = rest;
        if !fire {
            return Outcome::Step(0);
        }
        self.pending += dir;
        let elapsed = self
            .last_flush
            .map(|last| now.saturating_duration_since(last))
            .unwrap_or(STEP_COOLDOWN);
        if elapsed >= STEP_COOLDOWN {
            let steps = std::mem::take(&mut self.pending);
            self.last_flush = Some(now);
            Outcome::Step(steps)
        } else {
            Outcome::Deferred(STEP_COOLDOWN - elapsed)
        }
    }

    /// 冷却期满取走累积步数（前沿已取走时返回 0）。
    pub fn flush(&mut self, now: Instant) -> i32 {
        let steps = std::mem::take(&mut self.pending);
        if steps != 0 {
            self.last_flush = Some(now);
        }
        steps
    }
}
