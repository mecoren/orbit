//! 壳层控件：窗口按钮、页面页签、侧导航行、状态栏片段。
//!
//! 几何照 Argus `layout.rs`：标题栏 48、窗口按钮 46×32、导航行 36（选中
//! accent_soft + 左侧 3px 条）、状态栏 31（12px 字 + 上下 6/8）。顶部页签行
//! 已随「统计/回收站移入侧栏」撤销，`tab` 仅留作历史原语。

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
        // 与左侧工具按钮同一条垂直中线（标题栏 48 / 按钮 32）。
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
    // Argus 窗口三键的关闭档固定 Windows 红（theme.rs 库层 danger 覆盖），
    // 不随亮暗主题的 danger 语义色变化；字色恒白。
    let hover_bg = if destructive {
        gpui_kit::rgb(0xc42b1c).into()
    } else {
        palette.hover_strong
    };
    let hover_fg = if destructive {
        gpui_kit::white()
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

/// 页签：32 高、水平 12、13px；选中文字 ink。
///
/// 底部 16×3 指示条由 `page_bar` 统一绘制（单条 250ms 滑动），页签本身
/// 不再各画一份，否则切页时会出现两条指示条交叠。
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
    widgets::keyboard_focus(
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .h(px(theme::TAB_BAR_HEIGHT))
            .px(px(SPACE_LG))
            .rounded(px(RADIUS))
            .cursor_pointer()
            .text_size(crate::theme::font(FONT_SM))
            .font_weight(FontWeight(WEIGHT_MEDIUM))
            .text_color(text_color)
            .hover(move |style| style.bg(hover_bg).text_color(palette.ink))
            .active(move |style| style.bg(palette.press))
            .child(label),
        palette.accent,
    )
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
    // Argus 侧导航：选中 `hover_strong`（不是 accent_soft），行高 36、圆角 4。
    let bg = if active {
        palette.hover_strong
    } else {
        palette.hover.opacity(0.)
    };
    let fg = if active { palette.ink } else { palette.muted };
    let icon_color = color.unwrap_or(if active { palette.ink } else { palette.muted });

    let label: SharedString = label.into();
    let mut row = div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(SPACE_MD))
        .h(px(36.))
        .mx(px(theme::NAV_INSET))
        .px(px(SPACE_MD))
        .rounded(px(RADIUS))
        .bg(bg)
        .text_color(fg)
        .text_size(crate::theme::font(FONT_SM))
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(label.clone())
        .hover(move |style| {
            style
                .bg(if active {
                    palette.hover_strong
                } else {
                    palette.hover
                })
                .text_color(palette.ink)
        })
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
                .text_size(crate::theme::font(FONT_TINY))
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
                .top(px(10.))
                .bottom(px(10.))
                .w(px(3.))
                .rounded(px(2.))
                .bg(palette.accent),
        );
    }
    row = widgets::keyboard_focus(row, palette.accent);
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
        .text_size(crate::theme::font(FONT_TINY))
        .font_weight(FontWeight(WEIGHT_SEMIBOLD))
        .text_color(palette.faint)
        .child(label)
}

/// 状态栏片段：12px、faint、tabular。
pub fn status_item(palette: &Palette, text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(palette.faint)
        .child(text)
}

/// 状态栏 figure：标签 faint + 数值 muted（Argus `layout.rs:1431-1490`）。
pub fn status_figure(
    palette: &Palette,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .whitespace_nowrap()
        .text_size(crate::theme::font(FONT_XS))
        .text_color(palette.faint)
        .child(label.into())
        .child(div().text_color(palette.muted).child(value.into()))
}

/// 状态栏胶囊徽标：20 高、px8、1px 边框、999 圆角（Argus 版本号/权限徽标）。
///
/// `active` = 强调态（accent 8% 底 + accent 40% 边框 + accent 文字）；
/// 非活跃为普通 stroke 边框 + muted 文字。
pub fn status_badge(palette: &Palette, label: impl Into<SharedString>, active: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(px(20.))
        .my(px(-2.))
        .px(px(8.))
        .border_1()
        .border_color(if active {
            palette.accent.opacity(0.4)
        } else {
            palette.stroke
        })
        .rounded(px(RADIUS_PILL))
        .bg(if active {
            palette.accent.opacity(0.08)
        } else {
            palette.background.opacity(0.)
        })
        .text_size(crate::theme::font(FONT_XS))
        .text_color(if active {
            palette.accent
        } else {
            palette.muted
        })
        .whitespace_nowrap()
        .child(label.into())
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
                .text_size(crate::theme::font(FONT_XS))
                .font_weight(FontWeight(WEIGHT_SEMIBOLD))
                .text_color(palette.ink)
                .child(title),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(palette.muted)
                .child(hint),
        )
}
