//! 内部双色板：浅色取飞书规范，深色取 Linear 规范；主题强调色统一取 Miuix UI 蓝。
//!
//! 皮肤不再对用户暴露为可选项：渲染层只按当前明暗读取一套色板
//! （[`palette`]），布局几何与字阶由 Arke 规格的固定令牌提供，不随明暗变化。
//! 仅借鉴设计语言，不使用任何官方商标、Logo 或素材。

/// 浅色（飞书）存储 ID（仅旧配置兼容用，不再暴露给用户）。
pub const LIGHT_ID: &str = "feishu";
/// 深色（Linear）存储 ID（仅旧配置兼容用，不再暴露给用户）。
pub const DARK_ID: &str = "linear";

/// 浅色/深色内部色板 ID（兼容旧设置读取；未知值按明暗回退）。
pub fn normalize_legacy_id(id: &str) -> &'static str {
    if id.trim().eq_ignore_ascii_case(DARK_ID) {
        DARK_ID
    } else {
        LIGHT_ID
    }
}

/// 颜色值：`#RRGGBB` + 透明度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinColor {
    pub hex: u32,
    pub alpha: f32,
}

pub const fn c(hex: u32) -> SkinColor {
    SkinColor { hex, alpha: 1.0 }
}

pub const fn a(hex: u32, alpha: f32) -> SkinColor {
    SkinColor { hex, alpha }
}

/// 形状令牌。全局固定采用 Arke 规格（不随明暗切换）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeTokens {
    pub control: f32,
    pub card: f32,
    pub menu: f32,
    pub menu_item: f32,
    pub tile: f32,
    pub chip: f32,
    pub row_icon: f32,
    pub pill: f32,
    /// 按钮圆角（26–32 控件 8）。
    pub button: f32,
    pub checkbox: f32,
    pub toast: f32,
    pub segment_track: f32,
    pub segment_pill: f32,
}

/// 排版令牌。全局固定采用 Arke 规格（不随明暗切换）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypographyTokens {
    pub page_title: f32,
    pub page_title_weight: f32,
    pub detail_title: f32,
    pub detail_title_weight: f32,
    pub dialog_title: f32,
    pub dialog_title_weight: f32,
    pub empty_title: f32,
    pub empty_title_weight: f32,
    pub stat: f32,
    pub stat_weight: f32,
    pub mono: f32,
    pub line_height: f32,
    /// 列表/卡片主标题字重。
    pub heading_weight: f32,
}

/// 一套色板的完整视觉令牌（只描述颜色，不含几何）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinPalette {
    pub ink: SkinColor,
    pub muted: SkinColor,
    pub faint: SkinColor,
    pub background: SkinColor,
    pub layer: SkinColor,
    pub layer_strong: SkinColor,
    pub flyout: SkinColor,
    pub stroke: SkinColor,
    pub stroke_strong: SkinColor,
    pub control_edge: SkinColor,
    pub control: SkinColor,
    pub control_hover: SkinColor,
    pub control_checked: SkinColor,
    pub hover: SkinColor,
    pub hover_strong: SkinColor,
    pub press: SkinColor,
    pub accent: SkinColor,
    pub accent_ink: SkinColor,
    pub on_accent: SkinColor,
    pub selection: SkinColor,
    pub danger: SkinColor,
    pub on_danger: SkinColor,
    pub ok: SkinColor,
    pub warn: SkinColor,
    pub fav: SkinColor,
    pub scrim: SkinColor,
    pub scroll_thumb: SkinColor,
    pub scroll_thumb_hover: SkinColor,
    pub tip: SkinColor,
    /// 是否显示顶部晨雾光带与三色品牌签名条（Arke 平面框架恒为 false）。
    pub aura: bool,
    pub mist_from: SkinColor,
    pub mist_to: SkinColor,
    pub brand_blue: SkinColor,
    pub brand_teal: SkinColor,
    pub brand_indigo: SkinColor,
    /// 图表五色。
    pub chart: [SkinColor; 5],
    /// 优先级六档（0 无 … 5 立即处理）。
    pub priority: [SkinColor; 6],
    /// 状态三档（待办/进行中/已完成）。
    pub status: [SkinColor; 3],
    /// 看板状态三色（保留旧看板独立配色）。
    pub kanban_status: [SkinColor; 3],
    pub todo_accent: SkinColor,
    pub my_day: SkinColor,
    pub favorite: SkinColor,
    pub done: SkinColor,
    /// 快捷视图八色（顺序同 `QuickView::ALL`）。
    pub quick_view: [SkinColor; 8],
    pub calendar_weekend: SkinColor,
    pub calendar_off_day_bg: SkinColor,
    pub holiday_bg: SkinColor,
    pub workday_bg: SkinColor,
    pub calendar_badge_fg: SkinColor,
    pub calendar_spring: SkinColor,
    pub calendar_newmoon: SkinColor,
    pub calendar_today_border: SkinColor,
    pub table_fallback: SkinColor,
    pub kanban_favorite: SkinColor,
    /// 旧单层阴影强度字段（保留兼容，实际阴影由 `ui::motion` 的 Arke 层级函数生成）。
    pub shadow_card: f32,
    pub shadow_card_hover: f32,
    pub shadow_dialog: f32,
    pub shadow_dialog_soft: f32,
    pub shadow_popover: f32,
}

/// Arke 固定形状：小控件 4 / 26–32 控件·行·卡片 8 / 浮层 12 / 胶囊 999。
pub const SHAPE: ShapeTokens = ShapeTokens {
    control: 8.,
    card: 8.,
    menu: 12.,
    menu_item: 8.,
    tile: 8.,
    chip: 4.,
    row_icon: 8.,
    pill: 999.,
    button: 8.,
    checkbox: 4.,
    toast: 12.,
    segment_track: 8.,
    segment_pill: 6.,
};

/// Arke 固定字阶：页标题 24·600、详情/对话框 15·600、正文 14、等宽 12。
pub const TYPOGRAPHY: TypographyTokens = TypographyTokens {
    page_title: 24.,
    page_title_weight: 600.,
    detail_title: 15.,
    detail_title_weight: 600.,
    dialog_title: 15.,
    dialog_title_weight: 600.,
    empty_title: 15.,
    empty_title_weight: 600.,
    stat: 24.,
    stat_weight: 600.,
    mono: 12.,
    line_height: 1.6,
    heading_weight: 600.,
};

// ───────────────────────────── 深色：Linear ─────────────────────────────

const LINEAR_DARK: SkinPalette = SkinPalette {
    // 暖黑画布 / 面板 / 选中态
    ink: c(0xEDEDEF),
    muted: c(0xA0A0A8),
    faint: c(0x75757D),
    background: c(0x0E0E10),
    layer: c(0x161618),
    layer_strong: c(0x1D1D20),
    flyout: c(0x1D1D20),
    stroke: a(0xFFFFFF, 0.07),
    stroke_strong: a(0xFFFFFF, 0.14),
    control_edge: a(0xFFFFFF, 0.075),
    control: a(0xFFFFFF, 0.06),
    control_hover: a(0xFFFFFF, 0.10),
    control_checked: a(0x277AF7, 0.18),
    hover: a(0xFFFFFF, 0.045),
    hover_strong: a(0xFFFFFF, 0.075),
    press: a(0xFFFFFF, 0.09),
    accent: c(0x277AF7),
    accent_ink: c(0x5DAAFF),
    on_accent: c(0xFFFFFF),
    selection: c(0x5DAAFF),
    danger: c(0xF2784B),
    on_danger: c(0xFFFFFF),
    ok: c(0x4CB782),
    warn: c(0xF0BF4C),
    fav: c(0xF0BF4C),
    scrim: a(0x000000, 0.60),
    scroll_thumb: a(0xFFFFFF, 0.10),
    scroll_thumb_hover: a(0xFFFFFF, 0.18),
    tip: c(0x1D1D20),
    aura: false,
    mist_from: c(0x0E0E10),
    mist_to: c(0x0E0E10),
    brand_blue: c(0x5E6AD2),
    brand_teal: c(0x4CB782),
    brand_indigo: c(0x8F98F5),
    chart: [
        c(0x277AF7),
        c(0x5DAAFF),
        c(0x4CB782),
        c(0xF0BF4C),
        c(0xF2784B),
    ],
    priority: [
        c(0x2A2A30),
        c(0x75757D),
        c(0x5DAAFF),
        c(0xF0BF4C),
        c(0xF2784B),
        c(0xD6503A),
    ],
    status: [c(0x75757D), c(0xF0BF4C), c(0x4CB782)],
    kanban_status: [c(0x75757D), c(0xF0BF4C), c(0x4CB782)],
    todo_accent: c(0x277AF7),
    my_day: c(0xF0BF4C),
    favorite: c(0xF0BF4C),
    done: c(0x4CB782),
    quick_view: [
        c(0xF0BF4C),
        c(0x277AF7),
        c(0xA0A0A8),
        c(0x4CB782),
        c(0x277AF7),
        c(0x5DAAFF),
        c(0x75757D),
        c(0xF0BF4C),
    ],
    calendar_weekend: c(0xA0A0A8),
    calendar_off_day_bg: a(0x5E6AD2, 0.10),
    holiday_bg: c(0x5E6AD2),
    workday_bg: c(0xF2784B),
    calendar_badge_fg: c(0xFFFFFF),
    calendar_spring: c(0xF2784B),
    calendar_newmoon: c(0x8F98F5),
    calendar_today_border: a(0xFFFFFF, 0.25),
    table_fallback: c(0x75757D),
    kanban_favorite: c(0xF0BF4C),
    shadow_card: 0.,
    shadow_card_hover: 0.,
    shadow_dialog: 0.55,
    shadow_dialog_soft: 0.25,
    shadow_popover: 0.40,
};

// ───────────────────────────── 浅色：飞书 ─────────────────────────────

const FEISHU_LIGHT: SkinPalette = SkinPalette {
    ink: c(0x1f2329),
    muted: c(0x646a73),
    faint: c(0x8f959e),
    background: c(0xf5f6f7),
    layer: c(0xffffff),
    layer_strong: c(0xffffff),
    flyout: c(0xffffff),
    stroke: c(0xdee0e3),
    stroke_strong: c(0xc2c7cf),
    control_edge: c(0xc2c7cf),
    control: c(0xffffff),
    control_hover: c(0xf7f8fa),
    control_checked: c(0xEAF2FF),
    hover: a(0x1f2329, 0.04),
    hover_strong: a(0x1f2329, 0.07),
    press: a(0x1f2329, 0.09),
    accent: c(0x3482FF),
    accent_ink: c(0x3482FF),
    on_accent: c(0xffffff),
    selection: c(0x3482FF),
    danger: c(0xd93025),
    on_danger: c(0xffffff),
    ok: c(0x00a28e),
    warn: c(0xde7802),
    fav: c(0xde7802),
    scrim: a(0x1f2329, 0.32),
    scroll_thumb: a(0x1f2329, 0.20),
    scroll_thumb_hover: a(0x1f2329, 0.34),
    tip: a(0x1f2329, 0.94),
    aura: false,
    mist_from: c(0xf5f6f7),
    mist_to: c(0xf5f6f7),
    brand_blue: c(0x3370ff),
    brand_teal: c(0x00d6b9),
    brand_indigo: c(0x133c9a),
    chart: [
        c(0x3482FF),
        c(0x00a28e),
        c(0x133c9a),
        c(0x7f3bf5),
        c(0xde7802),
    ],
    priority: [
        c(0xDEE0E3),
        c(0x8F959E),
        c(0x3482FF),
        c(0x7F3BF5),
        c(0xDE7802),
        c(0xD93025),
    ],
    status: [c(0x3482FF), c(0xDE7802), c(0x00A28E)],
    kanban_status: [c(0x6B7280), c(0x63636A), c(0x22C55E)],
    todo_accent: c(0x3482FF),
    my_day: c(0xDE7802),
    favorite: c(0xFACC15),
    done: c(0x22C55E),
    quick_view: [
        c(0xDE7802),
        c(0x3482FF),
        c(0x8F959E),
        c(0x00A28E),
        c(0x3482FF),
        c(0x7F3BF5),
        c(0x00D6B9),
        c(0xDE7802),
    ],
    calendar_weekend: c(0x0284c7),
    calendar_off_day_bg: a(0x4c7df0, 0.10),
    holiday_bg: c(0x4c7df0),
    workday_bg: c(0xff7043),
    calendar_badge_fg: c(0xffffff),
    calendar_spring: c(0xf43f5e),
    calendar_newmoon: c(0x0ea5e9),
    calendar_today_border: a(0xffffff, 0.45),
    table_fallback: c(0x8E92A0),
    kanban_favorite: c(0xf5b83d),
    shadow_card: 0.06,
    shadow_card_hover: 0.10,
    shadow_dialog: 0.10,
    shadow_dialog_soft: 0.05,
    shadow_popover: 0.,
};

/// 当前明暗对应的内部色板：浅色 = 飞书，深色 = Linear。
pub fn palette(dark: bool) -> &'static SkinPalette {
    if dark { &LINEAR_DARK } else { &FEISHU_LIGHT }
}

/// 固定形状令牌（Arke 规格，不随明暗变化）。
pub fn shape() -> ShapeTokens {
    SHAPE
}

/// 固定排版令牌（Arke 规格，不随明暗变化）。
pub fn typography() -> TypographyTokens {
    TYPOGRAPHY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_palette_is_feishu() {
        let p = palette(false);
        assert_eq!(p.background.hex, 0xf5f6f7);
        assert_eq!(p.layer.hex, 0xffffff);
        assert_eq!(p.stroke.hex, 0xdee0e3);
        assert_eq!(p.ink.hex, 0x1f2329);
        assert_eq!(p.accent.hex, 0x3482FF);
        assert_eq!(p.danger.hex, 0xd93025);
        assert!(!p.aura);
    }

    #[test]
    fn dark_palette_is_linear() {
        let p = palette(true);
        assert_eq!(p.background.hex, 0x0E0E10);
        assert_eq!(p.layer.hex, 0x161618);
        assert_eq!(p.layer_strong.hex, 0x1D1D20);
        assert_eq!(p.ink.hex, 0xEDEDEF);
        assert_eq!(p.muted.hex, 0xA0A0A8);
        assert_eq!(p.faint.hex, 0x75757D);
        assert_eq!(p.accent.hex, 0x277AF7);
        assert_eq!(p.accent_ink.hex, 0x5DAAFF);
        assert_eq!(p.danger.hex, 0xF2784B);
        assert_eq!(p.warn.hex, 0xF0BF4C);
        assert_eq!(p.ok.hex, 0x4CB782);
        assert!((p.stroke.alpha - 0.07).abs() < 0.001);
        assert!(!p.aura);
    }

    #[test]
    fn shape_and_typography_are_fixed_arke_specs() {
        let shape = shape();
        assert_eq!((shape.chip, shape.menu_item, shape.card), (4., 8., 8.));
        assert_eq!(
            (shape.menu, shape.segment_track, shape.segment_pill),
            (12., 8., 6.)
        );
        let ty = typography();
        assert_eq!((ty.page_title, ty.page_title_weight), (24., 600.));
        assert_eq!((ty.detail_title, ty.detail_title_weight), (15., 600.));
        assert_eq!((ty.stat, ty.mono), (24., 12.));
    }
}
