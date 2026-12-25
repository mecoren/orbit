//! 控件工厂：页面只从这里取按钮、图标钮、胶囊、勾选框、卡片、空态。
//!
//! 视觉规格来自 Argus：控件高 32（按钮/输入框）、24（小图标钮/标签）、
//! 圆角 4（控件）与 8（卡片）、无阴影、无描边按钮底为 ink 遮罩。
//! 页面不直接拼 GPUI Kit 原生控件的皮肤，也不写控件级尺寸/颜色字面量。

#![allow(dead_code)] // 原语成套保留，按页面接线逐项消费。

use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{Palette, RADIUS, RADIUS_CARD, RADIUS_PILL};

use super::tokens::{
    CONTROL_HEIGHT, CONTROL_SMALL, FONT_CAPTION, FONT_LG, FONT_SM, FONT_TINY, FONT_XS, ICON_MD,
    SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, WEIGHT_MEDIUM, WEIGHT_SEMIBOLD,
};

/// 固定色图标（lucide 路径 + 尺寸 + 颜色）。
pub fn icon(path: impl Into<SharedString>, size: f32, color: Hsla) -> Icon {
    Icon::empty().path(path).size(px(size)).text_color(color)
}

/// 继承文字色的图标，用于按钮/行内。
pub fn glyph(path: impl Into<SharedString>, size: f32) -> Icon {
    Icon::empty().path(path).size(px(size))
}

/// 按钮外观档。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// 强调色实心（确定、添加）。
    Primary,
    /// 控件面（取消、次要动作）。
    Secondary,
    /// 透明底（工具栏、行内动作）。
    Ghost,
    /// 危险实心（删除确认）。
    Danger,
    /// 危险文字（行内删除，悬停才出底）。
    DangerGhost,
}

/// 键盘焦点视觉（与 `gpui-base 0.12` 控件同口径：`focus_visible` 时整体
/// `opacity 0.7`；见 `button.rs:627` / `switch.rs:648` / `checkbox.rs:582`）。
///
/// Argus 的手绘字段（输入框/搜索框）另有 2px 强调环（`widgets.rs:875-879`、
/// `layout.rs:1013-1019`），本仓由 `ui/field.rs` 单独承担；按钮/开关/选择钮/
/// 分段项/导航行只做整体降透明，不再画 3px 外扩光晕（A29-20）。
///
/// `focus_visible` 只在键盘导航后显示，鼠标点击不画（GPUI 按输入模态判定）。
/// Enter/Space 激活不需要另挂键位：官方 GPUI 已对聚焦元素把两键转成
/// `ClickEvent::Keyboard` 再派发同一批 click 监听，与 Argus 用
/// `base::Button` 的键盘语义等价；`tab_index(0)` 即进入焦点链。
pub fn keyboard_focus(mut element: Stateful<Div>, _accent: Hsla) -> Stateful<Div> {
    element = element
        .tab_index(0)
        .focus_visible(|style| style.opacity(0.7));
    element
}

/// 按钮：32 高、水平内边距 12、圆角 4、13px/400。
pub fn button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    button_face(palette, id, label.clone(), kind).child(label)
}

/// 按钮的公共皮：只搭外观与无障碍，子元素顺序由 `button` / `button_with_icon` 决定。
fn button_face(
    palette: &Palette,
    id: impl Into<ElementId>,
    accessible_label: SharedString,
    kind: ButtonKind,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    // Apple 规范：主操作 = 墨色玻璃胶囊；次要 = 玻璃胶囊；破坏性 = 浅灰底 + ember 字。
    let (bg, fg, hover, active) = match kind {
        ButtonKind::Primary => (
            if palette.dark {
                palette.accent.opacity(0.92)
            } else {
                palette.accent.opacity(0.86)
            },
            palette.on_accent,
            palette.accent,
            palette.accent.opacity(0.9),
        ),
        ButtonKind::Secondary => (
            palette.control,
            palette.ink,
            palette.control_hover,
            palette.press,
        ),
        ButtonKind::Ghost => (
            palette.control.opacity(0.),
            palette.ink,
            palette.hover,
            palette.press,
        ),
        ButtonKind::Danger => (
            palette.control,
            palette.danger,
            palette.control_hover,
            palette.press,
        ),
        ButtonKind::DangerGhost => (
            palette.control.opacity(0.),
            palette.danger,
            palette.danger.opacity(0.1),
            palette.danger.opacity(0.16),
        ),
    };
    // 按下时 Plain/Ghost 文字转 muted（Argus `.btn:active`）。
    let press_text = match kind {
        ButtonKind::Primary | ButtonKind::Danger | ButtonKind::DangerGhost => fg,
        ButtonKind::Secondary | ButtonKind::Ghost => palette.muted,
    };

    keyboard_focus(
        div()
            .id(id)
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(SPACE_MD))
            .h(px(CONTROL_HEIGHT))
            .px(px(SPACE_XL))
            .rounded(px(RADIUS_PILL))
            .border_1()
            .border_color(
                if matches!(kind, ButtonKind::Secondary | ButtonKind::Danger) {
                    palette.stroke
                } else {
                    palette.stroke.opacity(0.)
                },
            )
            .bg(bg)
            .text_color(fg)
            .text_size(crate::theme::font(FONT_SM))
            .font_weight(FontWeight(WEIGHT_SEMIBOLD))
            .whitespace_nowrap()
            .role(Role::Button)
            .aria_label(accessible_label)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active).text_color(press_text))
            .when(kind == ButtonKind::Secondary, |style| {
                style.relative().child(
                    div()
                        .absolute()
                        .left(px(3.))
                        .right(px(3.))
                        .bottom(px(-1.))
                        .h(px(1.))
                        .bg(palette.control_edge),
                )
            })
            // Argus widgets.rs 978：按钮吞掉按下/点击，嵌套在可点击行内时
            // 不把动作冒泡成打开详情/切换选择（行尾星标/我的一天踩过）。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation()),
        palette.accent,
    )
}

/// 带图标的按钮（图标 14px）。
///
/// Argus widgets.rs 972-977：任何带 glyph 的按钮 hover 都播一次图标动效
/// （与 `icon_button`/`toolbar_icon_button` 同口径）。
pub fn button_with_icon(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_path: &'static str,
    kind: ButtonKind,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let id: ElementId = id.into();
    let hover_id = id.clone();
    button_face(palette, id.clone(), label.clone(), kind)
        .on_hover(move |hovered, _, _| {
            if *hovered {
                super::icon_motion::hover(&hover_id);
            }
        })
        // Argus widgets.rs 973-977：图标在文字之前。
        .child(super::icon_motion::moving_icon(
            id, icon_path, ICON_MD, None,
        ))
        .child(label)
}

/// 小按钮（Argus `.btn.small`）：24 高、px8、12px、圆角 4。
///
/// Toast 动作、撤销条等紧凑场景用；与 `.btn` 同一 `button_face` 语义：
/// Plain 档控件面 + 1px stroke，Accent/Danger 实心无描边，Ghost/DangerGhost 透明面。
pub fn button_small(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let accessible = label.clone();
    let (bg, fg, hover, active, press_text) = match kind {
        ButtonKind::Primary => (
            if palette.dark {
                palette.accent.opacity(0.92)
            } else {
                palette.accent.opacity(0.86)
            },
            palette.on_accent,
            palette.accent,
            palette.accent.opacity(0.9),
            palette.on_accent,
        ),
        ButtonKind::Danger => (
            palette.control,
            palette.danger,
            palette.control_hover,
            palette.press,
            palette.danger,
        ),
        ButtonKind::Secondary => (
            palette.control,
            palette.ink,
            palette.control_hover,
            palette.press,
            palette.muted,
        ),
        ButtonKind::Ghost => (
            palette.control.opacity(0.),
            palette.ink,
            palette.hover,
            palette.press,
            palette.muted,
        ),
        ButtonKind::DangerGhost => (
            palette.control.opacity(0.),
            palette.danger,
            palette.danger.opacity(0.1),
            palette.danger.opacity(0.16),
            palette.danger,
        ),
    };
    let plain = matches!(kind, ButtonKind::Secondary | ButtonKind::Danger);
    keyboard_focus(
        div()
            .id(id)
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(SPACE_XS))
            .h(px(CONTROL_SMALL))
            .px(px(SPACE_LG))
            .rounded(px(RADIUS_PILL))
            // 所有档位画 1px 描边，仅 Plain 档着色（宽度恒定）。
            .border_1()
            .border_color(if plain {
                palette.stroke
            } else {
                palette.stroke.opacity(0.)
            })
            .bg(bg)
            .text_color(fg)
            .text_size(crate::theme::font(FONT_SM))
            .whitespace_nowrap()
            .role(Role::Button)
            .aria_label(accessible)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active).text_color(press_text))
            .when(plain, |style| {
                style.child(super::field::control_edge(palette))
            })
            // 同 `button_face`：小按钮也吞掉按下/点击，防嵌套行冒泡。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(label),
        palette.accent,
    )
}

/// 图标按钮：24 或 28 方形命中区、圆角 4、悬停出 ink 遮罩。
pub fn icon_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    size: f32,
    active: bool,
) -> Stateful<Div> {
    let (bg, fg) = if active {
        (palette.accent_soft(), palette.accent)
    } else {
        (palette.hover.opacity(0.), palette.muted)
    };
    let hover = if active {
        palette.accent_soft()
    } else {
        palette.hover
    };
    let hover_fg = if active { palette.accent } else { palette.ink };

    let id: ElementId = id.into();
    let hover_id = id.clone();
    keyboard_focus(
        div()
            .id(id.clone())
            .flex()
            .items_center()
            .justify_center()
            .role(Role::Button)
            .size(px(size))
            .rounded(px(RADIUS_PILL))
            .bg(bg)
            .text_color(fg)
            .cursor_pointer()
            .hover(move |style| style.bg(hover).text_color(hover_fg))
            .active(move |style| style.bg(palette.press).text_color(hover_fg))
            .on_hover(move |hovered, _, _| {
                if *hovered {
                    super::icon_motion::hover(&hover_id);
                }
            })
            // Argus `button_face`：图标钮同样吞掉按下/点击，行内不冒泡。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(super::icon_motion::moving_icon(
                id, icon_path, ICON_MD, None,
            )),
        palette.accent,
    )
}

/// 折叠侧栏条目（Apple 风格）：36×36 圆角 12；选中走墨色胶囊 + on_accent
/// （与展开态选中胶囊同口径），未选中 hover 出柔和灰底并转 ink。
pub fn rail_item(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    selected: bool,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let hover_id = id.clone();
    let bg = if selected {
        palette.accent
    } else {
        palette.hover.opacity(0.)
    };
    let fg = if selected {
        palette.on_accent
    } else {
        palette.muted
    };
    let hover = if selected {
        palette.accent
    } else {
        palette.hover
    };
    let hover_fg = if selected {
        palette.on_accent
    } else {
        palette.ink
    };
    keyboard_focus(
        div()
            .id(id.clone())
            .flex()
            .items_center()
            .justify_center()
            .w(px(36.))
            .h(px(36.))
            .rounded(px(RADIUS))
            .bg(bg)
            .text_color(fg)
            .role(Role::Button)
            .cursor_pointer()
            .hover(move |style| style.bg(hover).text_color(hover_fg))
            .active(move |style| style.bg(palette.press).text_color(hover_fg))
            .on_hover(move |hovered, _, _| {
                if *hovered {
                    super::icon_motion::hover(&hover_id);
                }
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(super::icon_motion::moving_icon(
                id, icon_path, ICON_MD, None,
            )),
        palette.accent,
    )
}

/// 标题栏/页签栏的动作图标钮（32×32，hover 出 control 面）。
pub fn toolbar_icon_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let hover_id = id.clone();
    keyboard_focus(
        div()
            .id(id.clone())
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .role(Role::Button)
            .size(px(32.))
            .rounded(px(RADIUS_PILL))
            // 规范：工具条动作 = 32 圆形玻璃钮（1px hairline + 透白面）。
            .border_1()
            .border_color(palette.stroke)
            .bg(palette.control)
            .text_color(palette.ink)
            .cursor_pointer()
            .hover(|style| style.bg(palette.control_hover))
            .active(|style| style.bg(palette.press).text_color(palette.muted))
            .on_hover(move |hovered, _, _| {
                if *hovered {
                    super::icon_motion::hover(&hover_id);
                }
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(super::field::control_edge(palette))
            .child(super::icon_motion::moving_icon(
                id, icon_path, ICON_MD, None,
            )),
        palette.accent,
    )
}

/// 胶囊标签：11px/500、水平 6、高 18、圆角 999。
pub fn pill(label: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .items_center()
        .h(px(18.))
        .px(px(SPACE_SM))
        .rounded(px(RADIUS_PILL))
        .bg(bg)
        .text_color(fg)
        .text_size(crate::theme::font(FONT_TINY))
        .font_weight(FontWeight(WEIGHT_MEDIUM))
        .child(label)
}

/// 计数胶囊（列表页头「N 个任务」）。
pub fn count_pill(palette: &Palette, label: impl Into<SharedString>) -> Div {
    pill(label, palette.hover, palette.muted)
}

/// 键帽（搜索框 Ctrl+F、快捷键提示）：一键一框，按 `+` 拆分组合键。
pub fn kbd(palette: &Palette, label: impl Into<SharedString>) -> Div {
    let label: SharedString = label.into();
    let parts: Vec<SharedString> = label
        .split('+')
        .map(|part| SharedString::from(part.trim().to_string()))
        .collect();
    div()
        .flex()
        .items_center()
        // Argus widgets.rs 1096-1130：px8 py2 / 底边 2px / r4 / 12px / gap4。
        .gap(px(4.))
        .children(parts.into_iter().map(|part| {
            div()
                .flex()
                .items_center()
                .py(px(2.))
                .px(px(8.))
                .rounded(px(4.))
                // Argus widgets.rs 1096-1122：四边 1px + 底边 2px，文字 ink。
                .border_1()
                .border_b_2()
                .border_color(palette.stroke_strong)
                .bg(palette.control)
                .text_color(palette.ink)
                .text_size(crate::theme::font(12.))
                .child(part)
        }))
}

/// 方形勾选框：18×18 / 4 圆角 / 2px 描边（Argus 通用勾选框）。
///
/// 未完成 = 优先级色描边；完成 = 强调色实底 + 白勾。表格视图的复选框
/// 必须与这里保持同一尺寸/圆角，否则两个视图切换时行首会跳一下。
pub fn checkbox(palette: &Palette, done: bool, ring: Hsla) -> Div {
    checkbox_sized(palette, done, ring, 18.)
}

/// 指定边长的勾选框（Argus 多选清单 18×18 档；勾 12px）。
pub fn checkbox_sized(palette: &Palette, done: bool, ring: Hsla, size: f32) -> Div {
    let mut base = div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(6.))
        .border_2();

    if done {
        base = base
            .border_color(palette.accent)
            .bg(palette.accent)
            .text_color(palette.on_accent)
            .child(glyph(
                "icons/check.svg",
                if size >= 20. { 13. } else { 12. },
            ));
    } else {
        base = base
            .border_color(ring)
            .bg(palette.card())
            .hover(move |style| style.border_color(palette.accent));
    }
    base
}

/// 优先级小圆点（6px）。
pub fn priority_dot(color: Hsla) -> Div {
    div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(color)
}

/// 进度线：高 3、圆角 2、底为 16% 强调色，前景为强调色（Argus dialogs.rs 943-951）。
pub fn progress(palette: &Palette, ratio: f32) -> Div {
    let ratio = ratio.clamp(0., 1.);
    div()
        .h(px(3.))
        .w_full()
        .rounded(px(2.))
        .bg(palette.accent.opacity(0.16))
        .child(
            div()
                .h(px(3.))
                .w(relative(ratio))
                .rounded(px(2.))
                .bg(palette.accent),
        )
}

/// 关键词高亮的单行文本（搜索浮层 / 列表过滤行共用）：命中片段用强调色 +
/// 半透明强调底 + 半粗体，其余保持原色；未命中时退回普通文本，避免无谓构造
/// styled runs。`strikethrough` 供已完成任务标题保持划线语义。
pub fn highlighted_text(
    text: &str,
    keyword: &str,
    color: Hsla,
    accent: Hsla,
    size: f32,
    strikethrough: bool,
) -> AnyElement {
    let ranges = crate::logic::highlight_ranges(text, keyword);
    highlighted_ranges(text, &ranges, color, accent, size, strikethrough)
}

/// 高亮原语：按给定字节区间（升序、落在字符边界）渲染强调片段。
///
/// 命令面板模糊匹配等非连续命中区间可直接复用；空区间或越界/非边界区间被忽略。
#[allow(clippy::too_many_arguments)]
pub fn highlighted_ranges(
    text: &str,
    ranges: &[std::ops::Range<usize>],
    color: Hsla,
    accent: Hsla,
    size: f32,
    strikethrough: bool,
) -> AnyElement {
    let ranges: Vec<std::ops::Range<usize>> = ranges
        .iter()
        .filter(|range| {
            range.start < range.end
                && range.end <= text.len()
                && text.is_char_boundary(range.start)
                && text.is_char_boundary(range.end)
        })
        .cloned()
        .collect();
    if ranges.is_empty() {
        return SharedString::from(text.to_string()).into_any_element();
    }
    let font = crate::theme::fonts::ui_font();
    let default_style = TextStyle {
        color,
        font_family: font.family,
        font_features: font.features,
        font_fallbacks: font.fallbacks,
        font_size: px(size).into(),
        font_weight: FontWeight::NORMAL,
        font_style: font.style,
        strikethrough: strikethrough.then(gpui_kit::StrikethroughStyle::default),
        ..Default::default()
    };
    let highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = ranges
        .into_iter()
        .map(|range| {
            (
                range,
                HighlightStyle {
                    color: Some(accent),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    background_color: Some(accent.opacity(0.16)),
                    ..Default::default()
                },
            )
        })
        .collect();
    StyledText::new(SharedString::from(text.to_string()))
        .with_default_highlights(&default_style, highlights)
        .into_any_element()
}

/// 卡片容器（Apple Level 1）：26pt 连续圆角、近不透明白、hairline、极轻阴影。
pub fn card(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(RADIUS_CARD))
        .border_1()
        .border_color(palette.stroke)
        .bg(palette.card())
        .shadow(vec![gpui_kit::BoxShadow {
            color: gpui_kit::hsla(0., 0., 0., if palette.dark { 0.30 } else { 0.05 }),
            offset: gpui_kit::point(px(0.), px(8.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        }])
        .overflow_hidden()
}

/// 1px 分隔线。
pub fn divider(palette: &Palette) -> Div {
    div().h(px(1.)).w_full().bg(palette.stroke)
}

/// 竖分隔线（页签栏控件之间，20 高）。
pub fn v_divider(palette: &Palette) -> Div {
    div()
        .w(px(1.))
        .h(px(20.))
        .mx(px(SPACE_SM))
        .bg(palette.stroke)
}

/// 分节标题：10px、大写感、faint、字距略宽。
pub fn section_label(palette: &Palette, label: impl Into<SharedString>) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .items_center()
        .h(px(28.))
        .px(px(SPACE_MD))
        .text_color(palette.muted)
        .text_size(crate::theme::font(FONT_XS))
        .font_weight(FontWeight(WEIGHT_MEDIUM))
        .child(label)
}

/// 空态：图标 36 + 标题 14 + 说明 12 居中。
pub fn empty_state(
    palette: &Palette,
    icon_path: &'static str,
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
) -> Div {
    let title: SharedString = title.into();
    let hint: SharedString = hint.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(SPACE_MD))
        .py(px(48.))
        .text_center()
        .child(icon(icon_path, 56., palette.faint.opacity(0.5)))
        .child(
            div()
                .text_size(crate::theme::font(FONT_LG))
                .font_weight(FontWeight(WEIGHT_SEMIBOLD))
                .text_color(palette.ink)
                .child(title),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_size(crate::theme::font(FONT_XS))
                .text_color(palette.muted)
                .child(hint),
        )
}

/// 行内动作文字钮（详情面板「复制」「展开」这类）。
pub fn link_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(CONTROL_SMALL))
        .px(px(SPACE_SM))
        .rounded(px(RADIUS))
        .text_color(palette.ink)
        .text_size(crate::theme::font(FONT_SM))
        .cursor_pointer()
        .hover(|style| style.bg(palette.hover))
        .child(label)
}

/// 详情面板的字段标签（10px CAPTION）。
pub fn field_label(palette: &Palette, label: impl Into<SharedString>) -> Div {
    let label: SharedString = label.into();
    div()
        .text_color(palette.faint)
        .text_size(crate::theme::font(FONT_CAPTION))
        .font_weight(FontWeight(WEIGHT_MEDIUM))
        .child(label)
}

/// 详情面板的值（12px，tabular）。
pub fn field_value(palette: &Palette, value: impl Into<SharedString>) -> Div {
    let value: SharedString = value.into();
    div()
        .text_color(palette.ink)
        .text_size(crate::theme::font(FONT_XS))
        .font_family(crate::theme::fonts::active_sans())
        .child(value)
}

/// 带 hover 的行容器基础：行高由调用方指定。
pub fn row(palette: &Palette, id: impl Into<ElementId>, height: f32) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(height))
        .hover(|style| style.bg(palette.hover))
}

/// 圆角 4 的浅底块（vitals 卡里的图标底、详情里的元信息块）。
pub fn chip_block(palette: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .h(px(CONTROL_SMALL))
        .px(px(SPACE_MD))
        .rounded(px(RADIUS))
        .bg(palette.control)
        .text_color(palette.muted)
        .text_size(crate::theme::font(FONT_XS))
}

/// 页面内容外边距：左右 12、顶部 8、底部 12（Argus 卡片行口径）。
pub fn page_padding(page: Div) -> Div {
    page.px(px(SPACE_XL)).pt(px(SPACE_LG)).pb(px(SPACE_XL))
}

/// 常用图标路径（与 GPUI Kit 内置 lucide 集对齐）。
pub mod icons {
    pub const PLUS: &str = "icons/plus.svg";
    pub const SEARCH: &str = "icons/search.svg";
    pub const CHECK: &str = "icons/check.svg";
    pub const X: &str = "icons/x.svg";
    pub const CHEVRON_DOWN: &str = "icons/chevron-down.svg";
    pub const CHEVRON_UP: &str = "icons/chevron-up.svg";
    pub const CHEVRON_RIGHT: &str = "icons/chevron-right.svg";
    pub const CHEVRONS_UP_DOWN: &str = "icons/chevrons-up-down.svg";
    pub const MORE: &str = "icons/ellipsis.svg";
    pub const STAR: &str = "icons/star.svg";
    pub const TRASH: &str = "icons/trash.svg";
    pub const CALENDAR: &str = "icons/calendar.svg";
    pub const CLOCK: &str = "icons/clock.svg";
    pub const TAG: &str = "icons/tag.svg";
    pub const FOLDER: &str = "icons/folder.svg";
    pub const MESSAGE: &str = "icons/message-square.svg";
    pub const ARCHIVE: &str = "icons/archive.svg";
    pub const ARCHIVE_RESTORE: &str = "icons/archive-restore.svg";
    pub const LIST: &str = "icons/list.svg";
    pub const KANBAN: &str = "icons/columns-3.svg";
    pub const TABLE: &str = "icons/table.svg";
    pub const MATRIX: &str = "icons/layout-grid.svg";
    pub const SETTINGS: &str = "icons/settings.svg";
    pub const INFO: &str = "icons/info.svg";
    pub const SUN: &str = "icons/sun.svg";
    pub const MOON: &str = "icons/moon.svg";
    pub const COPY: &str = "icons/copy.svg";
    pub const LIGHTBULB: &str = "icons/lightbulb.svg";
    pub const FILTER: &str = "icons/funnel.svg";
    pub const SORT: &str = "icons/arrow-up-down.svg";
    pub const REFRESH: &str = "icons/refresh-cw.svg";
    pub const MINUS: &str = "icons/minus.svg";
    pub const PIN: &str = "icons/pin.svg";
    pub const WRAP: &str = "icons/text-wrap.svg";
    pub const PANEL: &str = "icons/panel-left.svg";
    pub const INBOX: &str = "icons/inbox.svg";
    pub const CIRCLE_CHECK: &str = "icons/circle-check-big.svg";
    pub const CIRCLE_DOT: &str = "icons/circle-dot.svg";
    pub const SUNRISE: &str = "icons/sunrise.svg";
    pub const CALENDAR_DAYS: &str = "icons/calendar-days.svg";
    pub const CALENDAR_CLOCK: &str = "icons/calendar-clock.svg";
    pub const CALENDAR_RANGE: &str = "icons/calendar-range.svg";
}

/// 兼容包装：标题栏图标钮（active 时强调色图标，控件面不变）。
pub fn titlebar_icon_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    active: bool,
) -> Stateful<Div> {
    toolbar_icon_button(palette, id, icon_path)
        .when(active, |style| style.text_color(palette.accent))
}
