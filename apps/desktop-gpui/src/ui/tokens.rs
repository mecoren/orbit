//! 设计 token：间距、控件高、行高、字号、字重、圆角、图标尺寸。
//!
//! 取值来自 Argus `resources/theme.json` 与 `src-gpui/src/frontend/{layout,tables}.rs`
//! （见 `docs/18d-argus-ui-plan.md` §2）：
//! - 间距 2/4/6/8/10/12/16/20/24；
//! - 控件高 24/28/30/32/36/48；
//! - 字号 10/11/12/13/14/15/17/20/26/34；
//! - 圆角 4/6/8/999。
//!
//! 页面/视图只从这里取数，不写字面量。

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

// 控件与行高（Arke 档）
/// 主按钮/输入框高度 32。
pub const CONTROL_HEIGHT: f32 = 32.;
/// 小按钮/工具栏控件 26。
pub const CONTROL_SMALL: f32 = 26.;
/// 中等图标钮 30。
pub const CONTROL_MEDIUM: f32 = 30.;
/// 细按钮/图标钮 24。
pub const CONTROL_XS: f32 = 24.;
/// 列表行高（标准 32）。
pub const ROW_HEIGHT: f32 = 32.;
/// 普通列表双行留白行高（标准 56，参考 Tauri 列表行 57 同档；密度档见 `theme::list_row_height`）。
pub const LIST_ROW_HEIGHT: f32 = 56.;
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

// 字号（Arke 角色字阶：说明/元信息 12 / 密集 13 / 正文 14 / 分区与对话框 15 /
// Hero 20 / 页标题 24；字号档位缩放仍经 theme::font）。
pub const FONT_CAPTION: f32 = 12.;
pub const FONT_TINY: f32 = 11.;
pub const FONT_XS: f32 = 12.;
pub const FONT_SM: f32 = 14.;
pub const FONT_MD: f32 = 15.;
pub const FONT_LG: f32 = 15.;
pub const FONT_XL: f32 = 20.;
pub const FONT_XXL: f32 = 20.;
pub const FONT_TITLE: f32 = 24.;
/// 仪表盘指标卡大数字。
pub const FONT_METRIC: f32 = 24.;

// 字重（GPUI 用 100..900 的 f32）
pub const WEIGHT_NORMAL: f32 = 400.;
pub const WEIGHT_MEDIUM: f32 = 500.;
pub const WEIGHT_SEMIBOLD: f32 = 600.;
pub const WEIGHT_BOLD: f32 = 700.;

// 图标尺寸（lucide 的 12/14/16/18/20 档）
pub const ICON_XS: f32 = 12.;
pub const ICON_SM: f32 = 14.;
pub const ICON_MD: f32 = 16.;
pub const ICON_LG: f32 = 18.;
pub const ICON_XL: f32 = 20.;
pub const ICON_BRAND: f32 = 24.;

// 圆角（Arke：小控件 4 / 控件·行·卡片 8 / 浮层 12 / 胶囊 999）
/// 控件/按钮/输入框圆角 8。
pub const RADIUS: f32 = 8.;
/// 浮层/菜单/对话框 12。
pub const RADIUS_MENU: f32 = 12.;
/// 内容卡/列表行 8。
pub const RADIUS_CARD: f32 = 8.;
/// 内嵌 tile / 图标块 8。
pub const RADIUS_TILE: f32 = 8.;
/// 标签 / 序号 / 小徽标 4。
pub const RADIUS_TAG: f32 = 4.;
/// 头像 / 图标圆角方块 8。
pub const RADIUS_ICON: f32 = 8.;
/// 小控件（≤24px）圆角 4。
pub const RADIUS_SMALL: f32 = 4.;
pub const RADIUS_PILL: f32 = 999.;
