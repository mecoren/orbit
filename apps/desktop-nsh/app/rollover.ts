// 逾期一键顺延（对齐 Tauri shared/rollover-overdue.ts）：
// 只做「算计划」——挑出逾期未完成行，按 rescheduleDue 同口径（保时刻 / 零点归 18:00）
// 计算顺延目标；写库与撤销由 store 的 rolloverOverdue 消费。

import { localDayZero } from "./format";
import { rescheduleDue } from "./drag";
import type { Task } from "./types";

/** 顺延落点档：今天 / 明天。 */
export type RolloverPreset = "today" | "tomorrow";

/** 目标日（本地零点毫秒）：today=当天，tomorrow=次日（按日历日推进，DST 安全）。 */
export function rolloverTargetDay(preset: RolloverPreset, nowMs = Date.now()): number {
  const day = new Date(localDayZero(nowMs));
  if (preset === "tomorrow") day.setDate(day.getDate() + 1);
  return day.getTime();
}

export interface RolloverPlan {
  task: Task;
  next: number;
}

/**
 * 计算顺延计划：只挑「逾期且未完成」（按本地日界，与列表「逾期」分组/行内徽标同口径）
 * 的行；每行目标截止 = rescheduleDue(原 due, 目标日)，无变化（同日）丢弃。
 */
export function planOverdueRollover(
  tasks: readonly Task[],
  preset: RolloverPreset,
  nowMs = Date.now(),
): RolloverPlan[] {
  const today = localDayZero(nowMs);
  const target = rolloverTargetDay(preset, nowMs);
  const plan: RolloverPlan[] = [];
  for (const task of tasks) {
    if (task.done !== 0 || task.due_date == null) continue;
    if (localDayZero(task.due_date) >= today) continue;
    const next = rescheduleDue(task.due_date, target);
    if (next == null) continue;
    plan.push({ task, next });
  }
  return plan;
}
