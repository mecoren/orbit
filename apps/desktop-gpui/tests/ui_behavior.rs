//! 无头交互行为：用 gpui 的 TestAppContext 真派发键盘事件，校验原语行为。
//!
//! B4 的结论不能再只靠源码假设：聚焦的按钮按 Enter/Space 必须走同一 `on_click`
//! （gpui 的 KeyboardClickEvent 路径），其它键不得触发。

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, KeyUpEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Render, ScrollDelta, ScrollEvent,
    ScrollHandle, ScrollSource, Subscription, TestAppContext, TouchPhase, Window, div, point, px,
};
use orbit_gpui::theme::Palette;
use orbit_gpui::ui::menu::{MenuAnchor, MenuHost, MenuHostGlobal, MenuItem};
use orbit_gpui::ui::modal::ModalClose as _;
use orbit_gpui::ui::splitter::{self, ResizeGuide, SplitPointer, SplitPreview, SplitSide};
use orbit_gpui::ui::widgets::{self, ButtonKind};
use orbit_gpui::views::command_palette::{Command, CommandEvent, CommandPalette};
use orbit_gpui::views::date_picker::{DatePicker, DatePickerEvent};
use orbit_gpui::views::search::{SearchEvent, SearchOverlay};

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

/// 菜单指针悬停辅助：推进测试调度器时钟让子菜单 180ms 延时到期，再重绘。
fn settle_menu_hover(cx: &mut gpui::VisualTestContext, millis: u64) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(millis));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// 二级菜单归属判定：指针从「优先级：高」行移到「修改标签」行后，应展开新行的
/// 标签子菜单；旧行的 hover(false) 后到不得把待展开项抢回旧行。
#[gpui::test]
fn menu_hover_switches_to_new_rows_submenu(cx: &mut TestAppContext) {
    let activated = Rc::new(Cell::new(None::<&'static str>));
    let (host, cx) = cx.add_window_view(|window, cx| MenuHost::new(window, cx));

    let priority_children = ["无", "低", "中", "高", "紧急", "立即处理"]
        .into_iter()
        .map(|label| {
            let activated = activated.clone();
            MenuItem::new(label).on_click(move |_, _| {
                activated.set(Some("priority"));
            })
        })
        .collect();
    let items = vec![
        MenuItem::new("打开详情"),
        MenuItem::new("优先级：高").children(priority_children),
        MenuItem::new("修改标签").children(vec![MenuItem::new("标签A").on_click({
            let activated = activated.clone();
            move |_, _| activated.set(Some("tag"))
        })]),
        MenuItem::new("删除任务"),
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

    // 悬停「优先级：高」（行 1 中心 y=74）并等子菜单展开。
    cx.update(|window, cx| dispatch_pointer_move(window, 40., 74., false, cx));
    settle_menu_hover(cx, 300);
    // 下移到「修改标签」（行 2 中心 y=104）。
    cx.update(|window, cx| dispatch_pointer_move(window, 40., 104., false, cx));
    settle_menu_hover(cx, 300);

    // 直接点击当前已渲染子菜单区域（x=182 起，行 2 对应的首项中心 y≈104）：
    // 不先派发 MouseMove，避免移动本身改变悬停状态，测的就是「此刻展开的是哪张子菜单」。
    cx.update(|window, cx| {
        dispatch_pointer_down(window, 200., 104., 1, cx);
        dispatch_pointer_up(window, 200., 104., cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        activated.get(),
        Some("tag"),
        "悬停「修改标签」后应展开标签子菜单，而非仍展示「优先级」子菜单"
    );
}

/// 子菜单内部移动：从一项滑到另一项后子菜单保持展开，点击新项触发其动作。
#[gpui::test]
fn menu_hover_within_submenu_keeps_it_open(cx: &mut TestAppContext) {
    let activated = Rc::new(Cell::new(None::<&'static str>));
    let (host, cx) = cx.add_window_view(|window, cx| MenuHost::new(window, cx));

    let items = vec![
        MenuItem::new("优先级").children(vec![
            MenuItem::new("高").on_click({
                let activated = activated.clone();
                move |_, _| activated.set(Some("high"))
            }),
            MenuItem::new("低").on_click({
                let activated = activated.clone();
                move |_, _| activated.set(Some("low"))
            }),
        ]),
        MenuItem::new("删除任务"),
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

    // 悬停主行 0（中心 y=44）展开子菜单。
    cx.update(|window, cx| dispatch_pointer_move(window, 40., 44., false, cx));
    settle_menu_hover(cx, 300);
    // 移入子菜单首项（y=44），再滑到次项（y=74）。
    cx.update(|window, cx| dispatch_pointer_move(window, 200., 44., false, cx));
    settle_menu_hover(cx, 300);
    cx.update(|window, cx| dispatch_pointer_move(window, 200., 74., false, cx));
    settle_menu_hover(cx, 300);

    cx.update(|window, cx| {
        dispatch_pointer_down(window, 200., 74., 1, cx);
        dispatch_pointer_up(window, 200., 74., cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        activated.get(),
        Some("low"),
        "子菜单内移动后应保持展开，点击次项应触发其动作"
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

/// 长列表选择浮层：选项超出可视高度时滚轮应能滚动到后续项（不能"滑不动"）。
#[gpui::test]
fn select_host_long_list_scrolls_with_wheel(cx: &mut TestAppContext) {
    use orbit_gpui::ui::select::{SelectHost, SelectOption};

    let picked = Rc::new(Cell::new(None::<usize>));
    let (host, cx) = cx.add_window_view(|_window, _cx| SelectHost::new());
    let options: Vec<SelectOption> = (0..40)
        .map(|index| SelectOption::new(format!("选项 {index:02}"), index == 0))
        .collect();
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
    // 等 167ms 入场动画落定后再派发滚轮。
    std::thread::sleep(std::time::Duration::from_millis(220));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });

    // 向下滚 3 行：首项（已选中）移出原位置，原坐标应落到后续选项。
    cx.update(|window, cx| {
        dispatch_scroll_event(window, 80., 100., ScrollDelta::Lines(point(0., -3.)), cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 80., 80., false, cx);
        dispatch_pointer_down(window, 80., 80., 1, cx);
        dispatch_pointer_up(window, 80., 80., cx);
        window.draw(cx).clear(cx);
    });
    let picked = picked.get();
    assert!(
        picked.is_some_and(|index| index > 0),
        "滚轮应滚动长列表并命中后续选项，实际命中 {picked:?}"
    );

    // 翻转到上方（锚点贴近视口底部）的长列表同样可滚动并命中后续项。
    let picked_up = Rc::new(Cell::new(None::<usize>));
    let options_up: Vec<SelectOption> = (0..40)
        .map(|index| SelectOption::new(format!("选项 {index:02}"), index == 0))
        .collect();
    let pick_up = picked_up.clone();
    cx.update(|window, cx| {
        let anchor_top = f32::from(window.viewport_size().height) - 60.;
        host.update(cx, |host, cx| {
            host.open(
                gpui::Bounds {
                    origin: point(px(24.), px(anchor_top)),
                    size: gpui::size(px(120.), px(32.)),
                },
                options_up,
                0,
                Rc::new(move |index, _, _| pick_up.set(Some(index))),
                window,
                cx,
            );
        });
        // 两帧让 scroll_to_item 落定并清空待滚动项，再等入场动画结束。
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(220));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        dispatch_scroll_event(window, 80., 60., ScrollDelta::Lines(point(0., -3.)), cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 80., 29., false, cx);
        dispatch_pointer_down(window, 80., 29., 1, cx);
        dispatch_pointer_up(window, 80., 29., cx);
        window.draw(cx).clear(cx);
    });
    let picked_up = picked_up.get();
    assert!(
        picked_up.is_some_and(|index| index > 0),
        "上方弹出的长列表也应支持滚轮滚动，实际命中 {picked_up:?}"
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

// ───────────────────────── 分隔条拖拽 ─────────────────────────

fn dispatch_pointer_move(window: &mut Window, x: f32, y: f32, pressed: bool, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(x), px(y)),
            pressed_button: pressed.then_some(MouseButton::Left),
            modifiers: Default::default(),
        }),
        cx,
    );
}

fn dispatch_pointer_down(window: &mut Window, x: f32, y: f32, click_count: usize, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position: point(px(x), px(y)),
            modifiers: Default::default(),
            click_count,
            first_mouse: false,
        }),
        cx,
    );
}

fn dispatch_pointer_up(window: &mut Window, x: f32, y: f32, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position: point(px(x), px(y)),
            modifiers: Default::default(),
            click_count: 1,
        }),
        cx,
    );
}

/// 侧栏调宽最小演示视图：把真实 `ui::splitter` 原语按生产接线串起来
/// （握把内嵌 `drag_surface`、`ResizeGuide` 收预览线、松手才提交宽度）。
struct SplitterDemo {
    sidebar_focus: FocusHandle,
    details_focus: FocusHandle,
    guide: gpui::Entity<ResizeGuide>,
    width: Rc<Cell<f32>>,
    details_width: Rc<Cell<f32>>,
    resets: Rc<Cell<usize>>,
    sidebar_downs: Rc<Cell<usize>>,
    content_hovers: Rc<Cell<usize>>,
    content_downs: Rc<Cell<usize>>,
}

impl SplitterDemo {
    fn handle_pointer(
        &mut self,
        side: SplitSide,
        pointer: SplitPointer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let viewport = f32::from(window.viewport_size().width);
        match pointer {
            SplitPointer::Press { click_count, .. } if click_count >= 2 => {
                self.resets.set(self.resets.get() + 1);
                match side {
                    SplitSide::Sidebar => self.width.set(orbit_gpui::theme::NAV_WIDTH),
                    SplitSide::Details => self.details_width.set(348.),
                }
                self.guide.update(cx, |guide, cx| guide.set(None, cx));
                cx.notify();
            }
            SplitPointer::Press { x, .. } => {
                let start = match side {
                    SplitSide::Sidebar => self.width.get(),
                    SplitSide::Details => self.details_width.get(),
                };
                let preview = SplitPreview::start(side, x, start, viewport);
                self.guide
                    .update(cx, |guide, cx| guide.set(Some(preview), cx));
            }
            SplitPointer::Move { x } => {
                let Some(preview) = self.guide.read(cx).preview() else {
                    return;
                };
                if preview.side != side {
                    return;
                }
                let next = preview.advance(x, viewport);
                self.guide.update(cx, |guide, cx| guide.set(Some(next), cx));
            }
            SplitPointer::Release => {
                // 与生产同序：两条握把共用一份预览态，先核对 side 再 take。
                let Some(current) = self.guide.read(cx).preview() else {
                    return;
                };
                if current.side != side {
                    return;
                }
                let Some(preview) = self.guide.update(cx, |guide, cx| guide.take(cx)) else {
                    return;
                };
                if (preview.width - preview.start_width).abs() < 0.5 {
                    return;
                }
                match side {
                    SplitSide::Sidebar => self.width.set(preview.width),
                    SplitSide::Details => self.details_width.set(preview.width),
                }
                cx.notify();
            }
        }
    }
}

impl Render for SplitterDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width.get();
        let details_width = self.details_width.get();
        let sidebar_focus = self.sidebar_focus.clone();
        let details_focus = self.details_focus.clone();
        let app_sidebar = cx.entity().downgrade();
        let app_details = cx.entity().downgrade();
        let sidebar_downs = self.sidebar_downs.clone();
        let content_hovers = self.content_hovers.clone();
        let content_downs = self.content_downs.clone();
        div()
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .child(
                // 侧栏盒：宽度只在松手提交后变化；握把贴右缘 8px 热区（同生产布局）。
                div()
                    .relative()
                    .h_full()
                    .w(px(width))
                    .flex_shrink_0()
                    .child(
                        // 握把正下方的「侧栏行」：按下握把不得穿透到它。
                        div()
                            .id("demo-sidebar-row")
                            .absolute()
                            .inset_0()
                            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                                sidebar_downs.set(sidebar_downs.get() + 1);
                            }),
                    )
                    .child(
                        div()
                            .id("demo-handle")
                            .absolute()
                            .right_0()
                            .top_0()
                            .bottom_0()
                            .w(px(8.))
                            .track_focus(&self.sidebar_focus)
                            .child(splitter::drag_surface(
                                sidebar_focus,
                                move |pointer, window, cx| {
                                    let Some(view) = app_sidebar.upgrade() else {
                                        return;
                                    };
                                    view.update(cx, |this, cx| {
                                        this.handle_pointer(
                                            SplitSide::Sidebar,
                                            pointer,
                                            window,
                                            cx,
                                        );
                                    });
                                },
                            )),
                    ),
            )
            .child(
                // 内容区：拖拽期间被预览遮罩 occlude，不收到悬停/按下。
                div()
                    .id("demo-content")
                    .flex_1()
                    .h_full()
                    .on_mouse_move(move |_: &MouseMoveEvent, _, _| {
                        content_hovers.set(content_hovers.get() + 1);
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        content_downs.set(content_downs.get() + 1);
                    }),
            )
            .child(
                // 详情盒（画在内容区之后，与生产布局同序）：左侧 12px 热区跨在边缘上。
                div()
                    .relative()
                    .h_full()
                    .w(px(details_width))
                    .flex_shrink_0()
                    .child(
                        div()
                            .id("demo-details-handle")
                            .absolute()
                            .left(px(-6.))
                            .top_0()
                            .bottom_0()
                            .w(px(12.))
                            .track_focus(&self.details_focus)
                            .child(splitter::drag_surface(
                                details_focus,
                                move |pointer, window, cx| {
                                    let Some(view) = app_details.upgrade() else {
                                        return;
                                    };
                                    view.update(cx, |this, cx| {
                                        this.handle_pointer(
                                            SplitSide::Details,
                                            pointer,
                                            window,
                                            cx,
                                        );
                                    });
                                },
                            )),
                    ),
            )
            .child(self.guide.clone())
    }
}

/// 分隔条：指针跳出 8px 握把仍持续跟随、拖拽中内容区被遮罩隔离、松手一次性提交；
/// 单击不改宽度，双击复位默认宽。
#[gpui::test]
fn splitter_drag_tracks_pointer_outside_handle_and_commits_on_release(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(orbit_gpui::theme::NAV_WIDTH));
    let details_width = Rc::new(Cell::new(348.0_f32));
    let resets = Rc::new(Cell::new(0usize));
    let sidebar_downs = Rc::new(Cell::new(0usize));
    let content_hovers = Rc::new(Cell::new(0usize));
    let content_downs = Rc::new(Cell::new(0usize));
    let (view, cx) = cx.add_window_view(|_, cx| SplitterDemo {
        sidebar_focus: cx.focus_handle(),
        details_focus: cx.focus_handle(),
        guide: cx.new(|_| ResizeGuide::new()),
        width: width.clone(),
        details_width: details_width.clone(),
        resets: resets.clone(),
        sidebar_downs: sidebar_downs.clone(),
        content_hovers: content_hovers.clone(),
        content_downs: content_downs.clone(),
    });
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        window.draw(cx).clear(cx);
        let viewport = window.viewport_size();
        assert!(
            viewport.width > px(900.) && viewport.height > px(120.),
            "测试窗口过小：{viewport:?}"
        );
    });
    let preview_state = |cx: &mut gpui::VisualTestContext| -> Option<(f32, f32)> {
        cx.update(|_, cx| {
            view.read(cx)
                .guide
                .read(cx)
                .preview()
                .map(|preview| (preview.width, preview.line_x))
        })
    };

    // 未拖拽时内容区悬停可正常触发（对照组，证明下面的 0 不是监听没接上）。
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 300., 90., false, cx);
        window.draw(cx).clear(cx);
    });
    assert!(content_hovers.get() > 0, "未拖拽时内容区悬停应正常触发");
    content_hovers.set(0);

    // 握把当前在 [240, 248]：按下左键 → 预览线落在当前边界，布局宽度不变。
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 244., 90., false, cx);
        window.draw(cx).clear(cx);
        dispatch_pointer_down(window, 244., 90., 1, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        preview_state(cx),
        Some((248., 248.)),
        "按下后预览线应落在当前边界"
    );
    assert_eq!(width.get(), 248., "拖拽期间不得提前改布局宽度");
    assert_eq!(sidebar_downs.get(), 0, "握把按下不得穿透到下层侧栏行");
    assert!(
        cx.update(|window, cx| view.read(cx).sidebar_focus.is_focused(window)),
        "按下握把应拿到键盘焦点"
    );

    // 指针一步跳出 8px 握把 100px（旧写法在这里丢事件）：预览必须跟随。
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 344., 90., true, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        preview_state(cx),
        Some((348., 348.)),
        "指针离开握把后预览线仍应跟随"
    );
    assert_eq!(width.get(), 248., "预览期间布局宽度保持不变");
    assert_eq!(content_hovers.get(), 0, "拖拽中预览遮罩应挡住内容区悬停");
    assert_eq!(content_downs.get(), 0, "拖拽中预览遮罩应挡住内容区点击");

    // 继续拖过左右边界：目标宽度钳到合法区间。
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 40., 90., true, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        preview_state(cx),
        Some((180., 180.)),
        "向左拖应钳到下限 180"
    );
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 600., 90., true, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        preview_state(cx),
        Some((420., 420.)),
        "向右拖应钳到上限 420"
    );

    // 在握把外松手：一次性提交最终宽度并清掉预览线。
    cx.update(|window, cx| {
        dispatch_pointer_up(window, 600., 90., cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(preview_state(cx), None, "松手后预览线应消失");
    assert_eq!(width.get(), 420., "松手时应提交最终宽度");
    assert_eq!(sidebar_downs.get(), 0, "整段拖拽不得误触下层控件");

    // 松手后遮罩撤掉：内容区悬停恢复。
    let hovers_before = content_hovers.get();
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 500., 90., false, cx);
        window.draw(cx).clear(cx);
    });
    assert!(
        content_hovers.get() > hovers_before,
        "松手后内容区悬停应恢复"
    );

    // 单击（按下即松开、未移动）：不改宽度、也不当作复位。
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 416., 90., false, cx);
        window.draw(cx).clear(cx);
        dispatch_pointer_down(window, 416., 90., 1, cx);
        window.draw(cx).clear(cx);
        dispatch_pointer_up(window, 416., 90., cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(preview_state(cx), None);
    assert_eq!(width.get(), 420., "单击不应改变宽度");

    // 双击握把：复位到默认宽（248）。
    cx.update(|window, cx| {
        dispatch_pointer_down(window, 416., 90., 2, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(resets.get(), 1, "双击应触发一次复位");
    assert_eq!(
        width.get(),
        orbit_gpui::theme::NAV_WIDTH,
        "双击应复位到默认宽"
    );
    assert_eq!(preview_state(cx), None);

    // 握把左侧空白处点一下：下层侧栏行监听正常（对照组，证明穿透断言非空转）。
    cx.update(|window, cx| {
        dispatch_pointer_move(window, 100., 90., false, cx);
        window.draw(cx).clear(cx);
        dispatch_pointer_down(window, 100., 90., 1, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(sidebar_downs.get(), 1, "握把外的点击应正常落到侧栏行");

    // 详情握把（在元素树里画于侧栏握把之后）：它的全局 MouseUp 监听先于侧栏握把
    // 执行，不得吞掉侧栏的预览；自身拖拽同样在指针离开 12px 热区后继续跟随。
    let vw = cx.update(|window, _| f32::from(window.viewport_size().width));
    let gap = f32::from(orbit_gpui::theme::paper_gap());
    let border_x = vw - 348.;
    cx.update(|window, cx| {
        dispatch_pointer_move(window, border_x, 90., false, cx);
        window.draw(cx).clear(cx);
        dispatch_pointer_down(window, border_x, 90., 1, cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        preview_state(cx),
        Some((348., vw - gap - 348.)),
        "详情握把按下后预览线应在卡片左缘"
    );
    cx.update(|window, cx| {
        dispatch_pointer_move(window, border_x - 80., 90., true, cx);
        window.draw(cx).clear(cx);
    });
    let expected = orbit_gpui::theme::clamp_details_width(348. + 80., vw);
    assert_eq!(
        preview_state(cx),
        Some((expected, vw - gap - expected)),
        "详情栏向左拖应实时推进预览线"
    );
    assert_eq!(details_width.get(), 348., "详情预览期间宽度不变");
    cx.update(|window, cx| {
        dispatch_pointer_up(window, border_x - 80., 90., cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(preview_state(cx), None, "详情松手后预览线应消失");
    assert_eq!(details_width.get(), expected, "详情松手应提交宽度");
}

// ───────────────────────── 弹层滚轮隔离 ─────────────────────────

fn dispatch_scroll_event(window: &mut Window, x: f32, y: f32, delta: ScrollDelta, cx: &mut App) {
    window.dispatch_event(
        PlatformInput::Scroll(ScrollEvent {
            position: point(px(x), px(y)),
            delta,
            modifiers: Default::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        }),
        cx,
    );
}

/// 背景可滚列表（走生产 `scrollbar::scrolled` 的滚轮滑行链路）+ 三个生产浮层
/// （日期选择 / 命令面板 / 菜单）的最小装配。
struct OverlayScrollDemo {
    scroll: ScrollHandle,
    picker: Entity<DatePicker>,
    palette: Entity<CommandPalette>,
    menu: Entity<MenuHost>,
}

impl OverlayScrollDemo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            scroll: ScrollHandle::new(),
            picker: cx.new(|cx| DatePicker::new(window, cx)),
            palette: cx.new(|cx| CommandPalette::new(window, cx)),
            menu: cx.new(|cx| MenuHost::new(window, cx)),
        }
    }
}

impl Render for OverlayScrollDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = div()
            .id("overlay-demo-list")
            .size_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .child(div().w_full().h(px(4000.)));
        let scrolled = orbit_gpui::ui::scrollbar::scrolled(
            &self.scroll,
            orbit_gpui::ui::smooth_scroll::glide_key("overlay-demo-list"),
            false,
            cx.entity().entity_id(),
            "overlay-demo-scrollbar",
            list,
        )
        .size_full();
        div()
            .relative()
            .size_full()
            .child(scrolled)
            .child(self.picker.clone())
            .child(self.palette.clone())
            .child(self.menu.clone())
    }
}

/// 日期选择器（全窗遮罩弹层）打开时，滚轮不得穿透滚动背后列表；关闭时正常滚动。
#[gpui::test]
fn date_picker_overlay_blocks_background_list_scroll(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| OverlayScrollDemo::new(window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        window.draw(cx).clear(cx);
    });

    // 对照组：弹层关闭时滚轮正常滚动列表。
    cx.update(|window, cx| {
        dispatch_scroll_event(
            window,
            60.,
            200.,
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            cx,
        );
    });
    assert!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)) < 0.,
        "对照组：弹层关闭时背景列表应能滚动"
    );

    cx.update(|_, cx| {
        view.update(cx, |demo, _| {
            demo.scroll.set_offset(point(px(0.), px(0.)));
        });
    });
    // 打开日期选择器并绘制一帧，让浮层命中盒进入本帧。
    cx.update(|window, cx| {
        let picker = view.read(cx).picker.clone();
        picker.update(cx, |picker, cx| picker.open(None, "选择日期", cx));
        window.draw(cx).clear(cx);
    });
    // 遮罩空白处滚轮不得滚动背后列表。
    cx.update(|window, cx| {
        dispatch_scroll_event(
            window,
            60.,
            200.,
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            cx,
        );
    });
    assert_eq!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)),
        0.,
        "日期选择器打开时遮罩上的滚轮不得穿透滚动背后列表"
    );
    // 弹层卡片上滚轮同样不得滚动背后列表。
    cx.update(|window, cx| {
        let vp = window.viewport_size();
        dispatch_scroll_event(
            window,
            f32::from(vp.width) / 2.,
            f32::from(vp.height) / 2.,
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            cx,
        );
    });
    assert_eq!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)),
        0.,
        "日期选择器卡片上的滚轮不得穿透滚动背后列表"
    );
}

/// 命令面板（全窗遮罩浮层）打开时，滚轮不得穿透滚动背后列表。
#[gpui::test]
fn command_palette_overlay_blocks_background_list_scroll(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| OverlayScrollDemo::new(window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        dispatch_scroll_event(
            window,
            60.,
            200.,
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            cx,
        );
    });
    assert_eq!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)),
        0.,
        "命令面板打开时滚轮不得穿透滚动背后列表"
    );
}

/// 菜单打开时指针在菜单外的行滚轮不得滚动背后列表（菜单层为点击穿透不 occlude，
/// 必须由滚轮捕获层识别菜单并放行给菜单层 `.on_scroll` 拦截）。
#[gpui::test]
fn open_menu_blocks_background_list_wheel(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| OverlayScrollDemo::new(window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let menu = view.read(cx).menu.clone();
        cx.set_global(MenuHostGlobal(menu));
        window.draw(cx).clear(cx);
    });

    // 对照组：菜单关闭时行滚轮经 wheel_glide 滑行后应滚动列表。
    cx.update(|window, cx| {
        dispatch_scroll_event(window, 400., 300., ScrollDelta::Lines(point(0., -3.)), cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    assert!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)) < 0.,
        "对照组：菜单关闭时行滚轮应能滚动背景列表"
    );

    cx.update(|_, cx| {
        view.update(cx, |demo, _| {
            demo.scroll.set_offset(point(px(0.), px(0.)));
        });
    });
    // 打开菜单（锚在左上角），指针 (400, 300) 落在菜单卡之外。
    cx.update(|window, cx| {
        let menu = view.read(cx).menu.clone();
        let items = vec![MenuItem::new("查看详情"), MenuItem::new("删除任务")];
        menu.update(cx, |host, cx| {
            host.open(
                MenuAnchor::Point(point(px(24.), px(24.))),
                items,
                window,
                cx,
            )
        });
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        dispatch_scroll_event(window, 400., 300., ScrollDelta::Lines(point(0., -3.)), cx);
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    assert_eq!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)),
        0.,
        "菜单打开时菜单外的行滚轮不得穿透滚动背后列表"
    );
}

// ───────────────────────── 底部悬浮层点击穿透 ─────────────────────────

/// 悬浮快速添加同构演示：背景整屏可点击，浮层列（occlude）里放一个仅 on_hover 的盒子，
/// 盒内嵌一个可点击动作。用于验证点击不穿透背景且子按钮仍可收到点击。
struct FloatingClickDemo {
    background_hits: Rc<Cell<usize>>,
    child_hits: Rc<Cell<usize>>,
}

impl FloatingClickDemo {
    fn new() -> Self {
        Self {
            background_hits: Rc::new(Cell::new(0)),
            child_hits: Rc::new(Cell::new(0)),
        }
    }
}

impl Render for FloatingClickDemo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let background_hits = self.background_hits.clone();
        let child_hits = self.child_hits.clone();
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("floating-click-bg")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        background_hits.set(background_hits.get() + 1);
                    }),
            )
            .child(
                div()
                    .absolute()
                    .left(px(100.))
                    .top(px(100.))
                    .w(px(200.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.))
                            // 透明整列：盒子空白/间隙/子按钮都不允许点击穿透到底部列表。
                            .occlude()
                            .child(
                                div()
                                    .id("floating-click-box")
                                    .relative()
                                    .flex()
                                    .items_center()
                                    .h(px(32.))
                                    .w(px(200.))
                                    .on_hover(|_, _, _| {})
                                    .child(
                                        div()
                                            .id("floating-click-action")
                                            .absolute()
                                            .left(px(0.))
                                            .top(px(0.))
                                            .h(px(32.))
                                            .w(px(80.))
                                            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                                                child_hits.set(child_hits.get() + 1);
                                            }),
                                    ),
                            ),
                    ),
            )
    }
}

#[gpui::test]
fn occluded_floating_layer_blocks_background_click_passthrough(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| FloatingClickDemo::new());
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });

    // 点击浮层内按钮：按钮自身收到点击，背景不收到。
    cx.update(|window, cx| {
        dispatch_pointer_down(window, 150., 116., 1, cx);
        dispatch_pointer_up(window, 150., 116., cx);
    });
    assert_eq!(
        cx.update(|_, cx| view.read(cx).background_hits.get()),
        0,
        "点击浮层内按钮不得穿透到背景"
    );
    assert_eq!(
        cx.update(|_, cx| view.read(cx).child_hits.get()),
        1,
        "浮层内按钮自身应收到点击"
    );

    // 点击浮层盒空白区（无监听）：同样不得穿透到背景。
    cx.update(|window, cx| {
        dispatch_pointer_down(window, 280., 116., 1, cx);
        dispatch_pointer_up(window, 280., 116., cx);
    });
    assert_eq!(
        cx.update(|_, cx| view.read(cx).background_hits.get()),
        0,
        "点击浮层盒空白区不得穿透到背景"
    );

    // 浮层外背景点击正常生效。
    cx.update(|window, cx| {
        dispatch_pointer_down(window, 20., 20., 1, cx);
        dispatch_pointer_up(window, 20., 20., cx);
    });
    assert_eq!(
        cx.update(|_, cx| view.read(cx).background_hits.get()),
        1,
        "浮层外背景点击应正常生效"
    );
}

// ───────────────────────── 日期弹层滚轮分区与时间行排列 ─────────────────────────

/// 本地日期时间 → 毫秒（日期弹层初始值/期望写回值）。
fn picker_local_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    use chrono::TimeZone as _;
    chrono::Local
        .with_ymd_and_hms(year, month, day, hour, minute, 0)
        .single()
        .expect("测试时间应为合法本地时间")
        .timestamp_millis()
}

/// 日期弹层测试宿主：捕获 `Picked` 结果，用最终写回值验证滚轮/点击链路。
struct PickerWheelDemo {
    picker: Entity<DatePicker>,
    picked: Rc<Cell<Option<i64>>>,
    _sub: Subscription,
}

impl PickerWheelDemo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let picker = cx.new(|cx| DatePicker::new(window, cx));
        let picked = Rc::new(Cell::new(None));
        let sink = picked.clone();
        let sub = cx.subscribe(&picker, move |_, _, event: &DatePickerEvent, _| {
            if let DatePickerEvent::Picked(value) = event {
                sink.set(*value);
            }
        });
        Self {
            picker,
            picked,
            _sub: sub,
        }
    }
}

impl Render for PickerWheelDemo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().child(self.picker.clone())
    }
}

fn open_picker_wheel_demo<'a>(
    cx: &'a mut TestAppContext,
    initial: i64,
) -> (Entity<PickerWheelDemo>, &'a mut gpui::VisualTestContext) {
    let (view, cx) = cx.add_window_view(|window, cx| PickerWheelDemo::new(window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let picker = view.read(cx).picker.clone();
        picker.update(cx, |picker, cx| picker.open(Some(initial), "截止日期", cx));
        window.draw(cx).clear(cx);
    });
    (view, cx)
}

fn picker_center(cx: &mut gpui::VisualTestContext, selector: &'static str) -> (f32, f32) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("selector `{selector}` 未渲染或缺少 debug_selector"));
    (f32::from(bounds.center().x), f32::from(bounds.center().y))
}

fn picker_scroll(cx: &mut gpui::VisualTestContext, selector: &'static str, delta_y: f32) {
    let (x, y) = picker_center(cx, selector);
    cx.update(|window, cx| {
        dispatch_scroll_event(
            window,
            x,
            y,
            ScrollDelta::Pixels(point(px(0.), px(delta_y))),
            cx,
        );
        window.draw(cx).clear(cx);
    });
}

fn picker_click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
    let (x, y) = picker_center(cx, selector);
    cx.update(|window, cx| {
        dispatch_pointer_move(window, x, y, false, cx);
        dispatch_pointer_down(window, x, y, 1, cx);
        dispatch_pointer_up(window, x, y, cx);
        window.draw(cx).clear(cx);
    });
}

fn picker_picked(cx: &mut gpui::VisualTestContext, view: &Entity<PickerWheelDemo>) -> Option<i64> {
    cx.update(|_, cx| view.read(cx).picked.get())
}

/// 时/分各自滚轮 ±1 档：扫时不动分、扫分不动时。
#[gpui::test]
fn date_picker_hour_and_minute_wheel_are_independent(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-hour-input", 120.);
    picker_scroll(&mut cx, "picker-minute-input", -120.);
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 3, 15, 11, 29)),
        "时滚轮 +1、分滚轮 -1 应互不影响"
    );
}

/// 组内按钮与单位文字同样命中本组滚轮（整组区域独立响应）。
#[gpui::test]
fn date_picker_time_group_wheel_covers_buttons_and_unit_label(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-hour-next", 120.);
    picker_scroll(&mut cx, "picker-minute-unit", -120.);
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 3, 15, 11, 29)),
        "悬停加号/分钟单位滚轮也应各调本单位"
    );
}

/// 时/分区域滚轮不得冒泡到卡片翻月。
#[gpui::test]
fn date_picker_time_wheel_does_not_switch_calendar_month(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-hour-input", 120.);
    picker_scroll(&mut cx, "picker-minute-input", 120.);
    // 2026-03 周一开头网格 index 2 = 2 月 25 日；若漏到卡片翻月会变成 4 月 1 日。
    picker_click(&mut cx, "picker-day-2");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 2, 25, 11, 31)),
        "时/分滚轮应吞掉事件，不得串扰月历翻月"
    );
}

/// 月钮滚轮只步进 1 个月（不能被卡片全局滚轮再翻一次），且不影响时分。
#[gpui::test]
fn date_picker_month_trigger_wheel_steps_single_month(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-month-trigger", 120.);
    // 2026-04 周一开头网格 index 2 = 4 月 1 日；若双倍步进到 5 月则 index 2 = 4 月 29 日。
    picker_click(&mut cx, "picker-day-2");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 4, 1, 10, 30)),
        "月钮滚轮应仅 +1 月且保持 10:30"
    );
}

/// 月钮向下滚过 1 月应跨年回到上年 12 月。
#[gpui::test]
fn date_picker_month_trigger_wheel_rolls_over_year(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 1, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-month-trigger", -120.);
    // 2025-12 周一开头网格 index 0 = 12 月 1 日。
    picker_click(&mut cx, "picker-day-0");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2025, 12, 1, 10, 30)),
        "月钮滚轮应跨年回退到 2025-12"
    );
}

/// 年钮滚轮只步进 1 年（月份不变、不串扰翻月）。
#[gpui::test]
fn date_picker_year_trigger_wheel_steps_single_year(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-year-trigger", -120.);
    // 2025-03 网格 index 5 = 3 月 1 日；若串扰翻月到 2 月则 index 5 = 2 月 1 日。
    picker_click(&mut cx, "picker-day-5");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2025, 3, 1, 10, 30)),
        "年钮滚轮应仅 -1 年且保持月份/时间"
    );
}

/// 年钮向上滚越过 2100 上限时应钳制在 2100，不得出现 2101。
#[gpui::test]
fn date_picker_year_trigger_wheel_clamps_at_max_year(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2100, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-year-trigger", 120.);
    // 2100-03 周一开头网格 index 14 = 3 月 15 日。
    picker_click(&mut cx, "picker-day-14");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2100, 3, 15, 10, 30)),
        "年钮滚轮应在 2100 上限钳制"
    );
}

/// R86：年面板选完新年份直接确定，选中日应重锚到目标年同月同日（不再写回旧日期）。
#[gpui::test]
fn date_picker_year_panel_confirm_reanchors_selected_day(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_click(&mut cx, "picker-year-trigger");
    picker_click(&mut cx, "picker-year-option-2025");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2025, 3, 15, 10, 30)),
        "年面板选 2025 后不点日直接确定应返回 2025-03-15"
    );
}

/// R86：月滚轮跨到短月时，选中日夹到月末（1 月 31 日 → 2 月 28 日）。
#[gpui::test]
fn date_picker_month_scroll_clamps_selected_day_to_month_end(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 1, 31, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-month-trigger", 120.);
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 2, 28, 10, 30)),
        "1 月 31 日切到 2 月后确定应夹到 2 月 28 日"
    );
}

/// 月面板展开时悬停月钮滚轮仍只切月（证明月钮自身热点独立生效，不靠卡片兜底）。
#[gpui::test]
fn date_picker_month_trigger_wheel_works_with_month_panel_open(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_click(&mut cx, "picker-month-trigger");
    picker_scroll(&mut cx, "picker-month-trigger", 120.);
    picker_click(&mut cx, "picker-month-trigger");
    picker_click(&mut cx, "picker-day-2");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 4, 1, 10, 30)),
        "月面板展开时月钮滚轮也应切到 4 月"
    );
}

/// 月面板展开时滚轮切月，收起面板后可见新月且时分不变。
#[gpui::test]
fn date_picker_month_panel_wheel_switches_month(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_click(&mut cx, "picker-month-trigger");
    picker_scroll(&mut cx, "picker-month-panel", 120.);
    picker_click(&mut cx, "picker-month-trigger");
    picker_click(&mut cx, "picker-day-2");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 4, 1, 10, 30)),
        "月面板滚轮应切到 4 月且不改时分"
    );
}

/// 年面板展开时滚轮翻 12 年一页（2021–2032 → 2033–2044）。
#[gpui::test]
fn date_picker_year_panel_wheel_pages_years(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_click(&mut cx, "picker-year-trigger");
    picker_scroll(&mut cx, "picker-year-panel", 120.);
    // 2035 只有翻页后才会出现在面板里；选择它后点 2035-03-15（index 17）。
    picker_click(&mut cx, "picker-year-option-2035");
    picker_click(&mut cx, "picker-day-17");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2035, 3, 15, 10, 30)),
        "年面板滚轮应翻 12 年页并允许选到 2035"
    );
}

/// 滚轮落在月历格上仍沿用原有翻月行为。
#[gpui::test]
fn date_picker_calendar_wheel_still_switches_month(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_scroll(&mut cx, "picker-day-20", 120.);
    picker_click(&mut cx, "picker-day-2");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 4, 1, 10, 30)),
        "月历格滚轮应仍翻到 4 月"
    );
}

/// 时间行顺序固定为 `− [输入] + 单位` × 2，两组同一行。
#[gpui::test]
fn date_picker_time_row_orders_minus_input_plus_unit_groups(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (_view, mut cx) = open_picker_wheel_demo(cx, initial);
    let order = [
        "picker-hour-prev",
        "picker-hour-input",
        "picker-hour-next",
        "picker-hour-unit",
        "picker-minute-prev",
        "picker-minute-input",
        "picker-minute-next",
        "picker-minute-unit",
    ];
    let centers: Vec<(f32, f32)> = order.iter().map(|s| picker_center(&mut cx, s)).collect();
    for (win, selector) in centers.windows(2).zip(&order[1..]) {
        assert!(
            win[0].0 < win[1].0,
            "时间行应为 − 输入 + 单位 − 输入 + 单位，{selector} 位置不对：{centers:?}"
        );
    }
    let baseline_y = centers[0].1;
    for ((_, y), selector) in centers.iter().zip(order) {
        assert!(
            (y - baseline_y).abs() < 2.,
            "{selector} 应与时间行其它控件同一水平线：{centers:?}"
        );
    }
}

/// 重排后按钮步长口径不变：小时 ±1、分钟 ±15。
#[gpui::test]
fn date_picker_time_buttons_keep_unit_step_after_reorder(cx: &mut TestAppContext) {
    let initial = picker_local_ms(2026, 3, 15, 10, 30);
    let (view, mut cx) = open_picker_wheel_demo(cx, initial);
    picker_click(&mut cx, "picker-hour-next");
    picker_click(&mut cx, "picker-minute-prev");
    picker_click(&mut cx, "picker-confirm");
    assert_eq!(
        picker_picked(&mut cx, &view),
        Some(picker_local_ms(2026, 3, 15, 11, 15)),
        "小时 + 按钮应 +1、分钟 − 按钮应 -15 分钟"
    );
}

// ───────────────────── 看板滚轮方向（横向板面 + 纵向列） ─────────────────────

/// 看板滚动的最小同构装配：外层 `scrolled_horizontal`（板面横向）+ 每列
/// `wheel_glide` 与 `overflow_y_scroll`（列内纵向），与 `kanban_view.rs` 同构。
struct KanbanScrollDemo {
    board: ScrollHandle,
    columns: Vec<ScrollHandle>,
}

impl KanbanScrollDemo {
    fn new() -> Self {
        Self {
            board: ScrollHandle::new(),
            columns: (0..8).map(|_| ScrollHandle::new()).collect(),
        }
    }
}

impl Render for KanbanScrollDemo {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let view = window.current_view();
        let columns: Vec<gpui::AnyElement> = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column_scroll)| {
                let column_glide = orbit_gpui::ui::smooth_scroll::glide_key(&format!(
                    "demo-kanban-column:{index}"
                ));
                let cards: Vec<gpui::AnyElement> = (0..40)
                    .map(|card| {
                        div()
                            .h(px(80.))
                            .w_full()
                            .child(format!("card {card}"))
                            .into_any_element()
                    })
                    .collect();
                div()
                    .w(px(248.))
                    .h_full()
                    .min_h_0()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(div().h(px(28.)).child(format!("列 {index}")))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .rounded(px(8.))
                            .child(orbit_gpui::ui::scrollbar::wheel_glide_vertical(
                                column_scroll,
                                view,
                                column_glide,
                            ))
                            .child(
                                div()
                                    .id(gpui::SharedString::from(format!(
                                        "demo-kanban-column-{index}"
                                    )))
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .gap(px(8.))
                                    .track_scroll(column_scroll)
                                    .overflow_y_scroll()
                                    .restrict_scroll_to_axis()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_shrink_0()
                                            .gap(px(8.))
                                            .min_h(px(80.))
                                            .children(cards),
                                    ),
                            ),
                    )
                    .into_any_element()
            })
            .collect();
        let board_key = orbit_gpui::ui::smooth_scroll::glide_key("demo-kanban");
        div().size_full().flex().flex_col().child(
            orbit_gpui::ui::scrollbar::scrolled_horizontal(
                &self.board,
                board_key,
                false,
                view,
                "demo-kanban-scrollbar",
                div()
                    .id("demo-kanban-scroll")
                    .flex()
                    .gap(px(10.))
                    .p(px(12.))
                    .flex_1()
                    .min_h_0()
                    .track_scroll(&self.board)
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .children(columns),
            )
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0(),
        )
    }
}

fn dispatch_kanban_scroll(
    window: &mut Window,
    x: f32,
    y: f32,
    delta: ScrollDelta,
    shift: bool,
    cx: &mut App,
) {
    window.dispatch_event(
        PlatformInput::Scroll(ScrollEvent {
            position: point(px(x), px(y)),
            delta,
            modifiers: gpui::Modifiers {
                shift,
                ..Default::default()
            },
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        }),
        cx,
    );
}

/// 滚轮滑行走动画帧推进：等待一小段时间再画一帧，返回后偏移已部分落位。
fn kanban_frame(cx: &mut gpui::VisualTestContext) {
    std::thread::sleep(std::time::Duration::from_millis(40));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

/// 普通滚轮（垂直）只滚列内，不得把板面横向带走。
#[gpui::test]
fn kanban_plain_wheel_scrolls_column_vertically_only(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| KanbanScrollDemo::new());
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        window.draw(cx).clear(cx);
    });

    // 1) 普通行增量（Windows 鼠标滚轮）。
    cx.update(|window, cx| {
        dispatch_kanban_scroll(
            window,
            120.,
            300.,
            ScrollDelta::Lines(point(0., -3.)),
            false,
            cx,
        );
    });
    kanban_frame(cx);
    cx.update(|_, cx| {
        let demo = view.read(cx);
        assert!(
            f32::from(demo.columns[0].offset().y) < 0.,
            "普通滚轮应纵向滚动列：{:?}",
            demo.columns[0].offset()
        );
        assert_eq!(
            f32::from(demo.board.offset().x),
            0.,
            "普通滚轮不得横向滚动看板板面"
        );
    });

    // 2) 列头/列间空隙上的普通滚轮不得横向滚板面。
    cx.update(|window, cx| {
        // 列头 y≈12+14；取第一列列头位置。
        dispatch_kanban_scroll(
            window,
            60.,
            28.,
            ScrollDelta::Lines(point(0., -3.)),
            false,
            cx,
        );
    });
    kanban_frame(cx);
    cx.update(|_, cx| {
        assert_eq!(
            f32::from(view.read(cx).board.offset().x),
            0.,
            "列头/空隙上的普通滚轮不得横向滚动看板"
        );
    });

    // 3) 精确像素增量（触控板/精密滚轮）。
    let column_before = cx.update(|_, cx| f32::from(view.read(cx).columns[0].offset().y));
    cx.update(|window, cx| {
        dispatch_kanban_scroll(
            window,
            120.,
            300.,
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            false,
            cx,
        );
    });
    kanban_frame(cx);
    cx.update(|_, cx| {
        let demo = view.read(cx);
        assert!(
            f32::from(demo.columns[0].offset().y) < column_before,
            "触控板纵向滑动应继续纵向滚动列"
        );
        assert_eq!(
            f32::from(demo.board.offset().x),
            0.,
            "触控板纵向滑动不得横向滚动看板"
        );
    });
}

/// Shift+滚轮（含 Windows 转成横向 x 增量与合成保留 y 增量两种形态）只滚板面横向。
#[gpui::test]
fn kanban_shift_wheel_scrolls_board_horizontally_only(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| KanbanScrollDemo::new());
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        window.draw(cx).clear(cx);
    });

    // Windows 实际形态：Shift+滚轮 → delta.x 且 modifiers.shift = true。
    cx.update(|window, cx| {
        dispatch_kanban_scroll(
            window,
            120.,
            300.,
            ScrollDelta::Lines(point(-3., 0.)),
            true,
            cx,
        );
    });
    kanban_frame(cx);
    cx.update(|_, cx| {
        let demo = view.read(cx);
        assert!(
            f32::from(demo.board.offset().x) < 0.,
            "Shift+滚轮应横向滚动看板：{:?}",
            demo.board.offset()
        );
        assert_eq!(
            f32::from(demo.columns[0].offset().y),
            0.,
            "Shift+滚轮不得纵向滚动列"
        );
    });

    // 合成形态：Shift+滚轮只保留 y 增量 + shift。
    cx.update(|window, cx| {
        dispatch_kanban_scroll(
            window,
            120.,
            300.,
            ScrollDelta::Lines(point(0., -3.)),
            true,
            cx,
        );
    });
    kanban_frame(cx);
    cx.update(|_, cx| {
        let demo = view.read(cx);
        assert!(f32::from(demo.board.offset().x) < 0.);
        assert_eq!(f32::from(demo.columns[0].offset().y), 0.);
    });
}

/// R75：命令面板关闭后输入/状态立即关闭（is_open=false），残影只做 120ms 视觉淡出，
/// 残影层不拦截滚轮穿透；关闭定时器不得误杀窗内重新打开的新会话。
#[gpui::test]
fn command_palette_exit_window_nonblocking_and_reentrant(cx: &mut TestAppContext) {
    use orbit_gpui::ui::motion;
    use std::time::Duration;

    orbit_gpui::theme::set_reduced_motion_override(Some(false));
    let (view, cx) = cx.add_window_view(OverlayScrollDemo::new);
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        window.draw(cx).clear(cx);
    });

    cx.update(|window, cx| {
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    assert!(cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()));

    // 关闭：状态与 is_open 立即 false，但视觉层仍在退场窗内。
    cx.update(|window, cx| {
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.close(cx));
        window.draw(cx).clear(cx);
    });
    assert!(
        cx.update(|_, cx| {
            let p = view.read(cx).palette.read(cx);
            !p.is_open() && p.is_leaving()
        }),
        "关闭后 is_open 立即 false，视觉层进入退场窗"
    );

    // 退场残影不得 occlude 吞掉滚轮：背景列表可以立即滚动。
    cx.update(|window, cx| {
        dispatch_scroll_event(
            window,
            60.,
            200.,
            ScrollDelta::Pixels(point(px(0.), px(-120.))),
            cx,
        );
    });
    std::thread::sleep(Duration::from_millis(300));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.update(|_, cx| f32::from(view.read(cx).scroll.offset().y)) < 0.,
        "退场残影窗内滚轮不得被残影吞掉"
    );

    // 关闭未播完即重开：旧关闭定时器不得把新会话卸载。
    let palette = cx.update(|_, cx| view.read(cx).palette.clone());
    cx.update(|window, cx| {
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    cx.executor().advance_clock(Duration::from_millis(50));
    cx.run_until_parked();
    // 在旧定时器原到期点之后再推进
    cx.executor()
        .advance_clock(Duration::from_millis(motion::EXIT.as_millis() as u64 + 40));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.update(|_, cx| {
            let p = palette.read(cx);
            p.is_open() && !p.is_leaving()
        }),
        "窗内重开不得被上一轮关闭定时器提前拆掉"
    );

    // 再次关闭并推进到退场结束：干净摘层。
    cx.update(|window, cx| {
        palette.update(cx, |palette, cx| palette.close(cx));
        window.draw(cx).clear(cx);
    });
    cx.executor()
        .advance_clock(Duration::from_millis(motion::EXIT.as_millis() as u64 + 60));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.update(|_, cx| !palette.read(cx).is_leaving()),
        "退场到期后必须干净卸载残影"
    );
    orbit_gpui::theme::set_reduced_motion_override(None);
}

/// R75：Toast 点击关闭在视觉退场结束（120ms）即精确移除，不等 250ms tick、
/// 不被中途 tick 提前切尾；减少动效下立即移除不留占位空盒。
#[gpui::test]
fn toast_host_removes_on_exact_exit_not_ticker_boundary(cx: &mut TestAppContext) {
    use orbit_gpui::ui::motion;
    use orbit_gpui::ui::toast::{ToastEntry, ToastHost, ToastKind};
    use std::time::Duration;

    orbit_gpui::theme::set_reduced_motion_override(Some(false));
    let (host, cx) = cx.add_window_view(|_window, _cx| ToastHost::new());
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        // 与生产 app.rs 一致：Orbit 减少动效标志与 GPUI reduce_motion 同步设置，
        // 避免 Animation 时长归零而 cx.reduce_motion 仍为 false 触发 GPUI 零时长除法。
        cx.set_reduce_motion(false);
        host.update(cx, |host, cx| {
            host.push(ToastEntry::new(0, "已保存任务", ToastKind::Success), cx)
        });
        window.draw(cx).clear(cx);
    });
    assert_eq!(cx.update(|_, cx| host.read(cx).len()), 1);

    // 刚推入后立刻关闭，关闭发生在 ticker 第一次 tick 之前：修复前必须等满 250ms tick。
    cx.update(|_, cx| host.update(cx, |host, cx| host.dismiss(1, cx)));
    let exit_ms = motion::EXIT.as_millis() as u64;
    cx.executor()
        .advance_clock(Duration::from_millis(exit_ms + 20));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| host.read(cx).len()),
        0,
        "退场到期（120ms）即移除，不得滞留等 250ms ticker"
    );

    // 减少动效：立即移除，零占位空盒。
    orbit_gpui::theme::set_reduced_motion_override(Some(true));
    cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        host.update(cx, |host, cx| {
            host.push(ToastEntry::new(0, "减少动效提示", ToastKind::Info), cx)
        });
        window.draw(cx).clear(cx);
    });
    cx.update(|_, cx| host.update(cx, |host, cx| host.dismiss(2, cx)));
    cx.executor().advance_clock(Duration::from_millis(5));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| host.read(cx).len()),
        0,
        "减少动效下关闭不得留下等待 tick 的空盒"
    );
    orbit_gpui::theme::set_reduced_motion_override(None);
    cx.update(|_, cx| cx.set_reduce_motion(false));
}

/// R76：二级模态统一关闭流程演示体——验证 `ModalClose::begin_modal_close` 的退场窗
/// 延后收口（逻辑关闭在窗末生效）、幂等、重开作废旧定时器、减少动效即时收口，
/// 以及 `modal::animated_card` / `scrim_bg` 在退场窗内可逐帧渲染不 panic。
struct DemoModal {
    motion: orbit_gpui::ui::modal::ModalMotion,
    open: bool,
    finished: Rc<Cell<u32>>,
}

impl orbit_gpui::ui::modal::ModalClose for DemoModal {
    fn modal_motion(&mut self) -> &mut orbit_gpui::ui::modal::ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.finished.set(self.finished.get() + 1);
            cx.notify();
        }
    }
}

impl DemoModal {
    fn open_modal(&mut self, cx: &mut Context<Self>) {
        self.motion.open();
        self.open = true;
        cx.notify();
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }
}

impl Render for DemoModal {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let p = Palette::current(cx);
        div()
            .id("demo-modal-card")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(orbit_gpui::ui::modal::scrim_bg(&p, &self.motion))
            .child(orbit_gpui::ui::modal::animated_card(
                &self.motion,
                "demo-modal-card",
                div().w(px(320.)).h(px(160.)).bg(p.flyout),
            ))
            .into_any_element()
    }
}

#[gpui::test]
fn secondary_modal_close_window_is_delayed_idempotent_and_reentrant(cx: &mut TestAppContext) {
    use orbit_gpui::ui::modal::{self, LEAVE_MS};
    use std::time::Duration;

    orbit_gpui::theme::set_reduced_motion_override(Some(false));
    let finished = Rc::new(Cell::new(0));
    let sink = finished.clone();
    let (model, cx) = cx.add_window_view(move |_window, _cx| DemoModal {
        motion: modal::ModalMotion::default(),
        open: false,
        finished: sink,
    });
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        cx.set_reduce_motion(false);
        window.draw(cx).clear(cx);
    });

    // 打开 → 入场姿态可渲染；关闭进入退场窗：逻辑仍 open，收口未发生。
    cx.update(|window, cx| {
        model.update(cx, |m, cx| m.open_modal(cx));
        window.draw(cx).clear(cx);
    });
    assert!(cx.update(|_, cx| model.read(cx).open));
    cx.update(|window, cx| {
        model.update(cx, |m, cx| m.close_modal(cx));
        window.draw(cx).clear(cx);
    });
    assert!(
        cx.update(|_, cx| {
            let m = model.read(cx);
            m.open && m.motion.is_leaving() && m.finished.get() == 0
        }),
        "关闭先进入 100ms 退场窗：逻辑收口延后、期间继续渲染淡出帧"
    );
    // 退场窗内重复关闭幂等：不多收口、不重播。
    cx.update(|_, cx| model.update(cx, |m, cx| m.close_modal(cx)));
    assert_eq!(cx.update(|_, cx| model.read(cx).finished.get()), 0);

    // 退场窗内重开：旧定时器醒来不得收口新会话。
    cx.executor().advance_clock(Duration::from_millis(40));
    cx.run_until_parked();
    cx.update(|window, cx| {
        model.update(cx, |m, cx| m.open_modal(cx));
        window.draw(cx).clear(cx);
    });
    cx.executor()
        .advance_clock(Duration::from_millis(LEAVE_MS + 40));
    cx.run_until_parked();
    assert!(
        cx.update(|_, cx| {
            let m = model.read(cx);
            m.open && !m.motion.is_leaving() && m.finished.get() == 0
        }),
        "退场窗内重开必须作废旧关闭定时器"
    );

    // 再次关闭并推过退场窗：逻辑收口恰好一次（释放数据/发事件/归焦点）。
    cx.update(|window, cx| {
        model.update(cx, |m, cx| m.close_modal(cx));
        window.draw(cx).clear(cx);
    });
    cx.executor()
        .advance_clock(Duration::from_millis(LEAVE_MS + 20));
    cx.run_until_parked();
    assert!(
        cx.update(|_, cx| {
            let m = model.read(cx);
            !m.open && !m.motion.is_leaving() && m.finished.get() == 1
        }),
        "退场窗到期后干净收口一次并卸载"
    );

    orbit_gpui::theme::set_reduced_motion_override(None);
    cx.update(|_, cx| cx.set_reduce_motion(false));
}

/// R76：日期选择器（最常用的二级模态）——逻辑关闭立即生效（`is_open` 当帧 false），
/// 视觉留 100ms 退场窗；窗内可重开且不被旧定时器拆掉；减少动效即时摘层。
#[gpui::test]
fn date_picker_modal_leave_window_and_reentry(cx: &mut TestAppContext) {
    use orbit_gpui::ui::modal::LEAVE_MS;
    use std::time::Duration;

    orbit_gpui::theme::set_reduced_motion_override(Some(false));
    let (view, cx) = cx.add_window_view(OverlayScrollDemo::new);
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        cx.set_reduce_motion(false);
        window.draw(cx).clear(cx);
    });

    let picker = cx.update(|_, cx| view.read(cx).picker.clone());
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.open(None, "选择日期", cx));
        window.draw(cx).clear(cx);
    });
    assert!(cx.update(|_, cx| {
        let p = picker.read(cx);
        p.is_open() && !p.is_leaving_visual()
    }));

    // cancel：逻辑关闭当帧生效（宿主/快捷键立即看到 false），视觉进入退场窗。
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.cancel(cx));
        window.draw(cx).clear(cx);
    });
    assert!(
        cx.update(|_, cx| {
            let p = picker.read(cx);
            !p.is_open() && p.is_leaving_visual()
        }),
        "关闭后 is_open 立即 false，视觉残影留在退场窗"
    );
    // 退场窗内再次 cancel（连按 Esc）：不得重复进入或改写状态。
    cx.update(|_, cx| picker.update(cx, |picker, cx| picker.cancel(cx)));
    assert!(cx.update(|_, cx| picker.read(cx).is_leaving_visual()));

    // 窗内重开：旧退场定时器醒来不得拆掉新会话。
    cx.executor().advance_clock(Duration::from_millis(30));
    cx.run_until_parked();
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.open(None, "选择日期", cx));
        window.draw(cx).clear(cx);
    });
    cx.executor()
        .advance_clock(Duration::from_millis(LEAVE_MS + 40));
    cx.run_until_parked();
    assert!(
        cx.update(|_, cx| {
            let p = picker.read(cx);
            p.is_open() && !p.is_leaving_visual()
        }),
        "退场窗内重开必须存活，不被旧定时器摘层"
    );

    // 再次关闭并推过窗：退场窗干净收口。
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.cancel(cx));
        window.draw(cx).clear(cx);
    });
    cx.executor()
        .advance_clock(Duration::from_millis(LEAVE_MS + 20));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.update(|_, cx| {
            let p = picker.read(cx);
            !p.is_open() && !p.is_leaving_visual()
        }),
        "退场到期后干净卸载"
    );

    orbit_gpui::theme::set_reduced_motion_override(None);
    cx.update(|_, cx| cx.set_reduce_motion(false));
}

/// 命令面板键盘主路径宿主：捕获 `CommandEvent::Execute`。
struct PaletteKeyDemo {
    palette: Entity<CommandPalette>,
    executed: Rc<RefCell<Option<Command>>>,
    _sub: Subscription,
}

impl PaletteKeyDemo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let palette = cx.new(|cx| CommandPalette::new(window, cx));
        let executed = Rc::new(RefCell::new(None));
        let sink = executed.clone();
        let sub = cx.subscribe(&palette, move |_, _, event: &CommandEvent, _| {
            if let CommandEvent::Execute(command) = event {
                *sink.borrow_mut() = Some(*command);
            }
        });
        Self {
            palette,
            executed,
            _sub: sub,
        }
    }
}

impl Render for PaletteKeyDemo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().child(self.palette.clone())
    }
}

/// R83：命令面板键盘主路径——输入关键词过滤 → Enter 执行并关闭；↓ 移动高亮；Esc 关闭不执行。
#[gpui::test]
fn command_palette_keyboard_filters_navigates_executes_and_escape_closes(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| PaletteKeyDemo::new(window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    assert!(cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()));

    // 输入「review center」唯一命中打开回顾中心命令。
    for key in [
        "r", "e", "v", "i", "e", "w", "space", "c", "e", "n", "t", "e", "r",
    ] {
        cx.simulate_keystrokes(key);
    }
    cx.simulate_keystrokes("enter");
    assert_eq!(
        cx.update(|_, cx| *view.read(cx).executed.borrow()),
        Some(Command::ReviewCenter),
        "输入关键词后回车应执行命中的打开回顾中心命令"
    );
    assert!(
        !cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()),
        "执行命令后面板应关闭"
    );

    // 重新打开：输入「view」命中多条视图命令，↓ 跳到第二条（ViewTable）后回车执行。
    cx.update(|window, cx| {
        *view.read(cx).executed.borrow_mut() = None;
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    for key in ["v", "i", "e", "w"] {
        cx.simulate_keystrokes(key);
    }
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        cx.update(|_, cx| *view.read(cx).executed.borrow()),
        Some(Command::ViewTable),
        "↓ 应移动高亮到第二条视图命令（ViewTable）并由回车执行"
    );

    // 重新打开：无用关键词 + Esc 关闭且不执行任何命令。
    cx.update(|window, cx| {
        *view.read(cx).executed.borrow_mut() = None;
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("z");
    cx.simulate_keystrokes("escape");
    assert!(
        cx.update(|_, cx| view.read(cx).executed.borrow().is_none()),
        "Esc 不得执行任何命令"
    );
    assert!(!cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()));
}

/// R84：命令面板 IME 组合态（真实 marked text 协议）——组合期间 Enter/↓/Esc 均不越过
/// 候选上屏：Enter 不执行、↓ 不移动高亮、Esc 只取消组合（unmark）不关闭面板；
/// 取消组合后 Enter 才执行首条命中命令。
#[gpui::test]
fn command_palette_ime_composition_guards_enter_arrows_and_escape(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|window, cx| PaletteKeyDemo::new(window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    let input = cx.update(|_, cx| view.read(cx).palette.read(cx).input_entity());

    // 用 gpui 输入协议写入 marked text（preedit），对应中文输入法候选未上屏阶段。
    cx.update(|window, cx| {
        use gpui::EntityInputHandler as _;
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "view", Some(0..4), window, cx);
        });
    });
    assert!(
        cx.update(|_, cx| input.read(cx).is_composing()),
        "preedit 应把输入框置入 IME 组合态"
    );

    // 组合期间 Enter：候选提交，不执行当前高亮命令。
    cx.simulate_keystrokes("enter");
    assert!(
        cx.update(|_, cx| view.read(cx).executed.borrow().is_none()),
        "组合态回车不得执行命令"
    );
    assert!(cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()));

    // 重新打开（清空输入与光标），单独验证组合期间 ↓ / Esc 的守卫：
    // 真实 IME 回车提交候选后会结束组合态，故重置后重新注入 marked text。
    cx.update(|window, cx| {
        let palette = view.read(cx).palette.clone();
        palette.update(cx, |palette, cx| palette.open(window, cx));
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| {
        use gpui::EntityInputHandler as _;
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "view", Some(0..4), window, cx);
        });
    });
    assert!(
        cx.update(|_, cx| input.read(cx).is_composing()),
        "preedit 应重新进入 IME 组合态"
    );

    // 组合期间 ↓：候选切换，不移动面板高亮。
    cx.simulate_keystrokes("down");

    // 组合期间 Esc：只取消组合（unmark），面板保持打开。
    cx.simulate_keystrokes("escape");
    assert!(
        cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()),
        "组合态 Esc 不得关闭命令面板"
    );
    assert!(
        !cx.update(|_, cx| input.read(cx).is_composing()),
        "Esc 应取消 IME 组合态"
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // 取消组合后 Enter 执行首条命中（若组合期 ↓ 漏进面板，这里会变成第二条 ViewTable）。
    let expected = orbit_gpui::views::command_palette::filter_commands("view", &[])[0].command;
    cx.simulate_keystrokes("enter");
    assert_eq!(
        cx.update(|_, cx| *view.read(cx).executed.borrow()),
        Some(expected),
        "取消组合后回车应执行首条命中命令（组合期方向键未移动高亮）"
    );
    assert!(
        !cx.update(|_, cx| view.read(cx).palette.read(cx).is_open()),
        "执行命令后面板应关闭"
    );
}

/// 全局搜索浮层宿主：捕获 SearchEvent 供断言。
struct SearchImeDemo {
    overlay: Entity<SearchOverlay>,
    closed_events: Rc<Cell<usize>>,
    _sub: Subscription,
}

impl SearchImeDemo {
    fn new(service: tokio::runtime::Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let overlay = cx.new(|cx| SearchOverlay::new(service, false, window, cx));
        let closed_events = Rc::new(Cell::new(0));
        let sink = closed_events.clone();
        let sub = cx.subscribe(&overlay, move |_, _, event: &SearchEvent, _| {
            if matches!(event, SearchEvent::Closed) {
                sink.set(sink.get() + 1);
            }
        });
        Self {
            overlay,
            closed_events,
            _sub: sub,
        }
    }
}

impl Render for SearchImeDemo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().child(self.overlay.clone())
    }
}

/// R84：全局搜索浮层 IME 组合态 Esc 只取消组合（unmark），不关闭浮层；
/// 非组合态 Esc 照常关闭并发出 Closed。
#[gpui::test]
fn search_overlay_ime_composition_escape_cancels_without_closing(cx: &mut TestAppContext) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _guard = runtime.enter();
    let handle = runtime.handle().clone();
    let (view, cx) = cx.add_window_view(move |window, cx| SearchImeDemo::new(handle, window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let pool = sqlx::SqlitePool::connect_lazy("sqlite::memory:").expect("lazy pool");
        let overlay = view.read(cx).overlay.clone();
        overlay.update(cx, |overlay, cx| overlay.open(pool, window, cx));
        window.draw(cx).clear(cx);
    });
    assert!(cx.update(|_, cx| view.read(cx).overlay.read(cx).is_open()));
    let input = cx.update(|_, cx| view.read(cx).overlay.read(cx).input_entity());

    cx.update(|window, cx| {
        use gpui::EntityInputHandler as _;
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "view", Some(0..4), window, cx);
        });
    });
    assert!(cx.update(|_, cx| input.read(cx).is_composing()));

    // 组合态 Esc：只取消候选，不关闭搜索浮层。
    cx.simulate_keystrokes("escape");
    assert!(
        cx.update(|_, cx| view.read(cx).overlay.read(cx).is_open()),
        "组合态 Esc 不得关闭全局搜索浮层"
    );
    assert!(
        !cx.update(|_, cx| input.read(cx).is_composing()),
        "Esc 应取消 IME 组合态"
    );
    assert_eq!(cx.update(|_, cx| view.read(cx).closed_events.get()), 0);

    // 非组合态 Esc：正常关闭并发出 Closed。
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_keystrokes("escape");
    assert!(
        !cx.update(|_, cx| view.read(cx).overlay.read(cx).is_open()),
        "未组合时 Esc 应关闭搜索浮层"
    );
    assert_eq!(cx.update(|_, cx| view.read(cx).closed_events.get()), 1);
}

/// 设置页搜索框宿主：校验输入焦点识别，供根层 Ctrl+Z / `?` 让位。
struct SettingsFocusDemo {
    page: Option<Entity<orbit_gpui::views::settings::SettingsPage>>,
}

impl Render for SettingsFocusDemo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().size_full();
        if let Some(page) = self.page.clone() {
            root = root.child(page);
        }
        root
    }
}

#[gpui::test]
fn settings_search_text_focus_is_detected_and_released(cx: &mut TestAppContext) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _guard = runtime.enter();
    let handle = runtime.handle().clone();
    let (view, cx) = cx.add_window_view(|_, _| SettingsFocusDemo { page: None });
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let page = cx.new(|cx| {
            orbit_gpui::views::settings::SettingsPage::new(handle.clone(), false, window, cx)
        });
        view.update(cx, |this, cx| {
            this.page = Some(page);
            cx.notify();
        });
        window.draw(cx).clear(cx);
    });
    let page = cx.update(|_, cx| view.read(cx).page.clone().expect("settings page"));
    let input = cx.update(|_, cx| page.read(cx).section_search_entity());
    let focus = cx.update(|_, cx| input.read(cx).focus_handle(cx));
    cx.update(|window, cx| window.focus(&focus, cx));
    assert!(
        cx.update(|window, cx| { page.read(cx).has_text_focus(window, cx) }),
        "设置搜索框聚焦后应识别为文本输入焦点"
    );

    let other = cx.update(|_, cx| cx.focus_handle());
    cx.update(|window, cx| window.focus(&other, cx));
    assert!(
        !cx.update(|window, cx| { page.read(cx).has_text_focus(window, cx) }),
        "焦点离开设置输入后应释放文本焦点识别"
    );
}

/// R86：标签管理弹层——空回车只提示不写库；输入后回车提交，连按两次只建一条标签。
#[gpui::test]
fn label_manager_enter_submits_once_without_duplicates(cx: &mut TestAppContext) {
    use orbit_core::models::business::ListFilter;
    use orbit_gpui::views::label_manager::LabelManager;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let _guard = runtime.enter();
    let handle = runtime.handle().clone();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "orbit-gpui-label-r86-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create test dir");
    let db = dir.join("orbit.db");
    let pool = runtime
        .block_on(async { orbit_core::db::pool::init_pool_unencrypted(&db).await })
        .expect("init temp pool");

    let (view, cx) = cx.add_window_view(|window, cx| LabelManager::new(handle, window, cx));
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        view.update(cx, |mgr, cx| mgr.open(pool.clone(), window, cx));
        window.draw(cx).clear(cx);
    });

    let bounds = cx
        .debug_bounds("label-title-input")
        .expect("标签名输入框应渲染并带 debug_selector");
    let x = f32::from(bounds.center().x);
    let y = f32::from(bounds.center().y);
    cx.update(|window, cx| {
        dispatch_pointer_move(window, x, y, false, cx);
        dispatch_pointer_down(window, x, y, 1, cx);
        dispatch_pointer_up(window, x, y, cx);
        window.draw(cx).clear(cx);
    });

    let count_labels = |runtime: &tokio::runtime::Runtime, pool: &sqlx::SqlitePool| -> usize {
        runtime.block_on(async {
            orbit_core::api::business_api::list_todo_labels(
                pool,
                &ListFilter {
                    page: 1,
                    page_size: 200,
                    ..Default::default()
                },
            )
            .await
            .map(|labels| labels.len())
            .unwrap_or(0)
        })
    };
    // 同一测试线程上交替推进 tokio 任务与 GPUI 前台任务，避免跨线程调度被测试调度器判为不确定。
    let pump =
        |cx: &mut gpui::VisualTestContext, runtime: &tokio::runtime::Runtime, rounds: usize| {
            for _ in 0..rounds {
                runtime.block_on(async {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                });
                cx.run_until_parked();
            }
        };
    pump(cx, &runtime, 5);

    // 空输入回车：不写库。
    cx.simulate_keystrokes("enter");
    pump(cx, &runtime, 5);
    assert_eq!(count_labels(&runtime, &pool), 0, "空标签名不得落库");

    // 输入名称后连按两次回车：在途守卫只允许创建一条。
    for key in ["w", "o", "r", "k"] {
        cx.simulate_keystrokes(key);
    }
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("enter");
    for _ in 0..40 {
        pump(cx, &runtime, 1);
        if count_labels(&runtime, &pool) == 1 {
            break;
        }
    }
    pump(cx, &runtime, 5);
    assert_eq!(
        count_labels(&runtime, &pool),
        1,
        "回车应提交标签且重复回车不得创建多条"
    );

    let _ = runtime.block_on(pool.close());
    let _ = std::fs::remove_dir_all(&dir);
}

struct RepeatEditorDemo {
    editor: Option<Entity<orbit_gpui::views::repeat_editor::RepeatEditor>>,
    _sub: Option<Subscription>,
}

impl Render for RepeatEditorDemo {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div().p(px(16.));
        if let Some(editor) = self.editor.clone() {
            root = root.child(editor);
        }
        root
    }
}

/// R88：重复规则数字框回车即应用，输入修改后回车以最新数值提交。
#[gpui::test]
fn repeat_editor_enter_applies_latest_interval_value(cx: &mut TestAppContext) {
    use orbit_gpui::views::repeat_editor::{RepeatDraft, RepeatEditor, RepeatEditorEvent};

    let applied = Rc::new(RefCell::new(None::<RepeatDraft>));
    let applied_for_sub = applied.clone();
    let (view, cx) = cx.add_window_view(|_, _| RepeatEditorDemo {
        editor: None,
        _sub: None,
    });
    cx.update(|window, cx| {
        gpui_kit::init(cx);
        orbit_gpui::theme::apply(false, Some(window), cx);
        let editor = cx.new(|cx| RepeatEditor::new(window, cx));
        view.update(cx, |this, cx| {
            this._sub = Some(
                cx.subscribe(&editor, move |_, _, event: &RepeatEditorEvent, _| {
                    if let RepeatEditorEvent::Applied(draft) = event {
                        *applied_for_sub.borrow_mut() = Some(*draft);
                    }
                }),
            );
            this.editor = Some(editor.clone());
            cx.notify();
        });
        editor.update(cx, |editor, cx| {
            editor.set_draft(
                RepeatDraft {
                    mode: 1,
                    after: 2,
                    end_type: 2,
                    end_param: 7,
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
    });

    let bounds = cx
        .debug_bounds("repeat-end-count-field")
        .expect("次数输入框应渲染并带 debug_selector");
    let x = f32::from(bounds.center().x);
    let y = f32::from(bounds.center().y);
    cx.update(|window, cx| {
        dispatch_pointer_move(window, x, y, false, cx);
        dispatch_pointer_down(window, x, y, 1, cx);
        dispatch_pointer_up(window, x, y, cx);
        window.draw(cx).clear(cx);
    });

    cx.simulate_keystrokes("enter");
    assert_eq!(
        applied.borrow().map(|draft| draft.end_param),
        Some(7),
        "次数输入框回车应以当前次数应用"
    );

    *applied.borrow_mut() = None;
    cx.simulate_keystrokes("backspace");
    cx.simulate_keystrokes("3");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        applied.borrow().map(|draft| draft.end_param),
        Some(3),
        "修改次数后回车应提交最新数值"
    );
}
