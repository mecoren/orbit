// 本地时区日期格式化：日界与 orbit-core（chrono::Local）同口径。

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

export function isOverdue(due: number | null | undefined, today: number): boolean {
  return due != null && localDayZero(due) < today;
}

/** 优先级档位（0=无，1 最低 … 5 最高），与桌面 PRIORITY_COLOR 同源。 */
export const PRIORITY_COLOR: Record<number, string> = {
  0: "#d1d5db",
  1: "#6b7280",
  2: "#3b82f6",
  3: "#f59e0b",
  4: "#ef4444",
  5: "#dc2626",
};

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
