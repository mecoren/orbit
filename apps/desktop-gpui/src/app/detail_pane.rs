//! 右侧任务预览块宿主（独立卡片/拖宽/收合）。
//!
//! 拆自 `app.rs`（R5）：详情实体由 views/detail.rs 承载，本模块只管外框与宽度持久化。

use super::*;

impl OrbitApp {
    /// 待办页主区：任务列表纸面 + 右侧独立任务预览块。
    ///
    /// 预览块与列表纸面并排（纸面间距分隔，自带圆角/描边/阴影），窄窗时改为
    /// 右缘覆盖抽屉；打开/收回走宽度过渡，收合完成后不再占位。
    pub(super) fn todo_surface(
        &mut self,
        paper: Div,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let viewport_width = f32::from(window.viewport_size().width);
        let details_target = if self.details_open {
            // 视口变窄时详情栏按 45% 上限收缩，拖拽值本身不丢。
            self.details_width
                .min(viewport_width * theme::DETAILS_WINDOW_SHARE)
        } else {
            0.
        };
        // 窄窗（如 900 最小窗且侧栏手动展开）并排预览会把列表内容区挤到列重叠；
        // 此时预览块改右缘覆盖抽屉（Tauri Sheet 同口径），列表不再让宽。
        let nav_collapsed = self
            .prefs
            .sidebar_collapsed
            .unwrap_or(window.viewport_size().width < px(1024.));
        let nav_width = if nav_collapsed {
            theme::NAV_RAIL
        } else {
            self.sidebar_width
        };
        let overlay = theme::details_overlay_mode(viewport_width, nav_width, self.details_width);
        let details_width = gpui_kit::base::motion::transition(
            "details-panel-width",
            details_target,
            if self.details_drag.is_some() {
                motion::transition_ms(0, |t| t)
            } else {
                motion::transition_slow()
            },
            window,
            cx,
        );
        let mut row = div().relative().flex().flex_1().min_w_0().min_h_0().w_full();
        if details_target > 0. || details_width > 0.5 {
            // R2：开合进度驱动 24px 滑入/淡入；关闭期间保留绘制直到宽度归零。
            // 分母取当前生效目标（视口钳制后的值），否则窄窗下拖宽过会永久半透明/错位。
            let progress = if details_target > 0. {
                (details_width / details_target).clamp(0., 1.)
            } else if self.details_width > 0. {
                (details_width / self.details_width).clamp(0., 1.)
            } else {
                0.
            };
            let pane = self.details_pane(&p, px(details_width), progress, window, cx);
            // 外边距随进度从 0 长到纸面间距，开合时列表纸面宽度连续不跳变。
            let gap = px(f32::from(theme::paper_gap()) * progress);
            let slot = if overlay {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .pr(gap)
                    .pb(gap)
                    .flex()
                    .child(pane)
            } else {
                div().flex().flex_shrink_0().pr(gap).pb(gap).child(pane)
            };
            row = row.child(paper).child(slot);
        } else {
            row = row.child(paper);
        }
        row.into_any_element()
    }

    /// 右侧任务预览块：选中任务时挂独立 `DetailDrawer`（全字段可编辑），
    /// 手动打开但未选中时给空态提示卡。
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
        // 独立卡片外框：内容裁进圆角纸面卡，握把挂在不裁剪的外层上才能跨在左缘外。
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
            .opacity(progress)
            .child(
                div()
                    .size_full()
                    .rounded(px(theme::paper_radius()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .shadow(motion::paper_shadow(p.dark))
                    .overflow_hidden()
                    .child(inner),
            )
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
