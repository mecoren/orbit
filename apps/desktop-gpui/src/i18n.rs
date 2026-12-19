//! 国际化占位：M0 先用中文原文（与 React 版一致）。
//!
//! 后续按 omnipass 的做法从 `apps/desktop-tauri/src/lib/i18n.ts` 的 EN_DICT
//! 生成 `i18n_data.rs`，键 = 中文原文，`tr(key)` 查表；M0 不引入英文。

pub fn window_title() -> &'static str {
    "循迹"
}

pub fn app_name() -> &'static str {
    "循迹"
}
