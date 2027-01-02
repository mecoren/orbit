#!/usr/bin/env node
/**
 * GPUI 壳三线性能记分板门禁（零依赖，CI 可跑）。
 *
 * 数据来源：`apps/desktop-gpui/examples/scorecard.rs`（release 无窗口基准）产出的 JSON。
 *
 * 为什么需要它：GPUI 的 20k/50k/100k 真机探针依赖 Windows 交互桌面，不能进
 * ubuntu CI；而 `baselines.json#gpui` 只覆盖启动/内存/渲染。本脚本把无窗口
 * 数据层/写路径的记分板冻结为可静态复算的判据：
 *
 * - `--gate`（默认）：校验仓库内 baselines 的必需指标、阈值与倍数门禁；
 * - `--check <result.json> --datasets 1000,20000`：校验一次实测输出，不改基线；
 * - `--record <result.json>`：只回写 measured，不动 thresholds/gates；
 * - `--self-test`：负向自检（缺指标 / 超阈值 / 倍数不达标 / 超上限）。
 *
 * 用法：
 *   node perf-metrics/gpui-scorecard.mjs --gate
 *   node perf-metrics/gpui-scorecard.mjs --self-test
 *   node perf-metrics/gpui-scorecard.mjs --record target/tmp/gpui-scorecard.json
 *   node perf-metrics/gpui-scorecard.mjs --check target/tmp/gpui-scorecard.json --datasets 1000,20000 --gate
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const BASELINES = path.join(ROOT, "perf-metrics", "gpui-scorecard-baselines.json");
const SHELL_SRC = path.join(ROOT, "apps", "desktop-gpui", "src");

/** 覆盖写路径的静态守卫：这些处理函数成功后不得再走整快照 reload。 */
const DIRECT_SOURCE_GUARDS = [
  {
    file: "service.rs",
    func: "remove_task_local",
    require: [/swap_remove/],
    forbid: [/\bfor\s+/, /recompute_counts/, /recompute_overdue_boundary/, /tasks\.remove\(/],
    reason: "本地删除必须 O(1) swap_remove + 单行下标修正，不得全表扫描/保序搬移",
  },
  {
    file: "app/writes.rs",
    func: "apply_task_updates_optimistic",
    forbid: [/recompute_counts/, /next_overdue_boundary/, /recompute_overdue_boundary/],
    reason: "乐观批量字段写必须逐行 replace_task_local 维护计数/截止索引，不得整表重扫",
  },
  {
    file: "app/queries.rs",
    func: "absorb_local_changes",
    forbid: [
      /stats_api::aggregate\(/,
      /DailyActivityCounter/,
      /recompute_counts/,
      /next_overdue_boundary/,
    ],
    reason: "写后派生统计必须按本地变更差量增量更新，不得重扫全表或重新 DB 聚合",
  },
];

const SOURCE_GUARDS = [
  { file: "app.rs", func: "submit_quick_add" },
  { file: "app/writes.rs", func: "delete_task" },
  { file: "app/writes.rs", func: "delete_selected" },
  { file: "app/writes.rs", func: "clear_due" },
  { file: "app/writes.rs", func: "set_reminder_at" },
  { file: "app/writes.rs", func: "toggle_task_label" },
  { file: "app/writes.rs", func: "create_project" },
  // R65 阶段三：重复完成派生 / 复制 / 项目归档与编辑 / 列表拖拽重排本地收敛
  { file: "app/writes.rs", func: "toggle_task" },
  { file: "app/writes.rs", func: "complete_selected" },
  { file: "app/writes.rs", func: "duplicate_task" },
  { file: "app/writes.rs", func: "archive_project" },
  { file: "app/writes.rs", func: "save_project_edit" },
  { file: "app/writes.rs", func: "drop_task_row" },
  // R66 步骤四：批量标签/批量复制同样禁止成功后整快照 reload
  { file: "app/cards.rs", func: "batch_toggle_label" },
  { file: "app/cards.rs", func: "batch_duplicate" },
];

/** 提取 `fn <name>(...) { ... }` 的平衡花括号函数体（跳过注释与字符串字面量）。 */
function extractFunctionBody(source, name) {
  const start = source.indexOf(`fn ${name}(`);
  if (start < 0) return null;
  const open = source.indexOf("{", start);
  if (open < 0) return null;
  let depth = 0;
  for (let i = open; i < source.length; i += 1) {
    const ch = source[i];
    const next = source[i + 1];
    if (ch === "/" && next === "/") {
      i = source.indexOf("\n", i);
      if (i < 0) return null;
      continue;
    }
    if (ch === "/" && next === "*") {
      i = source.indexOf("*/", i + 2);
      if (i < 0) return null;
      i += 1;
      continue;
    }
    if (ch === '"') {
      for (i += 1; i < source.length; i += 1) {
        if (source[i] === "\\") i += 1;
        else if (source[i] === '"') break;
      }
      continue;
    }
    if (ch === "{") depth += 1;
    if (ch === "}") {
      depth -= 1;
      if (depth === 0) return source.slice(open, i + 1);
    }
  }
  return null;
}

function checkSourceGuards() {
  const errors = [];
  // 视图零拷贝守卫：可见任务下标由全部视图共享，禁止恢复整表任务 clone 缓存。
  const queriesPath = path.join(SHELL_SRC, "app", "queries.rs");
  try {
    const queries = fs.readFileSync(queriesPath, "utf8");
    for (const forbidden of ["visible_tasks_shared", "tasks_owned"]) {
      if (queries.includes(forbidden)) {
        errors.push(`app/queries.rs 残留整表任务 clone 路径 ${forbidden}（视图必须按下标借用快照）`);
      }
    }
    for (const required of [
      "build_list_projection_indexed",
      "snapshot.search_index()",
      "snapshot.label_task_indices(",
      "project_scope_candidates(",
      "project_task_indices(",
      "ungrouped_task_indices()",
      "struct TaskLabelSummary",
      "labels: [Option<(SharedString, Hsla)>; 2]",
      "crate::date_utils::now_ms()",
      "let mut sizes: Vec<Size<Pixels>> = Vec::with_capacity(rows.len())",
      "logbook_filter_cache.borrow_mut().get(",
    ]) {
      if (!queries.includes(required)) {
        errors.push(`app/queries.rs 缺少索引投影路径 ${required}（关键词/标签/项目筛选必须走内存索引）`);
      }
    }
    if (/\blogic::build_list_projection\(/.test(queries)) {
      errors.push("app/queries.rs 仍在调用无索引 build_list_projection（必须走 indexed 版本）");
    }
    if (!queries.includes("snapshot.next_overdue_boundary_after(now_ms)")) {
      errors.push("app/queries.rs 逾期边界推进未走 Snapshot::next_overdue_boundary_after（必须用 due_counts O(log N)）");
    }
    if (!queries.includes("snapshot.project(id)")) {
      errors.push("app/queries.rs 选中项目标题/颜色未走 Snapshot::project（必须用 project_by_id O(1)）");
    }
    if (/logic::next_overdue_boundary/.test(queries)) {
      errors.push("app/queries.rs 仍在调用 logic::next_overdue_boundary 全表扫描");
    }
    // R87：单字符关键词必须走倒排索引一元组通道（不得回落全表 + 逐任务拼音转换）。
    if (/chars\(\)\.count\(\)\s*>=\s*2/.test(queries)) {
      errors.push("app/queries.rs 单字符关键词仍回落全表扫描（必须走一元组倒排索引）");
    }
    if (!queries.includes("(!self.keyword.trim().is_empty()).then(|| snapshot.search_index())")) {
      errors.push("app/queries.rs 关键词非空时必须走 snapshot.search_index()（含单字符一元组）");
    }
    const labelSummaryBody = extractFunctionBody(queries, "task_labels_shared");
    if (!labelSummaryBody) {
      errors.push("app/queries.rs 找不到 task_labels_shared");
    } else if (/Vec::new|Vec::with_capacity/.test(labelSummaryBody)) {
      errors.push("task_labels_shared 仍在分配 Vec（行渲染热路径必须固定两槽返回）");
    }
    const orbitNowBody = extractFunctionBody(queries, "now_ms");
    if (!orbitNowBody) {
      errors.push("app/queries.rs 找不到 OrbitApp::now_ms");
    } else if (/Local::now/.test(orbitNowBody)) {
      errors.push("OrbitApp::now_ms 仍在走 chrono::Local::now（应走 date_utils::now_ms 快路径）");
    }
    const quickCountsBody = extractFunctionBody(queries, "quick_counts");
    if (!quickCountsBody) {
      errors.push("app/queries.rs 找不到 quick_counts");
    } else if (!quickCountsBody.includes("quick_view_special_counts(")) {
      errors.push("quick_counts 未读快照 O(1) 增量计数（应走 snapshot.quick_view_special_counts）");
    } else if (/special_quick_view_counts\s*\(/.test(quickCountsBody)) {
      errors.push("quick_counts 仍在全表扫描 special_quick_view_counts");
    }
    // R89：Logbook 过滤必须走单槽缓存候选集（同键 O(1) 复用，不重扫全表）。
    if (!queries.includes("logbook_filter_cache.borrow_mut().get(")) {
      errors.push("app/queries.rs 未接入 LogbookFilterCache 单槽缓存（Logbook 过滤必须复用过滤下标）");
    }
    const reviewDueBody = extractFunctionBody(queries, "review_due_projects");
    if (!reviewDueBody) {
      errors.push("app/queries.rs 找不到 review_due_projects");
    } else {
      const cacheIdx = reviewDueBody.indexOf("review_due_cache.borrow()");
      const returnIdx = reviewDueBody.indexOf("return due.clone()");
      const chronoIdx = reviewDueBody.indexOf("timestamp_millis_opt");
      if (!(cacheIdx >= 0 && returnIdx > cacheIdx && chronoIdx > returnIdx)) {
        errors.push("review_due_projects 必须先查缓存命中再换算 chrono 日序号（R89 侧栏逐行热路径）");
      }
    }
    // R80：任务按 id 查找热路径必须走 Snapshot::task（task_by_id O(1)），禁止全表线性扫描。
    const appDir = path.join(SHELL_SRC, "app");
    const scanFiles = [
      path.join(SHELL_SRC, "app.rs"),
      ...fs
        .readdirSync(appDir)
        .filter((name) => name.endsWith(".rs"))
        .map((name) => path.join(appDir, name)),
    ];
    for (const file of scanFiles) {
      const code = fs
        .readFileSync(file, "utf8")
        .split("\n")
        .map((line) => line.replace(/\/\/.*/, ""))
        .join("\n");
      if (/tasks\s*\.iter\(\)\s*\.find\(/.test(code) || /tasks\s*\.iter\(\)\s*\.position\(/.test(code)) {
        errors.push(
          `${path.relative(ROOT, file)} 存在全表线性任务扫描（按 id 查找应走 Snapshot::task O(1)）`,
        );
      }
      // R82：项目按 id 查找必须走 Snapshot::project（project_by_id O(1)），标签走 label_map_shared。
      if (/projects\s*\.iter\(\)\s*\.(find|position|any)\(\s*\|[^|]*\|\s*[A-Za-z_]\w*\.id\s*==/.test(code)) {
        errors.push(
          `${path.relative(ROOT, file)} 存在线性项目 id 扫描（按 id 查找应走 Snapshot::project O(1)）`,
        );
      }
      if (/labels\s*\.iter\(\)\s*\.find\(\s*\|[^|]*\|\s*[A-Za-z_]\w*\.id\s*==/.test(code)) {
        errors.push(
          `${path.relative(ROOT, file)} 存在线性标签 id 扫描（按 id 查找应走 label_map_shared O(1)）`,
        );
      }
    }
  } catch (error) {
    errors.push(`源码守卫读不到 app/queries.rs: ${error.message}`);
  }
  const servicePath = path.join(SHELL_SRC, "service.rs");
  try {
    const service = fs.readFileSync(servicePath, "utf8");
    for (const required of [
      "search_index",
      "TaskSearchIndex::build",
      "search_index.get_mut()",
      "insert_task",
      "remove_task",
      "replace_task",
      "label_task_index",
      "pub fn label_task_indices",
      "fn label_index_insert",
      "fn label_index_remove",
      "project_task_index",
      "ungrouped_task_index",
      "pub fn project_task_indices",
      "pub fn ungrouped_task_indices",
      "fn project_index_insert",
      "fn project_index_remove",
      "TODAY_ZERO_CACHE",
      "quick_view_special_counts",
      "my_day_zero",
      "MY_DAY_UNKNOWN",
      "pub fn task",
      "TaskIdMap",
      "with_capacity_and_hasher",
      "pub fn next_overdue_boundary_after",
      "due_counts",
      ".range((Bound::Excluded(now_ms), Bound::Unbounded))",
      "project_by_id: ProjectIdMap",
      "pub fn project(&self, id: i64)",
      "project_by_id.insert",
    ]) {
      if (!service.includes(required)) {
        errors.push(`service.rs 缺少索引接线 ${required}`);
      }
    }
  } catch (error) {
    errors.push(`源码守卫读不到 service.rs: ${error.message}`);
  }
  const searchIndexPath = path.join(SHELL_SRC, "search_index.rs");
  try {
    const searchIndex = fs.readFileSync(searchIndexPath, "utf8");
    for (const required of [
      "HashMap<u64, V, BuildHasherDefault<GramHasher>>",
      "GramMap<Vec<u32>>",
      "slot_for_index",
      "index_for_slot",
      "free_slots",
      "task_grams_into",
      "pinyin_grams_into",
      "keyword_matches",
      "GramHasher",
      "pub struct GramHasher",
      "fn write_i64",
      "UNIGRAM_TAG",
      "unigrams: GramMap<Vec<u32>>",
      "lower_grams_into",
      "unigram_count",
    ]) {
      if (!searchIndex.includes(required)) {
        errors.push(`search_index.rs 缺少槽位化压缩/一元组实现 ${required}（posting 必须存 u32 槽位并复用 grams 缓冲、构建/查询用轻量 u64 哈希，R87 单字符走一元组 posting）`);
      }
    }
    if (/\bVec<i64>/.test(searchIndex)) {
      errors.push("search_index.rs 残留 Vec<i64> posting（必须用 u32 槽位压缩内存）");
    }
  } catch (error) {
    errors.push(`源码守卫读不到 search_index.rs: ${error.message}`);
  }
  const logicPath = path.join(SHELL_SRC, "logic.rs");
  try {
    const logicSource = fs.readFileSync(logicPath, "utf8");
    if (
      !logicSource.includes("Header(Box<ListHeader>)") ||
      !logicSource.includes("DoneDay(Box<ListDoneDay>)")
    ) {
      errors.push("logic.rs 的 ListRow 段头未装箱（Task(usize) 枚举尺寸会膨胀到 48+ 字节）");
    }
    if (/ListRow::(Header|DoneDay)\s*\{/.test(logicSource)) {
      errors.push("logic.rs 残留结构体式 ListRow 段头匹配（应改为 Box<ListHeader>/Box<ListDoneDay> 元组变体）");
    }
    if (!logicSource.includes("extra_candidates")) {
      errors.push("logic.rs 缺少标签候选集参数 extra_candidates（标签筛选必须走反查索引候选集）");
    }
    if (!logicSource.includes("BOUNDS_CACHE")) {
      errors.push("logic.rs QuickViewBounds 缺少线程本地缓存（投影热路径不得每次重做 chrono 日界换算）");
    }
    if (!logicSource.includes("pub fn title_pinyin_matches") || !logicSource.includes("pub fn keyword_matches")) {
      errors.push("logic.rs 缺少 keyword_matches / title_pinyin_matches（关键词匹配必须与拼音通道共用单一判定）");
    }
    const projectionBody = extractFunctionBody(logicSource, "build_list_projection_with_candidates");
    if (!projectionBody) {
      errors.push("logic.rs 找不到 build_list_projection_with_candidates");
    } else if (/chrono::Local::now/.test(projectionBody)) {
      errors.push("build_list_projection_with_candidates 仍在用 chrono::Local::now（热路径必须走 date_utils::now_ms）");
    }
    const highlightBody = extractFunctionBody(logicSource, "highlight_ranges");
    if (!highlightBody) {
      errors.push("logic.rs 找不到 highlight_ranges");
    } else {
      if (!highlightBody.includes("eq_ignore_ascii_case")) {
        errors.push("highlight_ranges 缺少 ASCII 字节快路径 eq_ignore_ascii_case");
      }
      if (highlightBody.includes("Vec<(usize, usize, Vec<char>)>")) {
        errors.push("highlight_ranges 残留逐字符 Vec<char> 分配");
      }
    }
    // R89：Logbook 过滤下标必须走 LogbookFilterCache 单槽缓存（同快照代次/日界/范围/项目复用）。
    if (
      !logicSource.includes("pub struct LogbookFilterCache") ||
      !logicSource.includes("impl LogbookFilterCache") ||
      !logicSource.includes("self.key == Some(key)") ||
      !logicSource.includes("filter_logbook(tasks, today_zero, range, project)")
    ) {
      errors.push("logic.rs 缺少 LogbookFilterCache 单槽过滤缓存实现（R89 Logbook 过滤 O(1) 复用）");
    }
  } catch (error) {
    errors.push(`源码守卫读不到 logic.rs: ${error.message}`);
  }
  const dateUtilsPath = path.join(SHELL_SRC, "date_utils.rs");
  try {
    const dateUtils = fs.readFileSync(dateUtilsPath, "utf8");
    if (!/pub fn now_ms\(\)[\s\S]{0,420}SystemTime::now\(\)/.test(dateUtils)) {
      errors.push("date_utils.rs::now_ms 必须直读 SystemTime（渲染/投影热路径不得走 chrono 本地时区换算）");
    }
  } catch (error) {
    errors.push(`源码守卫读不到 date_utils.rs: ${error.message}`);
  }
  const tablePath = path.join(SHELL_SRC, "views", "table.rs");
  try {
    const table = fs.readFileSync(tablePath, "utf8");
    if (!table.includes("set_data_from_indices")) {
      errors.push("views/table.rs 缺少 set_data_from_indices（表格必须按下标建行，不得 clone 可见任务）");
    }
  } catch (error) {
    errors.push(`源码守卫读不到 views/table.rs: ${error.message}`);
  }
  try {
    const appSource = fs.readFileSync(path.join(SHELL_SRC, "app.rs"), "utf8");
    if (!appSource.includes("HashSet::with_capacity(self.selected_ids.len())")) {
      errors.push("app.rs 多选收敛未按选中数分配容量（不得为可见全表建 HashSet）");
    }
    if (!appSource.includes("selected_ids.retain(|id| live.contains(id))")) {
      errors.push("app.rs 多选收敛逻辑缺失");
    }
  } catch (error) {
    errors.push(`源码守卫读不到 app.rs: ${error.message}`);
  }
  for (const guard of SOURCE_GUARDS) {
    const file = path.join(SHELL_SRC, guard.file);
    let source;
    try {
      source = fs.readFileSync(file, "utf8");
    } catch (error) {
      errors.push(`源码守卫读不到 ${guard.file}: ${error.message}`);
      continue;
    }
    const body = extractFunctionBody(source, guard.func);
    if (!body) {
      errors.push(`源码守卫找不到函数 ${guard.file}::${guard.func}`);
    } else if (/\breload\s*\(/.test(body)) {
      errors.push(`${guard.file}::${guard.func} 仍在写后调用 reload（应走本地增量补丁）`);
    }
  }
  for (const guard of DIRECT_SOURCE_GUARDS) {
    const file = path.join(SHELL_SRC, guard.file);
    let source;
    try {
      source = fs.readFileSync(file, "utf8");
    } catch (error) {
      errors.push(`源码守卫读不到 ${guard.file}: ${error.message}`);
      continue;
    }
    const body = extractFunctionBody(source, guard.func);
    if (!body) {
      errors.push(`源码守卫找不到函数 ${guard.file}::${guard.func}`);
      continue;
    }
    if (guard.forbid?.some((pattern) => pattern.test(body))) {
      errors.push(`${guard.file}::${guard.func} ${guard.reason}`);
    }
    if (guard.require?.some((pattern) => !pattern.test(body))) {
      errors.push(`${guard.file}::${guard.func} 缺少必需实现（${guard.require.join(" / ")}）`);
    }
  }
  return errors;
}

const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const option = (name) => {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : undefined;
};

/** 校验一份结果/基线 payload。返回错误列表（空 = 通过）。 */
function validate(payload, config, datasets) {
  const errors = [];
  const measured = payload?.datasets;
  if (!measured || typeof measured !== "object") {
    return ["缺少 datasets 对象"];
  }
  const requiredMetrics = config.gates?.requiredMetrics ?? [];
  const thresholds = config.thresholds ?? {};
  const ratioGates = config.gates?.ratioGates ?? [];
  const maxGates = config.gates?.maxGates ?? [];
  for (const dataset of datasets) {
    const row = measured[dataset];
    if (!row || typeof row !== "object") {
      errors.push(`dataset ${dataset} 缺失`);
      continue;
    }
    for (const metric of requiredMetrics) {
      const value = row[metric];
      if (typeof value !== "number" || !Number.isFinite(value)) {
        errors.push(`${dataset}.${metric} 缺失或非数值`);
      }
    }
    for (const [metric, limit] of Object.entries(thresholds[dataset] ?? {})) {
      const value = row[metric];
      if (typeof value !== "number" || !Number.isFinite(value)) {
        errors.push(`${dataset}.${metric} 有阈值但缺读数`);
      } else if (value > limit) {
        errors.push(`${dataset}.${metric}=${value} 超过阈值 ${limit}`);
      }
    }
    for (const gate of ratioGates) {
      if (Array.isArray(gate.datasets) && !gate.datasets.includes(String(dataset))) {
        continue;
      }
      const numerator = row[gate.numerator];
      const denominator = row[gate.denominator];
      if (
        typeof numerator !== "number" ||
        typeof denominator !== "number" ||
        !Number.isFinite(numerator) ||
        !Number.isFinite(denominator)
      ) {
        errors.push(`${dataset}.${gate.name} 缺数值（${gate.numerator}/${gate.denominator}）`);
        continue;
      }
      const ratio = numerator / (denominator > 0 ? denominator : 1);
      if (ratio < gate.min) {
        errors.push(
          `${dataset}.${gate.name}=${ratio.toFixed(2)}× < ${gate.min}×（${gate.numerator}/${gate.denominator}）`,
        );
      }
    }
    for (const gate of maxGates) {
      const value = row[gate.metric];
      if (typeof value !== "number" || !Number.isFinite(value)) {
        errors.push(`${dataset}.${gate.name} 缺数值（${gate.metric}）`);
      } else if (value > gate.max) {
        errors.push(`${dataset}.${gate.name}=${value} > ${gate.max}`);
      }
    }
  }
  return errors;
}

function loadJson(file) {
  return JSON.parse(fs.readFileSync(path.resolve(process.cwd(), file), "utf8"));
}

function displayDatasets(payload, config) {
  const rows = Object.keys(payload.datasets ?? {}).sort((a, b) => Number(a) - Number(b));
  for (const dataset of rows) {
    const row = payload.datasets[dataset];
    const summary = Object.entries(row)
      .filter(([key]) => !["tasks", "snapshotTasks"].includes(key))
      .map(([key, value]) => `${key}=${value}`)
      .join(" ");
    console.log(`[${dataset}] ${summary}`);
  }
  if (config.gates?.ratioGates?.length) {
    for (const dataset of rows) {
      const row = payload.datasets[dataset];
      for (const gate of config.gates.ratioGates) {
        if (Array.isArray(gate.datasets) && !gate.datasets.includes(String(dataset))) {
          continue;
        }
        const ratio =
          Number(row[gate.numerator]) / (Number(row[gate.denominator]) > 0 ? Number(row[gate.denominator]) : 1);
        console.log(
          `[${dataset}] ${gate.name}=${Number.isFinite(ratio) ? ratio.toFixed(2) : "NaN"}× (min ${gate.min}×)`,
        );
      }
    }
  }
}

function runSelfTest(config) {
  const thresholds1000 = config.thresholds?.["1000"] ?? {};
  const metrics = new Set([
    ...(config.gates?.requiredMetrics ?? []),
    ...Object.keys(thresholds1000),
  ]);
  const baseRow = {};
  for (const metric of metrics) {
    const limit = thresholds1000[metric];
    baseRow[metric] = typeof limit === "number" ? Math.max(limit * 0.25, 0) : 1;
  }
  const base = { datasets: { "1000": baseRow } };
  for (const gate of config.gates?.ratioGates ?? []) {
    const limit = thresholds1000[gate.numerator];
    const numerator =
      typeof limit === "number" ? Math.max(limit * 0.25, 0.001) : 1_000_000;
    base.datasets["1000"][gate.numerator] = numerator;
    base.datasets["1000"][gate.denominator] = Math.max(numerator / (gate.min * 2), 1e-9);
  }
  for (const gate of config.gates?.maxGates ?? []) {
    base.datasets["1000"][gate.metric] = gate.max;
  }
  const cases = [
    ["正向：完整且达标", structuredClone(base), 0],
    ["负向：缺必需指标", structuredClone(base), 1],
    ["负向：超阈值", structuredClone(base), 1],
    ["负向：倍数不足", structuredClone(base), 1],
    ["负向：超上限", structuredClone(base), 1],
  ];
  const required = config.gates?.requiredMetrics ?? [];
  if (required.length > 0) delete cases[1][1].datasets["1000"][required[0]];
  const anyThreshold = Object.entries(config.thresholds?.["1000"] ?? {})[0];
  if (anyThreshold) cases[2][1].datasets["1000"][anyThreshold[0]] = anyThreshold[1] + 1;
  const ratioGate = config.gates?.ratioGates?.[0];
  if (ratioGate) {
    cases[3][1].datasets["1000"][ratioGate.denominator] =
      Number(cases[3][1].datasets["1000"][ratioGate.numerator]) * 10;
  }
  const maxGate = config.gates?.maxGates?.[0];
  if (maxGate) cases[4][1].datasets["1000"][maxGate.metric] = maxGate.max + 1;

  let failed = 0;
  for (const [name, payload, expectErrors] of cases) {
    if (expectErrors === 1 && !(anyThreshold || ratioGate || maxGate || required.length)) continue;
    if (name.startsWith("负向")) {
      // 仅构造与配置匹配的负向载荷；无对应门禁配置时跳过。
      if (name.includes("超阈值") && !anyThreshold) continue;
      if (name.includes("倍数不足") && !ratioGate) continue;
      if (name.includes("超上限") && !maxGate) continue;
      if (name.includes("缺必需指标") && required.length === 0) continue;
    }
    const errors = validate(payload, config, ["1000"]);
    const ok = expectErrors === 0 ? errors.length === 0 : errors.length > 0;
    console.log(`${ok ? "PASS" : "FAIL"}  self-test ${name}${ok ? "" : ` — ${errors.join("; ")}`}`);
    if (!ok) failed += 1;
  }
  if (failed > 0) {
    console.error(`GPUI_SCORECARD_SELFTEST_FAIL failed=${failed}`);
    process.exit(1);
  }
  console.log("GPUI_SCORECARD_SELFTEST_OK");
}

function main() {
  let baseline;
  try {
    baseline = JSON.parse(fs.readFileSync(BASELINES, "utf8"));
  } catch (error) {
    console.error(`::error::读不到 ${path.relative(ROOT, BASELINES)}: ${error.message}`);
    process.exit(1);
  }

  const recordFile = option("--record");
  if (recordFile) {
    const result = loadJson(recordFile);
    const known = new Set([
      ...(baseline.gates?.requiredMetrics ?? []),
      ...Object.values(baseline.thresholds ?? {}).flatMap((row) => Object.keys(row)),
      ...Object.values(baseline.datasets ?? {}).flatMap((row) => Object.keys(row)),
    ]);
    for (const [dataset, row] of Object.entries(result.datasets ?? {})) {
      const merged = { ...(baseline.datasets?.[dataset] ?? {}) };
      for (const [key, value] of Object.entries(row)) {
        if (known.size > 0 && !known.has(key) && !["tasks", "snapshotTasks"].includes(key)) {
          continue;
        }
        if (typeof value === "number" && Number.isFinite(value)) merged[key] = value;
      }
      baseline.datasets = { ...(baseline.datasets ?? {}), [dataset]: merged };
    }
    baseline.measuredAt = new Date().toISOString().slice(0, 10);
    fs.writeFileSync(BASELINES, `${JSON.stringify(baseline, null, 2)}\n`);
    console.log(`GPUI_SCORECARD_RECORDED datasets=${Object.keys(result.datasets ?? {}).join(",")}`);
    process.exit(0);
  }

  if (flag("--self-test")) {
    runSelfTest(baseline);
    return;
  }

  const checkFile = option("--check");
  const payload = checkFile ? loadJson(checkFile) : baseline;
  const datasetsArg = option("--datasets");
  const datasets = datasetsArg
    ? datasetsArg.split(",").map((value) => value.trim()).filter(Boolean)
    : (baseline.gates?.requiredDatasets ?? Object.keys(payload.datasets ?? {})).map(String);
  displayDatasets(payload, baseline);
  const errors = validate(payload, baseline, datasets);
  if (flag("--gate")) {
    errors.push(...checkSourceGuards());
  }
  if (flag("--gate") || checkFile) {
    if (errors.length > 0) {
      for (const error of errors) console.error(`::error::${error}`);
      console.error(`\nGPUI_SCORECARD_FAIL errors=${errors.length}`);
      process.exit(1);
    }
    console.log(`GPUI_SCORECARD_OK datasets=${datasets.join(",")}`);
  } else if (errors.length > 0) {
    for (const error of errors) console.log(`WARN  ${error}`);
  }
}

main();
