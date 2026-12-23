//! 无头交互行为：用 gpui 的 TestAppContext 真派发键盘事件，校验原语行为。
//!
//! B4 的结论不能再只靠源码假设：聚焦的按钮按 Enter/Space 必须走同一 `on_click`
//! （gpui 的 KeyboardClickEvent 路径），其它键不得触发。

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Context, FocusHandle, IntoElement, KeyUpEvent, PlatformInput, Render, TestAppContext, Window,
    div, point, px,
};
use orbit_gpui::theme::Palette;
use orbit_gpui::ui::menu::{MenuAnchor, MenuHost, MenuItem};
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

/// 右键/页头共用菜单：Down 跳过禁用项、Enter 触发且关闭（Argus 菜单键盘口径）。
#[gpui::test]
fn menu_keyboard_navigation_activates_enabled_item(cx: &mut TestAppContext) {
    let activated = Rc::new(Cell::new(None::<usize>));
    let (host, cx) = cx.add_window_view(|window, cx| MenuHost::new(window, cx));

    let items = vec![
        MenuItem::new("第一项").on_click({
            let activated = activated.clone();
            move |_, _| activated.set(Some(0))
        }),
        MenuItem::new("禁用项").disabled(true),
        MenuItem::new("第二项").on_click({
            let activated = activated.clone();
            move |_, _| activated.set(Some(2))
        }),
    ];
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        host.update(cx, |host, cx| {
            host.open(
                MenuAnchor::Point(point(px(24.), px(24.))),
                items,
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });
    assert!(
        cx.update(|_, cx| host.read(cx).is_open()),
        "菜单应处于展开态"
    );

    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("enter");
    assert_eq!(activated.get(), Some(2), "Down 应跳过禁用项并命中第二项");
    assert!(
        !cx.update(|_, cx| host.read(cx).is_open()),
        "激活条目后菜单应关闭"
    );
}

/// 子菜单：→ 展开并把键盘焦点放到首个子项，Enter 触发子项动作。
#[gpui::test]
fn menu_keyboard_opens_submenu_and_activates_child(cx: &mut TestAppContext) {
    let activated = Rc::new(Cell::new(false));
    let (host, cx) = cx.add_window_view(|window, cx| MenuHost::new(window, cx));

    let items = vec![
        MenuItem::new("普通项"),
        MenuItem::new("更多").children(vec![MenuItem::new("子项").on_click({
            let activated = activated.clone();
            move |_, _| activated.set(true)
        })]),
    ];
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        host.update(cx, |host, cx| {
            host.open(
                MenuAnchor::Point(point(px(24.), px(24.))),
                items,
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("right");
    cx.simulate_keystrokes("enter");
    assert!(activated.get(), "子项动作应由键盘 Enter 触发");
    assert!(
        !cx.update(|_, cx| host.read(cx).is_open()),
        "激活子项后整棵菜单应关闭"
    );
}

/// Esc 只关闭菜单，不触发任何条目（弹层不泄漏到页面）。
#[gpui::test]
fn menu_escape_closes_without_action(cx: &mut TestAppContext) {
    let activated = Rc::new(Cell::new(false));
    let (host, cx) = cx.add_window_view(|window, cx| MenuHost::new(window, cx));

    let items = vec![MenuItem::new("危险项").on_click({
        let activated = activated.clone();
        move |_, _| activated.set(true)
    })];
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        host.update(cx, |host, cx| {
            host.open(
                MenuAnchor::Point(point(px(24.), px(24.))),
                items,
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("escape");
    assert!(!activated.get(), "Esc 不得触发条目动作");
    assert!(
        !cx.update(|_, cx| host.read(cx).is_open()),
        "Esc 应关闭菜单"
    );
}

/// A29-11：选择浮层的键盘路径由宿主 `handle_key` 承担（焦点由触发钮保留）。
#[gpui::test]
fn select_host_steps_and_picks_with_keyboard(cx: &mut TestAppContext) {
    use orbit_gpui::ui::select::{SelectHost, SelectOption};

    let picked = Rc::new(Cell::new(None::<usize>));
    let (host, cx) = cx.add_window_view(|_window, _cx| SelectHost::new());
    let options = vec![
        SelectOption::new("第一项", true),
        SelectOption::new("第二项", false),
        SelectOption::new("第三项", false),
    ];
    let pick = picked.clone();
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        host.update(cx, |host, cx| {
            host.open(
                gpui::Bounds {
                    origin: point(px(24.), px(24.)),
                    size: gpui::size(px(120.), px(32.)),
                },
                options,
                0,
                Rc::new(move |index, _, _| pick.set(Some(index))),
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });
    assert!(
        cx.update(|_, cx| host.read(cx).is_open()),
        "listbox 应处于展开态"
    );

    cx.update(|window, cx| {
        host.update(cx, |host, cx| {
            assert!(host.handle_key("down", window, cx), "↓ 应被宿主消费");
            assert!(host.handle_key("end", window, cx), "End 应被宿主消费");
            assert!(host.handle_key("enter", window, cx), "Enter 应选中并收起");
        });
    });
    assert_eq!(picked.get(), Some(2), "End 应把高亮移到最后一项");
    assert!(
        !cx.update(|window, cx| host.update(cx, |host, cx| host.handle_key("down", window, cx))),
        "选中后 83ms 收起窗内不再消费键"
    );
}

/// 分数 DPI（125%/150%/175%/200%）下原语仍可绘制、缩放因子按设置生效。
#[gpui::test]
fn fractional_scale_factors_keep_primitives_drawable(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| CounterView {
        clicks: Rc::new(Cell::new(0)),
        focus: cx.focus_handle(),
    });
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0] {
            window.set_scale_factor(scale);
            window.draw(cx).clear(cx);
            assert!(
                (window.scale_factor() - scale).abs() < 1e-6,
                "缩放因子应保持 {scale}，实际 {}",
                window.scale_factor()
            );
            assert!(
                window.viewport_size().width > px(0.),
                "分数 DPI {scale} 视口宽度不得坍缩"
            );
        }
        // 画回 1.0 后再释放视图，确认视图在多次分数缩放后仍可读。
        window.set_scale_factor(1.0);
        window.draw(cx).clear(cx);
        let _ = view.read(cx);
    });
}
