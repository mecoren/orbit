//! 分段控件（Argus `.segmented` 口径）。
//!
//! 规格逐字取自 Argus `widgets.rs:569-775`：
//! - 轨道：`layer` 底 + 1px `stroke`、6 圆角、2 内边距、2 间距；
//! - 选项：高 26、纯图标 px8（图标 16）/ 带文字 px10、4 圆角、13px；
//! - 选中是 `control_checked` 浮起胶囊（1px `stroke` + 0 1 2 8% 阴影），
//!   图标/文字 `ink`；未选中 `muted`，hover `hover` + ink；
//! - 切换只动胶囊位置与宽度（transform），250ms `ease_move`；减少动效直接落位。
//!
//! 宽度不跑 DirectWrite 量文本：纯图标固定 32；带文字按 13px 全角步进估算
//! （与页签栏同口径），避免首帧为每项排一次字。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::{FONT_SM, ICON_MD, RADIUS_PILL, SPACE_SM, SPACE_XXL};
use super::widgets;
use crate::ui::motion;

/// 轨道内边距 / 选项间距（Argus p2/gap2）。
const TRACK_PAD: f32 = 2.;
const GAP: f32 = 2.;
/// 选项高（Argus 26）。
const OPTION_HEIGHT: f32 = 26.;
/// 纯图标选项宽：16 图标 + 左右各 8。
const ICON_OPTION_WIDTH: f32 = ICON_MD + 16.;

/// 一个分段选项。
pub struct SegmentItem {
    /// 无障碍标签（纯图标项必须给）。
    pub label: SharedString,
    /// lucide 图标路径。
    pub icon: Option<&'static str>,
    /// 选项文字（None = 纯图标）。
    pub text: Option<SharedString>,
    pub selected: bool,
    /// 选项自身的字重（字重预览行；None = 继承控件默认）。
    pub weight: Option<f32>,
}

impl SegmentItem {
    /// 纯图标选项。
    pub fn icon(path: &'static str, label: impl Into<SharedString>, selected: bool) -> Self {
        Self {
            label: label.into(),
            icon: Some(path),
            text: None,
            selected,
            weight: None,
        }
    }

    /// 文本选项（设置页档位行）。
    pub fn text(text: impl Into<SharedString>, selected: bool) -> Self {
        let text: SharedString = text.into();
        Self {
            label: text.clone(),
            icon: None,
            text: Some(text),
            selected,
            weight: None,
        }
    }

    /// 指定字重的文本选项（字重预览）。
    pub fn weighted(text: impl Into<SharedString>, selected: bool, weight: f32) -> Self {
        Self {
            weight: Some(weight),
            ..Self::text(text, selected)
        }
    }

    fn width(&self, window: &Window, cx: &App) -> f32 {
        match &self.text {
            Some(text) => {
                let measured = f32::from(crate::theme::text_width(
                    text,
                    crate::theme::font(FONT_SM),
                    window,
                    cx,
                ));
                (measured + SPACE_XXL).max(ICON_OPTION_WIDTH)
            }
            None => ICON_OPTION_WIDTH,
        }
    }
}

/// 渲染分段控件。`on_click` 收到被点选项的下标（0 起）。
///
/// 调用点必须在 `&mut Window` 可用的渲染函数里调用（滑块用到 keyed transition）。
/// `cx` 取实体的 `Context`：纯图标选项要挂 tooltip（Argus `widgets.rs` 同口径）。
pub fn segments<T: 'static>(
    palette: &Palette,
    id: &'static str,
    items: &[SegmentItem],
    on_click: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Stateful<Div> {
    segments_at_epoch(palette, id, items, on_click, 0, window, cx)
}

/// 同 [`segments`]，带换页 epoch：epoch 变化时胶囊直接落位、不播滑移动画。
///
/// Argus `widgets.rs::segments` 用 `page_epoch` 做同一件事——离开页面期间
/// 选中项可能被命令面板/快捷键改掉，回页首帧应从新位置出现，而不是从旧
/// 位置滑过去。页面内的点击切换不改 epoch，仍保留 250ms 滑动。
pub fn segments_at_epoch<T: 'static>(
    palette: &Palette,
    id: &'static str,
    items: &[SegmentItem],
    on_click: impl Fn(usize, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    epoch: u64,
    window: &mut Window,
    cx: &mut Context<T>,
) -> Stateful<Div> {
    let key = |suffix: &str| SharedString::from(format!("{id}@{epoch}::{suffix}"));
    let selected = items.iter().position(|item| item.selected).unwrap_or(0);
    let widths: Vec<f32> = items.iter().map(|item| item.width(window, cx)).collect();
    let prefix: f32 = widths[..selected].iter().sum::<f32>() + selected as f32 * GAP;
    let target_x = TRACK_PAD + prefix;
    let target_width = widths.get(selected).copied().unwrap_or(ICON_OPTION_WIDTH);
    let x = gpui_kit::base::motion::transition(
        key("pill-x"),
        target_x,
        motion::transition_slow(),
        window,
        cx,
    );
    let pill_width = gpui_kit::base::motion::transition(
        key("pill-width"),
        target_width,
        motion::transition_slow(),
        window,
        cx,
    );

    let pill = div()
        .absolute()
        .top(px(1.))
        .bottom(px(1.))
        .left(px(x - 1.))
        .w(px(pill_width + 2.))
        .rounded(px(RADIUS_PILL))
        .child(
            div()
                .size_full()
                .rounded(px(RADIUS_PILL))
                .bg(palette.accent),
        )
        // 亮色 `control_checked` 不透明时才给浮起阴影（暗色 0.12 叠层不需要）。
        .when(palette.control_checked.a >= 1., |pill| {
            pill.shadow(vec![gpui_kit::BoxShadow {
                color: hsla(0., 0., 0., 0.08),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            }])
        });

    let mut track = div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(GAP))
        .p(px(TRACK_PAD))
        .flex_shrink_0()
        .border_1()
        .border_color(palette.stroke)
        .rounded(px(RADIUS_PILL))
        .bg(palette.control)
        .child(pill);

    for (index, item) in items.iter().enumerate() {
        let chosen = index == selected;
        let color = if chosen {
            palette.on_accent
        } else {
            palette.muted
        };
        let hover = palette.hover;
        let ink = palette.ink;
        let handler = on_click.clone();
        let mut option = div()
            .id((id, index))
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SPACE_SM))
            .h(px(OPTION_HEIGHT))
            .w(px(widths[index]))
            .rounded(px(RADIUS_PILL))
            .text_size(crate::theme::font(FONT_SM))
            .text_color(color)
            .when_some(item.weight, |option, weight| {
                option.font_weight(FontWeight(weight))
            })
            .role(Role::Tab)
            .aria_label(item.label.clone())
            .aria_selected(chosen.into())
            .cursor_pointer()
            // 选中项不再叠 hover 底：浮起胶囊已经是选中反馈。
            .when(!chosen, move |option| {
                option.hover(move |style| style.bg(hover).text_color(ink))
            })
            // Argus `button_face`：分段选项吞掉按下/点击，不冒泡到页面/行。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                handler(index, event, window, cx);
            });
        if let Some(icon) = item.icon {
            option = option.child(widgets::glyph(icon, ICON_MD));
        }
        if let Some(text) = &item.text {
            option = option.child(text.clone());
        }
        option = widgets::keyboard_focus(option, palette.accent);
        // Argus：纯图标选项以自身无障碍标签出 tooltip（图标不自明）。
        if item.text.is_none() {
            track = track.child(crate::ui::tooltip::trigger_styled(
                SharedString::from(format!("tip-seg-{id}-{index}")),
                item.label.clone(),
                None,
                |inner| inner.flex_shrink_0(),
                option,
                cx,
            ));
        } else {
            track = track.child(option);
        }
    }

    track
}
