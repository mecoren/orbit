// 云同步状态纯函数（对齐 Tauri `lib/sync-status.ts` 口径：状态派生、文案、错误归类、结果摘要）。
// 状态优先级：未配置 > 未就绪（未设密码/已锁定）> 运行态；时间一律本地时区展示。

export type SyncUiStatus = "unconfigured" | "locked" | "idle" | "syncing" | "success" | "error";
export type SyncRunPhase = "idle" | "syncing" | "success" | "error";
export type SyncErrorAction = "recovery" | "unlock" | "upgrade" | "none";

/** 派生展示状态（优先级：未配置 > 未就绪 > 运行态）。 */
export function deriveSyncStatus(input: {
  hasConfig: boolean;
  hasPassword: boolean;
  isUnlocked: boolean;
  runPhase: SyncRunPhase;
}): SyncUiStatus {
  if (!input.hasConfig) return "unconfigured";
  if (!input.hasPassword || !input.isUnlocked) return "locked";
  return input.runPhase;
}

/** 状态行文案（悬浮提示首行；locked 区分「未设置密码」与「已锁定」）。 */
export function syncStatusLabel(status: SyncUiStatus, hasPassword = true): string {
  switch (status) {
    case "unconfigured":
      return "未配置云同步";
    case "locked":
      return hasPassword ? "同步密码已锁定" : "未设置同步密码";
    case "syncing":
      return "正在同步…";
    case "success":
      return "同步完成";
    case "error":
      return "同步失败";
    default:
      return "已就绪";
  }
}

/** 上次同步时间文案；null / 0 → 「从未同步」。 */
export function formatLastSynced(lastSyncedAt: number | null | undefined): string {
  if (lastSyncedAt == null || lastSyncedAt <= 0) return "从未同步";
  return new Date(lastSyncedAt).toLocaleString();
}

/** 下次自动同步估算时间戳；未启用定时 / 间隔非法 / 无上次同步时间 → null。 */
export function estimateNextSyncAt(config: {
  auto_sync_enabled: boolean;
  interval_minutes: number;
  last_synced_at?: number | null;
} | null): number | null {
  if (config == null) return null;
  if (!config.auto_sync_enabled || config.interval_minutes <= 0) return null;
  const last = config.last_synced_at ?? 0;
  if (last <= 0) return null;
  return last + config.interval_minutes * 60_000;
}

/** 下次自动同步展示文案。 */
export function formatNextSync(nextAt: number | null): string {
  if (nextAt == null) return "未启用定时同步";
  return `约 ${new Date(nextAt).toLocaleString()}`;
}

/** 同步错误文案（Rust `[tag] …`）→ 处置动作归类（对齐 Tauri syncErrorAction）。 */
export function syncErrorAction(text: string): SyncErrorAction {
  const match = /\[([a-z_]+)\]/.exec(text);
  switch (match?.[1]) {
    case "key_mismatch":
      return "recovery";
    case "password":
    case "not_unlocked":
      return "unlock";
    case "payload_version":
      return "upgrade";
    default:
      return "none";
  }
}

/** 同步结果摘要文案（设置页 toast 与状态按钮共用）。 */
export function syncResultSummary(result: {
  skipped?: boolean;
  pushed_modules?: number;
  pulled_modules?: number;
  errors?: unknown[];
}): string {
  if (result.skipped) return "已有同步任务在进行中";
  const pushed = result.pushed_modules ?? 0;
  const pulled = result.pulled_modules ?? 0;
  const errors = result.errors?.length ?? 0;
  if (pushed === 0 && pulled === 0 && errors === 0) {
    return "同步完成：已是最新，无需同步";
  }
  const base = `同步完成：推送 ${pushed} 模块 / 拉取 ${pulled} 模块`;
  return errors > 0 ? `${base}（${errors} 个非致命错误）` : base;
}
