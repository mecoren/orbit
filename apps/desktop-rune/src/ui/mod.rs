//! UI 原语层：页面只从这里取控件样式与几何。
//!
//! 与 `apps/desktop-gpui/src/ui/` 同构：`tokens`（数值）、`icons`（lucide 子集）、
//! `widgets`（按钮/行/胶囊/卡片）、`shell`（标题栏/侧栏/状态栏）。

pub mod fold;
pub mod icons;
pub mod settings;
pub mod tokens;
pub mod widgets;
