//! 共享 select 下拉（A9）：当前值按钮 + 根级菜单浮层。
//!
//! 与 Argus `widgets::select` 的差异：列表复用 [`super::menu::MenuHost`]
//! （已有键盘 ↑/↓/Home/End/Enter/Esc、勾选态与外部点击关闭），本模块只负责
//! 「按钮形态 + 当前值 + 打开锚点」，避免每个设置项/表头各自手拼 ghost 按钮。
//!
//! 焦点不进入列表：`MenuHost` 打开后自持焦点，选中即关闭并执行回调。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::menu::{self, MenuAnchor, MenuItem};
use super::tokens::{FONT_XS, RADIUS, SPACE_MD, SPACE_SM};
use super::widgets;

/// 一个选项：文案 + 是否当前档（当前档打勾且禁点）。
#[derive(Clone, Debug)]
pub struct SelectOption {
    pub label: SharedString,
    pub checked: bool,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
            disabled: checked,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 当前值按钮：透明底，hover 出浅面，右侧双箭头；点击从指针位置展开菜单。
///
/// `on_pick` 收到被点选项在 `options` 中的下标（当前档 disabled，不会被调）。
pub fn select_button(
    p: &Palette,
    id: impl Into<ElementId>,
    current: impl Into<SharedString>,
    options: Vec<SelectOption>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let current: SharedString = current.into();
    let accessible = current.clone();
    let hover = p.hover;
    let press = p.press;
    let on_pick = std::rc::Rc::new(on_pick);
    let menu_items: Vec<MenuItem> = options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let mut item = MenuItem::new(option.label.clone())
                .checked(option.checked)
                .disabled(option.disabled);
            if !option.disabled {
                let on_pick = on_pick.clone();
                item = item.on_click(move |window, cx| on_pick(index, window, cx));
            }
            item
        })
        .collect();

    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .h(px(24.))
        .px(px(SPACE_MD))
        .rounded(px(RADIUS))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.ink)
        .role(Role::ComboBox)
        .aria_label(accessible)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press))
        .child(current)
        .child(widgets::glyph("icons/chevrons-up-down.svg", 12.))
        .on_click(move |event: &ClickEvent, window, cx| {
            let position = match event {
                ClickEvent::Mouse(click) => click.down.position,
                _ => window.mouse_position(),
            };
            menu::open_global(MenuAnchor::Point(position), menu_items.clone(), window, cx);
        })
}
