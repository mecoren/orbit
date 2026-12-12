// 应用状态：全部经 OrbitCore.request 读写 orbit-core，UI 不直接碰数据库。
import { computed, signal } from "nsh";
import { OrbitCore } from "orbit-native";
import type {
  Comment,
  Label,
  Project,
  Snapshot,
  Subtask,
  Task,
  TaskDetail,
  TaskLabelProjection,
  TaskSummary,
  TrashList,
} from "./types";
import { DAY, localDayZero, todayZeroMs } from "./format";

export type Phase = "booting" | "unlock" | "ready" | "error";
export type LayoutKey = "list" | "table" | "board" | "calendar" | "matrix";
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

export const trash = signal<Task[]>([]);
export const trashRetentionDays = signal(30);
export const toast = signal<ToastState | null>(null);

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
  } catch (err) {
    bootError.set(errText(err));
    phase.set("error");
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
  } catch (err) {
    unlockError.set(errText(err));
  }
}

function applySnapshot(snap: Snapshot) {
  dataDir.set(snap.dataDir);
  tasks.set(snap.tasks);
  projects.set(snap.projects.slice().sort((a, b) => a.sort_order - b.sort_order));
  labels.set(snap.labels);
  todayZero.set(snap.todayZero || todayZeroMs());
  const map: Record<number, Label[]> = {};
  for (const row of snap.taskLabels as TaskLabelProjection[]) {
    map[row.task_id] = row.labels;
  }
  labelsByTask.set(map);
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
  searchQuery.set("");
  searchOpen.set(false);
  if (next === "settings" || next === "stats" || next === "trash") {
    selectedTaskId.set(null);
    detail.set(null);
  }
  if (next === "trash") void loadTrash();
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
  if (!showDone()) list = list.filter((t) => t.done === 0);
  return list.slice().sort(compareTasks);
});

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
    detail.set(await request<TaskDetail>("task.detail", { id }));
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
