//! 设计 token：间距、控件高、行高、字号、字重、圆角、图标尺寸。
//!
//! 取值与 `apps/desktop-gpui/src/ui/tokens.rs` 一致（Apple-inspired 规范）：
//! - 间距 2/4/6/8/10/12/16/20/24；
//! - 控件高 24/28/30/32/36/48；
//! - 字号 12/13/15/16/17/20/22/32/56；
//! - 圆角同心：内嵌控件 6 / 控件 12 / 菜单行 14 / 内容卡 26 / 胶囊 999。

#![allow(dead_code)] // 设计 token 成套保留，按页面接线逐项消费。

// 间距
pub const SPACE_XXS: f32 = 2.;
pub const SPACE_XS: f32 = 4.;
pub const SPACE_SM: f32 = 6.;
pub const SPACE_MD: f32 = 8.;
pub const SPACE_TEN: f32 = 10.;
pub const SPACE_LG: f32 = 12.;
pub const SPACE_XL: f32 = 16.;
pub const SPACE_XXL: f32 = 20.;
pub const SPACE_XXXL: f32 = 24.;

// 控件与行高
pub const CONTROL_HEIGHT: f32 = 32.;
pub const CONTROL_SMALL: f32 = 24.;
pub const CONTROL_MEDIUM: f32 = 28.;
pub const ROW_HEIGHT: f32 = 30.;
pub const TABLE_HEADER_HEIGHT: f32 = 34.;
pub const ROW_COMPACT: f32 = 30.;
pub const SETTINGS_ROW_HEIGHT: f32 = 68.;
pub const GROUP_HEADER_HEIGHT: f32 = 30.;
pub const QUICK_ADD_HEIGHT: f32 = 40.;
pub const CELL_PADDING: f32 = 10.;
pub const TOOLTIP_MAX_WIDTH: f32 = 420.;

// 壳层
pub const TITLE_BAR_HEIGHT: f32 = 48.;
pub const PAGE_ACTION_HEIGHT: f32 = 32.;
pub const PAGE_ACTION_GAP: f32 = 6.;
pub const NAV_WIDTH: f32 = 184.;
pub const NAV_RAIL_WIDTH: f32 = 48.;
pub const NAV_INSET: f32 = 4.;
pub const NAV_ROW_HEIGHT: f32 = 36.;
pub const NAV_SECTION_HEIGHT: f32 = 28.;
// 项目行与导航行同高（Argus 侧栏统一 36；2026-12-15 审计纠偏）。
pub const PROJECT_ROW_HEIGHT: f32 = NAV_ROW_HEIGHT;
pub const STATUS_BAR_HEIGHT: f32 = 31.;
pub const DETAILS_WIDTH: f32 = 348.;
pub const CAPTION_BUTTON_WIDTH: f32 = 46.;
// 窗控命中区占满标题栏高（hover 满高），图标居中与相邻动作钮同中线。
pub const CAPTION_BUTTON_HEIGHT: f32 = TITLE_BAR_HEIGHT;
pub const TAB_BAR_HEIGHT: f32 = 32.;
pub const TAB_BAR_GAP: f32 = 6.;

// 字号
// Apple 字阶（CJK 不低于 12）。
pub const FONT_CAPTION: f32 = 12.;
pub const FONT_TINY: f32 = 12.;
pub const FONT_XS: f32 = 13.;
pub const FONT_SM: f32 = 15.;
pub const FONT_MD: f32 = 16.;
pub const FONT_LG: f32 = 17.;
pub const FONT_XL: f32 = 20.;
pub const FONT_XXL: f32 = 22.;
pub const FONT_TITLE: f32 = 32.;
pub const FONT_METRIC: f32 = 56.;

// 字重
pub const WEIGHT_NORMAL: f32 = 400.;
pub const WEIGHT_MEDIUM: f32 = 500.;
pub const WEIGHT_SEMIBOLD: f32 = 600.;
pub const WEIGHT_BOLD: f32 = 700.;

// 图标尺寸
pub const ICON_XS: f32 = 12.;
pub const ICON_SM: f32 = 14.;
pub const ICON_MD: f32 = 16.;
pub const ICON_LG: f32 = 18.;
pub const ICON_XL: f32 = 20.;
pub const ICON_BRAND: f32 = 24.;

// 圆角
pub const RADIUS_INNER: f32 = 6.;
pub const RADIUS: f32 = 12.;
pub const RADIUS_MENU: f32 = 14.;
pub const RADIUS_CARD_INNER: f32 = 18.;
pub const RADIUS_PANEL: f32 = 20.;
pub const RADIUS_CARD: f32 = 26.;
pub const RADIUS_PILL: f32 = 999.;

// 紧凑标签 / 状态胶囊
pub const CHIP_HEIGHT: f32 = 20.;

// 侧栏自动折叠断点（与 Tauri useIsNarrow <lg=1024 同口径；手动覆盖优先）。
pub const NARROW_SIDEBAR_BREAKPOINT: f32 = 1024.;
