//! 壳层控件：窗口按钮、页面页签、侧导航行、状态栏片段。
//!
//! 几何照 Argus `layout.rs`：标题栏 48、窗口按钮 46×32、页签行 32（选中
//! 底部 3px 强调条）、导航行 30（选中 accent_soft + 左侧 3px 条）、状态栏 24。

#![allow(dead_code)]

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

use super::tokens::{
    FONT_SM, FONT_TINY, FONT_XS, ICON_MD, RADIUS, RADIUS_PILL, SPACE_LG, SPACE_MD, SPACE_SM,
    WEIGHT_MEDIUM, WEIGHT_SEMIBOLD,
};
use super::widgets::{self, icons};

/// 窗口右上三枚按钮（46×32）：拖动/最大化/最小化/关闭交给系统命中测试。
pub fn caption_buttons(palette: &Palette, maximized: bool) -> Div {
    div()
        .flex()
        .items_center()
        .h_full()
        .on_mouse_down(MouseButton::Left, |_, _, _| {})
        .child(window_control(
            "caption-min",
            icons::MINUS,
            false,
            WindowControlArea::Min,
            palette,
        ))
        .child(window_control(
            "caption-max",
            if maximized {
                icons::COPY
            } else {
                "icons/square.svg"
            },
            false,
            WindowControlArea::Max,
            palette,
        ))
        .child(window_control(
            "caption-close",
            icons::X,
            true,
            WindowControlArea::Close,
            palette,
        ))
}

fn window_control(
    id: &'static str,
    icon_path: &'static str,
    destructive: bool,
    area: WindowControlArea,
    palette: &Palette,
) -> AnyElement {
    let hover_bg = if destructive {
        palette.danger
    } else {
        palette.hover_strong
    };
    let hover_fg = if destructive {
        palette.on_danger
    } else {
        palette.ink
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(theme::CAPTION_BUTTON_WIDTH))
        .h(px(theme::CAPTION_BUTTON_HEIGHT))
        .cursor_pointer()
        .text_color(palette.muted)
        .window_control_area(area)
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .child(widgets::glyph(icon_path, 14.))
        .into_any_element()
}

/// 页签：32 高、水平 12、13px；选中文字 ink + 底部 3px 强调条。
pub fn tab(
    palette: &Palette,
    id: &'static str,
    label: &'static str,
    active: bool,
) -> Stateful<Div> {
    let text_color = if active { palette.ink } else { palette.muted };
    let hover_bg = if active {
        palette.hover_strong
    } else {
        palette.hover
    };
    let mut root = div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .h(px(theme::TAB_BAR_HEIGHT))
        .px(px(SPACE_LG))
        .rounded(px(RADIUS))
        .cursor_pointer()
        .text_size(px(FONT_SM))
        .font_weight(FontWeight(WEIGHT_MEDIUM))
        .text_color(text_color)
        .hover(move |style| style.bg(hover_bg).text_color(palette.ink))
        .active(move |style| style.bg(palette.press))
        .child(label);

    if active {
        // Argus `navigationIndicatorWidth` = 16：选中条只占页签中心 16px，
        // 不是整宽下划线（layout.rs 的 page-navigation-indicator）。
        root = root.child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .bottom(px(0.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .w(px(16.))
                        .h(px(3.))
                        .rounded(px(RADIUS_PILL))
                        .bg(palette.accent),
                ),
        );
    }
    root
}

/// 侧导航行：30 高、圆角 6；选中 accent_soft + 左 3px 强调条。
pub fn nav_row(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<SharedString>,
    count: Option<i64>,
    active: bool,
    color: Option<Hsla>,
) -> Stateful<Div> {
    let bg = if active {
        palette.accent_soft()
    } else {
        palette.hover.opacity(0.)
    };
    let fg = if active { palette.ink } else { palette.muted };
    let icon_color = color.unwrap_or(if active {
        palette.accent
    } else {
        palette.muted
    });

    let label: SharedString = label.into();
    let mut row = div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(SPACE_MD))
        .h(px(30.))
        .mx(px(theme::NAV_INSET))
        .px(px(SPACE_MD))
        .rounded(px(6.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(FONT_SM))
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(label.clone())
        .hover(move |style| style.bg(palette.hover).text_color(palette.ink))
        .child(widgets::icon(icon_path, ICON_MD, icon_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight(if active {
                    WEIGHT_SEMIBOLD
                } else {
                    WEIGHT_MEDIUM
                }))
                .child(label),
        );

    if let Some(count) = count {
        row = row.child(
            div()
                .flex_shrink_0()
                .text_size(px(FONT_TINY))
                .text_color(if active {
                    palette.accent
                } else {
                    palette.faint
                })
                .child(count.to_string()),
        );
    }

    if active {
        row = row.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(7.))
                .bottom(px(7.))
                .w(px(3.))
                .rounded(px(RADIUS_PILL))
                .bg(palette.accent),
        );
    }
    row
}

/// 侧导航的分组标题（视图 / 项目）。
pub fn nav_section(palette: &Palette, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(28.))
        .px(px(SPACE_LG))
        .text_size(px(FONT_TINY))
        .font_weight(FontWeight(WEIGHT_SEMIBOLD))
        .text_color(palette.faint)
        .child(label)
}

/// 状态栏片段：11px、faint、tabular。
pub fn status_item(palette: &Palette, text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .text_size(px(FONT_TINY))
        .text_color(palette.faint)
        .child(text)
}

/// 状态栏点分隔。
pub fn status_dot(palette: &Palette) -> Div {
    div()
        .size(px(3.))
        .rounded(px(RADIUS_PILL))
        .bg(palette.faint.opacity(0.6))
}

/// 空页占位（未选择页签/未实现页）。
pub fn placeholder_page(
    palette: &Palette,
    title: &'static str,
    hint: impl Into<SharedString>,
) -> Div {
    let hint: SharedString = hint.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(SPACE_SM))
        .py(px(64.))
        .child(
            div()
                .text_size(px(FONT_XS))
                .font_weight(FontWeight(WEIGHT_SEMIBOLD))
                .text_color(palette.ink)
                .child(title),
        )
        .child(
            div()
                .text_size(px(FONT_TINY))
                .text_color(palette.muted)
                .child(hint),
        )
}
