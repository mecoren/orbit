//! Argus 规格弹出菜单（替代 gpui-component `PopupMenu`）。
//!
//! 规格逐字取自 Argus `frontend/menus.rs`：
//! - 行 30 高、水平 10、图标 16、图标/文字间距 10、行圆角 4；
//! - 卡内边距 4、1px `stroke_strong`、圆角 8、不透明 `flyout`、最小宽 220、
//!   **无投影**；分隔线 1px 上下各 4；
//! - 打开 167ms（scale .96 + fade，退场立即）；子菜单悬停 250ms 展开；
//! - 勾选项用 ✓ 顶替图标位；危险项红字；禁用项 faint 且键盘跳过。
//!
//! 菜单状态放在独立的 `MenuHost`（根级 absolute 层），打开/悬停/键盘只重渲染
//! 这一层，不触发整页重渲——与 Argus 的浮层隔离同口径。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};
use crate::ui::tokens::FONT_XS;

use super::motion;
use super::widgets::{self, icons};

const ROW: f32 = 30.;
const GAP: f32 = 8.;
const ICON: f32 = 16.;
const CHEVRON: f32 = 16.;
const INSET: f32 = 4.;
/// 短菜单按内容收窄：不再用 240px 最小宽把 4 行短项的右键菜单撑出大片右侧留白。
const MIN_WIDTH: f32 = 160.;
const MAX_WIDTH: f32 = 420.;
const SEPARATOR: f32 = 9.;
/// 图标行每行最多 3 格：6 个快捷日期/优先级排成 3×2，菜单宽度不再被单行 6 格撑到 338px。
const ICON_COLS: usize = 3;
/// 图标行单格宽（量宽口径，渲染时按行等高分配）。
const ICON_CELL: f32 = 64.;
const ICON_BTN_H: f32 = 44.;
const ICON_GAP: f32 = 2.;
const MARGIN: f32 = 8.;
const ENTER_MS: u64 = motion::MENU_ENTER_MS;
/// 打开落位尺寸比例：Arke 菜单只淡入不缩放。
const ENTER_SCALE: f32 = 1.;
const SUBMENU_DELAY_MS: u64 = 180;

/// 菜单项回调：拿窗口与 App（通常是 `WeakEntity<OrbitApp>` 包一层）。
pub type MenuAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// 菜单关闭回调（C6：右键行描边随菜单关闭清除）。
pub type MenuClose = Rc<dyn Fn(&mut App)>;

/// 菜单顶部图标行按钮（快捷日期/优先级，对标 TickTick 右键顶部段）。
#[derive(Clone)]
pub struct MenuIconButton {
    icon: SharedString,
    label: SharedString,
    color: Option<Hsla>,
    checked: bool,
    disabled: bool,
    action: Option<MenuAction>,
}

impl MenuIconButton {
    pub fn new(icon: &'static str, label: impl Into<SharedString>) -> Self {
        Self {
            icon: icon.into(),
            label: label.into(),
            color: None,
            checked: false,
            disabled: false,
            action: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.action = Some(Rc::new(action));
        self
    }
}

/// 一个菜单项（叶子/子菜单/分隔线/图标行）。
#[derive(Clone)]
pub struct MenuItem {
    label: SharedString,
    icon: Option<(SharedString, f32, Hsla)>,
    hint: Option<SharedString>,
    /// 行尾第二列（Argus `menus.rs` detail）：计数/状态这类弱化右对齐文本。
    detail: Option<SharedString>,
    checked: bool,
    disabled: bool,
    danger: bool,
    separator: bool,
    children: Vec<MenuItem>,
    icon_row: Vec<MenuIconButton>,
    action: Option<MenuAction>,
    /// 选中后不收起：动作执行完按 `MenuHost` 的重建回调刷新勾选/父项文案
    /// （Tauri 多选子菜单 `onSelect preventDefault` 同口径）。
    keep_open: bool,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            hint: None,
            detail: None,
            checked: false,
            disabled: false,
            danger: false,
            separator: false,
            children: Vec::new(),
            icon_row: Vec::new(),
            action: None,
            keep_open: false,
        }
    }

    pub fn separator() -> Self {
        Self {
            label: SharedString::default(),
            icon: None,
            hint: None,
            detail: None,
            checked: false,
            disabled: false,
            danger: false,
            separator: true,
            children: Vec::new(),
            icon_row: Vec::new(),
            action: None,
            keep_open: false,
        }
    }

    /// 顶部图标行（与普通行同宽；不参与 hover 高亮与键盘选中）。
    pub fn icon_row(mut self, icons: Vec<MenuIconButton>) -> Self {
        self.icon_row = icons;
        self
    }

    fn is_icon_row(&self) -> bool {
        !self.icon_row.is_empty()
    }

    pub fn icon(mut self, path: &'static str, color: Hsla) -> Self {
        self.icon = Some((path.into(), ICON, color));
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// 行尾第二列（弱化右对齐；与 hint 同尺寸，子菜单 chevron 在其后）。
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn children(mut self, children: Vec<MenuItem>) -> Self {
        self.children = children;
        self
    }

    pub fn on_click(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.action = Some(Rc::new(action));
        self
    }

    /// 选中后保持菜单展开；配套 [`MenuHost::open_with_rebuild`] 刷新勾选态。
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    /// 行标题（重建期/测试判定用）。
    pub fn label(&self) -> &str {
        self.label.as_ref()
    }

    /// 是否分隔线（tidy 测试用）。
    pub fn is_separator(&self) -> bool {
        self.separator
    }
}

/// Argus `menus.rs tidy`：去掉首/尾分隔线与连续分隔线（多留一）。
pub fn tidy_menu_items(items: Vec<MenuItem>) -> Vec<MenuItem> {
    let mut out: Vec<MenuItem> = Vec::with_capacity(items.len());
    for item in items {
        if item.separator && (out.is_empty() || out.last().is_some_and(|last| last.separator)) {
            continue;
        }
        out.push(item);
    }
    while out.last().is_some_and(|item| item.separator) {
        out.pop();
    }
    out
}

/// 菜单条目重建回调：`keep_open` 动作执行后按最新 App 状态重新生成 items。
pub type MenuRebuild = Rc<dyn Fn(&mut Window, &mut App) -> Vec<MenuItem>>;

/// 菜单项累积器：让旧 PopupMenu 风格的 `menu = menu.item(..)` 构建代码
/// 可以原样迁移，最后 `into_vec()` 交给 MenuHost。
#[derive(Default, Clone)]
pub struct MenuItems(pub Vec<MenuItem>);

impl MenuItems {
    pub fn item(mut self, item: MenuItem) -> Self {
        self.0.push(item);
        self
    }

    pub fn separator(self) -> Self {
        self.item(MenuItem::separator())
    }

    pub fn into_vec(self) -> Vec<MenuItem> {
        self.0
    }

    /// 兼容旧 `PopupMenu::submenu_with_icon` 的构建方式：图标用 (路径, 颜色)。
    #[allow(clippy::too_many_arguments)]
    pub fn submenu_with_icon(
        self,
        icon: Option<(&'static str, Hsla)>,
        label: impl Into<SharedString>,
        _window: &mut Window,
        _cx: &mut App,
        build: impl FnOnce(MenuItems, &mut Window, &mut App) -> MenuItems,
    ) -> Self {
        let children = build(MenuItems::default(), _window, _cx).into_vec();
        let mut item = MenuItem::new(label).children(children);
        if let Some((path, color)) = icon {
            item = item.icon(path, color);
        }
        self.item(item)
    }
}

/// 菜单相对触发区的水平对齐方式（对齐 Radix/Argus 弹层 align 口径）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAlign {
    /// 左缘对齐触发区左缘（默认：左侧值区/条件行/日志筛选）。
    Start,
    /// 水平居中于触发区（短图标批量条）。
    Center,
    /// 右缘对齐触发区右缘（右侧值区/行尾/工具栏触发钮）。
    End,
}

/// 菜单锚点：右键/点击位置，或触发控件矩形（优先从下沿展开）。
#[derive(Clone, Copy)]
pub enum MenuAnchor {
    Point(Point<Pixels>),
    /// 触发区矩形：贴其下沿 +4 展开，水平按 `align` 对齐。
    Bounds {
        bounds: Bounds<Pixels>,
        align: MenuAlign,
    },
}

/// 触发钮 bounds 捕获槽：配合 `.on_prepaint(...)` 让菜单锚在该控件下沿。
pub type MenuTriggerBounds = Rc<std::cell::Cell<Option<Bounds<Pixels>>>>;

/// 新建捕获槽（每个触发钮一份）。
pub fn trigger_bounds() -> MenuTriggerBounds {
    Rc::new(std::cell::Cell::new(None))
}

/// 打开菜单的锚点：优先触发钮 bounds（贴下沿 +4，SHUT_CLICK 才生效），
/// 水平按 `align` 对齐；未捕获到（键盘触发等）退回鼠标点。
pub fn trigger_anchor_aligned(
    slot: &MenuTriggerBounds,
    window: &mut Window,
    align: MenuAlign,
) -> MenuAnchor {
    slot.get()
        .map(|bounds| MenuAnchor::Bounds { bounds, align })
        .unwrap_or_else(|| MenuAnchor::Point(window.mouse_position()))
}

/// 打开菜单的锚点：触发区左对齐（默认）。
pub fn trigger_anchor(slot: &MenuTriggerBounds, window: &mut Window) -> MenuAnchor {
    trigger_anchor_aligned(slot, window, MenuAlign::Start)
}

/// 打开菜单的锚点：触发区右对齐（行尾值区/右侧工具钮）。
pub fn trigger_anchor_end(slot: &MenuTriggerBounds, window: &mut Window) -> MenuAnchor {
    trigger_anchor_aligned(slot, window, MenuAlign::End)
}

/// 打开菜单的锚点：触发区水平居中（短图标批量条）。
pub fn trigger_anchor_center(slot: &MenuTriggerBounds, window: &mut Window) -> MenuAnchor {
    trigger_anchor_aligned(slot, window, MenuAlign::Center)
}

/// 锚点对应的触发钮矩形（SHUT_CLICK 判定按触发区同源）。
fn anchor_bounds(anchor: MenuAnchor) -> Option<Bounds<Pixels>> {
    match anchor {
        MenuAnchor::Bounds { bounds, .. } => Some(bounds),
        MenuAnchor::Point(_) => None,
    }
}

/// 菜单布局（卡尺寸 + 每行在卡内的 y 起点）。
struct MenuLayout {
    width: Pixels,
    height: Pixels,
    tops: Vec<f32>,
    /// 宽度被视口钳制过：落位时宽度不再按打开比例缩（Argus `limited_width`）。
    limited_width: bool,
}

/// Argus `MenuLayout::opening_size`：落位/翻转用的打开尺寸。
///
/// 宽度未被视口钳制时按 `scale` 缩（贴边菜单翻到内侧时少占 4%，与 Argus
/// 落位逐像素一致）；被钳制过的宽度不缩，否则贴右/贴底会多缩一截。高度恒缩。
pub fn opening_size(width: f32, height: f32, limited_width: bool, scale: f32) -> (f32, f32) {
    let width = if limited_width { width } else { width * scale };
    (width, height * scale)
}

/// 菜单行内容宽：图标位 + 标签 + 可选 hint/detail 第二列 + 子菜单箭头。
///
/// 与行渲染共用同一口径；`measure` 只负责量文本宽度后调用它。
pub fn menu_row_width(
    label_w: f32,
    hint_w: Option<f32>,
    detail_w: Option<f32>,
    has_children: bool,
) -> f32 {
    let mut row = GAP + ICON + GAP + label_w + GAP;
    if let Some(hint) = hint_w {
        row += GAP + hint;
    }
    if let Some(detail) = detail_w {
        row += GAP + detail;
    }
    if has_children {
        row += GAP + CHEVRON;
    }
    row
}

/// 图标行高度：每行 44px 按钮 + 2px 行距，上下各留 5px（单行仍为 54px）。
fn icon_row_height(count: usize) -> f32 {
    let lines = count.div_ceil(ICON_COLS).max(1) as f32;
    lines * ICON_BTN_H + (lines - 1.) * ICON_GAP + 10.
}

fn measure(items: &[MenuItem], window: &Window, cx: &App) -> MenuLayout {
    let text = crate::theme::font(14.);
    let hint = crate::theme::font(12.);
    let width = |value: &str, size: Pixels| f32::from(theme::text_width(value, size, window, cx));
    let mut widest = MIN_WIDTH;
    let mut y = 1. + INSET;
    let mut tops = Vec::with_capacity(items.len());
    for item in items {
        tops.push(y);
        if item.separator {
            y += SEPARATOR;
            continue;
        }
        if item.is_icon_row() {
            let cells = item.icon_row.len().min(ICON_COLS) as f32;
            let row = 2. * GAP + cells * ICON_CELL;
            widest = widest.max(row + 2. * (INSET + 1.));
            y += icon_row_height(item.icon_row.len());
            continue;
        }
        let row = menu_row_width(
            width(&item.label, text),
            item.hint.as_deref().map(|value| width(value, hint)),
            item.detail.as_deref().map(|value| width(value, hint)),
            !item.children.is_empty(),
        );
        widest = widest.max(row + 2. * (INSET + 1.));
        y += ROW;
    }
    MenuLayout {
        width: px(widest.min(MAX_WIDTH)),
        height: px(y + INSET + 1.),
        tops,
        limited_width: false,
    }
}

/// 菜单落位（f32 几何供宿主与纯逻辑单测共用）。
///
/// - 水平：按 `MenuAlign` Start/Center/End 对齐触发区，越界时在视口 8px 边距内
///   最小平移（不再整体甩到触发区另一侧）；
/// - 垂直：优先触发区下沿 +4px；下方放不下且上方放得下时翻到触发区上方
///   `bounds.top - 4 - height`（不压住触发区）；上下都放不下时选空间更大的一侧
///   再钳进视口边距；
/// - `Point`（右键/光标锚点）：越界时翻到光标另一侧，统一收进 8px 边距。
pub fn menu_origin(
    anchor: MenuAnchor,
    size: Size<Pixels>,
    viewport: Size<Pixels>,
) -> Point<Pixels> {
    let vw = f32::from(viewport.width);
    let vh = f32::from(viewport.height);
    let mw = f32::from(size.width);
    let mh = f32::from(size.height);
    let max_x = (vw - MARGIN - mw).max(MARGIN);
    let max_y = (vh - MARGIN - mh).max(MARGIN);
    match anchor {
        MenuAnchor::Point(origin) => {
            let px0 = f32::from(origin.x);
            let py0 = f32::from(origin.y);
            let x = if px0 + mw > vw - MARGIN {
                px0 - mw
            } else {
                px0
            };
            let y = if py0 + mh > vh - MARGIN {
                py0 - mh
            } else {
                py0
            };
            point(px(x.clamp(MARGIN, max_x)), px(y.clamp(MARGIN, max_y)))
        }
        MenuAnchor::Bounds { bounds, align } => {
            let left = f32::from(bounds.origin.x);
            let top = f32::from(bounds.origin.y);
            let bw = f32::from(bounds.size.width);
            let bh = f32::from(bounds.size.height);
            let aligned = match align {
                MenuAlign::Start => left,
                MenuAlign::Center => left + (bw - mw) / 2.,
                MenuAlign::End => left + bw - mw,
            };
            let x = aligned.clamp(MARGIN, max_x);
            // 垂直：下方 +4 优先；下方放不下且上方能放下时翻到上方并留 4px；
            // 两侧都放不下时比较可用空间，选更宽松的一侧再钳进视口边距。
            let below = top + bh + 4.;
            let above = top - 4. - mh;
            let y = if below <= max_y {
                below
            } else if above >= MARGIN {
                above
            } else {
                let space_below = (vh - MARGIN - below).max(0.);
                let space_above = (top - 4. - MARGIN).max(0.);
                if space_above > space_below {
                    above
                } else {
                    below
                }
            };
            point(px(x), px(y.clamp(MARGIN, max_y)))
        }
    }
}

/// 子菜单落位（Argus `submenu_origin` + `Submenu::place`，f32 供纯逻辑单测）。
///
/// `owner_top` 是所属行在父菜单**内容坐标**中的顶边（已叠加当前滚动偏移）；
/// 打开尺寸（`.96` 比例）参与左右翻转判定，完整尺寸只参与视口钳制——与
/// Argus 的 `beside_owner` / `place` 两步同口径。父菜单滚动时调用方每帧用
/// 新的滚动偏移重算，子菜单即跟随所属行。
#[allow(clippy::too_many_arguments)] // 与 Argus 落位函数同参，拆结构体反而难对照。
pub fn submenu_placement(
    menu_x: f32,
    menu_y: f32,
    menu_width: f32,
    owner_top: f32,
    open_width: f32,
    full_width: f32,
    full_height: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> (f32, f32) {
    let left = menu_x + 2.;
    let right = menu_x + menu_width - 2.;
    let top = menu_y + owner_top;
    let fits_right = submenu_fits_right(menu_x, menu_width, open_width, viewport_width);
    let x = if fits_right {
        right
    } else {
        (left - open_width).max(MARGIN)
    };
    let y = (top - 5.)
        .min(viewport_height - MARGIN - full_height)
        .max(MARGIN);
    (x.min(viewport_width - full_width - MARGIN).max(MARGIN), y)
}

/// 子菜单是否在父菜单右侧展开（打开比例宽度参与判定，与 `submenu_placement`
/// 同一公式；落位与键盘镜像左右键共用）。
fn submenu_fits_right(menu_x: f32, menu_width: f32, open_width: f32, viewport_width: f32) -> bool {
    let right = menu_x + menu_width - 2.;
    right + open_width <= viewport_width - MARGIN
}

/// 子菜单是否改在父菜单左侧展开（右侧放不下时）。键盘 ←/→ 按此侧别镜像。
pub fn submenu_on_left(menu_x: f32, menu_width: f32, open_width: f32, viewport_width: f32) -> bool {
    !submenu_fits_right(menu_x, menu_width, open_width, viewport_width)
}

/// 子菜单侧别下的方向键语义（Argus `menus.rs:420-427`）：子菜单在左侧时
/// 把 ←/→ 换回「右 = 进入、左 = 返回」的阅读方向。
pub fn submenu_key(key: &str, on_left: bool) -> &str {
    match key {
        "left" if on_left => "right",
        "right" if on_left => "left",
        other => other,
    }
}

/// 视口钳制（Argus `constrain_menu_layout`）：超高时限高并加 10px 滚动条槽，
/// 超宽时限宽并记 `limited_width`（落位时宽度不再按打开比例缩）；返回最终尺寸与是否滚动。
fn constrain_menu(layout: &mut MenuLayout, viewport: Size<Pixels>) -> (Size<Pixels>, bool) {
    let max_height = (viewport.height - px(2. * MARGIN)).max(px(0.));
    let max_width = (viewport.width - px(2. * MARGIN)).max(px(0.));
    let scrollable = layout.height > max_height;
    let width = if scrollable {
        layout.width + px(10.)
    } else {
        layout.width
    };
    layout.limited_width = width > max_width;
    let width = if layout.limited_width {
        max_width
    } else {
        width
    };
    let height = if scrollable {
        max_height
    } else {
        layout.height
    };
    (size(width, height), scrollable)
}

struct Submenu {
    owner: usize,
    layout: MenuLayout,
    size: Size<Pixels>,
    scrollable: bool,
    /// 子菜单滚动句柄（键盘移动高亮时行内跟随）。
    scroll: ScrollHandle,
    /// 是否改在父菜单左侧展开（右侧放不下时）：←/→ 键盘按侧别镜像。
    on_left: bool,
}

struct MenuState {
    anchor: MenuAnchor,
    items: Vec<MenuItem>,
    layout: MenuLayout,
    origin: Point<Pixels>,
    size: Size<Pixels>,
    scrollable: bool,
    /// 打开落位比例：减少动效为 1，否则 `ENTER_SCALE`（渲染与命中测试共用）。
    enter_scale: f32,
    #[allow(dead_code)] // 动效阶段（P2）按打开时刻做 scale 采样。
    opened: std::time::Instant,
    seq: u64,
    /// 键盘高亮行（打开时落在首项；未按方向键前不亮）。
    active: Option<usize>,
    /// 键盘是否已接管高亮（Argus：打开后首项只作为键盘起点，不预亮）。
    keyboard: bool,
    /// 指针悬停行（离开即清；与键盘 active 分开，避免残留假选中）。
    hovered: Option<usize>,
    sub_active: Option<usize>,
    /// 子菜单指针悬停行（与键盘 sub_active 分开）。
    sub_hovered: Option<usize>,
    /// 指针是否停在子菜单卡面内（含内边距/滚动槽/禁用行）。
    ///
    /// GPUI 冒泡阶段逆序派发鼠标监听器：新目标的 hover(true) 可能先于旧行的
    /// hover(false)。离开旧行/卡面时要靠该标记判断指针其实已进入子菜单，不再误收起。
    sub_card_hovered: bool,
    sub: Option<Submenu>,
    sub_pending: Option<usize>,
    sub_token: u64,
    /// 主列表滚动句柄（键盘移动高亮时把当前行滚进可视区）。
    scroll: ScrollHandle,
    /// 打开前的焦点：关闭/选中后归还（Argus menus.rs 731-751）。
    previous_focus: Option<FocusHandle>,
    /// 关闭时回调（打开新菜单时也会先清掉旧菜单的钩子）。
    on_close: Option<MenuClose>,
    /// `keep_open` 条目的重建回调（无则动作后只保持展开、勾选态不刷新）。
    rebuild: Option<MenuRebuild>,
}

/// 全局菜单宿主句柄：视图实体（详情/新建）通过 `open_global` 打开同一个 overlay。
pub struct MenuHostGlobal(pub Entity<MenuHost>);

impl Global for MenuHostGlobal {}

/// 从任意上下文打开菜单（视图实体用；宿主未装配时静默忽略）。
pub fn open_global(anchor: MenuAnchor, items: Vec<MenuItem>, window: &mut Window, cx: &mut App) {
    let Some(handle) = cx.try_global::<MenuHostGlobal>() else {
        return;
    };
    let host = handle.0.clone();
    host.update(cx, |host, cx| host.open(anchor, items, window, cx));
}

/// 根级菜单宿主：独立实体，所有菜单共用一个 overlay。
pub struct MenuHost {
    focus: FocusHandle,
    state: Option<MenuState>,
    seq: u64,
    sub_token: u64,
    /// SHUT_CLICK：触发钮上的点击刚把菜单关掉时，1s 内同锚点的 open 直接吞掉，
    /// 否则「点开→再点触发钮」会先关后立刻又开（Argus menus.rs 487-494）。
    shut: Option<(Point<Pixels>, std::time::Instant)>,
    /// 窗口失活/改尺寸时关闭（Argus menus.rs 755-777）。
    _window_subs: Vec<Subscription>,
}

impl MenuHost {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = Vec::new();
        subs.push(cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.close(window, cx);
            }
        }));
        subs.push(cx.observe_window_bounds(window, |this, window, cx| {
            if this.state.is_some() {
                this.close(window, cx);
            }
        }));
        Self {
            focus: cx.focus_handle(),
            state: None,
            seq: 0,
            sub_token: 0,
            shut: None,
            _window_subs: subs,
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.is_some()
    }

    pub fn open(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<MenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_inner(anchor, items, None, None, window, cx);
    }

    /// 同 [`Self::open`]，并在菜单关闭（选中/点外/Esc）时回调 `on_close`。
    pub fn open_with_close(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<MenuItem>,
        on_close: Option<MenuClose>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_inner(anchor, items, on_close, None, window, cx);
    }

    /// 同 [`Self::open`]，并为 `keep_open` 条目提供重建回调：动作执行后按最新
    /// 状态重建条目（勾选/父项文案即时同步）。
    pub fn open_with_rebuild(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<MenuItem>,
        rebuild: MenuRebuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_inner(anchor, items, None, Some(rebuild), window, cx);
    }

    fn open_inner(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<MenuItem>,
        on_close: Option<MenuClose>,
        rebuild: Option<MenuRebuild>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = tidy_menu_items(items);
        if items.is_empty() {
            return;
        }
        // SHUT_CLICK：刚被这次点击关掉的菜单不再同一锚点重开。
        // 只对控件锚点（Bounds）生效；右键 Point 锚点在不同行上应正常开新菜单。
        if let Some((point, at)) = self.shut {
            let in_anchor = anchor_bounds(anchor).is_some_and(|bounds| {
                point.x >= bounds.origin.x
                    && point.x <= bounds.origin.x + bounds.size.width
                    && point.y >= bounds.origin.y
                    && point.y <= bounds.origin.y + bounds.size.height
            });
            if at.elapsed() < Duration::from_secs(1) && in_anchor {
                self.shut = None;
                return;
            }
        }
        self.shut = None;
        // 菜单打开期间不再弹背景提示（Argus widgets.rs 491-503）。
        if let Some(handle) = cx.try_global::<crate::ui::tooltip::TooltipHostGlobal>() {
            let host = handle.0.clone();
            host.update(cx, |host, cx| host.dismiss(cx));
        }
        // 旧菜单被替换：先清掉它挂的状态（如右键行描边）。
        if let Some(previous) = self.state.take()
            && let Some(on_close) = previous.on_close
        {
            on_close(cx);
        }
        self.seq += 1;
        self.sub_token += 1;
        let mut layout = measure(&items, window, cx);
        let viewport = window.viewport_size();
        let (menu_size, scrollable) = constrain_menu(&mut layout, viewport);
        // Argus menus.rs 1102：翻转/落位按打开尺寸（.96）算，卡面仍用完整尺寸。
        let enter_scale = if crate::theme::reduced_motion() {
            1.
        } else {
            ENTER_SCALE
        };
        let (open_w, open_h) = opening_size(
            f32::from(menu_size.width),
            f32::from(menu_size.height),
            layout.limited_width,
            enter_scale,
        );
        let origin = menu_origin(anchor, size(px(open_w), px(open_h)), viewport);
        // Argus：打开时键盘焦点落在首项（视觉不亮），Down 走第二项；
        // 指针悬停独立记在 hovered，不污染键盘起点。
        let first = items
            .iter()
            .position(|item| !item.separator && !item.disabled && !item.is_icon_row());
        self.state = Some(MenuState {
            anchor,
            items,
            layout,
            origin,
            size: menu_size,
            scrollable,
            enter_scale,
            opened: std::time::Instant::now(),
            seq: self.seq,
            active: first,
            keyboard: false,
            hovered: None,
            sub_active: None,
            sub_hovered: None,
            sub_card_hovered: false,
            sub: None,
            sub_pending: None,
            sub_token: self.sub_token,
            scroll: ScrollHandle::new(),
            previous_focus: window.focused(cx),
            on_close,
            rebuild,
        });
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(state) = self.state.take() {
            crate::ui::smooth_scroll::cancel(crate::ui::smooth_scroll::seeded_key(
                "menu", state.seq,
            ));
            if let Some(sub) = &state.sub {
                crate::ui::smooth_scroll::cancel(crate::ui::smooth_scroll::seeded_key(
                    "menu-sub",
                    state.seq + (sub.owner as u64 + 1) * 1000,
                ));
            }
            self.sub_token += 1;
            if let Some(focus) = state.previous_focus {
                focus.focus(window, cx);
            }
            if let Some(on_close) = state.on_close {
                on_close(cx);
            }
            cx.notify();
        }
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = &self.state else {
            return;
        };
        let Some(item) = state.items.get(index) else {
            return;
        };
        if item.disabled || item.separator || item.is_icon_row() {
            return;
        }
        if !item.children.is_empty() {
            self.open_submenu(index, true, window, cx);
            return;
        }
        let action = item.action.clone();
        let keep_open = item.keep_open;
        if keep_open {
            if let Some(action) = action {
                action(window, cx);
            }
            self.rebuild_items(window, cx);
        } else {
            self.close(window, cx);
            if let Some(action) = action {
                action(window, cx);
            }
        }
    }

    fn activate_submenu(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = &self.state else {
            return;
        };
        let Some(owner) = state
            .sub
            .as_ref()
            .and_then(|sub| state.items.get(sub.owner))
        else {
            return;
        };
        let Some(item) = owner.children.get(index) else {
            return;
        };
        if item.disabled || item.separator || !item.children.is_empty() {
            return;
        }
        let action = item.action.clone();
        let keep_open = item.keep_open;
        if keep_open {
            if let Some(action) = action {
                action(window, cx);
            }
            self.rebuild_items(window, cx);
        } else {
            self.close(window, cx);
            if let Some(action) = action {
                action(window, cx);
            }
        }
    }

    /// `keep_open` 动作执行后按最新 App 状态重建条目：勾选态与父项文案立即同步，
    /// 主卡重算宽度/落位；已展开的子菜单保持展开并按新父卡位置重落位。
    fn rebuild_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rebuild) = self.state.as_ref().and_then(|state| state.rebuild.clone()) else {
            return;
        };
        let items = tidy_menu_items(rebuild(window, cx));
        let viewport = window.viewport_size();
        let sub_owner = self
            .state
            .as_ref()
            .and_then(|state| state.sub.as_ref().map(|sub| sub.owner));
        let mut layout = measure(&items, window, cx);
        let (menu_size, scrollable) = constrain_menu(&mut layout, viewport);
        let keep_sub = if let Some(state) = &mut self.state {
            let (open_w, open_h) = opening_size(
                f32::from(menu_size.width),
                f32::from(menu_size.height),
                layout.limited_width,
                state.enter_scale,
            );
            state.origin = menu_origin(state.anchor, size(px(open_w), px(open_h)), viewport);
            state.items = items;
            state.layout = layout;
            state.size = menu_size;
            state.scrollable = scrollable;
            let len = state.items.len();
            if state.active.is_some_and(|index| index >= len) {
                state.active = None;
            }
            if state.hovered.is_some_and(|index| index >= len) {
                state.hovered = None;
            }
            sub_owner.is_some_and(|owner| {
                state
                    .items
                    .get(owner)
                    .is_some_and(|item| !item.children.is_empty())
            })
        } else {
            return;
        };
        if let Some(owner) = sub_owner {
            if keep_sub {
                self.open_submenu(owner, false, window, cx);
            } else if let Some(state) = &mut self.state {
                state.sub = None;
                state.sub_active = None;
                state.sub_hovered = None;
                state.sub_card_hovered = false;
            }
        }
        cx.notify();
    }

    fn open_submenu(
        &mut self,
        index: usize,
        from_keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = &mut self.state else {
            return;
        };
        let Some(item) = state.items.get(index) else {
            return;
        };
        if item.disabled || item.separator || item.children.is_empty() {
            return;
        }
        let mut layout = measure(&item.children, window, cx);
        let (size, scrollable) = constrain_menu(&mut layout, window.viewport_size());
        let on_left = submenu_on_left(
            f32::from(state.origin.x),
            f32::from(state.size.width),
            f32::from(size.width * state.enter_scale),
            f32::from(window.viewport_size().width),
        );
        state.sub = Some(Submenu {
            owner: index,
            layout,
            size,
            scrollable,
            scroll: ScrollHandle::new(),
            on_left,
        });
        // Argus：悬停打开子菜单只负责展开，不预亮首项、也不移动键盘焦点；
        // 键盘（Enter/→）打开才把首项设为键盘焦点。
        // 注意不重置 sub_card_hovered：keep_open 子菜单项点击后重建会再进这里，
        // 此时指针仍在卡面内，重置会把后续卡内 hover 误判成「已离开子菜单」。
        state.sub_hovered = None;
        if from_keyboard {
            state.sub_active = state.items.get(index).and_then(|item| {
                item.children
                    .iter()
                    .position(|child| !child.separator && !child.disabled)
            });
        } else {
            state.sub_active = None;
        }
        cx.notify();
    }

    fn schedule_submenu(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let has_children = self.state.as_ref().is_some_and(|state| {
            state
                .items
                .get(index)
                .is_some_and(|item| !item.children.is_empty())
        });
        if !has_children {
            // 移到不带子菜单的行：250ms 后收起（Argus `submenu_later(None)`）。
            self.schedule_close(window, cx);
            return;
        }
        if self
            .state
            .as_ref()
            .is_some_and(|state| state.sub.as_ref().is_some_and(|sub| sub.owner == index))
        {
            // 离开后又移回所属行：递增 token 取消仍在路上的 250ms 收起
            // （Argus `submenu_later` 的 timer 被替换即取消）。
            self.sub_token += 1;
            if let Some(state) = &mut self.state {
                state.sub_token = self.sub_token;
                state.sub_pending = None;
            }
            return;
        }
        self.sub_token += 1;
        let token = self.sub_token;
        if let Some(state) = &mut self.state {
            state.sub_token = token;
            state.sub_pending = Some(index);
            state.sub = None;
            state.sub_hovered = None;
            state.sub_card_hovered = false;
        }
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SUBMENU_DELAY_MS))
                .await;
            this.update_in(cx, |this, window, cx| {
                if let Some(state) = &this.state
                    && state.sub_pending == Some(index)
                    && state.sub_token == token
                {
                    this.open_submenu(index, false, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// 主菜单行 hover 离开（行 on_hover 传入 hovered=false 时调用）。
    ///
    /// GPUI 冒泡阶段按注册逆序派发 `window.on_mouse_event` 监听器：同一帧里后绘制的
    /// 目标行/子菜单卡 hover(true) 可能先于旧行的 hover(false)。旧行离开时若指针已
    /// 落到别的行（hovered 已换新行）或子菜单卡内（sub_card_hovered），不得再按旧行
    /// schedule_submenu——否则会把 sub_pending 抢回旧行，180ms 后悬停新行却展开旧行
    /// 的子菜单。只有真正离开所有菜单交互区（空白/分隔线/菜单外）时，才取消本行
    /// 待展开或安排收起本行已展开的子菜单。
    fn on_main_row_hover_out(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = &self.state else {
            return;
        };
        if state.hovered != Some(index) {
            return;
        }
        let still_inside = state.sub_card_hovered || state.sub_hovered.is_some();
        let owns_sub = state.sub.as_ref().is_some_and(|sub| sub.owner == index)
            || state.sub_pending == Some(index);
        if let Some(state) = &mut self.state {
            state.hovered = None;
        }
        if !still_inside && owns_sub {
            self.schedule_close(window, cx);
        }
        cx.notify();
    }

    /// 离开子菜单所属行 250ms 后收起；移回所属行或进入子菜单会递增 token 取消。
    fn schedule_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(had_sub) = self.state.as_ref().map(|state| state.sub.is_some()) else {
            return;
        };
        self.sub_token += 1;
        let token = self.sub_token;
        if let Some(state) = &mut self.state {
            state.sub_token = token;
            state.sub_pending = None;
        }
        if had_sub {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(SUBMENU_DELAY_MS))
                    .await;
                this.update_in(cx, |this, _window, cx| {
                    if let Some(state) = &mut this.state
                        && state.sub_token == token
                        && state.sub_pending.is_none()
                    {
                        state.sub = None;
                        state.sub_hovered = None;
                        state.sub_card_hovered = false;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn move_active(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(state) = &mut self.state else {
            return;
        };
        if state.sub.is_some()
            && state.sub_active.is_some()
            && let Some(owner) = state
                .sub
                .as_ref()
                .and_then(|sub| state.items.get(sub.owner))
        {
            let len = owner.children.len();
            if len == 0 {
                return;
            }
            let mut index = state.sub_active.unwrap_or(0) as i32;
            for _ in 0..len {
                index = (index + delta).rem_euclid(len as i32);
                if let Some(item) = owner.children.get(index as usize)
                    && !item.separator
                    && !item.disabled
                {
                    state.sub_active = Some(index as usize);
                    state.keyboard = true;
                    break;
                }
            }
            // 键盘移动高亮后把该行滚进可视区（Argus menus.rs 981-991）。
            if let Some(sub) = &state.sub
                && let Some(active) = state.sub_active
            {
                sub.scroll.scroll_to_item(active);
            }
            cx.notify();
            return;
        }
        let len = state.items.len();
        if len == 0 {
            return;
        }
        let mut index = state
            .active
            .map(|value| value as i32)
            .unwrap_or(if delta > 0 { -1 } else { len as i32 });
        for _ in 0..len {
            index = (index + delta).rem_euclid(len as i32);
            if let Some(item) = state.items.get(index as usize)
                && !item.separator
                && !item.disabled
                && !item.is_icon_row()
            {
                state.active = Some(index as usize);
                state.keyboard = true;
                state.sub = None;
                state.sub_hovered = None;
                state.sub_card_hovered = false;
                state.sub_pending = None;
                self.sub_token += 1;
                state.sub_token = self.sub_token;
                break;
            }
        }
        if let Some(active) = state.active {
            state.scroll.scroll_to_item(active);
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.is_none() {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                // 键盘焦点在子菜单才逐级退回；悬停展开的子菜单不算焦点，
                // 第一次 Esc 直接关整个菜单（Argus `MenuFocus::in_sub`）。
                if let Some(state) = &mut self.state
                    && state.sub.is_some()
                    && state.sub_active.is_some()
                {
                    state.sub = None;
                    state.sub_hovered = None;
                    state.sub_card_hovered = false;
                    state.sub_pending = None;
                    self.sub_token += 1;
                    state.sub_token = self.sub_token;
                    cx.notify();
                } else {
                    self.close(window, cx);
                }
            }
            "down" => self.move_active(1, cx),
            "up" => self.move_active(-1, cx),
            // 子菜单在左侧展开时，←/→ 按可见方向镜像（Argus `submenu_key`）：
            // 左侧子菜单的「→」= 进入、「←」= 返回。
            "right" | "left" => {
                let on_left = self
                    .state
                    .as_ref()
                    .and_then(|state| state.sub.as_ref())
                    .is_some_and(|sub| sub.on_left);
                match submenu_key(event.keystroke.key.as_str(), on_left) {
                    "right" => {
                        if let Some(index) = self.state.as_ref().and_then(|state| state.active) {
                            self.open_submenu(index, true, window, cx);
                        }
                    }
                    "left" => {
                        self.sub_token += 1;
                        if let Some(state) = &mut self.state {
                            state.sub = None;
                            state.sub_hovered = None;
                            state.sub_card_hovered = false;
                            state.sub_pending = None;
                            state.sub_token = self.sub_token;
                        }
                        cx.notify();
                    }
                    _ => {}
                }
            }
            "enter" | "space" => {
                if let Some(state) = &self.state
                    && state.sub.is_some()
                    && let Some(index) = state.sub_active
                {
                    self.activate_submenu(index, window, cx);
                } else if let Some(index) = self.state.as_ref().and_then(|state| state.active) {
                    self.activate(index, window, cx);
                }
            }
            // Argus backend.rs 1520-1527：菜单独占键盘，Tab 是无操作（既不
            // 切焦点也不关菜单）；Esc/Enter 才是退出路径。
            "tab" => {}
            _ => return,
        }
        cx.stop_propagation();
    }

    #[allow(clippy::too_many_arguments)] // 行渲染需要菜单上下文，拆结构体反而更难读。
    fn render_rows(
        &self,
        palette: &Palette,
        items: &[MenuItem],
        tops: &[f32],
        active: Option<usize>,
        lit_active: bool,
        hovered: Option<usize>,
        sub_owner: Option<usize>,
        submenu: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = *palette;
        let mut rows = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            if item.separator {
                rows.push(
                    div()
                        .flex_shrink_0()
                        .h(px(1.))
                        .mx(px(4.))
                        .my(px(4.))
                        .bg(p.stroke)
                        .into_any_element(),
                );
                continue;
            }
            if item.is_icon_row() {
                let mut row = div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .justify_center()
                    .gap(px(ICON_GAP))
                    .h(px(icon_row_height(item.icon_row.len())))
                    .px(px(4.))
                    .w_full();
                for line in item.icon_row.chunks(ICON_COLS) {
                    let mut cells = div().flex().flex_shrink_0().gap(px(ICON_GAP)).w_full();
                    for button in line {
                        let icon = button.icon.clone();
                        let label = button.label.clone();
                        let color =
                            button
                                .color
                                .unwrap_or(if button.checked { p.accent } else { p.muted });
                        let action = button.action.clone();
                        let disabled = button.disabled;
                        cells = cells.child(
                            div()
                                .id(SharedString::from(format!("menu-icon-{}", button.label)))
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .h(px(ICON_BTN_H))
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(4.))
                                .rounded(px(crate::theme::radius_control()))
                                .role(Role::Button)
                                .aria_label(label.clone())
                                .when(button.checked, |style| style.bg(p.hover))
                                .when(!disabled, |style| {
                                    style
                                        .cursor_pointer()
                                        .hover(move |style| style.bg(p.hover))
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, window, cx| {
                                                cx.stop_propagation();
                                                this.close(window, cx);
                                                if let Some(action) = action.clone() {
                                                    action(window, cx);
                                                }
                                            },
                                        ))
                                })
                                .when(disabled, |style| style.opacity(0.4))
                                .child(widgets::icon(icon, ICON, color))
                                .child(
                                    div()
                                        .max_w_full()
                                        .truncate()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .text_color(if button.checked { p.ink } else { p.muted })
                                        .child(label),
                                ),
                        );
                    }
                    // 末行不足 3 格时补占位，保证各格等宽对齐。
                    for _ in line.len()..ICON_COLS {
                        cells = cells.child(div().flex_1());
                    }
                    row = row.child(cells);
                }
                rows.push(row.into_any_element());
                continue;
            }
            let hover_lit = !item.disabled && hovered == Some(index);
            let strong_lit = !item.disabled
                && ((lit_active && active == Some(index))
                    || (!submenu && sub_owner == Some(index)));
            let color = if item.disabled {
                p.faint
            } else if item.danger {
                p.danger
            } else {
                p.ink
            };
            let glyph = if item.checked {
                Some(icons::CHECK)
            } else {
                item.icon.as_ref().map(|(path, _, _)| path.as_ref())
            };
            let icon_color = if item.disabled {
                p.faint
            } else if item.checked {
                // Arke：命令菜单的勾选是 muted，不用强调色抢眼。
                p.muted
            } else {
                item.icon
                    .as_ref()
                    .map(|(_, _, color)| *color)
                    .unwrap_or(color)
            };
            let mut row = div()
                .id(("menu-row", index))
                .flex()
                .flex_shrink_0()
                .items_center()
                .h(px(ROW))
                .px(px(GAP))
                .gap(px(GAP))
                .rounded(px(crate::theme::radius_control()))
                .text_color(color)
                .whitespace_nowrap()
                // 无障碍：行是菜单项，选中/勾选态进 aria（Argus 行语义）。
                .role(Role::MenuItem)
                .aria_label(item.label.clone())
                // Argus menus.rs 1182：行尾快捷键提示同时进 aria。
                .when_some(item.hint.clone(), |row, hint| row.aria_keyshortcuts(hint))
                .when(!submenu && !item.children.is_empty(), |row| {
                    row.aria_expanded(sub_owner == Some(index))
                })
                .when(item.checked, |row| row.aria_selected(true))
                .when(hover_lit, |row| row.bg(p.hover))
                .when(strong_lit, |row| row.bg(p.hover_strong))
                .when(!item.disabled, |row| row.cursor_pointer())
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .size(px(ICON))
                        .when_some(glyph, |slot, glyph| {
                            slot.child(widgets::icon(glyph, ICON, icon_color))
                        }),
                )
                // 窄窗钳制后长标签截断（Argus menus.rs 同口径）；正常宽度不触发。
                .child(div().min_w_0().truncate().child(item.label.clone()))
                .when_some(item.hint.clone(), |row, hint| {
                    row.child(
                        div()
                            .ml_auto()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.faint)
                            .child(hint),
                    )
                })
                .when_some(item.detail.clone(), |row, detail| {
                    row.child(
                        div()
                            .ml_auto()
                            .flex_shrink_0()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(detail),
                    )
                })
                .when(!item.children.is_empty(), |row| {
                    row.child(
                        div()
                            .ml_auto()
                            .flex_shrink_0()
                            .text_color(p.faint)
                            .child(widgets::glyph(icons::CHEVRON_RIGHT, CHEVRON)),
                    )
                })
                .when(!item.disabled, |row| {
                    if submenu {
                        row.on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                            if *hovered {
                                if let Some(state) = &mut this.state {
                                    state.sub_hovered = Some(index);
                                }
                                // 进入子菜单取消离开所属行/卡面时排上的 250ms 收起。
                                this.sub_token += 1;
                                if let Some(state) = &mut this.state {
                                    state.sub_token = this.sub_token;
                                    state.sub_pending = None;
                                }
                                cx.notify();
                            } else {
                                // 离开子菜单行：同一帧里新行的 hover(true) 可能先到
                                // （sub_hovered 已是新行），或指针仍停在卡面内（内边距/
                                // 分隔线/禁用行，卡面仍 hover），这些情况都不收起。
                                let left_submenu = this.state.as_ref().is_some_and(|state| {
                                    state.sub_hovered == Some(index) && !state.sub_card_hovered
                                });
                                if let Some(state) = &mut this.state
                                    && state.sub_hovered == Some(index)
                                {
                                    state.sub_hovered = None;
                                }
                                if left_submenu {
                                    this.schedule_close(window, cx);
                                }
                                cx.notify();
                            }
                        }))
                    } else {
                        let owner = index;
                        row.on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                            if *hovered {
                                if let Some(state) = &mut this.state {
                                    state.hovered = Some(owner);
                                }
                                // 悬停有子菜单的行排展开，无子菜单的行排收起；
                                // 回到所属行会递增 token 取消（Argus 同口径）。
                                this.schedule_submenu(owner, window, cx);
                                cx.notify();
                            } else {
                                // 离开行绝不重排展开（见 on_main_row_hover_out）。
                                this.on_main_row_hover_out(owner, window, cx);
                            }
                        }))
                    }
                })
                .when(!item.disabled, |row| {
                    row.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if submenu {
                            this.activate_submenu(index, window, cx);
                        } else {
                            this.activate(index, window, cx);
                        }
                    }))
                });
            if let Some(_top) = tops.get(index) {
                row = row.w_full();
            }
            rows.push(row.into_any_element());
        }
        rows
    }

    #[allow(clippy::too_many_arguments)] // 卡面渲染参数与 render_rows 同源。
    fn card(
        &self,
        palette: &Palette,
        items: &[MenuItem],
        layout: &MenuLayout,
        origin: Point<Pixels>,
        size: Size<Pixels>,
        scrollable: bool,
        active: Option<usize>,
        lit_active: bool,
        hovered: Option<usize>,
        sub_owner: Option<usize>,
        seq: u64,
        submenu: bool,
        scroll: Option<&ScrollHandle>,
        glide_key: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.render_rows(
            palette,
            items,
            &layout.tops,
            active,
            lit_active,
            hovered,
            sub_owner,
            submenu,
            cx,
        );
        let mut card = div()
            .id(if submenu {
                "orbit-submenu"
            } else {
                "orbit-menu"
            })
            .role(Role::Menu)
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(size.width)
            .h(size.height)
            .flex()
            .flex_col()
            .pt(px(INSET))
            .pb(px(INSET))
            .pl(px(INSET))
            // 滚动时右侧让出 10px 滚动条槽（Argus 同口径）。
            .pr(px(if scrollable {
                INSET + crate::ui::scrollbar::SIZE
            } else {
                INSET
            }))
            .rounded(px(crate::theme::radius_menu()))
            .bg(palette.flyout.opacity(1.))
            .shadow(crate::ui::motion::menu_shadow_for(palette.dark))
            .text_size(crate::theme::font(theme::FONT_BASE))
            .text_color(palette.ink)
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
        if scrollable && let Some(handle) = scroll {
            card = card.child(crate::ui::scrollbar::wheel_glide(
                handle,
                handle,
                cx.entity().entity_id(),
                glide_key,
            ));
        }
        if submenu {
            // Argus menus.rs 1282-1286：指针进入子菜单卡面（含内边距/滚动槽）
            // 同样算仍在子菜单，取消离开所属行时排上的 250ms 收起；离开卡面则
            // 排收起（滑回主菜单行/另一子菜单行时，目标 enter 会以新 token 覆盖）。
            card = card.on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                if let Some(state) = &mut this.state {
                    state.sub_card_hovered = *hovered;
                }
                if *hovered {
                    this.sub_token += 1;
                    if let Some(state) = &mut this.state {
                        state.sub_token = this.sub_token;
                        state.sub_pending = None;
                    }
                } else {
                    this.schedule_close(window, cx);
                }
                cx.notify();
            }));
        }
        if scrollable {
            card = card.child(
                div()
                    .id(("orbit-menu-scroll", seq))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when_some(scroll, |list, handle| list.track_scroll(handle))
                    .children(rows),
            );
            // Argus menus.rs 1334-1350：可滚动菜单补自绘滚动条（10px 槽/4px
            // 拇指，轨道翻页与连翻同列表），`border(1.)` 向内收 1px。
            // 滚动列表在卡面内边距之内，轨道若按滚动器右缘算会叠进行内容、右侧
            // 又空出一整条留白；贴卡框（frame edge）让拇指回到让出的槽里，并
            // 上下各内收 4px 避开菜单 8px 圆角。
            if let Some(handle) = scroll {
                card = card.child(
                    crate::ui::scrollbar::scrollbar(
                        ("orbit-menu-scrollbar", seq),
                        handle,
                        palette.dark,
                    )
                    .border(1.)
                    .track_margin(4.)
                    .at_frame_edge()
                    .glide_key(glide_key),
                );
            }
        } else {
            card = card.children(rows);
        }
        // R74：淡入 + 4px 上浮（140ms ease_out）；原来 80ms 纯淡入像「突然出现」。
        // 卡面是绝对定位（top = origin.y），这里必须写 `origin.y + 偏移`——直接
        // `.top(偏移)` 会把绝对落位覆盖成贴顶。减少动效时 duration 归零直接落定。
        card.with_animation(
            ("orbit-menu-enter", seq),
            Animation::new(motion::duration(Duration::from_millis(ENTER_MS)))
                .with_easing(motion::ease_out()),
            move |card, delta| {
                card.opacity(delta)
                    .top(origin.y + px(motion::menu_enter_offset(delta)))
            },
        )
        .into_any_element()
    }
}

impl MenuHost {
    /// 菜单打开且指针落在主菜单卡与子菜单之外时返回 true。
    ///
    /// 菜单层为保留「点菜单外同一次点击落到下方控件」不 `occlude`（点击可穿透），
    /// 但滚轮不得滚动背后页面（Argus `menus.rs:1017`）：`scrollbar::wheel_scroll`
    /// 的捕获监听早于菜单层气泡 `.on_scroll` 执行，需要在此提前让路。
    pub fn blocks_background_scroll(
        &self,
        position: Point<Pixels>,
        viewport: Size<Pixels>,
    ) -> bool {
        let Some(state) = &self.state else {
            return false;
        };
        let inside = |origin: Point<Pixels>, size: Size<Pixels>| {
            position.x >= origin.x
                && position.x <= origin.x + size.width
                && position.y >= origin.y
                && position.y <= origin.y + size.height
        };
        let (open_w, open_h) = opening_size(
            f32::from(state.size.width),
            f32::from(state.size.height),
            state.layout.limited_width,
            state.enter_scale,
        );
        let origin = menu_origin(state.anchor, size(px(open_w), px(open_h)), viewport);
        if inside(origin, state.size) {
            return false;
        }
        // 子菜单卡自身 occlude，但指针在子菜单内时仍要放行子菜单自身的滚动；
        // 落位公式与渲染共用 `submenu_placement`（父菜单滚动后同样跟随）。
        if let Some(sub) = &state.sub
            && state.items.get(sub.owner).is_some()
        {
            let owner_top = state.layout.tops.get(sub.owner).copied().unwrap_or(0.)
                + f32::from(state.scroll.offset().y);
            let (x, y) = submenu_placement(
                f32::from(state.origin.x),
                f32::from(state.origin.y),
                f32::from(state.size.width),
                owner_top,
                f32::from(sub.size.width * state.enter_scale),
                f32::from(sub.size.width),
                f32::from(sub.size.height),
                f32::from(viewport.width),
                f32::from(viewport.height),
            );
            if inside(point(px(x), px(y)), sub.size) {
                return false;
            }
        }
        true
    }
}

impl Render for MenuHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = &self.state else {
            return div().into_any_element();
        };
        let p = Palette::current(cx);
        let viewport = window.viewport_size();
        // 与打开时同一落位口径（减少动效 = 1，否则 .96）。
        let (open_w, open_h) = opening_size(
            f32::from(state.size.width),
            f32::from(state.size.height),
            state.layout.limited_width,
            state.enter_scale,
        );
        let origin = menu_origin(state.anchor, size(px(open_w), px(open_h)), viewport);
        let mut layer = div()
            .id("orbit-menu-overlay")
            .absolute()
            .inset_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            // Argus menus.rs 1017：菜单打开期间滚轮不再滚背后页面；滚动后
            // 子菜单按新偏移重落位（A29-10）。
            .on_scroll(cx.listener(|_this, _: &ScrollEvent, _window, cx| {
                cx.notify();
                cx.stop_propagation();
            }))
            // Argus：点菜单外关闭且**同一次点击**落到下方控件（不 occlude）。
            .on_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                let Some(state) = &this.state else {
                    return;
                };
                let origin = state.origin;
                let width = state.size.width;
                let height = state.size.height;
                let inside = event.position.x >= origin.x
                    && event.position.x <= origin.x + width
                    && event.position.y >= origin.y
                    && event.position.y <= origin.y + height;
                if !inside {
                    // 仅当这次按下落在旧菜单自己的触发钮上才记 SHUT（Argus
                    // menus.rs 487-494）：点另一个触发钮时应只关旧菜单，并在
                    // 同一次点击打开新菜单；无条件记 SHUT 会把新菜单吞掉。
                    let own_trigger = anchor_bounds(state.anchor).is_some_and(|bounds| {
                        event.position.x >= bounds.origin.x
                            && event.position.x <= bounds.origin.x + bounds.size.width
                            && event.position.y >= bounds.origin.y
                            && event.position.y <= bounds.origin.y + bounds.size.height
                    });
                    if own_trigger {
                        this.shut = Some((event.position, std::time::Instant::now()));
                    }
                    this.close(window, cx);
                }
            }));
        let menu_key = crate::ui::smooth_scroll::seeded_key("menu", state.seq);
        layer = layer.child(self.card(
            &p,
            &state.items,
            &state.layout,
            origin,
            state.size,
            state.scrollable,
            state.active,
            state.keyboard,
            state.hovered,
            state.sub.as_ref().map(|sub| sub.owner),
            state.seq,
            false,
            Some(&state.scroll),
            menu_key,
            cx,
        ));
        if let Some(sub) = &state.sub
            && let Some(item) = state.items.get(sub.owner)
        {
            // A29-10：父菜单滚动后子菜单跟随所属行——每帧按当前滚动偏移重算
            // 落位（打开瞬间与滚动后共用同一 `submenu_placement`）。
            let owner_top = state.layout.tops.get(sub.owner).copied().unwrap_or(0.)
                + f32::from(state.scroll.offset().y);
            let (x, y) = submenu_placement(
                f32::from(state.origin.x),
                f32::from(state.origin.y),
                f32::from(state.size.width),
                owner_top,
                f32::from(sub.size.width * state.enter_scale),
                f32::from(sub.size.width),
                f32::from(sub.size.height),
                f32::from(viewport.width),
                f32::from(viewport.height),
            );
            let sub_key = crate::ui::smooth_scroll::seeded_key(
                "menu-sub",
                state.seq + (sub.owner as u64 + 1) * 1000,
            );
            layer = layer.child(self.card(
                &p,
                &item.children,
                &sub.layout,
                point(px(x), px(y)),
                sub.size,
                sub.scrollable,
                state.sub_active,
                state.keyboard,
                state.sub_hovered,
                None,
                state.seq + (sub.owner as u64 + 1) * 1000,
                true,
                Some(&sub.scroll),
                sub_key,
                cx,
            ));
        }
        layer.into_any_element()
    }
}
