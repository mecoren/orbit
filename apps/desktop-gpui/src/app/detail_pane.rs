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
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(SPACE_MD))
                    .child(widgets::icon(icons::PANEL, 32., p.faint))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_MD))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted)
                            .child("任务预览"),
                    )
                    .child(
                        div()
                            .px(px(SPACE_XL))
                            .text_center()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.faint)
                            .child("选中左侧任务查看详情"),
                    )
                    .into_any_element()
            };
        // Arke 预览栏：从右侧 12px 滑入并淡入；关闭时随宽度收缩同步退场。
        let slide = window.pixel_snap_point(point(px(12. * (1. - progress)), px(0.)));
        let inner = div()
            .relative()
            .left(slide.x)
            .h_full()
            .w_full()
            .child(inner);
        let focused = self.details_resize_focus.is_focused(window);
        // 纸面内嵌预览列：左侧 1px hairline，无独立卡片/外边距；拖拽热区跨在分隔线上。
        let resizing = self.details_drag.is_some();
        let grip = div()
            .absolute()
            .top(relative(0.5))
            .mt(px(-20.))
            .left(px(-1.5))
            .w(px(3.))
            .h(px(40.))
            .rounded(px(crate::theme::radius_pill()))
            .bg(if resizing || focused {
                p.accent
            } else {
                p.stroke_strong
            })
            .when(!resizing && !focused, |g| {
                g.opacity(0.)
                    .group_hover("details-splitter", |style| style.opacity(1.))
            });
        div()
            .id("details-pane")
            .group("details-splitter")
            .relative()
            .flex_shrink_0()
            .h_full()
            .w(width)
            .border_l_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .opacity(progress)
            .child(inner)
            .child(
                // 12px 热区 + 3px 圆角握把（Arke 分隔条口径）。
                div()
                    .id("details-resize-handle")
                    .absolute()
                    .left(px(-6.))
                    .top_0()
                    .bottom_0()
                    .w(px(12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .track_focus(&self.details_resize_focus)
                    .when(focused, |style| style.bg(p.accent.opacity(0.12)))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .child(grip)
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
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                        if event.click_count() == 2 {
                            this.details_width = this.default_details_width_for(window);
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
    /// 双击分离条复位：按当前窗口内容宽 22% 重算默认宽度（Arke 口径）。
    fn default_details_width_for(&self, window: &Window) -> f32 {
        let viewport = f32::from(window.viewport_size().width);
        let nav = if self.prefs.sidebar_collapsed.unwrap_or(viewport < 1024.) {
            theme::NAV_RAIL
        } else {
            self.sidebar_width
        };
        let content = (viewport - nav - f32::from(theme::paper_gap())).max(0.);
        theme::clamp_details_width(theme::default_details_width(content), viewport)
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
