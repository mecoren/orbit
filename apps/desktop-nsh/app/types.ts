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
  repeat_after?: number;
  repeat_weekdays?: number;
  repeat_end_type?: number;
  repeat_end_param?: number;
  repeat_from_done?: number;
  repeat_month_mode?: number;
  repeat_nth_week?: number;
  percent_done?: number;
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
  review_interval_days?: number | null;
  review_last_at?: number | null;
  review_snooze_until?: number | null;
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
  /** true = 超过 200k 首屏任务上限被截断（core 键集分页）；正常小库为 false/缺省。 */
  tasksTruncated?: boolean;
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
    /** 全库口径（未完成且无项目 / 未完成且有截止；快照截断时仍准确） */
    inbox?: number;
    planned?: number;
  };
  todayZero: number;
}

export interface TrashList {
  items: Task[];
  retentionDays: number;
  lastPurgeMs?: number;
}

export interface TrashMeta {
  retentionDays: number;
  lastPurgeMs: number;
}

export interface CsvImportLimits {
  max_bytes: number;
  max_rows: number;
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
  planned: number;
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
  rows: {
    source_line: number;
    project_title?: string | null;
    labels?: string[];
    input: { title?: string; done?: number | null; due_date?: number | null };
    skip_reason?: string | null;
  }[];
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

// ── 关联 / 活动 / 冲突 / 云端备份 / 节假日 / 规划 / 回顾 / 摘要 ──
export interface TaskRelation {
  id: number;
  uuid: string;
  task_id: number;
  other_task_id: number;
  relation_type: string;
  is_deleted: number;
  created_at: number;
}

export interface ActivityRow {
  id: number;
  task_id?: number | null;
  task_title: string;
  action: string;
  detail: string;
  created_at: number;
}

export interface SyncConflict {
  id: number;
  table_name: string;
  record_uuid: string;
  record_title: string;
  decision: string;
  loser_side: string;
  winner_side: string;
  loser_payload: string;
  winner_payload: string;
  loser_updated_at: number;
  winner_updated_at: number;
  resolution: string;
  created_at: number;
  resolved_at: number;
}

export interface CloudBackupEntry {
  name: string;
  cloud_path: string;
  size_bytes: number;
  modified_at: number;
}

export interface HolidayInfo {
  date: string;
  year: number;
  is_holiday: boolean;
  name: string;
}

export interface HolidayMeta {
  last_update_ms: number;
  last_attempt_ms: number;
  failure_count: number;
  auto_enabled: boolean;
}

/** 范围补写汇总（对齐 core `HolidayRangeSummary`）。 */
export interface HolidayRangeSummary {
  ok: number;
  failed: number;
  empty: number;
  cancelled: boolean;
}

/** 单年补写结果（对齐 core `HolidayYearOutcome`：row_count=0 表示线上无数据）。 */
export interface HolidayYearOutcome {
  meta: HolidayMeta;
  row_count: number;
}

/** 范围补写进度事件（serde 内部标签 `phase`）。 */
export type HolidayProgress =
  | { phase: "starting"; total: number }
  | {
      phase: "year";
      year: number;
      done: number;
      total: number;
      ok: boolean;
      empty: boolean;
    }
  | { phase: "done"; ok: number; failed: number; cancelled: boolean }
  | { phase: "error"; message: string };

/** `holiday.progress` 轮询快照：最新一帧事件 + 本轮失败年份累积。 */
export interface HolidayProgressSnapshot {
  seq: number;
  running: boolean;
  progress: HolidayProgress | null;
  failedYears: number[];
}

export interface DayPlanPrefs {
  work_start_minute: number;
  work_end_minute: number;
  lunch_start_minute: number;
  lunch_end_minute: number;
  granularity_minutes: number;
  default_task_minutes: number;
  include_overdue: boolean;
}

export interface PlanSlot {
  task_id: number;
  title: string;
  start_ms: number;
  end_ms: number;
  duration_minutes: number;
  reason: string;
}

export interface UnscheduledTask {
  task_id: number;
  title: string;
  reason: string;
}

export interface DayPlan {
  slots: PlanSlot[];
  unscheduled: UnscheduledTask[];
  capacity_minutes: number;
  load_minutes: number;
  overloaded: boolean;
  day_start_ms: number;
}

export interface ProjectReviewStatus {
  project: Project;
  due_day_index: number;
  overdue_days: number;
  open_task_count: number;
}

export interface DigestPrefs {
  enabled: boolean;
  hour: number;
  minute: number;
}

export interface DigestSummary {
  due_today: number;
  overdue: number;
  done_today: number;
  body?: string;
}

export interface TableRowCount {
  table: string;
  rows: number;
}

export interface DiagnosticsSnapshot {
  db_size_bytes: number;
  table_rows: TableRowCount[];
  tombstone_rows: number;
  attachment_cache_bytes: number;
  attachment_cache_files: number;
}

export interface DbMaintenanceResult {
  wal_bytes_after_checkpoint: number;
  attachments_cleaned: number;
  log_rows_pruned: number;
  freelist_before: number;
  freelist_after: number;
  pages_reclaimed: number;
}

export interface UnusedAttachment {
  hash: string;
  original_name: string;
  mime_type: string;
  size_bytes: number;
  is_uploaded: number;
  is_local_cached: number;
  created_at: number;
}

export interface TaskFlags {
  attachments: { task_id: number }[];
  openSubtasks: { task_id: number }[];
  dependencies: { task_id: number; relation_count: number }[];
  described: { task_id: number }[];
}

export interface CloudUnusedAttachment {
  hash: string;
  cipher_bytes: number;
  last_modified: number;
  kind: string;
  original_name: string;
  size_bytes: number;
  is_local_cached: number;
  is_uploaded: number;
}

export interface CloudUnusedScanResult {
  items: CloudUnusedAttachment[];
  epoch: number;
  min_age_secs: number;
}

export interface CloudUnusedDeleteResult {
  deleted_assets: number;
  deleted_objects: number;
  skipped_referenced: number;
  local_rows_cleaned: number;
  stale_manifest: boolean;
  errors: string[];
}

export interface OrphanChunkGcResult {
  deleted_buckets: number;
  errors: string[];
}

export interface ChangelogEntry {
  category: "feature" | "fix" | "refactor" | "chore" | string;
  description: string;
}

export interface ChangelogVersion {
  version: string;
  date: string;
  summary: string;
  changes: ChangelogEntry[];
}
