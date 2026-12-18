// 备份预览展示纯函数（对齐 Tauri backup-preview-body.tsx 的标签/排序/样例提取）。

/** 备份表名 → 中文标签（11 张业务表全集，未知表回落原名） */
export const BACKUP_TABLE_LABELS: Record<string, string> = {
  todo_projects: "项目",
  todo_tasks: "任务",
  todo_subtasks: "子任务",
  todo_labels: "标签",
  todo_task_labels: "标签关联",
  todo_comments: "评论",
  todo_task_relations: "任务关联",
  todo_reminders: "提醒",
  todo_task_attachments: "附件",
  todo_saved_filters: "筛选器",
  todo_templates: "模板",
};

const BACKUP_TABLE_ORDER = [
  "todo_tasks",
  "todo_projects",
  "todo_subtasks",
  "todo_labels",
  "todo_task_labels",
  "todo_comments",
  "todo_task_relations",
  "todo_reminders",
  "todo_task_attachments",
  "todo_saved_filters",
  "todo_templates",
];

/** 有序计数行：只收录条数 > 0 的表（空表不占位），已知表按固定顺序，未知表追加在后。 */
export function orderedTableCounts(counts: Record<string, number>): [string, number][] {
  const entries = Object.entries(counts).filter(([, n]) => n > 0);
  const rank = (table: string) => {
    const index = BACKUP_TABLE_ORDER.indexOf(table);
    return index === -1 ? BACKUP_TABLE_ORDER.length : index;
  };
  return entries.sort(([a], [b]) => rank(a) - rank(b));
}

/** 样例任务（最多 10 条）→ 标题列表；无标题跳过。 */
export function sampleTaskTitles(samples: unknown[]): string[] {
  const out: string[] = [];
  for (const row of samples.slice(0, 10)) {
    if (row != null && typeof row === "object") {
      const title = (row as Record<string, unknown>).title;
      if (typeof title === "string" && title.trim() !== "") out.push(title);
    }
  }
  return out;
}
