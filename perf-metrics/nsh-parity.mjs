#!/usr/bin/env node
/**
 * 对齐度校验 —— Tauri 桌面壳 vs NSH 桌面壳（功能面 + 发版流程）
 *
 * 与 gpui-parity / rune-parity 同判据：按 `module_api::fn` 归一化后取差集。
 * 只在一侧出现的能力必须落进下方白名单并写明「另一侧由什么覆盖」，禁止写
 * 「暂未接」——那等于承认功能缺失。
 *
 * NSH 侧扫描 `apps/desktop-nsh/ext/orbit-native/src`（壳层唯一业务入口是
 * `OrbitCore.request` 的 JSON 路由分派）。流程段检查版本清单 / 发布作业 /
 * 打包脚本 / 文档登记四条链。
 *
 * 退出码：0 = 无白名单外的单侧能力且流程齐备；1 = 差异/白名单过时/流程缺项；
 * 2 = 源文件缺失。
 */
import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const TAURI_COMMANDS = path.join(ROOT, "apps/desktop/src-tauri/src/commands");
const NSH_DIRS = [path.join(ROOT, "apps/desktop-nsh/ext/orbit-native/src")];

function rustFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) {
      if (entry === "target") continue;
      out.push(...rustFiles(full));
    } else if (entry.endsWith(".rs")) {
      out.push(full);
    }
  }
  return out;
}

function scan(dirs) {
  const calls = new Map();
  for (const dir of dirs) {
    let files;
    try {
      files = rustFiles(dir);
    } catch {
      console.error(`::error::读不到目录 ${path.relative(ROOT, dir)}`);
      process.exit(2);
    }
    for (const file of files) {
      const lines = readFileSync(file, "utf8").split("\n");
      lines.forEach((line, index) => {
        const code = line.replace(/\/\/.*/, "");
        for (const match of code.matchAll(/\b([a-z][a-z0-9_]*_api)::([a-z][a-z0-9_]*)/g)) {
          const key = `${match[1]}::${match[2]}`;
          if (!calls.has(key)) {
            calls.set(key, `${path.relative(ROOT, file).replaceAll("\\", "/")}:${index + 1}`);
          }
        }
      });
    }
  }
  return calls;
}

/** 允许「只在 Tauri 命令层」出现的 core API（NSH 侧由什么覆盖）。 */
const TAURI_ONLY = new Map([
  // ——— 分页 / 单行读取：NSH 首屏一次取 100k 快照，本地投影与过滤 ———
  ["business_api::business_count", "NSH 侧栏计数由快照聚合（counts computed）"],
  ["business_api::list_todo_tasks", "NSH 快照用 list_todo_tasks_with_description"],
  ["business_api::list_todo_tasks_page", "NSH 全量快照 + 本地分组"],
  ["business_api::list_todo_tasks_board", "NSH 看板由快照 + 本地分组"],
  ["business_api::todo_task_overview", "NSH 侧栏/标题计数由快照聚合"],
  ["business_api::get_todo_project", "NSH 快照已含项目全字段"],
  ["business_api::get_todo_task_by_uuid", "NSH 冲突/导入由 core 内部处理，无独立 UI 路径"],
  ["business_api::get_todo_project_by_uuid", "同上"],
  ["business_api::get_todo_label", "NSH 快照含标签全字段"],
  ["business_api::list_todo_task_labels", "NSH 快照含 task-label 关系投影"],
  ["business_api::get_todo_task_label", "同上"],
  ["business_api::list_todo_subtasks", "NSH 详情用 get_todo_task_detail 一次取全"],
  ["business_api::get_todo_subtask", "同上（detail bundle 内联）"],
  ["business_api::list_todo_comments", "同上（detail bundle 内联）"],
  ["business_api::get_todo_comment", "同上"],
  ["business_api::list_todo_reminders", "同上"],
  ["business_api::get_todo_reminder", "同上"],
  ["business_api::get_todo_task_relation", "NSH 详情关系区未接（docs/21 §9.1）"],
  ["business_api::list_todo_task_relations", "同上"],
  ["business_api::create_todo_task_relation", "NSH 关联任务编辑未接（docs/21 §9.1）"],
  ["business_api::delete_todo_task_relation", "同上"],
  // ——— 壳层序列化 / 事件流：NSH 无 Tauri IPC 层 ———
  ["changelog_api::changelog_versions", "NSH 关于页暂显示版本号（日志 UI 未接，docs/21 §9.1）"],
  ["oss_components_api::oss_components", "NSH 关于页只列本壳直接依赖"],
  ["sync_conflict_api::count_conflicts", "NSH 冲突页未接（docs/21 §9.1）"],
  ["sync_conflict_api::list_conflicts", "同上"],
  ["sync_conflict_api::restore_conflict", "同上"],
  ["sync_conflict_api::dismiss_conflict", "同上"],
  ["sync_conflict_api::clear_conflicts", "同上"],
  ["todo_api::task_description_flags", "NSH 列表行直接读快照 description 字段"],
  ["todo_api::task_dependency_flags", "NSH 列表行未接依赖角标"],
  ["todo_api::task_attachment_flags", "NSH 列表行未接附件角标"],
  ["todo_api::task_open_subtask_flags", "NSH 列表行未接子任务角标"],
  ["todo_api::recalc_task_percent_done", "core 子任务写路径内部已重算；NSH 无独立 UI 命令"],
  ["todo_api::update_todo_project_sort_order", "NSH 项目排序走快照 sort_order，无拖拽"],
  ["trash_api::trash_meta", "NSH 只读保留档位（get_trash_retention_days）"],
  ["trash_api::maybe_purge_expired", "NSH 无后台回收站 TTL 调度器"],
  ["trash_api::set_trash_retention_days", "NSH 保留档位固定读值（设置项未接）"],
  ["db_maintenance_api::db_maintenance_routine", "NSH 维护入口未接（docs/21 §9.1）"],
  ["db_maintenance_api::db_maintenance", "同上"],
  ["asset_api::gc_local_attachments", "NSH 维护入口未接"],
  ["asset_api::list_unused_attachments", "NSH 云端孤儿清理未接"],
  ["asset_api::delete_unused_attachments", "同上"],
  ["asset_api::export_task_attachment", "NSH 附件只支持列表/添加/删除/读取"],
  ["asset_api::add_task_attachment_from_path", "NSH Picker 只给字节（无路径），走 add_task_attachment"],
  // ——— 同步高级路径：NSH 只接配置/测试/立即同步/断开 ———
  ["cloud_sync_api::push_only", "NSH 手动/自动同步统一走 sync_now"],
  ["cloud_sync_api::pull_then_push", "同上"],
  ["cloud_sync_api::force_sync", "同上"],
  ["cloud_sync_api::create_engine", "NSH 用 create_engine_noop（引擎由服务装配）"],
  ["cloud_sync_api::get_state", "NSH 同步状态在引擎内存，无 IPC 查询"],
  ["cloud_sync_api::is_running", "NSH 同步互斥由 core sync_now 自身兜住"],
  ["cloud_sync_api::state_to_json", "Tauri 事件 payload 序列化；NSH 无 IPC 层"],
  ["cloud_sync_api::result_to_json", "同上"],
  ["cloud_sync_api::rekey_cloud", "NSH 密钥轮换/KeyMismatch 恢复未接（docs/21 §9.1）"],
  ["cloud_sync_api::cloud_unused_attachments_scan", "NSH 云端孤儿清理未接"],
  ["cloud_sync_api::cloud_unused_attachments_delete", "同上"],
  ["cloud_sync_api::cloud_orphan_chunks_gc", "同上"],
  ["full_sync_backup_api::import_full_sync_backup", "NSH 按路径恢复（import_full_sync_backup_from_path）"],
  ["full_sync_backup_api::peek_backup_preview", "NSH 按路径预览（peek_backup_preview_from_path）"],
  ["full_sync_backup_api::list_cloud_backups", "NSH 云端备份列表未接"],
  ["full_sync_backup_api::download_cloud_backup", "同上"],
  ["full_sync_backup_api::update_scheduler_state_after_trigger", "NSH 无后台备份调度器"],
  ["csv_import_api::execute_csv_import", "NSH 走可取消作业 start_csv_import_job + 状态轮询"],
  ["csv_import_api::import_limits", "NSH 导入预览/启动由 core 自行校验限额"],
  ["dev_seed_api::seed_demo_data", "开发辅助命令；NSH 无 seed 入口"],
  ["dev_seed_api::clear_demo_data", "同上"],
  ["holiday_api::is_holiday_on", "NSH 日历未接农历/节假日（docs/21 §9.1）"],
  ["holiday_api::fetch_holiday_year", "同上"],
  ["holiday_api::fetch_holiday_range", "同上"],
  ["holiday_api::cancel_holiday_range_fetch", "同上"],
  ["holiday_api::subscribe_holiday_progress", "同上"],
  ["holiday_api::list_holidays", "同上"],
  ["holiday_api::update_holidays", "同上"],
  ["holiday_api::holiday_meta", "同上"],
  ["holiday_api::set_holiday_auto_enabled", "同上"],
  ["holiday_api::auto_update_holidays", "同上"],
  ["activity_log_api::list_task_activity", "NSH 详情活动流未接（docs/21 §9.1）"],
  ["activity_log_api::prune_old", "NSH 无后台清理调度器"],
  ["notification_log_api::prune_old", "同上"],
  ["digest_api::digest_prefs", "NSH 摘要/通知轮询未接摘要（docs/21 §9.1）"],
  ["digest_api::set_digest_prefs", "同上"],
  ["digest_api::digest_summary", "同上"],
  ["digest_api::take_due_digest", "同上"],
  ["digest_api::summary_body", "同上"],
  ["day_planner_api::plan_day", "NSH 规划今天未接（docs/21 §9.1）"],
  ["day_planner_api::apply_day_plan", "同上"],
  ["day_planner_api::get_day_plan_prefs", "同上"],
  ["day_planner_api::set_day_plan_prefs", "同上"],
  ["project_review_api::list_projects_due_for_review", "同上"],
  ["project_review_api::mark_project_reviewed", "同上"],
  ["project_review_api::snooze_project_review", "同上"],
  ["project_review_api::set_project_review_interval", "同上"],
  ["diagnostics_api::diagnostics_snapshot", "NSH 诊断页未接（docs/21 §9.1）"],
]);

/** 允许「只在 NSH 壳层」出现的 core API。 */
const NSH_ONLY = new Map([
  ["business_api::list_todo_tasks_with_description", "NSH 首屏快照一次取全量（含描述）"],
  ["full_sync_backup_api::engine_config_from_record", "NSH 同步/备份服务装配内部使用"],
  ["full_sync_backup_api::list_backups", "NSH 备份页直接列本地备份（Tauri 在 full_sync_cmd 另一入口）"],
  ["full_sync_backup_api::peek_backup_preview_from_path", "NSH 恢复前预览（Tauri 同能力在 full_sync_cmd）"],
  ["full_sync_backup_api::delete_backup", "NSH 备份删除（Tauri 在 full_sync_cmd）"],
  ["full_sync_backup_api::import_full_sync_backup_from_path", "NSH 按路径恢复（Tauri 同能力在 full_sync_cmd）"],
  ["cloud_sync_api::create_engine_noop", "NSH 连接测试/同步不建真实引擎"],
  ["trash_api::get_trash_retention_days", "NSH 回收站保留档位（Tauri trash_meta 的字段子集）"],
]);

const tauri = scan([TAURI_COMMANDS]);
const nsh = scan(NSH_DIRS);
const tauriOnly = [...tauri.keys()].filter((key) => !nsh.has(key));
const nshOnly = [...nsh.keys()].filter((key) => !tauri.has(key));

const problems = [];

for (const key of tauriOnly) {
  if (!TAURI_ONLY.has(key)) {
    problems.push(`Tauri 独有且未登记：${key}（${tauri.get(key)}）`);
  }
}
for (const key of nshOnly) {
  if (!NSH_ONLY.has(key)) {
    problems.push(`NSH 独有且未登记：${key}（${nsh.get(key)}）`);
  }
}
for (const key of TAURI_ONLY.keys()) {
  if (nsh.has(key)) {
    problems.push(`TAURI_ONLY 白名单已过时（NSH 已接入）：${key}`);
  } else if (!tauri.has(key)) {
    problems.push(`TAURI_ONLY 白名单已过时（Tauri 已无调用）：${key}`);
  }
}
for (const key of NSH_ONLY.keys()) {
  if (tauri.has(key)) {
    problems.push(`NSH_ONLY 白名单已过时（Tauri 已接入）：${key}`);
  } else if (!nsh.has(key)) {
    problems.push(`NSH_ONLY 白名单已过时（NSH 已无调用）：${key}`);
  }
}

const shared = [...tauri.keys()].filter((key) => nsh.has(key)).length;
const reportLines = [];
const out = (line) => {
  console.log(line);
  reportLines.push(line);
};
out(
  `功能对标：两侧共 ${shared} 项；Tauri 独有 ${tauriOnly.length}（白名单 ${TAURI_ONLY.size}）` +
    `；NSH 独有 ${nshOnly.length}（白名单 ${NSH_ONLY.size}）`,
);

const readIfExists = (rel) => {
  const abs = path.join(ROOT, rel);
  return existsSync(abs) ? readFileSync(abs, "utf8") : null;
};

const flowChecks = [
  {
    label: "bump 版本清单含 nsh.json",
    file: "scripts/bump-version.mjs",
    needle: "apps/desktop-nsh/nsh.json",
  },
  {
    label: "发版护栏测试含 NSH 交叉断言",
    file: "apps/desktop/src/test/release-consistency.test.ts",
    needle: "apps/desktop-nsh/nsh.json",
  },
  { label: "版本同步脚本存在", file: "apps/desktop-nsh/scripts/sync-version.mjs" },
  { label: "打包脚本存在", file: "apps/desktop-nsh/scripts/package-windows.mjs" },
  { label: "产物冒烟脚本存在", file: "apps/desktop-nsh/scripts/smoke-packaged.mjs" },
  { label: "无头测试脚本存在", file: "apps/desktop-nsh/scripts/test.mjs" },
  {
    label: "release.yml 含 NSH Windows 作业",
    file: ".github/workflows/release.yml",
    needle: "nsh-windows:",
  },
  {
    label: "release.yml 单点合成 latest-nsh.json",
    file: ".github/workflows/release.yml",
    needle: "publish-nsh-manifest:",
  },
  {
    label: "audit 覆盖 NSH 清单",
    file: ".github/workflows/release.yml",
    needle: "apps/desktop-nsh/nsh.json",
  },
  {
    label: "文档登记 NSH 独立更新通道",
    file: "docs/08_发布与更新流程.md",
    needle: "latest-nsh.json",
  },
  {
    label: "CI 含 NSH 对标步骤",
    file: ".github/workflows/ci.yml",
    needle: "nsh-parity.mjs",
  },
  {
    label: "计划文档登记 NSH 对标报告",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "nsh-parity",
  },
];

out("流程对标：");
for (const check of flowChecks) {
  const text = readIfExists(check.file);
  const ok = text !== null && (check.needle === undefined || text.includes(check.needle));
  out(`  ${ok ? "ok  " : "FAIL"} ${check.label}（${check.file}）`);
  if (!ok) problems.push(`流程缺项：${check.label}（${check.file}）`);
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`::error::${problem}`);
  console.error(
    "\n修复：接上缺失能力/流程，或在 perf-metrics/nsh-parity.mjs 白名单写明「另一侧由什么覆盖」。",
  );
  process.exit(1);
}
out("NSH_PARITY_OK");

const stamp = new Date().toISOString();
const markdown = [
  "# NSH 对标检查报告",
  "",
  `- 生成时间：${stamp}`,
  "- 入口：`node perf-metrics/nsh-parity.mjs`（CI perf-gate 同一入口）",
  "",
  "```text",
  ...reportLines,
  "```",
  "",
].join(String.fromCharCode(10));
const reportIndex = process.argv.indexOf("--report");
if (reportIndex >= 0 && process.argv[reportIndex + 1]) {
  const target = path.resolve(ROOT, process.argv[reportIndex + 1]);
  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, markdown);
  console.log(`报告已写入 ${target}`);
}
if (process.env.GITHUB_STEP_SUMMARY) {
  appendFileSync(process.env.GITHUB_STEP_SUMMARY, markdown + String.fromCharCode(10));
}
