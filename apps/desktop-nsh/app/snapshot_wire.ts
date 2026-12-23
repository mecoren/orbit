// 首屏紧凑快照线格式的 JS 解码（纯函数）：与 service.rs `COMPACT_TASK_COLUMNS` /
// `CompactTask` 的 17 列固定列序一一对应。可空列在 wire 上用 0 / "" 哨兵表示，
// 状态编码为 0 待办 / 1 进行中 / 2 已完成；解码按原语义还原（null / 状态串）。
import type { Task } from "./types";

export function decodeCompactTasks(rows: unknown[][]): Task[] {
  const out = new Array<Task>(rows.length);
  for (let i = 0; i < rows.length; i += 1) {
    const r = rows[i];
    const statusCode = r[5];
    out[i] = {
      id: r[0] as number,
      title: r[1] as string,
      description: (r[2] as string) || null,
      project_id: (r[3] as number) || null,
      priority: r[4] as number,
      status:
        statusCode === 1
          ? "doing"
          : statusCode === 2
            ? "done"
            : statusCode === "doing" || statusCode === "done"
              ? statusCode
              : "pending",
      done: r[6] as number,
      done_at: (r[7] as number) || null,
      due_date: (r[8] as number) || null,
      start_date: (r[9] as number) || null,
      repeat_mode: r[10] as number,
      position: r[11] as number,
      is_favorite: r[12] as number,
      my_day_date: (r[13] as number) || null,
      duration_minutes: (r[14] as number) || null,
      created_at: r[15] as number,
      updated_at: r[16] as number,
    };
  }
  rows.length = 0;
  return out;
}
