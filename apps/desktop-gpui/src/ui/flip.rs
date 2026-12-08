//! FLIP 归位原语：Argus `frontend/flip.rs` 的 `Flips` 移植。
//!
//! First / Last / Invert / Play：列表重排后，行按新旧布局差从旧位置滑到新位置；
//! 布局与命中测试始终在新位置，只有绘制被偏移。220ms `ease_out` 收敛到 0。
//!
//! 与 Argus 的差异：Argus 的 `place()` 每帧记录布局位置并自动发现位移；
//! 本仓在 reload 换代时一次性对比新旧 Y（`prepare_flip`），只对拖拽重排调用
//! `moved`，避免切视图/筛选时整列表做无意义滑入。中断语义保持一致——
//! 一次滑行未结束时再次 `moved`，会从「当前视觉位置」继续，而不是跳回起点。

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 一次归位滑行的时长（Argus 同值）。
pub const GLIDE: Duration = Duration::from_millis(220);

#[derive(Clone, Copy)]
struct Glide {
    /// 起点偏移（相对新布局）。
    from: f32,
    started: Instant,
}

impl Glide {
    fn offset(&self, now: Instant) -> f32 {
        let t = now.saturating_duration_since(self.started).as_secs_f32() / GLIDE.as_secs_f32();
        // 两端必须精确落在起点与 0：曲线本身会差一丝。
        if t <= 0. {
            self.from
        } else if t >= 1. {
            0.
        } else {
            self.from * (1. - crate::ui::motion::ease_out()(t))
        }
    }
}

/// 按键记录滑行中的行偏移。
#[derive(Default)]
pub struct Flips {
    // bounded-by-data: 键 = 当前列表行 id，上限为快照任务/项目数（20k 由数据约束）；
    // 滑行结束即被 `active` 淘汰。
    glides: RefCell<HashMap<String, Glide>>,
    // bounded-by-data: 同上；仅记录每个键最近一次布局位置（f32），`clear` 整体清空。
    places: RefCell<HashMap<String, f32>>,
}

impl Flips {
    /// `key` 的新布局比旧位置后移 `by`（新位置 − 旧位置）：从当前视觉位置
    /// 滑到新位置。
    pub fn moved(&self, key: &str, by: f32, now: Instant) {
        let mut glides = self.glides.borrow_mut();
        // 中断续播：上一次还没滑完就从它此刻的位置继续。
        let left = glides.get(key).map_or(0., |glide| glide.offset(now));
        glides.insert(
            key.to_owned(),
            Glide {
                from: left - by,
                started: now,
            },
        );
    }

    /// 记录 `key` 本次布局位置；与上次不同则从旧位置滑到新位置。
    /// 与 Argus `Flips::place` 同口径（每帧调用即自动发现位移）。
    pub fn place(&self, key: &str, place: f32, now: Instant) {
        let previous = self.places.borrow_mut().insert(key.to_owned(), place);
        if let Some(previous) = previous
            && previous != place
        {
            self.moved(key, place - previous, now);
        }
    }

    /// 记录 `key` 的布局位置但不滑行（指针正拖着的行，或减少动效）。
    pub fn quiet(&self, key: &str, place: f32) {
        self.places.borrow_mut().insert(key.to_owned(), place);
        self.glides.borrow_mut().remove(key);
    }

    /// `key` 此刻相对新布局的绘制偏移（0 = 已在位）。
    pub fn offset(&self, key: &str, now: Instant) -> f32 {
        self.glides
            .borrow()
            .get(key)
            .map_or(0., |glide| glide.offset(now))
    }

    /// 是否还有行在滑行；顺带淘汰已结束的条目（防止 map 随行数累积）。
    pub fn active(&self, now: Instant) -> bool {
        let mut glides = self.glides.borrow_mut();
        glides.retain(|_, glide| now < glide.started + GLIDE);
        !glides.is_empty()
    }

    /// 清空全部滑行与布局记录（列表整体换数据/换视图时）。
    pub fn clear(&self) {
        self.glides.borrow_mut().clear();
        self.places.borrow_mut().clear();
    }

    /// 行已不在列表里：丢掉它的滑行状态。
    pub fn forget(&self, key: &str) {
        self.glides.borrow_mut().remove(key);
    }
}
