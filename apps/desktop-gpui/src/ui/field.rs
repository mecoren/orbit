//! 单行输入框承载（飞书-inspired 口径）。
//!
//! `Field::Boxed`：高 32、水平 10、1px `stroke`、圆角 8、白底控件面；聚焦时
//! 1px 描边转主蓝。`Field::Bare`：高 36、无面；聚焦时 2px 强调焦点环。
//!
//! 页面只传 `gpui-component` 的 `Input`（`appearance(false).bordered(false)`），
//! 面与焦点态统一在这里绘制。

use ::gpui::EntityInputHandler as _;
use gpui_kit::component::input::{Input, InputState, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::SPACE_TEN;
use super::widgets;

/// IME 组合态下收到 Esc：先取消组合（unmark 候选文本）并返回 true。
///
/// 与 gpui-base `InputState::escape` 的组合态分支同口径；调用方必须在该键被消费时
/// 不再触发关闭抽屉 / 清空搜索 / 放弃草稿等外层行为（R84：中文候选回车与 Esc 都不得
/// 越过组合态）。
pub fn cancel_input_composition(
    input: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if !input.read(cx).is_composing() {
        return false;
    }
    input.update(cx, |state, cx| state.unmark_text(window, cx));
    true
}

/// 多行输入框（Textarea）的 IME 组合态 Esc 口径，同 [`cancel_input_composition`]。
pub fn cancel_textarea_composition(
    textarea: &Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if !textarea.read(cx).is_composing() {
        return false;
    }
    textarea.update(cx, |state, cx| state.unmark_text(window, cx));
    true
}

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
        .rounded(px(crate::theme::radius_control()))
        .text_size(crate::theme::font(crate::theme::FONT_BASE))
        .child(content);
    match kind {
        FieldKind::Boxed => {
            face = face
                .border_1()
                .border_color(if focused {
                    palette.accent
                } else {
                    palette.stroke
                })
                .bg(palette.control);
            face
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

/// 焦点环：2px 主蓝，外扩 3px，圆角取控件圆角 + 3。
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
        .rounded(px(crate::theme::radius_control() + 3.))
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

/// 搜索框的键帽提示（Ctrl+F），11px、1px `stroke_strong`、圆角 4。
pub fn search_hint(palette: &Palette, label: impl Into<SharedString>) -> Div {
    div()
        .px(px(5.))
        .border_1()
        .border_color(palette.stroke_strong)
        .rounded(px(crate::theme::radius_chip()))
        .text_size(crate::theme::font(11.))
        .text_color(palette.faint)
        .child(label.into())
}

/// 用 `widgets` 只为了让页面层不直接依赖 lucide 路径；保留再导出。
pub use widgets::icons;
