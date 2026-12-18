// 任务重复规则纯函数（对齐 Tauri shared/repeat.ts 的核心口径）：
// mode：0=不重复 1=按天 2=按周 3=按月 4=按年；after=间隔数（≥1）。
// 周重复用星期几位掩码（bit0=周一 … bit6=周日）；月重复支持按日号或按第 N 个星期 X。
export const REPEAT_MODE = {
  NONE: 0,
  DAILY: 1,
  WEEKLY: 2,
  MONTHLY: 3,
  YEARLY: 4,
} as const;

export const REPEAT_MONTH_MODE = { DAY: 0, NTH: 1 } as const;

/** repeat_nth_week 取值：1-5=第 N 个，6=最后一个，0=未指定 */
export const REPEAT_NTH_LAST = 6;

const NTH_WEEK_LABEL: Record<number, string> = {
  1: "第 1 个",
  2: "第 2 个",
  3: "第 3 个",
  4: "第 4 个",
  5: "第 5 个",
  [REPEAT_NTH_LAST]: "最后一个",
};

/** 星期几位掩码 chips（bit0=周一 … bit6=周日；与 Rust weekday_bit 对齐） */
export const WEEKDAY_CHIPS = [
  { bit: 1, label: "一" },
  { bit: 2, label: "二" },
  { bit: 4, label: "三" },
  { bit: 8, label: "四" },
  { bit: 16, label: "五" },
  { bit: 32, label: "六" },
  { bit: 64, label: "日" },
] as const;

/** 星期几位掩码 → 「一三五」式短标签 */
export function weekdayMaskLabel(mask: number): string {
  if (mask === 0) return "";
  const names = ["一", "二", "三", "四", "五", "六", "日"];
  const parts: string[] = [];
  for (let i = 0; i < 7; i += 1) {
    if ((mask & (1 << i)) !== 0) parts.push(names[i]);
  }
  return parts.join("");
}

/** 掩码最低位对应的星期（周一=0 … 周日=6；0 掩码返回 null） */
export function firstWeekdayInMask(mask: number): number | null {
  for (let bit = 0; bit < 7; bit += 1) {
    if ((mask & (1 << bit)) !== 0) return bit;
  }
  return null;
}

/** 序数标签（nth=6 → "最后一个"，其余 "第 N 个"；非法返回 null） */
export function nthWeekLabel(nth: number): string | null {
  return NTH_WEEK_LABEL[nth] ?? null;
}

/** 本地日期戳（ms）对应的星期几位（周一=1 … 周日=64） */
export function weekdayBitForMs(ms: number): number {
  const day = new Date(ms).getDay(); // 0=周日 … 6=周六
  return 1 << ((day + 6) % 7);
}

export interface RepeatExt {
  weekdays?: number;
  endType?: number;
  endParam?: number;
  fromDone?: number;
  monthMode?: number;
  nthWeek?: number;
}

/** 规则中文标签（详情字段 / 预览共用）。 */
export function repeatLabel(mode: number, after: number, ext?: RepeatExt): string {
  const n = Math.max(1, after || 1);
  let base: string;
  switch (mode) {
    case REPEAT_MODE.DAILY:
      base = n === 1 ? "每天" : `每 ${n} 天`;
      break;
    case REPEAT_MODE.WEEKLY: {
      const weekdays = ext?.weekdays ?? 0;
      if (weekdays !== 0) {
        base = n === 1 ? `每周${weekdayMaskLabel(weekdays)}` : `每 ${n} 周${weekdayMaskLabel(weekdays)}`;
      } else {
        base = n === 1 ? "每周" : `每 ${n} 周`;
      }
      break;
    }
    case REPEAT_MODE.MONTHLY: {
      const nthLabel =
        ext?.monthMode === REPEAT_MONTH_MODE.NTH ? nthWeekLabel(ext?.nthWeek ?? 0) : null;
      const day = nthLabel != null ? firstWeekdayInMask(ext?.weekdays ?? 0) : null;
      if (nthLabel != null && day != null) {
        const dayName = ["一", "二", "三", "四", "五", "六", "日"][day];
        base =
          n === 1
            ? `每月${nthLabel}周${dayName}`
            : `每 ${n} 个月${nthLabel}周${dayName}`;
      } else {
        base = n === 1 ? "每月" : `每 ${n} 个月`;
      }
      break;
    }
    case REPEAT_MODE.YEARLY:
      base = n === 1 ? "每年" : `每 ${n} 年`;
      break;
    default:
      return "不重复";
  }
  const suffix: string[] = [];
  if (ext?.fromDone) suffix.push("按完成日");
  if (ext?.endType === 2 && ext.endParam && ext.endParam > 0) suffix.push(`剩 ${ext.endParam} 次`);
  if (ext?.endType === 1 && ext.endParam) {
    const date = new Date(ext.endParam);
    const pad = (value: number) => String(value).padStart(2, "0");
    suffix.push(`至 ${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`);
  }
  return suffix.length > 0 ? `${base}（${suffix.join("，")}）` : base;
}
