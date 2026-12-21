//! 设置条件块折叠动效：移植 Argus `section_rail::folding` 的参数口径
//! （300ms 展开 / 200ms 折叠 / 24ms 阶梯上限 120ms / 8px 滑入 + 淡入）。
//!
//! 实现说明：Rune 的布局没有「按实测高度插值」的内建折叠，这里用 `on_layout_tx`
//! 记录内容高度、指标按 `anim_t` 逐帧计算，由 `poll` 的 `tick_folds` 续帧直到收敛；
//! 展开完成 / 折叠归零后不再请求帧（静止零开销）。块首次出现即视为完全展开，
//! 只有状态从关到开/从开到关才播放曲线（与 Argus 首屏不播入场一致）。

use std::collections::HashMap;

use rune::{El, col, el};

use crate::state::State;

/// 展开时长（Argus `FOLD_OPEN_MS`）。
pub const FOLD_OPEN_MS: f32 = 300.0;
/// 折叠时长（Argus `FOLD_CLOSE_MS`）。
pub const FOLD_CLOSE_MS: f32 = 200.0;
/// 阶梯步长（Argus `FOLD_STAGGER_MS`）。
pub const FOLD_STAGGER_MS: f32 = 24.0;
/// 阶梯上限（Argus `FOLD_STAGGER_MOST`）。
pub const FOLD_STAGGER_MOST_MS: f32 = 120.0;
/// 内容滑入距离（Argus `FOLD_SLIDE`）。
pub const FOLD_SLIDE: f32 = 8.0;

/// 单个条件块的动画状态（按 `key` 持久化在 `State::fold_animations`）。
#[derive(Clone, Copy, Debug, Default)]
pub struct FoldEntry {
    pub open: bool,
    /// 本次过渡起点进度（中途反转从当前进度续播）。
    pub from: f32,
    /// 过渡起点时刻（`State::anim_t` 秒）。
    pub since: f64,
    /// 展开延迟秒（Argus 阶梯：折叠不延迟）。
    pub delay_s: f32,
    /// 最近一次布局实测的内容高度。
    pub measured: f32,
    /// 本帧是否绘制了内容（折叠到 0 后还要渲染一帧空元素清屏）。
    pub rendered: bool,
}

impl FoldEntry {
    /// 当前进度 0..1（0 = 完全折叠，1 = 完全展开）。
    pub fn progress_at(&self, now: f64) -> f32 {
        fold_progress(
            self.from,
            self.open,
            (now - self.since) as f32,
            self.delay_s,
        )
    }
}

/// 三次贝塞尔求值（二分求 x(s)=t，曲线在 x 上单调；与 Argus `ease_move` 同式）。
fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if curve(x1, x2, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    let s = (low + high) / 2.0;
    curve(y1, y2, s)
}

/// Argus `ease_move`（cubic-bezier(0.33, 0, 0.1, 1)）。
pub fn ease_move(t: f32) -> f32 {
    bezier(0.33, 0.0, 0.1, 1.0, t)
}

/// 折叠进度：`from` 为起点进度，`elapsed_s` 为距过渡起点的秒数，`delay_s` 为展开延迟。
pub fn fold_progress(from: f32, open: bool, elapsed_s: f32, delay_s: f32) -> f32 {
    let from = from.clamp(0.0, 1.0);
    let elapsed = elapsed_s - delay_s.max(0.0);
    if elapsed <= 0.0 {
        return from;
    }
    let duration_s = if open { FOLD_OPEN_MS } else { FOLD_CLOSE_MS } / 1000.0;
    let t = (elapsed / duration_s).clamp(0.0, 1.0);
    let target = if open { 1.0 } else { 0.0 };
    from + (target - from) * ease_move(t)
}

/// 阶梯延迟秒：第 `rank` 个块的展开延迟（24ms 步长、120ms 封顶）。
pub fn stagger_s(rank: usize) -> f32 {
    (rank as f32 * FOLD_STAGGER_MS).min(FOLD_STAGGER_MOST_MS) / 1000.0
}

/// 内容淡入强度（Argus：`((unfolded - 0.2) / 0.8).clamp(0, 1)`）。
pub fn fold_opacity(progress: f32) -> f32 {
    ((progress - 0.2) / 0.8).clamp(0.0, 1.0)
}

/// 内容纵向滑入偏移（Argus：`(unfolded - 1) * 8px`）。
pub fn fold_slide(progress: f32) -> f32 {
    (progress - 1.0) * FOLD_SLIDE
}

/// 条件块折叠包装：`open=false` 折叠完成后返回空元素；过渡期用实测高度裁剪并
/// 淡入/滑入；展开稳定后返回普通容器（保留测量以支持后续折叠）。
pub fn fold_block(s: &State, key: impl Into<String>, open: bool, delay_s: f32, child: El) -> El {
    let key = key.into();
    let now = s.anim_t;
    let (progress, measured) = {
        let mut map = s.fold_animations.borrow_mut();
        let entry = map.entry(key.clone()).or_insert_with(|| {
            let progress = if open { 1.0 } else { 0.0 };
            FoldEntry {
                open,
                from: progress,
                since: now,
                delay_s: 0.0,
                measured: 0.0,
                rendered: open,
            }
        });
        if entry.open != open {
            let current = entry.progress_at(now);
            entry.open = open;
            entry.from = current;
            entry.since = now;
            entry.delay_s = if open { delay_s.max(0.0) } else { 0.0 };
        }
        // 系统减少动效：立即落到目标进度，不排队过渡帧。
        if s.reduced_motion.get() {
            let target = if open { 1.0 } else { 0.0 };
            entry.open = open;
            entry.from = target;
            entry.since = now;
            entry.delay_s = 0.0;
        }
        let progress = entry.progress_at(now);
        (progress, entry.measured)
    };
    if !open && progress <= 0.0 {
        if let Some(entry) = s.fold_animations.borrow_mut().get_mut(&key) {
            entry.rendered = false;
        }
        return el();
    }
    if let Some(entry) = s.fold_animations.borrow_mut().get_mut(&key) {
        entry.rendered = true;
    }
    let measure_key = key.clone();
    let inner = col()
        .key(format!("fold-inner-{key}"))
        .w_full()
        // 父容器限高裁剪时内容仍按固有高度布局，on_layout 才能量到真实高度。
        .shrink_by(0.0)
        .on_layout_tx(move |s: &mut State, rect: [f32; 4], tx: &mut rune::Tx| {
            let height = rect[3];
            let changed = {
                let mut map = s.fold_animations.borrow_mut();
                if let Some(entry) = map.get_mut(&measure_key) {
                    if (entry.measured - height).abs() > 0.01 {
                        entry.measured = height;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if changed {
                tx.request_poll();
            }
        })
        .child(child);
    let mut content = inner;
    if progress < 1.0 {
        content = content
            .opacity(fold_opacity(progress))
            .offset(0.0, fold_slide(progress));
    }
    if open && progress >= 1.0 {
        return col().key(format!("fold-{key}")).w_full().child(content);
    }
    // 过渡期限高裁剪：内容用绝对定位按自身固有高度布局（不受父限高挤压），
    // on_layout 才能量到真实高度；父容器高度按 progress 插值，clip_y 裁掉溢出一半。
    let height = (measured * progress).max(0.0);
    col()
        .key(format!("fold-{key}"))
        .w_full()
        .h(height)
        .clip_y()
        .child(content.absolute(0.0, 0.0).w_full())
}

/// 续帧判断：任一条件块仍在过渡，或折叠归零后还欠一帧空渲染，返回 true。
pub fn fold_animating(map: &HashMap<String, FoldEntry>, now: f64) -> bool {
    map.values().any(|entry| {
        let progress = entry.progress_at(now);
        if entry.open {
            progress < 0.9999
        } else {
            progress > 0.0001 || entry.rendered
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_curve_matches_argus_timings() {
        // 展开 300ms：起点 0，半程在 0..1 之间，300ms 到 1。
        assert_eq!(fold_progress(0.0, true, 0.0, 0.0), 0.0);
        let mid = fold_progress(0.0, true, 0.15, 0.0);
        assert!(mid > 0.3 && mid < 1.0, "mid={mid}");
        assert_eq!(fold_progress(0.0, true, 0.3, 0.0), 1.0);
        // 折叠 200ms 更快；中途反转从当前进度续播。
        let close_mid = fold_progress(1.0, false, 0.1, 0.0);
        assert!(close_mid > 0.0 && close_mid < 1.0, "close_mid={close_mid}");
        assert_eq!(fold_progress(1.0, false, 0.2, 0.0), 0.0);
        let reversed = fold_progress(0.4, true, 0.3, 0.0);
        assert!((reversed - 1.0).abs() < 1e-5, "reversed={reversed}");
        // 阶梯延迟：未到延迟不前进，24ms 步长、120ms 封顶。
        assert_eq!(fold_progress(0.0, true, 0.01, 0.024), 0.0);
        assert!(fold_progress(0.0, true, 0.03, 0.024) > 0.0);
        assert_eq!(stagger_s(0), 0.0);
        assert!((stagger_s(1) - 0.024).abs() < 1e-6);
        assert!((stagger_s(5) - 0.12).abs() < 1e-6);
        assert!((stagger_s(20) - 0.12).abs() < 1e-6);
    }

    #[test]
    fn fold_opacity_and_slide_match_argus() {
        assert_eq!(fold_opacity(0.0), 0.0);
        assert_eq!(fold_opacity(0.2), 0.0);
        assert!((fold_opacity(0.6) - 0.5).abs() < 1e-6);
        assert_eq!(fold_opacity(1.0), 1.0);
        assert_eq!(fold_slide(0.0), -FOLD_SLIDE);
        assert_eq!(fold_slide(1.0), 0.0);
        assert!((fold_slide(0.5) + FOLD_SLIDE / 2.0).abs() < 1e-6);
    }

    #[test]
    fn fold_animating_ticks_until_settled() {
        let mut map = HashMap::new();
        map.insert(
            "k".to_string(),
            FoldEntry {
                open: true,
                from: 0.0,
                since: 1.0,
                delay_s: 0.0,
                measured: 80.0,
                rendered: true,
            },
        );
        assert!(fold_animating(&map, 1.1));
        assert!(!fold_animating(&map, 1.4));
        // 折叠到 0 的那一帧还要清屏，清屏后 rendered=false 才停。
        {
            let entry = map.get_mut("k").unwrap();
            entry.open = false;
            entry.from = 1.0;
            entry.since = 1.4;
        }
        assert!(fold_animating(&map, 1.7));
        map.get_mut("k").unwrap().rendered = true;
        assert!(
            fold_animating(&map, 1.7),
            "settled close still needs one empty render"
        );
        map.get_mut("k").unwrap().rendered = false;
        assert!(!fold_animating(&map, 1.7));
    }

    /// 系统减少动效：折叠块立即落到目标进度且不排队过渡帧。
    #[test]
    fn reduced_motion_snaps_fold_block_to_target() {
        let mut state = crate::state::State::default();
        state.reduced_motion.set(true);
        state.anim_t = 1.0;
        let _ = fold_block(&state, "k", true, 0.12, el());
        {
            let map = state.fold_animations.borrow();
            let entry = map.get("k").expect("fold entry");
            assert!((entry.progress_at(1.0) - 1.0).abs() < 1e-6);
            assert!(!fold_animating(&map, 1.0));
        }
        state.anim_t = 1.1;
        let _ = fold_block(&state, "k", false, 0.0, el());
        let map = state.fold_animations.borrow();
        let entry = map.get("k").expect("fold entry");
        assert!(entry.progress_at(1.1).abs() < 1e-6);
        assert!(!entry.rendered, "折叠即时落定后不应保留空渲染帧");
    }
}
