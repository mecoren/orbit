#!/usr/bin/env node
/**
 * GPUI 桌面壳性能基线门禁（零依赖，CI 可跑）
 *
 * 为什么需要它：GPUI 的真机探针 `apps/desktop-gpui/scripts/perf-probe.ps1`
 * 依赖 Windows 交互桌面，不能进 ubuntu CI；但 `baselines.json#gpui` 一旦
 * 被手改松或漏记 measured，性能回归就会静默通过。本脚本把「基线是否仍在
 * 阈值内」变成可静态复算的判据：
 *
 * - thresholds 是拦停值（--gate 下超标 exit 1）；
 * - targets 只报差距，不拦（与 baselines.json 的全局口径一致）；
 * - 20k/50k/100k 三档 + 隐藏/唤醒 + 包体必须同时有 measured，防止只留
 *   一个好看的 20k 数字。
 *
 * 用法：
 *   node perf-metrics/gpui-gate.mjs            # 打印读数，恒 exit 0
 *   node perf-metrics/gpui-gate.mjs --gate     # 缺项/超阈值 exit 1
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const BASELINES = path.join(ROOT, "perf-metrics", "baselines.json");
const GATE = process.argv.slice(2).includes("--gate");

const REQUIRED = [
  "startupMs_20k",
  "startupMs_50k",
  "idleCpuPct",
  "rssMB_hidden",
  "renderUs_p95",
  "wsMB_20k",
  "wsMB_50k",
  "wsMB_100k",
  "renderUs_p95_100k",
  "wakeMs",
  "exeMB",
  "installerMB",
];

let baseline;
try {
  baseline = JSON.parse(fs.readFileSync(BASELINES, "utf8"));
} catch (error) {
  console.error(`::error::读不到 ${path.relative(ROOT, BASELINES)}: ${error.message}`);
  process.exit(1);
}

const gpui = baseline.gpui;
if (!gpui || typeof gpui !== "object") {
  console.error("::error::baselines.json 缺少 gpui 段");
  process.exit(1);
}

const measured = gpui.measured ?? {};
const thresholds = gpui.thresholds ?? {};
const targets = gpui.targets ?? {};
const errors = [];

if (!gpui.measuredAt) {
  errors.push("gpui.measuredAt 为空：无法判断基线采样日期");
}
if (!gpui.$measuredSource) {
  errors.push("gpui.$measuredSource 为空：必须写明数据来源文档/命令");
}

for (const key of REQUIRED) {
  if (typeof measured[key] !== "number" || !Number.isFinite(measured[key])) {
    errors.push(`measured.${key} 缺失或非数值`);
  }
}

for (const [key, limit] of Object.entries(thresholds)) {
  if (typeof limit !== "number" || !Number.isFinite(limit)) continue;
  const value = measured[key];
  if (typeof value !== "number" || !Number.isFinite(value)) {
    errors.push(`thresholds.${key} 有阈值但 measured 缺读数`);
  } else if (value > limit) {
    errors.push(`measured.${key}=${value} 超过阈值 ${limit}`);
  }
}

// 三档必须齐：只留 20k 会把 50k/100k 的退化解读成通过。
for (const [label, keys] of [
  ["20k", ["startupMs_20k", "wsMB_20k"]],
  ["50k", ["startupMs_50k", "wsMB_50k"]],
  ["100k", ["wsMB_100k", "renderUs_p95_100k"]],
]) {
  const missing = keys.filter((key) => typeof measured[key] !== "number");
  if (missing.length > 0) {
    errors.push(`${label} 数据集缺 ${missing.join(" / ")}`);
  }
}

const fmt = (key, unit = "") =>
  typeof measured[key] === "number" ? `${measured[key]}${unit}` : "—";
const targetGaps = [];
for (const [key, target] of Object.entries(targets)) {
  const value = measured[key];
  if (typeof value !== "number") continue;
  if (value > target) targetGaps.push(`${key}=${value}>${target}`);
}

const summary =
  `20k ${fmt("startupMs_20k", "ms")}/${fmt("wsMB_20k", "MB")} · ` +
  `50k ${fmt("startupMs_50k", "ms")}/${fmt("wsMB_50k", "MB")} · ` +
  `100k ${fmt("wsMB_100k", "MB")}/${fmt("renderUs_p95_100k", "ms")} · ` +
  `p95 ${fmt("renderUs_p95", "ms")} · 隐藏 ${fmt("rssMB_hidden", "MB")}/${fmt("wakeMs", "ms")} · ` +
  `exe ${fmt("exeMB", "MB")}/installer ${fmt("installerMB", "MB")}`;

if (errors.length > 0) {
  for (const error of errors) console.error(`::error::${error}`);
  console.error(`\nGPUI_GATE_FAILED（${errors.length} 项）`);
  process.exit(GATE ? 1 : 0);
}

console.log(`GPUI_GATE_OK（${REQUIRED.length} 项）${summary}`);
if (targetGaps.length > 0) {
  // targets 是「期望值」，可以不过；只提示，不拦。
  console.log(`targetGaps: ${targetGaps.join(", ")}`);
}
