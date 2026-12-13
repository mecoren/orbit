#!/usr/bin/env node
/**
 * 对齐度校验 —— Tauri 桌面壳 vs Rune 桌面壳（功能面 + 发版流程）
 *
 * 为什么需要它：业务逻辑全量下沉 `orbit-core` 后，两个桌面壳各自只做数据装配。
 * 「某个能力只接了一个壳」不会让任何测试变红：Rune 少一条 core API 调用，表现为
 * 某个按钮/页面静默缺失；多一条则可能绕过共享口径。与 `gpui-parity.mjs` 同判据，
 * 按 `xxx_api::fn` 归一化后取差集：
 *
 * - 双方都调 = 已对齐；
 * - 只在一侧出现 = 必须落进下方白名单并写明「为什么另一侧不需要」。
 *
 * 本脚本另跑第二段「流程对齐」（用户 2026-12-12 要求建立对标检查机制）：
 * 版本清单 / release 作业 / 安装包脚本 / 文档登记四条链是否齐备。两段共用退出码，
 * 输出即对标报告（CI perf-gate 与本地同一入口）。
 *
 * 扫描口径：只取代码行（去掉 `//` 注释），模块名必须形如 `business_api`；
 * Rune 侧扫 `src/`（开发工具若有 `examples/` 一并扫）。
 *
 * 退出码：0 = 无白名单外的单侧能力且流程齐备；1 = 发现差异/白名单过时/流程缺项；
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
const RUNE_DIRS = [path.join(ROOT, "apps/desktop-rune/src")];
if (existsSync(path.join(ROOT, "apps/desktop-rune/examples"))) {
  RUNE_DIRS.push(path.join(ROOT, "apps/desktop-rune/examples"));
}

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
 * 每条必须写清「Rune 侧由什么覆盖」，禁止写「暂未接」——那等于承认功能缺失。
 */
const TAURI_ONLY = new Map([
  // —— 快照装配差异：Rune 启动/刷新一次取全量快照，Tauri 前端按页/按需拉 ——
  ["business_api::business_count", "Rune 侧栏计数由快照聚合（project_undone + 计数缓存）"],
  ["business_api::list_todo_tasks_page", "Rune 全量快照 + 本地投影/虚拟窗（20k/50k 门槛）"],
  ["business_api::list_todo_tasks_board", "Rune 看板由快照 + 本地分组"],
  ["business_api::get_todo_task", "Rune 快照已含任务全字段"],
  ["business_api::get_todo_project", "Rune 快照已含项目全字段"],
  ["business_api::get_todo_task_by_uuid", "Rune 快照已含 uuid，冲突/导入路径直接查快照"],
  ["business_api::get_todo_project_by_uuid", "同上"],
  ["business_api::get_todo_label", "Rune 快照含标签全字段"],
  ["business_api::list_todo_task_labels", "Rune 快照含 task-label 关系"],
  ["business_api::get_todo_task_label", "同上"],
  ["business_api::list_todo_subtasks", "Rune 详情用 get_todo_task_detail 一次取全"],
  ["business_api::get_todo_subtask", "同上（detail bundle 内联）"],
  ["business_api::list_todo_comments", "同上（detail bundle 内联）"],
  ["business_api::get_todo_comment", "同上"],
  ["business_api::list_todo_reminders", "同上"],
  ["business_api::get_todo_reminder", "同上"],
  ["business_api::get_todo_task_relation", "同上"],
  // —— 壳层序列化 / 事件流：Rune 直接消费 core 类型，无 IPC 层 ——
  ["changelog_api::changelog_versions", "Rune 关于页直接读 models::changelog::all()"],
  ["oss_components_api::oss_components", "Rune 关于页只列本壳直接依赖（OSS_COMPONENTS 常量）"],
  ["sync_conflict_api::count_conflicts", "Rune 冲突页按列表本地计数"],
  ["todo_api::task_description_flags", "Rune 列表行直接读快照 has_description"],
  ["todo_api::recalc_task_percent_done", "core 子任务写路径内部已重算；Rune 无独立 UI 命令"],
  ["todo_api::update_todo_project_sort_order", "Rune 走 update_project_layout（update_todo_project 带 sort_order）批量落位"],
  ["trash_api::trash_meta", "Rune 只读保留档位（get_trash_retention_days）"],
  ["db_maintenance_api::db_maintenance_routine", "Rune 走 db_maintenance（含附件/日志/WAL）"],
  ["asset_api::gc_local_attachments", "Rune 走 db_maintenance（内联本地附件 GC）"],
  ["asset_api::list_unused_attachments", "Rune 用 cloud_unused_attachments_scan（云端孤儿）"],
  ["asset_api::delete_unused_attachments", "Rune 用 cloud_unused_attachments_delete（云端孤儿）"],
  ["full_sync_backup_api::save_backup_prefs", "Rune 走 full_sync_backup::save_prefs（service 封装）"],
  ["cloud_sync_api::push_only", "Rune 手动/自动/启动同步统一走 sync_now"],
  ["cloud_sync_api::pull_then_push", "同上"],
  ["cloud_sync_api::force_sync", "同上"],
  ["cloud_sync_api::get_state", "Rune 同步状态在 State 内（进度/取消/结果），无 IPC 查询"],
  ["cloud_sync_api::state_to_json", "Tauri 事件 payload 序列化；Rune 无 IPC 层"],
  ["cloud_sync_api::result_to_json", "同上"],
  ["csv_import_api::import_limits", "Rune 本地文件选择后 check_import_bytes 自校验"],
  ["csv_import_api::start_csv_import_job", "Rune 同步导入（service::import_csv，UI busy 态）"],
  ["csv_import_api::csv_import_job_status", "同上（无作业表）"],
  ["csv_import_api::csv_import_job_cancel", "同上"],
  ["csv_import_api::csv_import_job_drop", "同上"],
  ["dev_seed_api::seed_demo_data", "开发辅助命令；Rune 无 seed example"],
  ["dev_seed_api::clear_demo_data", "同上"],
  ["holiday_api::is_holiday_on", "Rune 日历一次取全年 holiday_map，按日查表"],
  ["holiday_api::fetch_holiday_year", "Rune 用 fetch_holiday_range（三年预取含单年）"],
  ["holiday_api::cancel_holiday_range_fetch", "Rune 更新走一次 await + busy 遮罩，无独立取消入口（core 通道保留）"],
  ["holiday_api::subscribe_holiday_progress", "Tauri 事件流专用；Rune 取数在 service 内 await"],
  // —— 双壳 UI 偏好镜像：Tauri localStorage ↔ GPUI settings.json（Rune 不参与）——
  ["ui_preferences_api::read", "Rune 偏好全量在自身 settings.json；镜像口径仅 Tauri↔GPUI（ui-entry-parity 校验 20 键同集）"],
  ["ui_preferences_api::merge", "同上（GPUI 直连 core 读写，Rune 无 localStorage 载体）"],
]);

/**
 * 允许「只在 Rune 壳层」出现的 core API。
 *
 * 常见形态：Rune 把多个 Tauri 命令的装配逻辑内置（全量快照/详情包/备份预览），
 * 或使用 core 的共享纯工具而不经 IPC。
 */
const RUNE_ONLY = new Map([
  ["business_api::find_todo_task_label", "Rune 标签筛选按 (task,label) 查关系，Tauri 由前端传 id"],
  ["full_sync_backup_api::engine_config_from_record", "Rune 同步/备份服务装配内部使用"],
  ["full_sync_backup_api::list_backups", "Rune 备份页直接列本地备份（Tauri 走 full_sync_cmd 另一入口）"],
  ["full_sync_backup_api::peek_backup_preview_from_path", "Rune 恢复前预览（Tauri 同能力在 full_sync_cmd）"],
  ["full_sync_backup_api::delete_backup", "Rune 备份删除（Tauri 在 full_sync_cmd）"],
  ["ics_import_api::map_ics_rows", "Rune ICS 导入落库映射（Tauri 走 ics_export_cmd 对侧）"],
  ["trash_api::get_trash_retention_days", "Rune 回收站保留档位（Tauri trash_meta 的字段子集）"],
  ["csv_import_api::check_import_bytes", "Rune 本地文件选择后自校验字节上限"],
]);

const tauri = scan([TAURI_COMMANDS]);
const rune = scan(RUNE_DIRS);
const tauriOnly = [...tauri.keys()].filter((key) => !rune.has(key));
const runeOnly = [...rune.keys()].filter((key) => !tauri.has(key));

const problems = [];

for (const key of tauriOnly) {
  if (!TAURI_ONLY.has(key)) {
    problems.push(`Tauri 独有且未登记：${key}（${tauri.get(key)}）`);
  }
}
for (const key of runeOnly) {
  if (!RUNE_ONLY.has(key)) {
    problems.push(`Rune 独有且未登记：${key}（${rune.get(key)}）`);
  }
}
for (const key of TAURI_ONLY.keys()) {
  if (rune.has(key)) {
    problems.push(`TAURI_ONLY 白名单已过时（Rune 已接入）：${key}`);
  } else if (!tauri.has(key)) {
    problems.push(`TAURI_ONLY 白名单已过时（Tauri 已无调用）：${key}`);
  }
}
for (const key of RUNE_ONLY.keys()) {
  if (tauri.has(key)) {
    problems.push(`RUNE_ONLY 白名单已过时（Tauri 已接入）：${key}`);
  } else if (!rune.has(key)) {
    problems.push(`RUNE_ONLY 白名单已过时（Rune 已无调用）：${key}`);
  }
}

const shared = [...tauri.keys()].filter((key) => rune.has(key)).length;
const reportLines = [];
const out = (line) => {
  console.log(line);
  reportLines.push(line);
};
out(
  `功能对标：两侧共 ${shared} 项；Tauri 独有 ${tauriOnly.length}（白名单 ${TAURI_ONLY.size}）` +
    `；Rune 独有 ${runeOnly.length}（白名单 ${RUNE_ONLY.size}）`,
);

// ── 流程对标：版本清单 / 发布作业 / 安装包 / 文档登记 ────────────────────────

const readIfExists = (rel) => {
  const abs = path.join(ROOT, rel);
  return existsSync(abs) ? readFileSync(abs, "utf8") : null;
};

const flowChecks = [
  {
    label: "bump 版本清单含 Rune Cargo.toml",
    file: "scripts/bump-version.mjs",
    needle: "apps/desktop-rune/Cargo.toml",
  },
  {
    label: "bump lock 清单含 Rune Cargo.lock",
    file: "scripts/bump-version.mjs",
    needle: "apps/desktop-rune/Cargo.lock",
  },
  {
    label: "发版护栏测试含 Rune 交叉断言",
    file: "apps/desktop/src/test/release-consistency.test.ts",
    needle: "apps/desktop-rune/Cargo.toml",
  },
  {
    label: "release.yml 含 Rune Windows 作业",
    file: ".github/workflows/release.yml",
    needle: "rune-windows:",
  },
  {
    label: "release.yml 含 Rune macOS 作业",
    file: ".github/workflows/release.yml",
    needle: "rune-macos:",
  },
  {
    label: "release.yml 含 Rune Linux 作业",
    file: ".github/workflows/release.yml",
    needle: "rune-linux:",
  },
  {
    label: "release.yml 单点合成 latest-rune.json",
    file: ".github/workflows/release.yml",
    needle: "publish-rune-manifest:",
  },
  {
    label: "audit 覆盖 Rune lock",
    file: ".github/workflows/release.yml",
    needle: "apps/desktop-rune/Cargo.lock",
  },
  {
    label: "Windows 安装包脚本存在",
    file: "apps/desktop-rune/scripts/build-installer.ps1",
  },
  {
    label: "NSIS 模板存在",
    file: "apps/desktop-rune/installer/orbit-rune.nsi",
  },
  { label: "macOS 打包脚本存在", file: "apps/desktop-rune/scripts/package-macos.sh" },
  { label: "Linux 打包脚本存在", file: "apps/desktop-rune/scripts/package-linux.sh" },
  {
    label: "文档登记 Rune 独立更新通道",
    file: "docs/08_发布与更新流程.md",
    needle: "latest-rune.json",
  },
  {
    label: "Rune 壳默认清单 = latest-rune.json",
    file: "apps/desktop-rune/src/updater.rs",
    needle: 'DEFAULT_MANIFEST: &str = "latest-rune.json"',
  },
  {
    label: "release.yml 清理保留 Rune 签名资产",
    file: ".github/workflows/release.yml",
    needle: "Orbit-Rune_*.sig",
  },
  {
    label: "latest-rune 含 NSIS 平台键",
    file: ".github/workflows/release.yml",
    needle: '"windows-x86_64-nsis"',
  },
  {
    label: "latest-rune 含 macOS 平台键",
    file: ".github/workflows/release.yml",
    needle: '"darwin-aarch64-app"',
  },
  {
    label: "latest-rune 含 AppImage 平台键",
    file: ".github/workflows/release.yml",
    needle: '"linux-x86_64-appimage"',
  },
  {
    label: "updater 平台键覆盖 NSIS",
    file: "apps/desktop-rune/src/updater.rs",
    needle: '"windows-x86_64-nsis"',
  },
  {
    label: "CI 含 Rune 编译/测试作业",
    file: ".github/workflows/ci.yml",
    needle: "rune-shell:",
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
    "\n修复：接上缺失能力/流程，或在 perf-metrics/rune-parity.mjs 白名单写明「另一侧由什么覆盖」。",
  );
  process.exit(1);
}
out("RUNE_PARITY_OK");

// 对标报告落盘：`--report <path>` 写 Markdown；CI 自动进 Job Summary 并存 artifact。
const stamp = new Date().toISOString();
const markdown = [
  "# Rune 对标检查报告",
  "",
  `- 生成时间：${stamp}`,
  "- 入口：`node perf-metrics/rune-parity.mjs`（CI perf-gate 同一入口）",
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
  appendFileSync(
    process.env.GITHUB_STEP_SUMMARY,
    markdown + String.fromCharCode(10),
  );
}
