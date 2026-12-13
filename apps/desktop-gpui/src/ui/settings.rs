//! 设置页共享原语（A4）：分区卡标题/脚注、68px 设置行、标题列、只读信息行、
//! 分节小标题与空态行。
//!
//! 设置页各分区不再各自拼装行结构；间距/字号/分隔线口径集中在这里，
//! 后续新增设置项直接复用（与 Argus `pages/settings/cards.rs` 同语言）。

use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::tokens::{
    FONT_SM, FONT_TINY, FONT_XS, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS,
};
use super::widgets;

/// 分区卡标题字号（任务规格 18；tokens 无 18 档）。
pub(crate) const SECTION_TITLE_SIZE: f32 = 18.0;
/// 设置行高（Argus 设置卡片 68；2026-12-13 由 44 对齐）。
pub(crate) const ROW_HEIGHT: f32 = 68.0;
/// 行标题列宽。
pub(crate) const LABEL_WIDTH: f32 = 132.0;

/// 分区卡标题块：18px 标题 + 12px 说明。
pub fn card_header(p: &Palette, title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(SPACE_XL))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_LG))
        .gap(px(SPACE_XS))
        .child(
            div()
                .text_size(crate::theme::font(SECTION_TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(title),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(description),
        )
}

/// 分区卡标题块（带「未接入」状态胶囊）。
pub fn card_header_with_badge(p: &Palette, title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(SPACE_XL))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_LG))
        .gap(px(SPACE_XS))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(SECTION_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .child(widgets::pill("未接入", p.warn.opacity(0.16), p.warn)),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(description),
        )
}

/// 卡脚注：分隔线 + 11px faint 说明。
pub fn card_footer(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .border_t_1()
        .border_color(p.stroke)
        .px(px(SPACE_XL))
        .py(px(SPACE_LG))
        .text_size(crate::theme::font(FONT_TINY))
        .text_color(p.faint)
        .child(text.into())
}

/// 68px 行容器（最后一行不画分隔线）。
pub fn row_frame(p: &Palette, last: bool) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XL))
        .h(px(ROW_HEIGHT))
        .px(px(SPACE_XL));
    if !last {
        row = row.border_b_1().border_color(p.stroke);
    }
    row
}

/// 行标题列（固定 132px）。运行时文案（年份等）走 `Into<SharedString>`。
pub fn label_cell(p: &Palette, title: impl Into<SharedString>) -> Div {
    div()
        .w(px(LABEL_WIDTH))
        .flex_shrink_0()
        .text_size(crate::theme::font(FONT_SM))
        .text_color(p.ink)
        .child(title.into())
}

/// 只读信息行：左标题 + 右值（值过长省略）。
pub fn info_row(p: &Palette, title: &'static str, value: SharedString, last: bool) -> Div {
    row_frame(p, last).child(label_cell(p, title)).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .justify_end()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(p.muted)
            .truncate()
            .child(value),
    )
}

/// 分区内的行内提示（成功/失败/进度文案）。
pub fn message_line(p: &Palette, message: &str) -> Div {
    div()
        .px(px(SPACE_LG))
        .pb(px(SPACE_MD))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.muted)
        .child(message.to_string())
}

/// 分区内小节标题（如「同步历史」「远端数据桶」）。
pub fn section_subtitle(p: &Palette, text: &'static str) -> Div {
    div()
        .px(px(SPACE_XL))
        .pt(px(SPACE_MD))
        .pb(px(SPACE_SM))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.faint)
        .child(text)
}

/// 空态行：居中说明文案。
pub fn empty_row(p: &Palette, text: &str) -> Div {
    div()
        .px(px(SPACE_XL))
        .py(px(SPACE_XL * 2.))
        .flex()
        .justify_center()
        .text_size(crate::theme::font(FONT_XS))
        .text_color(p.muted)
        .child(text.to_string())
}
