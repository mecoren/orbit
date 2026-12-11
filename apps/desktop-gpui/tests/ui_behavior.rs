//! 无头交互行为：用 gpui 的 TestAppContext 真派发键盘事件，校验原语行为。
//!
//! B4 的结论不能再只靠源码假设：聚焦的按钮按 Enter/Space 必须走同一 `on_click`
//! （vendor gpui-pre 的 KeyboardClickEvent 路径），其它键不得触发。

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Context, FocusHandle, IntoElement, KeyUpEvent, PlatformInput, Render, TestAppContext, Window,
    div,
};
use orbit_gpui::theme::Palette;
use orbit_gpui::ui::widgets::{self, ButtonKind};

struct CounterView {
    clicks: Rc<Cell<usize>>,
    focus: FocusHandle,
}

impl Render for CounterView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(false);
        let clicks = self.clicks.clone();
        div().child(
            widgets::button(&palette, "test-button", "OK", ButtonKind::Primary)
                .track_focus(&self.focus)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
        )
    }
}

#[gpui::test]
fn enter_and_space_activate_focused_button(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view(|_, cx| CounterView {
        clicks: clicks.clone(),
        focus: cx.focus_handle(),
    });
    // 先画一帧让按钮进入元素树/hitbox，再聚焦并重绘；键盘点击监听在
    // “已聚焦元素”的布局阶段注册（vendor div.rs 3266-3305）。
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    let focus = cx.update(|_, cx| view.read(cx).focus.clone());
    cx.update(|window, cx| {
        window.focus(&focus, cx);
        window.activate_window();
        window.draw(cx).clear(cx);
    });

    assert!(
        cx.update(|window, cx| window.focused(cx).as_ref() == Some(&focus)),
        "按钮应拿到键盘焦点"
    );

    // TestAppContext 的 simulate_keystrokes 只派发 KeyDown；vendor 的按钮激活
    // 在 KeyUp 上，因此成对派发 down + up。
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| {
        window.dispatch_event(
            PlatformInput::KeyUp(KeyUpEvent {
                keystroke: gpui::Keystroke::parse("enter").unwrap(),
            }),
            cx,
        );
    });
    assert_eq!(clicks.get(), 1, "Enter 应触发一次 on_click");

    cx.simulate_keystrokes("space");
    cx.update(|window, cx| {
        window.dispatch_event(
            PlatformInput::KeyUp(KeyUpEvent {
                keystroke: gpui::Keystroke::parse("space").unwrap(),
            }),
            cx,
        );
    });
    assert_eq!(clicks.get(), 2, "Space 应触发一次 on_click");

    cx.simulate_keystrokes("a");
    assert_eq!(clicks.get(), 2, "普通字母不得触发按钮");
}
