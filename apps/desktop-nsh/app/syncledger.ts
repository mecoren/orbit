// 同步账本展示纯函数（对齐 Tauri lib/sync-status.ts）：远端桶索引快照 → 展示行。
// 表名升序；桶内按桶键升序（数字桶号先按数值比较，避免 10 排在 2 前）。

export interface SyncLedgerModule {
  table: string;
  buckets: number;
  entries: { key: string; fp: string }[];
}

/** 指纹摘要：sha256 hex 前 8 位 */
export function shortFingerprint(fp: string): string {
  return fp.length > 8 ? fp.slice(0, 8) : fp;
}

export function syncLedgerModules(
  snapshot: Record<string, Record<string, string>>,
): SyncLedgerModule[] {
  return Object.keys(snapshot)
    .sort()
    .map((table) => {
      const buckets = snapshot[table] ?? {};
      const keys = Object.keys(buckets).sort((a, b) => {
        const na = Number(a);
        const nb = Number(b);
        if (Number.isFinite(na) && Number.isFinite(nb)) return na - nb;
        return a.localeCompare(b);
      });
      return {
        table,
        buckets: keys.length,
        entries: keys.map((key) => ({ key, fp: shortFingerprint(buckets[key]) })),
      };
    });
}

/** 跨表桶总数 */
export function countBuckets(snapshot: Record<string, Record<string, string>>): number {
  return Object.values(snapshot).reduce((sum, bucket) => sum + Object.keys(bucket).length, 0);
}

/** 逻辑时钟毫秒 → 展示文案；0 = 从未推进（首轮全量 / 从未成功同步） */
export function formatClockMs(value: number | null | undefined): string {
  if (!value || value <= 0) return "未推进";
  const d = new Date(value);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}
