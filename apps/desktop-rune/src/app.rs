//! 根视图：标题栏 48 + 侧栏 184 + 状态栏 31 + 页面区。
//!
//! 几何照 `apps/desktop-gpui/src/app.rs`（Argus 基线）：1280×832 下
//! `48 + 内容 753 + 31 = 832`；Todo 页另有 6+32+6 的动作行，内容 709。
//! P1 只装配壳层与空态，数据接线在 P4/P5。

use rune::{Color, Cx, El, col, el, icon, row, text};

use crate::state::{Page, QuickView, State, ThemeMode};
use crate::theme::{self, Palette};
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets;
use crate::ui::widgets::NONE;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.theme_mode.resolve(cx.system_dark());
    let p = Palette::of(dark);
    let insets = cx.chrome_insets();

    let body = row()
        .key("shell-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(if s.sidebar_collapsed {
            sidebar_rail(s, &p)
        } else {
            sidebar(s, &p)
        })
        .child(page_area(s, &p));

    col()
        .key("orbit-root")
        .w_full()
        .h_full()
        .fill(p.background)
        .child(titlebar(s, &p, insets))
        .child(body)
        .child(status_bar(s, &p))
}

// ── 标题栏 ───────────────────────────────────────────────────────────────────

fn titlebar(s: &State, p: &Palette, insets: rune::ChromeInsets) -> El {
    let theme_icon = match s.theme_mode {
        ThemeMode::System => &icons::MONITOR,
        ThemeMode::Light => &icons::SUN,
        ThemeMode::Dark => &icons::MOON,
    };
    row()
        .key("titlebar")
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .fill(p.background)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .center_y()
        .child(brand(p))
        .child(
            row()
                .key("titlebar-center")
                .grow(1.0)
                .min_w(0.0)
                .justify_center()
                .px(SPACE_LG)
                .child(search_box(p)),
        )
        .child(
            row()
                .key("titlebar-actions")
                .gap(2.0)
                .pr(insets.trailing.max(SPACE_XS))
                .center_y()
                .child(widgets::icon_button(
                    p,
                    "sync",
                    &icons::CLOUD,
                    "同步",
                    false,
                    |_: &mut State| {},
                ))
                .child(widgets::icon_button(
                    p,
                    "refresh",
                    &icons::REFRESH_CW,
                    "刷新",
                    false,
                    |_: &mut State| {},
                ))
                .child(widgets::icon_button(
                    p,
                    "theme",
                    theme_icon,
                    s.theme_mode.label(),
                    s.theme_mode != ThemeMode::System,
                    |s: &mut State| s.theme_mode = s.theme_mode.cycle(),
                ))
                .child(widgets::icon_button(
                    p,
                    "sidebar-toggle",
                    &icons::PANEL_LEFT,
                    if s.sidebar_collapsed {
                        "展开侧栏"
                    } else {
                        "折叠侧栏"
                    },
                    s.sidebar_collapsed,
                    |s: &mut State| s.sidebar_collapsed = !s.sidebar_collapsed,
                )),
        )
}

fn brand(p: &Palette) -> El {
    row()
        .key("brand")
        .w(NAV_WIDTH)
        .h_full()
        .pl(SPACE_LG)
        .gap(SPACE_TEN)
        .center_y()
        .window_drag()
        .child(
            el().key("brand-mark")
                .size(ICON_BRAND, ICON_BRAND)
                .radius(ICON_BRAND / 2.0)
                .border(2.0, p.accent)
                .center()
                .child(el().size(6.0, 6.0).radius(3.0).fill(p.accent)),
        )
        .child(text("循迹").font(theme::TEXT_14_SEMIBOLD).color(p.ink))
}

fn search_box(p: &Palette) -> El {
    row()
        .key("global-search")
        .w(360.0)
        .h(CONTROL_HEIGHT)
        .px(SPACE_TEN)
        .gap(SPACE_MD)
        .center_y()
        .radius(RADIUS)
        .border(1.0, p.stroke)
        .fill(p.control)
        .child(icon(&icons::SEARCH, ICON_MD).color(p.muted))
        .child(
            text("搜索任务、项目或标签")
                .font(theme::TEXT_SMALL)
                .color(p.faint)
                .grow(1.0)
                .truncate(),
        )
        .child(widgets::kbd(p, "Ctrl+F"))
}

// ── 侧栏 ─────────────────────────────────────────────────────────────────────

fn sidebar(s: &State, p: &Palette) -> El {
    let mut views = col()
        .key("sidebar-views")
        .w_full()
        .gap(2.0)
        .pt(SPACE_MD)
        .pb(SPACE_MD);
    views = views.child(widgets::nav_section::<State>(p, "视图", None));
    for q in QuickView::ALL {
        let active = s.page == Page::Todo && s.quick == q;
        views = views.child(widgets::nav_row(
            p,
            format!("quick-{:?}", q),
            quick_icon(q),
            q.label(),
            Some(0),
            active,
            move |s: &mut State| {
                s.page = Page::Todo;
                s.quick = q;
            },
        ));
    }

    col()
        .key("sidebar")
        .w(NAV_WIDTH)
        .h_full()
        .fill(p.background)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.stroke)
        .child(
            views
                .scroll(rune::ScrollSpec::default())
                .grow(1.0)
                .min_h(0.0),
        )
        .child(
            col()
                .key("sidebar-footer")
                .w_full()
                .padding(SPACE_SM)
                .gap(2.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.stroke)
                .child(widgets::nav_row(
                    p,
                    "footer-stats",
                    &icons::BAR_CHART_3,
                    "统计",
                    None,
                    s.page == Page::Stats,
                    |s: &mut State| s.page = Page::Stats,
                ))
                .child(widgets::nav_row(
                    p,
                    "footer-trash",
                    &icons::TRASH_2,
                    "回收站",
                    None,
                    s.page == Page::Trash,
                    |s: &mut State| s.page = Page::Trash,
                ))
                .child(widgets::nav_row(
                    p,
                    "footer-settings",
                    &icons::SETTINGS,
                    "设置",
                    None,
                    s.page == Page::Settings,
                    |s: &mut State| s.page = Page::Settings,
                ))
                .child(widgets::nav_row(
                    p,
                    "footer-about",
                    &icons::INFO,
                    "关于",
                    None,
                    s.page == Page::About,
                    |s: &mut State| s.page = Page::About,
                )),
        )
}

fn sidebar_rail(s: &State, p: &Palette) -> El {
    let mut rail = col()
        .key("sidebar-rail")
        .w(NAV_RAIL_WIDTH)
        .h_full()
        .items_center()
        .pt(SPACE_MD)
        .gap(2.0)
        .fill(p.background)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.stroke)
        .child(widgets::icon_button(
            p,
            "rail-expand",
            &icons::PANEL_LEFT_OPEN,
            "展开侧栏",
            false,
            |s: &mut State| s.sidebar_collapsed = false,
        ));
    for q in QuickView::ALL {
        let active = s.page == Page::Todo && s.quick == q;
        rail = rail.child(
            col()
                .key(format!("rail-{:?}", q))
                .my(2.0)
                .child(widgets::icon_button(
                    p,
                    format!("rail-btn-{:?}", q),
                    quick_icon(q),
                    q.label(),
                    active,
                    move |s: &mut State| {
                        s.page = Page::Todo;
                        s.quick = q;
                    },
                )),
        );
    }
    rail.child(el().grow(1.0)).child(widgets::icon_button(
        p,
        "rail-stats",
        &icons::BAR_CHART_3,
        "统计",
        s.page == Page::Stats,
        |s: &mut State| s.page = Page::Stats,
    ))
}

fn quick_icon(q: QuickView) -> &'static rune::Icon {
    match q {
        QuickView::MyDay => &icons::SUN_MEDIUM,
        QuickView::All => &icons::INBOX,
        QuickView::Undone => &icons::LIST_TODO,
        QuickView::Done => &icons::CIRCLE_CHECK,
        QuickView::Today => &icons::CALENDAR,
        QuickView::Planned => &icons::CLOCK,
        QuickView::Week => &icons::CALENDAR_DAYS,
        QuickView::Favorite => &icons::STAR,
    }
}

// ── 页面区 ───────────────────────────────────────────────────────────────────

fn page_area(s: &State, p: &Palette) -> El {
    col()
        .key("page-area")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .child(match s.page {
            Page::Todo => todo_page(s, p),
            Page::Stats => simple_page(p, "统计", "完成趋势与分布", &icons::BAR_CHART_3),
            Page::Trash => {
                simple_page(p, "回收站", "已删除的任务在这里保留 30 天", &icons::TRASH_2)
            }
            Page::Settings => settings_page(p),
            Page::About => about_page(p),
        })
}

fn page_action_bar(s: &State, p: &Palette) -> El {
    let mut views = row()
        .key("view-segment")
        .h(CONTROL_MEDIUM + 4.0)
        .padding(2.0)
        .gap(2.0)
        .radius(RADIUS_MENU)
        .border(1.0, p.stroke)
        .fill(p.control);
    for (key, ic, name, on) in [
        ("view-list", &icons::LIST, "列表", true),
        ("view-boards", &icons::COLUMNS_3, "看板", false),
        ("view-calendar", &icons::CALENDAR, "日历", false),
        ("view-table", &icons::TABLE, "表格", false),
        ("view-matrix", &icons::LAYOUT_GRID, "矩阵", false),
    ] {
        views = views.child(
            el().key(key)
                .role("button")
                .label(name)
                .help(name)
                .size(if on { 52.0 } else { 32.0 }, CONTROL_MEDIUM)
                .radius(RADIUS)
                .center()
                .fill(if on { p.control_checked } else { NONE })
                .border(if on { 1.0 } else { 0.0 }, if on { p.stroke } else { NONE })
                .hover(p.hover)
                .press(p.press)
                .on_press(|_: &mut State| {})
                .child(icon(ic, ICON_MD).color(if on { p.ink } else { p.muted })),
        );
    }

    row()
        .key("page-actions")
        .w_full()
        .h(PAGE_ACTION_HEIGHT)
        .mt(PAGE_ACTION_GAP)
        .mb(PAGE_ACTION_GAP)
        .px(SPACE_LG)
        .center_y()
        .justify_between()
        .child(el().grow(1.0).min_w(16.0).h_full().window_drag())
        .child(
            row()
                .key("page-actions-trailing")
                .gap(2.0)
                .center_y()
                .child(primary_button(
                    p,
                    "new-task",
                    &icons::PLUS,
                    "新建",
                    |_: &mut State| {},
                ))
                .child(ghost_button(
                    p,
                    "templates",
                    &icons::LAYERS,
                    "模板",
                    |_: &mut State| {},
                ))
                .child(views)
                .child(widgets::icon_button_small(
                    p,
                    "toggle-details",
                    &icons::PANEL_LEFT,
                    "任务详情",
                    false,
                    |_: &mut State| {},
                ))
                .child(widgets::v_divider(p))
                .child(widgets::icon_button_small(
                    p,
                    "page-more",
                    &icons::ELLIPSIS,
                    "更多",
                    false,
                    |_: &mut State| {},
                )),
        )
}

fn primary_button<S: 'static>(
    p: &Palette,
    key: impl Into<String> + rune::IntoMemoKey,
    ic: &'static rune::Icon,
    name: &'static str,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .h(CONTROL_MEDIUM)
        .px(SPACE_TEN)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS)
        .fill(p.accent)
        .hover(Color {
            a: 0.88,
            ..p.accent
        })
        .press(p.press)
        .on_press(on_press)
        .child(icon(ic, ICON_SM).color(p.on_accent))
        .child(text(name).font(theme::TEXT_SMALL_MEDIUM).color(p.on_accent))
}

fn ghost_button<S: 'static>(
    p: &Palette,
    key: impl Into<String> + rune::IntoMemoKey,
    ic: &'static rune::Icon,
    name: &'static str,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .h(CONTROL_MEDIUM)
        .px(SPACE_MD)
        .gap(SPACE_SM)
        .center_y()
        .radius(RADIUS)
        .hover(p.hover)
        .press(p.press)
        .on_press(on_press)
        .child(icon(ic, ICON_SM).color(p.muted))
        .child(text(name).font(theme::TEXT_SMALL).color(p.muted))
}

fn todo_page(s: &State, p: &Palette) -> El {
    col()
        .key("todo-page")
        .w_full()
        .h_full()
        .child(page_action_bar(s, p))
        .child(
            row()
                .key("todo-content")
                .grow(1.0)
                .min_h(0.0)
                .px(SPACE_LG)
                .pb(SPACE_LG)
                .child(
                    widgets::card(p)
                        .key("todo-card")
                        .grow(1.0)
                        .h_full()
                        .child(card_header(s, p))
                        .child(col().key("todo-empty").grow(1.0).min_h(0.0).center().child(
                            widgets::empty_state(
                                p,
                                &icons::INBOX,
                                "没有符合条件的任务",
                                "用上方输入框快速添加，或点「新建」填写日期、标签等字段。",
                            ),
                        )),
                ),
        )
}

fn card_header(s: &State, p: &Palette) -> El {
    row()
        .key("card-header")
        .w_full()
        .h(40.0)
        .px(SPACE_LG)
        .gap(SPACE_MD)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.stroke)
        .child(el().size(8.0, 8.0).radius(4.0).fill(p.accent))
        .child(
            text(s.quick.label())
                .font(theme::TEXT_UI_SEMIBOLD)
                .color(p.ink),
        )
        .child(widgets::count_pill(p, 0))
        .child(text("已完成 0").font(theme::TEXT_CAPTION).color(p.faint))
        .child(el().grow(1.0))
        .child(
            row()
                .key("quick-add")
                .w(400.0)
                .h(CONTROL_HEIGHT)
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .center_y()
                .radius(RADIUS)
                .border(1.0, p.stroke)
                .fill(p.control)
                .child(icon(&icons::PLUS, ICON_SM).color(p.faint))
                .child(
                    text("添加任务，回车创建…")
                        .font(theme::TEXT_SMALL)
                        .color(p.faint)
                        .grow(1.0)
                        .truncate(),
                )
                .child(widgets::kbd(p, "Enter")),
        )
}

fn simple_page(
    p: &Palette,
    title: &'static str,
    hint: &'static str,
    ic: &'static rune::Icon,
) -> El {
    col()
        .key(format!("page-{title}"))
        .w_full()
        .h_full()
        .px(SPACE_LG)
        .py(SPACE_LG)
        .child(
            widgets::card(p)
                .grow(1.0)
                .h_full()
                .center()
                .child(widgets::empty_state(p, ic, title, hint)),
        )
}

fn settings_page(p: &Palette) -> El {
    row()
        .key("settings-page")
        .w_full()
        .h_full()
        .child(
            col()
                .key("settings-nav")
                .w(NAV_WIDTH)
                .h_full()
                .padding(SPACE_MD)
                .gap(2.0)
                .fill(p.layer)
                .border_sides([0.0, 1.0, 0.0, 0.0], p.stroke)
                .child(
                    text("设置")
                        .font(theme::TEXT_14_SEMIBOLD)
                        .color(p.ink)
                        .px(SPACE_LG)
                        .pt(SPACE_MD)
                        .pb(SPACE_LG),
                )
                .child(settings_nav_row(p, "外观", &icons::SUN, true))
                .child(settings_nav_row(p, "数据", &icons::INBOX, false))
                .child(settings_nav_row(p, "待办", &icons::LIST_TODO, false))
                .child(settings_nav_row(p, "日历", &icons::CALENDAR, false))
                .child(settings_nav_row(p, "安全", &icons::LOCK, false))
                .child(settings_nav_row(p, "通知", &icons::BELL, false))
                .child(settings_nav_row(p, "快捷键", &icons::KEYBOARD, false))
                .child(settings_nav_row(p, "关于", &icons::INFO, false)),
        )
        .child(
            col()
                .key("settings-scroll")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .scroll(rune::ScrollSpec::default())
                .px(40.0)
                .py(SPACE_XXL)
                .items_center()
                .child(
                    col()
                        .key("settings-column")
                        .w_full()
                        .max_w(720.0)
                        .gap(SPACE_XL)
                        .child(settings_card(
                            p,
                            "外观",
                            "主题、强调色与字号",
                            &["主题：跟随系统", "强调色：系统默认", "字号：默认"],
                        )),
                ),
        )
}

fn settings_nav_row(p: &Palette, name: &'static str, ic: &'static rune::Icon, active: bool) -> El {
    row()
        .key(format!("settings-nav-{name}"))
        .w_full()
        .h(44.0)
        .px(SPACE_LG)
        .gap(SPACE_LG)
        .center_y()
        .radius(RADIUS_MENU)
        .fill(if active { p.accent_soft() } else { NONE })
        .hover(if active {
            p.accent_on_control()
        } else {
            p.hover
        })
        .on_press(|_: &mut State| {})
        .child(icon(ic, ICON_MD).color(if active { p.accent } else { p.muted }))
        .child(
            text(name)
                .font(theme::TEXT_SMALL)
                .color(if active { p.accent } else { p.ink }),
        )
}

fn settings_card(
    p: &Palette,
    title: &'static str,
    desc: &'static str,
    rows: &[&'static str],
) -> El {
    let mut body = col().key("settings-card-body").w_full();
    for (i, r) in rows.iter().enumerate() {
        body = body.child(
            row()
                .key(format!("setting-{i}"))
                .w_full()
                .h(44.0)
                .px(SPACE_XL)
                .gap(SPACE_XL)
                .center_y()
                .border_sides(
                    if i + 1 == rows.len() {
                        [0.0; 4]
                    } else {
                        [0.0, 0.0, 1.0, 0.0]
                    },
                    p.stroke,
                )
                .child(text(*r).font(theme::TEXT_SMALL).color(p.ink).w(132.0)),
        );
    }
    widgets::card(p).w_full().child(
        col()
            .key("settings-card")
            .w_full()
            .child(
                col()
                    .key("settings-card-head")
                    .w_full()
                    .px(SPACE_XL)
                    .pt(SPACE_XL)
                    .pb(SPACE_LG)
                    .gap(SPACE_XS)
                    .child(text(title).font(theme::TEXT_20_SEMIBOLD).color(p.ink))
                    .child(text(desc).font(theme::TEXT_SMALL).color(p.muted)),
            )
            .child(body),
    )
}

fn about_page(p: &Palette) -> El {
    col().key("about-page").w_full().h_full().center().child(
        widgets::card(p)
            .w(420.0)
            .padding(SPACE_XXXL)
            .gap(SPACE_MD)
            .items_center()
            .child(
                el().size(48.0, 48.0)
                    .radius(24.0)
                    .border(3.0, p.accent)
                    .center()
                    .child(el().size(10.0, 10.0).radius(5.0).fill(p.accent)),
            )
            .child(
                text("循迹 Orbit")
                    .font(theme::TEXT_20_SEMIBOLD)
                    .color(p.ink),
            )
            .child(
                text(format!("版本 {}", env!("CARGO_PKG_VERSION")))
                    .font(theme::TEXT_SMALL)
                    .color(p.muted),
            )
            .child(
                text("本地优先的跨平台任务管理应用：无账号、无遥测、端到端加密。")
                    .font(theme::TEXT_SMALL)
                    .color(p.faint)
                    .wrap(),
            ),
    )
}

// ── 状态栏 ───────────────────────────────────────────────────────────────────

fn status_bar(s: &State, p: &Palette) -> El {
    row()
        .key("statusbar")
        .w_full()
        .h(STATUS_BAR_HEIGHT)
        .px(SPACE_XL)
        .pt(SPACE_SM)
        .pb(SPACE_MD)
        .gap(SPACE_XXL)
        .center_y()
        .justify_between()
        .fill(p.background)
        .child(
            row()
                .gap(SPACE_XXL)
                .center_y()
                .child(widgets::status_badge(
                    p,
                    format!("v{}", env!("CARGO_PKG_VERSION")),
                    false,
                ))
                .child(widgets::status_figure(p, "任务", 0))
                .child(widgets::status_figure(p, "未完成", 0))
                .child(widgets::status_figure(p, "已完成", 0))
                .child(widgets::status_figure(p, "今日", 0)),
        )
        .child(
            row()
                .gap(SPACE_XXL)
                .center_y()
                .child(
                    text("本地优先 · 无遥测")
                        .font(theme::TEXT_SMALL)
                        .color(p.faint),
                )
                .child(
                    text(s.theme_mode.label())
                        .font(theme::TEXT_SMALL)
                        .color(p.faint),
                )
                .child(widgets::status_badge(p, "未加密", false)),
        )
}
