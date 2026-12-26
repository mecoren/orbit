// 节假日按日期索引（纯函数）：日历月/年视图与 holidayOn 共用同一份 Map，
// 把逐格线性扫列表改为 O(1) 查表；重复日期保留首条，与 Array.find 语义一致。

export interface DatedHoliday {
  date: string;
}

export function buildHolidayMap<T extends DatedHoliday>(list: readonly T[]): Map<string, T> {
  const map = new Map<string, T>();
  for (const row of list) {
    if (!map.has(row.date)) map.set(row.date, row);
  }
  return map;
}

/** 毫秒时间戳 → 本地日界 YYYY-MM-DD（与日历 ymd() 同口径）。 */
export function holidayDateKey(dayMs: number): string {
  const date = new Date(dayMs);
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(
    date.getDate(),
  ).padStart(2, "0")}`;
}

export function lookupHoliday<T>(
  map: ReadonlyMap<string, T>,
  dayMs: number,
): T | null {
  return map.get(holidayDateKey(dayMs)) ?? null;
}
