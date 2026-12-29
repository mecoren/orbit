//! 无头交互行为：用 gpui 的 TestAppContext 真派发键盘事件，校验原语行为。
//!
//! B4 的结论不能再只靠源码假设：聚焦的按钮按 Enter/Space 必须走同一 `on_click`
//! （gpui 的 KeyboardClickEvent 路径），其它键不得触发。

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, KeyUpEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, Render, ScrollDelta, ScrollEvent, ScrollHandle,
    ScrollSource, TestAppContext, TouchPhase, Window, div, point, px,
};
use orbit_gpui::theme::Palette;
use orbit_gpui::ui::menu::{MenuAnchor, MenuHost, MenuHostGlobal, MenuItem};
use orbit_gpui::ui::splitter::{self, ResizeGuide, SplitPointer, SplitPreview, SplitSide};
use orbit_gpui::ui::widgets::{self, ButtonKind};
use orbit_gpui::views::command_palette::CommandPalette;
use orbit_gpui::views::date_picker::DatePicker;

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
