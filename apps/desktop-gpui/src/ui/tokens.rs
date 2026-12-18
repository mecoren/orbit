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

// 控件与行高
/// 主按钮/输入框高度（Argus 32）。
pub const CONTROL_HEIGHT: f32 = 32.;
/// 小控件（图标钮/复制钮/标签）高度（Argus 24）。
pub const CONTROL_SMALL: f32 = 24.;
/// 中等图标钮 28（标题栏/页签右侧）。
pub const CONTROL_MEDIUM: f32 = 28.;
/// 表格行高（任务表 36；Argus 进程表 36 的观感档）。
pub const ROW_HEIGHT: f32 = 30.;
/// 表格表头高。
pub const TABLE_HEADER_HEIGHT: f32 = 34.;
/// 紧凑表行高（回收站/设置列表）。
pub const ROW_COMPACT: f32 = 30.;
/// 设置行高（Argus 设置页 68）。
pub const SETTINGS_ROW_HEIGHT: f32 = 68.;
/// 分组标题行高。
pub const GROUP_HEADER_HEIGHT: f32 = 30.;
/// Logbook 完成日头高度：虚拟列表行高与渲染高度必须同值（曾 30 vs 34 漂移）。
pub const LOGBOOK_DAY_HEIGHT: f32 = 34.;
/// 快速添加行高。
pub const QUICK_ADD_HEIGHT: f32 = 40.;
/// 单元格水平内边距。
pub const CELL_PADDING: f32 = 10.;
pub const TOOLTIP_MAX_WIDTH: f32 = 280.;

// 字号
// Apple 字阶（CJK 不低于 12）：注 12 / 正文 15 / 卡片题 17 / 分区头 22 / 大标题 32 / hero 56。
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

// 圆角（与 theme::RADIUS_* 同值；页面优先用这些语义名）
/// 控件圆角 4：Argus `.btn` / 输入框 / 菜单行 / 分段选项都显式取 4。
pub const RADIUS: f32 = 12.;
/// 浮层/菜单行 14。
pub const RADIUS_MENU: f32 = 14.;
/// 内容卡 26（同心圆角：内嵌 tile 12 / 图标井 10）。
pub const RADIUS_CARD: f32 = 26.;
pub const RADIUS_PILL: f32 = 999.;
