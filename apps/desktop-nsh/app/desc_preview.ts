// 描述悬停预览延迟档（对齐 Tauri shared/desc-preview-pref.ts）：
// 默认 800ms 防呆；设置页给五档，读取端容错归一化，避免损坏偏好把 tooltip 延迟成 NaN。

export const DESC_PREVIEW_DELAY_DEFAULT = 800;
export const DESC_PREVIEW_DELAY_MIN = 0;
export const DESC_PREVIEW_DELAY_MAX = 60_000;

export const DESC_PREVIEW_DELAY_CHOICES = [
  { ms: 300, label: "0.3 秒" },
  { ms: 500, label: "0.5 秒" },
  { ms: 800, label: "0.8 秒（默认）" },
  { ms: 1500, label: "1.5 秒" },
  { ms: 3000, label: "3 秒" },
] as const;

/** 持久化值 → 合法延迟毫秒；缺省/非法/越界一律回默认 800ms（与 Tauri 读取端同口径）。 */
export function normalizeDescPreviewDelay(value: string | number | null | undefined): number {
  if (value == null || value === "") return DESC_PREVIEW_DELAY_DEFAULT;
  const n = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(n) || n < DESC_PREVIEW_DELAY_MIN || n > DESC_PREVIEW_DELAY_MAX) {
    return DESC_PREVIEW_DELAY_DEFAULT;
  }
  return Math.round(n);
}

/** 当前延迟的展示文案；命中档位用档位名，自定义值回退「N 毫秒」。 */
export function descPreviewDelayLabel(ms: number): string {
  const normalized = normalizeDescPreviewDelay(ms);
  return (
    DESC_PREVIEW_DELAY_CHOICES.find((choice) => choice.ms === normalized)?.label ??
    `${normalized} 毫秒`
  );
}
