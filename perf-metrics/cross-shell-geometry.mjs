#!/usr/bin/env node
/**
 * 跨壳视觉几何门禁（零依赖）。
 *
 * 口径：
 * - 几何真值 = Tauri/Argus 基线（docs/04 + `apps/desktop-gpui/scripts/check-geometry.mjs`
 *   的 expected）；GPUI 与 Rune 必须逐项相等。
 * - 只锁壳层稳定常量（标题栏/页签/状态栏/侧栏/详情/行高/分组头/表头/设置行/设置标题），
 *   不锁页面内部像素；按钮级差异由截图目检负责。
 * - `ui-entry-parity.mjs` 负责“入口存在”，本脚本负责“入口尺寸”，两者互补。
 *
 * 退出码：0 = 全部相等；1 = 有漂移或解析失败。
 */
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => readFileSync(join(root, rel), "utf8");

/** Tauri/Argus 基线（与 check-geometry.mjs 的 expected 同源）。 */
const EXPECTED = {
  titlebar: 48,
  tabs: 32,
  status: 31,
  nav: 184,
  details: 348,
  row: 30,
  group_header: 30,
  table_header: 34,
  settings_row: 68,
  settings_title: 18,
};

/** 从 Rust 源码提取 `pub const NAME: f32 = <number|别名>;` 并解析别名。 */
function rustConsts(source) {
  const raw = new Map();
  for (const match of source.matchAll(
    /pub(?:\(crate\))? const (\w+): f32 = ([\d.]+|\w+);/g,
  )) {
    raw.set(match[1], match[2]);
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

/** 从 GPUI 几何脚本提取 expected 对象，防止两处基线漂移。 */
function geometryScriptExpected(source) {
  const block = source.match(/const expected = \{([\s\S]*?)\};/);
  if (!block) return null;
  const out = {};
  for (const match of block[1].matchAll(/(\w+):\s*(\d+)/g)) {
    out[match[1]] = Number(match[2]);
  }
  return out;
}

const gpuiTheme = rustConsts(read("apps/desktop-gpui/src/theme.rs"));
const gpuiTokens = rustConsts(read("apps/desktop-gpui/src/ui/tokens.rs"));
const runeTokens = rustConsts(read("apps/desktop-rune/src/ui/tokens.rs"));
const gpuiSettings = rustConsts(read("apps/desktop-gpui/src/ui/settings.rs"));
const runeSettings = rustConsts(read("apps/desktop-rune/src/ui/settings.rs"));
const scriptExpected = geometryScriptExpected(
  read("apps/desktop-gpui/scripts/check-geometry.mjs"),
);

const gpui = {
  titlebar: gpuiTheme.get("TITLE_BAR_HEIGHT"),
  tabs: gpuiTheme.get("TAB_BAR_HEIGHT"),
  status: gpuiTheme.get("STATUS_HEIGHT"),
  nav: gpuiTheme.get("NAV_WIDTH"),
  details: gpuiTheme.get("DETAILS_WIDTH"),
  row: gpuiTokens.get("ROW_HEIGHT"),
  group_header: gpuiTokens.get("GROUP_HEADER_HEIGHT"),
  table_header: gpuiTokens.get("TABLE_HEADER_HEIGHT"),
  settings_row: gpuiSettings.get("ROW_HEIGHT"),
  settings_title: gpuiSettings.get("SECTION_TITLE_SIZE"),
};

const rune = {
  titlebar: runeTokens.get("TITLE_BAR_HEIGHT"),
  tabs: runeTokens.get("TAB_BAR_HEIGHT"),
  status: runeTokens.get("STATUS_BAR_HEIGHT"),
  nav: runeTokens.get("NAV_WIDTH"),
  details: runeTokens.get("DETAILS_WIDTH"),
  row: runeTokens.get("ROW_HEIGHT"),
  group_header: runeTokens.get("GROUP_HEADER_HEIGHT"),
  table_header: runeTokens.get("TABLE_HEADER_HEIGHT"),
  settings_row: runeSettings.get("ROW_HEIGHT"),
  settings_title: runeSettings.get("SECTION_TITLE_SIZE"),
};

const nshUi = read("apps/desktop-nsh/app/ui.tsx");
const nshDetail = read("apps/desktop-nsh/app/detail.tsx");
const nshMore = read("apps/desktop-nsh/app/more_views.tsx");
const nshSettings = read("apps/desktop-nsh/app/settings.tsx");
const nshKit = read("apps/desktop-nsh/app/kit.tsx");
const firstNumber = (text, re) => {
  const match = re.exec(text);
  return match ? Number(match[1]) : undefined;
};
// NSH 走 Tailwind 原子类而非 Rust token 常量：按稳定类名锚点提取；settings_title
// 取 SettingsTitle 原语（18px，与 GPUI/Rune 同档）。
const nsh = {
  titlebar: firstNumber(nshUi, /testID="titlebar"[^\n]*h-\[(\d+)px\]/),
  tabs: firstNumber(nshUi, /export function ViewHeader[\s\S]*?h-\[(\d+)px\]/),
  status: firstNumber(nshUi, /h-\[(\d+)px\][^\n]*border-t border-border bg-transparent/),
  nav: firstNumber(nshSettings, /testID="settings-nav"[^\n]*w-\[(\d+)px\]/),
  details: firstNumber(
    nshDetail,
    /w-\[(\d+)px\] h-full shrink-0 flex-col/,
  ),
  row: firstNumber(nshUi, /h-\[(\d+)px\][^\n]*data-dragging:opacity-45/),
  group_header: firstNumber(
    nshUi,
    /h-\[(\d+)px\] w-full shrink-0 flex-row items-center gap-\[6px\] px-\[10px\] bg-accent border-b border-border/,
  ),
  table_header: firstNumber(
    nshMore,
    /h-\[(\d+)px\] shrink-0 flex-row items-center gap-\[8px\] px-\[22px\] border-b border-border/,
  ),
  settings_row: firstNumber(
    nshSettings,
    /min-h-\[(\d+)px\] py-\[10px\] flex-row items-center gap-\[10px\] px-\[16px\]/,
  ),
  settings_title: firstNumber(nshKit, /export function SettingsTitle[\s\S]*?text-\[(\d+)px\]/),
};

const problems = [];
const names = Object.keys(EXPECTED);
// GPUI 壳层几何脚本只覆盖壳层 8 项；设置行/标题两项由本脚本直接对 GPUI/Rune 源码常量。
const SHELL_BASELINE = [
  "titlebar",
  "tabs",
  "status",
  "nav",
  "details",
  "row",
  "group_header",
  "table_header",
];

if (!scriptExpected) {
  problems.push("check-geometry.mjs 未解析到 expected 基线");
} else {
  for (const name of SHELL_BASELINE) {
    if (scriptExpected[name] !== EXPECTED[name]) {
      problems.push(
        `基线漂移：${name} 脚本=${scriptExpected[name]} 本表=${EXPECTED[name]}`,
      );
    }
  }
}

for (const [shell, values] of [
  ["GPUI", gpui],
  ["Rune", rune],
]) {
  for (const name of names) {
    const got = values[name];
    if (got === undefined) {
      problems.push(`${shell} 缺常量：${name}`);
    } else if (got !== EXPECTED[name]) {
      problems.push(`${shell} ${name}=${got}，基线=${EXPECTED[name]}`);
    }
  }
}

for (const name of names) {
  const got = nsh[name];
  if (got === undefined) {
    problems.push(`NSH 缺几何锚点：${name}`);
  } else if (got !== EXPECTED[name]) {
    problems.push(`NSH ${name}=${got}，基线=${EXPECTED[name]}`);
  }
}

// ── 窗口尺寸基线（X-P1-1 补强）：Tauri/GPUI/Rune/NSH 默认 1280×832、最小 900×600 ──
const WINDOW_BASELINE = { width: 1280, height: 832, minWidth: 900, minHeight: 600 };
let tauriWindow = {};
try {
  const tauriConf = JSON.parse(read("apps/desktop-tauri/src-tauri/tauri.conf.json"));
  tauriWindow = tauriConf.app?.windows?.find((w) => w.label === "main") ?? {};
} catch {
  problems.push("Tauri 窗口配置解析失败：apps/desktop-tauri/src-tauri/tauri.conf.json");
}
const nshWindow = (() => {
  try {
    const nshConf = JSON.parse(read("apps/desktop-nsh/nsh.json"));
    return {
      width: nshConf.window?.defaultSize?.width,
      height: nshConf.window?.defaultSize?.height,
      minWidth: nshConf.window?.minSize?.width,
      minHeight: nshConf.window?.minSize?.height,
    };
  } catch {
    return {};
  }
})();
const runeSpecSrc = read("apps/desktop-rune/src/lib.rs");
const runeWindow = (() => {
  const app = runeSpecSrc.match(/AppSpec::new\("循迹", \((\d+(?:\.\d+)?), (\d+(?:\.\d+)?)\)/);
  const min = runeSpecSrc.match(/min_size: Some\(\((\d+(?:\.\d+)?), (\d+(?:\.\d+)?)\)\)/);
  return {
    width: app ? Number(app[1]) : undefined,
    height: app ? Number(app[2]) : undefined,
    minWidth: min ? Number(min[1]) : undefined,
    minHeight: min ? Number(min[2]) : undefined,
  };
})();
const gpuiWindow = {
  width: gpuiTheme.get("WINDOW_WIDTH"),
  height: gpuiTheme.get("WINDOW_HEIGHT"),
  minWidth: gpuiTheme.get("WINDOW_MIN_WIDTH"),
  minHeight: gpuiTheme.get("WINDOW_MIN_HEIGHT"),
};
for (const [shell, values] of [
  ["Tauri", tauriWindow],
  ["GPUI", gpuiWindow],
  ["Rune", runeWindow],
  ["NSH", nshWindow],
]) {
  for (const [key, expected] of Object.entries(WINDOW_BASELINE)) {
    if (values[key] !== expected) {
      problems.push(`窗口 ${shell}.${key}=${values[key]}，基线=${expected}`);
    }
  }
}

// ── 圆角 / 字阶 / 色板 token（X-P1-1，2026-12-20）────────────────────────────
// Tauri 参考不参与；GPUI / Rune 锁同心圆角与字阶常量，NSH 按其主题 token 同口径。
const RADIUS_BASELINE = { control: 12, menu: 14, card: 26, pill: 999 };
const TYPE_BASELINE = { caption: 12, body: 15, title: 32, metric: 56 };
const PALETTE_BASELINE = {
  air: "#f3f4f6",
  ink: "#111114",
  titanium: "#63636a",
  titanium2: "#9c9ca3",
  jade: "#1a9e6f",
  ember: "#d9480f",
};
const gpuiRadii = {
  control: gpuiTokens.get("RADIUS"),
  menu: gpuiTokens.get("RADIUS_MENU"),
  card: gpuiTokens.get("RADIUS_CARD"),
  pill: gpuiTokens.get("RADIUS_PILL"),
};
const runeRadii = {
  control: runeTokens.get("RADIUS"),
  menu: runeTokens.get("RADIUS_MENU"),
  card: runeTokens.get("RADIUS_CARD"),
  pill: runeTokens.get("RADIUS_PILL"),
};
const gpuiTypes = {
  caption: gpuiTokens.get("FONT_CAPTION"),
  body: gpuiTokens.get("FONT_SM"),
  title: gpuiTokens.get("FONT_TITLE"),
  metric: gpuiTokens.get("FONT_METRIC"),
};
const runeTypes = {
  caption: runeTokens.get("FONT_CAPTION"),
  body: runeTokens.get("FONT_SM"),
  title: runeTokens.get("FONT_TITLE"),
  metric: runeTokens.get("FONT_METRIC"),
};
for (const [shell, values] of [
  ["GPUI", gpuiRadii],
  ["Rune", runeRadii],
]) {
  for (const [name, expected] of Object.entries(RADIUS_BASELINE)) {
    const got = values[name];
    if (got !== expected) problems.push(`${shell} 圆角 ${name}=${got}，基线=${expected}`);
  }
}
for (const [shell, values] of [
  ["GPUI", gpuiTypes],
  ["Rune", runeTypes],
]) {
  for (const [name, expected] of Object.entries(TYPE_BASELINE)) {
    const got = values[name];
    if (got !== expected) problems.push(`${shell} 字阶 ${name}=${got}，基线=${expected}`);
  }
}

// 色板：GPUI/Rune 源码常量 vs NSH 主题 JSON（light 语义 token）。
const gpuiThemeSrc = read("apps/desktop-gpui/src/theme.rs").split("#[cfg(test)]")[0].toLowerCase();
const runeThemeSrc = read("apps/desktop-rune/src/theme.rs").split("#[cfg(test)]")[0].toLowerCase();
for (const [name, hex] of Object.entries(PALETTE_BASELINE)) {
  const rustHex = hex.slice(1);
  if (!gpuiThemeSrc.includes(`0x${rustHex}`)) problems.push(`GPUI 色板缺 ${name}=${hex}`);
  if (!runeThemeSrc.includes(`0x${rustHex}`)) problems.push(`Rune 色板缺 ${name}=${hex}`);
}
let nshTheme = {};
try {
  nshTheme = JSON.parse(read("apps/desktop-nsh/themes/orbit.json"));
} catch {
  problems.push("NSH 主题 JSON 解析失败：apps/desktop-nsh/themes/orbit.json");
}
const nshCss = nshTheme.cssVars ?? {};
const nshLight = nshCss.light ?? {};
const nshThemeVars = nshCss.theme ?? {};
const px = (v) => {
  const next = v === undefined ? undefined : Number.parseFloat(String(v));
  return Number.isFinite(next) ? next : undefined;
};
const nshRadii = {
  control: px(nshThemeVars["radius-sm"]),
  card: px(nshThemeVars["radius-xl"]),
  pill: px(nshThemeVars["radius-full"]) === 9999 ? 999 : px(nshThemeVars["radius-full"]),
};
for (const [name, expected] of [
  ["control", RADIUS_BASELINE.control],
  ["card", RADIUS_BASELINE.card],
  ["pill", RADIUS_BASELINE.pill],
]) {
  if (nshRadii[name] !== expected) {
    problems.push(`NSH 圆角 ${name}=${nshRadii[name]}，基线=${expected}`);
  }
}
const nshTypes = {
  caption: px(nshThemeVars["text-footnote2"]),
  body: px(nshThemeVars["text-body1"]),
  title: px(nshThemeVars["text-title1"]),
};
for (const [name, expected] of [
  ["caption", TYPE_BASELINE.caption],
  ["body", TYPE_BASELINE.body],
  ["title", TYPE_BASELINE.title],
]) {
  if (nshTypes[name] !== expected) {
    problems.push(`NSH 字阶 ${name}=${nshTypes[name]}，基线=${expected}`);
  }
}
const nshPalette = {
  air: nshLight["surface"],
  ink: nshLight["on-surface"],
  titanium: nshLight["on-surface-variant-summary"],
  titanium2: nshLight["on-surface-variant-actions"],
  jade: nshLight["success"],
  ember: nshLight["error"],
};
for (const [name, expected] of Object.entries(PALETTE_BASELINE)) {
  const got = String(nshPalette[name] ?? "").toLowerCase();
  if (got !== expected) problems.push(`NSH 色板 ${name}=${got || "缺"}，基线=${expected}`);
}

if (problems.length > 0) {
  console.error("[cross-shell-geometry] 失败：");
  for (const problem of problems) console.error(` - ${problem}`);
  process.exit(1);
}

console.log(
  `CROSS_SHELL_GEOMETRY_OK（${names.length} 项几何 × GPUI/Rune + ${names.length}/${
    names.length
  } 项 × NSH；圆角 4 项 + 字阶 4 项 + 色板 6 项 × GPUI/Rune，NSH 圆角 3 项/字阶 3 项/色板 6 项；基线 ${names
    .map((name) => `${name}=${EXPECTED[name]}`)
    .join(" / ")}）`,
);
