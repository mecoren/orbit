// 今日工作量容量（对齐 Tauri shared/capacity.ts）：
// 今日排程量 = 今日截止且未完成任务的预计时长合计（未设/非正时长不计，逾期不计）；
// 预算 = 用户配置分钟数（null/非正 = 未设，不做超载判定）；档位 ok < 80% tight < 100% over。
import type { Task } from "./types";
import { DAY, localDayZero } from "./format";

export const DEFAULT_CAPACITY_MINUTES = 480;
const TIGHT_RATIO = 0.8;

export type CapacityLevel = "ok" | "tight" | "over" | "unknown";

export interface CapacityStatus {
  level: CapacityLevel;
  overBy: number;
}

/** 预算输入解析：空白/非法/非正 → null（视同未设）。 */
export function parseCapacityBudget(raw: string | null | undefined): number | null {
  if (raw == null) return null;
  const trimmed = String(raw).trim();
  if (trimmed === "") return null;
  const value = Number(trimmed);
  return Number.isFinite(value) && value > 0 ? Math.round(value) : null;
}

/** 今日排程量（分钟）：今日截止（本地日界）且未完成任务的 duration_minutes 之和。 */
export function todayLoadMinutes(tasks: Task[], nowMs = Date.now()): number {
  const dayStart = localDayZero(nowMs);
  const dayEnd = dayStart + DAY;
  let sum = 0;
  for (const task of tasks) {
    if (task.done !== 0 || task.due_date == null) continue;
    if (task.due_date < dayStart || task.due_date >= dayEnd) continue;
    const minutes = task.duration_minutes ?? 0;
    if (minutes > 0) sum += minutes;
  }
  return sum;
}

/** 今日已达成数：完成时刻落在本地今日窗口内的任务数。 */
export function doneTodayCount(tasks: Task[], nowMs = Date.now()): number {
  const dayStart = localDayZero(nowMs);
  const dayEnd = dayStart + DAY;
  let count = 0;
  for (const task of tasks) {
    if (task.done === 0 || task.done_at == null) continue;
    if (task.done_at >= dayStart && task.done_at < dayEnd) count += 1;
  }
  return count;
}

export function capacityStatus(
  loadMinutes: number,
  budgetMinutes: number | null,
): CapacityStatus {
  if (budgetMinutes == null || budgetMinutes <= 0) {
    return { level: "unknown", overBy: 0 };
  }
  if (loadMinutes >= budgetMinutes) {
    return { level: "over", overBy: Math.max(0, loadMinutes - budgetMinutes) };
  }
  return {
    level: loadMinutes / budgetMinutes >= TIGHT_RATIO ? "tight" : "ok",
    overBy: 0,
  };
}

/** 分钟 → 短文案（480→"8h"，510→"8h30m"，45→"45m"；负值归 0m）。 */
export function formatMinutesShort(minutes: number): string {
  const value = Math.max(0, Math.round(minutes));
  const hours = Math.floor(value / 60);
  const rest = value % 60;
  if (hours === 0) return `${rest}m`;
  return rest === 0 ? `${hours}h` : `${hours}h${rest}m`;
}

/** 容量提示文案（对齐 Tauri capacityHint）。 */
export function capacityHint(loadMinutes: number, budgetMinutes: number | null): string {
  const load = formatMinutesShort(loadMinutes);
  const status = capacityStatus(loadMinutes, budgetMinutes);
  if (status.level === "unknown") return `今日已排 ${load}`;
  if (status.level === "over") {
    return status.overBy > 0
      ? `今日已排 ${load} · 超出 ${formatMinutesShort(status.overBy)}`
      : `今日已排 ${load} · 已排满`;
  }
  return `今日已排 ${load} / 预算 ${formatMinutesShort(budgetMinutes!)}`;
}
