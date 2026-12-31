//! UI 原语层入口：视图只从这里取 token / 动效 / 控件 / 壳层片段。
//!
//! 与 omnipass 的 `ui/` 同口径：
//! - [`tokens`] 尺寸与字号；
//! - [`motion`] 时长/缓动/遮罩；
//! - [`widgets`] 按钮/图标钮/胶囊/勾选框/卡片等基础控件；
//! - [`field`] 输入框承载与焦点环；
//! - [`segmented`] Argus 分段控件（滑动胶囊）；
//! - [`menu`] Argus 规格弹出菜单（根级 MenuHost）；
//! - [`scrim`] 对话框共享遮罩（167ms 双向/反向续播/合成层）；
//! - [`presence`] 对话框出入场姿态（96%↔100%、关闭从当前姿态继续）；
//! - [`toggle`] 40×20 开关；
//! - [`tooltip`] 12px 系统提示浮层；
//! - [`scrollbar`] Argus 自绘滚动条（10px 槽 / 4px 拇指 / 轨道按压连翻）；
//! - [`shell`] 窗口按钮、页签、导航行、状态栏片段；
//! - [`skeleton`] 加载骨架（呼吸脉动块 + 读屏「加载中」）；
//! - [`splitter`] 分隔条调宽（全局指针跟踪面 + 拖拽预览线）。

pub mod field;
pub mod flip;
pub mod icon_motion;
pub mod menu;
pub mod modal;
pub mod motion;
pub mod presence;
pub mod scrim;
pub mod scrollbar;
pub mod segmented;
pub mod select;
pub mod settings;
pub mod shell;
pub mod skeleton;
pub mod smooth_scroll;
pub mod spinner;
pub mod splitter;
pub mod toast;
pub mod toggle;
pub mod tokens;
pub mod tooltip;
pub mod wheel;
pub mod widgets;
