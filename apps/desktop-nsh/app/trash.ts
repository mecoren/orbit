// 回收站文案与过期清理口径（对齐 Tauri trash-page.tsx）。
import type { Task } from "./types";

export const TRASH_DAY_MS = 86_400_000;

export interface PurgeExpiredStats {
  purged?: number;
  count?: number;
  guarded?: number;
}

/** 保留档位文案：0 = 永久保留。 */
export function trashRetentionLabel(days: number): string {
  return days === 0 ? "永久保留" : `${days} 天`;
}

function ymdLocal(ms: number): string {
  const d = new Date(ms);
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${d.getFullYear()}-${mm}-${dd}`;
}

/** 单条墓碑的保留期文案：永久 → 删除日期；有档位 → N 天后自动清除 / 即将自动清除。 */
export function trashExpiresLabel(
  task: Pick<Task, "deleted_at">,
  retentionDays: number,
  now = Date.now(),
): string {
  const deletedAt = task.deleted_at ?? 0;
  if (deletedAt <= 0) return "—";
  if (retentionDays === 0) return `删除于 ${ymdLocal(deletedAt)}`;
  const remain = Math.ceil((deletedAt + retentionDays * TRASH_DAY_MS - now) / TRASH_DAY_MS);
  if (remain <= 0) return "即将自动清除";
  return `${remain} 天后自动清除`;
}

/** 回收站页头保留期摘要（GPUI `trash_view.rs` 同文案）。 */
export function trashRetentionSummary(days: number): string {
  return days <= 0 ? "永久保留（不自动清理）" : `${days} 天后自动清理`;
}

/** 清理过期结果文案：如实告知未同步墓碑（guarded）被保留，避免误以为全清。 */
export function purgeExpiredToast(stats: PurgeExpiredStats): string {
  const purged = stats.purged ?? stats.count ?? 0;
  const guarded = stats.guarded ?? 0;
  const guardedHint = guarded > 0 ? `；${guarded} 条因删除尚未同步到云端而保留` : "";
  if (purged === 0) {
    return guarded > 0
      ? `没有可清理的过期任务${guardedHint}`
      : "没有可清理的过期任务：保留期内的任务不会被提前清除";
  }
  return `已清理 ${purged} 条过期任务${guardedHint}`;
}

/** 墓碑排序：最近删除排最前（与 core 列表口径一致，撤销回填时保持顺序）。 */
export function sortTrashRows(rows: Task[]): Task[] {
  return rows
    .slice()
    .sort((a, b) => (b.deleted_at ?? 0) - (a.deleted_at ?? 0) || b.id - a.id);
}
