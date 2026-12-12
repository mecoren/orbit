// 与 orbit-core 的 JSON 形状逐字镜像（serde 默认命名：snake_case）。

export interface Task {
  id: number;
  title: string;
  description?: string | null;
  project_id?: number | null;
  priority: number;
  status: string;
  done: number;
  done_at?: number | null;
  due_date?: number | null;
  start_date?: number | null;
  repeat_mode: number;
  percent_done: number;
  position: number;
  is_favorite: number;
  my_day_date?: number | null;
  duration_minutes?: number | null;
  created_at: number;
  updated_at: number;
  deleted_at?: number | null;
}

export interface Project {
  id: number;
  uuid: string;
  title: string;
  description?: string | null;
  hex_color: string;
  sort_order: number;
  parent_uuid?: string | null;
  is_archived: number;
  is_deleted: number;
}

export interface Label {
  id: number;
  uuid: string;
  title: string;
  hex_color: string;
}

export interface Subtask {
  id: number;
  uuid: string;
  task_id: number;
  title: string;
  done: number;
  done_at?: number | null;
  position: number;
  parent_uuid?: string | null;
}

export interface Comment {
  id: number;
  uuid: string;
  task_id: number;
  content: string;
  created_at: number;
}

export interface Reminder {
  id: number;
  task_id: number;
  remind_at: number;
}

export interface TaskLabelRow extends Label {
  task_label_id: number;
}

export interface TaskDetail extends Task {
  subtasks: Subtask[];
  labels: TaskLabelRow[];
  comments: Comment[];
  relations: unknown[];
  reminders: Reminder[];
}

export interface TaskLabelProjection {
  task_id: number;
  labels: Label[];
}

export interface Snapshot {
  dataDir: string;
  tasks: Task[];
  projects: Project[];
  archivedProjects: Project[];
  labels: Label[];
  templates: unknown[];
  savedFilters: unknown[];
  taskLabels: TaskLabelProjection[];
  taskReminders: unknown[];
  counts: {
    all: number;
    undone: number;
    done: number;
    today: number;
    week: number;
    favorite: number;
    myDay: number;
  };
  todayZero: number;
}

export interface TrashList {
  items: Task[];
  retentionDays: number;
}

export interface TaskSummary {
  all: number;
  undone: number;
  done: number;
  today: number;
  week: number;
  favorite: number;
  myDay: number;
  inbox: number;
}
