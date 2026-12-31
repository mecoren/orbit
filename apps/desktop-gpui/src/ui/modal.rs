//! 二级模态弹层的进出场原语（日期选择器 / 标签管理 / 保存筛选器 / 规划今天 /
//! 项目回顾 / 周回顾 / 分诊 / 设置页恢复与 CSV 导入）。
//!
//! 根级对话框（确认/评论/帮助/编辑项目）走 `ui::presence` + `app/overlays.rs`
//! 的 `dialog_card`；本模块把同一套「出入场姿态」做成二级模态可直接复用的
//! 状态机与纯函数，避免每个弹层各写一份硬切遮罩与常量：
//!
//! - 入场：与 `presence` 同源——250ms `settle` 落位 + 前 83ms 淡入 + 8px→0 上浮；
//! - 退场：关闭入口进入 100ms 淡出窗（`presence::EXIT_FADE_MS`），到期后由
//!   [`ModalClose::finish_modal_close`] 做逻辑收口（释放数据、发 Closed、归焦点）；
//! - 遮罩：167ms 线性淡入（与根级共享遮罩 `ui::scrim` 同速）/ 100ms 线性淡出；
//! - 减弱动效：全部即时生效，不进入退场窗，遮罩保持实色。
//!
//! 重入保护与 R75 三主浮层同口径：`seq` 代次令牌在每次 open/close 递增，
//! 旧退场定时器醒来时代次不匹配即失效，退场窗内重开不会被旧定时器拆掉。

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;
use crate::ui::motion;
use crate::ui::presence::{self, Pose, Presence};
use crate::ui::scrim;

/// 退场窗时长（毫秒）：与根级对话框淡出窗同源（`presence::EXIT_FADE_MS`）。
pub const LEAVE_MS: u64 = presence::EXIT_FADE_MS;

/// 退场窗等待时长（毫秒）：正常 100ms（`LEAVE_MS`），减少动效返回 0
/// （当帧收口，不进退场窗、不留残影）。纯函数供 `pure_logic` 断言。
pub fn leave_wait_ms(reduced: bool) -> u64 {
    if reduced { 0 } else { LEAVE_MS }
}

/// 模态遮罩不透明度：入场 167ms 线性到 1，离场 100ms 线性到 0；减弱动效恒 1。
///
/// 纯函数供 `pure_logic` 直接断言；`entered_ms` 为入场起点至今毫秒数，
/// `left_ms` 为离场起点至今毫秒数（`None` = 未进入退场）。
pub fn scrim_alpha(entered_ms: f32, left_ms: Option<f32>, reduced: bool) -> f32 {
    if reduced {
        return 1.;
    }
    let entered = if entered_ms.is_finite() {
        entered_ms.max(0.)
    } else {
        0.
    };
    let fade_in = (entered / scrim::FADE_MS as f32).clamp(0., 1.);
    match left_ms {
        None => fade_in,
        Some(left) => {
            let left = if left.is_finite() { left.max(0.) } else { 0. };
            fade_in * (1. - (left / LEAVE_MS as f32).clamp(0., 1.))
        }
    }
}

/// 二级模态弹层的进出场时钟：入场/离场窗口 + 代次令牌（`Copy`，渲染闭包可捕获）。
#[derive(Clone, Copy, Debug, Default)]
pub struct ModalMotion {
    presence: Presence,
    leaving: bool,
    seq: u64,
}

impl ModalMotion {
    /// 每次打开调用：重置入场时钟、清退场标记并作废旧退场定时器。
    pub fn open(&mut self) {
        self.seq = self.seq.wrapping_add(1);
        self.leaving = false;
        self.presence.open();
    }

    /// 进入退场窗：返回本次代次；已在退场中重复调用返回 `None`（幂等，不重播）。
    pub fn begin_leave(&mut self) -> Option<u64> {
        if self.leaving {
            return None;
        }
        self.leaving = true;
        self.seq = self.seq.wrapping_add(1);
        self.presence.begin_leave();
        Some(self.seq)
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// 退场定时器醒来时核对：期间被重开（代次已变）或已收口则返回 false。
    pub fn still_leaving(&self, seq: u64) -> bool {
        self.leaving && self.seq == seq
    }

    /// 退场窗结束（或减少动效即时收口）：清退场标记，供下次打开重新入场。
    pub fn settle(&mut self) {
        self.leaving = false;
    }

    /// 当前帧姿态（每帧重算，渲染闭包内调用）。
    pub fn pose(&self) -> Pose {
        self.presence.pose()
    }

    /// 遮罩不透明度（按当前时钟取）。
    pub fn scrim_opacity(&self, reduced: bool) -> f32 {
        scrim_alpha(self.presence.entered_ms(), self.presence.left_ms(), reduced)
    }

    fn anim_key(&self, id: &str) -> String {
        format!(
            "{id}-{}-{}",
            if self.leaving { "out" } else { "in" },
            self.seq
        )
    }

    fn anim_ms(&self) -> u64 {
        if self.leaving {
            presence::EXIT_SCALE_MS
        } else {
            presence::ENTER_SCALE_MS
        }
    }
}

/// 退场窗定时器：`LEAVE_MS` 后若 `still(this)` 仍成立则执行 `finish`。
///
/// 供 [`ModalClose::begin_modal_close`] 与持有多个 `ModalMotion` 的宿主
/// （设置页恢复/CSV 导入两个浮层）共用；减少动效时调用方不走这里。
pub fn after_leave<T, G, F>(cx: &mut Context<T>, still: G, finish: F)
where
    T: 'static,
    G: Fn(&mut T) -> bool + 'static,
    F: FnOnce(&mut T, &mut Context<T>) + 'static,
{
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(LEAVE_MS))
            .await;
        this.update(cx, |this, cx| {
            if still(this) {
                finish(this, cx);
            }
        })
        .ok();
    })
    .detach();
}

/// 二级模态弹层的统一关闭流程。
///
/// 实现方只提供 [`ModalClose::modal_motion`] 与 [`ModalClose::finish_modal_close`]；
/// 原 `close()` 的函数体整体搬进 `finish_modal_close`（保留释放数据/发事件/归还焦点），
/// `close()` 改为 `self.begin_modal_close(cx)`。
pub trait ModalClose: Sized + 'static {
    fn modal_motion(&mut self) -> &mut ModalMotion;

    /// 退场窗结束后（或减少动效即时）的逻辑收口：释放数据、发 Closed、归焦点、notify。
    fn finish_modal_close(&mut self, cx: &mut Context<Self>);

    /// 统一关闭入口：首次调用进入 100ms 退场窗并排定时器；减少动效当场收口；
    /// 已在退场中再点（连点关闭/Esc）为幂等 no-op。
    fn begin_modal_close(&mut self, cx: &mut Context<Self>) {
        let reduced = crate::theme::reduced_motion();
        let Some(seq) = self.modal_motion().begin_leave() else {
            return;
        };
        if leave_wait_ms(reduced) == 0 {
            self.modal_motion().settle();
            self.finish_modal_close(cx);
            return;
        }
        cx.notify();
        after_leave(
            cx,
            move |this: &mut Self| this.modal_motion().still_leaving(seq),
            |this, cx| {
                this.modal_motion().settle();
                this.finish_modal_close(cx);
            },
        );
    }
}

/// 二级模态遮罩底色：按 [`ModalMotion`] 时钟做 167ms 淡入 / 100ms 淡出。
pub fn scrim_bg(palette: &Palette, motion: &ModalMotion) -> Hsla {
    let reduced = crate::theme::reduced_motion();
    let alpha = motion.scrim_opacity(reduced);
    palette.scrim.opacity(alpha)
}

/// 包装模态卡面：按 [`ModalMotion`] 姿态做淡入淡出 + 8px→0 上浮。
///
/// 减弱动效直接返回原元素（不挂动画，避免 GPUI 零时长除法）。
/// 动画 id 含进退场与代次：每次打开/关闭都是新动画，不复用上一轮进度。
pub fn animated_card<T>(motion: &ModalMotion, id: &str, card: T) -> AnyElement
where
    T: Element + Styled + 'static,
{
    if crate::theme::reduced_motion() {
        return card.into_any_element();
    }
    let key = motion.anim_key(id);
    let length = Duration::from_millis(motion.anim_ms());
    let presence = motion.presence;
    card.with_animation(key, Animation::new(length), move |card, _delta| {
        let pose = presence.pose();
        card.opacity(pose.opacity)
            .top(px(motion::dialog_rise(pose.scale)))
    })
    .into_any_element()
}
