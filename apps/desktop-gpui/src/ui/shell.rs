//! 壳层控件：窗口按钮、页面页签、侧导航行、徽标。
//!
//! 几何照 Arke caption：标题栏 48、窗口按钮 32×32 圆角（2px 间距、贴右 8px）、导航行 36（选中
//! accent_soft + 左侧 3px 条）。顶部页签行与底部状态栏均已撤，
//! `tab` 仅留作历史原语。

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

use gpui_kit::base::ElementExt as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

use super::tokens::{
    FONT_SM, FONT_TINY, FONT_XS, ICON_MD, SPACE_LG, SPACE_MD, SPACE_SM, WEIGHT_MEDIUM,
    WEIGHT_SEMIBOLD,
};
use super::widgets::{self, icons};

// ── 侧栏共享滑动指示条（C5，Argus `layout.rs:342-385`） ───────────────────────
//
// Argus 用一张 `navigation_regions` 记录每个导航项的实测 bounds，再用一条共享
// 3×16 指示条从上一项中心滑到新项中心（250ms `ease_move`）。GPUI 侧用同一思路：
// 行在 `on_prepaint` 里登记窗口坐标，外层容器登记 top，渲染时换算成相对 y。
// 首帧（尚未测量）不画——与 Argus「方向切换后等一帧测量」同口径。

thread_local! {
    // bounded: 最多 512 行测量槽位；侧栏项目/筛选器频繁增删时超限清空重建
    /// 行窗口坐标（top, bottom），键 = 行 label / `project-{id}`（上一帧测量）。
    static NAV_ROW_BOUNDS: RefCell<HashMap<String, (f32, f32)>> =
        RefCell::new(HashMap::new());
    /// 侧栏外层容器窗口 top（指示条坐标原点）。
    static NAV_CONTAINER_TOP: Cell<Option<f32>> = const { Cell::new(None) };
    /// 共享指示条的滑移状态（线程局部，无需 Window 参数）。
    static NAV_MARK: RefCell<Option<NavMark>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
struct NavMark {
    from: f32,
    to: f32,
    since: Instant,
    seq: u64,
}

/// 指示条滑移时长（Argus `transition_slow` = 250ms）。
const NAV_MARK_MS: u64 = 250;

/// 侧栏外层容器 prepaint：记录窗口 top。
pub fn record_nav_container_top(bounds: Bounds<Pixels>) {
    NAV_CONTAINER_TOP.with(|top| top.set(Some(f32::from(bounds.top()))));
}

/// 行 prepaint 登记（应用侧项目行也用它）。
pub fn record_nav_row(key: &str, bounds: Bounds<Pixels>) {
    const MAX_NAV_ROWS: usize = 512;
    NAV_ROW_BOUNDS.with(|map| {
        let mut map = map.borrow_mut();
        if map.len() >= MAX_NAV_ROWS && !map.contains_key(key) {
            map.clear();
        }
        map.insert(
            key.to_owned(),
            (f32::from(bounds.top()), f32::from(bounds.bottom())),
        );
    });
}

/// 选中行上一帧的窗口坐标（top, bottom）。
pub fn nav_row_bounds(key: &str) -> Option<(f32, f32)> {
    NAV_ROW_BOUNDS.with(|map| map.borrow().get(key).copied())
}

/// 侧栏共享滑动指示条：`label` 为当前选中行的注册键。
///
/// 返回 `None` 表示本帧没有可用的测量（首帧 / 该行不可见），不画。
pub fn nav_indicator(palette: &Palette, label: &str) -> Option<AnyElement> {
    let (row_top, row_bottom) = nav_row_bounds(label)?;
    let container_top = NAV_CONTAINER_TOP.with(|top| top.get())?;
    let target = row_top - container_top + (row_bottom - row_top - 16.) / 2.;
    let now = Instant::now();
    let (from, to, seq) = NAV_MARK.with(|mark| {
        let mut mark = mark.borrow_mut();
        let seq = mark.as_ref().map_or(0, |m| m.seq);
        match mark.as_ref() {
            Some(m) if (m.to - target).abs() <= 0.01 => (m.from, m.to, m.seq),
            previous => {
                // 中断续播：从当前视觉位置出发，而不是跳回旧起点。
                let linear = previous.map_or(1.0, |m| {
                    (now.saturating_duration_since(m.since).as_secs_f32() * 1000.
                        / NAV_MARK_MS as f32)
                        .clamp(0., 1.)
                });
                let eased = super::motion::ease_move()(linear);
                let from = previous.map_or(target, |m| m.from + (m.to - m.from) * eased);
                let seq = seq.wrapping_add(1);
                *mark = Some(NavMark {
                    from,
                    to: target,
                    since: now,
                    seq,
                });
                (from, target, seq)
            }
        }
    });
    Some(
        div()
            .absolute()
            .left(px(theme::NAV_INSET))
            .w(px(3.))
            .h(px(16.))
            .rounded(px(2.))
            .bg(palette.accent)
            .with_animation(
                ("sidebar-nav-indicator", seq),
                Animation::new(super::motion::duration(super::motion::SLOW))
                    .with_easing(super::motion::ease_move()),
                move |mark, t| mark.top(px(from + (to - from) * t)),
            )
            .into_any_element(),
    )
}

/// 窗口右上三枚按钮（Arke caption 口径）：32×32 圆角、2px 间距、贴右 8px，
/// 垂直居中于 48 标题栏；拖动/最大化/最小化/关闭交给系统命中测试。
///
/// hover 走圆角洗底（非关闭档 `hover_strong`，关闭档 `danger` 底 + `on_danger`
/// 图标）；图标静止用 muted。`leading` 为置顶钮（第 4 钮，客户端普通控件，
/// 不参与 caption 命中测试）。
pub fn caption_buttons(palette: &Palette, maximized: bool, leading: Option<AnyElement>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(theme::CAPTION_BUTTON_GAP))
        .pr(px(theme::CAPTION_EDGE_PADDING))
        .h_full()
        .on_mouse_down(MouseButton::Left, |_, _, _| {})
        .when_some(leading, |row, element| row.child(element))
        .child(window_control(
            "caption-min",
            icons::WIN_MIN,
            false,
            WindowControlArea::Min,
            "最小化",
            palette,
        ))
        .child(window_control(
            "caption-max",
            if maximized {
                icons::WIN_RESTORE
            } else {
                icons::WIN_MAX
            },
            false,
            WindowControlArea::Max,
            if maximized { "还原" } else { "最大化" },
            palette,
        ))
        .child(window_control(
            "caption-close",
            icons::WIN_CLOSE,
            true,
            WindowControlArea::Close,
            "关闭",
            palette,
        ))
}

/// 窗口置顶按钮（标题栏第 4 钮）：32×32 圆角，与窗控三键同款（Arke caption 口径）。
///
/// 开启时图标取强调色（Argus「Kept on top, the pin is filled with the
/// accent」）；点击回调与 tooltip 由标题栏调用点挂——本原语只负责外观与几何，
/// 并吞掉按下事件（普通客户端控件，不能落进拖动区）。
pub fn caption_pin(palette: &Palette, on_top: bool) -> Stateful<Div> {
    let rest_fg = if on_top {
        palette.accent
    } else {
        palette.muted
    };
    let hover_bg = palette.hover_strong;
    let hover_fg = if on_top { palette.accent } else { palette.ink };
    let press_bg = palette.press;
    div()
        .id("caption-pin")
        .flex()
        .items_center()
        .justify_center()
        .w(px(theme::CAPTION_BUTTON_WIDTH))
        .h(px(theme::CAPTION_BUTTON_HEIGHT))
        .rounded(px(theme::radius_control()))
        .cursor_pointer()
        .text_color(rest_fg)
        .role(Role::Button)
        .accessibility_id("caption-on-top")
        .aria_label(if on_top {
            "取消窗口置顶"
        } else {
            "窗口置顶"
        })
        .aria_toggled(if on_top {
            Toggled::True
        } else {
            Toggled::False
        })
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .active(move |style| style.bg(press_bg).text_color(hover_fg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(widgets::glyph(widgets::icons::PIN, 16.))
}

fn window_control(
    id: &'static str,
    icon_path: &'static str,
    destructive: bool,
    area: WindowControlArea,
    label: &'static str,
    palette: &Palette,
) -> AnyElement {
    // Arke caption：静止 muted 图标；非关闭档 hover 走强洗底（wash_strong），
    // 关闭档 hover 走主题 danger 底 + on_danger 图标（不照搬 Windows 固定红）。
    let hover_bg = if destructive {
        palette.danger
    } else {
        palette.hover_strong
    };
    let hover_fg = if destructive {
        palette.on_danger
    } else {
        palette.muted
    };
    let press_bg = if destructive {
        palette.danger.opacity(0.9)
    } else {
        palette.press
    };
    let press_fg = if destructive {
        palette.on_danger
    } else {
        palette.ink
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(theme::CAPTION_BUTTON_WIDTH))
        .h(px(theme::CAPTION_BUTTON_HEIGHT))
        .rounded(px(theme::radius_control()))
        .cursor_pointer()
        .text_color(palette.muted)
        .role(Role::Button)
        .aria_label(label)
        .window_control_area(area)
        .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
        .active(move |style| style.bg(press_bg).text_color(press_fg))
        .child(widgets::glyph(icon_path, 16.))
        .into_any_element()
}

/// 页签：32 高、水平 12、13px；选中文字 ink。
///
/// 底部 16×3 指示条由 `page_bar` 统一绘制（单条 250ms 滑动），页签本身
/// 不再各画一份，否则切页时会出现两条指示条交叠。
pub fn tab(
    palette: &Palette,
    id: &'static str,
    label: &'static str,
    active: bool,
) -> Stateful<Div> {
    let text_color = if active { palette.ink } else { palette.muted };
    let hover_bg = if active {
        palette.hover_strong
    } else {
        palette.hover
    };
    widgets::keyboard_focus(
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .h(px(theme::TAB_BAR_HEIGHT))
            .px(px(SPACE_LG))
            .rounded(px(crate::theme::radius_control()))
            .cursor_pointer()
            .text_size(crate::theme::font(FONT_SM))
            .font_weight(FontWeight(WEIGHT_MEDIUM))
            .text_color(text_color)
            .hover(move |style| style.bg(hover_bg).text_color(palette.ink))
            .active(move |style| style.bg(palette.press))
            .child(label),
        palette.accent,
    )
}

/// 侧导航行（Arke）：32 高、mx 8、px 8、gap 8、圆角 8；
/// 选中采用中性纸面填充 + 1px hairline，图标 16 无独立 tile 底。
pub fn nav_row(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<SharedString>,
    count: Option<i64>,
    active: bool,
    color: Option<Hsla>,
) -> Stateful<Div> {
    let active_bg = if palette.dark {
        crate::theme::mix(palette.layer, palette.ink, 0.07)
    } else {
        palette.card()
    };
    let bg = if active {
        active_bg
    } else {
        palette.hover.opacity(0.)
    };
    let fg = palette.ink;
    let icon_color = color.unwrap_or(if active { palette.ink } else { palette.muted });
    let hover_bg = if active { active_bg } else { palette.hover };

    let label: SharedString = label.into();
    let bounds_key = label.to_string();
    let mut row = div()
        .id(id)
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(SPACE_MD))
        .h(px(32.))
        .mx(px(theme::NAV_INSET))
        .px(px(SPACE_MD))
        .rounded(px(crate::theme::radius_control()))
        .border_1()
        .border_color(if active {
            palette.stroke
        } else {
            palette.stroke.opacity(0.)
        })
        .bg(bg)
        .text_color(fg)
        .text_size(crate::theme::font(FONT_SM))
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(label.clone())
        .hover(move |style| style.bg(hover_bg).text_color(fg));
    if active {
        // R81：选中态底色 120ms 淡入（与命令面板 R79 / 搜索 R80 同源；减弱动效 duration=0 直接落位）。
        // 用侧栏底色覆盖层从实心淡出，终帧 opacity=0 → 静态像素与旧版一致。
        let fade_ms = super::motion::duration(std::time::Duration::from_millis(120));
        let cover = palette.background;
        row = row.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .right(px(0.))
                .bottom(px(0.))
                .rounded(px(crate::theme::radius_control()))
                .bg(cover)
                .with_animation(
                    ElementId::Name(format!("nav-row-hl-{bounds_key}").into()),
                    Animation::new(fade_ms),
                    |el, delta| el.opacity(1. - delta),
                ),
        );
    }
    row = row
        .child(widgets::icon(icon_path, ICON_MD, icon_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight(if active { WEIGHT_MEDIUM } else { 400. }))
                .child(label),
        );

    if let Some(count) = count {
        // R89：计数徽标变更 160ms 淡入（减弱动效 duration=0 直接落位；几何不变）。
        let settle_ms = super::motion::duration(std::time::Duration::from_millis(160));
        let settle_id = ElementId::Name(format!("nav-count-{bounds_key}-{count}").into());
        row = row.child(
            div()
                .flex_shrink_0()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(if active {
                    palette.accent.opacity(0.78)
                } else {
                    palette.faint
                })
                .with_animation(settle_id, Animation::new(settle_ms), |el, delta| {
                    el.opacity(0.35 + 0.65 * delta)
                })
                .child(count.to_string()),
        );
    }

    // 选中行仍登记实测 bounds（保留给其它几何探针/滚动定位）。
    row = row.on_prepaint(move |bounds, _window, _cx| record_nav_row(&bounds_key, bounds));
    row = widgets::keyboard_focus(row, palette.accent);
    row
}

/// 侧栏底部图标钮（Arke `sidebar/foot.rs` 的 `foot_button`）：32×32、圆角 8、纯图标 16；
/// 选中走中性纸面填充 + 1px hairline + `elev_thumb` 轻阴影，未选中 hover 出浅灰洗底。
pub fn nav_foot_button(
    palette: &Palette,
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let active_bg = if palette.dark {
        crate::theme::mix(palette.layer, palette.ink, 0.07)
    } else {
        palette.card()
    };
    let bg = if active {
        active_bg
    } else {
        palette.hover.opacity(0.)
    };
    let hover_bg = if active { active_bg } else { palette.hover };
    let fg = if active { palette.ink } else { palette.muted };
    let label: SharedString = label.into();
    let mut button = div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(32.))
        .rounded(px(crate::theme::radius_control()))
        .border_1()
        .border_color(if active {
            palette.stroke
        } else {
            palette.stroke.opacity(0.)
        })
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .role(Role::Button)
        .aria_label(label)
        .hover(move |style| style.bg(hover_bg).text_color(fg))
        .active(move |style| style.bg(palette.press).text_color(fg))
        .child(widgets::icon(icon_path, ICON_MD, fg));
    if active {
        button = button.shadow(super::motion::thumb_shadow(palette.dark));
    }
    widgets::keyboard_focus(button, palette.accent)
}

/// 侧导航的分组标题（视图 / 项目 / 筛选器）：与 `nav_row` 同高 32（不再单设 28 + pt，
/// label 与导航行同一中线），14px SEMIBOLD muted。
pub fn nav_section(palette: &Palette, label: &'static str) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .h(px(32.))
        .px(px(SPACE_MD))
        .text_size(crate::theme::font(FONT_SM))
        .font_weight(FontWeight(WEIGHT_SEMIBOLD))
        .text_color(palette.muted)
        .child(label)
}

/// 三色细线签名（主蓝 / 青 / 深靛 各 1/3，24×3 圆头）：只做页脚/状态栏
/// 品牌签名，不做大面积色块（飞书-inspired 规范）。
pub fn signature_bar(palette: &Palette) -> Div {
    if !palette.has_aura() {
        return div();
    }
    div()
        .flex()
        .flex_shrink_0()
        .w(px(24.))
        .h(px(3.))
        .rounded(px(crate::theme::radius_pill()))
        .overflow_hidden()
        .child(div().flex_1().h_full().bg(palette.brand_blue()))
        .child(div().flex_1().h_full().bg(palette.brand_teal()))
        .child(div().flex_1().h_full().bg(palette.brand_indigo()))
}

/// 页面顶部「清透青蓝晨雾」光带（飞书-inspired 签名）：蓝→青极浅斜向渐变，
/// 向下渐隐到页面底色；只做背景、不参与布局（绝对定位在根容器底层）。
pub fn aura_backdrop(palette: &Palette) -> AnyElement {
    let band = gpui_kit::linear_gradient(
        135.,
        gpui_kit::linear_color_stop(palette.mist_from(), 0.),
        gpui_kit::linear_color_stop(palette.mist_to(), 1.),
    );
    let fade = gpui_kit::linear_gradient(
        180.,
        gpui_kit::linear_color_stop(palette.background.opacity(0.), 0.),
        gpui_kit::linear_color_stop(palette.background, 1.),
    );
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(240.))
        .flex()
        .flex_col()
        .child(div().h(px(150.)).w_full().bg(band))
        .child(div().flex_1().w_full().bg(fade))
        .into_any_element()
}

/// 状态栏胶囊徽标：20 高、px8、1px 边框、999 圆角（Argus 版本号/权限徽标）。
///
/// `active` = 强调态（accent 8% 底 + accent 40% 边框 + accent 文字）；
/// 非活跃为普通 stroke 边框 + muted 文字。
pub fn status_badge(palette: &Palette, label: impl Into<SharedString>, active: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(px(20.))
        .my(px(-2.))
        .px(px(8.))
        .border_1()
        .border_color(if active {
            palette.accent.opacity(0.4)
        } else {
            palette.stroke
        })
        .rounded(px(crate::theme::radius_pill()))
        .bg(if active {
            palette.accent.opacity(0.08)
        } else {
            palette.background.opacity(0.)
        })
        .text_size(crate::theme::font(FONT_XS))
        .text_color(if active {
            palette.accent
        } else {
            palette.muted
        })
        .whitespace_nowrap()
        .child(label.into())
}

/// 状态栏点分隔。
pub fn status_dot(palette: &Palette) -> Div {
    div()
        .size(px(3.))
        .rounded(px(crate::theme::radius_pill()))
        .bg(palette.faint.opacity(0.6))
}

/// 空页占位（未选择页签/未实现页）。
pub fn placeholder_page(
    palette: &Palette,
    title: &'static str,
    hint: impl Into<SharedString>,
) -> Div {
    let hint: SharedString = hint.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(SPACE_SM))
        .py(px(64.))
        .child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .font_weight(FontWeight(WEIGHT_SEMIBOLD))
                .text_color(palette.ink)
                .child(title),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(palette.muted)
                .child(hint),
        )
}
