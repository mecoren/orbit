#!/usr/bin/env node
/**
 * Rune 桌面壳性能基线门禁（零依赖，CI 可跑）。
 *
 * 背景：Rune 的 `apps/desktop-rune/scripts/perf-probe.ps1` 依赖 Windows 交互桌面，
 * 不能进 ubuntu CI。本脚本只校验 `baselines.json#rune` 的「读数齐全 + 不超阈值」，
 * 防止手改松阈值或漏记 measured 让回归静默通过。
 *
 * 用法：
 *   node perf-metrics/rune-gate.mjs          # 打印读数，恒 exit 0
 *   node perf-metrics/rune-gate.mjs --gate   # 缺项/超阈值 exit 1
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const BASELINES = path.join(ROOT, "perf-metrics", "baselines.json");
const GATE = process.argv.slice(2).includes("--gate");

const REQUIRED = [
  "startupMs_20k",
  "wsMB_20k",
  "privateMB_20k",
  "startupMs_50k",
  "wsMB_50k",
  "idleCpuS5s",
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

const rune = baseline.rune;
if (!rune || typeof rune !== "object") {
  console.error("::error::baselines.json 缺少 rune 段");
  process.exit(1);
}

const measured = rune.measured ?? {};
const thresholds = rune.thresholds ?? {};
const errors = [];

if (!rune.measuredAt) errors.push("rune.measuredAt 为空：无法判断基线采样日期");
if (!rune.$measuredSource) errors.push("rune.$measuredSource 为空：必须写明数据来源");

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

// 20k/50k 两档必须齐：只留 20k 会把 50k 退化解读成通过。
for (const [label, keys] of [
  ["20k", ["startupMs_20k", "wsMB_20k"]],
  ["50k", ["startupMs_50k", "wsMB_50k"]],
]) {
  const missing = keys.filter((key) => typeof measured[key] !== "number");
  if (missing.length > 0) errors.push(`${label} 数据集缺 ${missing.join(" / ")}`);
}

const fmt = (key, unit = "") =>
  typeof measured[key] === "number" ? `${measured[key]}${unit}` : "—";
const summary =
  `20k ${fmt("startupMs_20k", "ms")}/${fmt("wsMB_20k", "MB")} · ` +
  `50k ${fmt("startupMs_50k", "ms")}/${fmt("wsMB_50k", "MB")} · ` +
  `idle ${fmt("idleCpuS5s", "s/5s")} · exe ${fmt("exeMB", "MB")}/installer ${fmt("installerMB", "MB")}`;

if (errors.length > 0) {
  for (const error of errors) console.error(`::error::${error}`);
  console.error(`\nRUNE_GATE_FAILED（${errors.length} 项）`);
  process.exit(GATE ? 1 : 0);
}

console.log(`RUNE_GATE_OK（${REQUIRED.length} 项）${summary}`);
