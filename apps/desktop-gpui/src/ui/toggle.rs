//! 开关：Argus `widgets::toggle` 口径（开/关文字 + 40×20 轨道、12px 拇指、167ms 滑动）。
//!
//! 库 `Switch` 的几何/尺寸与 Argus 不同，设置页与详情统一改用这里。
//! 点击回调由调用方挂 `.on_click`；本原语只负责外观与滑动动画。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::motion;
use super::widgets;

/// 开/关文字 + 40×20 开关；`value` 决定文字、轨道底与拇指位置。
pub fn toggle(
    palette: &Palette,
    id: impl Into<SharedString>,
    value: bool,
    label: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let label: SharedString = label.into();
    // Argus 开关拇指：167ms `ease_move`（与指示条同曲线）。
    let offset = gpui_kit::base::motion::transition(
        (ElementId::Name(id.clone()), "toggle-thumb"),
        if value { 20. } else { 0. },
        motion::transition_ms(167, motion::ease_move()),
        window,
        cx,
    );
    let group: SharedString = format!("toggle-{id}").into();
    let fill = if value {
        palette.accent
    } else {
        palette.background.opacity(0.)
    };
    let border = if value { palette.accent } else { palette.muted };
    let thumb = if value {
        palette.on_accent
    } else {
        palette.muted
    };
    let hover_fill = crate::theme::brighter(palette.accent);

    let track = widgets::keyboard_focus(
        div()
            .id(ElementId::Name(id.clone()))
            .role(Role::Switch)
            .aria_label(label)
            .group(group.clone())
            .relative()
            .flex_shrink_0()
            .w(px(40.))
            .h(px(20.))
            .rounded(px(10.))
            .border_1()
            .border_color(border)
            .bg(fill)
            .cursor_pointer()
            .when(value, move |track| {
                track.hover(move |style| style.bg(hover_fill))
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(offset))
                    .w(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .id("toggle-thumb")
                            .size(px(12.))
                            .rounded_full()
                            .bg(thumb)
                            .group_hover(group.clone(), |style| style.size(px(14.)))
                            .group_active(group, |style| style.w(px(17.)).h(px(14.))),
                    ),
            ),
        palette.accent,
    );
    // Argus：轨道左侧常显「开/关」（min_w 26、gap 8）。
    div()
        .id(SharedString::from(format!("toggle-row-{id}")))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .min_w(px(26.))
                .text_size(crate::theme::font(12.))
                .text_color(if value { palette.ink } else { palette.muted })
                .child(if value { "开" } else { "关" }),
        )
        .child(track)
}
