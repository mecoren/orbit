//! 滚轮平滑滑行：Argus `frontend/...` 所依赖的 vendor `smooth_scroll` 口径在
//! 应用层的等价实现（官方 GPUI 0.3.0 不含滚轮滑行与 `ScrollDelta::Pages`）。
//!
//! 口径与 Argus / Chromium 一致：
//! - 一行 = 100/3 逻辑像素（默认 3 行约 100px）；
//! - 段时长随距离从 200ms（≤120px）线性降到 100ms（≥480px），最少 6 帧、最多 12 帧；
//! - 三次贝塞尔 `(0.42, 0.42*slope, 0.58, 1)`；同向续拨继承速度并延长目标；
//!   反向先从上一帧绘制位置起步；
//! - 精确像素增量（触控板）与程序设置偏移不经过本模块，由 GPUI 原生处理；
//! - 减少动效时调用方直接落位，不进入滑行。
//!
//! 纯函数（`segment` / `ease` / `step_base` / `slope_for` / `clamp_pair`）由
//! `pure_logic` 断言；状态表按滚动容器 key 存放，`wheel_glide` 的 prepaint
//! 逐帧调用 [`advance`] 并请求下一动画帧。

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use gpui_kit::*;

/// Chromium 的每行像素（默认三行一格 = 100px）。
pub const PIXELS_PER_LINE: f32 = 100. / 3.;

/// 保持三次贝塞尔单调的最高初始斜率（0.42 * slope <= 1）。
const MAX_SLOPE: f32 = 1. / 0.42;

/// 水平滚轮使用独立的滑行槽（与垂直槽同源但互不干扰）。
const HORIZONTAL_SLOT: u64 = 0x9e37_79b9_7f4a_7c15;

/// Windows `SPI_GETWHEELSCROLLLINES` 选择「一屏」时返回的哨兵值；官方
/// gpui_platform_windows 0.3.0 直接拿它乘滚轮刻数，产生约 ±4.29e9 的“行数”。
const WHEEL_PAGESCROLL: f32 = 4_294_967_295.;
/// 超过该量级的行增量按整页滚轮处理（正常滚轮一至数十行，触控板走 Pixels）。
const PAGE_SCROLL_THRESHOLD: f32 = 1_000_000.;

/// 是否为系统「一次滚一屏」产生的超大行增量（Argus vendor `ScrollDelta::Pages` 的等价判定）。
pub fn is_page_scroll(lines: Point<f32>) -> bool {
    lines.x.abs().max(lines.y.abs()) > PAGE_SCROLL_THRESHOLD
}

/// 一屏滚轮每格的像素位移：87.5% 可视范围（Chromium `kMinFractionToStepWhenPaging`）。
/// 返回 `(dx, dy)`；非整页事件返回 `None`。
pub fn page_delta(lines: Point<f32>, visible: Point<f32>) -> Option<(f32, f32)> {
    if !is_page_scroll(lines) {
        return None;
    }
    let notches = |value: f32, extent: f32| {
        if value == 0. || extent <= 0. {
            0.
        } else {
            let count = (value.abs() / WHEEL_PAGESCROLL).max(1.);
            count * 0.875 * extent * value.signum()
        }
    };
    Some((notches(lines.x, visible.x), notches(lines.y, visible.y)))
}

/// 每个逻辑滚动容器的稳定 key（FNV-1a 64）。
pub fn glide_key(name: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in name.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 水平槽 key。
pub fn horizontal_key(key: u64) -> u64 {
    key ^ HORIZONTAL_SLOT
}

/// 给弹层等可重复实例按代次生成独立 key，避免上一实例残留的滑行命中新偏移。
pub fn seeded_key(name: &str, seed: u64) -> u64 {
    glide_key(name) ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// 距离（px）对应的滑行段时长（秒）；Argus `smooth_scroll::segment`。
pub fn segment(distance: f32) -> f32 {
    const RAMP_START: f32 = 120.;
    const RAMP_END: f32 = 480.;
    const MIN_FRAMES: f32 = 6.;
    const MAX_FRAMES: f32 = 12.;
    let slope = (MIN_FRAMES - MAX_FRAMES) / (RAMP_END - RAMP_START);
    let frames = (MAX_FRAMES + (distance.abs() - RAMP_START) * slope).clamp(MIN_FRAMES, MAX_FRAMES);
    frames / 60.
}

/// 位移的主轴分量（保留符号）；Argus `major`。
pub fn major(dx: f32, dy: f32) -> f32 {
    if dx.abs() > dy.abs() { dx } else { dy }
}

/// `cubic-bezier(0.42, 0.42*slope, 0.58, 1)` 在 `x` 处的进度与导数。
pub fn ease(slope: f32, x: f32) -> (f32, f32) {
    let (x1, y1, x2, y2) = (0.42f32, 0.42 * slope, 0.58f32, 1f32);
    let (cx, cy) = (3. * x1, 3. * y1);
    let (bx, by) = (3. * (x2 - x1) - cx, 3. * (y2 - y1) - cy);
    let (ax, ay) = (1. - cx - bx, 1. - cy - by);
    let curve_x = |t: f32| ((ax * t + bx) * t + cx) * t;
    let speed_x = |t: f32| (3. * ax * t + 2. * bx) * t + cx;
    let mut t = x;
    for _ in 0..8 {
        let error = curve_x(t) - x;
        let speed = speed_x(t);
        if error.abs() < 1e-6 || speed.abs() < 1e-6 {
            break;
        }
        t = (t - error / speed).clamp(0., 1.);
    }
    if (curve_x(t) - x).abs() > 1e-4 {
        let (mut low, mut high) = (0f32, 1f32);
        for _ in 0..32 {
            t = (low + high) / 2.;
            if curve_x(t) < x {
                low = t;
            } else {
                high = t;
            }
        }
    }
    let y = ((ay * t + by) * t + cy) * t;
    let dy = (3. * ay * t + 2. * by) * t + cy;
    let dx = speed_x(t);
    (y, if dx.abs() < 1e-6 { 0. } else { dy / dx })
}

/// 夹取偏移到 `[-max, 0]`（输入为 `(x, y)`，`max` 为正数）。
pub fn clamp_pair(value: (f32, f32), max: (f32, f32)) -> (f32, f32) {
    (value.0.clamp(-max.0, 0.), value.1.clamp(-max.1, 0.))
}

/// 一次新滚轮增量起步位置：同向续拨从当前滑行目标起算，反向从当前绘制偏移起算。
///
/// `running` 为 `Some((from, to))` 时假定调用方已确认滑行仍归当前偏移所有。
pub fn step_base(
    current: (f32, f32),
    running: Option<((f32, f32), (f32, f32))>,
    delta: (f32, f32),
) -> (f32, f32) {
    let Some((from, to)) = running else {
        return current;
    };
    let travel = (to.0 - from.0, to.1 - from.1);
    let axis = |at: f32, to: f32, travel: f32, step: f32| {
        if travel * step < 0. { at } else { to }
    };
    (
        axis(current.0, to.0, travel.0, delta.0),
        axis(current.1, to.1, travel.1, delta.1),
    )
}

/// 续速时把当前速度换算为三次贝塞尔的初始斜率（保持单调，不产生反向超调）。
pub fn slope_for(velocity: f32, duration: f32, distance: f32) -> f32 {
    if velocity * distance > 0. {
        (velocity * duration / distance).clamp(0., MAX_SLOPE)
    } else {
        0.
    }
}

#[derive(Clone, Copy)]
struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    start: Instant,
    /// 秒；`None` 等到首帧夹取目标后再定段时长。
    duration: Option<f32>,
    slope: f32,
    velocity: f32,
    written: Point<Pixels>,
}

impl Glide {
    fn progress(&self, now: Instant) -> f32 {
        match self.duration {
            Some(duration) if duration > 0. => {
                (now.saturating_duration_since(self.start).as_secs_f32() / duration).min(1.)
            }
            _ => 0.,
        }
    }

    fn value(&self, now: Instant) -> Point<Pixels> {
        let (y, _) = ease(self.slope, self.progress(now));
        self.from + (self.to - self.from) * y
    }

    fn velocity_at(&self, now: Instant) -> f32 {
        match self.duration {
            Some(duration) if duration > 0. => {
                let x = self.progress(now);
                if x >= 1. {
                    return 0.;
                }
                let distance = major(
                    f32::from(self.to.x - self.from.x),
                    f32::from(self.to.y - self.from.y),
                );
                ease(self.slope, x).1 * distance / duration
            }
            _ => self.velocity,
        }
    }
}

thread_local! {
    // bounded: 最多 64 槽位，超限按起始时间淘汰最旧滑行（菜单/选择浮层关闭时也主动 cancel）
    static GLIDES: RefCell<HashMap<u64, Glide>> = RefCell::new(HashMap::new());
}

const MAX_GLIDES: usize = 64;

fn pair(point: Point<Pixels>) -> (f32, f32) {
    (f32::from(point.x), f32::from(point.y))
}

fn point_of(pair: (f32, f32)) -> Point<Pixels> {
    point(px(pair.0), px(pair.1))
}

fn glide_target(key: u64, current: Point<Pixels>) -> Point<Pixels> {
    GLIDES.with_borrow(|glides| match glides.get(&key) {
        Some(glide) if glide.written == current => glide.to,
        _ => current,
    })
}

/// 当前滑行目标（无滑行或有外部改偏移时为 `current`）。
pub(crate) fn target_offset(handle: &ScrollHandle, key: u64) -> Point<Pixels> {
    glide_target(key, handle.offset())
}

fn step_from(key: u64, current: Point<Pixels>, delta: Point<Pixels>) -> Point<Pixels> {
    GLIDES.with_borrow(|glides| match glides.get(&key) {
        Some(glide) if glide.written == current => {
            let running = Some((pair(glide.from), pair(glide.to)));
            point_of(step_base(pair(current), running, pair(delta)))
        }
        _ => current,
    })
}

fn begin(key: u64, current: Point<Pixels>, to: Point<Pixels>) {
    let now = Instant::now();
    GLIDES.with_borrow_mut(|glides| {
        let (from, velocity) = match glides.get(&key) {
            Some(glide) if glide.written == current => {
                // 仅保留旧曲线沿新目标路径内的帧间进度，不把旧曲线的超前位置带过来。
                let pos = glide.value(now);
                let axis = |pos: Pixels, at: Pixels, to: Pixels| pos.clamp(at.min(to), at.max(to));
                let from = point(axis(pos.x, current.x, to.x), axis(pos.y, current.y, to.y));
                let velocity = glide.velocity_at(now);
                let distance = major(f32::from(to.x - from.x), f32::from(to.y - from.y));
                let velocity = if velocity * distance > 0. {
                    velocity
                } else {
                    0.
                };
                (from, velocity)
            }
            _ => (current, 0.),
        };
        glides.insert(
            key,
            Glide {
                from,
                to,
                start: now,
                duration: None,
                slope: 0.,
                velocity,
                written: current,
            },
        );
        while glides.len() > MAX_GLIDES {
            let Some(oldest) = glides
                .iter()
                .min_by_key(|(_, glide)| glide.start)
                .map(|(key, _)| *key)
            else {
                break;
            };
            glides.remove(&oldest);
        }
    });
}

fn line_delta(handle: &ScrollHandle, lines: Point<f32>) -> Point<Pixels> {
    let bounds = handle.bounds().size;
    if let Some((dx, dy)) = page_delta(
        lines,
        point(f32::from(bounds.width), f32::from(bounds.height)),
    ) {
        return point(px(dx), px(dy));
    }
    point(px(lines.x * PIXELS_PER_LINE), px(lines.y * PIXELS_PER_LINE))
}

/// 不经过滑行，直接把行/整页增量落到偏移（减少动效路径）。返回是否移动。
pub(crate) fn scroll_lines_now(handle: &ScrollHandle, lines: Point<f32>) -> bool {
    let delta = line_delta(handle, lines);
    let max = handle.max_offset();
    let before = handle.offset();
    let offset = point(
        (before.x + delta.x).clamp(-max.x, px(0.)),
        (before.y + delta.y).clamp(-max.y, px(0.)),
    );
    if offset == before {
        return false;
    }
    handle.set_offset(offset);
    true
}

/// 滚轮行增量：按 Argus 行距换算并启动/续接滑行（整页滚轮按 87.5% 可视范围）。
/// 返回目标是否变化。
pub(crate) fn wheel_lines(handle: &ScrollHandle, key: u64, lines: Point<f32>) -> bool {
    let delta = line_delta(handle, lines);
    let current = handle.offset();
    let max = handle.max_offset();
    let clamp = |p: Point<Pixels>| point(p.x.clamp(-max.x, px(0.)), p.y.clamp(-max.y, px(0.)));
    let target = clamp(glide_target(key, current));
    let base = clamp(step_from(key, current, delta));
    let to = clamp(base + delta);
    if to == target {
        return false;
    }
    begin(key, current, to);
    true
}

/// 滑行到指定偏移（滚动条轨道翻页/连翻复用同一曲线）。返回目标是否变化。
pub(crate) fn glide_to(handle: &ScrollHandle, key: u64, to: Point<Pixels>) -> bool {
    let current = handle.offset();
    let max = handle.max_offset();
    let clamp = |p: Point<Pixels>| point(p.x.clamp(-max.x, px(0.)), p.y.clamp(-max.y, px(0.)));
    let target = clamp(glide_target(key, current));
    let to = clamp(to);
    if to == target {
        return false;
    }
    begin(key, current, to);
    true
}

/// 逐帧推进 `key` 的滑行。返回本帧是否曾持有滑行（调用方据此请求下一动画帧）。
///
/// `window` 仅用于设备像素对齐（与 Argus `pixel_snap_point` 同口径）。
pub(crate) fn advance(handle: &ScrollHandle, key: u64, window: &Window) -> bool {
    let current = handle.offset();
    let max = handle.max_offset();
    let mut active = false;
    let mut landed = false;
    let now = Instant::now();
    GLIDES.with_borrow_mut(|glides| {
        let Some(mut glide) = glides.get(&key).copied() else {
            return;
        };
        active = true;
        if current != glide.written {
            // 别人（拖拽、程序滚动、原生触控板）改了偏移：结束滑行，不抢控制权。
            landed = true;
            return;
        }
        let clamp = |p: Point<Pixels>| point(p.x.clamp(-max.x, px(0.)), p.y.clamp(-max.y, px(0.)));
        let to = clamp(glide.to);
        if glide.duration.is_none() || to != glide.to {
            if glide.duration.is_some() {
                glide.velocity = glide.velocity_at(now);
                glide.from = clamp(glide.value(now));
                glide.start = now;
            } else {
                glide.from = clamp(glide.from);
            }
            glide.to = to;
            let distance = major(
                f32::from(to.x - glide.from.x),
                f32::from(to.y - glide.from.y),
            );
            if distance.abs() < 0.01 {
                handle.set_offset(to);
                landed = true;
                return;
            }
            let duration = segment(distance);
            glide.duration = Some(duration);
            glide.slope = slope_for(glide.velocity, duration, distance);
        }
        if glide.progress(now) >= 1. {
            // 落在精确边界；非边界处对齐设备像素。
            let snapped = clamp(window.pixel_snap_point(to));
            let landed_offset = point(
                if to.x == -max.x { to.x } else { snapped.x },
                if to.y == -max.y { to.y } else { snapped.y },
            );
            handle.set_offset(landed_offset);
            landed = true;
        } else {
            let offset = clamp(window.pixel_snap_point(clamp(glide.value(now))));
            handle.set_offset(offset);
            glide.written = offset;
            glides.insert(key, glide);
        }
    });
    if landed {
        GLIDES.with_borrow_mut(|glides| {
            glides.remove(&key);
        });
    }
    active
}

/// 取消某槽位滑行（弹层关闭时调用，避免旧目标在新一次打开时续写）。
pub(crate) fn cancel(key: u64) {
    GLIDES.with_borrow_mut(|glides| {
        glides.remove(&key);
    });
}
