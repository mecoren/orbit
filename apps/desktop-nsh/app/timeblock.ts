// 时间轴时间块纯函数（对齐 Tauri shared/time-block.ts + timeslot-drag.ts 口径）：
// 块起点 = 带时刻的 start_date（用户显式排程优先），否则由带时刻的 due_date 倒推
// （due - 时长）；两处都无时刻不渲染为时段块（属月/周档日格）。
// 拖拽/缩放统一 15 分钟吸附；倒推块拖拽只改 due_date，不种 start_date。
import type { Task } from "./types";
import { DAY, localDayZero } from "./format";

export const MINUTE_MS = 60_000;
/** 未设时长任务的默认块长（分钟） */
export const DEFAULT_BLOCK_MINUTES = 30;
/** 拖拽吸附粒度（分钟） */
export const SNAP_MINUTES = 15;
export const MIN_SLOT_MINUTES = 15;
export const MAX_SLOT_MINUTES = 24 * 60;

export interface TaskTimeBlock {
  taskId: number;
  title: string;
  /** 块起点（真实时刻，可能早于所在日 0 点） */
  startMs: number;
  /** 块长（分钟，>0） */
  durationMin: number;
  done: boolean;
  /** 渲染所在列的日 0 点（本地时区） */
  dayStartMs: number;
}

export interface BlockLayout {
  /** 块顶相对当日高度的 0-1 比例（clamp 后） */
  topRatio: number;
  /** 块高比例（clamp 到当日 [0,1]） */
  heightRatio: number;
}

/** 是否带本地时刻（时分秒非零，与 Tauri hasTimePart 同口径）。 */
export function hasTimePart(ms: number | null | undefined): boolean {
  if (ms == null) return false;
  const d = new Date(ms);
  return d.getHours() !== 0 || d.getMinutes() !== 0 || d.getSeconds() !== 0;
}

/** 任务 → 时间块；不满足时段口径（无任何带时刻的 start/due）返回 null。 */
export function taskTimeBlock(task: Task): TaskTimeBlock | null {
  const durationMin =
    task.duration_minutes != null && task.duration_minutes > 0
      ? task.duration_minutes
      : DEFAULT_BLOCK_MINUTES;
  let startMs: number | null = null;
  if (hasTimePart(task.start_date)) startMs = task.start_date!;
  else if (hasTimePart(task.due_date)) startMs = task.due_date! - durationMin * MINUTE_MS;
  if (startMs == null) return null;
  return {
    taskId: task.id,
    title: task.title,
    startMs,
    durationMin,
    done: task.done !== 0,
    dayStartMs: localDayZero(startMs),
  };
}

/** 块在某日的渲染比例：起止 clamp 到该日 [00:00, 24:00]。 */
export function layoutTimeBlock(
  block: Pick<TaskTimeBlock, "startMs" | "durationMin">,
  dayStartMs: number,
): BlockLayout {
  const relStart = block.startMs - dayStartMs;
  const relEnd = relStart + block.durationMin * MINUTE_MS;
  const top = Math.min(Math.max(relStart, 0), DAY);
  const bottom = Math.min(Math.max(relEnd, top), DAY);
  return { topRatio: top / DAY, heightRatio: (bottom - top) / DAY };
}

/** 块落在锚点起第几列（0..dayCount-1）；面板外返回 -1。 */
export function blockDayIndex(
  block: TaskTimeBlock,
  anchorMs: number,
  dayCount = 7,
): number {
  const anchorZero = localDayZero(anchorMs);
  for (let i = 0; i < dayCount; i += 1) {
    const columnZero = localDayZero(anchorZero + i * DAY);
    if (columnZero === block.dayStartMs) return i;
  }
  return -1;
}

/**
 * 块与锚点起各日列相交的列号（跨零点块同时落在起始日与次日列）：
 * 列区间 [dayZero, nextDayZero) 与块区间 [startMs, startMs + duration) 相交即命中。
 */
export function taskTimeBlockDayIndices(
  block: TaskTimeBlock,
  anchorMs: number,
  dayCount = 7,
): number[] {
  const anchorZero = localDayZero(anchorMs);
  const blockStart = block.startMs;
  const blockEnd = blockStart + block.durationMin * MINUTE_MS;
  const indices: number[] = [];
  for (let i = 0; i < dayCount; i += 1) {
    const columnZero = localDayZero(anchorZero + i * DAY);
    const nextZero = localDayZero(anchorZero + (i + 1) * DAY);
    if (blockStart < nextZero && blockEnd > columnZero) indices.push(i);
  }
  return indices;
}

/**
 * 同列重叠分车道：按块顶排序，贪心复用最早空闲车道。
 * 返回与入参同序的车道号数组；车道总数 = max(车道号) + 1（空输入为 0）。
 */
export function assignLanes(blocks: BlockLayout[]): number[] {
  const laneEnds: number[] = [];
  const order = blocks
    .map((b, i) => ({ i, top: b.topRatio }))
    .sort((a, b) => a.top - b.top);
  const lanes = new Array<number>(blocks.length).fill(0);
  for (const { i, top } of order) {
    let lane = laneEnds.findIndex((end) => end <= top);
    if (lane === -1) {
      lane = laneEnds.length;
      laneEnds.push(top);
    }
    laneEnds[lane] = top + blocks[i].heightRatio;
    lanes[i] = lane;
  }
  return lanes;
}

/** 纵向像素位移（正 = 更晚）→ 吸附后的分钟增量。 */
export function snapMinutesDelta(deltaPx: number, hourPx: number): number {
  if (!Number.isFinite(deltaPx) || !Number.isFinite(hourPx) || hourPx <= 0) return 0;
  const raw = (deltaPx / hourPx) * 60;
  return Math.round(raw / SNAP_MINUTES) * SNAP_MINUTES;
}

/** 列内落点 y（像素）→ 吸附并夹到 [minMinutes, maxMinutes] 的分钟数。 */
export function snapMinutesFromOffset(
  offsetY: number,
  hourPx: number,
  minMinutes = 0,
  maxMinutes = MAX_SLOT_MINUTES,
): number {
  const raw = Number.isFinite(offsetY) && hourPx > 0 ? (offsetY / hourPx) * 60 : 0;
  const snapped = Math.round(raw / SNAP_MINUTES) * SNAP_MINUTES;
  return Math.min(Math.max(snapped, minMinutes), maxMinutes);
}

/** 横向像素位移（正 = 更晚的日）→ 列偏移（夹在面板边界内）。 */
export function snapDayDelta(
  deltaPx: number,
  columnWidthPx: number,
  dayCount: number,
  fromDayIndex: number,
): number {
  if (
    !Number.isFinite(deltaPx) ||
    !Number.isFinite(columnWidthPx) ||
    columnWidthPx <= 0 ||
    !Number.isInteger(dayCount) ||
    dayCount <= 0
  ) {
    return 0;
  }
  const cols = Math.round(deltaPx / columnWidthPx);
  return Math.min(Math.max(fromDayIndex + cols, 0), dayCount - 1) - fromDayIndex;
}

export interface TimeslotMoveResult {
  startMs: number;
  dayStartMs: number;
  dayIndex: number;
  durationMin: number;
}

/** 移动落点：块 + 指针位移 + 网格几何 → 新起点（吸附、夹到落点列内）。 */
export function resolveTimeslotMove(
  block: Pick<TaskTimeBlock, "startMs" | "durationMin">,
  fromDayIndex: number,
  dayCount: number,
  deltaPx: { x: number; y: number },
  grid: { hourPx: number; columnWidthPx: number },
): TimeslotMoveResult {
  const dayDelta = snapDayDelta(deltaPx.x, grid.columnWidthPx, dayCount, fromDayIndex);
  const minutes = snapMinutesDelta(deltaPx.y, grid.hourPx);

  const dayStartDate = new Date(block.startMs);
  dayStartDate.setDate(dayStartDate.getDate() + dayDelta);
  dayStartDate.setHours(0, 0, 0, 0);
  const dayStartMs = dayStartDate.getTime();
  const dayEndDate = new Date(dayStartDate);
  dayEndDate.setDate(dayEndDate.getDate() + 1);
  const dayEndMs = dayEndDate.getTime();

  const moved = new Date(block.startMs);
  moved.setDate(moved.getDate() + dayDelta);
  moved.setMinutes(moved.getMinutes() + minutes);

  let startMs = moved.getTime();
  if (startMs < dayStartMs) startMs = dayStartMs;
  const latest = dayEndMs - block.durationMin * MINUTE_MS;
  if (startMs > latest) startMs = latest;

  return { startMs, dayStartMs, dayIndex: fromDayIndex + dayDelta, durationMin: block.durationMin };
}

/** 改时长：块底边纵向位移 → 新块长（起点不动，吸附 15 分钟并夹到 [15, 1440]）。 */
export function resolveTimeslotResize(
  block: Pick<TaskTimeBlock, "durationMin">,
  deltaPx: number,
  hourPx: number,
): { durationMin: number } {
  const minutes = snapMinutesDelta(deltaPx, hourPx);
  const raw = block.durationMin + minutes;
  return {
    durationMin: Math.min(Math.max(raw, MIN_SLOT_MINUTES), MAX_SLOT_MINUTES),
  };
}

/** 落库载荷（键与 task.update 输入一一对应）。 */
export interface TimeslotPatch {
  start_date?: number;
  due_date?: number;
  duration_minutes?: number;
}

/** 时间块当前起点（无带时刻 start/due 返回 null）。 */
export function timeBlockStartOf(task: Task): number | null {
  const durationMin =
    task.duration_minutes != null && task.duration_minutes > 0
      ? task.duration_minutes
      : DEFAULT_BLOCK_MINUTES;
  if (hasTimePart(task.start_date)) return task.start_date!;
  if (hasTimePart(task.due_date)) return task.due_date! - durationMin * MINUTE_MS;
  return null;
}

/**
 * 拖拽结果 → 写库字段（三种块来源各走各的口径）：
 * - 显式排程（start_date 带时刻）：写 start_date + duration_minutes；
 * - 截止倒推（due_date 带时刻）：只写 due_date（= 起点 + 时长）与 duration_minutes，不种 start；
 * - 纯日期任务：只落时长，不臆造时刻。
 * 无变化（起点与时长都未动）返回 null。
 */
export function timeslotDropPatch(
  task: Task,
  next: { startMs: number; durationMin: number },
): TimeslotPatch | null {
  const explicitStart = hasTimePart(task.start_date);
  const derivedFromDue = !explicitStart && hasTimePart(task.due_date);
  const currentDuration =
    task.duration_minutes != null && task.duration_minutes > 0
      ? task.duration_minutes
      : DEFAULT_BLOCK_MINUTES;
  const durationChanged = currentDuration !== next.durationMin;
  const blockStart = timeBlockStartOf(task);
  const startChanged = blockStart == null || blockStart !== next.startMs;

  const patch: TimeslotPatch = {};
  if (durationChanged) patch.duration_minutes = next.durationMin;

  if (derivedFromDue) {
    if (!durationChanged && !startChanged) return null;
    // 起点与时长共同决定 due；时长变了 due 必须跟着平移，否则块起点会跳。
    patch.due_date = next.startMs + next.durationMin * MINUTE_MS;
    return patch;
  }
  if (!durationChanged && !startChanged) return null;
  if (explicitStart && startChanged) patch.start_date = next.startMs;
  return Object.keys(patch).length > 0 ? patch : null;
}
