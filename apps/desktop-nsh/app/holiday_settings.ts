// 日历设置（节假日缓存 / 记账 / 范围补写进度）纯函数：
// 对齐 Tauri `calendar-cache-format.ts` / `holiday-meta.ts` / `use-holiday-progress.ts`，
// 设置页日历分区与日历页 meta 提示共用同一出口，避免各拼各的文案。

import type { HolidayInfo, HolidayMeta, HolidayProgress } from "./types";

/** 按年份补写最早可选择年份（数据源实测有数据的最早年份）。 */
export const HOLIDAY_FETCH_YEAR_MIN = 2013;

/** 可拉取的最晚年份：明年（给 12 月预先缓存次年数据）。 */
export function holidayFetchYearMax(now = new Date()): number {
  return now.getFullYear() + 1;
}

/** 缓存汇总：总数 + 放假/补班拆分 + 覆盖年份倒序。 */
export interface HolidayCacheSummary {
  total: number;
  offDays: number;
  workdays: number;
  years: number[];
}

export function summarizeHolidayCache(list: readonly HolidayInfo[]): HolidayCacheSummary {
  const years = [...new Set(list.map((h) => h.year))].sort((a, b) => b - a);
  let offDays = 0;
  for (const h of list) {
    if (h.is_holiday) offDays += 1;
  }
  return {
    total: list.length,
    offDays,
    workdays: list.length - offDays,
    years,
  };
}

export interface HolidayYearGroup {
  year: number;
  items: HolidayInfo[];
}

/** 按年分组（年份倒序，组内保持 date 升序；调用方传原序即可）。 */
export function groupHolidaysByYear(list: readonly HolidayInfo[]): HolidayYearGroup[] {
  const map = new Map<number, HolidayInfo[]>();
  for (const h of list) {
    const arr = map.get(h.year);
    if (arr != null) arr.push(h);
    else map.set(h.year, [h]);
  }
  return [...map.entries()]
    .sort((a, b) => b[0] - a[0])
    .map(([year, items]) => ({ year, items }));
}

/** YYYY-MM-DD → M月D日（年份由分组头承载，行内不重复；脏串原样返回）。 */
export function holidayMdLabel(date: string): string {
  const [y, m, d] = date.split("-");
  const mm = Number(m);
  const dd = Number(d);
  if (y === undefined || !Number.isInteger(mm) || !Number.isInteger(dd)) {
    return date;
  }
  return `${mm}月${dd}日`;
}

export type HolidayYearRangeResult =
  | { ok: true; start: number; end: number }
  | { ok: false; message: string };

/** 起止年份文本校验：整数、2013 ~ 明年、自动大小排序（对齐 Tauri 年份下拉约束）。 */
export function validateHolidayYearRange(
  startText: string,
  endText: string,
  now = new Date(),
): HolidayYearRangeResult {
  const parse = (text: string): number | null => {
    const trimmed = text.trim();
    if (!/^\d{4}$/.test(trimmed)) return null;
    const n = Number(trimmed);
    return Number.isInteger(n) ? n : null;
  };
  const start = parse(startText);
  const end = parse(endText);
  if (start == null || end == null) {
    return { ok: false, message: "请输入有效年份（4 位数字）" };
  }
  const max = holidayFetchYearMax(now);
  const lo = Math.min(start, end);
  const hi = Math.max(start, end);
  if (lo < HOLIDAY_FETCH_YEAR_MIN || hi > max) {
    return {
      ok: false,
      message: `年份范围需在 ${HOLIDAY_FETCH_YEAR_MIN}–${max} 之间`,
    };
  }
  return { ok: true, start: lo, end: hi };
}

/** 自动更新口径短句（设置页开关说明与日历页 tooltip 共用同一份措辞）。 */
export function holidayAutoLabel(autoEnabled: boolean): string {
  return autoEnabled ? "每月自动更新" : "已关闭每月自动更新";
}

/** 记账时间戳 → `M月d日 HH:mm`；非本年补 `YYYY年` 前缀。 */
export function holidayStampLabel(ms: number, now = new Date()): string {
  const d = new Date(ms);
  const two = (n: number) => n.toString().padStart(2, "0");
  const md = `${d.getMonth() + 1}月${d.getDate()}日 ${two(d.getHours())}:${two(d.getMinutes())}`;
  return d.getFullYear() === now.getFullYear() ? md : `${d.getFullYear()}年${md}`;
}

/** 概览区文案（null = 该行不渲染）。 */
export interface HolidayMetaLines {
  /** 「上次成功更新：…」；从未成功过给兜底文案 */
  lastUpdate: string;
  /** 「上次尝试：…」；仅失败态有值 */
  lastAttempt: string | null;
  /** 「连续失败 N 次（旧缓存保留可用）」；仅失败态有值 */
  failure: string | null;
}

/** 记账 → 概览三行文案（失败才亮出上次尝试与连续失败，与 Tauri 同口径）。 */
export function holidayMetaLines(
  meta: HolidayMeta | null | undefined,
  now = new Date(),
): HolidayMetaLines {
  const failureCount = meta?.failure_count ?? 0;
  return {
    lastUpdate:
      meta != null && meta.last_update_ms > 0
        ? `上次成功更新：${holidayStampLabel(meta.last_update_ms, now)}`
        : "尚未成功更新过",
    lastAttempt:
      failureCount > 0 && meta != null && meta.last_attempt_ms > 0
        ? `上次尝试：${holidayStampLabel(meta.last_attempt_ms, now)}`
        : null,
    failure:
      failureCount > 0 ? `连续失败 ${failureCount} 次（旧缓存保留可用）` : null,
  };
}

/** 日历页 tooltip 尾部补充：失败态才亮出计数，正常态返回空串。 */
export function holidayFailureSuffix(meta: HolidayMeta | null | undefined): string {
  const failureCount = meta?.failure_count ?? 0;
  return failureCount > 0 ? `，连续失败 ${failureCount} 次` : "";
}

/** 进度百分比（0-100）；非逐年阶段返回 null（进度区据此退化为不确定态）。 */
export function holidayProgressPercent(p: HolidayProgress | null): number | null {
  if (p == null || p.phase === "done" || p.phase === "error") return null;
  if (p.phase === "starting") return 0;
  if (p.total <= 0) return null;
  return Math.min(100, Math.round((p.done / p.total) * 100));
}

/** 进度文案（纯函数，供进度区与单测共用）。 */
export function holidayProgressLabel(p: HolidayProgress | null): string {
  if (p == null) return "";
  switch (p.phase) {
    case "starting":
      return `准备更新 ${p.total} 个年份…`;
    case "year": {
      const mark = p.ok ? (p.empty ? "无数据" : "完成") : "失败";
      return `已处理 ${p.done}/${p.total} 年（${p.year} 年 ${mark}）`;
    }
    case "done": {
      if (p.cancelled) return "已取消（已完成的年份保留）";
      const parts = [`成功 ${p.ok}`];
      if (p.failed > 0) parts.push(`失败 ${p.failed}`);
      return `更新完成：${parts.join(" · ")}`;
    }
    case "error":
      return p.message;
  }
}

/** 失败年份列表文案（升序、顿号分隔）；空数组返回空串。 */
export function holidayFailedYearsLabel(years: readonly number[]): string {
  return [...years].sort((a, b) => a - b).join("、");
}
