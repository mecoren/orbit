//! 设计 token：间距、控件高、行高、字号、字重、圆角、图标尺寸。
//!
//! 取值与 `apps/desktop-gpui/src/ui/tokens.rs` / `theme.rs` 逐值一致（Arke 规范）：
//! - 间距 2/4/6/8/10/12/16/20/24；
//! - 控件高 24/26/30/32/36/48；
//! - 字号 11/12/14/15/20/24；
//! - 圆角：小控件/标签 4 / 控件·行·卡片 8 / 浮层菜单 12 / 胶囊 999。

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

// 控件与行高（Arke）
/// 主按钮/输入框高度 32。
pub const CONTROL_HEIGHT: f32 = 32.;
/// 小按钮/工具栏控件 26。
pub const CONTROL_SMALL: f32 = 26.;
/// 中等图标钮 30。
pub const CONTROL_MEDIUM: f32 = 30.;
/// 细按钮/图标钮 24。
pub const CONTROL_XS: f32 = 24.;
/// 列表行高（表格视图 / Logbook 账本；标准 32）。
pub const ROW_HEIGHT: f32 = 32.;
/// 普通列表双行留白行高（标准 56，GPUI `LIST_ROW_HEIGHT` 同值）。
pub const LIST_ROW_HEIGHT: f32 = 56.;
/// 日历议程/范围/年视图任务行高（GPUI `CALENDAR_TASK_ROW_HEIGHT` 同值）。
pub const CALENDAR_TASK_ROW_HEIGHT: f32 = 44.;
/// 表格表头高 30。
pub const TABLE_HEADER_HEIGHT: f32 = 30.;
/// 紧凑表行高。
pub const ROW_COMPACT: f32 = 24.;
/// 设置行高。
pub const SETTINGS_ROW_HEIGHT: f32 = 68.;
/// 分组标题行高。
pub const GROUP_HEADER_HEIGHT: f32 = 30.;
/// Logbook 完成日头高度：虚拟列表行高与渲染高度必须同值。
pub const LOGBOOK_DAY_HEIGHT: f32 = 34.;
/// 快速添加行高。
pub const QUICK_ADD_HEIGHT: f32 = 40.;
/// 单元格水平内边距。
pub const CELL_PADDING: f32 = 10.;
pub const TOOLTIP_MAX_WIDTH: f32 = 360.;

// 壳层
/// 标题栏高度 48。
pub const TITLE_BAR_HEIGHT: f32 = 48.;
/// 待办页工具行 44（Arke 面板工具条）。
pub const PAGE_ACTION_HEIGHT: f32 = 44.;
pub const PAGE_ACTION_GAP: f32 = 0.;
/// 侧导航默认 248 / 折叠 52 / 区间 180–420 / 内缩 8 / 步进 16。
pub const NAV_WIDTH: f32 = 248.;
pub const NAV_RAIL_WIDTH: f32 = 52.;
pub const NAV_INSET: f32 = 8.;
pub const NAV_ROW_HEIGHT: f32 = 32.;
pub const NAV_SECTION_HEIGHT: f32 = 32.;
/// 项目行与导航行同高（Arke 侧栏统一 32）。
pub const PROJECT_ROW_HEIGHT: f32 = NAV_ROW_HEIGHT;
pub const NAV_MIN_WIDTH: f32 = 180.;
pub const NAV_MAX_WIDTH: f32 = 420.;
pub const NAV_KEY_STEP: f32 = 16.;
pub const DETAILS_WIDTH: f32 = 348.;
pub const DETAILS_MIN_WIDTH: f32 = 280.;
pub const DETAILS_MAX_WIDTH: f32 = 640.;
pub const DETAILS_WINDOW_SHARE: f32 = 0.45;
pub const CONTENT_MIN_WIDTH_WITH_DETAILS: f32 = 620.;
/// 窗控按钮：Arke caption 32×32 圆角（垂直居中于 48 标题栏），间距 2、贴右 8。
pub const CAPTION_BUTTON_WIDTH: f32 = 32.;
pub const CAPTION_BUTTON_HEIGHT: f32 = 32.;
pub const CAPTION_BUTTON_GAP: f32 = 2.;
pub const CAPTION_EDGE_PADDING: f32 = 8.;
pub const TAB_BAR_HEIGHT: f32 = 44.;
pub const TAB_BAR_GAP: f32 = 0.;

// 字号（Arke 角色字阶：说明 12 / 元信息 11 / 正文 14 / 分区与对话框 15 /
// Hero 20 / 页标题 24 / 指标 24；字号档位缩放仍经 theme::font）。
pub const FONT_CAPTION: f32 = 12.;
pub const FONT_TINY: f32 = 11.;
pub const FONT_XS: f32 = 12.;
pub const FONT_SM: f32 = 14.;
pub const FONT_MD: f32 = 15.;
pub const FONT_LG: f32 = 15.;
pub const FONT_XL: f32 = 20.;
pub const FONT_XXL: f32 = 20.;
pub const FONT_TITLE: f32 = 24.;
pub const FONT_METRIC: f32 = 24.;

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
/// 内嵌标签/小控件 4。
pub const RADIUS_INNER: f32 = 4.;
/// 控件/按钮/输入框圆角 8。
pub const RADIUS: f32 = 8.;
/// 浮层/菜单/对话框 12。
pub const RADIUS_MENU: f32 = 12.;
/// 内嵌 tile / 图标块 8。
pub const RADIUS_CARD_INNER: f32 = 8.;
/// 面板 8。
pub const RADIUS_PANEL: f32 = 8.;
/// 内容卡/列表行 8。
pub const RADIUS_CARD: f32 = 8.;
pub const RADIUS_TILE: f32 = 8.;
/// 标签 / 序号 / 小徽标 4。
pub const RADIUS_TAG: f32 = 4.;
/// 头像 / 图标圆角方块 8。
pub const RADIUS_ICON: f32 = 8.;
pub const RADIUS_SMALL: f32 = 4.;
pub const RADIUS_PILL: f32 = 999.;

// 紧凑标签 / 状态胶囊
pub const CHIP_HEIGHT: f32 = 20.;

// 侧栏自动折叠断点（与 Tauri useIsNarrow <lg=1024 同口径；手动覆盖优先）。
pub const NARROW_SIDEBAR_BREAKPOINT: f32 = 1024.;
