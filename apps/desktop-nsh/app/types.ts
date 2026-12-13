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
  repeat_end_type?: number;
  repeat_end_param?: number;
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
  uuid?: string;
  task_id: number;
  remind_at: number;
  is_constant?: number;
  constant_interval_ms?: number;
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

/** 任务→提醒投影（列表角标只读；快照一次往返） */
export interface TaskRemindersProjection {
  task_id: number;
  reminders: { id: number; remind_at: number }[];
}

export interface Template {
  id: number;
  uuid: string;
  name: string;
  payload: string;
  sort_order: number;
  is_deleted: number;
}

export interface SavedFilter {
  id: number;
  uuid: string;
  name: string;
  conditions: string;
  sort_order: number;
  is_deleted: number;
}

export interface Attachment {
  link_id: number;
  link_uuid: string;
  hash: string;
  original_name: string;
  mime_type: string;
  size_bytes: number;
  is_local_cached: number;
}

export interface Snapshot {
  dataDir: string;
  tasks: Task[];
  projects: Project[];
  archivedProjects: Project[];
  labels: Label[];
  templates: Template[];
  savedFilters: SavedFilter[];
  taskLabels: TaskLabelProjection[];
  taskReminders: TaskRemindersProjection[];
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

// ── 统计（stats_api::aggregate 平铺结构）──
export interface StatsOverview {
  total: number;
  pending: number;
  done: number;
  done_last_7d: number;
  done_last_30d: number;
}

export interface HeatmapCell {
  date: string;
  count: number;
}

export interface HeatmapData {
  year: number;
  start_date: string;
  end_date: string;
  cells: HeatmapCell[];
}

export interface StreakData {
  current: number;
  best: number;
  done_today: boolean;
}

export interface ProjectDistRow {
  project_uuid?: string | null;
  project_title?: string | null;
  project_hex_color?: string | null;
  done_count: number;
  pending_count: number;
}

export interface PriorityDistRow {
  priority: number;
  done_count: number;
  pending_count: number;
}

export interface WeekdayDistRow {
  weekday: number;
  done_count: number;
}

export interface StatsAggregate {
  overview: StatsOverview;
  heatmap: HeatmapData;
  streak: StreakData;
  by_project: ProjectDistRow[];
  by_priority: PriorityDistRow[];
  by_weekday: WeekdayDistRow[];
  available_years: number[];
}

// ── 同步 / 备份 ──
export interface SyncConfigView {
  id: number;
  engine: "webdav" | "s3";
  endpoint: string;
  bucket: string;
  region: string;
  username: string;
  password_set: boolean;
  base_path: string;
  interval_minutes: number;
  auto_sync_enabled: boolean;
  sync_on_change: boolean;
  skip_tls_verify: boolean;
  timeout_seconds: number;
  session_token_set: boolean;
  last_synced_at?: number | null;
}

export interface SyncCryptoStatus {
  hasPassword: boolean;
  unlocked: boolean;
  version: string | null;
}

export interface SyncHistoryRow {
  id: number;
  sync_type: string;
  status: string;
  started_at: number;
  finished_at?: number | null;
  pulled_count: number;
  pushed_count: number;
  conflict_count?: number;
}

export interface BackupEntry {
  filename: string;
  file_path: string;
  file_size: number;
  modified_at: number;
}

export interface BackupPrefs {
  local_path?: string | null;
  keep_latest: boolean;
  cloud_backup_enabled: boolean;
  local_backup_enabled: boolean;
  schedule_type: string;
  schedule_time: string;
  schedule_minute: number;
  schedule_weekday: number;
  schedule_day_of_month: number;
  schedule_month: number;
  last_backup_at: number;
  next_backup_at: number;
}

export interface BackupPreview {
  manifest: {
    format_version: number;
    /** RFC3339 字符串（manifest 原始口径） */
    created_at: string;
    /** Unix 秒（展示用） */
    created_at_ts: number;
    app_version: string;
    device_id: string;
    device_name?: string | null;
    schema_version: number;
    table_counts: Record<string, number>;
  };
  sample_tasks: unknown[];
  task_stats: { total: number; alive: number; done: number; deleted: number };
  schema_mismatch: boolean;
  current_schema_version: number;
}

export interface NotificationRow {
  id: number;
  kind: string;
  task_id?: number | null;
  task_title: string;
  reminder_id?: number | null;
  payload: string;
  created_at: number;
}

export interface CsvImportPreview {
  preset: string;
  rows: { source_line: number; project_title?: string | null; input: { title?: string }; skip_reason?: string | null }[];
  stats: { success: number; skipped: number; failed: number; notes: string[] };
}

export interface CsvImportStatus {
  job_id: string;
  processed: number;
  total?: number | null;
  finished: boolean;
  cancelled: boolean;
  stats?: { success: number; skipped: number; failed: number; notes: string[] } | null;
  error?: string | null;
}

export interface DueReminderRow {
  id: number;
  task_id: number;
  title: string;
  remind_at: number;
  is_constant: number;
  constant_interval_ms: number;
}
