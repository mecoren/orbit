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
  setColorScheme,
  Storage,
} from "nsh";
import type { Signal } from "nsh";
import { Application, currentWindow, GlobalShortcut, Tray, Window } from "nsh/desktop";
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
  UnusedAttachment,
} from "./types";
import { DAY, localDayZero, todayZeroMs } from "./format";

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
  | "about";
export type ViewKey =
  | "myday"
  | "today"
  | "week"
  | "inbox"
  | "all"
  | "favorite"
  | "project"
  | "label"
  | "stats"
  | "trash"
  | "settings";

export interface ToastState {
  id: number;
  message: string;
  actionLabel?: string;
  onAction?: () => void;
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

/** JSON 路由的 TS 侧唯一入口；Rust 侧失败会 reject。 */
export async function request<T>(route: string, body: unknown = {}): Promise<T> {
  const raw = await OrbitCore.request(route, JSON.stringify(body));
  return JSON.parse(raw) as T;
}

export const phase = signal<Phase>("booting");
export const errorText = signal("");
export const dataDir = signal("");
export const bootError = signal("");

export const tasks = signal<Task[]>([]);
export const projects = signal<Project[]>([]);
export const labels = signal<Label[]>([]);
export const labelsByTask = signal<Record<number, Label[]>>({});
export const todayZero = signal(todayZeroMs());

export const view = signal<ViewKey>("today");
export const settingsSection = signal<SettingsSectionKey>("appearance");
export const layout = signal<LayoutKey>("list");
export const activeProjectId = signal<number | null>(null);
export const activeLabelId = signal<number | null>(null);
export const selectedTaskId = signal<number | null>(null);
export const detail = signal<TaskDetail | null>(null);
export const detailLoading = signal(false);

export const searchOpen = signal(false);
export const searchQuery = signal("");
export const showDone = signal(false);
export const sidebarCollapsed = signal(false);
export const newTaskOpen = signal(false);
export const newProjectOpen = signal(false);
export const newLabelOpen = signal(false);
export const unlockPassword = signal("");
export const unlockError = signal("");
/** 系统集成状态：开机自启真值以系统注册项为准，热键 null = 尚未注册/非桌面。 */
export const autoStartEnabled = signal(false);
export const autoStartSupported = signal(true);
export const autoStartBusy = signal(false);
export const quickAddHotkeyRegistered = signal<boolean | null>(null);
export const masterPasswordEnabled = signal(false);
export const shortcutHelpOpen = signal(false);
export const cloudUnused = signal<CloudUnusedScanResult | null>(null);

export const trash = signal<Task[]>([]);
export const trashRetentionDays = signal(30);
export const toast = signal<ToastState | null>(null);

// ── 模板 / 保存筛选器 / 归档项目 / 提醒投影 ──
export const archivedProjects = signal<Project[]>([]);
export const templates = signal<Template[]>([]);
export const savedFilters = signal<SavedFilter[]>([]);
export const remindersByTask = signal<Record<number, { id: number; remind_at: number }[]>>({});
export const activeFilterId = signal<number | null>(null);

// ── 统计 ──
export const stats = signal<StatsAggregate | null>(null);
export const statsLoading = signal(false);
export const statsYear = signal<number | null>(null);

// ── 同步 / 备份 ──
export const syncConfig = signal<SyncConfigView | null>(null);
export const syncCrypto = signal<SyncCryptoStatus>({
  hasPassword: false,
  unlocked: false,
  version: null,
});
export const syncHistory = signal<SyncHistoryRow[]>([]);
export const syncBusy = signal(false);
export const backups = signal<BackupEntry[]>([]);
export const backupPrefs = signal<BackupPrefs | null>(null);
export const importBusy = signal(false);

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
export const dayPlan = signal<DayPlan | null>(null);
export const dayPlanPrefs = signal<DayPlanPrefs | null>(null);
export const reviewDue = signal<ProjectReviewStatus[]>([]);
export const digestPrefs = signal<DigestPrefs | null>(null);
export const diagnostics = signal<DiagnosticsSnapshot | null>(null);
export const maintenanceResult = signal<DbMaintenanceResult | null>(null);
export const unusedAttachments = signal<UnusedAttachment[]>([]);
export const taskFlags = signal<TaskFlags | null>(null);

let toastSeq = 0;
export function showToast(message: string, actionLabel?: string, onAction?: () => void) {
  toast.set({ id: ++toastSeq, message, actionLabel, onAction });
}

export function dismissToast() {
  toast.set(null);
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
    const result = await request<{ unlockRequired: boolean; dataDir?: string } & Snapshot>("boot");
    if (result.unlockRequired) {
      dataDir.set(result.dataDir ?? "");
      phase.set("unlock");
      return;
    }
    applySnapshot(result as Snapshot);
    phase.set("ready");
    void loadSyncState();
    void loadMasterStatus();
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
  if (!unlockPassword().trim()) return;
  unlockError.set("");
  try {
    const snapshot = await request<Snapshot>("unlock", { password: unlockPassword() });
    unlockPassword.set("");
    applySnapshot(snapshot);
    phase.set("ready");
    void loadSyncState();
    void loadMasterStatus();
  } catch (err) {
    unlockError.set(errText(err));
  }
}

function applySnapshot(snap: Snapshot) {
  dataDir.set(snap.dataDir);
  tasks.set(snap.tasks);
  projects.set(snap.projects.slice().sort((a, b) => a.sort_order - b.sort_order));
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
  void loadTaskFlags();
}

export async function refresh() {
  try {
    const snap = await request<Snapshot>("snapshot");
    applySnapshot(snap);
    if (selectedTaskId() != null) await loadDetail(selectedTaskId()!);
  } catch (err) {
    showToast(`刷新失败：${errText(err)}`);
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
  searchQuery.set("");
  searchOpen.set(false);
  if (next === "settings" || next === "stats" || next === "trash") {
    selectedTaskId.set(null);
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
}

export async function loadTrash() {
  try {
    const result = await request<TrashList>("trash.list");
    trash.set(result.items);
    trashRetentionDays.set(result.retentionDays);
  } catch (err) {
    showToast(`回收站加载失败：${errText(err)}`);
  }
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
    case "favorite":
      return "收藏";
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
    default:
      return "Orbit";
  }
});

function inMyDay(task: Task, today: number): boolean {
  return task.my_day_date != null && localDayZero(task.my_day_date) === today;
}

/** 侧栏角标：口径与 Tauri 壳一致（未完成；今天/近 7 天含逾期）。 */
export const counts = computed(() => {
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
  };
  for (const task of tasks()) {
    if (task.done !== 0) {
      summary.done += 1;
      summary.all += 1;
      continue;
    }
    summary.all += 1;
    summary.undone += 1;
    if (task.due_date != null && task.due_date < tomorrow) summary.today += 1;
    if (task.due_date != null && task.due_date < weekEnd) summary.week += 1;
    if (task.is_favorite !== 0) summary.favorite += 1;
    if (inMyDay(task, today)) summary.myDay += 1;
    if (task.project_id == null) summary.inbox += 1;
  }
  return summary;
});

/** 项目行的未完成角标。 */
export function projectCount(projectId: number): number {
  let n = 0;
  for (const task of tasks()) {
    if (task.done === 0 && task.project_id === projectId) n += 1;
  }
  return n;
}

function compareTasks(a: Task, b: Task): number {
  if (a.done !== b.done) return a.done - b.done;
  const ad = a.due_date ?? Number.MAX_SAFE_INTEGER;
  const bd = b.due_date ?? Number.MAX_SAFE_INTEGER;
  if (ad !== bd) return ad - bd;
  if (a.priority !== b.priority) return b.priority - a.priority;
  return a.position - b.position || a.id - b.id;
}

/** 当前视图的任务（搜索优先于视图；已完成默认隐藏）。 */
export const visibleTasks = computed(() => {
  const q = searchQuery().trim().toLowerCase();
  const today = todayZero();
  let list = tasks();
  if (q) {
    list = list.filter(
      (t) =>
        t.title.toLowerCase().includes(q) ||
        (t.description ?? "").toLowerCase().includes(q),
    );
  } else {
    switch (view()) {
      case "myday":
        list = list.filter((t) => inMyDay(t, today));
        break;
      case "today":
        list = list.filter((t) => t.due_date != null && t.due_date < today + DAY);
        break;
      case "week":
        list = list.filter((t) => t.due_date != null && t.due_date < today + 7 * DAY);
        break;
      case "inbox":
        list = list.filter((t) => t.project_id == null);
        break;
      case "favorite":
        list = list.filter((t) => t.is_favorite !== 0);
        break;
      case "project":
        list = list.filter((t) => t.project_id === activeProjectId());
        break;
      case "label": {
        const id = activeLabelId();
        const map = labelsByTask();
        list = list.filter((t) => (map[t.id] ?? []).some((l) => l.id === id));
        break;
      }
      default:
        break;
    }
  }
  const filter =
    !q && activeFilterId() != null
      ? savedFilters().find((row) => row.id === activeFilterId())
      : undefined;
  // 筛选器明确要「已完成」时不再应用默认隐藏，否则套用后永远是空列表。
  const filterWantsDone = filter != null && parseFilterConditions(filter).status === "done";
  if (!showDone() && !filterWantsDone) list = list.filter((t) => t.done === 0);
  if (filter) list = list.filter((t) => matchesSavedFilter(t, filter.conditions, today));
  return list.slice().sort(compareTasks);
});

/** 保存筛选器条件 JSON → 本地判定（键缺失 = 不过滤，与 core 校验口径一致）。 */
export function matchesSavedFilter(task: Task, conditionsJson: string, today: number): boolean {
  let cond: Record<string, unknown>;
  try {
    cond = JSON.parse(conditionsJson) as Record<string, unknown>;
  } catch {
    return true;
  }
  if (typeof cond.status === "string" && cond.status !== "") {
    if (cond.status === "done" && task.done === 0) return false;
    if (cond.status === "pending" && task.done !== 0) return false;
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
  return true;
}

export interface TaskGroup {
  key: string;
  label: string;
  items: Task[];
}

/** 列表分组：逾期 / 今天 / 之后 / 无日期（与桌面列表分组同语义）。 */
export const taskGroups = computed(() => {
  const today = todayZero();
  const groups: TaskGroup[] = [
    { key: "overdue", label: "逾期", items: [] },
    { key: "today", label: "今天", items: [] },
    { key: "later", label: "之后", items: [] },
    { key: "none", label: "无日期", items: [] },
  ];
  for (const task of visibleTasks()) {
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

export interface ListRow {
  kind: "header" | "task";
  key: string;
  label: string;
  count: number;
  task: Task | null;
}

/** 扁平化列表行：分组头 + 任务（单个 `<Each>` 才能保持整列表响应式）。 */
export const listRows = computed<ListRow[]>(() => {
  const rows: ListRow[] = [];
  for (const group of taskGroups()) {
    rows.push({
      kind: "header",
      key: `h:${group.key}`,
      label: group.label,
      count: group.items.length,
      task: null,
    });
    for (const task of group.items) {
      rows.push({ kind: "task", key: `t:${task.id}`, label: "", count: 0, task });
    }
  }
  return rows;
});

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
    if (completing) await request("task.complete", { id: task.id });
    else await request("task.uncomplete", { id: task.id });
    await refresh();
  } catch (err) {
    showToast(`更新失败：${errText(err)}`);
    await refresh();
  }
}

export async function createTask(input: {
  title: string;
  project_id?: number | null;
  due_date?: number | null;
  priority?: number;
  my_day_date?: number | null;
}) {
  const title = input.title.trim();
  if (!title) return null;
  try {
    const created = await request<Task>("task.create", {
      title,
      project_id: input.project_id ?? null,
      due_date: input.due_date ?? null,
      priority: input.priority ?? 0,
      my_day_date: input.my_day_date ?? null,
    });
    await refresh();
    return created;
  } catch (err) {
    showToast(`新建失败：${errText(err)}`);
    return null;
  }
}

export async function patchTask(id: number, input: Record<string, unknown>) {
  try {
    await request("task.update", { id, input });
    await refresh();
  } catch (err) {
    showToast(`保存失败：${errText(err)}`);
  }
}

export async function deleteTask(task: Task) {
  try {
    await request("task.delete", { id: task.id });
    if (selectedTaskId() === task.id) {
      selectedTaskId.set(null);
      detail.set(null);
    }
    await refresh();
    showToast(`已删除「${task.title}」`, "撤销", async () => {
      await request("trash.restore", { id: task.id });
      await refresh();
    });
  } catch (err) {
    showToast(`删除失败：${errText(err)}`);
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

export async function selectTask(id: number | null) {
  selectedTaskId.set(id);
  if (id == null) {
    detail.set(null);
    return;
  }
  await loadDetail(id);
}

export async function loadDetail(id: number) {
  detailLoading.set(true);
  try {
    const detailRow = await request<TaskDetail>("task.detail", { id });
    detail.set(detailRow);
    const [relations, activity] = await Promise.all([
      request<TaskRelation[]>("relation.list").catch(() => []),
      request<ActivityRow[]>("activity.list", { id, limit: 100 }).catch(() => []),
    ]);
    allRelations.set(relations);
    activities.set(activity);
  } catch (err) {
    showToast(`详情加载失败：${errText(err)}`);
    detail.set(null);
  } finally {
    detailLoading.set(false);
  }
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
    await refresh();
  } catch (err) {
    showToast(`标签更新失败：${errText(err)}`);
  }
}

export async function addSubtask(taskId: number, title: string) {
  const text = title.trim();
  if (!text) return;
  await request("subtask.create", { task_id: taskId, title: text });
  await loadDetail(taskId);
}

export async function toggleSubtask(subtask: Subtask) {
  await request("subtask.toggle", { id: subtask.id, done: subtask.done === 0 });
  await loadDetail(subtask.task_id);
  await refresh();
}

export async function deleteSubtask(subtask: Subtask) {
  await request("subtask.delete", { id: subtask.id });
  await loadDetail(subtask.task_id);
  await refresh();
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
    await refresh();
    showToast("子任务已提升为任务");
  } catch (err) {
    showToast(`提升子任务失败：${errText(err)}`);
  }
}

export async function addComment(taskId: number, content: string) {
  const text = content.trim();
  if (!text) return;
  await request("comment.create", { task_id: taskId, content: text });
  await loadDetail(taskId);
}

export async function deleteComment(comment: Comment) {
  await request("comment.delete", { id: comment.id });
  await loadDetail(comment.task_id);
}

export async function createProject(title: string, color: string) {
  const text = title.trim();
  if (!text) return;
  await request("project.create", { title: text, hex_color: color });
  await refresh();
}

export async function createLabel(title: string, color: string) {
  const text = title.trim();
  if (!text) return;
  await request("label.create", { title: text, hex_color: color });
  await refresh();
}

export async function archiveProject(project: Project) {
  await request("project.update", {
    id: project.id,
    input: { is_archived: project.is_archived === 1 ? 0 : 1 },
  });
  if (project.is_archived !== 1 && activeProjectId() === project.id) {
    selectView("today");
  }
  await refresh();
}

export async function deleteProject(project: Project) {
  await request("project.delete", { id: project.id });
  if (activeProjectId() === project.id) selectView("today");
  await refresh();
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

export async function restoreTask(task: Task) {
  await request("trash.restore", { id: task.id });
  await loadTrash();
  await refresh();
}

export async function purgeTask(task: Task) {
  await request("trash.purge", { id: task.id });
  await loadTrash();
}

export async function emptyTrash() {
  await request("trash.empty");
  await loadTrash();
  await refresh();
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
  intervalMs = 300_000,
) {
  try {
    await request("reminder.create", {
      task_id: taskId,
      remind_at: remindAt,
      is_constant: isConstant ? 1 : 0,
      constant_interval_ms: intervalMs,
    });
    await loadDetail(taskId);
    await refresh();
  } catch (err) {
    showToast(`添加提醒失败：${errText(err)}`);
  }
}

export async function removeReminder(taskId: number, reminderId: number) {
  try {
    await request("reminder.delete", { id: reminderId });
    await loadDetail(taskId);
    await refresh();
  } catch (err) {
    showToast(`删除提醒失败：${errText(err)}`);
  }
}

/** 提醒推迟：core 的 snooze 路由=删旧铃+按新时刻重建（持续提醒保留原间隔）。 */
export async function snoozeReminder(taskId: number, reminder: Reminder, minutes: number) {
  try {
    await request("reminder.snooze", {
      id: reminder.id,
      input: {
        task_id: taskId,
        remind_at: Date.now() + minutes * 60_000,
        is_constant: reminder.is_constant ?? 0,
        constant_interval_ms: reminder.constant_interval_ms ?? 300_000,
      },
    });
    await loadDetail(taskId);
    await refresh();
    showToast(`提醒已推迟 ${minutes} 分钟`);
  } catch (err) {
    showToast(`推迟提醒失败：${errText(err)}`);
  }
}

/** 提醒编辑：core 无 update 路径，删旧铃+按新时刻/持续设置重建（同 GPUI/Tauri 口径）。 */
export async function updateReminder(
  taskId: number,
  reminderId: number,
  remindAt: number,
  isConstant: boolean,
  intervalMs: number,
) {
  try {
    await request("reminder.delete", { id: reminderId });
    await request("reminder.create", {
      task_id: taskId,
      remind_at: remindAt,
      is_constant: isConstant ? 1 : 0,
      constant_interval_ms: Math.max(60_000, Math.min(86_400_000, intervalMs)),
    });
    await loadDetail(taskId);
    await refresh();
    showToast("提醒已更新");
  } catch (err) {
    showToast(`更新提醒失败：${errText(err)}`);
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

export async function setRepeat(
  task: Task,
  mode: number,
  endType = 0,
  endParam = 0,
) {
  await patchTask(task.id, {
    repeat_mode: mode,
    repeat_end_type: mode === 0 ? 0 : endType,
    repeat_end_param: mode === 0 ? 0 : endParam,
  });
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
  status?: "pending" | "done" | "";
  priority_min?: number;
  project_ids?: number[];
  label_ids?: number[];
  due_within_days?: number;
  due_overdue?: boolean;
  favorite_only?: boolean;
}

export function parseFilterConditions(filter: { conditions: string }): SavedFilterConditions {
  try {
    return JSON.parse(filter.conditions) as SavedFilterConditions;
  } catch {
    return {};
  }
}

export async function saveSavedFilter(input: {
  id?: number;
  name: string;
  conditions: SavedFilterConditions;
}) {
  try {
    const body = {
      name: input.name.trim(),
      conditions: JSON.stringify(input.conditions),
    };
    if (!body.name) return;
    if (input.id == null) {
      await request("filter.create", body);
    } else {
      await request("filter.update", { id: input.id, input: body });
    }
    await refresh();
    showToast(input.id == null ? "筛选器已创建" : "筛选器已保存");
  } catch (err) {
    showToast(`保存筛选器失败：${errText(err)}`);
  }
}

export async function deleteSavedFilter(id: number) {
  try {
    await request("filter.delete", { id });
    if (activeFilterId() === id) activeFilterId.set(null);
    await refresh();
    showToast("筛选器已删除");
  } catch (err) {
    showToast(`删除筛选器失败：${errText(err)}`);
  }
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
  input: { title?: string; hex_color?: string; description?: string | null },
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
  try {
    const result = await request<StatsAggregate>("stats.aggregate", year == null ? {} : { year });
    stats.set(result);
    statsYear.set(result.heatmap.year);
  } catch (err) {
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
      const history = await request<SyncHistoryRow[]>("sync.history", {
        scope: "all",
        limit: 20,
      });
      syncHistory.set(history);
    }
  } catch (err) {
    showToast(`同步状态加载失败：${errText(err)}`);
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
    showToast("同步配置已保存");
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
    showToast("同步密码已修改；v2 密钥需执行一次「重加密云端」");
  } catch (err) {
    showToast(`修改同步密码失败：${errText(err)}`);
  }
}

export function lockSyncCrypto() {
  void request("sync.crypto.lock")
    .then(() => loadSyncState())
    .then(() => showToast("同步加密已锁定"));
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

export async function runSyncNow(silent = false) {
  if (syncBusy()) return;
  syncBusy.set(true);
  try {
    const result = await request<{
      skipped: boolean;
      pushed_modules: number;
      pulled_modules: number;
      uploaded_attachments: number;
      downloaded_attachments: number;
      conflicts: number;
      duration_ms: number;
    }>("sync.now");
    if (!silent) {
      showToast(
        result.skipped
          ? "已有同步在进行，已跳过"
          : `同步完成：推送 ${result.pushed_modules} / 拉取 ${result.pulled_modules} 个模块，冲突 ${result.conflicts}，${result.duration_ms}ms`,
      );
    }
    await refresh();
    await loadSyncState();
  } catch (err) {
    if (!silent) showToast(`同步失败：${errText(err)}`);
  } finally {
    syncBusy.set(false);
  }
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
    await request("backup.prefs.save", prefs);
    backupPrefs.set(prefs);
    showToast("备份偏好已保存");
  } catch (err) {
    showToast(`保存备份偏好失败：${errText(err)}`);
  }
}


// ══════════════ 导出 / 导入 ══════════════

export async function exportIcs() {
  try {
    const result = await request<{ path: string; bytes: number }>("export.ics");
    showToast(`ICS 已导出：${result.path}（${formatBytes(result.bytes)}）`);
  } catch (err) {
    showToast(`导出失败：${errText(err)}`);
  }
}

export async function exportPlaintext(format: "json" | "csv") {
  try {
    const result = await request<{ path: string; bytes: number }>("export.plaintext", {
      format,
      exclude_deleted: true,
    });
    showToast(`明文 ${format.toUpperCase()} 已导出：${result.path}（${formatBytes(result.bytes)}）`);
  } catch (err) {
    showToast(`导出失败：${errText(err)}`);
  }
}

export interface PickedCsv {
  name: string;
  content: string;
}

export async function pickCsvFile(): Promise<PickedCsv | null> {
  try {
    const files = await Picker.pickFiles({
      multiple: false,
      maxSize: 20 * 1024 * 1024,
      filters: [{ name: "表格/日历", extensions: ["csv", "ics"] }],
    });
    const picked = files[0];
    if (!picked) return null;
    if (!picked.file) {
      showToast(`文件过大，未能读取：${picked.name}`);
      return null;
    }
    const bytes = await picked.file.bytes();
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
  try {
    const started = await request<{ job_id: string }>("import.csv.start", {
      content,
      preset,
    });
    const jobId = started.job_id;
    let last: CsvImportStatus | null = null;
    for (let tick = 0; tick < 1200; tick += 1) {
      await new Promise((resolve) => setTimeout(resolve, 250));
      const status = await request<CsvImportStatus>("import.csv.status", {
        job_id: jobId,
      });
      last = status;
      onProgress?.(status);
      if (status.finished || status.error) break;
    }
    await request("import.csv.drop", { job_id: jobId });
    await refresh();
    if (last?.error) {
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
  }
}

// ══════════════ 通知历史 / 提醒轮询 / 托盘 ══════════════

export const notifyEnabled = signal(false);
export const appearanceMode = signal<"system" | "light" | "dark">("system");
/** 字号五档（Argus/GPUI 0.923 / 1 / 1.077 / 1.154 / 1.231）。 */
export const FONT_SIZE_SCALES = [0.923, 1, 1.077, 1.154, 1.231];
export const FONT_SIZE_LABELS = ["很小", "标准", "大", "很大", "超大"];
export const fontSizeLevel = signal(1);

/** 字重五档（300 / 400 / 500 / 600 / 700，默认常规）。 */
export const FONT_WEIGHTS = [300, 400, 500, 600, 700];
export const FONT_WEIGHT_LABELS = ["细", "常规", "中粗", "半粗", "粗"];
export const fontWeightLevel = signal(1);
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
}

/** 字号五档：只缩文字不缩几何（nsh 0.10 setFontScale），持久化档位本身便于跨壳对齐。 */
export function setFontSizeLevel(level: number) {
  const next = Math.max(0, Math.min(4, level));
  fontSizeLevel.set(next);
  void Storage.setItem("orbit_font_size_level", String(next));
}

export function setFontWeightLevel(level: number) {
  const next = Math.max(0, Math.min(4, level));
  fontWeightLevel.set(next);
  void Storage.setItem("orbit_font_weight_level", String(next));
}

export function setAccentColor(color: string | null) {
  accentColor.set(color);
  void Storage.setItem("orbit_accent", color ?? "");
}

export async function loadPreferences() {
  try {
    const notify = await Storage.getItem("orbit_notify");
    notifyEnabled.set(notify === "1");
    const appearance = await Storage.getItem("orbit_appearance");
    if (appearance === "light" || appearance === "dark" || appearance === "system") {
      setAppearance(appearance);
    }
    const levelRaw = await Storage.getItem("orbit_font_size_level");
    const level = levelRaw == null || levelRaw === "" ? Number.NaN : Number(levelRaw);
    if (Number.isFinite(level) && level >= 0 && level <= 4) {
      setFontSizeLevel(level);
    } else {
      // 兼容上一版「界面缩放」持久化：按最接近的档位映射。
      const scale = Number(await Storage.getItem("orbit_ui_scale"));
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
    const weightRaw = await Storage.getItem("orbit_font_weight_level");
    const weight = weightRaw == null || weightRaw === "" ? Number.NaN : Number(weightRaw);
    if (Number.isFinite(weight) && weight >= 0 && weight <= 4) {
      fontWeightLevel.set(weight);
    }
    const accent = await Storage.getItem("orbit_accent");
    if (accent && /^#[0-9a-f]{6}$/i.test(accent)) accentColor.set(accent);
  } catch {
    // 首启无偏好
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

/** 轮询到期提醒并弹系统通知（20s 周期，与 GPUI 壳同窗口）。 */
export async function pollReminders() {
  if (phase() !== "ready") return;
  try {
    const result = await request<{ reminders: DueReminderRow[] }>("reminder.poll");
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
      if (toast() == null) {
        showToast(`提醒：${row.title || "任务"}`, "查看", () => void selectTask(row.task_id));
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
          { label: "退出", onSelect: () => Application.quit() },
        ],
      });
    } catch (err) {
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
  setInterval(() => void pollDigest(), 60_000);
  setInterval(() => void request("trash.purge_expired").catch(() => {}), 3_600_000);
}

/** 自动同步 tick：仅自动同步开启、间隔已到且加密已解锁时静默执行。 */
async function autoSyncTick() {
  const config = syncConfig();
  if (!config || !config.auto_sync_enabled || config.interval_minutes <= 0) return;
  if (!syncCrypto().unlocked) return;
  const last = config.last_synced_at ?? 0;
  const now = Date.now();
  if (last !== 0 && now - last < config.interval_minutes * 60_000) return;
  await runSyncNow(true);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

// ══════════════ 附件（内容寻址）══════════════

export async function loadAttachments(taskId: number) {
  untracked(() => attachmentsLoading.set(true));
  try {
    const rows = await request<Attachment[]>("task.attachments", { id: taskId });
    untracked(() => attachments.set(rows));
  } catch (err) {
    showToast(`附件加载失败：${errText(err)}`);
  } finally {
    untracked(() => attachmentsLoading.set(false));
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
      limit: 10,
      maxSize: 20 * 1024 * 1024,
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
    const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(
      now.getHours(),
    )}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
    await addAttachmentBytes(taskId, `粘贴图片-${stamp}.png`, "image/png", bytes);
    await loadAttachments(taskId);
    await loadDetail(taskId);
    showToast("已粘贴图片附件");
  } catch (err) {
    showToast(`粘贴图片失败：${errText(err)}`);
  }
}

/** 导出附件到 `<数据目录>/exports/`（重名原子覆盖；core 流式复制）。 */
export async function exportAttachment(attachment: Attachment) {
  try {
    const result = await request<{ path: string; bytes: number }>("attachment.export", {
      hash: attachment.hash,
      name: attachment.original_name,
    });
    showToast(`已导出到 ${result.path}`);
    return result.path;
  } catch (err) {
    showToast(`导出附件失败：${errText(err)}`);
    return null;
  }
}

export async function removeAttachment(taskId: number, linkId: number) {
  try {
    await request("attachment.remove", { link_id: linkId });
    await loadAttachments(taskId);
    await loadDetail(taskId);
  } catch (err) {
    showToast(`删除附件失败：${errText(err)}`);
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

export async function initMasterPassword(password: string) {
  const snapshot = await request<Snapshot>("master.init", { password });
  applySnapshot(snapshot);
  masterPasswordEnabled.set(true);
  showToast("主密码已设置，数据库已加密");
}

export async function changeMasterPassword(oldPassword: string, newPassword: string) {
  await request("master.change", {
    old_password: oldPassword,
    new_password: newPassword,
  });
  showToast("主密码已修改");
}

export async function clearMasterPassword() {
  const snapshot = await request<Snapshot>("master.clear");
  applySnapshot(snapshot);
  masterPasswordEnabled.set(false);
  showToast("主密码已清除，数据库恢复明文");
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
      relation_type: "related",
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

export const ACTIVITY_LABELS: Record<string, string> = {
  create: "创建任务",
  update: "更新任务",
  complete: "完成任务",
  uncomplete: "取消完成",
  delete: "删除任务",
  restore: "恢复任务",
  link_add: "添加关联",
  link_remove: "移除关联",
};

// ══════════════ 冲突留档 ══════════════

export async function loadConflicts() {
  try {
    const rows = await request<SyncConflict[]>("conflict.list", {
      resolution: "unresolved",
      limit: 100,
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
    showToast("已用败方副本覆盖当前记录");
  } catch (err) {
    showToast(`恢复冲突失败：${errText(err)}`);
  }
}

export async function dismissConflict(id: number) {
  try {
    await request("conflict.dismiss", { id });
    await loadConflicts();
  } catch (err) {
    showToast(`忽略冲突失败：${errText(err)}`);
  }
}

export async function clearConflicts() {
  try {
    await request("conflict.clear", {});
    await loadConflicts();
    showToast("冲突记录已清空");
  } catch (err) {
    showToast(`清空冲突失败：${errText(err)}`);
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
  try {
    const meta = await request<HolidayMeta>("holiday.update");
    holidayMeta.set(meta);
    holidays.set(await request<HolidayInfo[]>("holiday.list"));
    showToast("节假日数据已更新");
  } catch (err) {
    showToast(`节假日更新失败：${errText(err)}`);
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

/** 日界 → 节假日标注（YYYY-MM-DD 本地口径）。 */
export function holidayOn(dayMs: number): HolidayInfo | null {
  const date = new Date(dayMs);
  const key = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(
    date.getDate(),
  ).padStart(2, "0")}`;
  return holidays().find((row) => row.date === key) ?? null;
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
    await request("planner.apply", {
      day_start_ms: dayStart,
      slots: taskStarts,
    });
    await refresh();
    showToast("已按预览写入我的一天");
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

export async function loadChangelog() {
  try {
    changelog.set(await request<ChangelogVersion[]>("changelog.versions"));
  } catch {
    // 关于页日志不可用不影响主流程
  }
}

