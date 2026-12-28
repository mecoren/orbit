#!/usr/bin/env node
/**
 * 跨壳视觉几何 / 令牌 / 色板门禁（零依赖，GPUI 为唯一真值）。
 *
 * 口径（docs/72）：
 * - GPUI 源码（skin.rs / theme.rs / ui/tokens.rs）是唯一真值，Rune 与 NSH 必须逐字段相等；
 * - 覆盖：壳层几何（标题栏 48 / 页面工具行 44 / 侧栏 248·52·内缩 8 / 详情 348 /
 *   行高 32 / 分组头 30 / 表头 30 / 设置行 68 / 控件与圆角 / 字阶）、亮暗完整色板、
 *   无状态栏/顶部页签/底栏；
 * - 只锁稳定常量与色板；按钮级观感由截图目检 / style-audit 负责。
 */
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => readFileSync(join(root, rel), "utf8");

// ── Rust 常量解析 ───────────────────────────────────────────────────────────
function rustConsts(source) {
  const raw = new Map();
  for (const m of source.matchAll(/pub(?:\(crate\))? const (\w+): f32 = ([\d.]+|\w+);/g)) {
    raw.set(m[1], m[2]);
  }
  const out = new Map();
  const resolveValue = (value, depth = 0) => {
    if (/^[\d.]+$/.test(value)) return Number(value);
    if (depth > 8) return undefined;
    const next = raw.get(value);
    return next === undefined ? undefined : resolveValue(next, depth + 1);
  };
  for (const [name, value] of raw) out.set(name, resolveValue(value));
  return out;
}

// ── 色板解析 ────────────────────────────────────────────────────────────────
function normColor(hex, alpha = 1) {
  const n = Number.parseInt(hex, 16);
  return `${((n >> 16) & 255)},${((n >> 8) & 255)},${n & 255},${Math.round(alpha * 1000)}`;
}

function parseColorString(text) {
  const value = String(text ?? "").trim().toLowerCase();
  let m = value.match(/^#([0-9a-f]{6})$/);
  if (m) return normColor(m[1], 1);
  m = value.match(/^#([0-9a-f]{3})$/);
  if (m) {
    const [r, g, b] = m[1].split("").map((c) => c + c);
    return normColor(`${r}${g}${b}`, 1);
  }
  m = value.match(/^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+)\s*)?\)$/);
  if (m) return `${Number(m[1])},${Number(m[2])},${Number(m[3])},${Math.round(Number(m[4] ?? 1) * 1000)}`;
  return value;
}

/** 解析 GPUI `skin.rs` 的 `const NAME: SkinPalette = SkinPalette { ... };` 块。 */
function parseSkinPalette(source, name) {
  const start = source.indexOf(`const ${name}: SkinPalette = SkinPalette {`);
  if (start < 0) return null;
  let i = source.indexOf("{", start);
  let depth = 0;
  let end = i;
  for (; i < source.length; i += 1) {
    if (source[i] === "{") depth += 1;
    else if (source[i] === "}") {
      depth -= 1;
      if (depth === 0) {
        end = i;
        break;
      }
    }
  }
  const body = source.slice(start, end + 1);
  const out = {};
  const skip = new Set(["chart", "priority", "status", "kanban_status", "quick_view"]);
  for (const m of body.matchAll(/^\s*(\w+):\s*(c|a)\(0x([0-9a-fA-F]{6})(?:,\s*([\d.]+))?\)/gm)) {
    if (!skip.has(m[1])) out[m[1]] = normColor(m[3], Number(m[4] ?? 1));
  }
  for (const m of body.matchAll(/^\s*(\w+):\s*\[([\s\S]*?)\]/gm)) {
    const items = [];
    for (const c of m[2].matchAll(/(c|a)\(0x([0-9a-fA-F]{6})(?:,\s*([\d.]+))?\)/g)) {
      items.push(normColor(c[2], Number(c[3] ?? 1)));
    }
    out[m[1]] = items;
  }
  // aura: false 等 bool 忽略
  return out;
}

/** 解析 Rune `theme.rs` `Palette::of` 的 if dark / else 两个 `Self { ... }` 块。 */
function parseRunePalettes(source) {
  const fnStart = source.indexOf("pub fn of(dark: bool) -> Self {");
  if (fnStart < 0) return { light: null, dark: null };
  const block = (from) => {
    const start = source.indexOf("Self {", from);
    if (start < 0) return null;
    let i = source.indexOf("{", start);
    let depth = 0;
    let end = i;
    for (; i < source.length; i += 1) {
      if (source[i] === "{") depth += 1;
      else if (source[i] === "}") {
        depth -= 1;
        if (depth === 0) {
          end = i;
          break;
        }
      }
    }
    return { body: source.slice(start, end + 1), end };
  };
  const darkBlock = block(source.indexOf("if dark {", fnStart));
  const elseAt = source.indexOf("} else {", darkBlock ? darkBlock.end : fnStart);
  const lightBlock = block(elseAt);
  const parse = (body) => {
    if (!body) return null;
    const out = {};
    for (const m of body.matchAll(/(\w+):\s*(rgb|rgba)\(0x([0-9a-fA-F]{6}),?\s*([\d.]+)?\)/g)) {
      out[m[1]] = normColor(m[3], Number(m[4] ?? 1));
    }
    for (const m of body.matchAll(/(\w+):\s*\[([\s\S]*?)\]/g)) {
      const items = [];
      for (const c of m[2].matchAll(/(rgb|rgba)\(0x([0-9a-fA-F]{6}),?\s*([\d.]+)?\)/g)) {
        items.push(normColor(c[2], Number(c[3] ?? 1)));
      }
      out[m[1]] = items;
    }
    return out;
  };
  return { dark: parse(darkBlock?.body), light: parse(lightBlock?.body) };
}

const PALETTE_SCALARS = [
  "ink", "muted", "faint", "background", "layer", "layer_strong", "flyout",
  "stroke", "stroke_strong", "control_edge", "control", "control_hover",
  "control_checked", "hover", "hover_strong", "press", "accent", "accent_ink",
  "on_accent", "selection", "danger", "on_danger", "ok", "warn", "fav", "scrim",
  "scroll_thumb", "scroll_thumb_hover", "tip",
];
const PALETTE_ARRAYS = {
  chart: "chart_colors",
  priority: "priority_colors",
  status: "status_colors",
  kanban_status: "kanban_status_colors",
  quick_view: "quick_view_colors",
};
const PALETTE_EXTRA = [
  "todo_accent", "my_day", "favorite", "done", "calendar_weekend",
  "calendar_off_day_bg", "holiday_bg", "workday_bg", "calendar_badge_fg",
  "calendar_spring", "calendar_newmoon", "calendar_today_border",
  "table_fallback", "kanban_favorite",
];

// ── 真值读取 ────────────────────────────────────────────────────────────────
const gpuiThemeSrc = read("apps/desktop-gpui/src/theme.rs");
const gpuiTokensSrc = read("apps/desktop-gpui/src/ui/tokens.rs");
const gpuiSkinSrc = read("apps/desktop-gpui/src/skin.rs");
const gpuiTheme = rustConsts(gpuiThemeSrc);
const gpuiTokens = rustConsts(gpuiTokensSrc);
const gpuiGet = (name) => gpuiTokens.get(name) ?? gpuiTheme.get(name);
const gpuiLight = parseSkinPalette(gpuiSkinSrc, "FEISHU_LIGHT");
const gpuiDark = parseSkinPalette(gpuiSkinSrc, "LINEAR_DARK");

const problems = [];
const expectEq = (label, got, want) => {
  if (got !== want) problems.push(`${label}：${got} ≠ 真值 ${want}`);
};

// GPUI 自身必须齐备（真值自检）。
const TRUTH_CONSTANTS = {
  titlebar: "TOOLBAR_HEIGHT",
  page_bar: "TAB_BAR_HEIGHT",
  nav: "NAV_WIDTH",
  nav_rail: "NAV_RAIL",
  nav_min: "NAV_MIN_WIDTH",
  nav_max: "NAV_MAX_WIDTH",
  nav_inset: "NAV_INSET",
  details: "DETAILS_WIDTH",
  details_min: "DETAILS_MIN_WIDTH",
  details_max: "DETAILS_MAX_WIDTH",
  details_share: "DETAILS_WINDOW_SHARE",
  content_min_with_details: "CONTENT_MIN_WIDTH_WITH_DETAILS",
  row: "ROW_HEIGHT",
  group_header: "GROUP_HEADER_HEIGHT",
  table_header: "TABLE_HEADER_HEIGHT",
  logbook_day: "LOGBOOK_DAY_HEIGHT",
  settings_row: "SETTINGS_ROW_HEIGHT",
  control: "CONTROL_HEIGHT",
  control_small: "CONTROL_SMALL",
  control_medium: "CONTROL_MEDIUM",
  control_xs: "CONTROL_XS",
  font_caption: "FONT_CAPTION",
  font_tiny: "FONT_TINY",
  font_xs: "FONT_XS",
  font_sm: "FONT_SM",
  font_md: "FONT_MD",
  font_lg: "FONT_LG",
  font_xl: "FONT_XL",
  font_xxl: "FONT_XXL",
  font_title: "FONT_TITLE",
  font_metric: "FONT_METRIC",
  radius: "RADIUS",
  radius_menu: "RADIUS_MENU",
  radius_card: "RADIUS_CARD",
  radius_tile: "RADIUS_TILE",
  radius_tag: "RADIUS_TAG",
  radius_icon: "RADIUS_ICON",
  radius_pill: "RADIUS_PILL",
};
const truth = {};
for (const [key, name] of Object.entries(TRUTH_CONSTANTS)) {
  const value = gpuiGet(name);
  if (value === undefined) problems.push(`GPUI 真值缺常量 ${name}`);
  truth[key] = value;
}
if (/pub const STATUS_HEIGHT/.test(gpuiThemeSrc + gpuiTokensSrc)) {
  problems.push("GPUI 仍定义 STATUS_HEIGHT（状态栏已撤）");
}
if (!gpuiLight || !gpuiDark) problems.push("GPUI skin.rs 色板解析失败");
if (gpuiLight && gpuiDark) {
  expectEq("GPUI 浅色背景", gpuiLight.background, normColor("f5f6f7"));
  expectEq("GPUI 深色背景", gpuiDark.background, normColor("0e0e10"));
  expectEq("GPUI 浅色强调", gpuiLight.accent, normColor("3482ff"));
  expectEq("GPUI 深色强调", gpuiDark.accent, normColor("277af7"));
  expectEq("GPUI 浅色文字", gpuiLight.ink, normColor("1f2329"));
  expectEq("GPUI 深色文字", gpuiDark.ink, normColor("ededef"));
}

// ── Rune ────────────────────────────────────────────────────────────────────
const runeTokensSrc = read("apps/desktop-rune/src/ui/tokens.rs");
const runeThemeSrc = read("apps/desktop-rune/src/theme.rs");
const runeAppSrc = read("apps/desktop-rune/src/app.rs");
const runeTokens = rustConsts(runeTokensSrc);
const runeTheme = rustConsts(runeThemeSrc);
const runeGet = (name) => runeTokens.get(name) ?? runeTheme.get(name);
const RUNE_MAP = {
  titlebar: "TITLE_BAR_HEIGHT",
  page_bar: "PAGE_ACTION_HEIGHT",
  nav: "NAV_WIDTH",
  nav_rail: "NAV_RAIL_WIDTH",
  nav_min: "NAV_MIN_WIDTH",
  nav_max: "NAV_MAX_WIDTH",
  nav_inset: "NAV_INSET",
  details: "DETAILS_WIDTH",
  details_min: "DETAILS_MIN_WIDTH",
  details_max: "DETAILS_MAX_WIDTH",
  details_share: "DETAILS_WINDOW_SHARE",
  content_min_with_details: "CONTENT_MIN_WIDTH_WITH_DETAILS",
  row: "ROW_HEIGHT",
  group_header: "GROUP_HEADER_HEIGHT",
  table_header: "TABLE_HEADER_HEIGHT",
  logbook_day: "LOGBOOK_DAY_HEIGHT",
  settings_row: "SETTINGS_ROW_HEIGHT",
  control: "CONTROL_HEIGHT",
  control_small: "CONTROL_SMALL",
  control_medium: "CONTROL_MEDIUM",
  control_xs: "CONTROL_XS",
  font_caption: "FONT_CAPTION",
  font_tiny: "FONT_TINY",
  font_xs: "FONT_XS",
  font_sm: "FONT_SM",
  font_md: "FONT_MD",
  font_lg: "FONT_LG",
  font_xl: "FONT_XL",
  font_xxl: "FONT_XXL",
  font_title: "FONT_TITLE",
  font_metric: "FONT_METRIC",
  radius: "RADIUS",
  radius_menu: "RADIUS_MENU",
  radius_card: "RADIUS_CARD",
  radius_tile: "RADIUS_TILE",
  radius_tag: "RADIUS_TAG",
  radius_icon: "RADIUS_ICON",
  radius_pill: "RADIUS_PILL",
};
for (const [key, name] of Object.entries(RUNE_MAP)) {
  const got = runeGet(name);
  if (got === undefined) problems.push(`Rune 缺常量 ${name}`);
  else expectEq(`Rune ${name}`, got, truth[key]);
}
expectEq("Rune 侧栏行高", runeGet("NAV_ROW_HEIGHT"), 32);
expectEq("Rune 侧栏分组头高", runeGet("NAV_SECTION_HEIGHT"), 32);
expectEq("Rune 窗控宽", runeGet("CAPTION_BUTTON_WIDTH"), 32);
expectEq("Rune 窗控高", runeGet("CAPTION_BUTTON_HEIGHT"), 32);
expectEq("Rune 窗控间距", runeGet("CAPTION_BUTTON_GAP"), 2);
expectEq("Rune 窗控贴右", runeGet("CAPTION_EDGE_PADDING"), 8);
if (/pub const STATUS_BAR_HEIGHT/.test(runeTokensSrc) || /fn status_bar/.test(runeAppSrc)) {
  problems.push("Rune 仍保留状态栏（GPUI 已撤）");
}

const runePalettes = parseRunePalettes(runeThemeSrc);
for (const [mode, truthPalette, runePalette] of [
  ["浅色", gpuiLight, runePalettes.light],
  ["深色", gpuiDark, runePalettes.dark],
]) {
  if (!runePalette) {
    problems.push(`Rune ${mode}色板解析失败`);
    continue;
  }
  for (const field of PALETTE_SCALARS) {
    expectEq(`Rune ${mode} ${field}`, runePalette[field], truthPalette[field]);
  }
  for (const [gpuiName, runeName] of Object.entries(PALETTE_ARRAYS)) {
    const want = JSON.stringify(truthPalette[gpuiName]);
    const got = JSON.stringify(runePalette[runeName]);
    if (got !== want) problems.push(`Rune ${mode} ${runeName} 与 GPUI ${gpuiName} 不一致`);
  }
  for (const field of PALETTE_EXTRA) {
    expectEq(`Rune ${mode} ${field}`, runePalette[field], truthPalette[field]);
  }
}

// ── NSH ─────────────────────────────────────────────────────────────────────
let nshTheme = {};
try {
  nshTheme = JSON.parse(read("apps/desktop-nsh/themes/orbit.json"));
} catch {
  problems.push("NSH 主题 JSON 解析失败");
}
const nshVars = nshTheme.cssVars?.theme ?? {};
const nshLight = nshTheme.cssVars?.light ?? {};
const nshDark = nshTheme.cssVars?.dark ?? {};
const px = (v) => {
  const n = v === undefined ? undefined : Number.parseFloat(String(v));
  return Number.isFinite(n) ? n : undefined;
};
expectEq("NSH control-height", px(nshVars["control-height"]), 32);
expectEq("NSH font-size", px(nshVars["font-size"]), 14);
expectEq("NSH radius-xs", px(nshVars["radius-xs"]), 4);
expectEq("NSH radius-md", px(nshVars["radius-md"]), 8);
expectEq("NSH radius-xl", px(nshVars["radius-xl"]), 12);
expectEq("NSH card-radius", px(nshVars["card-radius"]), 8);
expectEq("NSH button-radius", px(nshVars["button-radius"]), 8);
expectEq("NSH text-field-radius", px(nshVars["text-field-radius"]), 8);
expectEq("NSH checkbox-radius", px(nshVars["checkbox-radius"]), 4);
expectEq("NSH dialog-radius", px(nshVars["dialog-radius"]), 12);
expectEq("NSH menu-radius", px(nshVars["menu-radius"]), 12);
expectEq("NSH menu-item-radius", px(nshVars["menu-item-radius"]), 8);
expectEq("NSH snackbar-radius", px(nshVars["snackbar-radius"]), 12);
expectEq("NSH text-footnote2", px(nshVars["text-footnote2"]), 11);
expectEq("NSH text-body1", px(nshVars["text-body1"]), 14);
expectEq("NSH text-title1", px(nshVars["text-title1"]), 24);

const NSH_PALETTE = {
  ink: ["on-surface", "ink"],
  muted: ["muted-foreground", "muted"],
  faint: ["on-surface-variant-actions", "faint"],
  background: ["surface", "background"],
  layer: ["card", "layer"],
  flyout: ["popover", "flyout"],
  stroke: ["border", "stroke"],
  accent: ["primary", "accent"],
  on_accent: ["on-primary", "on_accent"],
  danger: ["destructive", "danger"],
  ok: ["success", "ok"],
  scrim: ["overlay", "scrim"],
};
for (const [field, [lightKey, gpuiKey]] of Object.entries(NSH_PALETTE)) {
  expectEq(`NSH 浅色 ${field}`, parseColorString(nshLight[lightKey]), gpuiLight?.[gpuiKey]);
  expectEq(`NSH 深色 ${field}`, parseColorString(nshDark[lightKey]), gpuiDark?.[gpuiKey]);
}

const nshLayout = read("apps/desktop-nsh/app/layout.ts");
const nshNum = (name) => {
  const m = nshLayout.match(new RegExp(`export const ${name} = ([\\d.]+);`));
  return m ? Number(m[1]) : undefined;
};
expectEq("NSH NAV_EXPANDED_WIDTH", nshNum("NAV_EXPANDED_WIDTH"), 248);
expectEq("NSH NAV_COLLAPSED_WIDTH", nshNum("NAV_COLLAPSED_WIDTH"), 52);
expectEq("NSH NAV_MIN_WIDTH", nshNum("NAV_MIN_WIDTH"), 180);
expectEq("NSH NAV_MAX_WIDTH", nshNum("NAV_MAX_WIDTH"), 420);
expectEq("NSH DETAIL_PANE_WIDTH", nshNum("DETAIL_PANE_WIDTH"), 348);
expectEq("NSH DETAIL_MIN_WIDTH", nshNum("DETAIL_MIN_WIDTH"), 280);
expectEq("NSH DETAIL_MAX_WIDTH", nshNum("DETAIL_MAX_WIDTH"), 640);
expectEq("NSH DETAIL_WINDOW_SHARE", nshNum("DETAIL_WINDOW_SHARE"), 0.45);
expectEq("NSH CONTENT_MIN_WIDTH_WITH_DETAILS", nshNum("CONTENT_MIN_WIDTH_WITH_DETAILS"), 620);
expectEq("NSH PAPER_GAP", nshNum("PAPER_GAP"), 4);
expectEq("NSH PAPER_RADIUS", nshNum("PAPER_RADIUS"), 8);

const nshUi = read("apps/desktop-nsh/app/ui.tsx");
const nshApp = read("apps/desktop-nsh/App.tsx");
const nshDetailSrc = read("apps/desktop-nsh/app/detail.tsx");
expectEq("NSH 标题栏高", /testID="titlebar"[^\n]*h-\[(\d+)px\]/.exec(nshUi)?.[1] ? Number(/testID="titlebar"[^\n]*h-\[(\d+)px\]/.exec(nshUi)[1]) : undefined, 48);
expectEq("NSH 品牌块宽", /w-\[(\d+)px\] shrink-0 flex-row items-center gap-\[10px\]/.exec(nshUi)?.[1] ?? undefined, "248");
expectEq("NSH 侧栏展开宽", /w-\[(248)px\] h-full shrink-0 flex-col/.test(nshUi), true);
expectEq("NSH 侧栏折叠宽", /w-\[(52)px\] h-full shrink-0 flex-col/.test(nshUi), true);
expectEq("NSH 页面头高", /h-\[(\d+)px\] w-full flex-row items-center gap-\[8px\] px-\[16px\]/.exec(nshUi)?.[1] ? Number(/h-\[(\d+)px\] w-full flex-row items-center gap-\[8px\] px-\[16px\]/.exec(nshUi)[1]) : undefined, 44);
expectEq("NSH 窗控 32×32", /w-\[32px\] h-\[32px\] shrink-0 items-center justify-center rounded-\[8px\]/.test(nshUi), true);
expectEq("NSH 详情宽", /w-\[(\d+)px\] h-full shrink-0 flex-col/.exec(nshDetailSrc)?.[1] ? Number(/w-\[(\d+)px\] h-full shrink-0 flex-col/.exec(nshDetailSrc)[1]) : undefined, 348);
if (/<StatusBar\b/.test(nshApp) || /<BottomNav\b/.test(nshApp)) {
  problems.push("NSH 仍渲染状态栏或底部导航（GPUI 已撤）");
}
expectEq("NSH 纸面圆角 8", /mr-\[4px\] mb-\[4px\] rounded-\[8px\] border border-border bg-card/.test(nshApp), true);

if (problems.length > 0) {
  console.error("[cross-shell-geometry] 失败（GPUI 真值 → Rune/NSH）：");
  for (const p of problems) console.error(` - ${p}`);
  process.exit(1);
}

console.log(
  `CROSS_SHELL_GEOMETRY_OK（GPUI 真值 ${Object.keys(TRUTH_CONSTANTS).length} 项几何/控件/字阶/圆角 × Rune + NSH；` +
    `亮暗色板逐字段 ${PALETTE_SCALARS.length + Object.keys(PALETTE_ARRAYS).length + PALETTE_EXTRA.length} 项 × Rune + NSH 语义映射）`,
);
