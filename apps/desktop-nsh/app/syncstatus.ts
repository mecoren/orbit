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

// ── 同步历史展示口径（对齐 Tauri sync-section.tsx） ──────────────────────

export const SYNC_HISTORY_TYPE_LABELS: Record<string, string> = {
  incremental: "完整同步",
  push_only: "仅推送",
  pull_only: "先拉后推",
};

export function syncHistoryTypeLabel(type: string): string {
  return SYNC_HISTORY_TYPE_LABELS[type] ?? type;
}

/** 状态三档：success 成功 / cancelled 已取消（主动取消不是故障）/ 其余失败。 */
export function syncHistoryStatusKind(status: string): "success" | "cancelled" | "failure" {
  if (status === "success") return "success";
  if (status === "cancelled") return "cancelled";
  return "failure";
}

export function syncHistoryStatusLabel(status: string): string {
  const kind = syncHistoryStatusKind(status);
  return kind === "success" ? "成功" : kind === "cancelled" ? "已取消" : "失败";
}

/** 耗时文案；缺 finished_at 或起止倒置返回空串（不显示）。 */
export function syncHistoryDuration(row: {
  started_at: number;
  finished_at?: number | null;
}): string {
  const finished = row.finished_at ?? 0;
  if (finished <= row.started_at) return "";
  return `耗时 ${((finished - row.started_at) / 1000).toFixed(1)}s`;
}

/** 计数文案：按「项」计（1 项 = 1 个数据模块或 1 个附件），含冲突数。 */
export function syncHistoryCounts(row: {
  pulled_count: number;
  pushed_count: number;
  conflict_count?: number | null;
}): string {
  const conflicts = row.conflict_count ?? 0;
  const base = `拉取 ${row.pulled_count} 项 / 推送 ${row.pushed_count} 项`;
  return conflicts > 0 ? `${base} / 冲突 ${conflicts}` : base;
}

/** 明文 HTTP 端点判定（不拦截保存，只提示凭据可被同网段嗅探）。 */
export function isPlainHttpEndpoint(endpoint: string): boolean {
  return endpoint.trim().toLowerCase().startsWith("http://");
}

export const PLAIN_HTTP_WARNING =
  "当前使用明文 HTTP：账号与密码会以明文经过网络，同网段可被嗅探。建议改用 https://；自建局域网服务请确认网络可信。";
