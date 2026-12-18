// 提醒推迟（snooze）纯函数：对齐 Tauri shared/reminder-snooze.ts 锚点口径。
// 锚点取 max(原 remind_at, now)：未过期按原时刻加偏移（整点后第 n 个偏移），
// 过期很久后点击不至于落回过去导致下一轮轮询立刻再响。

export const SNOOZE_PRESETS = [10, 30, 60] as const;

export function snoozeLabel(minutes: number): string {
  return minutes === 60 ? "1 小时" : `${minutes} 分钟`;
}

export function snoozeTargetMs(
  remindAt: number | null | undefined,
  minutes: number,
  now = Date.now(),
): number {
  return Math.max(remindAt ?? 0, now) + minutes * 60_000;
}
