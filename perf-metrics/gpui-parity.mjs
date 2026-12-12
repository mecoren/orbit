#!/usr/bin/env node
/**
 * 跨壳能力一致性审计 —— Tauri 桌面壳 vs GPUI 桌面壳
 *
 * 为什么需要它：业务逻辑全量下沉 `orbit-core` 后，两个桌面壳各自只做数据装配。
 * 「某个能力只接了一个壳」不会让任何测试变红：GPUI 少一条 core API 调用，表现为
 * 某个按钮/页面静默缺失；多一条则可能绕过共享口径。Tauri 侧命令注册表（`lib.rs`
 * 的 `generate_handler!`）只说明 IPC 面，真正跨壳可比的是**命令体里调到的 core
 * API**——本脚本按 `xxx_api::fn` 归一化后取差集：
 *
 * - 双方都调 = 已对齐；
 * - 只在一侧出现 = 必须落进下方白名单并写明「为什么另一侧不需要」。
 *
 * 判据刻意只看「有没有这个 core 能力」，不查签名/返回结构：签名一致性由
 * `bridge-parity.mjs`（Tauri↔FRB）与各域契约测试守；GPUI 直接消费 core 类型，
 * 没有 IPC 序列化层。
 *
 * 扫描口径：只取代码行（去掉 `//` 注释），模块名必须形如 `business_api`;
 * GPUI 侧同时扫 `src/` 与 `examples/`（dev seed 能力在 example 里）。
 *
 * 退出码：0 = 无白名单外的单侧能力；1 = 发现未登记差异/白名单已过时；
 * 2 = 源文件缺失。
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const TAURI_COMMANDS = path.join(ROOT, "apps/desktop/src-tauri/src/commands");
const GPUI_DIRS = [
  path.join(ROOT, "apps/desktop-gpui/src"),
  path.join(ROOT, "apps/desktop-gpui/examples"),
];

/** 递归收集 .rs 文件（跳过 target）。 */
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

/** 扫描 `module_api::fn` 调用点（去注释，按能力归并首个调用位置）。 */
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
        // Windows 工作区是 CRLF：`$` 在 `\r` 前不成立，这里不锚定行尾。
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

/**
 * 允许「只在 Tauri 命令层」出现的 core API。
 *
 * 每条必须写清「GPUI 侧由什么覆盖」，禁止写「暂未接」——那等于承认功能缺失。
 */
const TAURI_ONLY = new Map([
  // —— 快照装配差异：GPUI 启动/刷新一次取全量快照，Tauri 前端按页/按需拉 ——
  ["business_api::business_count", "GPUI 侧栏计数由本地 ProjectUndone 聚合（N4）"],
  ["business_api::list_todo_tasks_page", "GPUI 全量快照 + 本地投影/虚拟窗（20k 门槛口径）"],
  ["business_api::list_todo_tasks_board", "GPUI 看板由快照 + kanban_group 本地分组"],
  ["business_api::get_todo_task_by_uuid", "GPUI 快照已含 uuid，冲突/导入路径直接查快照"],
  ["business_api::get_todo_project_by_uuid", "同上"],
  ["business_api::get_todo_project", "GPUI 快照含项目全字段"],
  ["business_api::get_todo_label", "GPUI 快照含标签全字段"],
  ["business_api::get_todo_task_label", "GPUI 快照含 task-label 关系"],
  ["business_api::get_todo_subtask", "GPUI 详情用 get_todo_task_detail 一次取全"],
  ["business_api::get_todo_reminder", "同上"],
  ["business_api::get_todo_comment", "同上"],
  ["business_api::get_todo_task_relation", "同上"],
  ["business_api::list_todo_subtasks", "同上（detail bundle 内联）"],
  ["business_api::list_todo_reminders", "同上（detail bundle 内联）"],
  ["business_api::list_todo_comments", "同上（detail bundle 内联）"],
  ["business_api::list_todo_task_relations", "同上（detail bundle 内联）"],
  // —— 壳层序列化 / 事件流：GPUI 直接消费 core 类型，无 IPC 层 ——
  ["cloud_sync_api::state_to_json", "Tauri 事件 payload 序列化；GPUI 直接读 SyncState"],
  ["cloud_sync_api::result_to_json", "同上"],
  ["cloud_sync_api::force_sync", "GPUI sync_now 直接驱动 SyncEngine（service.rs）"],
  ["changelog_api::changelog_versions", "GPUI 关于页直接读 models::changelog::data::ALL_VERSIONS"],
  ["oss_components_api::oss_components", "GPUI 关于页只列本壳直接依赖（about_data.rs，刻意非共享目录）"],
  ["todo_api::task_description_flags", "GPUI 列表行直接读快照字段，无批量标志位 IPC"],
  ["todo_api::recalc_task_percent_done", "core 的 subtask 写路径内部已重算；GPUI 无独立 UI 命令"],
  ["todo_api::update_todo_project_sort_order", "GPUI drop_project 逐项走 update_todo_project(sort_order)"],
  ["trash_api::trash_meta", "GPUI 只读保留档位（get_trash_retention_days）"],
  ["sync_conflict_api::count_conflicts", "GPUI 冲突页按列表本地计数（settings SyncConflicts）"],
  ["db_maintenance_api::db_maintenance_routine", "GPUI 设置页维护走 db_maintenance（含附件/日志/WAL）"],
  ["full_sync_backup_api::save_backup_prefs", "GPUI 走 core::full_sync_backup::save_prefs（service 封装）"],
  ["holiday_api::is_holiday_on", "GPUI 日历一次取全年 holiday_map，按日查表"],
  ["holiday_api::subscribe_holiday_progress", "Tauri 事件流专用；GPUI 取数在 service 内 await"],
  ["csv_import_api::import_limits", "GPUI 预览固定 50 行，硬上限由 core execute 校验"],
  ["asset_api::gc_local_attachments", "GPUI 走 db_maintenance（内联附件 GC）+ 云端未使用附件扫描"],
  ["dev_seed_api::seed_demo_data", "开发辅助命令；GPUI examples/seed.rs 以裸导入调用（非 api::fn 形态）"],
  ["dev_seed_api::clear_demo_data", "开发辅助命令；GPUI examples/seed 只负责播种，无清理入口"],
]);

/**
 * 允许「只在 GPUI 壳层」出现的 core API。
 *
 * 常见形态：GPUI 把多个 Tauri 命令的装配逻辑内置（备份预览/升级检查），
 * 或使用 core 的共享纯工具（时间格式、字节上限）而不经 IPC。
 */
const GPUI_ONLY = new Map([
  [
    "business_api::list_todo_tasks_with_description",
    "GPUI 首屏全量快照需 description 原文做内存搜索；Tauri 分页通道继续走 list_todo_tasks（裁剪 description）",
  ],
  ["business_api::find_todo_task_label", "GPUI 标签筛选按 (task,label) 查关系，Tauri 由前端传 id"],
  ["csv_import_api::check_import_bytes", "GPUI 本地文件选择后自校验字节上限"],
  ["digest_api::format_hhmm", "GPUI 摘要设置页就地格式化"],
  ["digest_api::parse_hhmm", "同上（输入解析）"],
  ["full_sync_backup_api::engine_config_from_record", "GPUI 备份/同步服务装配内部使用"],
  ["full_sync_backup_api::list_backups", "GPUI 备份页直接列本地备份（Tauri 走 full_sync_cmd 另一入口）"],
  ["full_sync_backup_api::peek_backup_preview_from_path", "GPUI 恢复前预览（Tauri 同能力在 full_sync_cmd）"],
  ["holiday_api::builtin_holidays", "GPUI 日历页内置节假日兜底"],
  ["holiday_api::holiday_fetch_year_max", "GPUI 节假日订阅上限提示"],
  ["ics_import_api::map_ics_rows", "GPUI ICS 导入落库映射（Tauri ICS 走 ics_export_cmd 对侧）"],
  ["project_review_api::review_due_day_index", "GPUI 回顾中心本地算到期日"],
  ["trash_api::get_trash_retention_days", "GPUI 回收站保留档位（Tauri trash_meta 的字段子集）"],
  ["update_api::check_latest_release", "GPUI 应用内更新检查（Tauri 走 updater 插件）"],
]);

const tauri = scan([TAURI_COMMANDS]);
const gpui = scan(GPUI_DIRS);
const tauriOnly = [...tauri.keys()].filter((key) => !gpui.has(key));
const gpuiOnly = [...gpui.keys()].filter((key) => !tauri.has(key));

const problems = [];

for (const key of tauriOnly) {
  if (!TAURI_ONLY.has(key)) {
    problems.push(`Tauri 独有且未登记：${key}（${tauri.get(key)}）`);
  }
}
for (const key of gpuiOnly) {
  if (!GPUI_ONLY.has(key)) {
    problems.push(`GPUI 独有且未登记：${key}（${gpui.get(key)}）`);
  }
}
for (const key of TAURI_ONLY.keys()) {
  if (gpui.has(key)) {
    problems.push(`TAURI_ONLY 白名单已过时（GPUI 已接入）：${key}`);
  } else if (!tauri.has(key)) {
    problems.push(`TAURI_ONLY 白名单已过时（Tauri 已无调用）：${key}`);
  }
}
for (const key of GPUI_ONLY.keys()) {
  if (tauri.has(key)) {
    problems.push(`GPUI_ONLY 白名单已过时（Tauri 已接入）：${key}`);
  } else if (!gpui.has(key)) {
    problems.push(`GPUI_ONLY 白名单已过时（GPUI 已无调用）：${key}`);
  }
}

const shared = [...tauri.keys()].filter((key) => gpui.has(key)).length;
console.log(
  `跨壳能力：两侧共 ${shared} 项；Tauri 独有 ${tauriOnly.length}（白名单 ${TAURI_ONLY.size}）` +
    `；GPUI 独有 ${gpuiOnly.length}（白名单 ${GPUI_ONLY.size}）`,
);

if (problems.length > 0) {
  for (const problem of problems) console.error(`::error::${problem}`);
  console.error(
    "\n修复：接上缺失能力，或在 perf-metrics/gpui-parity.mjs 白名单写明「另一侧由什么覆盖」。",
  );
  process.exit(1);
}
console.log("GPUI_PARITY_OK");
