//! 控件工厂：页面只从这里取按钮、图标钮、胶囊、勾选框、卡片、空态。
//!
//! 视觉规格取飞书-inspired 设计语言：白底 + 1px 细线 + 圆角刻度
//! （按钮/输入框 8、卡片 12、标签 4）；主蓝只出现在可点控件与数据上。
//! 页面不直接拼 GPUI Kit 原生控件的皮肤，也不写控件级尺寸/颜色字面量。

#![allow(dead_code)] // 原语成套保留，按页面接线逐项消费。

use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::{
    CONTROL_HEIGHT, CONTROL_SMALL, FONT_CAPTION, FONT_SM, FONT_TINY, FONT_XS, ICON_MD, SPACE_LG,
    SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, WEIGHT_MEDIUM,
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

/// 键盘焦点视觉：2px 内描边焦点环 + 轻微降不透明（Arke/Argus 口径，
/// 不参与布局、不盖住填充与文字）。`focus_visible` 只在键盘导航后显示（鼠标
/// 点击不画）；Enter/Space 激活由官方 GPUI 转成同一 click 监听，`tab_index(0)`
/// 进入焦点链。
pub fn keyboard_focus(mut element: Stateful<Div>, accent: Hsla) -> Stateful<Div> {
    element = element.tab_index(0).focus_visible(move |style| {
        style
            .opacity(0.86)
            .shadow(super::motion::focus_ring(accent))
    });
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
    // 主操作 = 主蓝实心 8 圆角钮；次要 = 控件面 1px 细线；
    // 破坏性 = 控件面红字（不铺红色实底，避免比「取消」抢眼）。
    let plain_bg = palette.control;
    let (bg, fg, hover, active) = match kind {
        ButtonKind::Primary => (
            palette.accent,
            palette.on_accent,
            crate::theme::mix(palette.accent, palette.on_accent, 0.08),
            crate::theme::mix(palette.accent, palette.on_accent, 0.14),
        ),
        ButtonKind::Secondary => (plain_bg, palette.ink, palette.control_hover, palette.press),
        ButtonKind::Ghost => (
            palette.control.opacity(0.),
            palette.ink,
            palette.hover,
            palette.press,
        ),
        ButtonKind::Danger => (
            plain_bg,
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
            .rounded(px(palette.radius_button()))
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
            .font_weight(FontWeight(WEIGHT_MEDIUM))
            .whitespace_nowrap()
            .role(Role::Button)
            .aria_label(accessible_label)
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .active(move |style| style.bg(active).text_color(press_text))
            // Argus widgets.rs 978：按钮吞掉按下/点击，嵌套在可点击行内时
            // 不把动作冒泡成打开详情/切换选择（行尾星标/我的一天踩过）。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation()),
        palette.accent,
    )
}

/// 在途按钮：外观与 [`button`] 同档；`busy = true` 时左侧显示转圈 + `busy_label`，
/// 读屏标签同步切换。点击重入守卫仍由调用方在 handler 内负责（本原语只做呈现）。
pub fn button_busy(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    busy_label: impl Into<SharedString>,
    busy: bool,
    kind: ButtonKind,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let busy_label: SharedString = busy_label.into();
    let accessible: SharedString = if busy {
        busy_label.clone()
    } else {
        label.clone()
    };
    let spinner_color = match kind {
        ButtonKind::Primary => palette.on_accent,
        ButtonKind::Danger | ButtonKind::DangerGhost => palette.danger,
        ButtonKind::Secondary | ButtonKind::Ghost => palette.ink,
    };
    let face = button_face(palette, id, accessible, kind);
    if busy {
        face.child(super::spinner::spinner_colored(spinner_color, 14.))
            .child(busy_label)
    } else {
        face.child(label)
    }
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
            palette.accent,
            palette.on_accent,
            crate::theme::mix(palette.accent, palette.on_accent, 0.08),
            crate::theme::mix(palette.accent, palette.on_accent, 0.14),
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
            .rounded(px(palette.radius_button()))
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
            .rounded(px(crate::theme::radius_control()))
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

/// 折叠侧栏条目（飞书-inspired）：36×36 圆角 8；选中走浅蓝底 + 主蓝图标
/// （不再用实心蓝块），未选中 hover 出柔和灰底并转 ink。
pub fn rail_item(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    selected: bool,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let hover_id = id.clone();
    let bg = if selected {
        palette.accent_soft()
    } else {
        palette.hover.opacity(0.)
    };
    let fg = if selected {
        palette.accent
    } else {
        palette.muted
    };
    let hover = if selected {
        palette.accent_soft()
    } else {
        palette.hover
    };
    let hover_fg = if selected {
        palette.accent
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
            .rounded(px(crate::theme::radius_control()))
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

/// 标题栏/页签栏的动作图标钮（32×32，安静图标钮：透明底，hover 出浅灰面）。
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
            .rounded(px(crate::theme::radius_control()))
            // 飞书文档工具条：安静图标钮（透明底，hover 才出浅灰面）。
            .bg(palette.hover.opacity(0.))
            .text_color(palette.muted)
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover).text_color(palette.ink))
            .active(|style| style.bg(palette.press).text_color(palette.ink))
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

/// 标签/胶囊（飞书规范：圆角 4、12px Medium、浅底同色系深字，不描边不实心）。
pub fn pill(label: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .items_center()
        .h(px(20.))
        .px(px(SPACE_SM))
        .rounded(px(crate::theme::radius_chip()))
        .bg(bg)
        .text_color(fg)
        .text_size(crate::theme::font(FONT_TINY))
        .line_height(relative(1.4))
        .font_weight(FontWeight(WEIGHT_MEDIUM))
        .child(label)
}

/// 计数胶囊（列表页头「N 个任务」）：浅蓝底 + 主蓝字。
pub fn count_pill(palette: &Palette, label: impl Into<SharedString>) -> Div {
    pill(label, palette.accent_soft(), palette.accent)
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
                .rounded(px(crate::theme::radius_chip()))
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
        .rounded(px(crate::theme::radius_chip()))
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
    div()
        .size(px(6.))
        .rounded(px(crate::theme::radius_pill()))
        .bg(color)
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
    highlighted_text_weight(
        text,
        keyword,
        color,
        accent,
        size,
        strikethrough,
        FontWeight::NORMAL,
    )
}

/// 带基础字重的关键词高亮文本：普通列表双行标题用 medium，命中片段走半粗体，
/// 搜索时整行标题字重不跳变（未命中时退回普通文本并继承外层字重）。
#[allow(clippy::too_many_arguments)]
pub fn highlighted_text_weight(
    text: &str,
    keyword: &str,
    color: Hsla,
    accent: Hsla,
    size: f32,
    strikethrough: bool,
    weight: FontWeight,
) -> AnyElement {
    if keyword.is_empty() {
        return highlighted_ranges_weight(text, &[], color, accent, size, strikethrough, weight);
    }
    let ranges = crate::logic::highlight_ranges(text, keyword);
    highlighted_ranges_weight(text, &ranges, color, accent, size, strikethrough, weight)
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
    highlighted_ranges_weight(
        text,
        ranges,
        color,
        accent,
        size,
        strikethrough,
        FontWeight::NORMAL,
    )
}

#[allow(clippy::too_many_arguments)]
fn highlighted_ranges_weight(
    text: &str,
    ranges: &[std::ops::Range<usize>],
    color: Hsla,
    accent: Hsla,
    size: f32,
    strikethrough: bool,
    weight: FontWeight,
) -> AnyElement {
    let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> =
        Vec::with_capacity(ranges.len());
    for range in ranges {
        if range.start < range.end
            && range.end <= text.len()
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end)
        {
            highlights.push((
                range.clone(),
                HighlightStyle {
                    color: Some(accent),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    background_color: Some(accent.opacity(0.16)),
                    ..Default::default()
                },
            ));
        }
    }
    if highlights.is_empty() {
        return SharedString::from(text).into_any_element();
    }
    let font = crate::theme::fonts::ui_font();
    let default_style = TextStyle {
        color,
        font_family: font.family,
        font_features: font.features,
        font_fallbacks: font.fallbacks,
        font_size: px(size).into(),
        font_weight: weight,
        font_style: font.style,
        strikethrough: strikethrough.then(gpui_kit::StrikethroughStyle::default),
        ..Default::default()
    };
    StyledText::new(SharedString::from(text))
        .with_default_highlights(&default_style, highlights)
        .into_any_element()
}

/// 卡片容器（飞书文档纸）：12 圆角、白底、1px #DEE0E3 细线 + 极轻 0 1 2 阴影。
pub fn card(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(crate::theme::radius_card()))
        .border_1()
        .border_color(palette.stroke)
        .bg(palette.card())
        .overflow_hidden()
}

/// 纸面内嵌容器：无边框/无卡片背景，内容直接落在 paper 上（Arke 列表/页面主容器）。
pub fn sheet() -> Div {
    div().flex().flex_col().flex_1().min_h_0().min_w_0()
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

/// 空态（Arke 口径）：32px subtle 图标 + 15 muted 标题 + 12 subtle 说明居中。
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
        .child(icon(icon_path, 32., palette.faint))
        .child(
            div()
                .text_size(crate::theme::font(palette.empty_title_size()))
                .font_weight(FontWeight(WEIGHT_MEDIUM))
                .text_color(palette.muted)
                .child(title),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_size(crate::theme::font(FONT_XS))
                .text_color(palette.faint)
                .child(hint),
        )
}

/// 链接/行内文字钮（飞书：可点的链接文字一律主蓝）。
pub fn link_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let accessible = label.clone();
    keyboard_focus(
        div()
            .id(id)
            .flex()
            .items_center()
            .h(px(CONTROL_SMALL))
            .px(px(SPACE_SM))
            .rounded(px(crate::theme::radius_control()))
            .text_color(palette.accent)
            .text_size(crate::theme::font(FONT_SM))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(accessible)
            .hover(|style| style.bg(palette.accent_soft()))
            .active(|style| style.bg(palette.accent.opacity(0.16)))
            .child(label),
        palette.accent,
    )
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
        .rounded(px(crate::theme::radius_control()))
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
    pub const MONITOR: &str = "icons/monitor.svg";
    pub const COPY: &str = "icons/copy.svg";
    pub const LIGHTBULB: &str = "icons/lightbulb.svg";
    pub const FILTER: &str = "icons/funnel.svg";
    pub const SORT: &str = "icons/arrow-up-down.svg";
    pub const REFRESH: &str = "icons/refresh-cw.svg";
    pub const MINUS: &str = "icons/minus.svg";
    pub const PIN: &str = "icons/pin.svg";
    pub const WIN_MIN: &str = crate::assets::WIN_MIN;
    pub const WIN_MAX: &str = crate::assets::WIN_MAX;
    pub const WIN_RESTORE: &str = crate::assets::WIN_RESTORE;
    pub const WIN_CLOSE: &str = crate::assets::WIN_CLOSE;
    pub const WRAP: &str = "icons/text-wrap.svg";
    pub const PANEL: &str = "icons/panel-left.svg";
    pub const INBOX: &str = "icons/inbox.svg";
    pub const CIRCLE_CHECK: &str = "icons/circle-check-big.svg";
    pub const CIRCLE_DOT: &str = "icons/circle-dot.svg";
    pub const SUNRISE: &str = "icons/sunrise.svg";
    pub const CALENDAR_DAYS: &str = "icons/calendar-days.svg";
    pub const CALENDAR_CLOCK: &str = "icons/calendar-clock.svg";
    pub const CALENDAR_RANGE: &str = "icons/calendar-range.svg";
    pub const TIMER: &str = "icons/timer.svg";
    pub const TRIANGLE_ALERT: &str = "icons/triangle-alert.svg";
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
