// 应用状态：全部经 OrbitCore.request 读写 orbit-core，UI 不直接碰数据库。
import {
  appInfo,
  Clipboard,
  computed,
  signal as rawSignal,
  untracked,
  Notifications,
  Picker,
  platform,
  reduceMotion,
  setColorScheme,
  Storage,
  windowSize,
} from "nsh";
import type { Signal } from "nsh";
import {
  Application,
  currentWindow,
  FileDialog,
  GlobalShortcut,
  openPath,
  Tray,
  Window,
} from "nsh/desktop";
import { OrbitCore } from "orbit-native";
import type {
  ActivityRow,
  Attachment,
  BackupEntry,
  BackupPrefs,
  BackupPreview,
  ChangelogVersion,
  CloudBackupEntry,
  CloudUnusedScanResult,
  CloudUnusedDeleteResult,
  Comment,
  CsvImportLimits,
  CsvImportPreview,
  CsvImportStatus,
  DayPlan,
  DayPlanPrefs,
  DbMaintenanceResult,
  DiagnosticsSnapshot,
  DigestPrefs,
  DigestSummary,
  DueReminderRow,
  HolidayInfo,
  HolidayMeta,
  HolidayProgressSnapshot,
  HolidayRangeSummary,
  HolidayYearOutcome,
  Label,
  NotificationRow,
  OrphanChunkGcResult,
  Project,
  ProjectReviewStatus,
  Reminder,
  SavedFilter,
  Snapshot,
  StatsAggregate,
  Subtask,
  SyncConfigView,
  SyncConflict,
  SyncCryptoStatus,
  SyncHistoryRow,
  Task,
  TaskDetail,
  TaskFlags,
  TaskLabelProjection,
  TaskRelation,
  TaskRemindersProjection,
  TaskSummary,
  Template,
  TrashList,
  TrashMeta,
  UnusedAttachment,
} from "./types";
import { DAY, localDayZero, todayZeroMs } from "./format";
import { decodeCompactTasks } from "./snapshot_wire";
import {
  accentTokens,
  customThemeTokens,
  DEFAULT_THEME_PRESET_ID,
  presetTokens,
  THEME_PRESETS,
  type CustomTheme,
} from "./themepresets";
import { parseQuickInput } from "./nlp";
import {
  boardColumnKey,
  boardColumnPatch,
  dueBucketRepresentative,
  parseDueColumnKey,
  parseLabelColumnKey,
  planProjectDrop,
  positionForAppend,
  positionForDrop,
  primaryLabelId,
  rescheduleDue,
  rescheduleStartDate,
  type BoardGroup,
  type DropPlacement,
  type ProjectDropMode,
} from "./drag";
import { parseCapacityBudget } from "./capacity";
import { SNOOZE_PRESETS, snoozeLabel, snoozeTargetMs } from "./reminder";
import {
  IDLE_SYNC_PROGRESS,
  normalizeSyncProgress,
  type SyncProgressFrame,
} from "./syncprogress";
import {
  isPlainHttpEndpoint,
  syncErrorAction,
  syncResultSummary,
  type SyncRunPhase,
} from "./syncstatus";
import { createDelayedRun, UNDO_DELETE_MS, type DelayedRun } from "./undo";
import { purgeExpiredToast, sortTrashRows } from "./trash";
import { appendReminderQueue } from "./reminder_queue";
import { createRefreshCoalescer } from "./refresh_coalesce";
import { DESC_PREVIEW_DELAY_DEFAULT, normalizeDescPreviewDelay } from "./desc_preview";
import { buildHolidayMap, lookupHoliday } from "./holiday_index";
import { holidayFailedYearsLabel } from "./holiday_settings";
import { planOverdueRollover, type RolloverPreset } from "./rollover";
import {
  buildTaskSearchIndex,
  matchesTaskSearchIndex,
  type TaskSearchIndex,
} from "./search_cache";

export type Phase = "booting" | "unlock" | "ready" | "error";
export type LayoutKey = "list" | "table" | "board" | "calendar" | "matrix";
export type SettingsSectionKey =
  | "appearance"
  | "data"
  | "todo"
  | "calendar"
  | "security"
  | "sync"
  | "backup"
  | "shortcuts"
  | "templates"
  | "conflicts"
  | "notifications"
  | "diagnostics"
  | "testData";
export type ViewKey =
  | "myday"
  | "today"
  | "week"
  | "inbox"
  | "all"
  | "undone"
  | "done"
  | "planned"
  | "favorite"
  | "ungrouped"
  | "project"
  | "label"
  | "stats"
  | "trash"
  | "settings"
  | "review"
  | "about";

export type SortKey = "manual" | "due" | "start" | "priority" | "title" | "created" | "done_at";

/** 列表状态多选档（对齐 Tauri `TaskStatusFilterSet`：空数组 = 全部；多档之间是「或」）。 */
export type TaskStatusFilter = "pending" | "doing" | "done";

/** 各排序档默认方向（对齐 Tauri `BASE_SORT_DIR`：due/start/title 升序，priority/created/done_at 降序）。 */
export const BASE_SORT_DIR: Record<Exclude<SortKey, "manual">, "asc" | "desc"> = {
  due: "asc",
  start: "asc",
  priority: "desc",
  title: "asc",
  created: "desc",
  done_at: "desc",
};

export interface ToastAction {
  label: string;
  onPress: () => void;
}

export interface ToastState {
  id: number;
  message: string;
  actionLabel?: string;
  onAction?: () => void;
  /** 多动作（提醒 toast：推迟 10/30/60 分钟等） */
  actions?: ToastAction[];
}

/**
 * 应用状态信号：写路径包 untracked。nsh 0.10 调试构建把 effect / 组件体 / 控件回调运行期的写
 * 视为反应图重入并告警；store 的写全是事件与异步回包驱动的刻意更新（文档认可的 resource 式写法）。
 */
function signal<T>(value: T): Signal<T> {
  const inner = rawSignal(value);
  const state = (() => inner()) as Signal<T>;
  state.set = (next) => untracked(() => inner.set(next));
  state.update = (fn) => untracked(() => inner.update(fn));
  return state;
}

/** 大数组信号：值存普通数组 + 版本号驱动，避免 nsh 反应式对 20k 任务数组逐项包装/拷贝。 */
function largeArraySignal<T>(initial: T[]): Signal<T[]> {
  let value = initial;
  const revision = rawSignal(0);
  const state = (() => {
    revision();
    return value;
  }) as Signal<T[]>;
  state.set = (next) => {
    untracked(() => {
      value = next;
      revision.update((n) => n + 1);
    });
  };
  state.update = (fn) => {
    untracked(() => {
      value = fn(value);
      revision.update((n) => n + 1);
    });
  };
  // 首屏装载期（phase 未 ready、尚无 tasks() 消费者）直接换值不推进版本号，
  // 避免 20k 数组在挂载前触发一轮无意义的反应传播。
  (state as unknown as { setSilent: (next: T[]) => void }).setSilent = (next) => {
    value = next;
  };
  return state;
}

/** JSON 路由的 TS 侧唯一入口；Rust 侧失败会 reject。 */
export async function request<T>(route: string, body: unknown = {}): Promise<T> {
  const raw = await OrbitCore.request(route, JSON.stringify(body));
  return JSON.parse(raw) as T;
}

/** 跨壳共享 UI 偏好 20 键（与 Tauri `UI_PREFERENCE_KEYS` / GPUI / Rune `SHARED_KEYS` 同集）。 */
export const SHARED_PREFERENCE_KEYS = [
  "theme_mode",
  "color_palette",
  "custom_palette_accent",
  "font_family",
  "font_size_level",
  "font_weight_level",
  "todo_view_mode",
  "todo_sort_key",
  "todo_sort_dir",
  "todo_hide_done",
  "todo_calendar_date_field",
  "todo_capacity_budget_minutes",
  "todo_constant_interval_default",
  "todo_sidebar_ungrouped_after",
  "todo_planned_collapsed",
  "todo_section_collapsed",
  "desc_preview_enabled",
  "desc_preview_delay",
  "color_theme_custom_themes",
  "color_theme_current_custom_id",
] as const;

let sharedPrefsLoading = false;

/** 把本壳偏好镜像到共享 `ui_preferences.json`（与 Tauri/GPUI/Rune 同文件；失败不阻断本地）。 */
async function mirrorShared(key: string, value: string | null) {
  if (sharedPrefsLoading) return;
  try {
    const result = await request<{ updated_at?: number }>("prefs.merge", {
      values: { [key]: value },
    });
    const stamp = Number(result?.updated_at ?? Date.now());
    if (Number.isFinite(stamp)) {
      await Storage.setItem("orbit_shared_prefs_at", String(stamp));
    }
  } catch {
    // 共享镜像失败不影响本地偏好
  }
}

/** 从共享镜像采纳本壳认识且取值合法的子集（写回本地 Storage，由 loadPreferences 统一读取）。 */
async function adoptSharedPreferences(values: Record<string, string>) {
  const put = async (storageKey: string, value: string | undefined) => {
    if (value !== undefined) await Storage.setItem(storageKey, value);
  };
  const mode = values.theme_mode;
  if (mode === "system" || mode === "light" || mode === "dark") {
    await put("orbit_appearance", mode);
  }
  if (/^[0-4]$/.test(values.font_size_level ?? "")) {
    await put("orbit_font_size_level", values.font_size_level);
  }
  if (/^[0-4]$/.test(values.font_weight_level ?? "")) {
    await put("orbit_font_weight_level", values.font_weight_level);
  }
  if (/^#[0-9a-f]{6}$/i.test(values.custom_palette_accent ?? "")) {
    await put("orbit_accent", values.custom_palette_accent);
  }
  if (["list", "table", "board", "calendar", "matrix"].includes(values.todo_view_mode ?? "")) {
    await put("orbit_layout", values.todo_view_mode);
  }
  if (
    ["manual", "due", "start", "priority", "title", "created", "done_at"].includes(
      values.todo_sort_key ?? "",
    )
  ) {
    await put("orbit_sort_key", values.todo_sort_key);
  }
  if (values.todo_sort_dir === "asc" || values.todo_sort_dir === "desc") {
    await put("orbit_sort_dir", values.todo_sort_dir);
  }
  if (
    values.todo_calendar_date_field === "due" ||
    values.todo_calendar_date_field === "start"
  ) {
    await put("orbit_calendar_basis", values.todo_calendar_date_field);
  }
  if (/^\d+$/.test(values.todo_capacity_budget_minutes ?? "")) {
    await put("orbit_capacity_budget_minutes", values.todo_capacity_budget_minutes);
  }
  if (/^\d+$/.test(values.todo_constant_interval_default ?? "")) {
    const minutes = Math.round(Number(values.todo_constant_interval_default) / 60_000);
    if (minutes >= 1) await put("orbit_reminder_interval_minutes", String(minutes));
  }
  if (values.desc_preview_enabled === "1" || values.desc_preview_enabled === "0") {
    await put("orbit_desc_preview", values.desc_preview_enabled);
  }
  if (/^\d+$/.test(values.desc_preview_delay ?? "")) {
    const delay = normalizeDescPreviewDelay(values.desc_preview_delay);
    await put("orbit_desc_preview_delay", String(delay));
  }
  if (values.todo_hide_done === "1" || values.todo_hide_done === "0") {
    await put("orbit_show_done", values.todo_hide_done === "1" ? "0" : "1");
  }
}

export const phase = signal<Phase>("booting");
export const errorText = signal("");
export const dataDir = signal("");
export const bootError = signal("");
/** app.info 运行时真值（数据库加密态 / 平台 / 架构；关于与诊断页共读）。 */
export interface RuntimeInfo {
  dataDir?: string;
  unlockRequired?: boolean;
  encrypted?: boolean;
  platform?: string;
  arch?: string;
}
export const runtimeInfo = signal<RuntimeInfo | null>(null);

export const tasks = largeArraySignal<Task>([]);
/** 首屏快照是否因 200k 上限被截断（UI 提示 + 全库计数回退判据）。 */
export const tasksTruncated = signal(false);
/** 快照附带的全库计数（截断时 counts computed 改用它，角标/状态栏保持全库口径）。 */
export const snapshotCounts = signal<TaskSummary | null>(null);
export const projects = signal<Project[]>([]);
export const labels = signal<Label[]>([]);
export const labelsByTask = signal<Record<number, Label[]>>({});
export const todayZero = signal(todayZeroMs());

export const view = signal<ViewKey>("all");
/** Logbook（已完成视图）筛选档位：0 全部 / 1 7天 / 2 30天 / 3 90天。 */
export const logbookRange = signal(0);
/** Logbook 项目筛选："all" / "ungrouped" / 项目 id。 */
export const logbookProject = signal<number | "all" | "ungrouped">("all");
export const settingsSection = signal<SettingsSectionKey>("appearance");
export const layout = signal<LayoutKey>("list");
export const activeProjectId = signal<number | null>(null);
export const activeLabelId = signal<number | null>(null);
export const selectedTaskId = signal<number | null>(null);
/** 右侧详情侧栏开合（工具栏按钮可再次点击收起；与 selectedTaskId 解耦以支持空态面板）。 */
export const detailPaneOpen = signal(false);
export const detail = signal<TaskDetail | null>(null);
export const detailLoading = signal(false);
/** 撤销后递增：详情草稿即使同任务也要回读真值，避免输入框停留在被撤销的旧文本。 */
export const detailResetEpoch = signal(0);

export const searchOpen = signal(false);
export const searchQuery = signal("");
export const showDone = signal(false);
export const sortKey = signal<SortKey>("manual");
export const sortDir = signal<"asc" | "desc">("asc");
/** 列表工具栏状态多选与优先级精确筛选（对齐 Tauri：面板私有、不持久化；仅非项目/标签视图生效）。 */
export const statusFilters = signal<TaskStatusFilter[]>([]);
export const priorityFilter = signal<number | null>(null);
/** 日历分桶口径（截止 / 开始）；跨会话持久化。 */
export const calendarBasis = signal<"due" | "start">("due");
export const selectedIds = signal<Set<number>>(new Set());
/** Shift 范围多选锚点（最近一次点选/勾选的任务 id）。 */
export const selectionAnchorId = signal<number | null>(null);
export const batchMode = signal(false);
export const taskContextMenu = signal<{ x: number; y: number; taskId: number } | null>(null);
export const sidebarCollapsed = signal(false);
/** 窗口置顶（GPUI caption 第 4 钮；落盘 `orbit_window_pinned`，经 Window.set 改层级）。 */
export const windowPinned = signal(false);
export function setWindowPinned(on: boolean) {
  windowPinned.set(on);
  try {
    Window.get("main")?.set({ level: on ? "aboveDock" : "normal" });
  } catch {
    // 无窗口环境（无头测试）只更新状态
  }
  void Storage.setItem("orbit_window_pinned", on ? "1" : "0");
}
/** 每日容量预算（分钟）；null = 未设（不做超载判定），落盘键 `orbit_capacity_budget_minutes`。 */
export const capacityBudget = signal<number | null>(null);
/** 描述悬停预览开关（落盘键 `orbit_desc_preview`；默认开）。 */
export const descPreviewEnabled = signal(true);
/** 描述悬停预览延迟毫秒（落盘键 `orbit_desc_preview_delay`；默认 800，共享偏好同键）。 */
export const descPreviewDelayMs = signal(DESC_PREVIEW_DELAY_DEFAULT);
/** 持续提醒默认间隔（分钟；落盘键 `orbit_reminder_interval_minutes`；默认 5）。 */
export const constantReminderDefaultMinutes = signal(5);

/** 侧栏折叠偏好落盘（跨会话保留；与 Tauri sidebar-collapsed 同口径）。 */
export function setSidebarCollapsed(next: boolean) {
  sidebarCollapsed.set(next);
  void Storage.setItem("orbit_sidebar_collapsed", next ? "1" : "0");
}
export const newTaskOpen = signal(false);
export const newTaskPresetDue = signal<number | null>(null);
export const newProjectOpen = signal(false);
export const newLabelOpen = signal(false);
export const triageOpen = signal(false);
export const weeklyReviewOpen = signal(false);
export const weeklyReviewProjectId = signal<number | null>(null);
export const commandPaletteOpen = signal(false);
export const globalSearchOpen = signal(false);
export const reviewCenterOpen = signal(false);
export const unlockPassword = signal("");
export const unlockError = signal("");
export const unlockBusy = signal(false);
/** 系统集成状态：开机自启真值以系统注册项为准，热键 null = 尚未注册/非桌面。 */
export const autoStartEnabled = signal(false);
export const autoStartSupported = signal(true);
export const autoStartBusy = signal(false);
export const quickAddHotkeyRegistered = signal<boolean | null>(null);
/** 系统托盘是否注册成功（失败时关闭主窗退化为退出应用，避免隐入无托盘黑洞）。 */
export const trayAvailable = signal(true);
/** 性能探针已激活（ORBIT_PERF_PROBE=1 且交互首帧已落盘）；滚动探针据此启动。 */
export const perfProbeActive = signal(false);

let perfProbeArmed = false;
let perfProbeMarked = false;
/** 启动阶段耗时（JS 视角）：boot 请求往返 / applySnapshot 应用 / 到达 ready 的 performance.now。 */
let bootRequestMs = 0;
let bootApplyMs = 0;
let bootReadyAtMs = 0;
/** applySnapshot 细分（紧凑解码 / tasks 信号写 / 其余），随 interactive 探针落盘定位首屏热点。 */
const bootApplyDetail = { decodeMs: 0, dataDirMs: 0, tasksSetMs: 0, restMs: 0 };

/** 首次可交互帧标记：phase=ready 后下一帧写入标记；探针激活时切到全部任务供滚动采样。 */
export function armPerfProbe() {
  if (perfProbeArmed) return;
  perfProbeArmed = true;
  const mark = () => {
    if (perfProbeMarked) return;
    perfProbeMarked = true;
    void request<{ probe?: boolean }>("perf.mark", {
      stage: "interactive",
      sinceStartMs: Math.round(performance.now() * 100) / 100,
      bootRequestMs,
      bootApplyMs,
      bootApplyDetail: { ...bootApplyDetail },
      readyAtMs: bootReadyAtMs,
      tasks: tasks().length,
    })
      .then((result) => {
        if (result?.probe === true) {
          perfProbeActive.set(true);
          if (view() !== "all") selectView("all");
          // 系统集成真值上报（托盘/全局热键/自启；仅探针激活时落盘，不进真实数据）。
          setTimeout(() => {
            void request("perf.mark", {
              stage: "integration",
              trayAvailable: trayAvailable(),
              quickAddHotkeyRegistered: quickAddHotkeyRegistered(),
              autoStartEnabled: autoStartEnabled(),
              autoStartSupported: autoStartSupported(),
              platform: platform.os,
            }).catch(() => {});
          }, 900);
        }
      })
      .catch(() => {});
  };
  requestAnimationFrame(mark);
  // 后台/未聚焦窗口 rAF 可能不触发（锁屏会话）：20ms 兜底（≈一帧）仍落盘可交互标记，
  // 避免把「等待兜底」的 60ms 算进可交互首帧。
  setTimeout(mark, 20);
}

/** 滚动帧间隔采样结果上报（仅探针激活时由 Rust 侧落盘）。 */
export async function reportPerfScroll(report: Record<string, unknown>) {
  try {
    await request("perf.report", { kind: "scroll", ...report });
  } catch {
    // 探针失败不影响主路径
  }
}
export const masterPasswordEnabled = signal(false);
export const shortcutHelpOpen = signal(false);
export const cloudUnused = signal<CloudUnusedScanResult | null>(null);

export const trash = signal<Task[]>([]);
export const trashRetentionDays = signal(30);
/** 上次 TTL 清理时间（ms；0 = 从未执行；`trash.meta` 全库查询）。 */
export const trashLastPurgeMs = signal(0);
/** CSV/ICS 导入限额真值来自 core（`import.limits`；避免壳层硬编码漂移）。 */
export const csvImportLimits = signal<CsvImportLimits>({
  max_bytes: 20 * 1024 * 1024,
  max_rows: 200_000,
});
export const toast = signal<ToastState | null>(null);

// ── 模板 / 保存筛选器 / 归档项目 / 提醒投影 ──
export const archivedProjects = signal<Project[]>([]);
/** 编辑项目弹窗目标（侧栏右键 / 项目操作入口共用）。 */
export const editProjectTarget = signal<Project | null>(null);
export const templates = signal<Template[]>([]);
export const savedFilters = signal<SavedFilter[]>([]);
/** 全局保存筛选器编辑弹层（设置页 / 侧栏 / 列表过滤菜单共用同一份草稿与校验）。 */
export interface SavedFilterEditorState {
  id: number | null;
  name: string;
  conditions: SavedFilterConditions;
  conditionsBroken: boolean;
}
export const savedFilterEditor = signal<SavedFilterEditorState | null>(null);
export const savedFilterDeleteTarget = signal<SavedFilter | null>(null);
export const remindersByTask = signal<Record<number, { id: number; remind_at: number }[]>>({});
export const activeFilterId = signal<number | null>(null);

// ── 统计 ──
export const stats = signal<StatsAggregate | null>(null);
export const statsLoading = signal(false);
export const statsError = signal("");
export const statsYear = signal<number | null>(null);

// ── 同步 / 备份 ──
export const syncConfig = signal<SyncConfigView | null>(null);
export const syncCrypto = signal<SyncCryptoStatus>({
  hasPassword: false,
  unlocked: false,
  version: null,
});
export const syncHistory = signal<SyncHistoryRow[]>([]);
export const syncHistoryScope = signal("all");

/** 同步账本快照（sync.status 的 state 字段：桶指纹与水位线，排障展示用）。 */
export interface SyncStateView {
  last_synced_at?: number;
  last_synced_clock_ms?: number;
  last_pushed_clock_ms?: number;
  manifest_epoch?: number;
  device_id?: string;
  remote_tables?: Record<string, Record<string, string>>;
  remote_tombstones?: Record<string, Record<string, string>>;
}
export const syncState = signal<SyncStateView | null>(null);
export const syncBusy = signal(false);
export const syncRunning = signal(false);
/** 当前同步的逐模块进度（Rust `sync.progress` 轮询快照；空闲时为空帧）。 */
export const syncProgress = signal<SyncProgressFrame>(IDLE_SYNC_PROGRESS);
export const keyMismatch = signal(false);
/** 同步运行态（标题栏云图标 / 状态栏共用；成功态短暂保留后回落 idle）。 */
export const syncRunPhase = signal<SyncRunPhase>("idle");
/** 最近一次同步失败原因（标题栏悬浮提示展示）。 */
export const syncError = signal("");
/** 退出前正在做同步 flush（根级遮罩显示「正在同步云端数据…」）。 */
export const exitSyncing = signal(false);
export const backups = signal<BackupEntry[]>([]);
export const backupPrefs = signal<BackupPrefs | null>(null);
export const importBusy = signal(false);
export const importJobId = signal<string | null>(null);
export const importProgress = signal<{ processed: number; total: number | null } | null>(null);
export const digestPreview = signal<DigestSummary | null>(null);

// ── 测试数据（DEV-only：仅开发构建暴露入口，release 后端拒绝）──
export interface DevSeedCounts {
  projects: number;
  labels: number;
  tasks: number;
  subtasks: number;
  reminders: number;
  comments: number;
  task_labels: number;
  task_relations: number;
}
export interface DevSeedResult {
  created: DevSeedCounts;
  cleared: DevSeedCounts;
  elapsed_ms: number;
}
export interface DevSeedClearResult {
  removed: DevSeedCounts;
  elapsed_ms: number;
}
export const devSeedResult = signal<DevSeedResult | null>(null);
export const devSeedBusy = signal(false);

// ── 通知历史 / 附件 ──
export const notifications = signal<NotificationRow[]>([]);
export const attachments = signal<Attachment[]>([]);
export const attachmentsLoading = signal(false);

// ── 关联任务 / 活动流 / 冲突 / 云端备份 / 节假日 / 规划 / 回顾 / 摘要 / 维护 ──
export const allRelations = signal<TaskRelation[]>([]);
export const activities = signal<ActivityRow[]>([]);
export const conflicts = signal<SyncConflict[]>([]);
export const cloudBackups = signal<CloudBackupEntry[]>([]);
export const holidays = signal<HolidayInfo[]>([]);
export const holidayMeta = signal<HolidayMeta | null>(null);
/** 节假日按本地日期建索引：月/年视图与 holidayOn 共用，避免逐格扫描。 */
export const holidayByDate = computed(() => buildHolidayMap(holidays()));
export const dayPlan = signal<DayPlan | null>(null);
export const dayPlanPrefs = signal<DayPlanPrefs | null>(null);
export const reviewDue = signal<ProjectReviewStatus[]>([]);
export const digestPrefs = signal<DigestPrefs | null>(null);
export const diagnostics = signal<DiagnosticsSnapshot | null>(null);
export const maintenanceResult = signal<DbMaintenanceResult | null>(null);
export const unusedAttachments = signal<UnusedAttachment[]>([]);
export const taskFlags = signal<TaskFlags | null>(null);

let toastSeq = 0;
let toastTimer: ReturnType<typeof setTimeout> | null = null;
export function showToast(
  message: string,
  actionLabel?: string,
  onAction?: () => void,
  actions?: ToastAction[],
  durationMs = 4500,
) {
  const id = ++toastSeq;
  toast.set({ id, message, actionLabel, onAction, actions });
  // 桌面端默认 4.5s 自动收起（提醒带多动作时调用方给更长窗口）；
  // 无头测试（默认 iOS 平台）保持常驻，避免虚拟时钟等待。
  if (platform.desktop) {
    if (toastTimer != null) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      if (toast()?.id === id) dismissToast();
    }, durationMs);
  }
}

export function dismissToast() {
  if (toastTimer != null) {
    clearTimeout(toastTimer);
    toastTimer = null;
  }
  toast.set(null);
  if (pendingReminderToasts.length > 0) {
    const [next, ...rest] = pendingReminderToasts;
    pendingReminderToasts = rest;
    showReminderToast(next);
  }
}

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

let booted = false;
export function ensureBoot() {
  if (booted) return;
  booted = true;
  void boot();
}

export async function boot() {
  try {
    const startedAt = performance.now();
    const result = await request<{ unlockRequired: boolean; dataDir?: string } & WireSnapshot>("boot");
    const fetchedAt = performance.now();
    if (result.unlockRequired) {
      dataDir.set(result.dataDir ?? "");
      phase.set("unlock");
      return;
    }
    applySnapshot(result);
    const appliedAt = performance.now();
    bootRequestMs = Math.round((fetchedAt - startedAt) * 100) / 100;
    bootApplyMs = Math.round((appliedAt - fetchedAt) * 100) / 100;
    bootReadyAtMs = Math.round(appliedAt * 100) / 100;
    await restoreLastSelection();
    phase.set("ready");
    primeReadyServices();
  } catch (err) {
    bootError.set(errText(err));
    phase.set("error");
  }
}

/** 主密码状态（状态栏加密徽标 / 设置安全分区共用）。 */
export async function loadMasterStatus() {
  try {
    const result = await request<{ hasPassword: boolean }>("master.has");
    masterPasswordEnabled.set(result.hasPassword);
  } catch {
    masterPasswordEnabled.set(false);
  }
}

export async function unlock() {
  if (!unlockPassword().trim() || unlockBusy()) return;
  unlockError.set("");
  unlockBusy.set(true);
  try {
    const startedAt = performance.now();
    const snapshot = await request<WireSnapshot>("unlock", { password: unlockPassword() });
    const fetchedAt = performance.now();
    unlockPassword.set("");
    applySnapshot(snapshot);
    const appliedAt = performance.now();
    bootRequestMs = Math.round((fetchedAt - startedAt) * 100) / 100;
    bootApplyMs = Math.round((appliedAt - fetchedAt) * 100) / 100;
    bootReadyAtMs = Math.round(appliedAt * 100) / 100;
    await restoreLastSelection();
    phase.set("ready");
    primeReadyServices();
  } catch (err) {
    unlockError.set(errText(err));
  } finally {
    unlockBusy.set(false);
  }
}

/** boot/unlock 紧凑线格式：tasks 为列式数组 + taskColumns 表头；snapshot 路由仍为对象数组。 */
type WireSnapshot = Omit<Snapshot, "tasks"> & {
  tasks: Task[] | unknown[][];
  taskColumns?: string[];
};

/** 把紧凑任务数组还原为对象（纯函数在 `snapshot_wire.ts`；固定列序展开，避免动态键赋值逐键查找）。 */

function applySnapshot(wire: WireSnapshot) {
  const applyStarted = performance.now();
  let snap: Snapshot;
  if (wire.taskColumns == null) {
    snap = wire as Snapshot;
  } else {
    const rows = wire.tasks as unknown[][];
    (wire as unknown as { tasks: Task[] }).tasks = decodeCompactTasks(rows);
    delete wire.taskColumns;
    snap = wire as unknown as Snapshot;
  }
  const decodedAt = performance.now();
  dataDir.set(snap.dataDir);
  const dataDirAt = performance.now();
  if (phase() === "ready") {
    tasks.set(snap.tasks);
  } else {
    (tasks as unknown as { setSilent: (next: Task[]) => void }).setSilent(snap.tasks);
  }
  const tasksSetAt = performance.now();
  tasksTruncated.set(snap.tasksTruncated === true);
  snapshotCounts.set(
    snap.counts == null
      ? null
      : {
          all: snap.counts.all,
          undone: snap.counts.undone,
          done: snap.counts.done,
          today: snap.counts.today,
          week: snap.counts.week,
          favorite: snap.counts.favorite,
          myDay: snap.counts.myDay,
          inbox: snap.counts.inbox ?? 0,
          planned: snap.counts.planned ?? 0,
        },
  );
  // 撤销窗口内被乐观隐藏的项目不因无关刷新短暂复活（对齐 Tauri 同注释）。
  projects.set(
    snap.projects
      .filter((project) => !pendingProjectDeletes.has(project.id))
      .slice()
      .sort((a, b) => a.sort_order - b.sort_order),
  );
  archivedProjects.set((snap.archivedProjects ?? []).slice());
  labels.set(snap.labels);
  templates.set((snap.templates ?? []).slice());
  savedFilters.set((snap.savedFilters ?? []).slice());
  todayZero.set(snap.todayZero || todayZeroMs());
  const map: Record<number, Label[]> = {};
  for (const row of snap.taskLabels as TaskLabelProjection[]) {
    map[row.task_id] = row.labels;
  }
  labelsByTask.set(map);
  const reminderMap: Record<number, { id: number; remind_at: number }[]> = {};
  for (const row of (snap.taskReminders ?? []) as TaskRemindersProjection[]) {
    reminderMap[row.task_id] = row.reminders;
  }
  remindersByTask.set(reminderMap);
  const applyFinished = performance.now();
  bootApplyDetail.decodeMs = Math.round((decodedAt - applyStarted) * 100) / 100;
  bootApplyDetail.dataDirMs = Math.round((dataDirAt - decodedAt) * 100) / 100;
  bootApplyDetail.tasksSetMs = Math.round((tasksSetAt - dataDirAt) * 100) / 100;
  bootApplyDetail.restMs = Math.round((applyFinished - tasksSetAt) * 100) / 100;
  void loadTaskFlags();
}

async function runRefresh(detail: boolean) {
  try {
    // 刷新也走紧凑列式快照（20k 行 2.65MB vs 对象数组 7.7MB），applySnapshot 同一解码路径。
    const snap = await request<WireSnapshot>("snapshot", { compact: true });
    applySnapshot(snap);
    if (detail && selectedTaskId() != null) {
      await loadDetail(selectedTaskId()!);
    }
    if (phase() === "ready") scheduleOnChangeSync();
  } catch (err) {
    showToast(`刷新失败：${errText(err)}`);
  }
}

const coalescedRefresh = createRefreshCoalescer(runRefresh);

/** 快照刷新（单飞 + 尾随合并：并发写只多发一轮快照；详情仅按需重拉）。 */
export function refresh(options?: { detail?: boolean }): Promise<void> {
  return coalescedRefresh(options?.detail !== false);
}

/** 退出前侧栏选中位置（项目/标签/快捷视图）；重启首个快照后恢复对应视图。 */
const LAST_SELECTION_KEY = "orbit_last_selection";
const QUICK_SELECTION_VIEWS: ReadonlySet<ViewKey> = new Set<ViewKey>([
  "myday",
  "today",
  "week",
  "inbox",
  "all",
  "undone",
  "done",
  "planned",
  "favorite",
  "ungrouped",
]);

/** 记住侧栏选中位置（设置/统计/回收站等页面不覆盖上次的任务视图选中）。 */
function rememberSelection(next: ViewKey, projectId: number | null, labelId: number | null) {
  let key: string | null = null;
  if (next === "project") key = projectId != null ? `project:${projectId}` : null;
  else if (next === "label") key = labelId != null ? `label:${labelId}` : null;
  else if (QUICK_SELECTION_VIEWS.has(next)) key = `quick:${next}`;
  if (key != null) void Storage.setItem(LAST_SELECTION_KEY, key);
}

let lastSelectionRestored = false;
let selectionTouchedBeforeRestore = false;

/** 启动首个快照后恢复上次选中的项目/快捷视图；目标已删/归档则回落默认视图。 */
async function restoreLastSelection() {
  if (lastSelectionRestored) return;
  lastSelectionRestored = true;
  let raw: string | null = null;
  try {
    raw = await Storage.getItem(LAST_SELECTION_KEY);
  } catch {
    return;
  }
  const key = raw?.trim() ?? "";
  if (!key) return;
  // 启动期用户已主动切换过视图时不覆盖
  if (selectionTouchedBeforeRestore) return;
  if (key.startsWith("project:")) {
    const id = Number(key.slice("project:".length));
    if (Number.isInteger(id) && projects().some((project) => project.id === id)) {
      selectView("project", id);
    } else {
      void Storage.setItem(LAST_SELECTION_KEY, "");
    }
    return;
  }
  if (key.startsWith("label:")) {
    const id = Number(key.slice("label:".length));
    if (Number.isInteger(id) && labels().some((label) => label.id === id)) {
      selectView("label", null, id);
    } else {
      void Storage.setItem(LAST_SELECTION_KEY, "");
    }
    return;
  }
  if (key.startsWith("quick:")) {
    const next = key.slice("quick:".length) as ViewKey;
    if (QUICK_SELECTION_VIEWS.has(next)) selectView(next);
  }
}

export function selectView(
  next: ViewKey,
  projectId: number | null = null,
  labelId: number | null = null,
) {
  view.set(next);
  activeProjectId.set(projectId);
  activeLabelId.set(labelId);
  activeFilterId.set(null);
  if (!lastSelectionRestored) selectionTouchedBeforeRestore = true;
  rememberSelection(next, projectId, labelId);
  searchQuery.set("");
  searchOpen.set(false);
  selectedIds.set(new Set());
  selectionAnchorId.set(null);
  batchMode.set(false);
  // 窄窗（<760，详情面板独占内容区）切视图必须收起详情，否则底部导航看似无响应。
  let narrow = false;
  try {
    narrow = windowSize().width < 760;
  } catch {
    narrow = false;
  }
  if (
    narrow ||
    next === "settings" ||
    next === "stats" ||
    next === "trash" ||
    next === "review" ||
    next === "about"
  ) {
    selectedTaskId.set(null);
    detailPaneOpen.set(false);
    detail.set(null);
  }
  if (next === "trash") void loadTrash();
}

/** 打开设置页并切到指定分区（状态栏版本徽标等入口复用）。 */
export function openSettings(section: SettingsSectionKey = "appearance") {
  settingsSection.set(section);
  selectView("settings");
}

/** 切换任务列表视图并同步（供设置页「待办」与动作行菜单共用）。 */
export function setLayoutMode(mode: LayoutKey) {
  layout.set(mode);
  void Storage.setItem("orbit_layout", mode);
  void mirrorShared("todo_view_mode", mode);
}

export function setSortKey(key: SortKey) {
  sortKey.set(key);
  void Storage.setItem("orbit_sort_key", key);
  void mirrorShared("todo_sort_key", key);
  // 切档落回该档默认方向（对齐 Tauri BASE_SORT_DIR；优先级/创建/完成时间默认降序）。
  if (key !== "manual") {
    const dir = BASE_SORT_DIR[key];
    sortDir.set(dir);
    void Storage.setItem("orbit_sort_dir", dir);
    void mirrorShared("todo_sort_dir", dir);
  }
}

export function toggleStatusFilter(status: TaskStatusFilter) {
  const current = statusFilters();
  statusFilters.set(
    current.includes(status) ? current.filter((s) => s !== status) : [...current, status],
  );
}

export function clearStatusFilters() {
  statusFilters.set([]);
}

export function setPriorityFilter(level: number | null) {
  priorityFilter.set(level);
}

export function clearListFilters() {
  statusFilters.set([]);
  priorityFilter.set(null);
}

export function setSortDir(dir: "asc" | "desc") {
  sortDir.set(dir);
  void Storage.setItem("orbit_sort_dir", dir);
  void mirrorShared("todo_sort_dir", dir);
}

export function setShowDone(next: boolean) {
  showDone.set(next);
  void Storage.setItem("orbit_show_done", next ? "1" : "0");
  void mirrorShared("todo_hide_done", next ? "0" : "1");
}

export function setCalendarBasis(next: "due" | "start") {
  calendarBasis.set(next);
  void Storage.setItem("orbit_calendar_basis", next);
  void mirrorShared("todo_calendar_date_field", next);
}

export function setDescPreviewEnabled(next: boolean) {
  descPreviewEnabled.set(next);
  void Storage.setItem("orbit_desc_preview", next ? "1" : "0");
  void mirrorShared("desc_preview_enabled", next ? "1" : "0");
}

export function setDescPreviewDelayMs(ms: number) {
  const next = normalizeDescPreviewDelay(ms);
  descPreviewDelayMs.set(next);
  void Storage.setItem("orbit_desc_preview_delay", String(next));
  void mirrorShared("desc_preview_delay", String(next));
}

export function setConstantReminderDefaultMinutes(minutes: number) {
  const next = Math.max(1, Math.round(minutes));
  constantReminderDefaultMinutes.set(next);
  void Storage.setItem("orbit_reminder_interval_minutes", String(next));
  void mirrorShared("todo_constant_interval_default", String(next * 60_000));
}

export async function loadTrash() {
  try {
    const result = await request<TrashList>("trash.list");
    const hidden = pendingTrashHiddenIds();
    trash.set(hidden.size === 0 ? result.items : result.items.filter((row) => !hidden.has(row.id)));
    trashRetentionDays.set(result.retentionDays);
    if (typeof result.lastPurgeMs === "number") trashLastPurgeMs.set(result.lastPurgeMs);
  } catch (err) {
    showToast(`回收站加载失败：${errText(err)}`);
  }
}

/** 回收站元数据（保留档位 + 上次 TTL 清理时间；对齐 Tauri `trash_meta`）。 */
export async function loadTrashMeta() {
  try {
    const meta = await request<TrashMeta>("trash.meta");
    trashRetentionDays.set(meta.retentionDays);
    trashLastPurgeMs.set(meta.lastPurgeMs);
  } catch {
    // 未解锁/测试环境：保留默认值
  }
}

/** 导入限额（单文件字节上限 + 最大数据行数；来源唯一在 core）。 */
export async function loadCsvImportLimits() {
  try {
    const limits = await request<CsvImportLimits>("import.limits");
    if (limits.max_bytes > 0 && limits.max_rows > 0) csvImportLimits.set(limits);
  } catch {
    // 保持默认值（与 core 常量同口径）
  }
}

/** 就绪后的公共异步装载：同步态/主密码/回收站元数据/CSV 限额 + 启动补跑回收站 TTL。 */
function primeReadyServices() {
  // 次级 RPC 延后到首帧之后：首屏先出画，不在 ready→可交互窗口里与渲染/探针抢桥。
  setTimeout(() => {
    void loadSyncState();
    void loadMasterStatus();
    void loadTrashMeta();
    void loadCsvImportLimits();
    // 启动补跑：与 Tauri 回收站调度启动 catch-up 同口径（core 同日最多清一次）。
    void request("trash.purge_expired").catch(() => {});
    if (platform.desktop) {
      void pollReminders();
      // 进入应用延迟强制同步（对齐 Tauri use-startup-sync：1.5s 后避让首屏）。
      setTimeout(() => void startupForceSync(), 1500);
    }
  }, 60);
}

export const viewTitle = computed(() => {
  switch (view()) {
    case "myday":
      return "我的一天";
    case "today":
      return "今天";
    case "week":
      return "最近 7 天";
    case "inbox":
      return "收件箱";
    case "all":
      return "全部任务";
    case "undone":
      return "未完成";
    case "done":
      return "已完成";
    case "planned":
      return "计划内";
    case "favorite":
      return "收藏";
    case "ungrouped":
      return "未分组";
    case "project": {
      const id = activeProjectId();
      return projects().find((p) => p.id === id)?.title ?? "项目";
    }
    case "label": {
      const id = activeLabelId();
      return labels().find((l) => l.id === id)?.title ?? "标签";
    }
    case "stats":
      return "统计";
    case "trash":
      return "回收站";
    case "settings":
      return "设置";
    case "review":
      return "项目回顾";
    default:
      return "Orbit";
  }
});

function inMyDay(task: Task, today: number): boolean {
  return task.my_day_date != null && localDayZero(task.my_day_date) === today;
}

/** 侧栏角标：口径与 Tauri 壳一致（未完成；今天/近 7 天含逾期）。 */
export const counts = computed(() => {
  // 超过 200k 首屏上限时本地 tasks 只是最近一页，计数改用 Rust 全库 SQL 聚合。
  const full = snapshotCounts();
  if (tasksTruncated() && full != null) return full;
  const today = todayZero();
  const tomorrow = today + DAY;
  const weekEnd = today + 7 * DAY;
  const summary: TaskSummary = {
    all: 0,
    undone: 0,
    done: 0,
    today: 0,
    week: 0,
    favorite: 0,
    myDay: 0,
    inbox: 0,
    planned: 0,
  };
  for (const task of tasks()) {
    if (task.done !== 0) {
      summary.done += 1;
      summary.all += 1;
      continue;
    }
    summary.all += 1;
    summary.undone += 1;
    if (task.due_date != null) {
      summary.planned += 1;
      if (task.due_date < tomorrow) summary.today += 1;
      if (task.due_date < weekEnd) summary.week += 1;
    }
    if (task.is_favorite !== 0) summary.favorite += 1;
    if (inMyDay(task, today)) summary.myDay += 1;
    if (task.project_id == null) summary.inbox += 1;
  }
  return summary;
});

/** 项目树（按 sort_order 排序、父子嵌套展开；损坏/环回落顶层）。 */
export interface ProjectTreeNode {
  project: Project;
  depth: number;
}

export const projectTree = computed<ProjectTreeNode[]>(() => {
  const list = projects()
    .slice()
    .sort((a, b) => a.sort_order - b.sort_order || a.id - b.id);
  const byUuid = new Map(list.map((project) => [project.uuid, project]));
  const children = new Map<string | null, Project[]>();
  for (const project of list) {
    const parent =
      project.parent_uuid != null && byUuid.has(project.parent_uuid) ? project.parent_uuid : null;
    const bucket = children.get(parent) ?? [];
    bucket.push(project);
    children.set(parent, bucket);
  }
  const out: ProjectTreeNode[] = [];
  const seen = new Set<number>();
  const visit = (parent: string | null, depth: number) => {
    for (const project of children.get(parent) ?? []) {
      if (seen.has(project.id)) continue;
      seen.add(project.id);
      out.push({ project, depth });
      visit(project.uuid, depth + 1);
    }
  };
  visit(null, 0);
  for (const project of list) {
    if (!seen.has(project.id)) out.push({ project, depth: 0 });
  }
  return out;
});

/** 项目集合（自身 + 全部后代）：项目视图过滤与角标聚合共用。 */
export const projectScopeMap = computed(() => {
  const list = projects();
  const byUuid = new Map(list.map((project) => [project.uuid, project]));
  const out = new Map<number, number[]>();
  const collect = (project: Project, into: number[], guard: Set<number>) => {
    if (guard.has(project.id)) return;
    guard.add(project.id);
    into.push(project.id);
    for (const child of list) {
      if (child.parent_uuid === project.uuid) collect(child, into, guard);
    }
  };
  for (const project of list) {
    const ids: number[] = [];
    collect(project, ids, new Set());
    out.set(project.id, ids);
  }
  return out;
});

const projectUndoneCountMap = computed(() => {
  const map = new Map<number, number>();
  for (const task of tasks()) {
    if (task.done !== 0 || task.project_id == null) continue;
    map.set(task.project_id, (map.get(task.project_id) ?? 0) + 1);
  }
  return map;
});

/** 项目行的未完成角标（含子项目聚合）。 */
export function projectCount(projectId: number): number {
  const ids = projectScopeMap().get(projectId) ?? [projectId];
  const map = projectUndoneCountMap();
  let total = 0;
  for (const id of ids) total += map.get(id) ?? 0;
  return total;
}

const TITLE_COLLATOR = new Intl.Collator("zh-CN");

/** 状态多选匹配（派生状态口径对齐 Tauri `statusMatches`：done 兼容 done=1 与 status="done"，脏 status 回落 pending）。 */
export function statusFilterMatches(task: Task, filters: TaskStatusFilter[]): boolean {
  if (filters.length === 0) return true;
  if (task.done !== 0 || task.status === "done") return filters.includes("done");
  return filters.includes(task.status === "doing" ? "doing" : "pending");
}

/** 是否「只看完成集」：多选里只有 done 一档时，hideDone 不剔除。 */
export function isDoneOnlyStatusFilter(filters: TaskStatusFilter[]): boolean {
  return filters.length === 1 && filters[0] === "done";
}

/** 按已读出的排序档/方向构造比较器：大库排序时不在每次比较里重复读信号。
 *  `due`/`start` 空值恒沉底（与方向无关），同值回落创建时间降序（对齐 Tauri `sortTasks`）。 */
export function buildTaskComparator(
  key: SortKey,
  dir: "asc" | "desc",
): (a: Task, b: Task) => number {
  if (key === "manual") {
    return (a, b) => {
      if (a.done !== b.done) return a.done - b.done;
      const ad = a.due_date ?? Number.MAX_SAFE_INTEGER;
      const bd = b.due_date ?? Number.MAX_SAFE_INTEGER;
      if (ad !== bd) return ad - bd;
      if (a.priority !== b.priority) return b.priority - a.priority;
      return a.position - b.position || a.id - b.id;
    };
  }
  const desc = dir === "desc";
  if (key === "due" || key === "start") {
    return (a, b) => {
      const av = key === "due" ? a.due_date : a.start_date;
      const bv = key === "due" ? b.due_date : b.start_date;
      if (av == null && bv == null) return b.created_at - a.created_at || a.id - b.id;
      if (av == null) return 1;
      if (bv == null) return -1;
      if (av !== bv) return desc ? bv - av : av - bv;
      return b.created_at - a.created_at || a.id - b.id;
    };
  }
  const sign = desc ? -1 : 1;
  switch (key) {
    case "priority":
      return (a, b) => {
        if (a.priority !== b.priority) return sign * (a.priority - b.priority);
        if (a.position !== b.position) return a.position - b.position;
        return a.id - b.id;
      };
    case "title":
      return (a, b) => sign * TITLE_COLLATOR.compare(a.title, b.title) || a.id - b.id;
    case "created":
      return (a, b) => sign * (a.created_at - b.created_at) || a.id - b.id;
    case "done_at":
      return (a, b) => sign * ((a.done_at ?? 0) - (b.done_at ?? 0)) || a.id - b.id;
    default:
      return (a, b) => a.id - b.id;
  }
}

/** 当前激活的保存筛选器（解析一次，避免逐任务 JSON.parse）。 */
export const activeFilterConditions = computed<Record<string, unknown> | null>(() => {
  const id = activeFilterId();
  if (id == null) return null;
  const filter = savedFilters().find((row) => row.id === id);
  if (!filter) return null;
  try {
    const parsed = JSON.parse(filter.conditions);
    return parsed != null && typeof parsed === "object" ? (parsed as Record<string, unknown>) : {};
  } catch {
    return {};
  }
});

/** 有提醒的任务 id 集：按快照投影一次构建，供筛选器 has_reminder 判定复用。 */
const reminderTaskIds = computed(() => {
  const out = new Set<number>();
  for (const [taskId, rows] of Object.entries(remindersByTask())) {
    if (rows.length > 0) out.add(Number(taskId));
  }
  return out;
});

function matchesExistence(task: Task, key: string, want: boolean): boolean {
  if (key === "has_reminder") return reminderTaskIds().has(task.id) === want;
  if (key === "has_attachment") return taskFlagSets().attachments.has(task.id) === want;
  if (key === "has_open_subtask") return taskFlagSets().openSubtasks.has(task.id) === want;
  return true;
}

/** 保存筛选器条件对象 → 本地判定（键缺失 = 不过滤，与 core 14 键白名单一致）。 */
export function matchesConditions(
  task: Task,
  cond: Record<string, unknown>,
  today: number,
): boolean {
  if (typeof cond.status === "string" && cond.status !== "") {
    if (cond.status === "done" && task.done === 0) return false;
    if (cond.status === "pending" && (task.done !== 0 || task.status === "doing")) return false;
    if (cond.status === "doing" && task.status !== "doing") return false;
  }
  if (typeof cond.priority_min === "number" && task.priority < cond.priority_min) return false;
  if (Array.isArray(cond.project_ids) && cond.project_ids.length > 0) {
    if (!cond.project_ids.some((id) => id === task.project_id)) return false;
  }
  if (Array.isArray(cond.label_ids) && cond.label_ids.length > 0) {
    const labels = labelsByTask()[task.id] ?? [];
    if (!cond.label_ids.some((id) => labels.some((label) => label.id === id))) return false;
  }
  if (typeof cond.due_within_days === "number" && cond.due_within_days > 0) {
    if (task.due_date == null || localDayZero(task.due_date) >= today + cond.due_within_days * DAY) {
      return false;
    }
  }
  if (cond.due_overdue === true) {
    if (task.due_date == null || localDayZero(task.due_date) >= today || task.done !== 0) return false;
  }
  if (cond.favorite_only === true && task.is_favorite === 0) return false;
  if (typeof cond.due_from === "number" && (task.due_date == null || task.due_date < cond.due_from)) {
    return false;
  }
  if (typeof cond.due_until === "number" && (task.due_date == null || task.due_date >= cond.due_until)) {
    return false;
  }
  if (typeof cond.created_from === "number" && task.created_at < cond.created_from) return false;
  if (typeof cond.done_from === "number") {
    if (task.done === 0 || task.done_at == null || task.done_at < cond.done_from) return false;
  }
  if (typeof cond.has_reminder === "boolean" && !matchesExistence(task, "has_reminder", cond.has_reminder)) {
    return false;
  }
  if (
    typeof cond.has_attachment === "boolean" &&
    !matchesExistence(task, "has_attachment", cond.has_attachment)
  ) {
    return false;
  }
  if (
    typeof cond.has_open_subtask === "boolean" &&
    !matchesExistence(task, "has_open_subtask", cond.has_open_subtask)
  ) {
    return false;
  }
  return true;
}

/** 兼容旧调用：条件 JSON 字符串版判定。 */
export function matchesSavedFilter(task: Task, conditionsJson: string, today: number): boolean {
  let cond: Record<string, unknown>;
  try {
    cond = JSON.parse(conditionsJson) as Record<string, unknown>;
  } catch {
    return true;
  }
  return matchesConditions(task, cond ?? {}, today);
}

/** 任务 id → 行索引：详情关联/右键菜单等按 id 查找不再每次线性扫描全库。 */
export const taskById = computed(() => {
  const map = new Map<number, Task>();
  for (const task of tasks()) map.set(task.id, task);
  return map;
});

/** 搜索小写索引缓存（bounded-by-data：只留最近一次任务快照数组，换快照引用即替换）。 */
let taskSearchCache: { source: Task[]; index: TaskSearchIndex } | null = null;

function searchIndexFor(source: Task[]): TaskSearchIndex {
  if (taskSearchCache != null && taskSearchCache.source === source) return taskSearchCache.index;
  const index = buildTaskSearchIndex(source);
  taskSearchCache = { source, index };
  return index;
}

/** 当前视图的任务（搜索优先于视图；已完成默认隐藏，done 视图除外）。
 *  单遍过滤：视图谓词 + 状态/优先级 + 隐藏完成 + 保存筛选合并一次遍历，避免 20k 库多轮数组分配。 */
export const visibleTasks = computed(() => {
  const q = searchQuery().trim().toLowerCase();
  const today = todayZero();
  const viewKey = view();
  const source = tasks();
  const cond = !q ? activeFilterConditions() : null;
  // 工具栏状态/优先级筛选：对齐 Tauri，仅非项目/标签目标生效（项目/标签视图沿用项目语境）。
  const filterableView = viewKey !== "project" && viewKey !== "label";
  const activeStatus = filterableView ? statusFilters() : [];
  const activePriority = filterableView ? priorityFilter() : null;
  // 筛选器明确要「已完成」或状态多选仅「已完成」时不再应用默认隐藏，否则套用后永远是空列表。
  const filterWantsDone =
    (cond != null && cond.status === "done") || isDoneOnlyStatusFilter(activeStatus);
  const hideDone = viewKey !== "done" && !showDone() && !filterWantsDone;

  let searchIndex: TaskSearchIndex | null = q ? searchIndexFor(source) : null;
  let matchView: (t: Task) => boolean = () => true;
  if (!q) {
    switch (viewKey) {
      case "myday":
        matchView = (t) => inMyDay(t, today);
        break;
      case "today":
        matchView = (t) => t.due_date != null && t.due_date < today + DAY;
        break;
      case "week":
        matchView = (t) => t.due_date != null && t.due_date < today + 7 * DAY;
        break;
      case "inbox":
        matchView = (t) => t.project_id == null;
        break;
      case "undone":
        matchView = (t) => t.done === 0;
        break;
      case "done":
        matchView = (t) => t.done !== 0;
        break;
      case "planned":
        matchView = (t) => t.done === 0 && t.due_date != null;
        break;
      case "favorite":
        matchView = (t) => t.is_favorite !== 0;
        break;
      case "ungrouped":
        matchView = (t) => t.project_id == null;
        break;
      case "project": {
        const pid = activeProjectId();
        if (pid == null) {
          matchView = () => false;
        } else {
          const scope = new Set(projectScopeMap().get(pid) ?? [pid]);
          matchView = (t) => t.project_id != null && scope.has(t.project_id);
        }
        break;
      }
      case "label": {
        const id = activeLabelId();
        const map = labelsByTask();
        matchView = (t) => (map[t.id] ?? []).some((l) => l.id === id);
        break;
      }
      default:
        break;
    }
  }
  const hasStatus = activeStatus.length > 0;
  const lbRange = logbookRange();
  const lbProject = logbookProject();
  const lbCutoff =
    viewKey === "done" && lbRange > 0 ? today - ([0, 7, 30, 90][lbRange] - 1) * DAY : null;
  const out: Task[] = [];
  for (let i = 0; i < source.length; i += 1) {
    const t = source[i];
    if (searchIndex != null) {
      if (!matchesTaskSearchIndex(searchIndex, i, q)) continue;
    } else if (!matchView(t)) {
      continue;
    }
    if (viewKey === "done") {
      if (lbCutoff != null && localDayZero(t.done_at ?? t.updated_at) < lbCutoff) continue;
      if (lbProject === "ungrouped" && t.project_id != null) continue;
      if (typeof lbProject === "number" && t.project_id !== lbProject) continue;
    }
    if (hideDone && t.done !== 0) continue;
    if (hasStatus && !statusFilterMatches(t, activeStatus)) continue;
    if (activePriority != null && t.priority !== activePriority) continue;
    if (cond != null && !matchesConditions(t, cond, today)) continue;
    out.push(t);
  }
  const currentSort = sortKey();
  if (viewKey === "done" && currentSort === "manual") {
    return out.sort(
      (a, b) => (b.done_at ?? b.updated_at) - (a.done_at ?? a.updated_at) || a.id - b.id,
    );
  }
  return out.sort(buildTaskComparator(currentSort, sortDir()));
});

/** 当前可见任务 id 集：仅批量选择态读取，用于提示「另有 N 项不在可见集」。 */
export const visibleTaskIdSet = computed(() => {
  const out = new Set<number>();
  for (const task of visibleTasks()) out.add(task.id);
  return out;
});

export interface TaskGroup {
  key: string;
  label: string;
  items: Task[];
}

const WEEKDAY_FULL = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

function completionDayLabel(dayMs: number, today: number): string {
  if (dayMs === today) return "今天";
  if (dayMs === today - DAY) return "昨天";
  const d = new Date(dayMs);
  return `${d.getMonth() + 1}月${d.getDate()}日 ${WEEKDAY_FULL[d.getDay()]}`;
}

/** 列表分组：普通视图逾期/今天/之后/无日期；计划内四段；已完成按完成日倒序。 */
export const taskGroups = computed<TaskGroup[]>(() => {
  const today = todayZero();
  const viewKey = view();
  const items = visibleTasks();
  if (viewKey === "done") {
    const map = new Map<number, Task[]>();
    for (const task of items) {
      const day = localDayZero(task.done_at ?? task.updated_at);
      const bucket = map.get(day) ?? [];
      bucket.push(task);
      map.set(day, bucket);
    }
    return [...map.entries()]
      .sort((a, b) => b[0] - a[0])
      .map(([day, tasksInDay]) => ({
        key: `done:${day}`,
        label: completionDayLabel(day, today),
        items: tasksInDay,
      }));
  }
  if (viewKey === "planned") {
    const groups: TaskGroup[] = [
      { key: "earlier", label: "先前", items: [] },
      { key: "today", label: "今天", items: [] },
      { key: "tomorrow", label: "明天", items: [] },
      { key: "later", label: "稍后", items: [] },
    ];
    for (const task of items) {
      if (task.due_date == null) continue;
      const day = localDayZero(task.due_date);
      if (day < today) groups[0].items.push(task);
      else if (day === today) groups[1].items.push(task);
      else if (day === today + DAY) groups[2].items.push(task);
      else groups[3].items.push(task);
    }
    return groups.filter((g) => g.items.length > 0);
  }
  const groups: TaskGroup[] = [
    { key: "overdue", label: "逾期", items: [] },
    { key: "today", label: "今天", items: [] },
    { key: "later", label: "之后", items: [] },
    { key: "none", label: "无日期", items: [] },
  ];
  for (const task of items) {
    if (task.due_date == null) {
      groups[3].items.push(task);
      continue;
    }
    const day = localDayZero(task.due_date);
    if (day < today) groups[0].items.push(task);
    else if (day === today) groups[1].items.push(task);
    else groups[2].items.push(task);
  }
  return groups.filter((g) => g.items.length > 0);
});

/** Logbook 摘要（活跃完成天数 / 最近完成 / 可见条数 / 快照完成总数）。 */
export const logbookSummary = computed(() => {
  const visible = visibleTasks();
  const days = new Set<number>();
  let latest: number | null = null;
  for (const task of visible) {
    const at = task.done_at ?? task.updated_at;
    if (at == null) continue;
    days.add(localDayZero(at));
    if (latest == null || at > latest) latest = at;
  }
  return {
    activeDays: days.size,
    latestAt: latest,
    visible: visible.length,
    totalDone: tasks().filter((task) => task.done !== 0).length,
  };
});

export const logbookFiltersActive = computed(
  () => logbookRange() !== 0 || logbookProject() !== "all",
);

export function setLogbookRange(range: number) {
  logbookRange.set(Math.max(0, Math.min(3, range)));
}

export function setLogbookProject(project: number | "all" | "ungrouped") {
  logbookProject.set(project);
}

export function resetLogbookFilters() {
  logbookRange.set(0);
  logbookProject.set("all");
}

export interface ListRow {
  kind: "header" | "task" | "overdue";
  key: string;
  label: string;
  count: number;
  task: Task | null;
}

/** 逾期处置条折叠态（本机偏好持久化；对齐 Tauri 逾期条折叠）。 */
export const overdueBarCollapsed = signal(false);
export function setOverdueBarCollapsed(collapsed: boolean) {
  overdueBarCollapsed.set(collapsed);
  void Storage.setItem("orbit_overdue_collapsed", collapsed ? "1" : "");
}

/** 列表页头完成进度线：仅当可见集同时含未完成与已完成时给出（对齐 Tauri 列表进度线）。 */
export const listDoneProgress = computed<{ done: number; total: number; ratio: number } | null>(
  () => {
    const items = visibleTasks();
    let done = 0;
    for (const task of items) {
      if (task.done !== 0) done += 1;
    }
    return done > 0 && done < items.length
      ? { done, total: items.length, ratio: done / items.length }
      : null;
  },
);

/** 扁平化列表行：分组头 + 任务（单个 `<List>` 才能保持虚拟化与整列表响应式）；
 *  逾期组以「逾期处置条」替代普通段头，折叠时只留条不展开任务。 */
export const listRows = computed<ListRow[]>(() => {
  const rows: ListRow[] = [];
  const collapsed = overdueBarCollapsed();
  for (const group of taskGroups()) {
    if (group.key === "overdue") {
      rows.push({
        kind: "overdue",
        key: "o:overdue",
        label: "已逾期",
        count: group.items.length,
        task: null,
      });
      if (collapsed) continue;
    } else {
      rows.push({
        kind: "header",
        key: `h:${group.key}`,
        label: group.label,
        count: group.items.length,
        task: null,
      });
    }
    for (const task of group.items) {
      rows.push({ kind: "task", key: `t:${task.id}`, label: "", count: 0, task });
    }
  }
  return rows;
});

// ══════════════ 批量选择 / 批量动作 ══════════════

export function toggleSelectTask(id: number, range = false) {
  const anchor = selectionAnchorId();
  if (range && anchor != null && anchor !== id) {
    const order = taskGroups().flatMap((group) => group.items.map((task) => task.id));
    const from = order.indexOf(anchor);
    const to = order.indexOf(id);
    if (from >= 0 && to >= 0) {
      const [lo, hi] = from < to ? [from, to] : [to, from];
      selectedIds.update((current) => {
        const next = new Set(current);
        for (let i = lo; i <= hi; i += 1) next.add(order[i]);
        return next;
      });
      return;
    }
  }
  selectedIds.update((current) => {
    const next = new Set(current);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  });
  selectionAnchorId.set(id);
}

export function selectAllVisible() {
  const ids = visibleTasks().map((task) => task.id);
  selectedIds.set(new Set(ids));
  selectionAnchorId.set(ids[0] ?? null);
}

export function clearSelection() {
  selectedIds.set(new Set());
  selectionAnchorId.set(null);
  batchMode.set(false);
}

export function selectedTasks(): Task[] {
  const ids = selectedIds();
  return tasks().filter((task) => ids.has(task.id));
}

export interface UndoEntry {
  id: number;
  label: string;
  run: () => Promise<void> | void;
}

/** 全局撤销栈（对齐 Tauri undo-stack：30 条上限，批量/删除/顺延可 Ctrl+Z 回退）。 */
const undoStack = signal<UndoEntry[]>([]);
let undoSeq = 0;

export function canUndo(): boolean {
  return undoStack().length > 0;
}

export async function pushUndo(label: string, run: () => Promise<void> | void): Promise<UndoEntry> {
  const entry: UndoEntry = { id: ++undoSeq, label, run };
  undoStack.update((list) => {
    const next = [...list, entry];
    return next.length > 30 ? next.slice(next.length - 30) : next;
  });
  return entry;
}

export async function runUndoEntry(entry: UndoEntry): Promise<boolean> {
  try {
    await entry.run();
    detailResetEpoch.update((n) => n + 1);
    await refresh();
    showToast(`已撤销：${entry.label}`);
    return true;
  } catch (err) {
    showToast(`撤销失败：${errText(err)}`);
    await refresh();
    return false;
  }
}

export async function undoLast(): Promise<boolean> {
  const list = undoStack();
  const entry = list[list.length - 1];
  if (!entry) return false;
  undoStack.set(list.slice(0, -1));
  return runUndoEntry(entry);
}

async function runBatch(
  label: string,
  items: Task[],
  action: (task: Task) => Promise<unknown>,
  undo?: () => Promise<void>,
) {
  if (items.length === 0) return;
  try {
    for (const task of items) {
      await action(task);
    }
    selectedIds.set(new Set());
    batchMode.set(false);
    await refresh();
    const entry = undo ? await pushUndo(`批量${label}（${items.length} 项）`, undo) : null;
    showToast(
      `已${label} ${items.length} 项`,
      entry ? "撤销" : undefined,
      entry ? () => void runUndoEntry(entry) : undefined,
    );
  } catch (err) {
    showToast(`批量${label}失败：${errText(err)}`);
    await refresh();
  }
}

export async function batchComplete(complete = true): Promise<void> {
  const items = selectedTasks().filter((task) => (complete ? task.done === 0 : task.done !== 0));
  const doneAtBefore = items.map((task) => ({ id: task.id, done_at: task.done_at ?? Date.now() }));
  const nextInstanceIds: number[] = [];
  await runBatch(
    complete ? "完成" : "取消完成",
    items,
    async (task) => {
      if (complete) {
        const result = await request<CompleteTaskResponse>("task.complete", { id: task.id });
        const nextId = result?.next_instance?.id ?? null;
        if (nextId != null && !nextInstanceIds.includes(nextId)) nextInstanceIds.push(nextId);
      } else {
        await request("task.uncomplete", { id: task.id });
      }
    },
    async () => {
      if (complete) {
        // 撤销完成：恢复未完成态并清理重复任务引擎派生出的下一期，避免孤儿实例。
        for (const task of items) {
          await request("task.uncomplete", { id: task.id });
        }
        for (const nextId of nextInstanceIds) {
          await request("task.delete", { id: nextId });
        }
      } else {
        // 撤销「取消完成」：直接写回完成态，不走完成引擎（不再克隆下一期）。
        for (const row of doneAtBefore) {
          await request("task.update", {
            id: row.id,
            input: { done: 1, done_at: row.done_at, status: "done" },
          });
        }
      }
    },
  );
}

export async function batchDelete(): Promise<void> {
  const items = selectedTasks();
  await runBatch(
    "删除",
    items,
    (task) => request("task.delete", { id: task.id }),
    async () => {
      for (const task of items) {
        await request("trash.restore", { id: task.id });
      }
    },
  );
}

export async function batchSetDue(due: number | null): Promise<void> {
  const items = selectedTasks();
  const before = items.map((task) => ({ id: task.id, due_date: task.due_date ?? null }));
  await runBatch(
    "改期",
    items,
    (task) => request("task.update", { id: task.id, input: { due_date: due } }),
    async () => {
      for (const row of before) {
        await request("task.update", { id: row.id, input: { due_date: row.due_date } });
      }
    },
  );
}

export async function batchSetPriority(priority: number): Promise<void> {
  const items = selectedTasks();
  const before = items.map((task) => ({ id: task.id, priority: task.priority }));
  await runBatch(
    "改优先级",
    items,
    (task) => request("task.update", { id: task.id, input: { priority } }),
    async () => {
      for (const row of before) {
        await request("task.update", { id: row.id, input: { priority: row.priority } });
      }
    },
  );
}

export async function batchMoveToProject(projectId: number | null): Promise<void> {
  const items = selectedTasks();
  const before = items.map((task) => ({ id: task.id, project_id: task.project_id ?? null }));
  await runBatch(
    "移动项目",
    items,
    (task) => request("task.update", { id: task.id, input: { project_id: projectId } }),
    async () => {
      for (const row of before) {
        await request("task.update", { id: row.id, input: { project_id: row.project_id } });
      }
    },
  );
}

export async function batchSetFavorite(favorite: boolean): Promise<void> {
  const items = selectedTasks();
  const before = items.map((task) => ({ id: task.id, is_favorite: task.is_favorite }));
  await runBatch(
    favorite ? "收藏" : "取消收藏",
    items,
    (task) => request("task.update", { id: task.id, input: { is_favorite: favorite ? 1 : 0 } }),
    async () => {
      for (const row of before) {
        await request("task.update", { id: row.id, input: { is_favorite: row.is_favorite } });
      }
    },
  );
}

export async function batchSetMyDay(join: boolean): Promise<void> {
  const items = selectedTasks();
  const today = todayZero();
  const before = items.map((task) => ({ id: task.id, my_day_date: task.my_day_date ?? null }));
  await runBatch(
    join ? "加入我的一天" : "移出我的一天",
    items,
    (task) =>
      request("task.update", {
        id: task.id,
        input: { my_day_date: join ? today : null },
      }),
    async () => {
      for (const row of before) {
        await request("task.update", { id: row.id, input: { my_day_date: row.my_day_date } });
      }
    },
  );
}

export async function batchSetStatus(status: "pending" | "doing" | "done"): Promise<void> {
  const items = selectedTasks();
  const label = status === "done" ? "完成" : status === "doing" ? "设为进行中" : "设为待办";
  const before = items.map((task) => ({
    id: task.id,
    done: task.done,
    status: task.status,
    done_at: task.done_at ?? Date.now(),
  }));
  const nextInstanceIds: number[] = [];
  await runBatch(
    label,
    items,
    async (task) => {
      if (status === "done") {
        if (task.done === 0) {
          const result = await request<CompleteTaskResponse>("task.complete", { id: task.id });
          const nextId = result?.next_instance?.id ?? null;
          if (nextId != null && !nextInstanceIds.includes(nextId)) nextInstanceIds.push(nextId);
        }
      } else {
        if (task.done !== 0) await request("task.uncomplete", { id: task.id });
        await request("task.update", { id: task.id, input: { status } });
      }
    },
    async () => {
      if (status === "done") {
        for (const row of before) {
          if (row.done === 0) await request("task.uncomplete", { id: row.id });
        }
        for (const nextId of nextInstanceIds) {
          await request("task.delete", { id: nextId });
        }
        return;
      }
      for (const row of before) {
        if (row.done !== 0) {
          // 原先已完成：直接写回完成态，避免再次触发重复引擎克隆下一期。
          await request("task.update", {
            id: row.id,
            input: { done: 1, done_at: row.done_at, status: row.status },
          });
        } else {
          await request("task.update", { id: row.id, input: { status: row.status } });
        }
      }
    },
  );
}

/** 逾期任务顺延：逾期未完成 → 顺延到今天/明天（保时刻 / 零点归 18:00，可撤销）。 */
export async function rolloverOverdue(preset: RolloverPreset = "today"): Promise<void> {
  const plan = planOverdueRollover(tasks(), preset, Date.now());
  if (plan.length === 0) {
    showToast("没有可顺延的逾期任务");
    return;
  }
  const before = plan.map(({ task }) => ({ id: task.id, due_date: task.due_date ?? null }));
  try {
    for (const entry of plan) {
      await request("task.update", { id: entry.task.id, input: { due_date: entry.next } });
    }
    await refresh();
    const entry = await pushUndo(`顺延 ${plan.length} 条逾期任务`, async () => {
      for (const row of before) {
        await request("task.update", { id: row.id, input: { due_date: row.due_date } });
      }
    });
    showToast(
      `已顺延 ${plan.length} 条逾期任务到${preset === "today" ? "今天" : "明天"}`,
      "撤销",
      () => void runUndoEntry(entry),
    );
  } catch (err) {
    showToast(`顺延失败：${errText(err)}`);
    await refresh();
  }
}

type CompleteTaskResponse = { next_instance?: { id: number } | null };

async function completeWithUndo(task: Task): Promise<void> {
  const result = await request<CompleteTaskResponse>("task.complete", { id: task.id });
  const nextId = result?.next_instance?.id ?? null;
  await pushUndo("完成任务", async () => {
    await request("task.uncomplete", { id: task.id });
    // 重复任务完成时引擎克隆了下一期：撤销时软删克隆，恢复完成前状态。
    if (nextId != null) await request("task.delete", { id: nextId });
  });
}

async function uncompleteWithUndo(task: Task): Promise<void> {
  await request("task.uncomplete", { id: task.id });
  const doneAt = task.done_at ?? Date.now();
  await pushUndo("取消完成", async () => {
    await request("task.update", {
      id: task.id,
      input: { done: 1, done_at: doneAt, status: "done" },
    });
  });
}

export async function toggleTask(task: Task) {
  const completing = task.done === 0;
  tasks.update((list) =>
    list.map((t) =>
      t.id === task.id
        ? { ...t, done: completing ? 1 : 0, done_at: completing ? Date.now() : null }
        : t,
    ),
  );
  try {
    if (completing) await completeWithUndo(task);
    else await uncompleteWithUndo(task);
    await refresh();
  } catch (err) {
    showToast(`更新失败：${errText(err)}`);
    await refresh();
  }
}

export interface CreateTaskInput {
  title: string;
  description?: string | null;
  project_id?: number | null;
  due_date?: number | null;
  start_date?: number | null;
  priority?: number;
  status?: "pending" | "doing" | "done";
  my_day_date?: number | null;
  duration_minutes?: number | null;
  repeat_mode?: number;
  repeat_after?: number;
  repeat_weekdays?: number;
  repeat_end_type?: number;
  repeat_end_param?: number;
  repeat_from_done?: number;
  repeat_month_mode?: number;
  repeat_nth_week?: number;
  is_favorite?: number;
  label_ids?: number[];
}

export async function createTask(input: CreateTaskInput) {
  const title = input.title.trim();
  if (!title) return null;
  try {
    const payload: Record<string, unknown> = {
      title,
      project_id: input.project_id ?? null,
      due_date: input.due_date ?? null,
      priority: input.priority ?? 0,
      my_day_date: input.my_day_date ?? null,
    };
    if (input.description != null && input.description.trim() !== "") {
      payload.description = input.description.trim();
    }
    if (input.start_date != null) payload.start_date = input.start_date;
    if (input.duration_minutes != null) payload.duration_minutes = input.duration_minutes;
    // 新建即完成由调用方在标签/子任务/提醒挂载后走完成引擎；这里只落非完成态
    if (input.status != null && input.status !== "done") payload.status = input.status;
    if (input.repeat_mode != null && input.repeat_mode > 0) {
      payload.repeat_mode = input.repeat_mode;
      payload.repeat_after = input.repeat_after ?? 1;
      payload.repeat_weekdays = input.repeat_weekdays ?? 0;
      payload.repeat_end_type = input.repeat_end_type ?? 0;
      payload.repeat_end_param = input.repeat_end_param ?? 0;
      payload.repeat_from_done = input.repeat_from_done ?? 0;
      payload.repeat_month_mode = input.repeat_month_mode ?? 0;
      payload.repeat_nth_week = input.repeat_nth_week ?? 0;
    }
    if (input.is_favorite != null) payload.is_favorite = input.is_favorite;
    const created = await request<Task>("task.create", payload);
    for (const labelId of input.label_ids ?? []) {
      try {
        await request("task.label.add", { task_id: created.id, label_id: labelId });
      } catch {
        // 单个标签失败不阻断任务创建
      }
    }
    await refresh();
    return created;
  } catch (err) {
    showToast(`新建失败：${errText(err)}`);
    return null;
  }
}

/** 视图默认截止时刻：18:00（与 Tauri view-create-defaults 同口径）。 */
function atViewDueHour(ms: number): number {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate(), 18, 0, 0, 0).getTime();
}

/** 本周默认截止：周五 18:00；周末锚周日 18:00。 */
function weekDefaultDueMs(now: Date): number {
  const zero = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const monday = new Date(zero);
  monday.setDate(monday.getDate() - ((monday.getDay() + 6) % 7));
  const dayOffset = zero.getDay() >= 1 && zero.getDay() <= 5 ? 4 : 6;
  const anchor = new Date(monday);
  anchor.setDate(monday.getDate() + dayOffset);
  return atViewDueHour(anchor.getTime());
}

/** 视图内新建默认截止（对齐 Tauri view-create-defaults：今天/计划内 → 今天 18:00；最近 7 天 → 周五 18:00）。 */
export function viewDefaultDueMs(viewKey: ViewKey = view(), now = new Date()): number | null {
  if (viewKey === "today" || viewKey === "planned") {
    return atViewDueHour(localDayZero(now.getTime()));
  }
  if (viewKey === "week") return weekDefaultDueMs(now);
  return null;
}

/**
 * 快速添加：NLP 解析 + 视图默认值（显式 token > 视图默认）。
 * 标题剥离命中 token；#项目 / @标签 / 日期时刻 / 时长 / 重复 / 优先级一并落库。
 */
export async function createTaskFromQuickInput(
  raw: string,
  opts: {
    viewKey?: ViewKey;
    defaultProjectId?: number | null;
    defaultDue?: number | null;
    /** 手动选择（NLP 显式命中 > 手动选择 > 视图默认）。 */
    priority?: number;
    due?: number | null;
    projectId?: number | null;
    remindAt?: number | null;
  } = {},
) {
  const now = new Date();
  const parsed = parseQuickInput(raw, {
    projects: projects().map((p) => ({ id: p.id, title: p.title })),
    labels: labels().map((l) => ({ id: l.id, title: l.title })),
    now,
  });
  if (!parsed.title.trim()) return null;
  const currentView = opts.viewKey ?? view();
  let due: number | null;
  if (parsed.dueDate != null) {
    due = parsed.dueDate.getTime();
    // 今天/近 7 天视图内 NLP 未显式给时刻时统一 18:00；显式时刻原样保留。
    if ((currentView === "today" || currentView === "week") && !parsed.dueHasTime) {
      due = atViewDueHour(due);
    }
  } else if (opts.due != null) {
    due = opts.due;
  } else {
    due = opts.defaultDue ?? viewDefaultDueMs(currentView, now);
  }
  let myDay: number | null = null;
  let favorite: number | null = null;
  if (currentView === "myday") myDay = todayZero();
  if (currentView === "favorite") favorite = 1;
  const projectId =
    parsed.projectId ??
    (opts.projectId !== undefined
      ? opts.projectId
      : (opts.defaultProjectId ?? (currentView === "project" ? activeProjectId() : null)));
  const created = await createTask({
    title: parsed.title,
    project_id: projectId,
    due_date: due,
    priority: parsed.priority > 0 ? parsed.priority : (opts.priority ?? 0),
    my_day_date: myDay,
    duration_minutes: parsed.durationMinutes,
    repeat_mode: parsed.repeat?.mode,
    repeat_after: parsed.repeat?.after,
    repeat_weekdays: parsed.repeat?.weekdays,
    is_favorite: favorite ?? undefined,
    label_ids: parsed.labelIds,
  });
  if (created != null && opts.remindAt != null) {
    try {
      await request("reminder.create", {
        task_id: created.id,
        remind_at: opts.remindAt,
        is_constant: 0,
        constant_interval_ms: constantReminderDefaultMinutes() * 60_000,
      });
      await refresh({ detail: false });
    } catch (err) {
      showToast(`任务已创建，但提醒设置失败：${errText(err)}`);
    }
  }
  return created;
}

/** 任务状态切换（pending/doing/done）：完成/取消走 core 完成引擎，其余更新 status 列。 */
export async function setTaskStatus(task: Task, status: "pending" | "doing" | "done") {
  try {
    let nextId: number | null = null;
    if (status === "done") {
      if (task.done === 0) {
        const result = await request<CompleteTaskResponse>("task.complete", { id: task.id });
        nextId = result?.next_instance?.id ?? null;
      } else {
        await request("task.update", { id: task.id, input: { status: "done" } });
      }
    } else {
      if (task.done !== 0) {
        await request("task.uncomplete", { id: task.id });
      }
      await request("task.update", { id: task.id, input: { status } });
    }
    await refresh();
    await pushUndo("修改状态", async () => {
      await request("task.update", {
        id: task.id,
        input: {
          status: task.status,
          done: task.done,
          done_at: task.done_at ?? null,
        },
      });
      if (nextId != null) await request("task.delete", { id: nextId });
    });
  } catch (err) {
    showToast(`更新状态失败：${errText(err)}`);
  }
}

/** 详情单字段编辑可撤销白名单（对齐 Tauri task-detail-drawer #107）。 */
const UNDOABLE_TASK_FIELDS = [
  "title",
  "description",
  "priority",
  "due_date",
  "start_date",
  "project_id",
  "my_day_date",
  "is_favorite",
  "duration_minutes",
  "repeat_mode",
  "repeat_after",
  "repeat_weekdays",
  "repeat_end_type",
  "repeat_end_param",
  "repeat_from_done",
  "repeat_month_mode",
  "repeat_nth_week",
] as const;

function undoSnapshotFor(id: number, input: Record<string, unknown>): Record<string, unknown> {
  const source = detail()?.id === id ? detail() : tasks().find((row) => row.id === id);
  if (source == null) return {};
  const record = source as unknown as Record<string, unknown>;
  const before: Record<string, unknown> = {};
  for (const key of UNDOABLE_TASK_FIELDS) {
    if (!(key in input)) continue;
    const previous = record[key] ?? null;
    if (previous !== (input[key] ?? null)) before[key] = previous;
  }
  return before;
}

export async function patchTask(id: number, input: Record<string, unknown>): Promise<boolean> {
  const before = undoSnapshotFor(id, input);
  try {
    await request("task.update", { id, input });
    await refresh();
    if (Object.keys(before).length > 0) {
      await pushUndo("编辑任务", async () => {
        await request("task.update", { id, input: before });
      });
    }
    return true;
  } catch (err) {
    showToast(`保存失败：${errText(err)}`);
    return false;
  }
}

export async function deleteTask(task: Task): Promise<boolean> {
  try {
    await request("task.delete", { id: task.id });
    if (selectedTaskId() === task.id) {
      selectedTaskId.set(null);
      detailPaneOpen.set(false);
      detail.set(null);
    }
    await refresh();
    const entry = await pushUndo(`删除「${task.title}」`, async () => {
      await request("trash.restore", { id: task.id });
    });
    showToast(`已删除「${task.title}」`, "撤销", () => void runUndoEntry(entry));
    return true;
  } catch (err) {
    showToast(`删除失败：${errText(err)}`);
    return false;
  }
}

/** 复制任务：core 复制标题/字段/子任务并落新行，随后打开副本详情。 */
export async function duplicateTask(task: Task) {
  try {
    const copy = await request<Task>("task.duplicate", { id: task.id });
    await refresh();
    selectTask(copy.id);
    showToast(`已复制「${task.title}」`);
  } catch (err) {
    showToast(`复制失败：${errText(err)}`);
  }
}

/** 详情请求序号：快速切换任务时丢弃过期回包（防旧响应覆盖新选中任务）。 */
let detailRequestSeq = 0;

export async function selectTask(id: number | null) {
  selectedTaskId.set(id);
  detailPaneOpen.set(id != null);
  detailRequestSeq += 1;
  if (id == null) {
    detail.set(null);
    detailLoading.set(false);
    attachments.set([]);
    return;
  }
  if (detail()?.id !== id) {
    detail.set(null);
    attachments.set([]);
  }
  await loadDetail(id);
}

export async function loadDetail(id: number) {
  const seq = ++detailRequestSeq;
  detailLoading.set(true);
  try {
    const detailRow = await request<TaskDetail>("task.detail", { id });
    if (seq !== detailRequestSeq) return;
    detail.set(detailRow);
    const [relations, activity] = await Promise.all([
      request<TaskRelation[]>("relation.list").catch(() => []),
      request<ActivityRow[]>("activity.list", { id, limit: 100 }).catch(() => []),
    ]);
    if (seq !== detailRequestSeq) return;
    allRelations.set(relations);
    activities.set(activity);
  } catch (err) {
    if (seq !== detailRequestSeq) return;
    showToast(`详情加载失败：${errText(err)}`);
    detail.set(null);
  } finally {
    if (seq === detailRequestSeq) detailLoading.set(false);
  }
}

/** 仅当该任务正开着详情时才重拉，避免右键/提醒动作把详情面板串到别的任务。 */
async function reloadDetailIfSelected(taskId: number) {
  if (selectedTaskId() === taskId) await loadDetail(taskId);
}

export async function toggleLabel(task: TaskDetail, label: Label) {
  const attached = task.labels.find((row) => row.id === label.id);
  try {
    if (attached) {
      await request("task.label.remove", { task_label_id: attached.task_label_id });
    } else {
      await request("task.label.add", { task_id: task.id, label_id: label.id });
    }
    await loadDetail(task.id);
    await refresh({ detail: false });
  } catch (err) {
    showToast(`标签更新失败：${errText(err)}`);
  }
}

/** 右键菜单按任务 id 勾选/取消标签（无需先载入详情；必要时读一次详情取 task_label_id）。 */
export async function toggleTaskLabelById(taskId: number, label: Label) {
  try {
    const detail = await request<TaskDetail>("task.detail", { id: taskId });
    const attached = detail.labels.find((row) => row.id === label.id);
    if (attached) {
      await request("task.label.remove", { task_label_id: attached.task_label_id });
    } else {
      await request("task.label.add", { task_id: taskId, label_id: label.id });
    }
    await refresh({ detail: false });
    if (selectedTaskId() === taskId) await loadDetail(taskId);
  } catch (err) {
    showToast(`标签更新失败：${errText(err)}`);
  }
}

export async function addSubtask(
  taskId: number,
  title: string,
  parentUuid?: string | null,
): Promise<boolean> {
  const text = title.trim();
  if (!text) return false;
  const body: Record<string, unknown> = { task_id: taskId, title: text };
  if (parentUuid != null && parentUuid !== "") body.parent_uuid = parentUuid;
  try {
    await request("subtask.create", body);
    await loadDetail(taskId);
    await refresh({ detail: false });
    return true;
  } catch (err) {
    showToast(`添加子任务失败：${errText(err)}`);
    return false;
  }
}

/** 子任务改挂父级：parentUuid null = 提到顶层（core JSON 侧空串归一为顶层，见 normalize_parent_uuid）。 */
export async function updateSubtaskParent(subtask: Subtask, parentUuid: string | null) {
  try {
    await request("subtask.update", {
      id: subtask.id,
      input: { parent_uuid: parentUuid ?? "" },
    });
    await loadDetail(subtask.task_id);
  } catch (err) {
    showToast(`移动子任务失败：${errText(err)}`);
  }
}

export async function toggleSubtask(subtask: Subtask): Promise<boolean> {
  try {
    await request("subtask.toggle", { id: subtask.id, done: subtask.done === 0 });
    await loadDetail(subtask.task_id);
    await refresh({ detail: false });
    return true;
  } catch (err) {
    showToast(`更新子任务失败：${errText(err)}`);
    return false;
  }
}

export async function deleteSubtask(subtask: Subtask): Promise<boolean> {
  try {
    await request("subtask.delete", { id: subtask.id });
    await loadDetail(subtask.task_id);
    await refresh({ detail: false });
    showToast("已删除子任务");
    return true;
  } catch (err) {
    showToast(`删除子任务失败：${errText(err)}`);
    return false;
  }
}

export async function renameSubtask(subtask: Subtask, title: string) {
  const text = title.trim();
  if (!text) return;
  try {
    await request("subtask.update", { id: subtask.id, input: { title: text } });
    await loadDetail(subtask.task_id);
  } catch (err) {
    showToast(`重命名子任务失败：${errText(err)}`);
  }
}

/** 子任务提升为独立任务（core 同一事务删子任务行 + 建任务行）。 */
export async function promoteSubtask(subtask: Subtask) {
  try {
    await request("subtask.promote", { id: subtask.id });
    await loadDetail(subtask.task_id);
    await refresh({ detail: false });
    showToast("子任务已提升为任务");
  } catch (err) {
    showToast(`提升子任务失败：${errText(err)}`);
  }
}

export async function addComment(taskId: number, content: string): Promise<boolean> {
  const text = content.trim();
  if (!text) return false;
  try {
    await request("comment.create", { task_id: taskId, content: text });
    await reloadDetailIfSelected(taskId);
    return true;
  } catch (err) {
    showToast(`添加评论失败：${errText(err)}`);
    return false;
  }
}

export async function deleteComment(comment: Comment): Promise<boolean> {
  try {
    await request("comment.delete", { id: comment.id });
    await reloadDetailIfSelected(comment.task_id);
    showToast("已删除评论");
    return true;
  } catch (err) {
    showToast(`删除评论失败：${errText(err)}`);
    return false;
  }
}

export async function createProject(title: string, color: string): Promise<boolean> {
  const text = title.trim();
  if (!text) return false;
  try {
    await request("project.create", { title: text, hex_color: color });
    await refresh();
    showToast(`已创建项目「${text}」`);
    return true;
  } catch (err) {
    showToast(`新建项目失败：${errText(err)}`);
    return false;
  }
}

export async function createLabel(title: string, color: string): Promise<Label | null> {
  const text = title.trim();
  if (!text) return null;
  try {
    const created = await request<Label>("label.create", { title: text, hex_color: color });
    await refresh();
    showToast(`已创建标签「${text}」`);
    return created ?? null;
  } catch (err) {
    showToast(`新建标签失败：${errText(err)}`);
    return null;
  }
}

/** 详情/新建表单内就地新建标签并挂载到任务（对齐 Tauri：Enter 创建即选中）。 */
export async function createLabelForTask(
  taskId: number,
  title: string,
  color = "#3b82f6",
): Promise<boolean> {
  const text = title.trim();
  if (!text) return false;
  try {
    const created = await request<Label>("label.create", { title: text, hex_color: color });
    if (created == null) return false;
    await request("task.label.add", { task_id: taskId, label_id: created.id });
    await refresh({ detail: false });
    await reloadDetailIfSelected(taskId);
    showToast(`已创建并添加标签「${text}」`);
    return true;
  } catch (err) {
    showToast(`新建标签失败：${errText(err)}`);
    return false;
  }
}

export async function archiveProject(project: Project) {
  try {
    await request("project.update", {
      id: project.id,
      input: { is_archived: project.is_archived === 1 ? 0 : 1 },
    });
    if (project.is_archived !== 1 && activeProjectId() === project.id) {
      selectView("today");
    }
    await refresh();
    showToast(
      project.is_archived === 1
        ? `已恢复项目「${project.title}」`
        : `已归档项目「${project.title}」`,
    );
  } catch (err) {
    showToast(`更新项目失败：${errText(err)}`);
  }
}

/** 项目删除撤销窗口（对齐 Tauri：5s 后真删，窗口内点撤销取消提交）。 */
const pendingProjectDeletes = new Map<number, { run: DelayedRun; project: Project }>();

export async function deleteProject(project: Project) {
  // 删除保护：项目下还有未完成任务时拦截（对齐 Tauri 项目右键口径）。
  const openCount = tasks().filter(
    (task) => task.project_id === project.id && task.done === 0,
  ).length;
  if (openCount > 0) {
    showToast(`该项目还有 ${openCount} 条未完成任务，无法删除`);
    return;
  }
  const wasActive = activeProjectId() === project.id;
  projects.update((list) => list.filter((row) => row.id !== project.id));
  if (wasActive) selectView("today");
  const run = createDelayedRun(async () => {
    pendingProjectDeletes.delete(project.id);
    try {
      await request("project.delete", { id: project.id });
      await refresh();
    } catch (err) {
      await refresh();
      showToast(`删除项目失败：${errText(err)}`);
    }
  }, UNDO_DELETE_MS);
  pendingProjectDeletes.set(project.id, { run, project });
  showToast(
    `已删除项目「${project.title}」`,
    "撤销",
    () => {
      const entry = pendingProjectDeletes.get(project.id);
      if (entry == null || !entry.run.cancel()) {
        showToast("已过撤销窗口，删除已提交");
        return;
      }
      pendingProjectDeletes.delete(project.id);
      projects.update((list) =>
        list.some((row) => row.id === project.id)
          ? list
          : [...list, project].sort((a, b) => a.sort_order - b.sort_order || a.id - b.id),
      );
      showToast(`已撤销删除项目「${project.title}」`);
    },
    undefined,
    UNDO_DELETE_MS,
  );
}

export async function toggleFavorite(task: Task) {
  await patchTask(task.id, { is_favorite: task.is_favorite === 1 ? 0 : 1 });
}

export async function setMyDay(task: Task) {
  await patchTask(task.id, {
    my_day_date: task.my_day_date == null ? todayZero() : null,
  });
}

export function nextDue(offsetDays: number): number {
  const d = new Date(todayZero() + offsetDays * DAY);
  d.setHours(18, 0, 0, 0);
  return d.getTime();
}

export async function quickDue(task: Task, offsetDays: number | null) {
  await patchTask(task.id, { due_date: offsetDays == null ? null : nextDue(offsetDays) });
}

let capacityPersistTimer: ReturnType<typeof setTimeout> | null = null;
let capacityPersistValue: number | null = null;

function flushCapacityPersist() {
  if (capacityPersistTimer != null) {
    clearTimeout(capacityPersistTimer);
    capacityPersistTimer = null;
  }
  const value = capacityPersistValue;
  capacityPersistValue = null;
  void Storage.setItem(
    "orbit_capacity_budget_minutes",
    value == null ? "" : String(value),
  );
  void mirrorShared("todo_capacity_budget_minutes", value == null ? null : String(value));
}

/** 每日容量预算落盘（空/非法 → 清除，与 Tauri todo_capacity_budget_minutes 同口径）。
 *  输入框逐键触发时只更新内存值，落盘防抖 300ms 避免每字符写 Storage/prefs。 */
export function setCapacityBudget(minutes: number | null) {
  const next = parseCapacityBudget(minutes == null ? null : String(minutes));
  capacityBudget.set(next);
  capacityPersistValue = next;
  if (capacityPersistTimer != null) clearTimeout(capacityPersistTimer);
  capacityPersistTimer = setTimeout(flushCapacityPersist, 300);
}

/** 写入任务手工排序位置并刷新（拖拽落位共用）。 */
export async function updateTaskPosition(id: number, position: number) {
  try {
    await request("task.position", { id, position });
    await refresh();
  } catch (err) {
    showToast(`排序失败：${errText(err)}`);
    await refresh();
  }
}

/** 列表手工排序拖拽：仅在同一分组内改 position（分组由日期决定，跨组不改日期）。 */
export async function dropTaskOnList(
  draggedId: number,
  targetId: number,
  placement: DropPlacement,
) {
  if (sortKey() !== "manual") {
    showToast("列内顺序由当前排序档决定 · 切到「排序 → 手工顺序」后可手动调整");
    return;
  }
  const group = taskGroups().find((item) => item.items.some((task) => task.id === targetId));
  if (group == null) return;
  if (!group.items.some((task) => task.id === draggedId)) return;
  const ordered = group.items.map((task) => ({ id: task.id, position: task.position }));
  const position = positionForDrop(ordered, draggedId, targetId, placement);
  if (position == null) return;
  await updateTaskPosition(draggedId, position);
}

/** 看板跨列改归属（status / priority / project / label / due；done 列走 core 完成引擎）。 */
async function changeTaskBoardColumn(task: Task, group: BoardGroup, colKey: string) {
  if (group === "status") {
    if (colKey === "done") {
      if (task.done === 0) await request("task.complete", { id: task.id });
      return;
    }
    const patch = boardColumnPatch(group, colKey);
    if (patch == null) return;
    if (task.done !== 0) await request("task.uncomplete", { id: task.id });
    await request("task.update", { id: task.id, input: patch });
    return;
  }
  if (group === "due") {
    const bucket = parseDueColumnKey(colKey);
    if (bucket == null) return;
    await request("task.update", {
      id: task.id,
      input: { due_date: dueBucketRepresentative(bucket) },
    });
    return;
  }
  if (group === "label") {
    // 拖到标签列 = 换主标签（删源挂目，其余标签不动）；拖到未贴标签 = 仅移除主标签。
    const currentLabels = labelsByTask()[task.id] ?? [];
    const primary = primaryLabelId(currentLabels);
    if (colKey === "lbl:none") {
      if (primary == null) return;
      const detail = await request<TaskDetail>("task.detail", { id: task.id });
      const link = detail.labels.find((row) => row.id === primary);
      if (link) await request("task.label.remove", { task_label_id: link.task_label_id });
      return;
    }
    const targetId = parseLabelColumnKey(colKey);
    if (targetId == null || primary === targetId) return;
    const detail = await request<TaskDetail>("task.detail", { id: task.id });
    if (primary != null) {
      const link = detail.labels.find((row) => row.id === primary);
      if (link) await request("task.label.remove", { task_label_id: link.task_label_id });
    }
    if (!detail.labels.some((row) => row.id === targetId)) {
      await request("task.label.add", { task_id: task.id, label_id: targetId });
    }
    return;
  }
  const patch = boardColumnPatch(group, colKey);
  if (patch == null) return;
  await request("task.update", { id: task.id, input: patch });
}

/**
 * 看板拖拽落点：跨列改归属；同列/跨列按目标卡上下半区或列尾取中值写 position。
 * 同列重排在非手工排序档下提示（与 Tauri kanban 同口径，跨列归属不受档位限制）。
 */
export async function dropTaskOnBoard(
  group: BoardGroup,
  draggedId: number,
  colKey: string,
  target: { taskId: number; placement: DropPlacement } | null,
) {
  const task = tasks().find((row) => row.id === draggedId);
  if (task == null) return;
  const now = Date.now();
  const labelMap = labelsByTask();
  const sourceCol = boardColumnKey(group, task, labelMap[task.id], now);
  const crossColumn = sourceCol !== colKey;
  try {
    if (crossColumn) await changeTaskBoardColumn(task, group, colKey);
    const all = visibleTasks();
    const columnTasks = crossColumn
      ? all.filter(
          (row) =>
            row.id !== draggedId &&
            boardColumnKey(group, row, labelMap[row.id], now) === colKey,
        )
      : all.filter((row) => boardColumnKey(group, row, labelMap[row.id], now) === colKey);
    let position: number | null = null;
    if (target != null) {
      if (!crossColumn && sortKey() !== "manual") {
        showToast("列内顺序由当前排序档决定 · 切到「排序 → 手工顺序」后可手动调整");
      } else {
        position = positionForDrop(columnTasks, draggedId, target.taskId, target.placement);
      }
    } else if (crossColumn || sortKey() === "manual") {
      position = positionForAppend(columnTasks, draggedId);
    } else {
      showToast("列内顺序由当前排序档决定 · 切到「排序 → 手工顺序」后可手动调整");
    }
    if (position != null) {
      await request("task.position", { id: draggedId, position });
    }
    if (crossColumn || position != null) await refresh();
  } catch (err) {
    showToast(`移动失败：${errText(err)}`);
    await refresh();
  }
}

/** 项目树拖拽落点（重排/嵌套/顶层）：全量 DFS 序写 sort_order，被拖项按需写 parent_uuid。 */
export async function dropProject(activeId: number, overId: number, mode: ProjectDropMode) {
  const list = projects();
  const active = list.find((project) => project.id === activeId);
  if (active == null) return;
  const plan = planProjectDrop(list, activeId, overId, mode);
  if (plan == null) return;
  const normalize = (value: string | null | undefined) => (value ?? "").trim();
  const parentChanged = normalize(active.parent_uuid) !== normalize(plan.parentUuid);
  try {
    for (const [id, sortOrder] of plan.order) {
      const current = list.find((project) => project.id === id);
      if (current == null) continue;
      const input: Record<string, unknown> = {};
      if (current.sort_order !== sortOrder) input.sort_order = sortOrder;
      if (id === activeId && parentChanged) input.parent_uuid = plan.parentUuid;
      if (Object.keys(input).length === 0) continue;
      await request("project.update", { id, input });
    }
    await refresh();
    const target = mode === "nest" ? list.find((project) => project.id === overId) : null;
    showToast(
      mode === "nest" && target != null
        ? `已移入「${target.title}」`
        : mode === "root"
          ? "已移到顶层"
          : "已调整项目顺序",
    );
  } catch (err) {
    showToast(`移动项目失败：${errText(err)}`);
    await refresh();
  }
}

/** 日历拖拽改期：按当前口径改 due_date / start_date（保留原时刻，口径见 drag.ts）。 */
export async function dropTaskOnCalendar(
  taskId: number,
  dayMs: number,
  basis: "due" | "start",
) {
  const task = tasks().find((row) => row.id === taskId);
  if (task == null) return;
  try {
    if (basis === "start") {
      const next = rescheduleStartDate(task.start_date, dayMs);
      if (next == null) return;
      await request("task.update", { id: taskId, input: { start_date: next } });
    } else {
      const next = rescheduleDue(task.due_date, dayMs);
      if (next == null) return;
      await request("task.update", { id: taskId, input: { due_date: next } });
    }
    await refresh();
    const d = new Date(dayMs);
    const label = basis === "start" ? "开始日期" : "截止日期";
    showToast(`「${task.title.slice(0, 20)}」已改${label}至 ${d.getMonth() + 1}月${d.getDate()}日`);
  } catch (err) {
    showToast(`改期失败：${errText(err)}`);
    await refresh();
  }
}

/** 回收站删除撤销窗口（对齐 Tauri：5s 后真删，窗口内点撤销取消提交）。 */
const pendingTrashPurges = new Map<number, { run: DelayedRun; task: Task }>();
let pendingTrashEmpty: { run: DelayedRun; tasks: Task[] } | null = null;

function pendingTrashHiddenIds(): Set<number> {
  const ids = new Set<number>();
  for (const id of pendingTrashPurges.keys()) ids.add(id);
  if (pendingTrashEmpty != null) {
    for (const task of pendingTrashEmpty.tasks) ids.add(task.id);
  }
  return ids;
}

export async function restoreTask(task: Task) {
  try {
    await request("trash.restore", { id: task.id });
    await loadTrash();
    await refresh();
    showToast(`已恢复「${task.title}」`);
  } catch (err) {
    showToast(`恢复任务失败：${errText(err)}`);
  }
}

/** 彻底删除单条（5s 撤销窗口：先乐观隐藏，窗口内撤销则取消提交）。 */
export async function purgeTask(task: Task) {
  trash.update((rows) => rows.filter((row) => row.id !== task.id));
  const run = createDelayedRun(async () => {
    pendingTrashPurges.delete(task.id);
    try {
      await request("trash.purge", { id: task.id });
      await loadTrash();
    } catch (err) {
      await loadTrash();
      showToast(`彻底删除失败：${errText(err)}`);
    }
  }, UNDO_DELETE_MS);
  pendingTrashPurges.set(task.id, { run, task });
  showToast(
    `已彻底删除「${task.title}」`,
    "撤销",
    () => {
      const entry = pendingTrashPurges.get(task.id);
      if (entry == null || !entry.run.cancel()) {
        showToast("已过撤销窗口，删除已提交");
        return;
      }
      pendingTrashPurges.delete(task.id);
      trash.set(sortTrashRows([...trash(), task]));
      showToast(`已撤销删除「${task.title}」`);
    },
    undefined,
    UNDO_DELETE_MS,
  );
}

/** 清空回收站（整批单笔 5s 撤销窗口，撤销一键整批恢复）。 */
export async function emptyTrash() {
  const snapshot = trash();
  if (snapshot.length === 0) return;
  trash.set([]);
  const run = createDelayedRun(async () => {
    pendingTrashEmpty = null;
    try {
      await request("trash.empty");
      await loadTrash();
      await refresh();
    } catch (err) {
      await loadTrash();
      showToast(`清空回收站失败：${errText(err)}`);
    }
  }, UNDO_DELETE_MS);
  pendingTrashEmpty = { run, tasks: snapshot };
  showToast(
    `已清空回收站（${snapshot.length} 项）`,
    "撤销",
    () => {
      const entry = pendingTrashEmpty;
      if (entry == null || !entry.run.cancel()) {
        showToast("已过撤销窗口，清空已提交");
        return;
      }
      pendingTrashEmpty = null;
      trash.set(sortTrashRows([...trash(), ...entry.tasks]));
      showToast(`已撤销清空（恢复 ${entry.tasks.length} 项）`);
    },
    undefined,
    UNDO_DELETE_MS,
  );
}

/** 手动刷新回收站（GPUI `refresh_trash` 同入口，不改变首屏忙碌态）。 */
export async function refreshTrash() {
  await loadTrash();
}

/** 批量恢复（回收站多选；逐条恢复后统一刷新列表与快照）。 */
export async function restoreTasks(tasks: Task[]) {
  if (tasks.length === 0) return;
  try {
    for (const task of tasks) await request("trash.restore", { id: task.id });
    await loadTrash();
    await refresh();
    showToast(
      tasks.length === 1 ? `已恢复「${tasks[0].title}」` : `已恢复 ${tasks.length} 项`,
    );
  } catch (err) {
    await loadTrash();
    showToast(`恢复任务失败：${errText(err)}`);
  }
}

/** 批量彻底删除（回收站多选；整批单笔 5s 撤销窗口，撤销一键整批恢复）。 */
export async function purgeTasks(tasks: Task[]) {
  if (tasks.length === 0) return;
  const snapshot = sortTrashRows(tasks);
  const ids = new Set(snapshot.map((task) => task.id));
  trash.update((rows) => rows.filter((row) => !ids.has(row.id)));
  const run = createDelayedRun(async () => {
    for (const task of snapshot) pendingTrashPurges.delete(task.id);
    try {
      for (const task of snapshot) await request("trash.purge", { id: task.id });
      await loadTrash();
    } catch (err) {
      await loadTrash();
      showToast(`彻底删除失败：${errText(err)}`);
    }
  }, UNDO_DELETE_MS);
  for (const task of snapshot) pendingTrashPurges.set(task.id, { run, task });
  showToast(
    snapshot.length === 1
      ? `已彻底删除「${snapshot[0].title}」`
      : `已彻底删除选中 ${snapshot.length} 项`,
    "撤销",
    () => {
      if (!run.cancel()) {
        showToast("已过撤销窗口，删除已提交");
        return;
      }
      for (const task of snapshot) pendingTrashPurges.delete(task.id);
      trash.set(sortTrashRows([...trash(), ...snapshot]));
      showToast(`已撤销删除（恢复 ${snapshot.length} 项）`);
    },
    undefined,
    UNDO_DELETE_MS,
  );
}

/** 清理过期回收站任务（按保留档位到期）；如实回报未同步而保留的 guarded 条数。 */
export async function purgeExpiredTrash(): Promise<number> {
  try {
    const result = await request<{ purged?: number; count?: number; guarded?: number }>(
      "trash.purge_expired",
    );
    const purged = result.purged ?? result.count ?? 0;
    await loadTrash();
    await refresh();
    showToast(purgeExpiredToast(result));
    return purged;
  } catch (err) {
    showToast(`清理过期任务失败：${errText(err)}`);
    return 0;
  }
}

/** 回收站保留档位（0 永久 / 7 / 30 / 90 天）。 */
export async function setTrashRetention(days: number) {
  try {
    await request("trash.retention.set", { days });
    trashRetentionDays.set(days);
    await loadTrash();
    showToast(days === 0 ? "已设为永久保留" : `回收站保留 ${days} 天`);
  } catch (err) {
    showToast(`设置保留天数失败：${errText(err)}`);
  }
}

// ══════════════ 提醒 / 重复 / 开始日期 ══════════════

/** 任务行角标：已挂提醒（快照投影，升序）。 */
export function taskReminders(taskId: number): { id: number; remind_at: number }[] {
  return remindersByTask()[taskId] ?? [];
}

export async function addReminder(
  taskId: number,
  remindAt: number,
  isConstant = false,
  intervalMs = constantReminderDefaultMinutes() * 60_000,
) {
  try {
    await request("reminder.create", {
      task_id: taskId,
      remind_at: remindAt,
      is_constant: isConstant ? 1 : 0,
      constant_interval_ms: intervalMs,
    });
    await reloadDetailIfSelected(taskId);
    await refresh({ detail: false });
    showToast("提醒已创建");
  } catch (err) {
    showToast(`添加提醒失败：${errText(err)}`);
  }
}

export async function removeReminder(taskId: number, reminderId: number) {
  try {
    await request("reminder.delete", { id: reminderId });
    await reloadDetailIfSelected(taskId);
    await refresh({ detail: false });
    showToast("已删除提醒");
  } catch (err) {
    showToast(`删除提醒失败：${errText(err)}`);
  }
}

/** 提醒推迟：core 的 snooze 路由=删旧铃+按新时刻重建（持续提醒保留原间隔）。 */
export async function snoozeReminder(taskId: number, reminder: Reminder, minutes: number) {
  try {
    // 锚点取 max(原提醒时刻, now)：未过期保持整点语义；过期后不连环再响（对齐 Tauri）。
    await request("reminder.snooze", {
      id: reminder.id,
      input: {
        task_id: taskId,
        remind_at: snoozeTargetMs(reminder.remind_at, minutes),
        is_constant: reminder.is_constant ?? 0,
        constant_interval_ms: reminder.constant_interval_ms ?? 300_000,
      },
    });
    await reloadDetailIfSelected(taskId);
    await refresh({ detail: false });
    showToast(`提醒已推迟 ${minutes} 分钟`);
  } catch (err) {
    showToast(`推迟提醒失败：${errText(err)}`);
  }
}

/** 提醒编辑：先建新铃再删旧铃（失败保留旧铃，避免半途丢提醒）；返回成功与否。 */
export async function updateReminder(
  taskId: number,
  reminderId: number,
  remindAt: number,
  isConstant: boolean,
  intervalMs: number,
): Promise<boolean> {
  try {
    const created = await request<{ id?: number } | null>("reminder.create", {
      task_id: taskId,
      remind_at: remindAt,
      is_constant: isConstant ? 1 : 0,
      constant_interval_ms: Math.max(60_000, Math.min(86_400_000, intervalMs)),
    });
    try {
      await request("reminder.delete", { id: reminderId });
    } catch (deleteErr) {
      if (created?.id != null) {
        await request("reminder.delete", { id: created.id }).catch(() => {});
      }
      throw deleteErr;
    }
    await reloadDetailIfSelected(taskId);
    await refresh({ detail: false });
    showToast("提醒已更新");
    return true;
  } catch (err) {
    showToast(`更新提醒失败：${errText(err)}`);
    return false;
  }
}

/** 重复规则：0 无 / 1 每天 / 2 每周 / 3 每月 / 4 每年（与 core 引擎同档）。 */
export const REPEAT_LABELS: Record<number, string> = {
  0: "不重复",
  1: "每天",
  2: "每周",
  3: "每月",
  4: "每年",
};

/** 重复结束条件（core REPEAT_END_* 同档）。 */
export const REPEAT_END_LABELS: Record<number, string> = {
  0: "永不",
  1: "按日期",
  2: "按次数",
};

// 重复规则写路径：连续点选（星期 chips / 每月序数）先在界面草稿即时生效，
// 120ms 内合并为最后一次完整意图再落库（避免逐键 patchTask+refresh 重渲染把下一击吞掉）。
let repeatPending: {
  task: Task;
  mode: number;
  endType: number;
  endParam: number;
  extra?: {
    repeat_weekdays?: number;
    repeat_from_done?: number;
    repeat_month_mode?: number;
    repeat_nth_week?: number;
  };
} | null = null;
let repeatTimer: ReturnType<typeof setTimeout> | null = null;
let repeatDraining = false;

async function drainRepeatWrites() {
  if (repeatDraining) return;
  repeatDraining = true;
  try {
    while (repeatPending != null) {
      const pending = repeatPending;
      repeatPending = null;
      const latest = detail()?.id === pending.task.id ? detail()! : pending.task;
      const weekdays = pending.extra?.repeat_weekdays ?? latest.repeat_weekdays ?? 0;
      const fromDone = pending.extra?.repeat_from_done ?? latest.repeat_from_done ?? 0;
      const monthMode = pending.extra?.repeat_month_mode ?? latest.repeat_month_mode ?? 0;
      const nthWeek = pending.extra?.repeat_nth_week ?? latest.repeat_nth_week ?? 0;
      await patchTask(pending.task.id, {
        repeat_mode: pending.mode,
        repeat_end_type: pending.mode === 0 ? 0 : pending.endType,
        repeat_end_param: pending.mode === 0 ? 0 : pending.endParam,
        repeat_weekdays: pending.mode === 2 || pending.mode === 3 ? weekdays : 0,
        repeat_from_done: pending.mode === 0 ? 0 : fromDone,
        repeat_month_mode: pending.mode === 3 ? monthMode : 0,
        repeat_nth_week: pending.mode === 3 ? nthWeek : 0,
      });
    }
  } finally {
    repeatDraining = false;
  }
}

/** 写重复规则（合并连点后落库：以最后一次调用的完整参数为准）。 */
export function setRepeat(
  task: Task,
  mode: number,
  endType = 0,
  endParam = 0,
  extra?: {
    repeat_weekdays?: number;
    repeat_from_done?: number;
    repeat_month_mode?: number;
    repeat_nth_week?: number;
  },
): Promise<void> {
  repeatPending = { task, mode, endType, endParam, extra };
  if (repeatTimer != null) clearTimeout(repeatTimer);
  repeatTimer = setTimeout(() => {
    repeatTimer = null;
    void drainRepeatWrites();
  }, 120);
  return Promise.resolve();
}

export async function setStartDate(task: Task, startDate: number | null) {
  await patchTask(task.id, { start_date: startDate });
}

// ══════════════ 模板 / 保存筛选器 ══════════════

export interface TemplatePayload {
  title?: string;
  notes?: string;
  priority?: number;
  due_offset_days?: number;
  subtasks?: string[];
}

export function parseTemplate(template: Template): TemplatePayload {
  try {
    return JSON.parse(template.payload) as TemplatePayload;
  } catch {
    return {};
  }
}

export async function saveTemplate(input: {
  id?: number;
  name: string;
  payload: TemplatePayload;
}) {
  try {
    const body = {
      name: input.name.trim(),
      payload: JSON.stringify(input.payload),
    };
    if (!body.name) return;
    if (input.id == null) {
      await request("template.create", body);
    } else {
      await request("template.update", { id: input.id, input: body });
    }
    await refresh();
    showToast(input.id == null ? "模板已创建" : "模板已保存");
  } catch (err) {
    showToast(`保存模板失败：${errText(err)}`);
  }
}

export async function deleteTemplate(id: number) {
  try {
    await request("template.delete", { id });
    await refresh();
    showToast("模板已删除");
  } catch (err) {
    showToast(`删除模板失败：${errText(err)}`);
  }
}

/** 套用模板：按 payload 存在键预填并创建任务（与 Tauri 前端同口径）。 */
export async function applyTemplate(template: Template, projectId?: number | null) {
  const payload = parseTemplate(template);
  const due =
    typeof payload.due_offset_days === "number"
      ? nextDue(payload.due_offset_days)
      : null;
  const created = await createTask({
    title: payload.title?.trim() || template.name,
    project_id: projectId ?? (view() === "project" ? activeProjectId() : null),
    due_date: due,
    priority: payload.priority ?? 0,
  });
  if (!created) return;
  for (const title of payload.subtasks ?? []) {
    if (title.trim()) {
      await request("subtask.create", { task_id: created.id, title: title.trim() });
    }
  }
  await refresh();
  selectTask(created.id);
}

export interface SavedFilterConditions {
  status?: "pending" | "doing" | "done" | "";
  priority_min?: number;
  project_ids?: number[];
  label_ids?: number[];
  due_within_days?: number;
  due_overdue?: boolean;
  favorite_only?: boolean;
  due_from?: number;
  due_until?: number;
  created_from?: number;
  done_from?: number;
  has_reminder?: boolean;
  has_attachment?: boolean;
  has_open_subtask?: boolean;
}

export function parseFilterConditions(filter: { conditions: string }): SavedFilterConditions {
  try {
    return JSON.parse(filter.conditions) as SavedFilterConditions;
  } catch {
    return {};
  }
}

/** 编辑/摘要用严格解析：损坏或非对象返回 null（避免用空条件覆盖原设置）。 */
export function parseFilterConditionsSafe(
  filter: { conditions: string },
): SavedFilterConditions | null {
  try {
    const parsed = JSON.parse(filter.conditions);
    return parsed != null && typeof parsed === "object" && !Array.isArray(parsed)
      ? (parsed as SavedFilterConditions)
      : null;
  } catch {
    return null;
  }
}

export async function saveSavedFilter(input: {
  id?: number;
  name: string;
  conditions: SavedFilterConditions;
}): Promise<boolean> {
  try {
    const body = {
      name: input.name.trim(),
      conditions: JSON.stringify(input.conditions),
    };
    if (!body.name) return false;
    if (input.id == null) {
      await request("filter.create", body);
    } else {
      await request("filter.update", { id: input.id, input: body });
    }
    await refresh();
    showToast(input.id == null ? "筛选器已创建" : "筛选器已保存");
    return true;
  } catch (err) {
    showToast(`保存筛选器失败：${errText(err)}`);
    return false;
  }
}

export async function deleteSavedFilter(id: number): Promise<boolean> {
  try {
    await request("filter.delete", { id });
    if (activeFilterId() === id) activeFilterId.set(null);
    await refresh();
    showToast("筛选器已删除");
    return true;
  } catch (err) {
    showToast(`删除筛选器失败：${errText(err)}`);
    return false;
  }
}

/** 打开共享筛选器编辑弹层：传 filter 走编辑（损坏条件置只读禁写），传 conditions 走预填新建。 */
export function openSavedFilterEditor(input?: {
  filter?: SavedFilter;
  conditions?: SavedFilterConditions;
}) {
  if (input?.filter != null) {
    const parsed = parseFilterConditionsSafe(input.filter);
    savedFilterEditor.set({
      id: input.filter.id,
      name: input.filter.name,
      conditions: parsed ?? {},
      conditionsBroken: parsed == null,
    });
    return;
  }
  savedFilterEditor.set({
    id: null,
    name: "",
    conditions: input?.conditions ?? {},
    conditionsBroken: false,
  });
}

export function closeSavedFilterEditor() {
  savedFilterEditor.set(null);
}

export function openSavedFilterDelete(filter: SavedFilter) {
  savedFilterDeleteTarget.set(filter);
}

export function closeSavedFilterDelete() {
  savedFilterDeleteTarget.set(null);
}

export function applySavedFilter(id: number | null) {
  activeFilterId.set(id);
}

// ══════════════ 归档项目 ══════════════

export async function restoreProject(project: Project) {
  try {
    await request("project.update", { id: project.id, input: { is_archived: 0 } });
    await refresh();
    showToast(`已恢复项目「${project.title}」`);
  } catch (err) {
    showToast(`恢复项目失败：${errText(err)}`);
  }
}

export async function updateProject(
  project: Project,
  input: {
    title?: string;
    hex_color?: string;
    description?: string | null;
    parent_uuid?: string | null;
    review_interval_days?: number | null;
  },
) {
  try {
    await request("project.update", { id: project.id, input });
    await refresh();
  } catch (err) {
    showToast(`保存项目失败：${errText(err)}`);
  }
}

// ══════════════ 统计 ══════════════

export async function loadStats(year: number | null = statsYear()) {
  statsLoading.set(true);
  statsError.set("");
  try {
    const result = await request<StatsAggregate>("stats.aggregate", year == null ? {} : { year });
    stats.set(result);
    statsYear.set(result.heatmap.year);
  } catch (err) {
    statsError.set(errText(err));
    showToast(`统计加载失败：${errText(err)}`);
  } finally {
    statsLoading.set(false);
  }
}

// ══════════════ 云同步 ══════════════

export async function loadSyncState() {
  try {
    const [config, crypto] = await Promise.all([
      request<SyncConfigView | null>("sync.config.get"),
      request<SyncCryptoStatus>("sync.crypto.status"),
    ]);
    syncConfig.set(config);
    syncCrypto.set(crypto);
    if (config) {
      const scope = syncHistoryScope();
      const history = await request<SyncHistoryRow[]>("sync.history", {
        scope,
        limit: 30,
      });
      syncHistory.set(history);
      void loadSyncLedger();
    } else {
      syncState.set(null);
    }
  } catch (err) {
    showToast(`同步状态加载失败：${errText(err)}`);
  }
}

/** 读取同步账本（远端桶指纹与水位线；失败静默置空）。 */
export async function loadSyncLedger() {
  try {
    const result = await request<{ running: boolean; state: SyncStateView | null }>("sync.status");
    syncState.set(result.state ?? null);
  } catch {
    syncState.set(null);
  }
}

/** 按范围重读同步历史（all / incremental / push_only / pull_only）。 */
export async function loadSyncHistory(scope: string) {
  syncHistoryScope.set(scope);
  try {
    const history = await request<SyncHistoryRow[]>("sync.history", {
      scope,
      limit: 30,
    });
    syncHistory.set(history);
  } catch (err) {
    showToast(`同步历史加载失败：${errText(err)}`);
  }
}

export interface SyncConfigInput {
  engine: "webdav" | "s3";
  endpoint: string;
  bucket: string;
  region: string;
  username: string;
  password: string;
  base_path: string;
  interval_minutes: number;
  auto_sync_enabled: boolean;
  sync_on_change: boolean;
  skip_tls_verify: boolean;
  timeout_seconds: number;
  session_token?: string;
}

export async function saveSync(input: SyncConfigInput) {
  syncBusy.set(true);
  try {
    const config = await request<SyncConfigView>("sync.config.save", input);
    syncConfig.set(config);
    if (isPlainHttpEndpoint(input.endpoint)) {
      showToast(
        "同步配置已保存：当前使用明文 HTTP，账号与密码可能被同网段嗅探，建议改用 https://",
        undefined,
        undefined,
        undefined,
        10_000,
      );
    } else {
      showToast("同步配置已保存");
    }
  } catch (err) {
    showToast(`保存同步配置失败：${errText(err)}`);
  } finally {
    syncBusy.set(false);
  }
}

export async function testSync(input: SyncConfigInput) {
  syncBusy.set(true);
  try {
    const result = await request<{ files: number }>("sync.test", input);
    showToast(`连接成功，云端根路径下 ${result.files} 个文件`);
  } catch (err) {
    showToast(`连接失败：${errText(err)}`);
  } finally {
    syncBusy.set(false);
  }
}

export async function initSyncPassword(password: string) {
  try {
    await request("sync.crypto.init", { password });
    await loadSyncState();
    showToast("同步密码已设置，Data Key 已生成");
  } catch (err) {
    showToast(`设置同步密码失败：${errText(err)}`);
  }
}

export async function unlockSyncPassword(password: string) {
  try {
    await request("sync.crypto.unlock", { password });
    keyMismatch.set(false);
    syncError.set("");
    await loadSyncState();
    showToast("同步加密已解锁");
  } catch (err) {
    showToast(`解锁失败：${errText(err)}`);
  }
}

export async function changeSyncPassword(oldPassword: string, newPassword: string) {
  try {
    await request("sync.crypto.change", {
      old_password: oldPassword,
      new_password: newPassword,
    });
    await loadSyncState();
    showToast("同步密码已修改");
  } catch (err) {
    showToast(`修改同步密码失败：${errText(err)}`);
  }
}

export function lockSyncCrypto() {
  void request("sync.crypto.lock")
    .then(() => loadSyncState())
    .then(() => showToast("同步加密已锁定"));
}

/** 忘记本机系统钥匙串里的同步密码缓存（当前会话解锁态保留，下次启动需重新输入）。 */
export async function forgetSyncPasswordCache() {
  try {
    await request("sync.crypto.forget");
    showToast("已清除本机密码缓存（当前会话仍保持解锁）");
  } catch (err) {
    showToast(`清除本机密码缓存失败：${errText(err)}`);
  }
}

export async function exportSyncBundle(): Promise<unknown | null> {
  try {
    return await request<unknown>("sync.crypto.bundle.export");
  } catch (err) {
    showToast(`导出密钥包失败：${errText(err)}`);
    return null;
  }
}

export async function importSyncBundle(bundle: unknown, password: string, force: boolean) {
  try {
    await request("sync.crypto.bundle.import", { bundle, password, force });
    keyMismatch.set(false);
    syncError.set("");
    await loadSyncState();
    showToast("密钥包已导入");
  } catch (err) {
    showToast(`导入密钥包失败：${errText(err)}`);
  }
}

/** KeyMismatch 恢复：本机密钥为准，全量重传覆盖云端。 */
export async function rekeyCloud() {
  syncBusy.set(true);
  try {
    const result = await request<{
      pushed_modules: number;
      uploaded_attachments: number;
      duration_ms: number;
    }>("sync.rekey");
    keyMismatch.set(false);
    syncError.set("");
    syncRunPhase.set("idle");
    showToast(
      `云端已按本机密钥重加密：${result.pushed_modules} 个模块 / ${result.uploaded_attachments} 个附件，${result.duration_ms}ms`,
    );
    await loadSyncState();
  } catch (err) {
    showToast(`重加密失败：${errText(err)}`);
  } finally {
    syncBusy.set(false);
  }
}

/** v1 → v2 密钥方案迁移（危险操作，UI 二次确认）。 */
export async function upgradeSyncV2(password: string) {
  syncBusy.set(true);
  try {
    await request("sync.crypto.upgrade_v2", { sync_password: password });
    await loadSyncState();
    showToast("已升级 v2 密钥方案，云端已重加密");
  } catch (err) {
    showToast(`升级 v2 失败：${errText(err)}`);
  } finally {
    syncBusy.set(false);
  }
}

/** 取消正在进行的同步（协作式：在途分片自然结束后返回 Cancelled）。 */
export async function cancelSync() {
  try {
    const result = await request<{ cancelled: boolean }>("sync.cancel");
    showToast(result.cancelled ? "已请求取消同步" : "当前没有进行中的同步");
  } catch (err) {
    showToast(`取消同步失败：${errText(err)}`);
  }
}

let lastSyncAt = 0;
let onChangeTimer: ReturnType<typeof setTimeout> | null = null;

/** 修改后立即同步：5s 防抖（与 Tauri sync_scheduler 同口径），同步动作不回流触发。 */
function scheduleOnChangeSync() {
  const config = syncConfig();
  // P1-13：补齐 auto_sync_enabled 门控（与其它端一致）；去掉 8s 节流直接丢弃
  // 编辑的行为（5s 防抖窗口已合并连续编辑），并统一走 push_only 轻通道。
  if (!config?.sync_on_change || !config?.auto_sync_enabled || !syncCrypto().unlocked) return;
  if (onChangeTimer != null) clearTimeout(onChangeTimer);
  onChangeTimer = setTimeout(() => {
    onChangeTimer = null;
    void runSyncNow(true, "push_only", "background").then((outcome) => {
      // 引擎忙被跳过时补排一轮，避免本轮编辑丢失
      if (outcome.skipped) scheduleOnChangeSync();
    });
  }, 5000);
}

export type SyncMode = "now" | "push_only" | "pull_then_push" | "force";

export interface SyncOutcome {
  ok: boolean;
  skipped?: boolean;
  cancelled?: boolean;
  error?: string;
}

let syncProgressTimer: ReturnType<typeof setInterval> | null = null;

function stopSyncProgressPolling() {
  if (syncProgressTimer != null) {
    clearInterval(syncProgressTimer);
    syncProgressTimer = null;
  }
}

/**
 * 同步期间轮询 Rust `sync.progress`（200ms）：等价 Tauri 的 `sync-progress` 事件流，
 * 逐模块推送/拉取/合并文案与百分比在设置页进度条与状态栏实时刷新。
 */
function startSyncProgressPolling() {
  stopSyncProgressPolling();
  syncProgress.set(IDLE_SYNC_PROGRESS);
  const poll = async () => {
    if (!syncRunning()) return;
    try {
      const frame = normalizeSyncProgress(await request<unknown>("sync.progress"));
      if (syncRunning()) syncProgress.set(frame);
    } catch {
      // 瞬态错误：下一拍再取，不打断同步
    }
  };
  void poll();
  syncProgressTimer = setInterval(() => void poll(), 200);
}

let syncSuccessTimer: ReturnType<typeof setTimeout> | null = null;
let syncBackoffMs = 0;
let syncBackoffUntil = 0;

function scheduleSyncSuccessClear() {
  if (syncSuccessTimer != null) clearTimeout(syncSuccessTimer);
  if (!platform.desktop) return;
  syncSuccessTimer = setTimeout(() => {
    syncSuccessTimer = null;
    if (syncRunPhase() === "success") syncRunPhase.set("idle");
  }, 1800);
}

export async function runSyncNow(
  silent = false,
  mode: SyncMode = "now",
  origin: "manual" | "background" | "exit" = "manual",
): Promise<SyncOutcome> {
  if (syncBusy()) {
    if (!silent) showToast("已有同步任务在进行中（可在设置页取消）");
    return { ok: false, skipped: true };
  }
  syncBusy.set(true);
  syncRunning.set(true);
  syncRunPhase.set("syncing");
  syncError.set("");
  startSyncProgressPolling();
  lastSyncAt = Date.now();
  try {
    const result = await request<{
      skipped?: boolean;
      cancelled?: boolean;
      pushed_modules?: number;
      pulled_modules?: number;
      uploaded_attachments?: number;
      downloaded_attachments?: number;
      conflicts?: number;
      duration_ms?: number;
      pulled?: number;
      pushed?: number;
      errors?: unknown[];
    }>("sync.now", { mode, origin, wait_for_idle_ms: origin === "exit" ? 10_000 : 3000 });
    if (!silent) {
      showToast(
        result.cancelled
          ? "同步已取消"
          : result.skipped
            ? "已有同步在进行中，请稍后再试"
            : `${syncResultSummary(result)}，冲突 ${result.conflicts ?? 0}，${result.duration_ms ?? 0}ms`,
      );
    }
    const errors = Array.isArray(result.errors) ? result.errors.map((e) => String(e)) : [];
    if (result.skipped || result.cancelled) {
      if (syncRunPhase() === "syncing") syncRunPhase.set("idle");
    } else if (errors.length > 0) {
      // P1-9：Ok 但 errors 非空是部分失败——不进成功态、不清退避
      const text = `部分模块同步失败：${errors.join("；")}`;
      syncError.set(text);
      syncRunPhase.set("error");
      if (!silent) showToast(text);
      if (origin === "background") {
        syncBackoffMs = syncBackoffMs === 0 ? 60_000 : Math.min(900_000, syncBackoffMs * 2);
        syncBackoffUntil = Date.now() + syncBackoffMs;
      }
    } else {
      syncRunPhase.set("success");
      keyMismatch.set(false);
      syncError.set("");
      syncBackoffMs = 0;
      syncBackoffUntil = 0;
      scheduleSyncSuccessClear();
    }
    await refresh();
    await loadSyncState();
    if (result.skipped || result.cancelled) {
      return { ok: false, skipped: result.skipped, cancelled: result.cancelled };
    }
    if (errors.length > 0) {
      return { ok: false, error: errors.join("；") };
    }
    return { ok: true };
  } catch (err) {
    const text = errText(err);
    // P1-11：取消是用户主动操作，显示中性提示而非红色失败/退避
    if (text.includes("[cancelled]")) {
      if (!silent) showToast("同步已取消");
      if (syncRunPhase() === "syncing") syncRunPhase.set("idle");
      await loadSyncState();
      return { ok: false, cancelled: true };
    }
    const action = syncErrorAction(text);
    syncError.set(text);
    syncRunPhase.set("error");
    if (action === "recovery") {
      keyMismatch.set(true);
      if (!silent) {
        showToast("同步密钥不匹配：请到「同步恢复」选择恢复方式");
      } else {
        // 后台/启动同步命中密钥不匹配：与 Tauri 事件路由同口径，提示并直达同步设置分区。
        showToast("同步密钥不匹配：请到「同步恢复」选择恢复方式");
        if (phase() === "ready" && platform.desktop) openSettings("sync");
      }
    } else if (action === "unlock") {
      if (!silent) showToast(`同步密码未解锁或已失效：${text}`);
    } else if (action === "upgrade") {
      if (!silent) showToast(`云端载荷版本高于本端，请升级应用：${text}`);
    } else if (!silent) {
      showToast(`同步失败：${text}`);
    }
    if (origin === "background") {
      syncBackoffMs = syncBackoffMs === 0 ? 60_000 : Math.min(900_000, syncBackoffMs * 2);
      syncBackoffUntil = Date.now() + syncBackoffMs;
    }
    await loadSyncState();
    return { ok: false, error: text };
  } finally {
    stopSyncProgressPolling();
    syncBusy.set(false);
    syncRunning.set(false);
    syncProgress.set(IDLE_SYNC_PROGRESS);
    lastSyncAt = Date.now();
  }
}

/** 无头测试共享同一个临时数据目录（`orbit-nsh-test-*`）：前序用例保存过同步配置与密钥，
 *  启动自动同步与退出 flush 跳过该目录，避免测试进程访问真实网络并留下在途同步状态。 */
function isEphemeralTestDataDir(): boolean {
  return dataDir().includes("orbit-nsh-test-");
}

/** 启动后延迟强制同步（对齐 Tauri use-startup-sync：未配置/未解锁跳过，失败静默）。 */
async function startupForceSync() {
  if (phase() !== "ready" || syncBusy() || isEphemeralTestDataDir()) return;
  try {
    const config = await request<SyncConfigView | null>("sync.config.get");
    if (!config) return;
    const crypto = await request<SyncCryptoStatus>("sync.crypto.status");
    if (!crypto.unlocked) return;
    await runSyncNow(true, "force", "background");
  } catch {
    // 启动场景静默，不阻断
  }
}

/** 退出前尽力同步一次（origin=exit），5s 超时后仍退出；无配置/未解锁直接退出。 */
export async function quitWithSync() {
  if (exitSyncing()) return;
  if (
    platform.desktop &&
    !isEphemeralTestDataDir() &&
    syncConfig() != null &&
    syncCrypto().unlocked
  ) {
    exitSyncing.set(true);
    try {
      await Promise.race([
        runSyncNow(true, "force", "exit"),
        new Promise<void>((resolve) => setTimeout(resolve, 12000)),
      ]);
    } catch {
      // 退出同步尽力而为
    } finally {
      exitSyncing.set(false);
    }
  }
  Application.quit();
}

export async function disconnectSync() {
  try {
    await request("sync.disconnect");
    syncConfig.set(null);
    await loadSyncState();
    showToast("已断开云同步（云端数据保留）");
  } catch (err) {
    showToast(`断开同步失败：${errText(err)}`);
  }
}

// ══════════════ 全量备份 ══════════════

export async function loadBackups() {
  try {
    const [list, prefs] = await Promise.all([
      request<BackupEntry[]>("backup.list"),
      request<BackupPrefs>("backup.prefs.get"),
    ]);
    untracked(() => {
      backups.set(list);
      backupPrefs.set(prefs);
    });
  } catch (err) {
    showToast(`备份列表加载失败：${errText(err)}`);
  }
}

export async function createBackup(uploadCloud: boolean) {
  try {
    const result = await request<{ path: string; bytes: number }>("backup.create", {
      upload_cloud: uploadCloud,
    });
    showToast(`备份已生成：${result.path}（${formatBytes(result.bytes)}）`);
    await loadBackups();
  } catch (err) {
    showToast(`备份失败：${errText(err)}`);
  }
}

export async function previewBackup(path: string): Promise<BackupPreview | null> {
  try {
    return await request<BackupPreview>("backup.preview", { path });
  } catch (err) {
    showToast(`备份预览失败：${errText(err)}`);
    return null;
  }
}

/** 选任意本地全量备份文件（跨设备拷贝/下载的 .orfullsync 等）；取消返回 null。 */
export async function pickBackupFilePath(): Promise<string | null> {
  try {
    const path = await FileDialog.openFile({
      title: "选择 Orbit 全量备份",
      filters: [
        { name: "Orbit 全量备份", extensions: ["orfullsync", "waitfullsync", "orsync"] },
      ],
    });
    return path ?? null;
  } catch (err) {
    showToast(`选择备份文件失败：${errText(err)}`);
    return null;
  }
}

export async function restoreBackup(path: string, ignoreSchemaMismatch: boolean) {
  try {
    await request("backup.restore", {
      path,
      ignore_schema_mismatch: ignoreSchemaMismatch,
    });
    await refresh();
    await loadBackups();
    showToast("备份已恢复");
  } catch (err) {
    showToast(`恢复失败：${errText(err)}`);
  }
}

export async function deleteBackup(path: string) {
  try {
    await request("backup.delete", { path });
    await loadBackups();
    showToast("备份已删除");
  } catch (err) {
    showToast(`删除备份失败：${errText(err)}`);
  }
}

export async function saveBackupPrefs(prefs: BackupPrefs) {
  try {
    const saved = await request<BackupPrefs>("backup.prefs.save", prefs);
    backupPrefs.set(saved ?? prefs);
    showToast("备份偏好已保存");
  } catch (err) {
    showToast(`保存备份偏好失败：${errText(err)}`);
  }
}

/** 自动备份 tick：由后台 60s 周期调用；到点且同步密码已解锁时执行（结果静默刷新列表）。 */
async function autoBackupTick() {
  if (phase() !== "ready") return;
  try {
    const result = await request<{
      ran: boolean;
      ok?: boolean;
      reason?: string;
      local_path?: string | null;
      error?: string | null;
    }>("backup.tick");
    if (result.ran && result.ok) {
      await loadBackups();
      showToast("自动备份已完成");
    } else if (result.ran && result.ok === false && result.error) {
      showToast(`自动备份失败：${result.error}`);
      await loadBackups();
    }
  } catch {
    // 瞬态错误：下一轮再试
  }
}

/** 系统保存对话框导出（取消返回 null）。 */
async function pickExportTarget(defaultName: string): Promise<string | null> {
  try {
    return await FileDialog.saveFile({ fileName: defaultName });
  } catch {
    return null;
  }
}

/** 用系统默认应用打开导出文件（不在前台弹提示失败）。 */
export async function openExportedFile(path: string) {
  try {
    await openPath(path);
  } catch (err) {
    showToast(`打开文件失败：${errText(err)}`);
  }
}


// ══════════════ 导出 / 导入 ══════════════

export async function exportIcs() {
  try {
    const target = platform.desktop ? await pickExportTarget("orbit.ics") : null;
    if (platform.desktop && target == null) return null;
    const result = await request<{ path: string; bytes: number }>(
      "export.ics",
      target ? { target } : {},
    );
    showToast(`ICS 已导出：${result.path}（${formatBytes(result.bytes)}）`);
    return result.path;
  } catch (err) {
    showToast(`导出失败：${errText(err)}`);
    return null;
  }
}

export async function exportPlaintext(format: "json" | "csv", includeDeleted = false) {
  try {
    const stamp = new Date().toISOString().slice(0, 10);
    const target = platform.desktop
      ? await pickExportTarget(`orbit-plaintext-${stamp}.${format}`)
      : null;
    if (platform.desktop && target == null) return null;
    const result = await request<{ path: string; bytes: number }>("export.plaintext", {
      format,
      exclude_deleted: !includeDeleted,
      ...(target ? { target } : {}),
    });
    showToast(`明文 ${format.toUpperCase()} 已导出：${result.path}（${formatBytes(result.bytes)}）`);
    return result.path;
  } catch (err) {
    showToast(`导出失败：${errText(err)}`);
    return null;
  }
}

export interface PickedCsv {
  name: string;
  content: string;
}

export async function pickCsvFile(): Promise<PickedCsv | null> {
  try {
    const limits = csvImportLimits();
    const files = await Picker.pickFiles({
      multiple: false,
      maxSize: limits.max_bytes,
      filters: [{ name: "表格/日历", extensions: ["csv", "ics"] }],
    });
    const picked = files[0];
    if (!picked) return null;
    if (!picked.file) {
      showToast(`文件过大，未能读取：${picked.name}`);
      return null;
    }
    const bytes = await picked.file.bytes();
    if (bytes.byteLength > limits.max_bytes) {
      showToast(`文件超过上限（${Math.round(limits.max_bytes / 1024 / 1024)} MB）`);
      return null;
    }
    return { name: picked.name, content: new TextDecoder("utf-8").decode(bytes) };
  } catch (err) {
    showToast(`选择文件失败：${errText(err)}`);
    return null;
  }
}

export async function previewCsv(content: string, preset: string) {
  return request<CsvImportPreview>("import.csv.preview", { content, preset });
}

/** 启动可取消导入任务并轮询到结束（与 Tauri 作业语义一致）。 */
export async function startCsvImport(
  content: string,
  preset: string,
  onProgress?: (status: CsvImportStatus) => void,
) {
  importBusy.set(true);
  importProgress.set(null);
  try {
    const started = await request<{ job_id: string }>("import.csv.start", {
      content,
      preset,
    });
    const jobId = started.job_id;
    importJobId.set(jobId);
    let last: CsvImportStatus | null = null;
    for (let tick = 0; tick < 1200; tick += 1) {
      await new Promise((resolve) => setTimeout(resolve, 250));
      const status = await request<CsvImportStatus>("import.csv.status", {
        job_id: jobId,
      });
      last = status;
      importProgress.set({
        processed: status.processed,
        total: status.total ?? null,
      });
      onProgress?.(status);
      if (status.finished || status.error || status.cancelled) break;
    }
    await request("import.csv.drop", { job_id: jobId });
    await refresh();
    if (last?.cancelled) {
      showToast("导入已取消");
    } else if (last?.error) {
      showToast(`导入结束（有错误）：${last.error}`);
    } else if (last?.stats) {
      showToast(
        `导入完成：成功 ${last.stats.success} / 跳过 ${last.stats.skipped} / 失败 ${last.stats.failed}`,
      );
    }
    return last;
  } catch (err) {
    showToast(`导入失败：${errText(err)}`);
    return null;
  } finally {
    importBusy.set(false);
    importJobId.set(null);
    importProgress.set(null);
  }
}

/** 取消进行中的 CSV 导入（协作式：core 在当前行边界停止）。 */
export async function cancelCsvImport() {
  const jobId = importJobId();
  if (!jobId) return;
  try {
    await request("import.csv.cancel", { job_id: jobId });
    showToast("已请求取消导入");
  } catch (err) {
    showToast(`取消导入失败：${errText(err)}`);
  }
}

// ══════════════ 通知历史 / 提醒轮询 / 托盘 ══════════════

export const notifyEnabled = signal(false);
export const appearanceMode = signal<"system" | "light" | "dark">("system");
/** 字号五档（Argus/GPUI 0.923 / 1 / 1.077 / 1.154 / 1.231）。 */
export const FONT_SIZE_SCALES = [0.923, 1, 1.077, 1.154, 1.231];
export const FONT_SIZE_LABELS = ["很小", "小", "标准", "大", "很大"];
export const fontSizeLevel = signal(1);

/** 字重五档（300 / 400 / 500 / 600 / 700，默认常规）。 */
export const FONT_WEIGHTS = [300, 400, 500, 600, 700];
export const FONT_WEIGHT_LABELS = ["细", "常规", "中粗", "半粗", "粗"];
export const fontWeightLevel = signal(1);
/** 界面字体族（空 = 系统默认；与 GPUI 外观「字体家族」同语义，容器继承）。 */
export const fontFamily = signal("");
export const FONT_FAMILY_CHOICES = [
  { value: "", label: "系统默认" },
  { value: "system-ui", label: "系统 UI（system-ui）" },
  { value: "Segoe UI", label: "Segoe UI" },
  { value: "Microsoft YaHei", label: "微软雅黑" },
  { value: "PingFang SC", label: "苹方" },
  { value: "Noto Sans SC", label: "Noto Sans SC" },
  { value: "Inter", label: "Inter" },
] as const;
/** 界面密度三档（与 GPUI/Rune 同口径）：紧凑/标准/宽松。 */
export type InterfaceDensity = "compact" | "standard" | "comfortable";
export const DENSITY_LABELS: Record<InterfaceDensity, string> = {
  compact: "紧凑",
  standard: "标准",
  comfortable: "宽松",
};
export const density = signal<InterfaceDensity>("standard");
export function listRowHeight(): number {
  const value = density();
  return value === "compact" ? 44 : value === "comfortable" ? 64 : 56;
}
export function listRowHeightClass(): string {
  const value = density();
  return value === "compact" ? "h-[44px]" : value === "comfortable" ? "h-[64px]" : "h-[56px]";
}
export function tableRowHeight(): number {
  const value = density();
  return value === "compact" ? 24 : value === "comfortable" ? 40 : 32;
}
export function tableRowHeightClass(): string {
  const value = density();
  return value === "compact" ? "h-[24px]" : value === "comfortable" ? "h-[40px]" : "h-[32px]";
}
/** 应用内减少动效三态（跟随系统/开启/关闭；覆盖系统设置）。 */
export type ReduceMotionPref = "system" | "on" | "off";
export const reduceMotionPref = signal<ReduceMotionPref>("system");
export const appReduceMotion = computed(
  () => reduceMotionPref() === "on" || (reduceMotionPref() === "system" && reduceMotion()),
);
/** 强调色（CSS hex，null = 跟随 Argus 主题默认 primary）。 */
export const accentColor = signal<string | null>(null);

export async function setNotifyEnabled(enabled: boolean) {
  if (!enabled) {
    notifyEnabled.set(false);
    await Storage.setItem("orbit_notify", "0");
    return;
  }
  try {
    const permission = await Notifications.requestPermission();
    notifyEnabled.set(permission === "granted");
    await Storage.setItem("orbit_notify", notifyEnabled() ? "1" : "0");
    if (!notifyEnabled()) showToast("系统未授予通知权限");
  } catch (err) {
    showToast(`请求通知权限失败：${errText(err)}`);
  }
}

export function setAppearance(mode: "system" | "light" | "dark") {
  appearanceMode.set(mode);
  try {
    setColorScheme(mode);
  } catch {
    // 无桌面表面（测试/未知平台）时只记住偏好
  }
  void Storage.setItem("orbit_appearance", mode);
  void mirrorShared("theme_mode", mode);
}

/** 字号五档：只缩文字不缩几何（nsh 0.10 setFontScale），持久化档位本身便于跨壳对齐。 */
export function setFontSizeLevel(level: number) {
  const next = Math.max(0, Math.min(4, level));
  fontSizeLevel.set(next);
  void Storage.setItem("orbit_font_size_level", String(next));
  void mirrorShared("font_size_level", String(next));
}

export function setFontWeightLevel(level: number) {
  const next = Math.max(0, Math.min(4, level));
  fontWeightLevel.set(next);
  void Storage.setItem("orbit_font_weight_level", String(next));
  void mirrorShared("font_weight_level", String(next));
}

export function setFontFamily(next: string) {
  const value = next.trim();
  fontFamily.set(value);
  void Storage.setItem("orbit_font_family", value);
  void mirrorShared("font_family", value);
}

export function setDensity(next: InterfaceDensity) {
  density.set(next);
  void Storage.setItem("orbit_density", next);
}

export function setReduceMotionPref(next: ReduceMotionPref) {
  reduceMotionPref.set(next);
  void Storage.setItem("orbit_reduce_motion", next);
}

export function setAccentColor(color: string | null) {
  accentColor.set(color);
  void Storage.setItem("orbit_accent", color ?? "");
  void mirrorShared("custom_palette_accent", color);
}

// ── 主题预设 / 自定义主题（对齐 Tauri color-theme） ──
export const themePresetId = signal<string>(DEFAULT_THEME_PRESET_ID);
export const customThemes = signal<CustomTheme[]>([]);
export const customThemeId = signal<string | null>(null);

export const activeCustomTheme = computed<CustomTheme | null>(() => {
  const id = customThemeId();
  if (id == null) return null;
  return customThemes().find((row) => row.id === id) ?? null;
});

/** ThemeScope tokens：GPUI 已停用预设/自定义主题/强调色覆盖（旧数据保留但不生效）。 */
export const themeTokens = computed<Record<string, string> | undefined>(() => undefined);

function persistCustomThemes(list: CustomTheme[]) {
  customThemes.set(list);
  void Storage.setItem("orbit_custom_themes", JSON.stringify(list));
  void mirrorShared("color_theme_custom_themes", JSON.stringify(list));
}

export function setThemePreset(id: string) {
  themePresetId.set(id);
  customThemeId.set(null);
  void Storage.setItem("orbit_theme_preset", id);
  void Storage.setItem("orbit_custom_theme_id", "");
  void mirrorShared("color_palette", id === DEFAULT_THEME_PRESET_ID ? "system" : id);
  void mirrorShared("color_theme_current_custom_id", null);
  const preset = THEME_PRESETS.find((row) => row.id === id);
  if (preset != null) {
    setAppearance(preset.mode);
    setAccentColor(preset.accent);
    showToast(`已切换主题「${preset.label}」`);
  } else {
    setAccentColor(null);
    showToast("已切换默认主题");
  }
}

/** 退出预设/自定义主题（切回默认 Apple token），保留用户强调色。 */
export function clearThemePreset() {
  themePresetId.set(DEFAULT_THEME_PRESET_ID);
  customThemeId.set(null);
  void Storage.setItem("orbit_theme_preset", DEFAULT_THEME_PRESET_ID);
  void Storage.setItem("orbit_custom_theme_id", "");
  void mirrorShared("color_palette", "system");
  void mirrorShared("color_theme_current_custom_id", null);
}

export function applyCustomTheme(id: string, silent = false) {
  const theme = customThemes().find((row) => row.id === id);
  if (theme == null) return;
  customThemeId.set(id);
  themePresetId.set(DEFAULT_THEME_PRESET_ID);
  void Storage.setItem("orbit_custom_theme_id", id);
  void Storage.setItem("orbit_theme_preset", DEFAULT_THEME_PRESET_ID);
  void mirrorShared("color_palette", "custom");
  void mirrorShared("color_theme_current_custom_id", id);
  setAppearance(theme.mode);
  setAccentColor(theme.accent);
  if (!silent) showToast(`已应用自定义主题「${theme.name}」`);
}

export function addCustomTheme(name: string, accent: string, mode: "light" | "dark"): CustomTheme {
  const theme: CustomTheme = {
    id: `t${Date.now()}${Math.floor(Math.random() * 1000)}`,
    name: name.trim(),
    accent,
    mode,
  };
  persistCustomThemes([...customThemes(), theme]);
  applyCustomTheme(theme.id, true);
  showToast(`已添加自定义主题「${theme.name}」`);
  return theme;
}

/** 编辑已有自定义主题（保留 id；当前激活时立即应用新配色并同步外观模式）。 */
export function updateCustomTheme(
  id: string,
  name: string,
  accent: string,
  mode: "light" | "dark",
): CustomTheme | null {
  const target = customThemes().find((row) => row.id === id);
  if (target == null) return null;
  const updated: CustomTheme = {
    ...target,
    name: name.trim() || target.name,
    accent,
    mode,
  };
  persistCustomThemes(customThemes().map((row) => (row.id === id ? updated : row)));
  if (customThemeId() === id) {
    setAppearance(mode);
    setAccentColor(accent);
  }
  showToast(`已更新自定义主题「${updated.name}」`);
  return updated;
}

export function deleteCustomTheme(id: string) {
  const target = customThemes().find((row) => row.id === id);
  if (target == null) return;
  persistCustomThemes(customThemes().filter((row) => row.id !== id));
  if (customThemeId() === id) {
    customThemeId.set(null);
    void Storage.setItem("orbit_custom_theme_id", "");
    themePresetId.set(DEFAULT_THEME_PRESET_ID);
    void Storage.setItem("orbit_theme_preset", DEFAULT_THEME_PRESET_ID);
  }
  showToast(`已删除自定义主题「${target.name}」`);
}

/** 启动偏好读取键（并行读取，减少逐键串行 Storage 等待）。 */
const PREFERENCE_STORAGE_KEYS = [
  "orbit_notify",
  "orbit_appearance",
  "orbit_font_size_level",
  "orbit_ui_scale",
  "orbit_font_weight_level",
  "orbit_font_family",
  "orbit_density",
  "orbit_reduce_motion",
  "orbit_accent",
  "orbit_theme_preset",
  "orbit_custom_themes",
  "orbit_custom_theme_id",
  "orbit_sidebar_collapsed",
  "orbit_capacity_budget_minutes",
  "orbit_layout",
  "orbit_sort_key",
  "orbit_sort_dir",
  "orbit_show_done",
  "orbit_calendar_basis",
  "orbit_desc_preview",
  "orbit_desc_preview_delay",
  "orbit_reminder_interval_minutes",
  "orbit_overdue_collapsed",
  "orbit_window_pinned",
] as const;

export async function loadPreferences() {
  sharedPrefsLoading = true;
  try {
    try {
      const shared = await request<{
        updated_at?: number;
        values?: Record<string, string>;
      } | null>("prefs.get");
      const localAt = Number(await Storage.getItem("orbit_shared_prefs_at")) || 0;
      if (shared?.values != null && Number(shared.updated_at ?? 0) > localAt) {
        await adoptSharedPreferences(shared.values);
        await Storage.setItem("orbit_shared_prefs_at", String(shared.updated_at ?? 0));
      }
    } catch {
      // 无共享镜像时退回纯本地偏好
    }
    const entries = await Promise.all(
      PREFERENCE_STORAGE_KEYS.map(async (key) => [key, await Storage.getItem(key)] as const),
    );
    const pref: Record<string, string | null> = Object.fromEntries(entries);
    notifyEnabled.set(pref.orbit_notify === "1");
    if (pref.orbit_window_pinned === "1") {
      windowPinned.set(true);
      try {
        Window.get("main")?.set({ level: "aboveDock" });
      } catch {
        // 无窗口环境（无头测试）只恢复状态
      }
    }
    const appearance = pref.orbit_appearance;
    if (appearance === "light" || appearance === "dark" || appearance === "system") {
      setAppearance(appearance);
    }
    const levelRaw = pref.orbit_font_size_level;
    const level = levelRaw == null || levelRaw === "" ? Number.NaN : Number(levelRaw);
    if (Number.isFinite(level) && level >= 0 && level <= 4) {
      setFontSizeLevel(level);
    } else {
      // 兼容上一版「界面缩放」持久化：按最接近的档位映射。
      const scale = Number(pref.orbit_ui_scale);
      if (Number.isFinite(scale) && scale >= 80 && scale <= 110) {
        let nearest = 0;
        for (let i = 1; i < FONT_SIZE_SCALES.length; i += 1) {
          if (
            Math.abs(FONT_SIZE_SCALES[i] * 100 - scale) <
            Math.abs(FONT_SIZE_SCALES[nearest] * 100 - scale)
          ) {
            nearest = i;
          }
        }
        fontSizeLevel.set(nearest);
      }
    }
    const weightRaw = pref.orbit_font_weight_level;
    const weight = weightRaw == null || weightRaw === "" ? Number.NaN : Number(weightRaw);
    if (Number.isFinite(weight) && weight >= 0 && weight <= 4) {
      fontWeightLevel.set(weight);
    }
    if (pref.orbit_font_family != null) fontFamily.set(pref.orbit_font_family);
    const densitySaved = pref.orbit_density;
    if (densitySaved === "compact" || densitySaved === "standard" || densitySaved === "comfortable") {
      density.set(densitySaved);
    }
    const motionSaved = pref.orbit_reduce_motion;
    if (motionSaved === "system" || motionSaved === "on" || motionSaved === "off") {
      reduceMotionPref.set(motionSaved);
    }
    const accent = pref.orbit_accent;
    if (accent && /^#[0-9a-f]{6}$/i.test(accent)) accentColor.set(accent);
    const presetSaved = pref.orbit_theme_preset;
    if (presetSaved != null && presetSaved !== "") themePresetId.set(presetSaved);
    const customsRaw = pref.orbit_custom_themes;
    if (customsRaw != null && customsRaw !== "") {
      try {
        const parsed = JSON.parse(customsRaw) as unknown;
        if (Array.isArray(parsed)) {
          customThemes.set(
            parsed.filter(
              (row): row is CustomTheme =>
                row != null &&
                typeof row === "object" &&
                typeof (row as CustomTheme).id === "string" &&
                typeof (row as CustomTheme).name === "string" &&
                typeof (row as CustomTheme).accent === "string" &&
                ((row as CustomTheme).mode === "light" || (row as CustomTheme).mode === "dark"),
            ),
          );
        }
      } catch {
        // 损坏数据不覆盖原值，忽略加载
      }
    }
    const activeCustom = pref.orbit_custom_theme_id;
    if (activeCustom && customThemes().some((row) => row.id === activeCustom)) {
      customThemeId.set(activeCustom);
    }
    if (pref.orbit_sidebar_collapsed === "1") sidebarCollapsed.set(true);
    capacityBudget.set(parseCapacityBudget(pref.orbit_capacity_budget_minutes));
    const savedLayout = pref.orbit_layout;
    if (
      savedLayout === "list" ||
      savedLayout === "table" ||
      savedLayout === "board" ||
      savedLayout === "calendar" ||
      savedLayout === "matrix"
    ) {
      layout.set(savedLayout);
    }
    const savedSortKey = pref.orbit_sort_key;
    if (
      savedSortKey === "manual" ||
      savedSortKey === "due" ||
      savedSortKey === "start" ||
      savedSortKey === "priority" ||
      savedSortKey === "title" ||
      savedSortKey === "created" ||
      savedSortKey === "done_at"
    ) {
      sortKey.set(savedSortKey);
    }
    const savedSortDir = pref.orbit_sort_dir;
    if (savedSortDir === "asc" || savedSortDir === "desc") sortDir.set(savedSortDir);
    if (pref.orbit_show_done === "1") showDone.set(true);
    if (pref.orbit_calendar_basis === "start") calendarBasis.set("start");
    if (pref.orbit_desc_preview === "0") descPreviewEnabled.set(false);
    if (pref.orbit_desc_preview_delay != null) {
      descPreviewDelayMs.set(normalizeDescPreviewDelay(pref.orbit_desc_preview_delay));
    }
    const savedInterval = Number(pref.orbit_reminder_interval_minutes);
    if (Number.isFinite(savedInterval) && savedInterval > 0) {
      constantReminderDefaultMinutes.set(Math.round(savedInterval));
    }
    if (pref.orbit_overdue_collapsed === "1") overdueBarCollapsed.set(true);
  } catch {
    // 首启无偏好
  } finally {
    sharedPrefsLoading = false;
  }
}

export async function loadNotifications() {
  try {
    const rows = await request<NotificationRow[]>("notification.list");
    untracked(() => notifications.set(rows));
  } catch (err) {
    showToast(`通知历史加载失败：${errText(err)}`);
  }
}

export async function clearNotifications() {
  try {
    await request("notification.clear");
    notifications.set([]);
    showToast("通知历史已清空");
  } catch (err) {
    showToast(`清空通知历史失败：${errText(err)}`);
  }
}

/** 到期提醒应用内 toast 队列（有界；当前 toast 关闭后依次弹出，避免多提醒被吞）。 */
let pendingReminderToasts: DueReminderRow[] = [];

function windowHidden(): boolean {
  try {
    const doc = (globalThis as { document?: { visibilityState?: string } }).document;
    return doc?.visibilityState === "hidden";
  } catch {
    return false;
  }
}

function showReminderToast(row: DueReminderRow) {
  const isConstant = (row.is_constant ?? 0) !== 0;
  const reminder: Reminder = {
    id: row.id,
    task_id: row.task_id,
    remind_at: row.remind_at,
    is_constant: row.is_constant,
    constant_interval_ms: row.constant_interval_ms,
  };
  const snoozeActions: ToastAction[] = SNOOZE_PRESETS.map((minutes) => ({
    label: `推迟 ${snoozeLabel(minutes)}`,
    onPress: () => {
      void snoozeReminder(row.task_id, reminder, minutes);
    },
  }));
  showToast(
    `${isConstant ? "持续提醒" : "提醒"}：${row.title || "任务"}`,
    "查看任务",
    () => void selectTask(row.task_id),
    snoozeActions,
    12000,
  );
}

/** 轮询到期提醒并弹系统通知（20s 周期，与 GPUI 壳同窗口）。 */
export async function pollReminders() {
  if (phase() !== "ready") return;
  try {
    const result = await request<{ reminders: DueReminderRow[] }>("reminder.poll");
    const hidden = windowHidden();
    for (const row of result.reminders) {
      if (notifyEnabled()) {
        try {
          await Notifications.show({
            id: `task:${row.task_id}`,
            title: row.title || "Orbit 提醒",
            body: row.is_constant
              ? `持续提醒 · 每 ${Math.max(1, Math.round(row.constant_interval_ms / 60000))} 分钟`
              : "任务到期提醒",
          });
        } catch (err) {
          console.warn("显示通知失败", err);
        }
      }
      // 窗口隐藏时不积压应用内 toast（恢复窗口后不会冒出陈旧提醒）；系统通知仍逐条发。
      if (hidden) continue;
      if (toast() == null) {
        showReminderToast(row);
      } else {
        pendingReminderToasts = appendReminderQueue(pendingReminderToasts, row);
      }
    }
    if (result.reminders.length > 0) await refresh();
  } catch {
    // 数据库未就绪等瞬态错误：下一轮再试
  }
}

let backgroundStarted = false;

/** 唤起主窗：隐藏驻留/最小化时恢复并聚焦；无窗口环境静默跳过。 */
export function focusMainWindow() {
  try {
    const win = Window.get("main");
    if (win != null) {
      win.show();
      win.focus();
    } else {
      currentWindow().focus();
    }
  } catch {
    // 测试/无窗口环境
  }
}

/** 全局快速添加：唤起主窗并打开新建任务弹层（Alt+Shift+O / 托盘同入口）。 */
export function openQuickAdd() {
  focusMainWindow();
  newTaskOpen.set(true);
}

/** 开机自启状态真值以系统为准（nsh Application.launchAtLogin）。 */
export async function loadAutoStart() {
  if (!platform.desktop) {
    autoStartSupported.set(false);
    autoStartEnabled.set(false);
    return;
  }
  try {
    const enabled = await Application.launchAtLogin();
    autoStartSupported.set(true);
    autoStartEnabled.set(enabled);
  } catch {
    autoStartSupported.set(false);
    autoStartEnabled.set(false);
  }
}

/** 切换开机自启：写系统注册项后回读真值；回读失败不假装已核实。 */
export async function setAutoStart(enabled: boolean) {
  if (autoStartBusy() || !autoStartSupported()) return;
  autoStartBusy.set(true);
  try {
    await Application.setLaunchAtLogin(enabled);
    let verified: boolean | null = null;
    try {
      verified = await Application.launchAtLogin();
    } catch {
      verified = null;
    }
    if (verified == null) {
      autoStartEnabled.set(enabled);
      showToast("已提交，但未能回读系统状态，请到系统设置确认");
    } else {
      autoStartEnabled.set(verified);
      showToast(verified ? "已开启开机自启动" : "已关闭开机自启动");
    }
  } catch (err) {
    showToast(`设置开机自启动失败：${errText(err)}`);
  } finally {
    autoStartBusy.set(false);
  }
}

let systemIntegrationStarted = false;
/** 单实例唤起 / reopen / 全局热键与托盘退出模式（仅桌面平台）。 */
function startSystemIntegration() {
  if (systemIntegrationStarted) return;
  systemIntegrationStarted = true;
  if (!platform.desktop) return;
  try {
    Application.setQuitMode("explicit");
    Application.on("reopen", () => focusMainWindow());
    Application.on("secondInstance", (launch) => {
      focusMainWindow();
      if (launch.args.includes("--quick-add")) newTaskOpen.set(true);
    });
    Application.on("quitRequest", () => {
      void quitWithSync();
    });
  } catch (err) {
    console.warn("单实例事件接线失败", err);
  }
  try {
    void GlobalShortcut.register("alt+shift+o", () => openQuickAdd())
      .then((ok) => quickAddHotkeyRegistered.set(ok))
      .catch(() => quickAddHotkeyRegistered.set(false));
  } catch {
    quickAddHotkeyRegistered.set(false);
  }
}

/** 启动托盘、通知点击路由与两个周期任务（提醒 20s / 自动同步 60s）。 */
export function startBackgroundServices() {
  if (backgroundStarted) return;
  backgroundStarted = true;
  // 托盘与周期调度只在桌面平台启用：无头测试（默认 iOS 平台）不装 20s/60s
  // 计时器，避免测试框架等待「app quiet」时被长期 pending 的 timer 拖慢。
  if (platform.desktop) {
    startSystemIntegration();
    try {
      Tray.set({
        tooltip: "Orbit",
        menu: [
          {
            label: "显示 Orbit",
            onSelect: () => focusMainWindow(),
          },
          {
            label: "快速添加任务",
            onSelect: () => openQuickAdd(),
          },
          { type: "separator" },
          { label: "退出", onSelect: () => void quitWithSync() },
        ],
      });
      trayAvailable.set(true);
    } catch (err) {
      trayAvailable.set(false);
      console.warn("托盘不可用", err);
    }
  }
  if (platform.desktop) {
    try {
      Notifications.on("press", (press) => {
        const match = /^task:(\d+)/.exec(press.id);
        if (match) {
          focusMainWindow();
          void selectTask(Number(match[1]));
        }
      });
    } catch {
      // 通知能力不可用
    }
  }
  void loadPreferences();
  if (!platform.desktop) return;
  setInterval(() => void pollReminders(), 20_000);
  setInterval(() => void autoSyncTick(), 60_000);
  setInterval(() => void autoBackupTick(), 60_000);
  setInterval(() => void pollDigest(), 60_000);
  setInterval(() => void request("trash.purge_expired").catch(() => {}), 3_600_000);
  setInterval(() => void autoHolidayTick(), 3_600_000);
  // 首屏就绪后跑一次轻维护（WAL checkpoint / 孤儿附件 / 缓存 LRU / 日志 TTL；不 VACUUM）。
  setTimeout(() => void request("maintenance.routine").catch(() => {}), 20_000);
  setInterval(() => {
    // 跨零点滚动：todayZero 变化后刷新快照，今日/逾期口径随日界更新。
    const next = todayZeroMs();
    if (next !== todayZero()) {
      todayZero.set(next);
      void refresh();
    }
  }, 60_000);
  setTimeout(() => void autoHolidayTick(), 15_000);
}

/** 节假日自动更新 tick（core 侧按月节流；失败静默，下个周期再试）。 */
async function autoHolidayTick() {
  if (phase() !== "ready") return;
  try {
    const result = await request<{ updated: boolean }>("holiday.auto_update");
    if (result.updated) {
      holidays.set(await request<HolidayInfo[]>("holiday.list"));
      holidayMeta.set(await request<HolidayMeta>("holiday.meta"));
    }
  } catch {
    // 离线/未到更新窗口：静默
  }
}

/** 自动同步 tick：仅自动同步开启、间隔已到且加密已解锁时静默执行。 */
async function autoSyncTick() {
  const config = syncConfig();
  if (!config || !config.auto_sync_enabled || config.interval_minutes <= 0) return;
  if (!syncCrypto().unlocked) return;
  const now = Date.now();
  // 后台失败指数退避（60s→120s→240s→480s→900s，对齐 Tauri sync_scheduler），避免持续失败刷请求。
  if (now < syncBackoffUntil) return;
  const last = config.last_synced_at ?? 0;
  if (last !== 0 && now - last < config.interval_minutes * 60_000) return;
  await runSyncNow(true, "now", "background");
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

// ══════════════ 附件（内容寻址）══════════════

let attachmentsRequestSeq = 0;

export async function loadAttachments(taskId: number) {
  const seq = ++attachmentsRequestSeq;
  untracked(() => attachmentsLoading.set(true));
  try {
    const rows = await request<Attachment[]>("task.attachments", { id: taskId });
    if (seq !== attachmentsRequestSeq) return;
    untracked(() => attachments.set(rows));
  } catch (err) {
    if (seq === attachmentsRequestSeq) showToast(`附件加载失败：${errText(err)}`);
  } finally {
    if (seq === attachmentsRequestSeq) untracked(() => attachmentsLoading.set(false));
  }
}

function base64FromBytes(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += chunk) {
    const slice = bytes.subarray(offset, Math.min(offset + chunk, bytes.length));
    binary += String.fromCharCode.apply(null, Array.from(slice));
  }
  return btoa(binary);
}

async function addAttachmentBytes(
  taskId: number,
  name: string,
  mime: string,
  bytes: Uint8Array,
) {
  await request("attachment.add", {
    id: taskId,
    name,
    mime: mime || "application/octet-stream",
    data_base64: base64FromBytes(bytes),
  });
}

export async function addAttachment(taskId: number) {
  try {
    const files = await Picker.pickFiles({
      multiple: true,
      limit: 20,
      maxSize: 50 * 1024 * 1024,
    });
    for (const picked of files) {
      if (!picked.file) {
        showToast(`跳过过大文件：${picked.name}`);
        continue;
      }
      const bytes = await picked.file.bytes();
      await addAttachmentBytes(taskId, picked.name, picked.type, bytes);
    }
    await loadAttachments(taskId);
    await loadDetail(taskId);
  } catch (err) {
    showToast(`添加附件失败：${errText(err)}`);
  }
}

/** 按本地路径挂附件（拖放/原生路径直传，core 流式复制不经 base64）。 */
export async function addAttachmentFromPath(
  taskId: number,
  path: string,
  name?: string,
  mime?: string,
) {
  await request("attachment.add_path", {
    id: taskId,
    path,
    ...(name ? { name } : {}),
    ...(mime ? { mime } : {}),
  });
}

/** 拖放文件挂为附件：`onFileDrop` 的 file:// URI 列表（非本地文件跳过）。 */
export async function addDroppedFiles(taskId: number, uris: string[]) {
  const paths = uris
    .filter((uri) => uri.startsWith("file:"))
    .map((uri) => {
      let path = uri.replace(/^file:\/\//, "");
      try {
        path = decodeURIComponent(path);
      } catch {
        // 非法转义按原样使用
      }
      // Windows file:///C:/x 去掉盘符前的前导斜杠（/C:/x → C:/x）。
      return path.replace(/^\/([A-Za-z]:)/, "$1");
    })
    .filter((path) => path.trim() !== "");
  if (paths.length === 0) {
    showToast("仅支持拖入本地文件");
    return;
  }
  let added = 0;
  for (const path of paths) {
    try {
      await addAttachmentFromPath(taskId, path);
      added += 1;
    } catch (err) {
      showToast(`添加附件失败：${errText(err)}`);
      break;
    }
  }
  if (added > 0) {
    await loadAttachments(taskId);
    await loadDetail(taskId);
    showToast(`已添加 ${added} 个附件`);
  }
}

/** 剪贴板图片直接挂为附件（详情面板按钮/快捷键同入口）。 */
export async function pasteAttachment(taskId: number) {
  try {
    if (!(await Clipboard.hasImage())) {
      showToast("剪贴板里没有图片");
      return;
    }
    const image = await Clipboard.readImage();
    if (image == null) {
      showToast("剪贴板里没有图片");
      return;
    }
    const response = await fetch(image.url);
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (bytes.length === 0) {
      showToast("剪贴板图片为空");
      return;
    }
    const now = new Date();
    const pad = (n: number) => String(n).padStart(2, "0");
    const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}_${pad(
      now.getHours(),
    )}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
    const name = `粘贴图片_${stamp}.png`;
    await addAttachmentBytes(taskId, name, "image/png", bytes);
    await loadAttachments(taskId);
    await loadDetail(taskId);
    showToast(`已粘贴附件「${name}」`);
  } catch (err) {
    showToast(`粘贴图片失败：${errText(err)}`);
  }
}

/** 导出附件（桌面弹系统保存对话框；取消返回 null）。 */
export async function exportAttachment(attachment: Attachment) {
  try {
    const target = platform.desktop
      ? await FileDialog.saveFile({ fileName: attachment.original_name })
      : null;
    if (platform.desktop && target == null) return null;
    const result = await request<{ path: string; bytes: number }>("attachment.export", {
      hash: attachment.hash,
      name: attachment.original_name,
      ...(target ? { target } : {}),
    });
    showToast(`已导出到 ${result.path}`);
    return result.path;
  } catch (err) {
    showToast(`导出附件失败：${errText(err)}`);
    return null;
  }
}

/** 用系统默认应用打开附件（先导出到 exports 目录）。 */
export async function openAttachment(attachment: Attachment) {
  try {
    if (attachment.is_local_cached === 0) {
      showToast("附件尚未从云端同步到本机：可点行尾「立即同步」手动拉取，或稍后等待后台同步");
      return;
    }
    const result = await request<{ path: string; bytes: number }>("attachment.export", {
      hash: attachment.hash,
      name: attachment.original_name,
    });
    await openPath(result.path);
  } catch (err) {
    showToast(`打开附件失败：${errText(err)}`);
  }
}

export async function removeAttachment(taskId: number, linkId: number) {
  try {
    await request("attachment.remove", { link_id: linkId });
    await loadAttachments(taskId);
    await loadDetail(taskId);
    showToast("已移除附件");
  } catch (err) {
    showToast(`移除附件失败：${errText(err)}`);
  }
}

export async function readAttachment(hash: string): Promise<string | null> {
  try {
    const result = await request<{ data_base64: string }>("attachment.read", { hash });
    return result.data_base64;
  } catch (err) {
    showToast(`读取附件失败：${errText(err)}`);
    return null;
  }
}

// ══════════════ 主密码（数据库加密启停）══════════════

export async function initMasterPassword(password: string): Promise<boolean> {
  try {
    const snapshot = await request<Snapshot>("master.init", { password });
    applySnapshot(snapshot);
    masterPasswordEnabled.set(true);
    showToast("主密码已设置，数据库已加密");
    return true;
  } catch (err) {
    showToast(`启用主密码失败：${errText(err)}`);
    return false;
  }
}

export async function changeMasterPassword(
  oldPassword: string,
  newPassword: string,
): Promise<boolean> {
  try {
    await request("master.change", {
      old_password: oldPassword,
      new_password: newPassword,
    });
    showToast("主密码已修改");
    return true;
  } catch (err) {
    showToast(`修改主密码失败：${errText(err)}`);
    return false;
  }
}

export async function clearMasterPassword(): Promise<boolean> {
  try {
    const snapshot = await request<Snapshot>("master.clear");
    applySnapshot(snapshot);
    masterPasswordEnabled.set(false);
    showToast("主密码已清除，数据库恢复明文");
    return true;
  } catch (err) {
    showToast(`清除主密码失败：${errText(err)}`);
    return false;
  }
}

// ══════════════ 关联任务 / 活动流 ══════════════

/** 当前任务的关联行（双向都归到本任务视角）。 */
export function relationsForTask(taskId: number): { link: TaskRelation; otherId: number }[] {
  return allRelations()
    .filter((row) => row.task_id === taskId || row.other_task_id === taskId)
    .map((link) => ({
      link,
      otherId: link.task_id === taskId ? link.other_task_id : link.task_id,
    }));
}

export async function addTaskRelation(taskId: number, otherTaskId: number) {
  try {
    await request("relation.create", {
      task_id: taskId,
      other_task_id: otherTaskId,
      relation_type: "relates_to",
    });
    await loadDetail(taskId);
  } catch (err) {
    showToast(`添加关联失败：${errText(err)}`);
  }
}

export async function removeTaskRelation(taskId: number, relationId: number) {
  try {
    await request("relation.delete", { id: relationId });
    await loadDetail(taskId);
  } catch (err) {
    showToast(`移除关联失败：${errText(err)}`);
  }
}

// ══════════════ 冲突留档 ══════════════

let conflictOnlyPending = true;

/** 读取冲突记录（待处理 / 全部；默认沿用上次页签，供恢复/忽略/清空后刷新）。 */
export async function loadConflicts(onlyPending: boolean = conflictOnlyPending) {
  conflictOnlyPending = onlyPending;
  try {
    const rows = await request<SyncConflict[]>("conflict.list", {
      resolution: onlyPending ? "unresolved" : null,
      limit: 200,
      offset: 0,
    });
    conflicts.set(rows);
  } catch (err) {
    showToast(`冲突记录加载失败：${errText(err)}`);
  }
}

export async function restoreConflict(id: number) {
  try {
    await request("conflict.restore", { id });
    await refresh();
    await loadConflicts();
    showToast("已恢复为败方版本；下次同步会以该版本为准");
  } catch (err) {
    showToast(`恢复失败：${errText(err)}`);
  }
}

export async function dismissConflict(id: number) {
  try {
    await request("conflict.dismiss", { id });
    await loadConflicts();
  } catch (err) {
    showToast(`忽略失败：${errText(err)}`);
  }
}

export async function clearConflicts() {
  try {
    const result = await request<{ removed?: number }>("conflict.clear", {
      resolution: null,
    });
    await loadConflicts();
    showToast(`已清空冲突记录（${result.removed ?? 0} 条）`);
  } catch (err) {
    showToast(`清空失败：${errText(err)}`);
  }
}

// ══════════════ 云端备份 ══════════════

export async function loadCloudBackups() {
  try {
    cloudBackups.set(await request<CloudBackupEntry[]>("backup.cloud.list"));
  } catch {
    // 未配置云同步时静默（与本地备份列表并存）
    cloudBackups.set([]);
  }
}

export async function previewCloudBackup(entry: CloudBackupEntry): Promise<BackupPreview | null> {
  try {
    return await request<BackupPreview>("backup.cloud.preview", {
      cloud_path: entry.cloud_path,
    });
  } catch (err) {
    showToast(`云端备份预览失败：${errText(err)}`);
    return null;
  }
}

export async function restoreCloudBackup(entry: CloudBackupEntry, ignoreSchemaMismatch: boolean) {
  try {
    await request("backup.cloud.restore", {
      cloud_path: entry.cloud_path,
      ignore_schema_mismatch: ignoreSchemaMismatch,
    });
    await refresh();
    await loadBackups();
    showToast("已从云端备份恢复");
  } catch (err) {
    showToast(`云端恢复失败：${errText(err)}`);
  }
}

// ══════════════ 节假日 ══════════════

/** 节假日区间拉取进行中（设置页显示进度条与取消按钮）。 */
export const holidayUpdating = signal(false);

/** 范围补写进度快照（`holiday.progress` 轮询；对齐 Tauri holiday-progress 事件状态）。 */
export const holidayProgress = signal<HolidayProgressSnapshot>({
  seq: 0,
  running: false,
  progress: null,
  failedYears: [],
});

let holidayProgressTimer: ReturnType<typeof setInterval> | null = null;

function stopHolidayProgressPoll() {
  if (holidayProgressTimer != null) {
    clearInterval(holidayProgressTimer);
    holidayProgressTimer = null;
  }
}

async function pollHolidayProgress() {
  try {
    holidayProgress.set(await request<HolidayProgressSnapshot>("holiday.progress"));
  } catch {
    // 进度拉取失败不打扰主流程；最终范围汇总仍会给出结果。
  }
}

/** 收起进度区（保留最后一次进度文案直到用户手动清理）。 */
export function clearHolidayProgress() {
  holidayProgress.set({
    seq: holidayProgress().seq,
    running: false,
    progress: null,
    failedYears: [],
  });
}

export async function loadHolidays() {
  try {
    const [rows, meta] = await Promise.all([
      request<HolidayInfo[]>("holiday.list"),
      request<HolidayMeta>("holiday.meta"),
    ]);
    holidays.set(rows);
    holidayMeta.set(meta);
  } catch (err) {
    showToast(`节假日加载失败：${errText(err)}`);
  }
}

export async function updateHolidays() {
  if (holidayUpdating()) return;
  holidayUpdating.set(true);
  try {
    // 走 core `update_holidays`：按 should_update 口径拉本年（12 月含次年）并维护失败记账。
    await request<HolidayMeta>("holiday.update");
    await loadHolidays();
    showToast("节假日数据已更新");
  } catch (err) {
    showToast(`节假日更新失败：${errText(err)}`);
  } finally {
    holidayUpdating.set(false);
  }
}

export async function cancelHolidayUpdate() {
  try {
    await request("holiday.cancel_fetch");
  } catch (err) {
    showToast(`取消失败：${errText(err)}`);
  }
}

/** 按单年拉取节假日缓存（设置页年份分组「更新该年」；row_count=0 提示线上无数据）。 */
export async function fetchHolidayYear(year: number) {
  if (holidayUpdating()) return;
  holidayUpdating.set(true);
  try {
    const outcome = await request<HolidayYearOutcome>("holiday.year", { year });
    await loadHolidays();
    if (outcome.row_count === 0) showToast(`${year} 年线上无数据`);
    else showToast(`${year} 年数据已更新（${outcome.row_count} 条）`);
  } catch (err) {
    showToast(`${year} 年更新失败：${errText(err)}`);
  } finally {
    holidayUpdating.set(false);
  }
}

/** 按年份区间拉取节假日缓存（可取消；轮询进度并如实报出失败年份）。 */
export async function fetchHolidayRange(start: number, end: number) {
  if (holidayUpdating()) return;
  holidayUpdating.set(true);
  holidayProgress.set({ seq: 0, running: true, progress: null, failedYears: [] });
  stopHolidayProgressPoll();
  holidayProgressTimer = setInterval(() => void pollHolidayProgress(), 150);
  try {
    const summary = await request<HolidayRangeSummary>("holiday.fetch_range", { start, end });
    await pollHolidayProgress();
    await loadHolidays();
    const failedLabel = holidayFailedYearsLabel(holidayProgress().failedYears);
    if (summary.cancelled) {
      showToast("已取消范围更新（已完成的年份保留）");
    } else if (summary.failed > 0) {
      const parts = [`成功 ${summary.ok} 年`, `失败 ${summary.failed} 年`];
      if (summary.empty > 0) parts.push(`无数据 ${summary.empty} 年`);
      showToast(
        `范围更新完成：${parts.join(" · ")}（${
          failedLabel ? `失败年份：${failedLabel}，沿用原缓存` : "失败年份沿用原缓存"
        }）`,
      );
    } else if (summary.empty > 0) {
      showToast(`范围更新完成：成功 ${summary.ok}（其中 ${summary.empty} 年线上无数据）`);
    } else {
      showToast(`范围更新完成：成功 ${summary.ok}`);
    }
  } catch (err) {
    showToast(`范围更新失败：${errText(err)}`);
  } finally {
    stopHolidayProgressPoll();
    await pollHolidayProgress();
    holidayUpdating.set(false);
  }
}

export async function setHolidayAuto(enabled: boolean) {
  try {
    await request("holiday.auto.set", { enabled });
    holidayMeta.update((meta) => (meta ? { ...meta, auto_enabled: enabled } : meta));
  } catch (err) {
    showToast(`节假日自动更新设置失败：${errText(err)}`);
  }
}

/** 日界 → 节假日标注（YYYY-MM-DD 本地口径；走共享索引 O(1)）。 */
export function holidayOn(dayMs: number): HolidayInfo | null {
  return lookupHoliday(holidayByDate(), dayMs);
}

// ══════════════ 规划今天 ══════════════

export async function loadDayPlanPrefs() {
  try {
    dayPlanPrefs.set(await request<DayPlanPrefs>("planner.prefs.get"));
  } catch (err) {
    showToast(`排程偏好加载失败：${errText(err)}`);
  }
}

export async function saveDayPlanPrefs(prefs: DayPlanPrefs) {
  try {
    dayPlanPrefs.set(await request<DayPlanPrefs>("planner.prefs.set", prefs));
    showToast("排程偏好已保存");
  } catch (err) {
    showToast(`保存排程偏好失败：${errText(err)}`);
  }
}

export async function loadDayPlan() {
  try {
    dayPlan.set(await request<DayPlan>("planner.plan"));
  } catch (err) {
    showToast(`规划今天失败：${errText(err)}`);
  }
}

export async function applyDayPlan(dayStart: number, taskStarts: { task_id: number; start_ms: number }[]) {
  try {
    const result = await request<{
      applied?: {
        task_id: number;
        prev_my_day_date: number | null;
        prev_start_date: number | null;
      }[];
    }>("planner.apply", {
      day_start_ms: dayStart,
      slots: taskStarts,
    });
    await refresh();
    const applied = result?.applied ?? [];
    if (applied.length > 0) {
      const entry = await pushUndo(`应用排程（${applied.length} 项）`, async () => {
        for (const row of applied) {
          await request("task.update", {
            id: row.task_id,
            input: {
              my_day_date: row.prev_my_day_date ?? null,
              start_date: row.prev_start_date ?? null,
            },
          });
        }
      });
      showToast(`已按预览写入我的一天（${applied.length} 项）`, "撤销", () =>
        void runUndoEntry(entry),
      );
    } else {
      showToast("已按预览写入我的一天");
    }
  } catch (err) {
    showToast(`应用排程失败：${errText(err)}`);
  }
}

// ══════════════ 项目回顾 ══════════════

export async function loadReviewDue() {
  try {
    reviewDue.set(await request<ProjectReviewStatus[]>("review.list"));
  } catch (err) {
    showToast(`回顾列表加载失败：${errText(err)}`);
  }
}

export async function markReviewed(projectId: number) {
  try {
    await request("review.mark", { id: projectId });
    await loadReviewDue();
    await refresh();
  } catch (err) {
    showToast(`标记回顾失败：${errText(err)}`);
  }
}

export async function snoozeReview(projectId: number, days = 7) {
  try {
    await request("review.snooze", { id: projectId, days });
    await loadReviewDue();
  } catch (err) {
    showToast(`暂缓回顾失败：${errText(err)}`);
  }
}

export async function setReviewInterval(projectId: number, days: number | null) {
  try {
    await request("review.interval", { id: projectId, days });
    await loadReviewDue();
    await refresh();
  } catch (err) {
    showToast(`回顾周期保存失败：${errText(err)}`);
  }
}

// ══════════════ 每日摘要 ══════════════

export async function loadDigestPrefs() {
  try {
    digestPrefs.set(await request<DigestPrefs>("digest.prefs.get"));
  } catch (err) {
    showToast(`摘要偏好加载失败：${errText(err)}`);
  }
}

/** 每日摘要当前预览（今日待办/逾期/已完成计数与正文）。 */
export async function loadDigestSummary() {
  try {
    digestPreview.set(await request<DigestSummary>("digest.summary"));
  } catch {
    digestPreview.set(null);
  }
}

export async function saveDigestPrefs(enabled: boolean, hour: number, minute: number) {
  try {
    await request("digest.prefs.set", { enabled, hour, minute });
    digestPrefs.set({ enabled, hour, minute });
    showToast("每日摘要偏好已保存");
  } catch (err) {
    showToast(`保存摘要偏好失败：${errText(err)}`);
  }
}

/** 轮询到期摘要（每日一次），弹系统通知并写通知历史。 */
export async function pollDigest() {
  if (phase() !== "ready") return;
  try {
    const summary = await request<DigestSummary | null>("digest.take");
    if (!summary) return;
    if (notifyEnabled()) {
      await Notifications.show({
        id: "digest:daily",
        title: "每日回顾",
        body: summary.body ?? `今日 ${summary.due_today} 项 · 逾期 ${summary.overdue} 项`,
      });
    }
  } catch {
    // 数据库未就绪等瞬态错误
  }
}

// ══════════════ 诊断 / 维护 / 附件清理 ══════════════

export async function loadDiagnostics() {
  try {
    diagnostics.set(await request<DiagnosticsSnapshot>("diagnostics.snapshot"));
  } catch (err) {
    showToast(`诊断加载失败：${errText(err)}`);
  }
}

export async function loadRuntimeInfo() {
  try {
    runtimeInfo.set(await request<RuntimeInfo>("app.info"));
  } catch {
    runtimeInfo.set(null);
  }
}

export async function runMaintenance() {
  try {
    maintenanceResult.set(await request<DbMaintenanceResult>("maintenance.run"));
    await loadDiagnostics();
    showToast("数据库维护完成");
  } catch (err) {
    showToast(`维护失败：${errText(err)}`);
  }
}

export async function loadUnusedAttachments() {
  try {
    unusedAttachments.set(await request<UnusedAttachment[]>("maintenance.assets.list"));
  } catch (err) {
    showToast(`孤儿附件加载失败：${errText(err)}`);
  }
}

export async function cleanupUnusedAttachments(hashes: string[]) {
  try {
    const result = await request<{ cleaned: number }>("maintenance.assets.delete", { hashes });
    await loadUnusedAttachments();
    showToast(`已清理 ${result.cleaned} 个孤儿附件`);
  } catch (err) {
    showToast(`清理孤儿附件失败：${errText(err)}`);
  }
}

export async function pruneLogs() {
  try {
    const result = await request<{ activity: number; notifications: number }>(
      "maintenance.logs.prune",
    );
    showToast(`日志清理完成：活动 ${result.activity} 条 / 通知 ${result.notifications} 条`);
  } catch (err) {
    showToast(`日志清理失败：${errText(err)}`);
  }
}

/** DEV-only 测试数据：生成示例库（先清上一批 dev-seed- 行，不碰手工数据）。 */
export async function devSeedDemo(tasks: number) {
  if (devSeedBusy()) return;
  devSeedBusy.set(true);
  try {
    const result = await request<DevSeedResult>("dev.seed_demo", { tasks });
    devSeedResult.set(result);
    await refresh();
    showToast(`已生成 ${result.created.tasks} 条示例任务`);
  } catch (err) {
    showToast(`生成测试数据失败：${errText(err)}`);
  } finally {
    devSeedBusy.set(false);
  }
}

/** DEV-only 测试数据：按 uuid 前缀清除示例行。 */
export async function devSeedClear() {
  if (devSeedBusy()) return;
  devSeedBusy.set(true);
  try {
    const result = await request<DevSeedClearResult>("dev.clear_demo");
    devSeedResult.set(null);
    await refresh();
    showToast(`已清除 ${result.removed.tasks} 条示例任务`);
  } catch (err) {
    showToast(`清除测试数据失败：${errText(err)}`);
  } finally {
    devSeedBusy.set(false);
  }
}

// ══════════════ 任务行角标 ══════════════

export async function loadTaskFlags() {
  try {
    taskFlags.set(await request<TaskFlags>("task.flags"));
  } catch {
    // 旧库/未迁移时忽略
  }
}

export const taskFlagSets = computed(() => {
  const flags = taskFlags();
  return {
    attachments: new Set((flags?.attachments ?? []).map((row) => row.task_id)),
    openSubtasks: new Set((flags?.openSubtasks ?? []).map((row) => row.task_id)),
    dependencies: new Set((flags?.dependencies ?? []).map((row) => row.task_id)),
    described: new Set((flags?.described ?? []).map((row) => row.task_id)),
  };
});

export function taskHasFlag(kind: "attachments" | "openSubtasks" | "dependencies" | "described", taskId: number) {
  return taskFlagSets()[kind].has(taskId);
}

// ══════════════ 云端孤儿清理 ══════════════

/** 扫描云端孤儿附件（只读；需同步配置与已解锁同步密钥）。 */
export async function scanCloudUnused() {
  try {
    const result = await request<CloudUnusedScanResult>("maintenance.cloud.scan");
    cloudUnused.set(result);
    showToast(`云端孤儿扫描完成：${result.items.length} 项`);
  } catch (err) {
    showToast(`扫描云端孤儿失败：${errText(err)}`);
  }
}

/** 清理选中的云端孤儿附件（携带扫描 epoch 防并发变更）。 */
export async function cleanupCloudUnused(hashes: string[], epoch: number) {
  if (hashes.length === 0) return;
  try {
    const result = await request<CloudUnusedDeleteResult>("maintenance.cloud.delete", {
      hashes,
      epoch,
    });
    await scanCloudUnused();
    showToast(
      `云端孤儿清理完成：删除 ${result.deleted_assets} 项（跳过引用 ${result.skipped_referenced}）`,
    );
  } catch (err) {
    showToast(`清理云端孤儿失败：${errText(err)}`);
  }
}

/** 回收云端孤儿数据分桶（清单无引用且 mtime 早于 24h）。 */
export async function gcCloudOrphanChunks() {
  try {
    const result = await request<OrphanChunkGcResult>("maintenance.cloud.gc");
    showToast(`云端分桶回收完成：${result.deleted_buckets} 个`);
  } catch (err) {
    showToast(`回收云端分桶失败：${errText(err)}`);
  }
}

// ══════════════ 更新日志 ══════════════

export const changelog = signal<ChangelogVersion[]>([]);

export interface OssComponent {
  name: string;
  version: string;
  description: string;
  license: string;
  repository?: string | null;
  homepage?: string | null;
}
export const ossComponents = signal<OssComponent[]>([]);

export async function loadChangelog() {
  try {
    changelog.set(await request<ChangelogVersion[]>("changelog.versions"));
  } catch {
    // 关于页日志不可用不影响主流程
  }
}

export async function loadOssComponents() {
  try {
    ossComponents.set(await request<OssComponent[]>("oss_components"));
  } catch {
    ossComponents.set([]);
  }
}

