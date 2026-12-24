// 拖拽纯函数：载荷解析、位置中值、日历改期、看板/项目树落点规划。
// 口径对齐 Tauri 桌面实现（shared/position.ts、reschedule-due.ts、calendar-date-field.ts、
// project-tree.planProjectDrop、kanban-view 跨列语义），全部无副作用便于单测与无头断言。
import type { Project, Task } from "./types";
import { DAY, localDayZero } from "./format";

export type BoardGroup = "status" | "priority" | "project" | "label" | "due";

/** 看板分组中文名（工具栏回显，对齐 Tauri KANBAN_GROUP_LABEL）。 */
export const BOARD_GROUP_LABEL: Record<BoardGroup, string> = {
  status: "状态",
  priority: "优先级",
  project: "项目",
  label: "标签",
  due: "截止日期",
};

/** 看板标签/截止分组纯函数口径（对齐 Tauri kanban-group.ts）。 */
export type DueBucket = "overdue" | "today" | "week" | "later" | "none";

export const DUE_BUCKET_ORDER: DueBucket[] = ["overdue", "today", "week", "later", "none"];

export const DUE_BUCKET_LABEL: Record<DueBucket, string> = {
  overdue: "逾期",
  today: "今天",
  week: "本周",
  later: "以后",
  none: "无截止日期",
};

/** 截止时间 → 互斥五分桶（本地日界）。 */
export function dueBucketOf(dueMs: number | null | undefined, nowMs = Date.now()): DueBucket {
  if (dueMs == null || !Number.isFinite(dueMs)) return "none";
  const t0 = localDayZero(nowMs);
  if (dueMs < t0) return "overdue";
  if (dueMs < t0 + DAY) return "today";
  if (dueMs < t0 + 7 * DAY) return "week";
  return "later";
}

function atBoardDueHour(ms: number): number {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate(), 18, 0, 0, 0).getTime();
}

/** 桶代表时刻（跨列拖拽改期；恒落自家桶，none → null）。 */
export function dueBucketRepresentative(bucket: DueBucket, nowMs = Date.now()): number | null {
  const t0 = localDayZero(nowMs);
  switch (bucket) {
    case "overdue":
      return atBoardDueHour(t0 - DAY);
    case "today":
      return atBoardDueHour(t0);
    case "week":
      return atBoardDueHour(t0 + 3 * DAY);
    case "later":
      return atBoardDueHour(t0 + 14 * DAY);
    case "none":
      return null;
  }
}

/** 任务主标签 id（多标签取最小 id；无标签 null）。 */
export function primaryLabelId(labels: { id: number }[] | null | undefined): number | null {
  if (labels == null || labels.length === 0) return null;
  let min = labels[0].id;
  for (const l of labels) if (l.id < min) min = l.id;
  return min;
}

/** 解析看板列键中的标签 id（lbl:<id>）。 */
export function parseLabelColumnKey(colKey: string): number | null {
  const match = /^lbl:(\d+)$/.exec(colKey);
  return match ? Number(match[1]) : null;
}

/** 解析看板列键中的截止桶（due:<bucket>）。 */
export function parseDueColumnKey(colKey: string): DueBucket | null {
  const match = /^due:(overdue|today|week|later|none)$/.exec(colKey);
  return match ? (match[1] as DueBucket) : null;
}

/** 看板列归属键（与 BoardView 分列同口径）。 */
export function boardColumnKey(
  group: BoardGroup,
  task: Pick<Task, "status" | "done" | "priority" | "project_id" | "due_date">,
  labels?: { id: number }[] | null,
  nowMs = Date.now(),
): string {
  if (group === "priority") return `pri:${task.priority}`;
  if (group === "project") return task.project_id == null ? "none" : String(task.project_id);
  if (group === "label") {
    const id = primaryLabelId(labels);
    return id == null ? "lbl:none" : `lbl:${id}`;
  }
  if (group === "due") return `due:${dueBucketOf(task.due_date, nowMs)}`;
  if (task.done !== 0) return "done";
  return task.status === "doing" ? "doing" : "pending";
}

/** 看板跨列落库补丁（纯函数）：status / priority / project 三档归属改写。 */
export function boardColumnPatch(
  group: BoardGroup,
  colKey: string,
): Record<string, unknown> | null {
  if (group === "priority") {
    const value = colKey.startsWith("pri:") ? Number(colKey.slice(4)) : Number.NaN;
    return Number.isFinite(value) && value >= 0 && value <= 5 ? { priority: value } : null;
  }
  if (group === "project") {
    if (colKey === "none" || colKey === "ungrouped") return { project_id: null };
    const value = Number(colKey);
    return Number.isFinite(value) ? { project_id: value } : null;
  }
  if (colKey === "pending" || colKey === "doing") {
    return { status: colKey, done: 0, done_at: null };
  }
  return null;
}

export type TaskDragSource = "list" | "board" | "calendar" | "timeline";

/** 时间轴块底边缩放拖拽载荷（同列底部改时长，不跨日）。 */
export interface SlotResizeDragValue {
  kind: "slot-resize";
  id: number;
}

export interface TaskDragValue {
  kind: "task";
  id: number;
  from?: TaskDragSource;
}

export interface ProjectDragValue {
  kind: "project";
  id: number;
}

export type DragValue = TaskDragValue | ProjectDragValue;

/** 解析任务拖拽载荷（非法值一律 null，不抛错）。 */
export function parseTaskDrag(value: unknown): TaskDragValue | null {
  if (value == null || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  if (raw.kind !== "task" || typeof raw.id !== "number" || !Number.isFinite(raw.id)) {
    return null;
  }
  const from =
    raw.from === "list" || raw.from === "board" || raw.from === "calendar" || raw.from === "timeline"
      ? raw.from
      : undefined;
  return { kind: "task", id: raw.id, from };
}

/** 解析时间轴块缩放拖拽载荷（非法值一律 null）。 */
export function parseSlotResizeDrag(value: unknown): SlotResizeDragValue | null {
  if (value == null || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  if (raw.kind !== "slot-resize" || typeof raw.id !== "number" || !Number.isFinite(raw.id)) {
    return null;
  }
  return { kind: "slot-resize", id: raw.id };
}

/** 解析项目拖拽载荷。 */
export function parseProjectDrag(value: unknown): ProjectDragValue | null {
  if (value == null || typeof value !== "object") return null;
  const raw = value as Record<string, unknown>;
  if (raw.kind !== "project" || typeof raw.id !== "number" || !Number.isFinite(raw.id)) {
    return null;
  }
  return { kind: "project", id: raw.id };
}

/** position 取中值公式：prev 缺省视为 0，next 缺省视为 100000（与 Tauri 同口径）。 */
export function midpoint(prev?: number | null, next?: number | null): number {
  return ((prev ?? 0) + (next ?? 100000)) / 2;
}

export type DropPlacement = "before" | "after";

/** 行/卡内落点：上半区插到目标前、下半区插到目标后。 */
export function placementForY(y: number, height: number): DropPlacement {
  return height > 0 && y >= height / 2 ? "after" : "before";
}

/**
 * 列表/看板列内重排：按 `ordered`（当前列/列表的可见顺序）把 `draggedId`
 * 插到 `targetId` 前/后，返回新 position；原地不动返回 null（免写库）。
 */
export function positionForDrop(
  ordered: { id: number; position: number }[],
  draggedId: number,
  targetId: number,
  placement: DropPlacement,
): number | null {
  if (draggedId === targetId) return null;
  const origIdx = ordered.findIndex((row) => row.id === draggedId);
  const targetIdx = ordered.findIndex((row) => row.id === targetId);
  if (targetIdx < 0) return null;
  if (placement === "before" && origIdx >= 0 && origIdx + 1 === targetIdx) return null;
  if (placement === "after" && origIdx >= 0 && origIdx === targetIdx + 1) return null;
  const others = ordered.filter((row) => row.id !== draggedId);
  const at = others.findIndex((row) => row.id === targetId);
  if (at < 0) return null;
  if (placement === "before") {
    return midpoint(others[at - 1]?.position, others[at].position);
  }
  return midpoint(others[at].position, others[at + 1]?.position);
}

/** 落到列表/列尾：已有任务时取末尾之后的中值；空列/原本就在末尾返回 null。 */
export function positionForAppend(
  ordered: { id: number; position: number }[],
  draggedId: number,
): number | null {
  const others = ordered.filter((row) => row.id !== draggedId);
  const last = others[others.length - 1];
  if (last == null) return null;
  const original = ordered[ordered.length - 1];
  if (original != null && original.id === draggedId) return null;
  return midpoint(last.position, undefined);
}

/** 默认截止时刻 18:00（本地日界）。 */
const DEFAULT_DUE_TIME_MS = 18 * 3600_000;

function isLocalMidnight(ms: number): boolean {
  const d = new Date(ms);
  return (
    d.getHours() === 0 &&
    d.getMinutes() === 0 &&
    d.getSeconds() === 0 &&
    d.getMilliseconds() === 0
  );
}

/**
 * 日历拖拽改截止日期（对齐 Tauri rescheduleDue）：
 * - 原截止有时间（非零点）→ 保留原时分秒只换日期；
 * - 原截止为零点/无截止 → 目标日 18:00；
 * - 同一本地日 → null（无变化，不写库）。
 */
export function rescheduleDue(
  originalDue: number | null | undefined,
  targetDayMs: number,
): number | null {
  const targetZero = localDayZero(targetDayMs);
  if (originalDue != null) {
    if (localDayZero(originalDue) === targetZero) return null;
    if (isLocalMidnight(originalDue)) return targetZero + DEFAULT_DUE_TIME_MS;
    const orig = new Date(originalDue);
    const next = new Date(targetZero);
    next.setHours(orig.getHours(), orig.getMinutes(), orig.getSeconds(), orig.getMilliseconds());
    return next.getTime();
  }
  return targetZero + DEFAULT_DUE_TIME_MS;
}

/**
 * 日历拖拽改开始日期（对齐 Tauri rescheduleStartDate）：
 * 保留原时分秒（零点仍零点）；无原值兜底目标日零点；同日返回 null。
 */
export function rescheduleStartDate(
  originalStart: number | null | undefined,
  targetDayMs: number,
): number | null {
  const targetZero = localDayZero(targetDayMs);
  if (originalStart == null) return targetZero;
  if (localDayZero(originalStart) === targetZero) return null;
  const orig = new Date(originalStart);
  const next = new Date(targetZero);
  next.setHours(orig.getHours(), orig.getMinutes(), orig.getSeconds(), orig.getMilliseconds());
  return next.getTime();
}

export type ProjectDropMode = "before" | "after" | "nest" | "root";

export interface ProjectDropPlan {
  /** 被拖项目的新父 uuid（null = 顶层） */
  parentUuid: string | null;
  /** 全部活跃项目的新 sort_order（按全量 DFS 序 1..n） */
  order: Map<number, number>;
}

function normalizeParentUuid(raw: string | null | undefined): string | null {
  if (raw == null) return null;
  const trimmed = raw.trim();
  return trimmed === "" ? null : trimmed;
}

/**
 * 项目树落点规划（对齐 Tauri planProjectDrop 的核心语义）：
 * - 输入活跃项目全量列表；按 parent_uuid 构建有效树（断链/环回落顶层）；
 * - `nest` 挂为目标子项末位；`before`/`after` 与目标同级插前/后；
 * - `root` 移到顶层末位；
 * - 不能拖到自身或自身后代之下（防环），非法返回 null；
 * - 输出新父 uuid + 全量 DFS 序编号（sort_order）。
 */
export function planProjectDrop(
  projects: Project[],
  activeId: number,
  overId: number,
  mode: ProjectDropMode,
): ProjectDropPlan | null {
  const active = projects.find((project) => project.id === activeId);
  if (active == null) return null;
  const over = mode === "root" ? null : projects.find((project) => project.id === overId);
  if (mode !== "root" && (over == null || over.id === activeId)) return null;

  const byUuid = new Map<string, Project>();
  for (const project of projects) {
    const uuid = normalizeParentUuid(project.uuid);
    if (uuid != null) byUuid.set(uuid, project);
  }
  const effectiveParentUuid = (project: Project): string | null => {
    const raw = normalizeParentUuid(project.parent_uuid);
    if (raw == null || raw === project.uuid) return null;
    if (!byUuid.has(raw)) return null;
    return raw;
  };
  // 环上的节点回落顶层（与 store.projectTree / Tauri 同口径）。
  const cyclic = new Set<number>();
  const state = new Map<number, number>();
  for (const start of projects) {
    if ((state.get(start.id) ?? 0) !== 0) continue;
    const path: Project[] = [];
    const pos = new Map<number, number>();
    let cur: Project | null = start;
    while (cur != null && (state.get(cur.id) ?? 0) === 0) {
      state.set(cur.id, 1);
      pos.set(cur.id, path.length);
      path.push(cur);
      const nextUuid = effectiveParentUuid(cur);
      const next = nextUuid == null ? null : (byUuid.get(nextUuid) ?? null);
      if (next != null && next.id === cur.id) {
        cyclic.add(cur.id);
        cur = null;
      } else {
        cur = next;
      }
    }
    if (cur != null && (state.get(cur.id) ?? 0) === 1) {
      const from = pos.get(cur.id);
      if (from != null) {
        for (let i = from; i < path.length; i += 1) cyclic.add(path[i].id);
      }
    }
    for (const node of path) state.set(node.id, 2);
  }
  const parentOf = (project: Project): string | null =>
    cyclic.has(project.id) ? null : effectiveParentUuid(project);

  const children = new Map<string | null, Project[]>();
  const pushChild = (parent: string | null, project: Project) => {
    const bucket = children.get(parent) ?? [];
    bucket.push(project);
    children.set(parent, bucket);
  };
  for (const project of projects) pushChild(parentOf(project), project);

  const removeChild = (parent: string | null, project: Project) => {
    const bucket = children.get(parent);
    if (bucket == null) return;
    const index = bucket.findIndex((row) => row.id === project.id);
    if (index >= 0) bucket.splice(index, 1);
  };

  // 被拖项子树 uuid 集合（禁止嵌套到自己的后代里）。
  const subtreeUuids = new Set<string>();
  const collectSubtree = (project: Project) => {
    const uuid = normalizeParentUuid(project.uuid);
    if (uuid != null) subtreeUuids.add(uuid);
    for (const child of children.get(project.uuid) ?? []) {
      if (child.id === project.id) continue;
      collectSubtree(child);
    }
  };
  collectSubtree(active);

  const oldParent = parentOf(active);
  removeChild(oldParent, active);
  const oldChildren = children.get(active.uuid) ?? [];
  children.delete(active.uuid);

  let parentUuid: string | null = null;
  if (mode === "root") {
    parentUuid = null;
    pushChild(null, active);
  } else if (mode === "nest") {
    const overUuid = normalizeParentUuid(over!.uuid);
    if (overUuid == null || subtreeUuids.has(overUuid)) return null;
    parentUuid = overUuid;
    pushChild(overUuid, active);
  } else {
    const targetParent = parentOf(over!);
    const overUuid = normalizeParentUuid(over!.uuid);
    if (overUuid != null && subtreeUuids.has(overUuid)) return null;
    parentUuid = targetParent;
    const siblings = children.get(targetParent) ?? [];
    const at = siblings.findIndex((row) => row.id === over!.id);
    const insertAt = at < 0 ? siblings.length : mode === "before" ? at : at + 1;
    siblings.splice(insertAt, 0, active);
    children.set(targetParent, siblings);
  }
  if (oldChildren.length > 0) children.set(active.uuid, oldChildren);

  const order = new Map<number, number>();
  const seen = new Set<number>();
  const visit = (parent: string | null) => {
    for (const project of children.get(parent) ?? []) {
      if (seen.has(project.id)) continue;
      seen.add(project.id);
      order.set(project.id, order.size + 1);
      visit(project.uuid);
    }
  };
  visit(null);
  // 兜底：仍未被访问的（损坏环）按原顺序补在末尾，避免丢编号。
  for (const project of projects) {
    if (!seen.has(project.id)) {
      order.set(project.id, order.size + 1);
    }
  }
  return { parentUuid, order };
}
