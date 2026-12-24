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
const TAURI_COMMANDS = path.join(ROOT, "apps/desktop-tauri/src-tauri/src/commands");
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
  ["business_api::get_todo_task_relation", "NSH 详情用 list_task_relations 一次取全量"],
  // ——— 壳层序列化 / 事件流：NSH 无 Tauri IPC 层 ———
  ["todo_api::recalc_task_percent_done", "core 子任务写路径内部已重算；NSH 无独立 UI 命令"],
  ["todo_api::update_todo_project_sort_order", "NSH 项目拖拽走 project.update 写 sort_order/parent_uuid（无独立排序命令）"],
  // ——— 同步引擎序列化：NSH 单入口路由不做 IPC 事件层（引擎构造已接进度发送器）———
  ["cloud_sync_api::result_to_json", "Tauri 事件 payload 序列化；NSH 无 IPC 层"],
  ["csv_import_api::execute_csv_import", "NSH 走可取消作业 start_csv_import_job + 状态轮询"],
  ["holiday_api::subscribe_holiday_progress", "NSH 以更新中状态 + 取消按钮替代事件流订阅"],
  // 双壳 UI 偏好镜像仅 Tauri↔GPUI；NSH 偏好全量在自身 nsh.json，无 localStorage 载体。
]);

/** 允许「只在 NSH 壳层」出现的 core API。 */
const NSH_ONLY = new Map([
  ["business_api::list_todo_tasks_with_description", "NSH 局部刷新/旧快照路径（含描述）；Rune 用页接口同源覆盖"],
  ["business_api::list_todo_tasks_snapshot_with_description", "NSH 首屏快照单次查询（200k 上限 + 显式截断）；Tauri 列表走瘦行分页通道"],
  ["full_sync_backup_api::engine_config_from_record", "NSH 同步/备份服务装配内部使用"],
  ["full_sync_backup_api::list_backups", "NSH 备份页直接列本地备份（Tauri 在 full_sync_cmd 另一入口）"],
  ["full_sync_backup_api::peek_backup_preview_from_path", "NSH 恢复前预览（Tauri 同能力在 full_sync_cmd）"],
  ["full_sync_backup_api::delete_backup", "NSH 备份删除（Tauri 在 full_sync_cmd）"],
  ["full_sync_backup_api::import_full_sync_backup_from_path", "NSH 按路径恢复（Tauri 同能力在 full_sync_cmd）"],
  ["full_sync_backup_api::calculate_next_backup", "NSH 备份偏好保存/定时 tick 计算下次触发点（Tauri 同口径）"],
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
    file: "apps/desktop-tauri/src/test/release-consistency.test.ts",
    needle: "apps/desktop-nsh/nsh.json",
  },
  { label: "版本同步脚本存在", file: "apps/desktop-nsh/scripts/sync-version.mjs" },
  { label: "打包脚本存在", file: "apps/desktop-nsh/scripts/package-windows.mjs" },
  { label: "产物冒烟脚本存在", file: "apps/desktop-nsh/scripts/smoke-packaged.mjs" },
  { label: "无头测试脚本存在", file: "apps/desktop-nsh/scripts/test.mjs" },
  {
    label: "nsh.json 更新源指向 NSH 独立清单 latest-nsh.json",
    file: "apps/desktop-nsh/nsh.json",
    needle: "latest-nsh.json",
  },
  {
    label: "release.yml 含 NSH 更新签名门禁",
    file: ".github/workflows/release.yml",
    needle: "NSH_UPDATER_SECRET",
  },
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
  {
    label: "nsh.json 声明单实例",
    file: "apps/desktop-nsh/nsh.json",
    needle: '"singleInstance": true',
  },
  {
    label: "nsh.json 配置 updater.publicKey（应用内更新验签）",
    file: "apps/desktop-nsh/nsh.json",
    needle: '"publicKey"',
  },
  {
    label: "NSH 性能探针脚本存在",
    file: "apps/desktop-nsh/scripts/perf-probe.mjs",
  },
  {
    label: "计划文档登记第 14 轮",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "第 14 轮",
  },
  {
    label: "nsh-core 依赖与最新 nightly 同线（=0.11.0）",
    file: "apps/desktop-nsh/ext/orbit-native/Cargo.toml",
    needle: 'nsh-core = "=0.11.0"',
  },
  {
    label: "nsh.json 启用 Windows 11 系统背景（Mica）",
    file: "apps/desktop-nsh/nsh.json",
    needle: '"backdrop": "window"',
  },
  {
    label: "nsh.json 应用自绘窗口按钮（GPUI caption 1:1）",
    file: "apps/desktop-nsh/nsh.json",
    needle: '"controls": "app"',
  },
  {
    label: "计划文档登记第 15 轮",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "第 15 轮",
  },
  {
    label: "CI 安装最新 nsh nightly（非固定旧稳定版）",
    file: ".github/workflows/ci.yml",
    needle: "NSH_VERSION = 'nightly'",
  },
  {
    label: "release Windows 作业安装最新 nsh nightly",
    file: ".github/workflows/release.yml",
    needle: "NSH_VERSION = 'nightly'",
  },
  {
    label: "release 清单作业安装最新 nsh nightly CLI",
    file: ".github/workflows/release.yml",
    needle: "export NSH_VERSION=nightly",
  },
  { label: "NLP 快速输入解析器存在", file: "apps/desktop-nsh/app/nlp.ts", needle: "parseQuickInput" },
  { label: "日历五档（月/周/年/议程/时间轴）存在", file: "apps/desktop-nsh/app/calendar.tsx", needle: "timeline" },
  { label: "分诊/周回顾/项目回顾/搜索/命令面板存在", file: "apps/desktop-nsh/app/actions.tsx", needle: "WeeklyReviewDialog" },
  {
    label: "计划文档登记第 16 轮",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "第 16 轮",
  },
  {
    label: "计划文档登记第 17 轮",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "第 17 轮",
  },
  {
    label: "原生拖拽纯函数（位置中值/改期/看板/项目树落点）存在",
    file: "apps/desktop-nsh/app/drag.ts",
    needle: "planProjectDrop",
  },
  {
    label: "列表拖拽落点与 TodayStrip 今日上下文条存在",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "TodayStrip",
  },
  {
    label: "看板拖拽落点接线存在",
    file: "apps/desktop-nsh/app/more_views.tsx",
    needle: "dropTaskOnBoard",
  },
  {
    label: "日历拖拽改期接线存在",
    file: "apps/desktop-nsh/app/calendar.tsx",
    needle: "dropTaskOnCalendar",
  },
  {
    label: "可复用日期时间选择器存在",
    file: "apps/desktop-nsh/app/date_picker.tsx",
    needle: "DatePickerDialog",
  },
  {
    label: "轻量 Markdown 渲染存在",
    file: "apps/desktop-nsh/app/markdown.tsx",
    needle: "MarkdownView",
  },
  {
    label: "计划文档登记第 18 轮",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "第 18 轮",
  },
  {
    label: "时间轴区块拖拽/缩放纯函数存在（15 分钟吸附与落库 patch）",
    file: "apps/desktop-nsh/app/timeblock.ts",
    needle: "timeslotDropPatch",
  },
  {
    label: "列表键盘导航（j/k/↑/↓/Enter）存在",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "moveListActive",
  },
  {
    label: "提醒多档推迟纯函数与锚点口径存在",
    file: "apps/desktop-nsh/app/reminder.ts",
    needle: "snoozeTargetMs",
  },
  {
    label: "项目右键菜单/归档区/折叠存在",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "ProjectContextMenuOverlay",
  },
  {
    label: "保存筛选器多项目与截止互斥纯函数存在",
    file: "apps/desktop-nsh/app/filterform.ts",
    needle: "buildFilterConditions",
  },
  {
    label: "云端备份预览/同步账本纯函数存在",
    file: "apps/desktop-nsh/app/syncledger.ts",
    needle: "syncLedgerModules",
  },
  {
    label: "主题预设与自定义主题纯函数存在",
    file: "apps/desktop-nsh/app/themepresets.ts",
    needle: "THEME_PRESETS",
  },
  {
    label: "重复规则周几/月第N个星期纯函数存在",
    file: "apps/desktop-nsh/app/repeat.ts",
    needle: "repeatLabel",
  },
  {
    label: "时间轴单列块窗口化（首屏 40 + 每 40 展开）",
    file: "apps/desktop-nsh/app/calendar.tsx",
    needle: "TL_PAGE = 40",
  },
  {
    label: "跨壳几何门禁纳入 NSH 10/10 项（SettingsTitle 18px）",
    file: "perf-metrics/cross-shell-geometry.mjs",
    needle: "项 × NSH",
  },
  {
    label: "计划文档登记第 20 段（时间轴窗口化与几何门禁）",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "## 20. 时间轴块窗口化",
  },
  {
    label: "NSH 性能探针支持静置/窗口参数",
    file: "apps/desktop-nsh/scripts/perf-probe-fixture.mjs",
    needle: "ORBIT_NSH_SETTLE_SEC",
  },
  {
    label: "列表头 taskRows/taskCount 收敛 computed",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "const taskRows = computed(() => listRows().filter((row) => row.kind === \"task\"));",
  },
  {
    label: "今日条 doneTodayCount/todayLoadMinutes 收敛 computed",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "const todayAgg = computed(() => {",
  },
  {
    label: "计划文档登记第 21 轮（最新 nightly / 同步进度 / 项目撤销）",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "## 21. 第 21 轮",
  },
  {
    label: "同步逐模块进度发送器与 sync.progress 路由存在",
    file: "apps/desktop-nsh/ext/orbit-native/src/service.rs",
    needle: "NshProgressSender",
  },
  {
    label: "同步进度轮询纯函数存在（syncprogress.ts）",
    file: "apps/desktop-nsh/app/syncprogress.ts",
    needle: "normalizeSyncProgress",
  },
  {
    label: "设置页同步进度条与状态栏进度文案接线",
    file: "apps/desktop-nsh/app/settings.tsx",
    needle: 'testID="sync-progress"',
  },
  {
    label: "项目删除 5 秒撤销（乐观隐藏 + 延迟提交）",
    file: "apps/desktop-nsh/app/store.ts",
    needle: "pendingProjectDeletes",
  },
  {
    label: "延迟提交纯函数存在（undo.ts）",
    file: "apps/desktop-nsh/app/undo.ts",
    needle: "createDelayedRun",
  },
  {
    label: "响应式断点按真实内容宽判定（layout.ts）",
    file: "apps/desktop-nsh/app/layout.ts",
    needle: "workspaceWidth",
  },
  {
    label: "列表/表格/日历接入内容宽断点",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "listColumnsVisible",
  },
  {
    label: "详情草稿按任务 id 重置（createTaskDraft）",
    file: "apps/desktop-nsh/app/detail.tsx",
    needle: "function createTaskDraft",
  },
  {
    label: "计划文档登记第 21 轮续收口（第 22 节）",
    file: "docs/21_nsh-desktop-plan.md",
    needle: "## 22. 第 21 轮续",
  },
  {
    label: "全局快速添加条 QuickAddBar 在任务视图底部常驻",
    file: "apps/desktop-nsh/App.tsx",
    needle: "<QuickAddBar />",
  },
  {
    label: "任务右键菜单补标签/提醒/评论/自定义时间面板",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "选择日期和时间…",
  },
  {
    label: "活动历史详情格式化（对象名/前后值）",
    file: "apps/desktop-nsh/app/activity.ts",
    needle: "describeActivity",
  },
  {
    label: "快捷日期时间与相对提醒档统一口径",
    file: "apps/desktop-nsh/app/quickdates.ts",
    needle: "buildQuickDateTimeOptions",
  },
  {
    label: "DEV 测试数据两步确认",
    file: "apps/desktop-nsh/app/testdata.ts",
    needle: "再次确认",
  },
  {
    label: "表格/看板/四象限共享批量操作条",
    file: "apps/desktop-nsh/app/batch_bar.tsx",
    needle: "BatchActionBar",
  },
  {
    label: "刷新紧凑快照与任务编辑撤销",
    file: "apps/desktop-nsh/ext/orbit-native/src/service.rs",
    needle: 'body.get("compact")',
  },
  {
    label: "第 77 轮三阶段计划与交付文档",
    file: "docs/47_nsh-r77-e2e-2026-12-24.md",
    needle: "完成判据",
  },
  {
    label: "批量/删除/顺延统一撤销栈（Ctrl+Z + toast 同入口）",
    file: "apps/desktop-nsh/app/store.ts",
    needle: "export async function undoLast",
  },
  {
    label: "分诊键盘流与 Backspace 撤销",
    file: "apps/desktop-nsh/app/actions.tsx",
    needle: 'keymap.bind("backspace"',
  },
  {
    label: "托盘不可用关闭主窗退化为退出",
    file: "apps/desktop-nsh/App.tsx",
    needle: "!trayAvailable()",
  },
  {
    label: "看板/四象限/日历周·日·议程接 List 虚拟化",
    file: "apps/desktop-nsh/app/calendar.tsx",
    needle: "agenda-day-list",
  },
  {
    label: "可交互首帧/滚动帧间隔探针（perf.mark/perf.report）",
    file: "apps/desktop-nsh/ext/orbit-native/src/service.rs",
    needle: '"perf.report"',
  },
  {
    label: "NSH 定点探针 workflow（nsh-probes.yml）",
    file: ".github/workflows/nsh-probes.yml",
    needle: "perf-probe-fixture.mjs",
  },
  {
    label: "第七十五轮 GPUI/NSH 端到端计划与执行文档",
    file: "docs/38b_gpui-nsh-e2e-2026-12-22.md",
    needle: "## 二、分阶段计划与原子节点",
  },
  {
    label: "第 78 轮三阶段计划与交付文档",
    file: "docs/61_nsh-r78-e2e-2026-12-25.md",
    needle: "完成判据",
  },
  {
    label: "列表状态多选/优先级筛选与开始日期排序",
    file: "apps/desktop-nsh/app/store.ts",
    needle: "statusFilterMatches",
  },
  {
    label: "看板标签/截止分组与列内完成",
    file: "apps/desktop-nsh/app/drag.ts",
    needle: "dueBucketRepresentative",
  },
  {
    label: "同步冲突 diff 与确认流",
    file: "apps/desktop-nsh/app/conflict.ts",
    needle: "diffConflictFields",
  },
  {
    label: "同步状态派生与 KeyMismatch 错误归类",
    file: "apps/desktop-nsh/app/syncstatus.ts",
    needle: "deriveSyncStatus",
  },
  {
    label: "同步生命周期（启动强制同步/退出 flush/标题栏状态钮）",
    file: "apps/desktop-nsh/app/store.ts",
    needle: "quitWithSync",
  },
  {
    label: "新建任务描述 Markdown 双态与提醒选择器",
    file: "apps/desktop-nsh/app/dialogs.tsx",
    needle: "new-task-remind-picker",
  },
  {
    label: "QuickAdd 内联日期/提醒/优先级/项目控件",
    file: "apps/desktop-nsh/app/ui.tsx",
    needle: "快速添加优先级",
  },
  {
    label: "附件立即同步/缩略图/Ctrl+V/移除确认",
    file: "apps/desktop-nsh/app/detail.tsx",
    needle: "AttachmentThumb",
  },
];

out("流程对标：");
for (const check of flowChecks) {
  const text = readIfExists(check.file);
  const ok = text !== null && (check.needle === undefined || text.includes(check.needle));
  out(`  ${ok ? "ok  " : "FAIL"} ${check.label}（${check.file}）`);
  if (!ok) problems.push(`流程缺项：${check.label}（${check.file}）`);
}

// N13-O1 / 用户口径：nsh 壳层零 nsh-miuix 依赖（组件层只用 nsh 原生 + nsh/base）。
const forbiddenUi = /nsh-miuix|\bMiuix[A-Z]/;
const nshSourceRoots = [
  path.join(ROOT, "apps/desktop-nsh/app"),
  path.join(ROOT, "apps/desktop-nsh/App.tsx"),
  path.join(ROOT, "apps/desktop-nsh/nsh.json"),
];
const collectSourceFiles = (target) => {
  if (!existsSync(target)) return [];
  if (statSync(target).isFile()) return [target];
  return readdirSync(target).flatMap((entry) => {
    if (entry === "node_modules" || entry === ".nsh" || entry === "target") return [];
    return collectSourceFiles(path.join(target, entry));
  });
};
const forbiddenHits = [];
for (const root of nshSourceRoots) {
  for (const file of collectSourceFiles(root)) {
    if (!/\.(tsx?|json)$/.test(file)) continue;
    const text = readFileSync(file, "utf8");
    if (forbiddenUi.test(text)) {
      forbiddenHits.push(path.relative(ROOT, file).replaceAll("\\", "/"));
    }
  }
}
const noMiuix = forbiddenHits.length === 0;
out(`  ${noMiuix ? "ok  " : "FAIL"} 零 nsh-miuix 依赖（壳层组件只用 nsh / nsh-base）`);
if (!noMiuix) {
  problems.push(`禁止引入 nsh-miuix：命中 ${forbiddenHits.join(", ")}`);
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
