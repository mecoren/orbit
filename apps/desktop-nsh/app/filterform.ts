// 保存筛选器表单 → 条件对象纯函数（对齐 Tauri shared/saved-filter-builder.ts）：
// 14 键白名单；项目/标签多选；截止三条件互斥（已逾期 / N 天内 / 绝对区间三选一，
// 语义上一个任务不可能同时命中多个截止条件，UI 与提交两处同时收口）。

export interface FilterConditions {
  status?: "pending" | "doing" | "done";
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

export interface FilterDraft {
  status: string;
  priorityMin: number;
  dueWithinDays: number;
  overdueOnly: boolean;
  favoriteOnly: boolean;
  projectIds: number[];
  labelIds: number[];
  hasReminder: boolean | null;
  hasAttachment: boolean | null;
  hasOpenSubtask: boolean | null;
  dueFrom: number | null;
  dueUntil: number | null;
  createdFrom: number | null;
  doneFrom: number | null;
}

/** 严格本地日期文本解析：空 = 未设置；非 YYYY-MM-DD 或日历不回绕（如 2-31）= invalid。 */
export function parseDateInputMs(text: string): { value: number | null; invalid: boolean } {
  const raw = text.trim();
  if (!raw) return { value: null, invalid: false };
  const match = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(raw);
  if (!match) return { value: null, invalid: true };
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(year, month - 1, day, 0, 0, 0, 0);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return { value: null, invalid: true };
  }
  return { value: date.getTime(), invalid: false };
}

/** 表单态 → 条件对象：空维度不落键；截止三条件按 逾期 > 窗口 > 区间 的优先级只落一档。 */
export function buildFilterConditions(draft: FilterDraft): FilterConditions {
  const cond: FilterConditions = {};
  if (draft.status === "pending" || draft.status === "doing" || draft.status === "done") {
    cond.status = draft.status;
  }
  if (draft.priorityMin > 0) cond.priority_min = draft.priorityMin;
  if (draft.projectIds.length > 0) cond.project_ids = [...draft.projectIds];
  if (draft.labelIds.length > 0) cond.label_ids = [...draft.labelIds];
  if (draft.overdueOnly) {
    cond.due_overdue = true;
  } else if (draft.dueWithinDays > 0) {
    cond.due_within_days = draft.dueWithinDays;
  } else {
    if (draft.dueFrom != null) cond.due_from = draft.dueFrom;
    if (draft.dueUntil != null) cond.due_until = draft.dueUntil;
  }
  if (draft.favoriteOnly) cond.favorite_only = true;
  if (draft.createdFrom != null) cond.created_from = draft.createdFrom;
  if (draft.doneFrom != null) cond.done_from = draft.doneFrom;
  if (draft.hasReminder != null) cond.has_reminder = draft.hasReminder;
  if (draft.hasAttachment != null) cond.has_attachment = draft.hasAttachment;
  if (draft.hasOpenSubtask != null) cond.has_open_subtask = draft.hasOpenSubtask;
  return cond;
}

/** 多项目摘要文案（单个显示名称，多个显示数量）。 */
export function projectSummary(
  ids: number[] | undefined,
  nameOf: (id: number) => string,
): string | null {
  if (ids == null || ids.length === 0) return null;
  if (ids.length === 1) return `项目 ${nameOf(ids[0])}`;
  return `${ids.length} 个项目`;
}

/**
 * 工具栏当前筛选 → 保存筛选器预填条件（对齐 Tauri `toolbarToForm`）：
 * `status` 是等值键，只在恰好单档且为 pending/doing/done 时固化（多选无法表达，丢弃并保持不限）；
 * 优先级 0（无优先级）与 Tauri 的 `priority_min > 0` 口径一致，不落键；收藏视图落 `favorite_only`。
 */
export function toolbarToFilterConditions(input: {
  statusFilters: readonly string[];
  priorityFilter: number | null;
  favoriteOnly?: boolean;
}): FilterConditions {
  const cond: FilterConditions = {};
  if (input.statusFilters.length === 1) {
    const only = input.statusFilters[0];
    if (only === "pending" || only === "doing" || only === "done") cond.status = only;
  }
  if (
    input.priorityFilter != null &&
    Number.isFinite(input.priorityFilter) &&
    input.priorityFilter > 0 &&
    input.priorityFilter <= 5
  ) {
    cond.priority_min = input.priorityFilter;
  }
  if (input.favoriteOnly === true) cond.favorite_only = true;
  return cond;
}
