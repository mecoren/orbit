#!/usr/bin/env node
/**
 * Rune 壳三线性能记分板门禁（零依赖，CI 可跑）。
 *
 * 数据来源：`apps/desktop-rune/examples/scorecard.rs`（release 无窗口基准）产出的 JSON。
 *
 * 为什么需要它：Rune 的 20k/50k/100k 真机探针依赖 Windows 交互桌面，不能进
 * ubuntu CI；`baselines.json#rune` 只覆盖启动/内存/渲染。本脚本把无窗口
 * 数据层/写路径的记分板冻结为可静态复算的判据：
 *
 * - `--gate`（默认）：校验仓库内 baselines 的必需指标、阈值与倍数门禁；
 * - `--check <result.json> --datasets 1000,20000`：校验一次实测输出，不改基线；
 * - `--record <result.json>`：只回写 measured，不动 thresholds/gates；
 * - `--self-test`：负向自检（缺指标 / 超阈值 / 倍数不达标 / 超上限）。
 *
 * 用法：
 *   node perf-metrics/rune-scorecard.mjs --gate
 *   node perf-metrics/rune-scorecard.mjs --self-test
 *   node perf-metrics/rune-scorecard.mjs --record target/tmp/rune-scorecard.json
 *   node perf-metrics/rune-scorecard.mjs --check target/tmp/rune-scorecard.json --datasets 1000,20000 --gate
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const BASELINES = path.join(ROOT, "perf-metrics", "rune-scorecard-baselines.json");
const SHELL_SRC = path.join(ROOT, "apps", "desktop-rune", "src");

/** 本地写路径静态守卫：写成功后不得回退到全量重算/整表重建。 */
const DIRECT_SOURCE_GUARDS = [
  {
    file: "service.rs",
    func: "remove_tasks_tracked",
    require: [/swap_remove/, /apply_count_delta/],
    forbid: [/tasks\.retain\(/, /task_by_id\.clear\(/, /recompute_counts\(/],
    reason: "本地删除必须 O(1) swap_remove + 增量计数，不得 retain 全表搬移/重建下标/全量重算",
  },
  {
    file: "service.rs",
    func: "patch_from_detail",
    require: [/apply_detail_row/, /apply_detail_projections/],
    forbid: [/recompute_counts\(/],
    reason: "单任务详情 patch 必须增量计数，不得全量 recompute_counts",
  },
  {
    file: "service.rs",
    func: "patch_tasks_from_details",
    require: [/apply_detail_row/, /apply_detail_projections/],
    forbid: [/recompute_counts\(/],
    reason: "批量详情 patch 必须增量计数，不得全量 recompute_counts",
  },
  {
    file: "service.rs",
    func: "patch_and_upsert_details",
    require: [/apply_detail_row/, /apply_detail_projections/],
    forbid: [/recompute_counts\(/],
    reason: "完成写合并 patch 必须增量计数，不得全量 recompute_counts",
  },
  {
    file: "service.rs",
    func: "patch_and_remove_details",
    require: [/apply_detail_row/, /apply_detail_projections/],
    forbid: [/recompute_counts\(/],
    reason: "完成撤销 patch 必须增量计数，不得全量 recompute_counts",
  },
  {
    file: "service.rs",
    func: "upsert_from_detail",
    require: [/apply_detail_row/, /apply_detail_projections/],
    forbid: [/recompute_counts\(/],
    reason: "新建/恢复局部收敛必须增量计数，不得全量 recompute_counts",
  },
];

const SOURCE_REQUIRES = [
  {
    file: "logic.rs",
    needles: [
      "pub struct TaskCountFact",
      "pub struct TaskCountDelta",
      "pub fn task_count_delta(",
      "pub fn refresh_task_ref(",
      "pub fn contains_ci(",
    ],
    reason: "缺少增量计数/基线行刷新/大小写不敏感匹配原语（logic.rs）",
  },
  {
    file: "service.rs",
    needles: [
      "pub fn search_matching_indices(",
      "TaskSearchIndex::build(",
      "search.remove_task(",
      "replace_task_texts(",
      "pub async fn stats_aggregate_with_index(",
      "search_index: None",
    ],
    reason: "Snapshot/服务层未接线关键词倒排索引与统计增量索引",
  },
  {
    file: "search_index.rs",
    needles: [
      "HashMap<u64, V, BuildHasherDefault<GramHasher>>",
      "GramMap<Vec<u32>>",
      "slot_for_index",
      "index_for_slot",
      "free_slots",
      "task_grams_into",
      "GramHasher",
    ],
    reason: "search_index.rs 缺少槽位化压缩实现（posting 必须存 u32 槽位并复用 grams 缓冲、构建/查询用轻量 u64 哈希）",
  },
  {
    file: "state.rs",
    needles: [
      "base_dirty_ids",
      "base_needs_full",
      "count_dirty",
      "refresh_task_ref(",
      "remove_tasks_tracked(",
      "snapshot.today_load.clone()",
      "search_matching_indices(",
      "pub stats_index:",
      "record_stats_changes(",
      "apply_task_change(",
    ],
    reason: "State 未接线增量基线行/计数/删除同步/关键词索引/统计增量路径",
  },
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
  for (const require of SOURCE_REQUIRES) {
    let source;
    try {
      source = fs.readFileSync(path.join(SHELL_SRC, require.file), "utf8");
    } catch (error) {
      errors.push(`源码守卫读不到 ${require.file}: ${error.message}`);
      continue;
    }
    for (const needle of require.needles) {
      if (!source.includes(needle)) {
        errors.push(`${require.reason}（缺 ${needle}）`);
      }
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
    console.error(`RUNE_SCORECARD_SELFTEST_FAIL failed=${failed}`);
    process.exit(1);
  }
  console.log("RUNE_SCORECARD_SELFTEST_OK");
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
    console.log(`RUNE_SCORECARD_RECORDED datasets=${Object.keys(result.datasets ?? {}).join(",")}`);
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
      console.error(`\nRUNE_SCORECARD_FAIL errors=${errors.length}`);
      process.exit(1);
    }
    console.log(`RUNE_SCORECARD_OK datasets=${datasets.join(",")}`);
  } else if (errors.length > 0) {
    for (const error of errors) console.log(`WARN  ${error}`);
  }
}

main();
