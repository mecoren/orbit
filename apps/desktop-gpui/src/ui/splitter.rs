//! 分隔条调宽原语：拖拽跟踪面 + 预览线视图（侧栏与任务预览块共用）。
//!
//! 两条约束决定了这里的做法：
//! 1. 官方 GPUI 按上一帧命中盒派发 `on_mouse_move`：握把只有 8–12px 宽，
//!    指针稍快（或帧稍慢）就离开命中盒，拖拽会卡住、回到握把上才接上。这里
//!    改为在 paint 阶段挂 `window.on_mouse_event` 全局监听，按住左键后指针在
//!    窗口任意位置（含滚动条与遮罩上方）都能持续收到 move/up。
//! 2. 宽度改变会让侧栏、待办页/表格、详情三个 `.cached` 子视图的 bounds 全部
//!    失效，并触发 `OrbitApp` 观察者链整页重渲，逐帧跟随会明显掉帧。拖拽期间
//!    只更新预览线（只通知本模块的轻量视图），松手时一次性提交宽度。

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

/// 正在调宽的分隔边。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitSide {
    /// 侧栏右缘：向右拖变宽，预览线 x = 目标宽度。
    Sidebar,
    /// 任务预览块左缘：向左拖变宽，预览线 x = 视口宽 − paper_gap − 目标宽度。
    Details,
}

/// 一次调宽拖拽的预览态：按下时的起点（算目标宽度）+ 当前预览线位置（画线用）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitPreview {
    pub side: SplitSide,
    /// 按下时的指针 x（窗口逻辑像素）。
    pub start_x: f32,
    /// 按下时的起始宽度。
    pub start_width: f32,
    /// 当前目标宽度（已钳制取整，松手时提交）。
    pub width: f32,
    /// 预览线 x（窗口逻辑像素）。
    pub line_x: f32,
}

impl SplitPreview {
    /// 按下握把时的初始预览：目标宽度与预览线先落在当前边界上，指针移动后才偏离。
    pub fn start(side: SplitSide, start_x: f32, start_width: f32, viewport_width: f32) -> Self {
        let line_x = Self::line_for(side, start_width, viewport_width);
        Self {
            side,
            start_x,
            start_width,
            width: start_width,
            line_x,
        }
    }

    /// 按当前指针 x 推进预览：目标宽度钳制到合规区间，预览线贴住目标面板边缘。
    pub fn advance(self, pointer_x: f32, viewport_width: f32) -> Self {
        let width = match self.side {
            SplitSide::Sidebar => {
                theme::clamp_nav_width(self.start_width + pointer_x - self.start_x)
            }
            SplitSide::Details => theme::clamp_details_width(
                self.start_width + self.start_x - pointer_x,
                viewport_width,
            ),
        };
        let line_x = Self::line_for(self.side, width, viewport_width);
        Self {
            width,
            line_x,
            ..self
        }
    }

    fn line_for(side: SplitSide, width: f32, viewport_width: f32) -> f32 {
        match side {
            SplitSide::Sidebar => width,
            // 预览卡右缘贴视口右缘内缩一个纸面间距：预览线对准卡片左缘。
            SplitSide::Details => viewport_width - f32::from(theme::paper_gap()) - width,
        }
    }
}

/// 握把拖拽的指针事件（由 [`drag_surface`] 的全局监听翻译）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitPointer {
    /// 左键按下；`click_count >= 2` 表示双击复位。事件已被吞掉，握把已聚焦。
    Press { x: f32, click_count: usize },
    /// 按住左键移动（指针离开握把也照常派发）。
    Move { x: f32 },
    /// 左键松开，或移动时发现按键已不在按下态（窗口外松开兜底）。
    Release,
}

/// 调宽预览视图：持有拖拽预览态并画预览线。
///
/// 拖拽期间逐帧 `cx.notify` 只标记本视图与根视图 dirty：根视图本来每帧都要
/// 重渲染，而 `OrbitApp` 的观察者（侧栏 / Toolbar / PageBar 等 `.cached` 子视图）
/// 不会被唤醒，宽度未变时它们的 prepaint/paint 缓存整体复用。
#[derive(Default)]
pub struct ResizeGuide {
    preview: Option<SplitPreview>,
}

impl ResizeGuide {
    pub fn new() -> Self {
        Self { preview: None }
    }

    pub fn preview(&self) -> Option<SplitPreview> {
        self.preview
    }

    /// 更新预览态；有变化才通知重绘（宽度取整，同一像素内的移动不额外出帧）。
    pub fn set(&mut self, preview: Option<SplitPreview>, cx: &mut Context<Self>) {
        if self.preview != preview {
            self.preview = preview;
            cx.notify();
        }
    }

    /// 清空预览态并返回清空前的值。
    pub fn take(&mut self, cx: &mut Context<Self>) -> Option<SplitPreview> {
        let previous = self.preview.take();
        if previous.is_some() {
            cx.notify();
        }
        previous
    }
}

impl Render for ResizeGuide {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(preview) = self.preview else {
            return div().absolute().size_0().into_any_element();
        };
        let palette = Palette::current(cx);
        // 拖拽期间整窗垫一层透明遮罩：锁定左右调宽光标，并吞掉指针下方的悬停
        // 高亮与点击（拖过任务行时行不再闪烁，松手也不会误触底层控件）。
        div()
            .id("split-preview-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .cursor(CursorStyle::ResizeLeftRight)
            .child(
                div()
                    .absolute()
                    .top(px(theme::TOOLBAR_HEIGHT))
                    .bottom_0()
                    .left(px(preview.line_x - 1.))
                    .w(px(2.))
                    .rounded(px(1.))
                    .bg(palette.accent),
            )
            .into_any_element()
    }
}

/// 铺满握把的透明拖拽跟踪面。
///
/// 作为握把 `div` 的子节点铺满热区：prepaint 插入命中盒，paint 阶段注册全局
/// 鼠标监听（`window.on_mouse_event` 每帧清空重建，因此每次重绘都要重新注册）。
/// 按下时吞掉事件并聚焦 `focus`（握把自身的 `on_key_down` 仍可用 ←/→ 微调）。
pub fn drag_surface(
    focus: FocusHandle,
    on_pointer: impl FnMut(SplitPointer, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let on_pointer = Rc::new(RefCell::new(on_pointer));
    canvas(
        |bounds, window, _cx| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_bounds, hitbox, window, _cx| {
            window.on_mouse_event({
                let hitbox = hitbox.clone();
                let focus = focus.clone();
                let on_pointer = on_pointer.clone();
                move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || event.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    // 吞掉冒泡：底层行/按钮不再收到这次按下，双击识别改由本回调
                    // 通过 click_count 判定（见 `SplitPointer::Press`）。
                    cx.stop_propagation();
                    window.focus(&focus, cx);
                    (on_pointer.borrow_mut())(
                        SplitPointer::Press {
                            x: f32::from(event.position.x),
                            click_count: event.click_count,
                        },
                        window,
                        cx,
                    );
                }
            });
            window.on_mouse_event({
                let on_pointer = on_pointer.clone();
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let pointer = if event.pressed_button == Some(MouseButton::Left) {
                        SplitPointer::Move {
                            x: f32::from(event.position.x),
                        }
                    } else {
                        SplitPointer::Release
                    };
                    (on_pointer.borrow_mut())(pointer, window, cx);
                }
            });
            window.on_mouse_event({
                move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    (on_pointer.borrow_mut())(SplitPointer::Release, window, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
