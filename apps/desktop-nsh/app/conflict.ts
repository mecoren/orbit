// 同步冲突记录纯函数（对齐 Tauri components/settings/sync-conflict-section.tsx）：
// 表名/字段中文映射、载荷解析（损坏 → null）、字段差异、值格式化与文案。

export const CONFLICT_TABLE_LABELS: Record<string, string> = {
  todo_projects: "项目",
  todo_tasks: "任务",
  todo_subtasks: "子任务",
  todo_labels: "标签",
  todo_task_labels: "任务标签",
  todo_comments: "评论",
  todo_task_relations: "任务关系",
  todo_reminders: "提醒",
  todo_task_attachments: "附件关联",
  todo_saved_filters: "筛选器",
  todo_templates: "任务模板",
};

export const CONFLICT_FIELD_LABELS: Record<string, string> = {
  title: "标题",
  name: "名称",
  content: "内容",
  description: "描述",
  priority: "优先级",
  status: "状态",
  done: "已完成",
  done_at: "完成时间",
  due_date: "截止日期",
  start_date: "开始日期",
  my_day_date: "我的一天",
  is_favorite: "收藏",
  percent_done: "完成度",
  hex_color: "颜色",
  is_archived: "已归档",
  project_id: "所属项目",
  sort_order: "排序",
  position: "排序",
  payload: "模板内容",
  conditions: "筛选条件",
  remind_at: "提醒时间",
  relation_type: "关系类型",
  hash: "附件",
  repeat_mode: "重复模式",
  repeat_after: "重复间隔",
};

export function conflictTableLabel(table: string): string {
  return CONFLICT_TABLE_LABELS[table] ?? table;
}

export function conflictFieldLabel(key: string): string {
  return CONFLICT_FIELD_LABELS[key] ?? key;
}

/** 时间戳按本地时区 `YYYY-MM-DD HH:mm`；空值 → 「—」。 */
export function formatConflictTime(ms: number): string {
  if (!ms) return "—";
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** 字段值渲染：时间戳列转本地时间，对象序列化，字符串超 120 字截断。 */
export function formatConflictValue(key: string, value: unknown): string {
  if (value === null || value === undefined) return "（空）";
  if (typeof value === "number" && (key.endsWith("_at") || key.endsWith("_date")) && value > 1e11) {
    return formatConflictTime(value);
  }
  if (typeof value === "object") return JSON.stringify(value);
  const text = String(value);
  return text.length > 120 ? `${text.slice(0, 120)}…` : text;
}

/** 解析载荷为字段表；非法 JSON / 非对象返回 null（调用方判损坏并禁用恢复）。 */
export function parseConflictPayload(raw: string): Record<string, unknown> | null {
  try {
    const value: unknown = JSON.parse(raw);
    return value != null && typeof value === "object" && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}

const DIFF_SKIP_KEYS = new Set(["uuid", "updated_at", "version", "deleted_at", "is_deleted", "id"]);

/** 胜方 / 败方差异字段：跳过同步元字段与单侧缺键，两侧都有且 JSON 不等才算差异。 */
export function diffConflictFields(
  loser: Record<string, unknown>,
  winner: Record<string, unknown>,
): { key: string; before: unknown; after: unknown }[] {
  const keys = new Set([...Object.keys(loser), ...Object.keys(winner)]);
  const out: { key: string; before: unknown; after: unknown }[] = [];
  for (const key of keys) {
    if (DIFF_SKIP_KEYS.has(key)) continue;
    if (!(key in loser) || !(key in winner)) continue;
    if (JSON.stringify(loser[key]) === JSON.stringify(winner[key])) continue;
    out.push({ key, before: loser[key], after: winner[key] });
  }
  return out;
}

export function conflictSideLabel(side: string): string {
  return side === "local" ? "本端" : "他端";
}

export function conflictOutcomeText(loserSide: string): string {
  return loserSide === "local" ? "本端版本被他端覆盖" : "他端版本被本端保留丢弃";
}

export function conflictDecisionText(decision: string): string {
  return decision === "tie_version" ? "同毫秒按版本号裁决" : "按修改时间裁决";
}
