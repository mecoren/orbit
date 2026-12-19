// 同步进度展示纯函数：把 JSON 路由 `sync.progress` 的快照折叠成单行文案与百分比。
// Rust 侧 `NshProgressSender` 捕获 core `SyncProgress`（与 Tauri `sync-progress` 事件、
// GPUI/Rune 进度轮询同源），TS 侧只做归一化与展示，不重算模块语义。

export interface SyncProgressFrame {
  seq: number;
  running: boolean;
  percent: number;
  text: string;
}

export const IDLE_SYNC_PROGRESS: SyncProgressFrame = {
  seq: 0,
  running: false,
  percent: 0,
  text: "",
};

function clampPercent(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(100, Math.round(value)));
}

/** 容错归一化：未知路由/缺字段回退到空闲帧，UI 不会显示 NaN% 或空白条。 */
export function normalizeSyncProgress(raw: unknown): SyncProgressFrame {
  if (raw == null || typeof raw !== "object") return IDLE_SYNC_PROGRESS;
  const row = raw as Record<string, unknown>;
  return {
    seq: typeof row.seq === "number" && Number.isFinite(row.seq) ? row.seq : 0,
    running: row.running === true,
    percent: clampPercent(typeof row.percent === "number" ? row.percent : 0),
    text: typeof row.text === "string" ? row.text : "",
  };
}

/** 当前阶段文案：调用方已知同步进行中时传 `active=true`，首帧未到也显示兜底文案。 */
export function syncProgressLabel(frame: SyncProgressFrame, active = frame.running): string {
  const text = frame.text.trim();
  if (text) return text;
  return active ? "正在同步…" : "";
}

/** 进度条取值（0..1）：整数百分比 → 线性进度条。 */
export function syncProgressValue(frame: SyncProgressFrame): number {
  return clampPercent(frame.percent) / 100;
}
