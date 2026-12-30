// 本地时区日期格式化：日界与 orbit-core（chrono::Local）同口径。
import { token } from "nsh";

export const DAY = 86_400_000;

export function localDayZero(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

export function todayZeroMs(): number {
  return localDayZero(Date.now());
}

const WEEK = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

/** 截止日期口语化：逾期 / 今天 / 明天 / 周X / M月D日 / YYYY年M月D日。 */
export function formatDue(due: number | null | undefined, today: number): string {
  if (due == null) return "";
  const dueDay = localDayZero(due);
  const diff = Math.round((dueDay - today) / DAY);
  if (diff < 0) {
    if (diff === -1) return "昨天";
    return `${-diff}天前`;
  }
  if (diff === 0) return "今天";
  if (diff === 1) return "明天";
  if (diff === 2) return "后天";
  if (diff < 7) return WEEK[new Date(due).getDay()];
  const d = new Date(due);
  const now = new Date(today);
  if (d.getFullYear() !== now.getFullYear()) {
    return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`;
  }
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}

export function formatDueTime(due: number | null | undefined): string {
  if (due == null) return "";
  const d = new Date(due);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

export function formatDateTime(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** 解析本地时区 `YYYY-MM-DD HH:mm`（与 GPUI 提醒编辑器同格式）；非法/溢出返回 null。 */
export function parseLocalDateTime(raw: string): number | null {
  const match = /^(\d{4})-(\d{1,2})-(\d{1,2})[ T](\d{1,2}):(\d{2})$/.exec(raw.trim());
  if (!match) return null;
  const [year, month, day, hour, minute] = match.slice(1).map(Number);
  if (month < 1 || month > 12 || day < 1 || day > 31 || hour > 23 || minute > 59) return null;
  const date = new Date(year, month - 1, day, hour, minute, 0, 0);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day ||
    date.getHours() !== hour ||
    date.getMinutes() !== minute
  ) {
    return null;
  }
  return date.getTime();
}

/** 持续提醒间隔文案（分钟/小时，与 GPUI `format_constant_interval` 同口径）。 */
export function formatConstantInterval(ms: number): string {
  const minutes = Math.max(1, Math.round((ms ?? 0) / 60_000));
  if (minutes % 60 === 0) return `每 ${minutes / 60} 小时`;
  return `每 ${minutes} 分钟`;
}

export function isOverdue(due: number | null | undefined, today: number): boolean {
  return due != null && localDayZero(due) < today;
}

function parseHexRgb(hex: string): [number, number, number] {
  const raw = hex.trim().replace(/^#/, "");
  if (raw.length !== 6) return [0, 0, 0];
  return [
    parseInt(raw.slice(0, 2), 16),
    parseInt(raw.slice(2, 4), 16),
    parseInt(raw.slice(4, 6), 16),
  ];
}

function mixHex(a: string, b: string, t: number): string {
  const [ar, ag, ab] = parseHexRgb(a);
  const [br, bg, bb] = parseHexRgb(b);
  const channel = (x: number, y: number) =>
    Math.round(x + (y - x) * t)
      .toString(16)
      .padStart(2, "0");
  return `#${channel(ar, br)}${channel(ag, bg)}${channel(ab, bb)}`;
}

function isDarkTheme(): boolean {
  return token("background").toLowerCase() === "#0e0e10";
}

/** 标签浅底（对齐 GPUI `Palette::tag_bg`）：浅色 12% / 深色 10% 混入卡片面。 */
export function tagBg(hex: string): string {
  return mixHex(token("card"), hex, isDarkTheme() ? 0.1 : 0.12);
}

/** 标签深字（对齐 GPUI `Palette::tag_fg`）：向正文墨色收 34% / 45%。 */
export function tagFg(hex: string): string {
  return mixHex(hex, token("foreground"), isDarkTheme() ? 0.45 : 0.34);
}

/**
 * 优先级档位色（0=无，1 最低 … 5 最高）：全部取主题 token，
 * 亮/暗与强调色切换下自动跟随（旧静态 hex 的 #111114 在暗色卡面上不可见）。
 */
export function priorityColor(priority: number): string {
  switch (priority) {
    case 0:
      return token("border");
    case 1:
      return token("titanium-2");
    case 2:
      return token("titanium");
    case 3:
      return token("ink");
    case 4:
      return token("ember");
    case 5:
      return token("destructive");
    default:
      return token("titanium-2");
  }
}

export const PRIORITY_LABEL: Record<number, string> = {
  0: "无",
  1: "低",
  2: "中",
  3: "高",
  4: "紧急",
  5: "最高",
};

export function clampText(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max)}…` : text;
}

/** 强调色上的可读文字色：按 sRGB 相对亮度选深字/白字，避免浅色强调色配白字。 */
export function readableOnColor(hex: string): string {
  const channel = (start: number) => {
    const v = parseInt(hex.slice(start, start + 2), 16) / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  if (!/^#[0-9a-f]{6}$/i.test(hex)) return "#ffffff";
  const luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  return luminance > 0.45 ? "#1a1a1a" : "#ffffff";
}
