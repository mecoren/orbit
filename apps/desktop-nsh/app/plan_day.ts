// 规划今天（day plan）展示纯函数与选项表：对齐 Tauri PlanDayDialog 口径。
import type { DayPlan } from "./types";

/** 作息时刻档：00:00 → 23:30 每 30 分钟一档（48 档）。 */
export const DAY_PLAN_TIME_OPTIONS: number[] = Array.from({ length: 48 }, (_, i) => i * 30);
export const DAY_PLAN_GRANULARITY_OPTIONS = [5, 10, 15, 30, 60];
export const DAY_PLAN_DEFAULT_MINUTES_OPTIONS = [15, 30, 45, 60, 90, 120];

export function formatPlanMinutes(minutes: number): string {
  const h = Math.floor(minutes / 60) % 24;
  const m = minutes % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

function hhmmLocal(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** 建议时段：HH:mm – HH:mm。 */
export function formatPlanSlotRange(startMs: number, endMs: number): string {
  return `${hhmmLocal(startMs)} – ${hhmmLocal(endMs)}`;
}

/** 容量摘要：剩余可排 / 候选总量。 */
export function planDayCapacityLabel(plan: Pick<DayPlan, "capacity_minutes" | "load_minutes"> | null): string {
  if (plan == null) return "正在计算…";
  return `剩余可排 ${plan.capacity_minutes} 分钟 · 候选 ${plan.load_minutes} 分钟`;
}

/** 超载提示文案；未超载或没有可排任务返回 null。 */
export function planDayOverloadWarning(
  plan: Pick<DayPlan, "capacity_minutes" | "load_minutes" | "overloaded" | "slots"> | null,
): string | null {
  if (plan == null || !plan.overloaded) return null;
  const over = Math.max(0, plan.load_minutes - plan.capacity_minutes);
  return `候选总量超出今日剩余容量 ${over} 分钟——建议把低优先级项移到明天。`;
}

/** 空态提示：完全没有候选项时给出引导，仅未排入时沿用未排入区。 */
export function planDayEmptyHint(plan: Pick<DayPlan, "slots" | "unscheduled"> | null): string {
  if (plan != null && plan.slots.length === 0 && plan.unscheduled.length === 0) {
    return "没有可规划的任务：给任务设置截止日期、加入我的一天或填写预计时长后，这里会给出排程建议";
  }
  return "今天没有可排的任务";
}
