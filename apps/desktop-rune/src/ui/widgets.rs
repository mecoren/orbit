//! 原语层控件：图标钮、导航行、分段、胶囊、键帽、卡片、状态栏片段。
//!
//! 与 `apps/desktop-gpui/src/ui/{widgets,shell}.rs` 同口径：尺寸/颜色只从
//! `tokens` 与 `Palette` 取，页面不手搓控件级样式。

#![allow(dead_code)]

use rune::{Color, El, Icon, TextStyle, col, el, icon, row, text};

use super::icons;
use super::tokens::*;
use crate::theme::{Palette, mix};

/// 透明（用于「无底色」占位，避免页面写 `Color::TRANSPARENT` 语义不明）。
pub const NONE: Color = Color::TRANSPARENT;

/// 常用文本：`text(content).font(style).color(color)`。
pub fn label(content: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(content.into()).font(style).color(color)
}

/// 加载骨架条：按时间相位缓变底色（搜索浮层加载态用；不依赖文本与字体缩放）。
pub fn skeleton_bar(p: &Palette, width: f32, phase: f64) -> El {
    let wave = (phase * std::f64::consts::TAU * 0.6).sin() as f32 * 0.5 + 0.5;
    el().w(width)
        .h(10.0)
        .radius(RADIUS_PILL)
        .fill(mix(p.control, p.stroke, 0.20 + wave * 0.35))
}

/// 关键词高亮文本：命中片段用强调色 + 半粗，其余沿用 base 样式；
/// 不改变行高/截断规则（调用方照常链 `.truncate()`）。
pub fn highlighted_text(
    content: impl Into<String>,
    keyword: &str,
    style: TextStyle,
    color: Color,
    highlight: Color,
) -> El {
    let content = content.into();
    let ranges = crate::logic::highlight_ranges(&content, keyword);
    highlighted_spans(content, ranges, style, color, highlight)
}

/// 给定命中区间的富文本：供模糊匹配（命令面板）等已有区间的高亮复用。
pub fn highlighted_spans(
    content: impl Into<String>,
    ranges: impl IntoIterator<Item = std::ops::Range<usize>>,
    style: TextStyle,
    color: Color,
    highlight: Color,
) -> El {
    let content = content.into();
    let spans: Vec<rune::Span> = ranges
        .into_iter()
        .filter(|range| range.start < range.end && range.end <= content.len())
        .map(|range| {
            rune::Span::new(range.start, range.end)
                .color(highlight)
                .weight(WEIGHT_SEMIBOLD)
        })
        .collect();
    let mut line = text(content).font(style).color(color);
    if !spans.is_empty() {
        line = line.spans(spans);
    }
    line
}

/// 开关原语（Argus `toggle` 几何）：26px「开/关」文案 + 40×20 轨道；
/// 关闭态透明底 + muted 描边，开启态强调色；拇指关闭 12×12、开启 17×14。
pub fn toggle<S: 'static>(
    p: &Palette,
    key: &'static str,
    on: bool,
    label: &'static str,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    row()
        .gap(8.0)
        .center_y()
        .child(
            row().w(26.0).justify_end().center_y().child(
                text(if on { "开" } else { "关" })
                    .font(crate::theme::style(crate::theme::TEXT_UI))
                    .color(p.muted),
            ),
        )
        .child(
            el().key(key)
                .role("switch")
                .label(label)
                .checked(on)
                .focusable(true)
                .w(40.0)
                .h(20.0)
                .radius(10.0)
                .fill(if on { p.accent } else { NONE })
                .border(1.0, if on { p.accent } else { p.muted })
                .hover(if on {
                    crate::theme::brighter(p.accent, 1.08)
                } else {
                    NONE
                })
                // Argus 拇指统一基座 12×12，group hover 放大到 14×14（开/关同档；
                // 库内只有等比 group_scale，17×14 的按压非等比档不做，见 docs/19）。
                .hover_group()
                .motion(rune::Spring::new(0.167, 0.0))
                .press_group()
                .on_press(on_press)
                .child(
                    // Argus 行程 20：关 off 左缘 3 / 开 on 左缘 23（40−12−5）。
                    el().absolute(if on { 23.0 } else { 3.0 }, 0.0)
                        .w(12.0)
                        .h_full()
                        .center()
                        .child(
                            el().key(format!("{key}-knob"))
                                .size(12.0, 12.0)
                                .radius(6.0)
                                .fill(if on { p.on_accent } else { p.muted })
                                .motion(rune::Spring::new(0.167, 0.0))
                                .shadow(1.0, 3.0, p.stroke)
                                // Argus 12→hover 14→press 17×14：hover 走等比 group_scale(14/12)，
                                // 按压由祖先 press_group 驱动非等比仿射变换，两者相乘得 17×14
                                //（17/14 × 14/12 = 17/12；纵向 1.0 × 14/12 = 14/12）。
                                .group_scale(14.0 / 12.0)
                                .group_press_scale_xy(17.0 / 14.0, 1.0),
                        ),
                ),
        )
}

/// 指针进入控件时播放一次图标动效（Argus `icon_motion`；播完自动停，静止零续帧）。
pub(crate) fn icon_hover_play(
    key: String,
) -> impl Fn(&mut crate::state::State, bool, &mut rune::Tx) {
    move |s: &mut crate::state::State, hovered: bool, tx: &mut rune::Tx| {
        if hovered && !s.reduced_motion.get() {
            s.start_icon_play(&key, crate::icon_motion::Motion::of(&key));
            tx.request_poll();
        }
    }
}

/// 折叠侧栏条目（GPUI `widgets::rail_item`）：36×36 圆角 8；选中 accent_soft + accent 图标，
/// 未选中透明底 + muted；指针进入播一次图标动作。
pub fn icon_button(
    state: &crate::state::State,
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: &'static str,
    active: bool,
    on_press: impl Fn(&mut crate::state::State) + 'static,
) -> El {
    let bg = if active { p.accent_soft() } else { NONE };
    let fg = if active { p.accent } else { p.muted };
    let hover_fg = if active { p.accent } else { p.ink };
    let key: String = key.into();
    let glyph = match state.icon_pose(&key) {
        Some(pose) => icon(ic, ICON_MD)
            .color(fg)
            .group_color(hover_fg)
            .transform_matrix(pose.matrix()),
        None => icon(ic, ICON_MD)
            .color(fg)
            .group_color(hover_fg)
            .group_scale(1.12),
    };
    el().key(key.clone())
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .size(36.0, 36.0)
        .radius(RADIUS)
        .center()
        .fill(bg)
        .hover_fill(if active { p.accent_soft() } else { p.hover })
        .press_fill(p.press)
        .hover_group()
        .on_hover_change(icon_hover_play(key))
        .on_press(on_press)
        .child(glyph)
}

/// 侧栏页脚图标钮（GPUI `shell::nav_foot_button`）：32×32、圆角 8、纯图标 16；
/// 选中走中性纸面填充 + 1px hairline + 轻阴影，未选中 hover 出浅灰洗底。
pub fn foot_icon_button(
    state: &crate::state::State,
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: &'static str,
    active: bool,
    on_press: impl Fn(&mut crate::state::State) + 'static,
) -> El {
    let active_bg = if p.dark {
        mix(p.layer, p.ink, 0.07)
    } else {
        p.card()
    };
    let bg = if active { active_bg } else { NONE };
    let fg = if active { p.ink } else { p.muted };
    let key: String = key.into();
    let glyph = match state.icon_pose(&key) {
        Some(pose) => icon(ic, ICON_MD).color(fg).transform_matrix(pose.matrix()),
        None => icon(ic, ICON_MD).color(fg),
    };
    let mut button = el()
        .key(key.clone())
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .size(CONTROL_HEIGHT, CONTROL_HEIGHT)
        .radius(RADIUS)
        .center()
        .border(
            1.0,
            if active {
                p.stroke
            } else {
                Color { a: 0.0, ..p.stroke }
            },
        )
        .fill(bg)
        .hover_fill(if active { active_bg } else { p.hover })
        .press_fill(p.press)
        .on_hover_change(icon_hover_play(key))
        .on_press(on_press)
        .child(glyph);
    if active {
        button = button.shadow(
            0.0,
            1.0,
            Color {
                a: if p.dark { 0.30 } else { 0.08 },
                ..crate::theme::rgb(0x000000)
            },
        );
    }
    button
}

/// 标题栏 / 分段里的小图标钮：24×24 圆形玻璃（hairline + control 面）；指针进入播
/// 一次 Argus 同款图标动作，静止回落 `group_scale` 微缩放（详情/日历/表格共用）。
pub fn icon_button_small(
    state: &crate::state::State,
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: &'static str,
    active: bool,
    on_press: impl Fn(&mut crate::state::State) + 'static,
) -> El {
    let fg = if active { p.accent } else { p.muted };
    let hover_fg = if active { p.accent } else { p.ink };
    let key: String = key.into();
    let glyph = match state.icon_pose(&key) {
        Some(pose) => icon(ic, ICON_SM)
            .color(fg)
            .group_color(hover_fg)
            .transform_matrix(pose.matrix()),
        None => icon(ic, ICON_SM)
            .color(fg)
            .group_color(hover_fg)
            .group_scale(1.12),
    };
    el().key(key.clone())
        .role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .size(CONTROL_SMALL, CONTROL_SMALL)
        .radius(RADIUS)
        .center()
        .fill(if active { p.accent_soft() } else { NONE })
        .hover_fill(if active { p.accent_soft() } else { p.hover })
        .press_fill(p.press)
        .hover_group()
        .on_hover_change(icon_hover_play(key))
        .on_press(on_press)
        .child(glyph)
}

/// 标题栏工具钮（Argus `tool_face`）：32×32、1px 描边、`control` 底、底缘 1px
/// `control_edge`；hover `control_hover`、选中仅图标转强调色。
pub fn toolbar_icon_button(
    p: &Palette,
    key: &'static str,
    ic: &'static Icon,
    name: impl Into<String>,
    active: bool,
    pose: Option<crate::icon_motion::Pose>,
    on_press: impl Fn(&mut crate::state::State, &mut rune::Tx) + 'static,
) -> El {
    let name = name.into();
    // GPUI `toolbar_icon_button`：32×32 安静图标钮（透明底，hover 才出浅灰面）。
    let fg = if active { p.accent } else { p.muted };
    let hover_fg = if active { p.accent } else { p.ink };
    let glyph = icon(ic, ICON_MD).color(fg).group_color(hover_fg);
    let glyph = match pose {
        Some(pose) => glyph.transform_matrix(pose.matrix()),
        None => glyph,
    };
    el().key(key)
        .role("button")
        .label(name.clone())
        .help(name)
        .focusable(true)
        .size(CONTROL_HEIGHT, CONTROL_HEIGHT)
        .radius(RADIUS)
        .center()
        .fill(NONE)
        .hover_fill(p.hover)
        .press_fill(p.press)
        .hover_group()
        .on_hover_change(icon_hover_play(key.to_string()))
        .on_press(on_press)
        .child(glyph)
}

/// 侧导航行：36 高、mx 4、px 8、gap 10、圆角 14；Apple 风格：
/// - 选中 = 墨色胶囊（`accent` 底 + `on_accent` 字）；
/// - 图标落在 26×26 圆角 8 的 tile 小格（未选中 `card_soft`，选中 on_accent 16% 洗底）；
/// - 不再画 Argus 左侧 3px 指示条（选中胶囊即状态）。
#[allow(clippy::too_many_arguments)] // 原语：key/图标/文案/计数/选中/指示条/动作。
pub fn nav_row_ex<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: impl Into<String>,
    count: Option<i64>,
    active: bool,
    draw_indicator: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let key: String = key.into();
    let name: String = name.into();
    let fg = if active { p.ink } else { p.muted };
    let glyph = icon(ic, ICON_MD).color(fg).group_scale(1.1);
    nav_row_shell(p, key, glyph, name, count, active, draw_indicator).on_press(on_press)
}

/// [`nav_row_ex`] 的 State 版：接入 Argus 同款图标一次性 hover 动效
/// （`icon_motion`；`pose` 由调用点传 `State::icon_pose(key)`，静止时回落
/// `group_scale` 微缩放）。动效播完自动停、零常驻帧开销。
#[allow(clippy::too_many_arguments)] // 原语：key/图标/文案/计数/选中/指示条/姿态/动作。
pub fn nav_row_motion_ex(
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: impl Into<String>,
    count: Option<i64>,
    active: bool,
    draw_indicator: bool,
    pose: Option<crate::icon_motion::Pose>,
    on_press: impl Fn(&mut crate::state::State) + 'static,
) -> El {
    let key: String = key.into();
    let motion_key = key.clone();
    let name: String = name.into();
    let fg = if active { p.ink } else { p.muted };
    let glyph = icon(ic, ICON_MD).color(fg);
    let glyph = match pose {
        Some(pose) => glyph.transform_matrix(pose.matrix()),
        None => glyph.group_scale(1.1),
    };
    nav_row_shell(p, key, glyph, name, count, active, draw_indicator)
        .on_hover_change(icon_hover_play(motion_key))
        .on_press(on_press)
}

/// State 版侧导航行（默认行内绘制指示条）。
#[allow(clippy::too_many_arguments)] // 原语：key/图标/文案/计数/选中/姿态/动作。
pub fn nav_row_motion(
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: impl Into<String>,
    count: Option<i64>,
    active: bool,
    pose: Option<crate::icon_motion::Pose>,
    on_press: impl Fn(&mut crate::state::State) + 'static,
) -> El {
    nav_row_motion_ex(p, key, ic, name, count, active, false, pose, on_press)
}

/// 侧导航行的公共壳（GPUI `shell::nav_row`）：32 高、mx 8、px 8、gap 8、圆角 8；
/// 选中采用中性纸面填充 + 1px hairline，图标 16 无独立 tile 底。
fn nav_row_shell(
    p: &Palette,
    key: String,
    glyph: El,
    name: String,
    count: Option<i64>,
    active: bool,
    _draw_indicator: bool,
) -> El {
    let active_bg = if p.dark {
        mix(p.layer, p.ink, 0.07)
    } else {
        p.card()
    };
    let bg = if active { active_bg } else { NONE };
    let fg = p.ink;
    let mut r = row()
        .key(key)
        .role("button")
        .label(name.clone())
        .help(name.clone())
        .focusable(true)
        .h(NAV_ROW_HEIGHT)
        .mx(NAV_INSET)
        .px(SPACE_MD)
        .gap(SPACE_MD)
        .center_y()
        .radius(RADIUS)
        .border(
            1.0,
            if active {
                p.stroke
            } else {
                Color { a: 0.0, ..p.stroke }
            },
        )
        .fill(bg)
        .hover_fill(if active { active_bg } else { p.hover })
        .press_fill(p.press)
        .hover_group();
    if active {
        r = r.current(rune::Current::Page);
    }
    r = r.child(glyph).child(
        text(name)
            .font(crate::theme::style(if active {
                crate::theme::TEXT_UI_MEDIUM
            } else {
                crate::theme::TEXT_UI
            }))
            .color(fg)
            .grow(1.0)
            .truncate(),
    );
    if let Some(count) = count {
        r = r.child(
            text(count.to_string())
                .font(crate::theme::style(crate::theme::TEXT_TINY))
                .color(if active {
                    Color {
                        a: 0.78,
                        ..p.accent
                    }
                } else {
                    p.faint
                }),
        );
    }
    r
}

/// 兼容入口：默认在行内绘制指示条。
pub fn nav_row<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    ic: &'static Icon,
    name: impl Into<String>,
    count: Option<i64>,
    active: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    nav_row_ex(p, key, ic, name, count, active, true, on_press)
}

/// 侧栏分组头（GPUI `shell::nav_section`）：32 高、px 8、14px SEMIBOLD muted；
/// 可选尾部 22 高图标钮。
#[allow(clippy::type_complexity)] // 原语签名：图标 + 无障碍文案 + 动作。
pub fn nav_section<S: 'static>(
    p: &Palette,
    name: &'static str,
    action: Option<(&'static Icon, &'static str, fn(&mut S))>,
) -> El {
    let mut r = row()
        .key(format!("section-{name}"))
        .w_full()
        .h(NAV_SECTION_HEIGHT)
        .px(SPACE_MD)
        .center_y()
        .justify_between()
        .child(
            text(name)
                .font(crate::theme::style(crate::theme::TEXT_UI_SEMIBOLD))
                .color(p.muted),
        );
    if let Some((ic, help, f)) = action {
        r = r.child(
            el().key(format!("section-{name}-add"))
                .role("button")
                .label(help)
                .help(help)
                .focusable(true)
                .size(22.0, 22.0)
                .radius(RADIUS)
                .center()
                .hover(p.hover)
                .press(p.press)
                .on_press(f)
                .child(icon(ic, ICON_SM).color(p.muted)),
        );
    }
    r
}

/// 计数胶囊（GPUI `widgets::count_pill`）：20 高、px 6、圆角 4、11px MEDIUM，
/// 浅蓝（accent_soft）底 + 主蓝字。
pub fn count_pill(p: &Palette, count: impl ToString) -> El {
    el().h(CHIP_HEIGHT)
        .px(SPACE_SM)
        .radius(RADIUS_TAG)
        .center()
        .fill(p.accent_soft())
        .child(
            text(count.to_string())
                .font(crate::theme::style(crate::theme::TEXT_CAPTION_MEDIUM))
                .color(p.accent),
        )
}

/// 通用胶囊（GPUI `widgets::pill`）：20 高、px 8、圆角 4、11px MEDIUM。
pub fn pill(p: &Palette, label: impl Into<String>, bg: Color, fg: Color) -> El {
    let _ = p;
    el().h(CHIP_HEIGHT)
        .px(SPACE_SM)
        .radius(RADIUS_TAG)
        .center()
        .fill(bg)
        .child(
            text(label.into())
                .font(crate::theme::style(crate::theme::TEXT_CAPTION_MEDIUM))
                .color(fg),
        )
}

/// 柔和语义胶囊：20 高、圆角 999，语义色 11%/20% 底 + 同色 12px MEDIUM 字。
/// 用于截止/优先级/逾期等状态标记，替代裸色字或高饱和实心底。
pub fn soft_chip(p: &Palette, label: impl Into<String>, color: Color) -> El {
    el().h(CHIP_HEIGHT)
        .px(SPACE_SM)
        .center()
        .radius(RADIUS_TAG)
        .fill(p.on_card(Color {
            a: if p.dark { 0.20 } else { 0.11 },
            ..color
        }))
        .child(
            text(label.into())
                .font(crate::theme::style(crate::theme::TEXT_CAPTION_MEDIUM))
                .color(color),
        )
}

/// 中性胶囊：卡片弱底 + muted 字，用于标签/次要注意力信息。
pub fn neutral_chip(p: &Palette, label: impl Into<String>) -> El {
    el().h(CHIP_HEIGHT)
        .px(SPACE_SM)
        .center()
        .radius(RADIUS_TAG)
        .fill(p.on_card(p.hover))
        .child(
            text(label.into())
                .font(crate::theme::style(crate::theme::TEXT_CAPTION_MEDIUM))
                .color(p.muted),
        )
}

/// 嵌套弱面板（Arke）：8 圆角、卡片弱底 + hairline。
pub fn panel(p: &Palette) -> El {
    col()
        .radius(RADIUS_CARD)
        .border(1.0, p.stroke)
        .fill(p.card_soft())
}

/// 滚动条样式：槽透明、拇指 4（hover 6）、圆角见库内；与 Argus 滚动条同口径。
pub fn scroll_style(p: impl std::borrow::Borrow<Palette>) -> rune_kit::ScrollBarStyle {
    let p = p.borrow();
    rune_kit::ScrollBarStyle::native(p.scroll_thumb, p.scroll_thumb_hover)
        .width(4.0)
        .hover_width(6.0)
        .min_thumb(17.0)
        .always_visible()
}

/// 给父级定尺的滚动容器挂 overlay 滚动条（10px 透明槽 + 4px 拇指、hover 6px）。
///
/// 页面滚动容器都是 `grow/min_h/h_full` 的父级定尺形态，必须用 `fill_viewport`
/// 把 viewport 四边钉在 wrapper 上；`scroll_bar_styled` 只适用于内容自撑高的
/// viewport（库内文档口径）。虚拟列表（清单/表格）仍走 `on_visible_rows` 自绘
/// 拇指——rune-kit 的 wrapper 会打断 `virtual_rows` 的滚动祖先识别。
pub fn scroll_with_bar(p: &Palette, viewport: El) -> El {
    scroll_style(p).fill_viewport(viewport)
}

/// 链式写法：`viewport.scroll_with_bar(p)`。页面滚动容器在构造末尾追加即可。
pub trait ScrollWithBar {
    fn scroll_with_bar(self, p: &Palette) -> El;
}

impl ScrollWithBar for El {
    fn scroll_with_bar(self, p: &Palette) -> El {
        scroll_with_bar(p, self)
    }
}

/// 键帽：px 8 / py 2 / 12px / 仅底边 2px；`+` 拆成多枚（键间 4）。
/// 复合提示支持 `A … B` 与 `A / B` 两段式，避免把整串误认成一枚超宽键帽。
pub fn kbd(p: &Palette, keys: &'static str) -> El {
    if let Some((left, right)) = keys.split_once(" … ") {
        return row()
            .gap(SPACE_XS)
            .center_y()
            .child(kbd(p, left))
            .child(ellipsis(p))
            .child(kbd(p, right));
    }
    if let Some((left, right)) = keys.split_once(" / ") {
        return row()
            .gap(SPACE_XS)
            .center_y()
            .child(kbd(p, left))
            .child(slash(p))
            .child(kbd(p, right));
    }
    let mut caps = row().gap(SPACE_XS).center_y();
    for part in keys.split('+') {
        caps = caps.child(keycap(p, part));
    }
    caps
}

fn ellipsis(p: &Palette) -> El {
    text("…")
        .font(crate::theme::style(crate::theme::TEXT_XS))
        .color(p.faint)
}

fn slash(p: &Palette) -> El {
    text("/")
        .font(crate::theme::style(crate::theme::TEXT_XS))
        .color(p.faint)
}

/// 单枚键帽（标题栏搜索提示等不按 `+` 拆分，如 `Ctrl K`）。
pub fn kbd_single(p: &Palette, label: &'static str) -> El {
    keycap(p, label)
}

/// 标题栏搜索快捷键提示（Argus hint 档）：11px faint、px5、1px `stroke_strong`、
/// 圆角 3、无底色（旧实现用完整键帽，视觉过重）。
pub fn kbd_hint(p: &Palette, label: &'static str) -> El {
    el().px(5.0)
        .py(1.0)
        .center()
        .radius(3.0)
        .border(1.0, p.stroke_strong)
        .child(
            text(label)
                .font(crate::theme::style(crate::theme::TEXT_TINY))
                .color(p.faint),
        )
}

fn keycap(p: &Palette, label: impl Into<String>) -> El {
    el().px(SPACE_MD)
        .py(2.0)
        .center()
        .radius(RADIUS_INNER)
        // Argus keycap：四边 1px + 底边 2px（按键的立体厚边），描边 strong、文字 ink。
        .border_sides([1.0, 1.0, 2.0, 1.0], p.stroke_strong)
        .fill(p.control)
        .child(
            text(label.into())
                .font(crate::theme::style(crate::theme::TEXT_XS))
                .color(p.ink),
        )
}

/// 卡片（Apple Level 1）：26pt 连续圆角、hairline、不透明近白卡面、极轻阴影。
pub fn card(p: &Palette) -> El {
    col()
        .radius(RADIUS_CARD)
        .border(1.0, p.stroke)
        .fill(p.card())
        .clip_rounded(RADIUS_CARD)
}

/// 列表标签胶囊：20 高、px 8、圆角 999、12px MEDIUM；可选 6px 色点。
pub fn tag_chip(p: &Palette, name: impl Into<String>, dot: Option<Color>) -> El {
    let mut r = row()
        .h(CHIP_HEIGHT)
        .px(SPACE_MD)
        .gap(SPACE_XS)
        .center_y()
        .radius(RADIUS_PILL)
        .fill(p.on_card(p.hover));
    if let Some(c) = dot {
        r = r.child(el().size(6.0, 6.0).radius(3.0).fill(c));
    }
    r.child(
        text(name.into())
            .font(crate::theme::style(crate::theme::TEXT_CAPTION_MEDIUM))
            .color(p.muted),
    )
}

/// 状态栏片段：标签 faint + 数值 muted（12px，内部 gap 4）。
pub fn status_figure(p: &Palette, name: impl Into<String>, value: impl ToString) -> El {
    row()
        .gap(SPACE_XS)
        .center_y()
        .child(
            text(name.into())
                .font(crate::theme::style(crate::theme::TEXT_SMALL))
                .color(p.faint),
        )
        .child(
            text(value.to_string())
                .font(crate::theme::style(crate::theme::TEXT_SMALL))
                .color(p.muted),
        )
}

/// 状态栏胶囊：20 高、px 8、圆角 999、1px 边框；`active` = 强调态。
/// 可选 12px 图标（Argus 状态栏胶囊内带图标，不是裸文字）。
pub fn status_badge(
    p: &Palette,
    ic: Option<&'static Icon>,
    name: impl Into<String>,
    active: bool,
) -> El {
    let fg = if active { p.accent } else { p.muted };
    let mut badge = el()
        .h(20.0)
        .my(-2.0)
        .px(SPACE_MD)
        .radius(RADIUS_PILL)
        .border(
            1.0,
            if active {
                Color { a: 0.4, ..p.accent }
            } else {
                p.stroke
            },
        )
        .fill(if active {
            Color {
                a: 0.08,
                ..p.accent
            }
        } else {
            NONE
        })
        .center();
    if let Some(ic) = ic {
        badge = badge.child(icon(ic, 12.0).color(fg));
    }
    badge.child(
        text(name.into())
            .font(crate::theme::style(crate::theme::TEXT_SMALL))
            .color(fg),
    )
}

/// 竖分隔线：1×20、mx 6、`stroke`。
pub fn v_divider(p: &Palette) -> El {
    el().size(1.0, 20.0).mx(SPACE_SM).fill(p.stroke)
}

/// 方形勾选框（GPUI `widgets::checkbox`）：18×18 / 4 圆角 / 2px 描边；
/// 未完成 = ring 色描边（默认 muted），完成 = 强调色实底 + `on_accent` 勾。
pub fn checkbox<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    checked: bool,
    name: impl Into<String>,
    ring: Option<Color>,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    checkbox_sized(p, key, checked, name, ring, 18.0, on_press)
}

/// 指定边长的勾选框（普通列表 20px 档；勾 12/13px）。
pub fn checkbox_sized<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    checked: bool,
    name: impl Into<String>,
    ring: Option<Color>,
    size: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let ring = ring.unwrap_or(p.muted);
    let mut r = el()
        .key(key.into())
        .role("checkbox")
        .label(name)
        .checked(checked)
        .focusable(true)
        .size(size, size)
        .radius(RADIUS_TAG)
        .center()
        .border(2.0, if checked { p.accent } else { ring })
        .on_press(on_press);
    if checked {
        r = r
            .fill(p.accent)
            .child(icon(&icons::CHECK, if size >= 20.0 { 13.0 } else { 12.0 }).color(p.on_accent));
    } else {
        r = r.fill(p.card()).hover_border(p.accent);
    }
    r
}

/// 按钮语义档（对齐 GPUI `widgets::ButtonKind`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
    DangerGhost,
}

/// 标准按钮（GPUI `widgets::button`）：32 高、px 16、圆角 8、14px MEDIUM。
pub fn action_button<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    primary: bool,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    action_button_kind(
        p,
        key,
        label,
        if primary {
            ActionKind::Primary
        } else {
            ActionKind::Secondary
        },
        on_press,
    )
}

/// 指定语义档的按钮；`height` 覆盖默认 32（行内/批量条用 26/28）。
pub fn action_button_sized<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    kind: ActionKind,
    height: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label: String = label.into();
    let (bg, fg, hover, press) = match kind {
        ActionKind::Primary => (
            p.accent,
            p.on_accent,
            crate::theme::mix(p.accent, p.on_accent, 0.08),
            crate::theme::mix(p.accent, p.on_accent, 0.14),
        ),
        ActionKind::Secondary => (p.control, p.ink, p.control_hover, p.press),
        ActionKind::Ghost => (NONE, p.ink, p.hover, p.press),
        ActionKind::Danger => (p.control, p.danger, p.control_hover, p.press),
        ActionKind::DangerGhost => (
            NONE,
            p.danger,
            Color {
                a: 0.10,
                ..p.danger
            },
            Color {
                a: 0.16,
                ..p.danger
            },
        ),
    };
    let bordered = matches!(kind, ActionKind::Secondary | ActionKind::Danger);
    el().key(key.into())
        .role("button")
        .label(label.clone())
        .help(label.clone())
        .focusable(true)
        .h(height)
        .px(SPACE_XL)
        .center()
        .radius(RADIUS)
        .fill(bg)
        .border(1.0, if bordered { p.stroke } else { NONE })
        .hover_fill(hover)
        .press_fill(press)
        .on_press(on_press)
        .child(
            text(label)
                .font(crate::theme::style(crate::theme::TEXT_UI_MEDIUM))
                .color(fg),
        )
}

/// 指定语义档的默认高度按钮。
pub fn action_button_kind<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    label: impl Into<String>,
    kind: ActionKind,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    action_button_sized(p, key, label, kind, CONTROL_HEIGHT, on_press)
}

/// 行内元信息图标 + 文本（11px faint，gap 2）。
pub fn meta(p: &Palette, ic: &'static Icon, value: impl Into<String>) -> El {
    row()
        .gap(2.0)
        .center_y()
        .child(icon(ic, 11.0).color(p.faint))
        .child(
            text(value.into())
                .font(crate::theme::style(crate::theme::TEXT_CAPTION))
                .color(p.faint),
        )
}

/// 分段控件（Apple 胶囊分段）：轨道 `control` 底 + 1px `stroke`、999 圆角、
/// 2 内边距 / 2 间距；选项高 26、13px，宽度 = 量宽 + 20（最小 32）；
/// 选中是强调色胶囊（白/墨字 `on_accent`），切换只动胶囊位置/宽度
/// （250ms 弹簧，减少动效由 Rune 全局门控）。
pub fn segmented<S: 'static>(
    p: &Palette,
    key: impl Into<String>,
    labels: &[&str],
    current: usize,
    on_pick: impl Fn(&mut S, usize) + 'static,
) -> El {
    let key: String = key.into();
    let on_pick = std::rc::Rc::new(on_pick);
    let text_style = crate::theme::style(crate::theme::TEXT_UI);
    let widths: Vec<f32> = labels
        .iter()
        .map(|label| {
            let (measured, _) = rune::text::measure(label, &[], text_style, None);
            segment_option_width(measured)
        })
        .collect();
    let current = current.min(labels.len().saturating_sub(1));
    let (pill_x, pill_w) = segment_pill_rect(&widths, current);
    let track_bg = if p.dark {
        p.background
    } else {
        p.on_card(Color { a: 0.06, ..p.ink })
    };
    let track = row()
        .key(key.clone())
        .role("radiogroup")
        .focus_group()
        .h(SEGMENT_HEIGHT)
        .padding(SEGMENT_PAD)
        .gap(SEGMENT_GAP)
        .radius(RADIUS)
        .fill(track_bg);
    let spring = if crate::theme::motion_reduced() {
        rune::Spring::NONE
    } else {
        rune::Spring::new(0.25, 0.0)
    };
    let thumb_bg = if p.dark {
        mix(p.layer, p.ink, 0.08)
    } else {
        p.card()
    };
    let pill = el()
        .key(format!("{key}-pill"))
        .absolute(pill_x, 1.0)
        .size(pill_w, SEGMENT_HEIGHT - 2.0)
        .radius(6.0)
        .fill(thumb_bg)
        .motion(spring)
        .a11y_hidden();
    // 选中块抬起：GPUI `thumb_shadow` 轻阴影。
    let pill = pill.shadow(
        0.0,
        1.0,
        Color {
            a: if p.dark { 0.30 } else { 0.08 },
            ..crate::theme::rgb(0x000000)
        },
    );
    let mut track = track.child(pill);
    for (index, label) in labels.iter().enumerate() {
        let active = index == current;
        let pick = on_pick.clone();
        track = track.child(
            el().key(format!("{key}-opt-{index}"))
                .role("radio")
                .label(*label)
                .checked(active)
                .focusable(true)
                .h(SEGMENT_OPTION_HEIGHT)
                .w(widths[index])
                .center()
                .radius(RADIUS)
                .hover(if active { NONE } else { p.hover })
                .press(p.press)
                .on_press(move |s: &mut S| pick(s, index))
                .child(
                    text(*label)
                        .font(text_style)
                        .color(segment_label_color(p, active)),
                ),
        );
    }
    track
}

/// 分段选项文字色（GPUI `segmented.rs`）：选中 ink，未选 muted。
pub fn segment_label_color(p: &Palette, active: bool) -> Color {
    if active { p.ink } else { p.muted }
}

/// 分段控件几何（GPUI/Arke）：轨道高 32 / 选项高 28 / 内边距 2 / 间距 2。
pub const SEGMENT_HEIGHT: f32 = 32.0;
pub const SEGMENT_OPTION_HEIGHT: f32 = 28.0;
pub const SEGMENT_PAD: f32 = 2.0;
pub const SEGMENT_GAP: f32 = 2.0;

/// 选项宽 = 文本量宽 + 20（左右各 10），纯图标下限 32（GPUI `SegmentItem::width`）。
pub fn segment_option_width(measured: f32) -> f32 {
    (measured + SPACE_XXL).max(32.0)
}

/// 选中胶囊相对轨道左上角的 `(x, 宽)`：`pad + 前缀宽 + 间距 - 1`、
/// 宽 = 选项宽 + 2（左右各外扩 1，Argus 浮起胶囊口径）。
pub fn segment_pill_rect(widths: &[f32], selected: usize) -> (f32, f32) {
    if widths.is_empty() {
        return (SEGMENT_PAD - 1.0, 32.0);
    }
    let selected = selected.min(widths.len() - 1);
    let prefix: f32 = widths[..selected].iter().sum::<f32>() + selected as f32 * SEGMENT_GAP;
    let width = widths[selected] + 2.0;
    (SEGMENT_PAD + prefix - 1.0, width)
}

/// HyperOS 口径加载指示：静止细环 + 环内绕行实心点（与 GPUI / 移动端同源）。
///
/// 几何：描边 = 边长 × 8%，环半径 = (边长 − 描边) / 2，点半径 = 边长 × 10%，
/// 点心轨道半径 = 环半径 − 2 × 点半径；点自 3 点方向起顺时针匀速绕行，
/// 800ms 一圈（`t * 1.25` 取小数即相位）。环只作轨道，不画进度弧。
/// 调用方传单调秒（`State::spinner_phase()`）；加载期由宿主 `request_poll()` 驱动，
/// 减少动效时相位由宿主冻结。
pub fn ring_spinner(p: &Palette, t: f64, size: f32) -> El {
    let stroke = size * 0.08;
    let radius = ((size - stroke) / 2.0).max(0.0);
    let dot_radius = size * 0.10;
    let orbit = (radius - 2.0 * dot_radius).max(0.0);
    let center = size / 2.0;
    let phase = (t * 1.25).rem_euclid(1.0);
    let angle = phase * std::f64::consts::TAU;
    let dot_x = center + orbit * angle.cos() as f32 - dot_radius;
    let dot_y = center + orbit * angle.sin() as f32 - dot_radius;
    el().size(size, size)
        // 细环：外框即占位；border 画在框内，视觉环中心线半径 = (size − stroke) / 2。
        .child(
            el().absolute(0.0, 0.0)
                .size(size, size)
                // 圆角取半边（全圆），border 画在框内：环中心线半径 = (size − stroke) / 2。
                .radius(size / 2.0)
                .border(stroke, p.accent),
        )
        .child(
            el().absolute(dot_x, dot_y)
                .size(dot_radius * 2.0, dot_radius * 2.0)
                .radius(dot_radius)
                .fill(p.accent),
        )
}

/// 空态（GPUI `widgets::empty_state`）：32px faint 图标 + 15 MEDIUM muted 标题 +
/// 12 faint 说明居中，py 48 / gap 8。
pub fn empty_state(
    p: &Palette,
    ic: &'static Icon,
    title: impl Into<String>,
    hint: impl Into<String>,
) -> El {
    col()
        .w_full()
        .py(48.0)
        .gap(SPACE_MD)
        .center()
        .child(icon(ic, 32.0).color(p.faint))
        .child(
            text(title.into())
                .font(crate::theme::style(crate::theme::TEXT_UI_MEDIUM))
                .color(p.muted),
        )
        .child(
            text(hint.into())
                .font(crate::theme::style(crate::theme::TEXT_SMALL))
                .color(p.faint)
                .max_w(320.0)
                .wrap(),
        )
}

/// 选中行底色：accent 15%（不透明等效，压在大块卡片上不随 Mica 漂移）。
pub fn selection_fill(p: &Palette) -> Color {
    p.on_card(p.accent_soft())
}

/// 行 hover 底色：`hover` 叠在卡片上的不透明等效色。
pub fn row_hover_fill(p: &Palette) -> Color {
    p.on_card(p.hover)
}

/// `mix` 的语义别名：控件面上强调选中的底。
pub fn accent_checked(p: &Palette) -> Color {
    mix(p.control, p.accent, 0.15)
}
