//! 右侧详情面板宿主（占位/拖宽/收合）。
//!
//! 拆自 `app.rs`（R5）：详情实体由 views/detail.rs 承载，本模块只管外框与宽度持久化。

use super::*;

impl OrbitApp {
    /// 右侧详情区：选中任务时挂独立 `DetailDrawer`（内联 348 模式，全字段可编辑），
    /// 未选中时给一张空态卡。
    ///
    /// 旧的内联只读实现（`detail_data` + 手搓字段网格）已随 `views/detail.rs`
    /// 接通删除——两条渲染路径并存会让字段改动漏改一处。
    pub(super) fn details_pane(
        &mut self,
        p: &Palette,
        width: Pixels,
        progress: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let inner: AnyElement =
            if let (Some(_), Some(view)) = (self.selected_task, self.detail_view.clone()) {
                view.into_any_element()
            } else {
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px(px(SPACE_XL))
                            .text_center()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("选中左侧任务查看详情"),
                    )
                    .into_any_element()
            };
        // R2：内容从右侧 24px 滑入并淡入；关闭时随宽度收缩同步退场。
        // Argus widgets.rs 1812-1828：位移按设备像素取整，避免动画期间正文发虚。
        let slide = window.pixel_snap_point(point(px(24. * (1. - progress)), px(0.)));
        let inner = div()
            .relative()
            .left(slide.x)
            .h_full()
            .w_full()
            .child(inner);
        let focused = self.details_resize_focus.is_focused(window);
        // Apple 风格浮起详情卡：air 底内嵌 26pt 圆角白卡（hairline + 轻阴影），
        // 与左侧菜单浮卡同一层次；左缘 6px 拖拽热区贴卡片左缘外侧。
        div()
            .relative()
            .flex_shrink_0()
            .h_full()
            .w(width)
            .py(px(SPACE_MD))
            .pr(px(SPACE_MD))
            .opacity(progress)
            .child(widgets::card(&p).relative().w_full().h_full().child(inner))
            .child(
                // 左缘 6px 拖拽热区（Argus 详情面板 248–520，双击复位）。
                // R3：可聚焦，←/→ 步进 16、Home/End 到上下限。
                div()
                    .id("details-resize-handle")
                    .absolute()
                    .left(px(-3.))
                    .top(px(SPACE_MD))
                    .bottom(px(SPACE_MD))
                    .w(px(6.))
                    .track_focus(&self.details_resize_focus)
                    .when(focused, |style| style.bg(p.accent.opacity(0.45)))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            window.focus(&this.details_resize_focus, cx);
                            this.details_drag =
                                Some((f32::from(event.position.x), this.details_width));
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                        let Some((start_x, start_width)) = this.details_drag else {
                            return;
                        };
                        let next = theme::clamp_details_width(
                            start_width + start_x - f32::from(event.position.x),
                            f32::from(window.viewport_size().width),
                        );
                        if (next - this.details_width).abs() > 0.5 {
                            this.details_width = next;
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_details_drag(cx)),
                    )
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        if event.click_count() == 2 {
                            this.details_width = theme::DETAILS_WIDTH;
                            this.end_details_drag(cx);
                        }
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let next = match event.keystroke.key.as_str() {
                            "left" => Some(this.details_width + 16.),
                            "right" => Some(this.details_width - 16.),
                            "home" => Some(theme::DETAILS_MIN_WIDTH),
                            "end" => Some(theme::DETAILS_MAX_WIDTH),
                            _ => None,
                        };
                        let Some(next) = next else {
                            return;
                        };
                        this.details_width = theme::clamp_details_width(
                            next,
                            f32::from(window.viewport_size().width),
                        );
                        this.persist_details_width();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
    /// 结束详情拖拽并落盘宽度；无拖拽时是空操作。
    pub(super) fn end_details_drag(&mut self, cx: &mut Context<Self>) {
        if self.details_drag.take().is_some() {
            self.persist_details_width();
            cx.notify();
        }
    }
    pub(super) fn persist_details_width(&self) {
        let mut settings = settings::load();
        settings.details_width = self.details_width;
        settings::save_debounced(&settings);
    }
}
