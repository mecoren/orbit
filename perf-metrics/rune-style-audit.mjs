#!/usr/bin/env node
/**
 * Rune 桌面壳 Apple-inspired 设计令牌审计（零依赖，CI 可跑）。
 *
 * 为什么需要它：主题色板/同心圆角/字阶/原语几何落在多个 Rust 文件里，视觉回归
 * 没有像素基线时，一次「顺手改色/改圆角」不会让任何测试变红。本脚本静态核对
 * `theme.rs` / `ui/tokens.rs` / `ui/widgets.rs` 的核心令牌与共享原语约束。
 *
 * 用法：node perf-metrics/rune-style-audit.mjs
 * 退出码：0 = 全部通过；1 = 有违规。
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const SRC = path.join(ROOT, "apps", "desktop-rune", "src");
const read = (rel) => fs.readFileSync(path.join(SRC, rel), "utf8");
const stripTests = (text) => text.split("#[cfg(test)]")[0];

const checks = [];
const ok = (name, cond, detail = "") => {
  checks.push({ name, ok: cond, detail });
  console.log(`${cond ? "PASS" : "FAIL"}  ${name}${cond ? "" : ` — ${detail}`}`);
};

const theme = stripTests(read("theme.rs"));
const tokens = read("ui/tokens.rs");
const widgets = stripTests(read("ui/widgets.rs"));

// ── 1. Palette：Apple 色板 ────────────────────────────────────────────────
const palette = [
  ["air #F3F4F6", "0xf3f4f6"],
  ["ink #111114", "0x111114"],
  ["titanium #63636A", "0x63636a"],
  ["titanium2 #9C9CA3", "0x9c9ca3"],
  ["jade #1A9E6F", "0x1a9e6f"],
  ["ember #D9480F", "0xd9480f"],
];
for (const [name, hex] of palette) {
  ok(`Palette ${name}`, theme.toLowerCase().includes(hex), `theme.rs 缺 ${hex}`);
}

// ── 2. 同心圆角 / 字阶 / 控件几何 ─────────────────────────────────────────
const radii = [
  ["RADIUS_INNER 6", /pub const RADIUS_INNER: f32 = 6\.;/],
  ["RADIUS 12", /pub const RADIUS: f32 = 12\.;/],
  ["RADIUS_MENU 14", /pub const RADIUS_MENU: f32 = 14\.;/],
  ["RADIUS_CARD_INNER 18", /pub const RADIUS_CARD_INNER: f32 = 18\.;/],
  ["RADIUS_PANEL 20", /pub const RADIUS_PANEL: f32 = 20\.;/],
  ["RADIUS_CARD 26", /pub const RADIUS_CARD: f32 = 26\.;/],
  ["RADIUS_PILL 999", /pub const RADIUS_PILL: f32 = 999\.;/],
];
for (const [name, re] of radii) ok(`圆角 ${name}`, re.test(tokens));

ok("紧凑胶囊 CHIP_HEIGHT 20", /pub const CHIP_HEIGHT: f32 = 20\.;/.test(tokens));

const typeScale = [
  ["FONT_CAPTION 12", /pub const FONT_CAPTION: f32 = 12\.;/],
  ["FONT_SM 15", /pub const FONT_SM: f32 = 15\.;/],
  ["FONT_TITLE 32", /pub const FONT_TITLE: f32 = 32\.;/],
  ["FONT_METRIC 56", /pub const FONT_METRIC: f32 = 56\.;/],
];
for (const [name, re] of typeScale) ok(`字阶 ${name}`, re.test(tokens));

// 跨壳几何门禁同值的壳层常量（防止单壳改高）。
const geometry = [
  ["标题栏 48", /pub const TITLE_BAR_HEIGHT: f32 = 48\.;/],
  ["动作行 32", /pub const PAGE_ACTION_HEIGHT: f32 = 32\.;/],
  ["状态栏 31", /pub const STATUS_BAR_HEIGHT: f32 = 31\.;/],
  ["侧栏 184", /pub const NAV_WIDTH: f32 = 184\.;/],
  ["详情 348", /pub const DETAILS_WIDTH: f32 = 348\.;/],
  ["行高 30", /pub const ROW_HEIGHT: f32 = 30\.;/],
  ["表头 34", /pub const TABLE_HEADER_HEIGHT: f32 = 34\.;/],
  ["设置行 68", /pub const SETTINGS_ROW_HEIGHT: f32 = 68\.;/],
];
for (const [name, re] of geometry) ok(`几何 ${name}`, re.test(tokens));

// ── 3. 旧蓝/饱和强调色禁用（核心主题与共享原语；不含测试夹具） ────────────
const forbidden = /#?(0067c0|4cc2ff|0071e3|007aff|3b82f6|4e8cff)/gi;
const violations = [];
for (const [file, text] of [
  ["theme.rs", theme],
  ["ui/tokens.rs", tokens],
  ["ui/widgets.rs", widgets],
]) {
  for (const line of text.split(/\r?\n/)) {
    if (/parse_hex_u32|with_accent/.test(line)) continue;
    const stripped = line.replace(/\/\/.*$/, "").replace(/\/\*.*?\*\//g, "");
    if (forbidden.test(stripped)) violations.push(`${file}: ${line.trim().slice(0, 110)}`);
    forbidden.lastIndex = 0;
  }
}
ok("禁用旧蓝/饱和强调色（主题与共享原语）", violations.length === 0, violations.slice(0, 5).join(" | "));

// ── 4. 共享原语：卡片 26 + 轻阴影、分段对比色、开关非等比按压 ────────────
ok(
  "card() 26pt 圆角 + 纯黑轻阴影",
  /RADIUS_CARD/.test(widgets) && /\.shadow\(\s*0\.0,\s*8\.0,/.test(widgets),
);
ok(
  "分段选中文字用 on_accent",
  /fn segment_label_color\([^)]*\)[^{]*\{[^}]*p\.on_accent/s.test(widgets),
);
ok(
  "开关按压 17×14 非等比（press_group + group_press_scale_xy）",
  /\.press_group\(\)/.test(widgets) && /\.group_press_scale_xy\(17\.0 \/ 14\.0, 1\.0\)/.test(widgets),
);
ok(
  "开关 hover 14×14（group_scale 14/12）",
  /\.group_scale\(14\.0 \/ 12\.0\)/.test(widgets),
);
ok(
  "panel() 20pt 同心圆角 + card_soft + hairline",
  /pub fn panel\(p: &Palette\) -> El \{[\s\S]*?RADIUS_PANEL[\s\S]*?card_soft\(\)/.test(widgets) &&
    /pub fn panel\(p: &Palette\) -> El \{[\s\S]*?\.border\(1\.0, p\.stroke\)/.test(widgets),
);

const failed = checks.filter((c) => !c.ok);
console.log(
  `\n${failed.length === 0 ? "RUNE_STYLE_AUDIT_OK" : "RUNE_STYLE_AUDIT_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
);
process.exit(failed.length === 0 ? 0 : 1);
