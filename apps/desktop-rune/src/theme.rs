//! Orbit 主题：Argus 设计令牌的 Rune 移植。
//!
//! 口径与 `apps/desktop-gpui/src/theme.rs` 一致（视觉基线 = Argus `theme.json`）：
//! - 颜色只从 [`Palette`] 取，页面不写裸 hex；
//! - 选中底走 `accent_soft()`，半透明面叠在卡片上的不透明等效色走 `on_card()`；
//! - 圆角只用 4/6/8/999（`ui::tokens`），控件高 24/28/30/32，行高 30/36。
//!
//! Rune 的 `Color` 是**线性 sRGB + 直通 alpha**，而 Argus 令牌是 sRGB 8-bit；
//! [`rgb`]/[`rgba`] 在入口做一次 sRGB→linear 解码，动画/混合在 Rune 侧保持线性。

#![allow(dead_code)] // 设计系统表面按页面接线逐项消费。

use rune::{Color, TextStyle};

/// sRGB 8-bit 通道 → 线性 sRGB（IEC 61966-2-1）。
pub fn srgb_decode(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn channel(hex: u32, shift: u32) -> f32 {
    ((hex >> shift) & 0xff) as f32 / 255.0
}

/// `0xRRGGBB` → 不透明线性色。
pub fn rgb(hex: u32) -> Color {
    Color {
        r: srgb_decode(channel(hex, 16)),
        g: srgb_decode(channel(hex, 8)),
        b: srgb_decode(channel(hex, 0)),
        a: 1.0,
    }
}

/// `0xRRGGBB` + 直通 alpha（0..1）。
pub fn rgba(hex: u32, a: f32) -> Color {
    Color { a, ..rgb(hex) }
}

/// 两色按 `t` 在**线性**空间插值（`t = 0` 取 `a`，`t = 1` 取 `b`）。
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Argus `brighter`：HSL 亮度 × `factor`（保持色相/饱和）。
///
/// 与 `mix(accent, WHITE, 0.08)` 的差别：后者在线性通道插值会把蓝洗成灰蓝，
/// 主按钮 hover 时红通道从 0 跳到 80；Argus 是同一蓝相提亮。
pub fn brighter(color: Color, factor: f32) -> Color {
    let (h, s, l) = rgb_to_hsl(color.r, color.g, color.b);
    let (r, g, b) = hsl_to_rgb(h, s, (l * factor).clamp(0.0, 1.0));
    Color {
        r,
        g,
        b,
        a: color.a,
    }
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (hue(h + 1.0 / 3.0), hue(h), hue(h - 1.0 / 3.0))
}

/// 把半透明 `top` 叠到不透明 `base` 上，返回不透明等效色（与 CSS `over` 同义）。
pub fn over(base: Color, top: Color) -> Color {
    let a = top.a.clamp(0.0, 1.0);
    Color {
        r: base.r * (1.0 - a) + top.r * a,
        g: base.g * (1.0 - a) + top.g * a,
        b: base.b * (1.0 - a) + top.b * a,
        a: 1.0,
    }
}

/// 带 alpha 的「top 叠在 base 上」合成（Mica 半透明卡片用；`over` 只出不透明色）。
pub fn composite(base: Color, top: Color) -> Color {
    let a = top.a.clamp(0.0, 1.0);
    let out_a = a + base.a * (1.0 - a);
    if out_a <= 0.0 {
        return Color { a: 0.0, ..top };
    }
    Color {
        r: (top.r * a + base.r * base.a * (1.0 - a)) / out_a,
        g: (top.g * a + base.g * base.a * (1.0 - a)) / out_a,
        b: (top.b * a + base.b * base.a * (1.0 - a)) / out_a,
        a: out_a,
    }
}

/// Argus `remainder(under, over)`：在 `under` 之上再叠一层、合成 `over` 的余量色。
/// 两者同色不同强度（描边都是白/黑）；`control_edge` 由此保持 alpha≈0.05，
/// 而不是用 `over` 合成出不透明的纯白/纯黑细线。
pub fn remainder(under: Color, over: Color) -> Color {
    let a = 1.0 - (1.0 - over.a.clamp(0.0, 1.0)) / (1.0 - under.a.clamp(0.0, 0.999));
    Color {
        a: a.clamp(0.0, 1.0),
        ..over
    }
}

// ── 字体 ─────────────────────────────────────────────────────────────────────

/// Windows 正文字体族（含中文回退），与 GPUI 壳同口径。
pub const FAMILY_UI: &str = "Segoe UI Variable Text, Microsoft YaHei UI, Segoe UI";
/// 等宽字体族（编号/时间/指标）。
pub const FAMILY_MONO: &str = "Cascadia Mono, Consolas, Microsoft YaHei UI";

// ── 字号 / 字重档（设置页「外观」；与 Tauri `lib/theme.ts` 同口径）──────────────

/// 字号五档缩放（0=小 … 4=超大；默认 1=标准）。
pub const FONT_SIZE_SCALES: [f32; 5] = [0.875, 1.0, 1.125, 1.25, 1.375];
/// 字号档位文案（设置页与测试共用）。
pub const FONT_SIZE_LABELS: [&str; 5] = ["小", "标准", "大", "特大", "超大"];
/// 字重五档（0=细 … 4=粗体；默认 1=常规）。
pub const FONT_WEIGHT_VALUES: [f32; 5] = [300.0, 400.0, 500.0, 600.0, 700.0];
/// 字重档位文案。
pub const FONT_WEIGHT_LABELS: [&str; 5] = ["细", "常规", "中等", "半粗", "粗体"];

static FONT_SCALE_BITS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x3f80_0000); // 1.0f32
static FONT_WEIGHT_LEVEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

pub fn set_font_scale(scale: f32) {
    let scale = if scale.is_finite() {
        scale.clamp(FONT_SIZE_SCALES[0], FONT_SIZE_SCALES[4])
    } else {
        1.0
    };
    FONT_SCALE_BITS.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn font_scale() -> f32 {
    f32::from_bits(FONT_SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// 字重档位（0..=4）；越界夹到 0..=4。
pub fn set_font_weight_level(level: u32) {
    FONT_WEIGHT_LEVEL.store(level.min(4), std::sync::atomic::Ordering::Relaxed);
}

pub fn font_weight_level() -> u32 {
    FONT_WEIGHT_LEVEL.load(std::sync::atomic::Ordering::Relaxed)
}

/// 当前档位对应的裸文字字重（与 Tauri `<html>` 内联 font-weight 同语义）。
pub fn body_weight() -> f32 {
    FONT_WEIGHT_VALUES[font_weight_level() as usize]
}

/// 按当前全局档位缩放文本样式（字号/行高乘倍率；**仅常规字重**跟随字重档，
/// MEDIUM/SEMIBOLD 等显式字重保持绝对值，与 CSS 显式 `font-weight` 覆盖根值一致）。
pub fn style(base: TextStyle) -> TextStyle {
    scaled(base, font_scale(), body_weight())
}

/// Display 字族样式（Argus `display_font()`：Segoe UI Variable Display）：
/// 用于对话框标题等展示型文案；字体缺失时 Rune 自动回落 sans 槽。
pub fn display_style(base: TextStyle) -> TextStyle {
    style(base).family(rune::Family::Named("Segoe UI Variable Display"))
}

/// `style` 的纯函数内核（测试注入固定档位，不碰全局原子量）。
pub fn scaled(base: TextStyle, scale: f32, level_weight: f32) -> TextStyle {
    let scale = if scale.is_finite() {
        scale.max(0.1)
    } else {
        1.0
    };
    let is_default_weight = (base.weight - WEIGHT_NORMAL).abs() < 0.5;
    TextStyle {
        size: base.size * scale,
        weight: if is_default_weight {
            level_weight
        } else {
            base.weight
        },
        line_height: if base.line_height > 0.0 {
            base.line_height * scale
        } else {
            0.0
        },
        tracking: base.tracking * scale,
        ..base
    }
}

// 字号档（与 ui/tokens 同值，独立成常量便于 TextStyle 组合）。
pub const FONT_CAPTION: f32 = 10.0;
pub const FONT_TINY: f32 = 11.0;
pub const FONT_XS: f32 = 12.0;
pub const FONT_SM: f32 = 13.0;
pub const FONT_MD: f32 = 14.0;
pub const FONT_LG: f32 = 15.0;
pub const FONT_XL: f32 = 17.0;
pub const FONT_XXL: f32 = 20.0;
pub const FONT_TITLE: f32 = 26.0;
pub const FONT_METRIC: f32 = 34.0;

pub const WEIGHT_NORMAL: f32 = 400.0;
pub const WEIGHT_MEDIUM: f32 = 500.0;
pub const WEIGHT_SEMIBOLD: f32 = 600.0;
pub const WEIGHT_BOLD: f32 = 700.0;

/// 正文行高倍率（Argus 1.4）。
pub const LINE_HEIGHT: f32 = 1.4;

/// 常用文本样式（行高 = 字号 × 1.4，与 GPUI 根 `line_height(1.4)` 等价）。
pub const TEXT_UI: TextStyle = TextStyle::new(FONT_SM, WEIGHT_NORMAL).lh(18.2);
pub const TEXT_UI_MEDIUM: TextStyle = TextStyle::new(FONT_SM, WEIGHT_MEDIUM).lh(18.2);
pub const TEXT_UI_SEMIBOLD: TextStyle = TextStyle::new(FONT_SM, WEIGHT_SEMIBOLD).lh(18.2);
/// 常规 14px（标题栏品牌等 Argus 400 档）。
pub const TEXT_14: TextStyle = TextStyle::new(FONT_MD, WEIGHT_NORMAL).lh(19.6);
pub const TEXT_14_MEDIUM: TextStyle = TextStyle::new(FONT_MD, WEIGHT_MEDIUM).lh(19.6);
pub const TEXT_14_SEMIBOLD: TextStyle = TextStyle::new(FONT_MD, WEIGHT_SEMIBOLD).lh(19.6);
pub const TEXT_XS: TextStyle = TextStyle::new(FONT_XS, WEIGHT_NORMAL).lh(16.8);
pub const TEXT_SMALL: TextStyle = TextStyle::new(FONT_XS, WEIGHT_NORMAL).lh(16.8);
pub const TEXT_SMALL_MEDIUM: TextStyle = TextStyle::new(FONT_XS, WEIGHT_MEDIUM).lh(16.8);
pub const TEXT_CAPTION: TextStyle = TextStyle::new(FONT_TINY, WEIGHT_NORMAL).lh(15.4);
pub const TEXT_CAPTION_MEDIUM: TextStyle = TextStyle::new(FONT_TINY, WEIGHT_MEDIUM).lh(15.4);
/// 轻量 11px（标题栏搜索快捷键提示，Argus hint 档）。
pub const TEXT_TINY: TextStyle = TextStyle::new(FONT_TINY, WEIGHT_NORMAL).lh(15.4);
pub const TEXT_MICRO: TextStyle = TextStyle::new(FONT_CAPTION, WEIGHT_NORMAL).lh(14.0);
pub const TEXT_TITLE: TextStyle = TextStyle::new(FONT_XXL, WEIGHT_SEMIBOLD).lh(28.0);
pub const TEXT_20_SEMIBOLD: TextStyle = TextStyle::new(FONT_XXL, WEIGHT_SEMIBOLD).lh(28.0);

/// 设置分区卡标题（Argus/GPUI `SECTION_TITLE_SIZE` = 18；tokens 无 18 档）。
pub const TEXT_18_SEMIBOLD: TextStyle = TextStyle::new(18.0, WEIGHT_SEMIBOLD).lh(25.2);
/// 对话框标题（Argus `.dialog-title`：20px / 500 / 行高 1.4）。
pub const TEXT_20_MEDIUM: TextStyle = TextStyle::new(FONT_XXL, WEIGHT_MEDIUM).lh(28.0);
pub const TEXT_MD_SEMIBOLD: TextStyle = TextStyle::new(FONT_MD, WEIGHT_SEMIBOLD).lh(19.6);
pub const TEXT_DETAIL_TITLE: TextStyle = TextStyle::new(FONT_LG, WEIGHT_SEMIBOLD).lh(19.0);
pub const TEXT_METRIC: TextStyle = TextStyle::new(FONT_METRIC, WEIGHT_SEMIBOLD).lh(38.0);
pub const TEXT_MONO: TextStyle = TextStyle::new(FONT_XS, WEIGHT_NORMAL).lh(16.8);

// ── 调色板 ───────────────────────────────────────────────────────────────────

/// 颜色令牌。亮/暗两套逐字取自 GPUI `theme.rs`（源 = Argus `theme.json`）。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub ink: Color,
    pub muted: Color,
    pub faint: Color,
    pub background: Color,
    /// 卡片/表格/详情面板的半透明底（叠在 Mica 上）。
    pub layer: Color,
    pub layer_strong: Color,
    /// 浮层面（菜单/对话框/命令面板），**不透明**。
    pub flyout: Color,
    pub stroke: Color,
    pub stroke_strong: Color,
    /// 控件底边：`stroke` 叠在 `stroke_strong` 上的不透明等效色。
    pub control_edge: Color,
    pub control: Color,
    pub control_hover: Color,
    pub control_checked: Color,
    pub hover: Color,
    pub hover_strong: Color,
    pub press: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub selection: Color,
    pub danger: Color,
    pub on_danger: Color,
    pub ok: Color,
    pub warn: Color,
    pub fav: Color,
    pub scrim: Color,
    pub scroll_thumb: Color,
    pub scroll_thumb_hover: Color,
    pub tip: Color,
    pub dark: bool,
    /// Mica 背景档：窗口底透明、卡片走半透明 `layer`（叠在 DWM 材质上）。
    pub backdrop: bool,
}

impl Palette {
    pub fn of(dark: bool) -> Self {
        if dark {
            Self {
                ink: rgb(0xf1f2f6),
                muted: rgb(0xa9adbb),
                faint: rgb(0x6f7384),
                background: rgb(0x202020),
                layer: rgba(0xffffff, 0.035),
                layer_strong: rgba(0xffffff, 0.06),
                flyout: over(rgb(0x202020), rgba(0x282930, 0.92)),
                stroke: rgba(0xffffff, 0.07),
                stroke_strong: rgba(0xffffff, 0.12),
                control_edge: remainder(rgba(0xffffff, 0.07), rgba(0xffffff, 0.12)),
                control: rgba(0xffffff, 0.06),
                control_hover: rgba(0xffffff, 0.085),
                control_checked: rgba(0xffffff, 0.12),
                hover: rgba(0xffffff, 0.045),
                hover_strong: rgba(0xffffff, 0.08),
                press: rgba(0xffffff, 0.03),
                accent: rgb(0x4cc2ff),
                on_accent: rgb(0x00213b),
                selection: rgb(0x55a0fc),
                danger: rgb(0xff6a5c),
                on_danger: rgb(0x2a0400),
                ok: rgb(0x4fd18b),
                warn: rgb(0xf4b446),
                fav: rgb(0xf5b83d),
                scrim: rgba(0x000000, 0.45),
                scroll_thumb: rgba(0xffffff, 0.20),
                scroll_thumb_hover: rgba(0xffffff, 0.34),
                tip: rgba(0x2c2d34, 0.96),
                dark,
                backdrop: false,
            }
        } else {
            Self {
                ink: rgb(0x1b1c22),
                muted: rgb(0x5b5f6d),
                faint: rgb(0x8e92a0),
                background: rgb(0xf3f3f3),
                layer: rgba(0xffffff, 0.5),
                layer_strong: rgba(0xffffff, 0.78),
                flyout: over(rgb(0xf3f3f3), rgba(0xfafafc, 0.9)),
                stroke: rgba(0x000000, 0.075),
                stroke_strong: rgba(0x000000, 0.14),
                control_edge: remainder(rgba(0x000000, 0.075), rgba(0x000000, 0.14)),
                control: rgba(0xffffff, 0.72),
                control_hover: rgba(0xfafafa, 0.55),
                control_checked: rgb(0xffffff),
                hover: rgba(0x000000, 0.04),
                hover_strong: rgba(0x000000, 0.06),
                press: rgba(0x000000, 0.07),
                accent: rgb(0x0067c0),
                on_accent: rgb(0xffffff),
                selection: rgb(0x1d4ed8),
                danger: rgb(0xc42b1c),
                on_danger: rgb(0xffffff),
                ok: rgb(0x1f9d55),
                warn: rgb(0xc27a00),
                fav: rgb(0xb07a2e),
                scrim: rgba(0x000000, 0.28),
                scroll_thumb: rgba(0x000000, 0.22),
                scroll_thumb_hover: rgba(0x000000, 0.38),
                tip: rgba(0xfcfcfd, 0.96),
                dark,
                backdrop: false,
            }
        }
    }

    /// 强调色底（Argus `table_active = primary.opacity(.15)`）。
    pub fn accent_soft(&self) -> Color {
        Color {
            a: 0.15,
            ..self.accent
        }
    }

    /// 自定义主题强调色覆盖：accent/selection/on_accent 三者同源重算，
    /// 其余层级色仍取 Argus 亮暗基线（R13 自定义主题）。
    pub fn with_accent(mut self, accent: Option<u32>) -> Self {
        if let Some(hex) = accent {
            self.accent = rgb(hex);
            self.selection = rgb(hex);
            let luminance = 0.2126 * srgb_decode(channel(hex, 16))
                + 0.7152 * srgb_decode(channel(hex, 8))
                + 0.0722 * srgb_decode(channel(hex, 0));
            self.on_accent = if luminance > 0.45 {
                rgb(0x1b1c22)
            } else {
                rgb(0xffffff)
            };
        }
        self
    }

    /// 控件面上的强调选中底：`mix(control, accent, .15)`。
    pub fn accent_on_control(&self) -> Color {
        mix(self.control, self.accent, 0.15)
    }

    /// 搜索命中块：亮色更淡、暗色更亮。
    pub fn highlight(&self) -> Color {
        Color {
            a: if self.dark { 0.40 } else { 77.0 / 255.0 },
            ..self.accent
        }
    }

    /// Mica 档：窗口底转透明，卡片改走半透明 `layer`（叠在 DWM 材质上）。
    pub fn with_backdrop(mut self) -> Self {
        self.background = Color {
            a: 0.0,
            ..self.background
        };
        self.backdrop = true;
        self
    }

    /// 卡片面：不透明档 = `background` 叠 `layer`；Mica 档 = `layer` 原样
    /// （保留 alpha 让 DWM 材质透出来）。
    pub fn card(&self) -> Color {
        if self.backdrop {
            self.layer
        } else {
            over(self.background, self.layer)
        }
    }

    /// 半透明 token 叠在卡片面上的等效色（含 alpha 合成，Mica 档同样成立）。
    pub fn on_card(&self, token: Color) -> Color {
        if self.backdrop {
            composite(self.card(), token)
        } else {
            over(self.card(), token)
        }
    }

    /// 优先级六档（1 灰 / 2 蓝 / 3 橙 / 4 红 / 5 深红 / 0 无）。
    pub fn priority(&self, level: i32) -> Color {
        match level {
            1 => rgb(0x6b7280),
            2 => rgb(0x3b82f6),
            3 => rgb(0xf59e0b),
            4 => rgb(0xef4444),
            5 => rgb(0xdc2626),
            _ => {
                if self.dark {
                    rgb(0x4b5563)
                } else {
                    rgb(0xd1d5db)
                }
            }
        }
    }

    /// 图表五色（暗/亮两套）。
    pub fn chart(&self, i: usize) -> Color {
        let hex = if self.dark {
            [0x46cff4, 0x9b8cff, 0xf4b446, 0x4fd18b, 0xff7aa8][i % 5]
        } else {
            [0x0a8bbd, 0x6a52ec, 0xc27a00, 0x1f9d55, 0xd6336c][i % 5]
        };
        rgb(hex)
    }
}

// ── Rune Kit 适配 ────────────────────────────────────────────────────────────

/// 用 Orbit/Argus 令牌覆盖 `Kit::neutral` 的语义色，供 rune-kit 输入框/浮层使用。
///
/// 只覆写组件真正读取的字段；`Kit` 的阴影/动效沿用 Rune 的解析弹簧（R9）。
/// `#RRGGBB` / `RRGGBB` → `0xRRGGBB`（自定义主题配色解析）。
pub fn parse_hex_u32(hex: &str) -> Option<u32> {
    let raw = hex.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return None;
    }
    u32::from_str_radix(raw, 16).ok()
}

pub fn build_kit(dark: bool, accent: Option<u32>) -> rune_kit::Kit {
    let p = Palette::of(dark).with_accent(accent);
    let mut k = rune_kit::Kit::neutral(dark);
    let card = p.card();
    k.c.page = p.background;
    k.c.bg_base = card;
    k.c.bg_deep = p.background;
    k.c.layer_01 = card;
    k.c.layer_02 = p.control;
    k.c.layer_03 = p.control_hover;
    k.c.layer_04 = p.hover_strong;
    k.c.bg_inverse = p.ink;
    k.c.bg_contrast = p.ink;
    k.c.bg_button_neutral = p.control_hover;
    k.c.bg_icon_button_contrast = p.ink;
    k.c.bg_accent = p.accent;
    k.c.submit_fg = p.on_accent;
    k.c.text_base = p.ink;
    k.c.text_muted = p.muted;
    k.c.text_faint = p.faint;
    k.c.text_inverse = p.background;
    k.c.text_contrast = p.on_accent;
    k.c.text_accent = p.accent;
    k.c.icon_base = p.ink;
    k.c.icon_muted = p.muted;
    k.c.icon_faint = p.faint;
    k.c.icon_inverse = p.background;
    k.c.icon_contrast = p.on_accent;
    k.c.icon_accent = p.accent;
    k.c.border_muted = p.stroke;
    k.c.border_base = over(p.background, p.stroke);
    k.c.border_strong = over(p.background, p.stroke_strong);
    k.c.border_focus = p.accent;
    k.c.hover = p.hover;
    k.c.pressed = p.press;
    k.c.scrim = p.scrim;
    k.c.knob = p.control_checked;
    k.c.knob_on = p.accent;
    k.c.surface_base = p.control;
    k.c.surface_weak = p.control_hover;
    k.c.surface_hover = p.hover;
    k.c.surface_raised = card;
    k.c.surface_raised_base = card;
    k.c.surface_raised_hover = p.hover;
    k.c.surface_float = p.flyout;
    k.c.surface_disabled = p.control_hover;
    k.c.border_weak = p.stroke;
    k.c.border_hover = p.stroke_strong;
    k.c.border_active = p.accent;
    k.c.border_disabled = p.stroke;
    k.c.text_strong = p.ink;
    k.c.text_weak = p.muted;
    k.c.text_invert_strong = p.background;
    k.c.icon_weaker = p.faint;
    k.c.std_border = p.stroke;
    k.c.std_icon = p.muted;
    k.c.std_icon_invert = p.background;
    k.c.std_icon_strong = p.ink;
    k.c.std_text = p.ink;
    k.c.danger = rune_kit::StateColors {
        bg: p.danger,
        fg: p.danger,
        border: p.danger,
        icon: p.danger,
    };
    k.radius = rune_kit::Radius {
        xs: 4.0,
        sm: 4.0,
        md: 8.0,
        lg: 8.0,
        xl: 10.0,
    };
    // 输入框按 Argus Boxed 字段面：32 高、px10、4 圆角（kit 默认 28/px8/r8，
    // 与设置页外层框叠加会成双重框；R13 收口为单一 32 高字段面）。
    k.metrics.field = Some(rune_kit::FieldMetrics {
        height: 32.0,
        large_height: 32.0,
        padding_x: 10.0,
        radius: 4.0,
        focus_width: 1.0,
        focus_offset: -1.0,
    });
    // 应用内菜单行：Argus `.menu-item` 30 高、4 圆角（库默认 28 / sm）。
    k.metrics.popup_row = Some(rune_kit::PopupRowMetrics {
        height: 30.0,
        radius: 4.0,
        // 选中行只转强调色 + 行首勾（不铺底色），与 Argus 菜单/选择行一致。
        selected_fill: None,
    });
    // 勾选位置：Argus `.menu-item` 的勾在行首 16px 图标槽（menus.rs:
    // `glyph = if checked { CheckIcon } else { icon }`），库默认画在行尾。
    k.metrics.menu = Some(rune_kit::MenuMetrics {
        check_placement: rune_kit::MenuCheckPlacement::Leading,
        ..rune_kit::MenuMetrics::kit(&k)
    });
    // 菜单卡面：Argus 是「1px stroke_strong 描边、无投影」，库默认浮层阴影会发灰。
    k.elevation.floating.clear();
    k.elevation.overlay.clear();
    k.elevation.md.clear();
    k.c.std_border = p.stroke_strong;
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 自定义强调色覆盖 accent/selection/on_accent，且解析容错。
    #[test]
    fn custom_accent_overrides_palette() {
        assert_eq!(parse_hex_u32("#3b82f6"), Some(0x3b82f6));
        assert_eq!(parse_hex_u32("3b82f6"), Some(0x3b82f6));
        assert_eq!(parse_hex_u32("#fff"), None);
        let p = Palette::of(true).with_accent(Some(0x3b82f6));
        assert_eq!(p.accent, rgb(0x3b82f6));
        assert_eq!(p.selection, rgb(0x3b82f6));
        // 亮色强调色配深字，深色强调色配白字。
        assert_eq!(
            Palette::of(true).with_accent(Some(0xf5d90a)).on_accent,
            rgb(0x1b1c22)
        );
        assert_eq!(
            Palette::of(true).with_accent(Some(0x1d4ed8)).on_accent,
            rgb(0xffffff)
        );
    }

    /// 菜单勾选与 Argus 同口径：行首 16px 图标槽（库默认行尾）。
    #[test]
    fn menu_metrics_use_leading_check() {
        let k = build_kit(false, None);
        let menu = k.metrics.menu.expect("menu metrics");
        assert_eq!(menu.check_placement, rune_kit::MenuCheckPlacement::Leading);
    }

    /// Mica 半透明合成：透明底透出 top 的 alpha，不透明底退化为普通混合。
    #[test]
    fn composite_keeps_alpha_for_transparent_bases() {
        let transparent = Color {
            a: 0.0,
            ..rgb(0x202020)
        };
        let top = rgba(0xffffff, 0.5);
        let out = composite(transparent, top);
        assert!((out.a - 0.5).abs() < 1e-4, "alpha: {out:?}");
        assert!((out.r - 1.0).abs() < 1e-4, "rgb 应保持 top: {out:?}");
        let opaque = rgb(0x202020);
        let out = composite(opaque, top);
        assert!((out.a - 1.0).abs() < 1e-4, "opaque: {out:?}");
        // layer(0.035) 叠 accent(0.08)：alpha ≈ 0.112，色相靠近 accent。
        let layer = rgba(0xffffff, 0.035);
        let accent = Color {
            a: 0.08,
            ..rgb(0x3b82f6)
        };
        let out = composite(layer, accent);
        assert!((out.a - 0.1122).abs() < 1e-3, "layer alpha: {out:?}");
        assert!(out.b > out.r, "应偏 accent 蓝: {out:?}");
    }

    /// 主色 hover 走 HSL 提亮：红通道保持 0（原来线性插值会洗到 80/255）。
    #[test]
    fn brighter_keeps_hue_and_lifts_lightness() {
        let accent = rgb(0x0067c0);
        let hover = brighter(accent, 1.08);
        assert!(hover.r.abs() < 0.01, "红通道不应被洗亮: {hover:?}");
        assert!(hover.g > accent.g && hover.b > accent.b);
        assert!((hover.a - accent.a).abs() < f32::EPSILON);
    }
}
