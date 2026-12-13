//! 单行输入框承载（Argus `widgets::text_field` 口径）。
//!
//! `Field::Boxed`：高 32、水平 10、1px `stroke`、圆角 4、不透明控件底 +
//! 底部 `control_edge`；聚焦时底部换成 2px 强调线。
//! `Field::Bare`：高 36、无面；聚焦时 2px 强调焦点环（外扩 3px）。
//!
//! 页面只传 `gpui-component` 的 `Input`（`appearance(false).bordered(false)`），
//! 面与焦点态统一在这里绘制。

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::{RADIUS, SPACE_TEN};
use super::widgets;

/// 统一输入框：库默认 Medium 档是 14px，Argus 输入文字是 13px。
///
/// 所有页面用这个入口建 `Input`，不要再裸调 `Input::new`（会漏字号）。
pub fn input(state: &Entity<InputState>) -> Input {
    use gpui_kit::component::input::{Copy, Cut, Paste, SelectAll};
    let source = state.downgrade();
    Input::new(state)
        // 库默认右键菜单读的 catalog 缺中文；Argus widgets.rs 461-481 同款在
        // 本地装 Cut/Copy/Paste/SelectAll，禁用态按选区与可编辑性派生。
        .context_menu(move |menu, _, cx| {
            let Some(source) = source.upgrade() else {
                return menu;
            };
            let capabilities = source.read(cx).context_menu_capabilities();
            let editable = !capabilities.is_disabled() && !capabilities.is_readonly();
            let copyable = capabilities.is_copyable();
            menu.menu_with_disabled("剪切", !(editable && copyable), Box::new(Cut))
                .menu_with_disabled("复制", !copyable, Box::new(Copy))
                .menu_with_disabled("粘贴", !editable, Box::new(Paste))
                .separator()
                .menu("全选", Box::new(SelectAll))
        })
        .text_size(crate::theme::font(crate::theme::FONT_BASE))
        // 库内边距 10/8 会叠在面层 px10 之上（文字右移 10px）；Argus 输入元素
        // 显式清零（widgets.rs 869-873），水平留白只由面层给。
        .px(px(0.))
        .py(px(0.))
}

/// 输入框形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// `.input`：实心控件面 + 描边 + 底部强边。
    Boxed,
    /// 裸框：无面，聚焦时只画焦点环。
    Bare,
}

/// 输入框外框：`content` 通常是 `crate::ui::field::input(&state).appearance(false).bordered(false)`。
pub fn field(palette: &Palette, content: impl IntoElement, kind: FieldKind, focused: bool) -> Div {
    let (height, pad) = match kind {
        FieldKind::Boxed => (32., SPACE_TEN),
        // Argus widgets.rs 849：裸框水平内边距 11（实心框仍是 10）。
        FieldKind::Bare => (36., 11.),
    };
    let mut face = div()
        .relative()
        .h(px(height))
        .px(px(pad))
        .flex()
        .items_center()
        .rounded(px(RADIUS))
        .text_size(crate::theme::font(crate::theme::FONT_BASE))
        .child(content);
    match kind {
        FieldKind::Boxed => {
            face = face
                .border_1()
                .border_color(palette.stroke)
                // Argus widgets.rs 858：直接吃半透明 `control_face`（与按钮同源），
                // 不预先压到卡片层上，否则同屏输入框比按钮更深。
                .bg(palette.control);
            if focused {
                // Argus widgets.rs 875-879：框自己画 border，底部强调线画在
                // 「无 border 的外层」上（bottom_0）才能盖住框的 1px 描边；
                // 挂在框内部 bottom(-1) 时下半截会被 border 盖掉只剩 1px。
                div()
                    .relative()
                    .h(px(height))
                    .child(face)
                    .child(accent_edge(palette))
            } else {
                face.child(control_edge(palette))
            }
        }
        FieldKind::Bare => {
            if focused {
                face.child(focus_ring(palette))
            } else {
                face
            }
        }
    }
}

/// 底部强边（`control_edge`）：覆盖在 1px 描边之上的 1px 线。
pub fn control_edge(palette: &Palette) -> Div {
    div()
        .absolute()
        .left(px(3.))
        .right(px(3.))
        .bottom(px(-1.))
        .h(px(1.))
        .bg(palette.control_edge)
}

/// 聚焦强调底线：2px，左右各让 3px（Fluent 输入框同口径；画在外层无 border
/// 容器上，bottom_0 盖住框的 1px 描边）。
pub fn accent_edge(palette: &Palette) -> Div {
    div()
        .absolute()
        .left(px(3.))
        .right(px(3.))
        .bottom_0()
        .h(px(2.))
        .bg(palette.accent)
}

/// 焦点环：2px 强调色，外扩 3px，圆角 7（4px 圆角框的 `:focus-visible`）。
pub fn focus_ring(palette: &Palette) -> Div {
    let out = px(-3.);
    div()
        .absolute()
        .top(out)
        .bottom(out)
        .left(out)
        .right(out)
        .border_2()
        .border_color(palette.accent)
        .rounded(px(7.))
}

/// 输入框占位文案（13px、faint，盖在 Input 下层）。
pub fn placeholder(palette: &Palette, text: impl Into<SharedString>, left: f32, right: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(left))
        .right(px(right))
        .flex()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(crate::theme::font(crate::theme::FONT_BASE))
        .line_height(rems(1.25))
        .text_color(palette.faint)
        .child(text.into())
}

/// 搜索框的键帽提示（Ctrl+F），11px、1px `stroke_strong`、圆角 3。
pub fn search_hint(palette: &Palette, label: impl Into<SharedString>) -> Div {
    div()
        .px(px(5.))
        .border_1()
        .border_color(palette.stroke_strong)
        .rounded(px(3.))
        .text_size(crate::theme::font(11.))
        .text_color(palette.faint)
        .child(label.into())
}

/// 用 `widgets` 只为了让页面层不直接依赖 lucide 路径；保留再导出。
pub use widgets::icons;
