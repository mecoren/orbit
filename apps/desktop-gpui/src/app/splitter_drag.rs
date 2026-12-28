//! 分隔条调宽：侧栏与任务预览块共用「按下 → 预览线 → 松手提交」状态机。
//!
//! 拖拽期间不改真实宽度（宽度变化会让侧栏 / 待办页表格 / 详情三个缓存子视图
//! 的 bounds 全部失效并触发整页重排），只推进 `ResizeGuide` 上的预览线；松手
//! 时一次性提交宽度并落盘，只触发一帧重排。

use super::*;
use crate::ui::splitter::{SplitPointer, SplitPreview, SplitSide};

impl OrbitApp {
    /// 当前调宽预览态（`None` = 未在拖拽分隔条）。
    pub(super) fn split_preview(&self, cx: &App) -> Option<SplitPreview> {
        self.resize_guide.read(cx).preview()
    }

    /// 握把指针事件入口：按下开始拖拽（双击复位），移动推进预览线，松手提交。
    pub(super) fn on_split_pointer(
        &mut self,
        side: SplitSide,
        pointer: SplitPointer,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        match pointer {
            SplitPointer::Press { click_count, .. } if click_count >= 2 => {
                self.reset_split_width(side, window, cx);
            }
            SplitPointer::Press { x, .. } => self.begin_split_drag(side, x, window, cx),
            SplitPointer::Move { x } => self.move_split_drag(side, x, window, cx),
            SplitPointer::Release => self.finish_split_drag(side, cx),
        }
    }

    /// 按下握把：记录起点并亮起预览线（不改布局）。
    fn begin_split_drag(
        &mut self,
        side: SplitSide,
        pointer_x: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let viewport = f32::from(window.viewport_size().width);
        let start_width = match side {
            SplitSide::Sidebar => self.sidebar_width,
            // 视口变窄时详情栏按 45% 上限收缩（`todo_surface` 同口径），起点取生效宽度。
            SplitSide::Details => self
                .details_width
                .min(viewport * theme::DETAILS_WINDOW_SHARE),
        };
        let preview = SplitPreview::start(side, pointer_x, start_width, viewport);
        self.resize_guide
            .update(cx, |guide, cx| guide.set(Some(preview), cx));
    }

    /// 拖拽中指针移动：只更新预览线位置与目标宽度，不动布局。
    fn move_split_drag(
        &mut self,
        side: SplitSide,
        pointer_x: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(preview) = self.resize_guide.read(cx).preview() else {
            return;
        };
        if preview.side != side {
            return;
        }
        let viewport = f32::from(window.viewport_size().width);
        let next = preview.advance(pointer_x, viewport);
        self.resize_guide
            .update(cx, |guide, cx| guide.set(Some(next), cx));
    }

    /// 松开握把：清掉预览线，宽度有变化才提交并落盘（单击不写盘、不重排）。
    ///
    /// 全局 MouseUp 监听按注册顺序倒序派发：详情握把的监听先于侧栏握把执行，
    /// 因此必须先核对 `preview.side` 再 `take`——否则另一条握把的监听会把
    /// 本次预览吞掉，侧栏拖拽松手后宽度不会提交。
    fn finish_split_drag(&mut self, side: SplitSide, cx: &mut Context<Self>) {
        let Some(current) = self.resize_guide.read(cx).preview() else {
            return;
        };
        if current.side != side {
            return;
        }
        let Some(preview) = self.resize_guide.update(cx, |guide, cx| guide.take(cx)) else {
            return;
        };
        if (preview.width - preview.start_width).abs() < 0.5 {
            return;
        }
        match side {
            SplitSide::Sidebar => {
                self.sidebar_width = preview.width;
                self.prefs.sidebar_width = Some(self.sidebar_width);
                self.prefs.save();
            }
            SplitSide::Details => {
                self.details_width = preview.width;
                // 提交帧直落终态：不做 250ms 宽度过渡，否则松手后还要逐帧整页重排。
                self.details_snap = true;
                self.persist_details_width();
            }
        }
        cx.notify();
    }

    /// 双击握把复位：侧栏回默认宽；详情栏按内容宽 22% 重算默认值（保留宽度过渡）。
    fn reset_split_width(&mut self, side: SplitSide, window: &Window, cx: &mut Context<Self>) {
        self.resize_guide
            .update(cx, |guide, cx| guide.set(None, cx));
        match side {
            SplitSide::Sidebar => {
                self.sidebar_width = theme::clamp_nav_width(theme::NAV_WIDTH);
                self.prefs.sidebar_width = Some(self.sidebar_width);
                self.prefs.save();
            }
            SplitSide::Details => {
                self.details_width = self.default_details_width_for(window);
                self.persist_details_width();
            }
        }
        cx.notify();
    }
}
