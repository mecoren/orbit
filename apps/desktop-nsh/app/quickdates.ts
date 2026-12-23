// 快捷日期/时间选项（对齐 Tauri lib/quick-dates.ts）：
// 日期级今天/明天/下周；时间级一小时后/今天晚些时候 22:00/明天 09:00/下周一 09:00；
// 提醒相对截止档 09:00 与前推 1h/30m/15m；结束时预设复用时间块起算口径。
export interface QuickDateOption {
  key: string;
  label: string;
  hint: string;
  value: Date;
}

const MINUTE_MS = 60_000;
const WEEKDAY_SHORT = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

function at(day: Date, hour: number, minute = 0): Date {
  const next = new Date(day.getFullYear(), day.getMonth(), day.getDate(), hour, minute, 0, 0);
  return next;
}

function addDays(day: Date, delta: number): Date {
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() + delta);
}

/** 下周一（今天为周一也取下周一）。 */
function nextMonday(now: Date, hour = 0, minute = 0): Date {
  const delta = ((8 - now.getDay()) % 7) || 7;
  return at(addDays(now, delta), hour, minute);
}

function weekday(day: Date): string {
  return WEEKDAY_SHORT[day.getDay()] ?? "";
}

function hm(day: Date): string {
  return `${String(day.getHours()).padStart(2, "0")}:${String(day.getMinutes()).padStart(2, "0")}`;
}

/** 日期级快捷项：今天 / 明天 / 下周（下周一 00:00）。 */
export function buildQuickDateOptions(now: Date = new Date()): QuickDateOption[] {
  const tomorrow = addDays(now, 1);
  const nextMon = nextMonday(now);
  return [
    { key: "today", label: "今天", hint: weekday(now), value: at(now, 0) },
    { key: "tomorrow", label: "明天", hint: weekday(tomorrow), value: at(tomorrow, 0) },
    { key: "nextWeek", label: "下周", hint: weekday(nextMon), value: nextMon },
  ];
}

/** 提醒「截止当天」锚定时刻：09:00（与 Tauri 同口径）。 */
export const REMINDER_DUE_HOUR = 9;

/** 相对截止提醒档（截止当天 09:00 / 前推 1h·30m·15m）；无截止返回空数组。 */
export function buildReminderDueOptions(
  dueMs: number | null | undefined,
): QuickDateOption[] {
  if (dueMs == null || !Number.isFinite(dueMs)) return [];
  const due = new Date(dueMs);
  const day9 = at(due, REMINDER_DUE_HOUR);
  const before = (minutes: number) => new Date(dueMs - minutes * MINUTE_MS);
  const raw: QuickDateOption[] = [
    {
      key: "dueDay9",
      label: `截止当天 ${String(REMINDER_DUE_HOUR).padStart(2, "0")}:00`,
      hint: hm(day9),
      value: day9,
    },
    { key: "dueBefore1h", label: "截止前 1 小时", hint: hm(before(60)), value: before(60) },
    { key: "dueBefore30m", label: "截止前 30 分钟", hint: hm(before(30)), value: before(30) },
    { key: "dueBefore15m", label: "截止前 15 分钟", hint: hm(before(15)), value: before(15) },
  ];
  const seen = new Set<number>();
  return raw.filter((option) => {
    const time = option.value.getTime();
    if (seen.has(time)) return false;
    seen.add(time);
    return true;
  });
}

/** 本地时刻是否带时刻部分（非零时/分/秒/毫秒）。 */
export function hasTimePart(ms: number | null | undefined): boolean {
  if (ms == null) return false;
  const d = new Date(ms);
  return (
    d.getHours() !== 0 ||
    d.getMinutes() !== 0 ||
    d.getSeconds() !== 0 ||
    d.getMilliseconds() !== 0
  );
}

/**
 * 「结束时」提醒预设：start 带时刻 + 显式时长 → start+时长；否则 due 带时刻 → due；
 * 无显式时长/时刻 → null（不按默认 30 分钟捏占位）。
 */
export function reminderEndMs(input: {
  start_date?: number | null;
  due_date?: number | null;
  duration_minutes?: number | null;
}): number | null {
  const { start_date: start, due_date: due, duration_minutes: dur } = input;
  if (
    typeof start === "number" &&
    Number.isFinite(start) &&
    hasTimePart(start) &&
    typeof dur === "number" &&
    dur > 0
  ) {
    return start + dur * MINUTE_MS;
  }
  if (typeof due === "number" && Number.isFinite(due) && hasTimePart(due)) {
    return due;
  }
  return null;
}

/** 日期时间级快捷项：一小时后 / 今天晚些时候（22:00，过时隐藏） / 明天 09:00 / 下周一 09:00。 */
export function buildQuickDateTimeOptions(now: Date = new Date()): QuickDateOption[] {
  const in1h = new Date(now.getTime() + 3_600_000);
  const tonight = at(now, 22);
  const tomorrow9 = at(addDays(now, 1), 9);
  const nextMon9 = nextMonday(now, 9);
  const options: QuickDateOption[] = [
    { key: "in1h", label: "一小时后", hint: hm(in1h), value: in1h },
  ];
  if (now.getTime() < tonight.getTime()) {
    options.push({ key: "tonight", label: "今天晚些时候", hint: "22:00", value: tonight });
  }
  options.push(
    {
      key: "tomorrow",
      label: "明天",
      hint: `${weekday(tomorrow9)}, 09:00`,
      value: tomorrow9,
    },
    {
      key: "nextWeek",
      label: "下周",
      hint: `${weekday(nextMon9)}, 09:00`,
      value: nextMon9,
    },
  );
  return options;
}

/** 提醒快捷档分组：relative（结束时 + 相对截止）与 general（通用时间档，按同刻去重）。 */
export function buildReminderOptionGroups(input: {
  now?: Date;
  dueMs?: number | null;
  endMs?: number | null;
}): { relative: QuickDateOption[]; general: QuickDateOption[] } {
  const base = buildReminderDueOptions(input.dueMs);
  let relative = base;
  if (input.endMs != null && Number.isFinite(input.endMs)) {
    const end = new Date(input.endMs);
    const seen = new Set<number>([input.endMs]);
    relative = [
      { key: "endAt", label: "结束时", hint: hm(end), value: end },
      ...base.filter((option) => {
        const time = option.value.getTime();
        if (seen.has(time)) return false;
        seen.add(time);
        return true;
      }),
    ];
  }
  const seen = new Set(relative.map((option) => option.value.getTime()));
  const general = buildQuickDateTimeOptions(input.now ?? new Date()).filter((option) => {
    const time = option.value.getTime();
    if (seen.has(time)) return false;
    seen.add(time);
    return true;
  });
  return { relative, general };
}
