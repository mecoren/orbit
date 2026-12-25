// 桌面主题预设与自定义主题纯函数（对齐 Tauri color-theme / design-tokens 的 5 套预设 + 自定义色板）。
// NSH 壳以 Apple-inspired token 为基底：预设覆盖关键表面/文字/强调 token，由 ThemeScope 合并进亮暗两套变量；
// 自定义主题 = 基底模式 + 用户强调色（primary/on-primary 对比文字自动选深/白）。

export type ThemeModeChoice = "light" | "dark";

export interface CustomTheme {
  id: string;
  name: string;
  accent: string;
  mode: ThemeModeChoice;
}

export interface ThemePreset {
  id: string;
  label: string;
  mode: ThemeModeChoice;
  accent: string;
  swatches: [string, string];
  /** 覆盖 token；primary/on-primary 由 accent 派生已并入 */
  tokens: Record<string, string>;
}

export const DEFAULT_THEME_PRESET_ID = "default";

const LIGHT_BASE: Record<string, string> = {
  surface: "#f3f4f6",
  "on-surface": "#111114",
  "surface-container": "rgba(255, 255, 255, 0.92)",
  "on-surface-container": "#111114",
  "surface-container-high": "#ffffff",
  "on-surface-container-high": "#111114",
  background: "#f3f4f6",
  foreground: "#111114",
  card: "rgba(255, 255, 255, 0.92)",
  "card-foreground": "#111114",
  popover: "rgba(255, 255, 255, 0.94)",
  "popover-foreground": "#111114",
  muted: "#f4f4f6",
  "muted-foreground": "#9c9ca3",
  secondary: "#f4f4f6",
  "secondary-container": "#f4f4f6",
  accent: "rgba(17, 17, 20, 0.06)",
  "accent-foreground": "#111114",
  border: "rgba(17, 17, 20, 0.07)",
  input: "#f4f4f6",
  outline: "rgba(17, 17, 20, 0.07)",
  "window-background": "#f3f4f6",
  "on-background": "#111114",
  "text-field-background": "#f4f4f6",
  "dialog-background": "#ffffff",
  "bottom-sheet-background": "#ffffff",
  "menu-background": "#fefeff",
};

const DARK_BASE: Record<string, string> = {
  surface: "#0f1013",
  "on-surface": "#f5f5f7",
  "surface-container": "rgba(28, 29, 34, 0.92)",
  "on-surface-container": "#f5f5f7",
  "surface-container-high": "#1c1d22",
  "on-surface-container-high": "#f5f5f7",
  background: "#0f1013",
  foreground: "#f5f5f7",
  card: "rgba(28, 29, 34, 0.92)",
  "card-foreground": "#f5f5f7",
  popover: "rgba(30, 31, 36, 0.94)",
  "popover-foreground": "#f5f5f7",
  muted: "#24252b",
  "muted-foreground": "#6e6e78",
  secondary: "#24252b",
  "secondary-container": "#24252b",
  accent: "rgba(245, 245, 247, 0.08)",
  "accent-foreground": "#f5f5f7",
  border: "rgba(255, 255, 255, 0.08)",
  input: "#24252b",
  outline: "rgba(255, 255, 255, 0.08)",
  "window-background": "#0f1013",
  "on-background": "#f5f5f7",
  "text-field-background": "#24252b",
  "dialog-background": "#1c1d22",
  "bottom-sheet-background": "#1c1d22",
  "menu-background": "#24252b",
};

/** 强调色上的可读文字色（与 format.readableOnColor 同公式，纯函数避免依赖 nsh 运行时）。 */
export function contrastText(hex: string): string {
  if (!/^#[0-9a-f]{6}$/i.test(hex)) return "#ffffff";
  const channel = (start: number) => {
    const value = parseInt(hex.slice(start, start + 2), 16) / 255;
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  const luminance =
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  return luminance > 0.45 ? "#111114" : "#ffffff";
}

/** WCAG 相对亮度对比度（1–21）；用于文字 token 小字可读性回归（≥4.5:1）。 */
export function contrastRatio(foreground: string, background: string): number {
  const channel = (start: number) => {
    const value = parseInt(foreground.slice(start, start + 2), 16) / 255;
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  const bgChannel = (start: number) => {
    const value = parseInt(background.slice(start, start + 2), 16) / 255;
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  const lf = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  const lb = 0.2126 * bgChannel(1) + 0.7152 * bgChannel(3) + 0.0722 * bgChannel(5);
  return (Math.max(lf, lb) + 0.05) / (Math.min(lf, lb) + 0.05);
}

export function accentTokens(accent: string): Record<string, string> {
  return { primary: accent, "on-primary": contrastText(accent) };
}

export function baseTokensForMode(mode: ThemeModeChoice): Record<string, string> {
  return { ...(mode === "light" ? LIGHT_BASE : DARK_BASE) };
}

function makePreset(
  id: string,
  label: string,
  mode: ThemeModeChoice,
  accent: string,
  swatches: [string, string],
  overrides: Record<string, string>,
): ThemePreset {
  return {
    id,
    label,
    mode,
    accent,
    swatches,
    tokens: { ...baseTokensForMode(mode), ...overrides, ...accentTokens(accent) },
  };
}

export const THEME_PRESETS: ThemePreset[] = [
  makePreset("obsidian", "黑曜石", "dark", "#3b82f6", ["#3b82f6", "#0d1018"], {
    surface: "#0d1018",
    "window-background": "#0d1018",
    background: "#0d1018",
    "surface-container": "rgba(24, 28, 39, 0.92)",
    card: "rgba(24, 28, 39, 0.92)",
    "surface-container-high": "#1b2030",
    muted: "#1c2233",
    secondary: "#1c2233",
    "secondary-container": "#1c2233",
    input: "#1c2233",
    "text-field-background": "#1c2233",
    accent: "rgba(148, 163, 255, 0.12)",
    border: "rgba(148, 163, 255, 0.12)",
    outline: "rgba(148, 163, 255, 0.12)",
    "dialog-background": "#181c27",
    "bottom-sheet-background": "#181c27",
    "menu-background": "#1a1d29",
  }),
  makePreset("deep-sea", "深海", "dark", "#38bdf8", ["#38bdf8", "#0b1622"], {
    surface: "#0b1622",
    "window-background": "#0b1622",
    background: "#0b1622",
    "on-surface": "#e6f1ff",
    foreground: "#e6f1ff",
    "on-background": "#e6f1ff",
    "surface-container": "rgba(17, 30, 46, 0.92)",
    card: "rgba(17, 30, 46, 0.92)",
    "card-foreground": "#e6f1ff",
    "on-surface-container": "#e6f1ff",
    "surface-container-high": "#142438",
    muted: "#16283a",
    secondary: "#16283a",
    "secondary-container": "#16283a",
    "muted-foreground": "#7f98b3",
    input: "#16283a",
    "text-field-background": "#16283a",
    accent: "rgba(147, 197, 253, 0.10)",
    "accent-foreground": "#e6f1ff",
    border: "rgba(148, 197, 255, 0.12)",
    outline: "rgba(148, 197, 255, 0.12)",
    "dialog-background": "#101d2e",
    "bottom-sheet-background": "#101d2e",
    "menu-background": "#111d2e",
  }),
  makePreset("twilight", "暮光", "dark", "#f97316", ["#f97316", "#1a1210"], {
    surface: "#1a1210",
    "window-background": "#1a1210",
    background: "#1a1210",
    "on-surface": "#f7ece6",
    foreground: "#f7ece6",
    "on-background": "#f7ece6",
    "surface-container": "rgba(34, 24, 20, 0.92)",
    card: "rgba(34, 24, 20, 0.92)",
    "card-foreground": "#f7ece6",
    "on-surface-container": "#f7ece6",
    "surface-container-high": "#2a1c17",
    muted: "#2e201b",
    secondary: "#2e201b",
    "secondary-container": "#2e201b",
    "muted-foreground": "#a68a7d",
    input: "#2e201b",
    "text-field-background": "#2e201b",
    accent: "rgba(255, 180, 130, 0.10)",
    "accent-foreground": "#f7ece6",
    border: "rgba(255, 190, 150, 0.12)",
    outline: "rgba(255, 190, 150, 0.12)",
    "dialog-background": "#221814",
    "bottom-sheet-background": "#221814",
    "menu-background": "#221814",
  }),
  makePreset("emerald-night", "翡翠夜", "dark", "#10b981", ["#10b981", "#0c1612"], {
    surface: "#0c1612",
    "window-background": "#0c1612",
    background: "#0c1612",
    "on-surface": "#e6f6ef",
    foreground: "#e6f6ef",
    "on-background": "#e6f6ef",
    "surface-container": "rgba(16, 32, 26, 0.92)",
    card: "rgba(16, 32, 26, 0.92)",
    "card-foreground": "#e6f6ef",
    "on-surface-container": "#e6f6ef",
    "surface-container-high": "#13261e",
    muted: "#172a20",
    secondary: "#172a20",
    "secondary-container": "#172a20",
    "muted-foreground": "#7a9c8c",
    input: "#172a20",
    "text-field-background": "#172a20",
    accent: "rgba(160, 255, 210, 0.08)",
    "accent-foreground": "#e6f6ef",
    border: "rgba(160, 255, 210, 0.12)",
    outline: "rgba(160, 255, 210, 0.12)",
    "dialog-background": "#10201a",
    "bottom-sheet-background": "#10201a",
    "menu-background": "#10201a",
  }),
  makePreset("daylight", "日光", "light", "#2563eb", ["#2563eb", "#f8f7f4"], {
    surface: "#f8f7f4",
    "window-background": "#f8f7f4",
    background: "#f8f7f4",
    "on-surface": "#1f1c16",
    foreground: "#1f1c16",
    "on-background": "#1f1c16",
    "surface-container": "rgba(255, 255, 255, 0.95)",
    card: "rgba(255, 255, 255, 0.95)",
    "card-foreground": "#1f1c16",
    "on-surface-container": "#1f1c16",
    "surface-container-high": "#ffffff",
    muted: "#f1efe9",
    secondary: "#f1efe9",
    "secondary-container": "#f1efe9",
    "muted-foreground": "#8a8378",
    input: "#f1efe9",
    "text-field-background": "#f1efe9",
    accent: "rgba(60, 50, 30, 0.06)",
    "accent-foreground": "#1f1c16",
    border: "rgba(60, 50, 30, 0.10)",
    outline: "rgba(60, 50, 30, 0.10)",
    "dialog-background": "#ffffff",
    "bottom-sheet-background": "#ffffff",
    "menu-background": "#ffffff",
  }),
];

export function presetTokens(id: string): Record<string, string> | null {
  const preset = THEME_PRESETS.find((row) => row.id === id);
  return preset != null ? { ...preset.tokens } : null;
}

export function customThemeTokens(theme: CustomTheme): Record<string, string> {
  return { ...baseTokensForMode(theme.mode), ...accentTokens(theme.accent) };
}
