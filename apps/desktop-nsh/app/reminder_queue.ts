// 到期提醒应用内 toast 队列（有界 + 去重；系统通知仍逐条发送，不因 toast 被阻塞）。

export const REMINDER_QUEUE_LIMIT = 20;

export interface ReminderQueueItem {
  id: number;
  remind_at: number;
}

export function reminderQueueKey(row: ReminderQueueItem): string {
  return `${row.id}:${row.remind_at}`;
}

/** 追加一条到期提醒；同铃同时刻去重；超上限丢最旧（保留最新）。 */
export function appendReminderQueue<T extends ReminderQueueItem>(
  queue: T[],
  row: T,
  limit = REMINDER_QUEUE_LIMIT,
): T[] {
  const key = reminderQueueKey(row);
  const rest = queue.filter((item) => reminderQueueKey(item) !== key);
  const next = [...rest, row];
  return next.length > limit ? next.slice(next.length - limit) : next;
}
