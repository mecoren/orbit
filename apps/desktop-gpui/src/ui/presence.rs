//! 对话框出入场姿态：Argus `frontend/dialogs/presence.rs` 的 1:1 口径。
//!
//! 落位 96%→100%（250ms，`settle` 曲线）+ 前 83ms 淡入；离场回缩到 96%
//! （167ms）+ 前 100ms 淡出。姿态按「入场已播时长 − 离场已播时长」计算：
//! 入场未播完就关闭时，从当前姿态继续收，而不是跳回满不透明再重播。
//! `gone` 在淡出完成（100ms）即成立——与 Argus 一致，缩放尾巴不拦卸载。
//!
//! 纯函数 [`pose`] 供 `pure_logic` 直接断言；[`Presence`] 是带时钟的壳体，
//! 渲染回调每帧调 [`Presence::pose`] 取当前姿态（不能把首帧姿态捕获进闭包）。

use std::time::Instant;

/// 对话框起落尺寸（Argus `SMALL`）。
pub const SMALL: f32 = 0.96;
/// 入场缩放时长（Argus `ENTER_SCALE`）。
pub const ENTER_SCALE_MS: u64 = 250;
/// 入场淡入时长（Argus `ENTER_FADE`）。
pub const ENTER_FADE_MS: u64 = 83;
/// 离场缩放时长（Argus `EXIT_SCALE`）。
pub const EXIT_SCALE_MS: u64 = 167;
/// 离场淡出时长（Argus `EXIT_FADE`）。
pub const EXIT_FADE_MS: u64 = 100;

/// 一帧的姿态：缩放 + 不透明度 + 是否已落位 + 是否已淡出。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub scale: f32,
    pub opacity: f32,
    pub settled: bool,
    pub gone: bool,
}

impl Pose {
    pub const IDENTITY: Pose = Pose {
        scale: 1.,
        opacity: 1.,
        settled: true,
        gone: false,
    };
}

/// WinUI `ControlFastOutSlowInKeySpline`（0,0,0,1）：前段变化快、精确落 1。
pub fn settle(t: f32) -> f32 {
    if t >= 1. {
        1.
    } else {
        let t = t.max(0.);
        // cubic-bezier(0, 0, 0, 1) 的 x(t)/y(t) 闭式解：x = t³, y = 3t² − 2t³。
        let s = t.cbrt();
        3. * s * s - 2. * s * s * s
    }
}

fn fraction(elapsed_ms: f32, length_ms: u64) -> f32 {
    (elapsed_ms / length_ms as f32).clamp(0., 1.)
}

/// 出入场姿态：`entered_ms` 为入场起点至今的毫秒数，`left_ms` 为离场起点至今。
pub fn pose(entered_ms: f32, left_ms: Option<f32>) -> Pose {
    let entered = entered_ms - left_ms.unwrap_or_default();
    let mut scale = 1. - (1. - SMALL) * (1. - settle(fraction(entered, ENTER_SCALE_MS)));
    let mut opacity = fraction(entered, ENTER_FADE_MS);
    let mut settled = entered >= ENTER_SCALE_MS as f32;
    let mut gone = false;
    if let Some(left) = left_ms {
        let left = left.max(0.);
        scale -= (scale - SMALL) * settle(fraction(left, EXIT_SCALE_MS));
        opacity *= 1. - fraction(left, EXIT_FADE_MS);
        settled = false;
        gone = left >= EXIT_FADE_MS as f32;
    }
    Pose {
        scale,
        opacity,
        settled,
        gone,
    }
}

/// 带时钟的弹层姿态（打开时 [`Presence::open`]，关闭时 [`Presence::begin_leave`]）。
#[derive(Clone, Copy, Debug)]
pub struct Presence {
    opened: Instant,
    left: Option<Instant>,
}

impl Default for Presence {
    fn default() -> Self {
        Self {
            opened: Instant::now(),
            left: None,
        }
    }
}

impl Presence {
    /// 弹层开始入场：重置起点并清除离场标记。
    pub fn open(&mut self) {
        self.opened = Instant::now();
        self.left = None;
    }

    /// 弹层开始离场：只记第一次，重复调用不重置起点。
    pub fn begin_leave(&mut self) {
        self.left.get_or_insert_with(Instant::now);
    }

    pub fn is_leaving(&self) -> bool {
        self.left.is_some()
    }

    /// 入场起点至今的毫秒数（供二级模态遮罩淡变 [`crate::ui::modal`] 采样）。
    pub fn entered_ms(&self) -> f32 {
        self.opened.elapsed().as_secs_f32() * 1000.
    }

    /// 离场起点至今的毫秒数；未进入离场为 `None`。
    pub fn left_ms(&self) -> Option<f32> {
        self.left.map(|left| left.elapsed().as_secs_f32() * 1000.)
    }

    /// 当前帧姿态（每帧重算，供 `with_animation` 回调使用）。
    pub fn pose(&self) -> Pose {
        pose(self.entered_ms(), self.left_ms())
    }
}
