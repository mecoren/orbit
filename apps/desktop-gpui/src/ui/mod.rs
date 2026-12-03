//! UI 原语层入口：视图只从这里取 token / 动效 / 控件 / 壳层片段。
//!
//! 与 omnipass 的 `ui/` 同口径：
//! - [`tokens`] 尺寸与字号；
//! - [`motion`] 时长/缓动/遮罩；
//! - [`widgets`] 按钮/图标钮/胶囊/勾选框/卡片等基础控件；
//! - [`shell`] 窗口按钮、页签、导航行、状态栏片段。

pub mod motion;
pub mod shell;
pub mod tokens;
pub mod widgets;
