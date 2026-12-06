//! 系统提示浮层：Argus `widgets::tooltip` 口径。
//!
//! 12px 系统提示字体、行高 4/3、`tip` 底 + 1px `stroke`、圆角 4、
//! 内边距 6/4、500ms 悬停延迟、无投影（库默认投影由样式覆盖关闭）。

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

/// 悬停多久后出现（Argus 菜单/表格一致 500ms）。
pub fn delay() -> Duration {
    Duration::from_millis(500)
}

/// 统一规格的提示浮层。
pub fn tooltip(palette: &Palette, text: impl Into<SharedString>) -> Tooltip {
    Tooltip::new(text.into())
        .font(theme::fonts::tooltip_font())
        .text_size(crate::theme::font(12.))
        .line_height(relative(4. / 3.))
        .bg(palette.tip)
        .border_color(palette.stroke)
        .rounded(px(theme::RADIUS))
        .py(px(4.))
        .px(px(6.))
}

/// 自定义提示宿主：Argus 规格（12px/4:3、tip 底、r6、无投影、500ms 延迟）。
pub struct TooltipHost {
    state: Option<TooltipState>,
    seq: u64,
}

struct TooltipState {
    text: SharedString,
    anchor: Bounds<Pixels>,
    seq: u64,
    #[allow(dead_code)]
    opened: Instant,
}

/// 全局提示宿主句柄（任意视图/控件经 `trigger` 注册悬停）。
pub struct TooltipHostGlobal(pub Entity<TooltipHost>);

impl Global for TooltipHostGlobal {}

impl Default for TooltipHost {
    fn default() -> Self {
        Self::new()
    }
}

impl TooltipHost {
    pub fn new() -> Self {
        Self {
            state: None,
            seq: 0,
        }
    }

    pub fn show(&mut self, text: SharedString, anchor: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.seq += 1;
        self.state = Some(TooltipState {
            text,
            anchor,
            seq: self.seq,
            opened: Instant::now(),
        });
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        if self.state.take().is_some() {
            cx.notify();
        }
    }
}

impl Render for TooltipHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = &self.state else {
            return div().into_any_element();
        };
        let p = Palette::current(cx);
        let viewport = window.viewport_size();
        // 按字符估算宽度（CJK 12px/ASCII ~6.2px），避免首帧 DirectWrite；
        // 长文案在 280 处换行，与 Argus tooltip 上限一致。
        let text_width: f32 = state
            .text
            .chars()
            .map(|ch| if ch.is_ascii() { 6.2 } else { 12. })
            .sum();
        let width = (text_width + 16.).clamp(24., 280.);
        let height = 4. / 3. * 12. + 4.;
        let center = state.anchor.center().x;
        let x = (center - px(width / 2.))
            .max(px(12.))
            .min(viewport.width - px(width) - px(12.));
        let below = state.anchor.origin.y + state.anchor.size.height + px(12.);
        let y = if below + px(height) > viewport.height - px(12.) {
            (state.anchor.origin.y - px(height) - px(12.)).max(px(12.))
        } else {
            below
        };
        div()
            .absolute()
            .left(x)
            .top(y)
            .w(px(width))
            .px(px(8.))
            .py(px(2.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout)
            .font(theme::fonts::tooltip_font())
            .text_size(crate::theme::font(12.))
            .line_height(relative(4. / 3.))
            .text_color(p.ink)
            .child(state.text.clone())
            .with_animation(
                ("orbit-tooltip", state.seq),
                Animation::new(Duration::from_millis(167))
                    .with_easing(crate::ui::motion::ease_out()),
                |tip, delta| tip.opacity(delta),
            )
            .into_any_element()
    }
}

/// 悬停提示包装元素：除 `IntoElement` 外还实现 `Selectable`，
/// 因而可以直接作为 `Popover::trigger`（其触发件要求 `Selectable`）。
pub struct TooltipTrigger {
    inner: Stateful<Div>,
    selected: bool,
}

impl IntoElement for TooltipTrigger {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        self.inner.into_any_element()
    }
}

impl gpui_kit::base::Selectable for TooltipTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

/// 任意控件套一层悬停提示：500ms 后显示，移出立即收起。
///
/// 回调不抢焦点、不改变布局；`id` 在本窗口内唯一即可。
pub fn trigger<T: 'static>(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> TooltipTrigger {
    trigger_delay(id, text, Duration::from_millis(500), child, cx)
}

/// 指定延迟的悬停提示（描述预览等用户可配延迟的场景）。
pub fn trigger_delay<T: 'static>(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    delay: Duration,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> TooltipTrigger {
    let text: SharedString = text.into();
    let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let token = Rc::new(Cell::new(0u64));
    let bounds_writer = bounds.clone();
    let token_writer = token.clone();
    let inner = div()
        .id(id)
        .relative()
        .on_prepaint(move |element_bounds, _window, _cx| {
            bounds_writer.set(element_bounds);
        })
        .on_hover(cx.listener(move |_this, hovered: &bool, _window, cx| {
            let Some(handle) = cx.try_global::<TooltipHostGlobal>() else {
                return;
            };
            let host = handle.0.clone();
            if *hovered {
                let next = token_writer.get() + 1;
                token_writer.set(next);
                let text = text.clone();
                let bounds = bounds.clone();
                let token = token.clone();
                cx.spawn(async move |_this, cx| {
                    cx.background_executor().timer(delay).await;
                    if token.get() != next {
                        return;
                    }
                    host.update(cx, |host, cx| {
                        host.show(text, bounds.get(), cx);
                    });
                })
                .detach();
            } else {
                token_writer.set(token_writer.get() + 1);
                host.update(cx, |host, cx| host.hide(cx));
            }
        }))
        .child(child);
    TooltipTrigger {
        inner,
        selected: false,
    }
}
