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
  "startupMs_100k",
  "wsMB_100k",
  "idleCpuS5s",
  "idleCpuS5s_50k",
  "idleCpuS5s_100k",
  "exeMB",
  "installerMB",
];

// 阈值上界写死在 gate：允许按实测收紧，但绝不能把「已知不可用」的读数
// （50k 跨壳数据集曾 idle 4.9s/5s）当成通过线放宽。
const HARD_LIMITS = {
  startupMs_20k: 700,
  startupMs_50k: 1200,
  startupMs_100k: 1500,
  wsMB_20k: 220,
  wsMB_50k: 260,
  wsMB_100k: 280,
  privateMB_20k: 200,
  idleCpuS5s: 0.5,
  idleCpuS5s_50k: 1.5,
  idleCpuS5s_100k: 1.5,
  exeMB: 85,
  installerMB: 20,
};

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

// 交互场景门禁（`apps/desktop-rune/examples/perf_interact.rs` 产出）：
// HeadlessStepper 虚拟时钟下的 tap/scroll 帧 update p95，防「点击卡顿」被首屏
// 读数掩盖。真机探针不是 CI 步骤，这里与启动/内存同口径只校验落盘读数。
const INTERACTION_REQUIRED = [
  "idleUpdateP95Ms",
  "tapBoardUpdateP95Ms",
  "tapListUpdateP95Ms",
  "scrollUpdateP95Ms",
  "openTaskUpdateP95Ms",
];
const INTERACTION_HARD_LIMITS = {
  idleUpdateP95Ms: 16.7,
  tapBoardUpdateP95Ms: 50,
  tapListUpdateP95Ms: 50,
  scrollUpdateP95Ms: 50,
  openTaskUpdateP95Ms: 50,
};
const INTERACTION_KEYS = {
  idle: "idleUpdateP95Ms",
  "tap-board": "tapBoardUpdateP95Ms",
  "tap-list": "tapListUpdateP95Ms",
  "scroll-list": "scrollUpdateP95Ms",
  "open-task": "openTaskUpdateP95Ms",
};

const recordIndex = process.argv.indexOf("--record-interaction");
if (recordIndex >= 0) {
  const file = process.argv[recordIndex + 1];
  if (!file) {
    console.error("::error::--record-interaction 需要 perf_interact JSON 路径");
    process.exit(1);
  }
  const payload = JSON.parse(fs.readFileSync(path.resolve(process.cwd(), file), "utf8"));
  const interactionMeasured = {};
  for (const scenario of payload.scenarios ?? []) {
    const key = INTERACTION_KEYS[scenario.name];
    if (key && Number.isFinite(scenario.update_p95)) {
      interactionMeasured[key] = Math.round(scenario.update_p95 * 1000) / 1000;
    }
  }
  rune.interaction = {
    measuredAt: new Date().toISOString().slice(0, 10),
    measured: interactionMeasured,
    thresholds: rune.interaction?.thresholds ?? {
      idleUpdateP95Ms: 8,
      tapBoardUpdateP95Ms: 33,
      tapListUpdateP95Ms: 33,
      scrollUpdateP95Ms: 33,
      openTaskUpdateP95Ms: 33,
    },
    $measuredSource: `apps/desktop-rune/examples/perf_interact.rs（HeadlessStepper 虚拟时钟 ${payload.size?.join("x") ?? "?"} @ ${payload.fps ?? "?"}fps；update_ms p95，不含 GPU present）`,
  };
  fs.writeFileSync(BASELINES, JSON.stringify(baseline, null, 2) + "\n");
  console.log(`RUNE_INTERACTION_RECORDED ${JSON.stringify(interactionMeasured)}`);
  process.exit(0);
}

// 呈现延迟门禁（`apps/desktop-rune/scripts/present_probe.py` 产出）：
// 真窗 input_to_present p50/p95/max（含 60Hz 等待），记录趋势防 GPU/Mica 路径退化。
const PRESENT_REQUIRED = ["p50Ms", "p95Ms", "maxMs"];
const PRESENT_HARD_LIMITS = { p50Ms: 16.7, p95Ms: 33.4, maxMs: 120 };
const presentRecordIndex = process.argv.indexOf("--record-present");
if (presentRecordIndex >= 0) {
  const file = process.argv[presentRecordIndex + 1];
  if (!file) {
    console.error("::error::--record-present 需要 present_probe JSON 路径");
    process.exit(1);
  }
  const payload = JSON.parse(fs.readFileSync(path.resolve(process.cwd(), file), "utf8"));
  const presentMeasured = {
    p50Ms: payload.p50_ms,
    p95Ms: payload.p95_ms,
    maxMs: payload.max_ms,
  };
  rune.present = {
    measuredAt: new Date().toISOString().slice(0, 10),
    measured: presentMeasured,
    thresholds: rune.present?.thresholds ?? { p50Ms: 12, p95Ms: 30, maxMs: 60 },
    $measuredSource: `apps/desktop-rune/scripts/present_probe.py（${payload.samples ?? "?"} samples；input_to_present p50/p95/max，含 60Hz 等待；${payload.exe ? "release tooling" : "?"}）`,
  };
  fs.writeFileSync(BASELINES, JSON.stringify(baseline, null, 2) + "\n");
  console.log(`RUNE_PRESENT_RECORDED ${JSON.stringify(presentMeasured)}`);
  process.exit(0);
}

if (!rune.measuredAt) errors.push("rune.measuredAt 为空：无法判断基线采样日期");
if (!rune.$measuredSource) errors.push("rune.$measuredSource 为空：必须写明数据来源");

const interaction = rune.interaction;
if (!interaction || typeof interaction !== "object") {
  errors.push("rune.interaction 段缺失：交互场景门禁没有基线");
} else {
  if (!interaction.measuredAt) errors.push("rune.interaction.measuredAt 为空");
  if (!interaction.$measuredSource) errors.push("rune.interaction.$measuredSource 为空");
  const interactionMeasured = interaction.measured ?? {};
  const interactionThresholds = interaction.thresholds ?? {};
  for (const key of INTERACTION_REQUIRED) {
    if (typeof interactionMeasured[key] !== "number" || !Number.isFinite(interactionMeasured[key])) {
      errors.push(`interaction.measured.${key} 缺失或非数值`);
    }
  }
  for (const [key, limit] of Object.entries(interactionThresholds)) {
    if (typeof limit !== "number" || !Number.isFinite(limit)) continue;
    const cap = INTERACTION_HARD_LIMITS[key];
    if (typeof cap === "number" && limit > cap) {
      errors.push(`interaction.thresholds.${key}=${limit} 超过硬上界 ${cap}`);
    }
    const value = interactionMeasured[key];
    if (typeof value !== "number" || !Number.isFinite(value)) {
      errors.push(`interaction.thresholds.${key} 有阈值但 measured 缺读数`);
    } else if (value > limit) {
      errors.push(`interaction.measured.${key}=${value} 超过阈值 ${limit}`);
    }
  }
}

const present = rune.present;
if (!present || typeof present !== "object") {
  errors.push("rune.present 段缺失：呈现延迟趋势门禁没有基线");
} else {
  if (!present.measuredAt) errors.push("rune.present.measuredAt 为空");
  if (!present.$measuredSource) errors.push("rune.present.$measuredSource 为空");
  const presentMeasured = present.measured ?? {};
  const presentThresholds = present.thresholds ?? {};
  for (const key of PRESENT_REQUIRED) {
    if (typeof presentMeasured[key] !== "number" || !Number.isFinite(presentMeasured[key])) {
      errors.push(`present.measured.${key} 缺失或非数值`);
    }
  }
  for (const [key, limit] of Object.entries(presentThresholds)) {
    if (typeof limit !== "number" || !Number.isFinite(limit)) continue;
    const cap = PRESENT_HARD_LIMITS[key];
    if (typeof cap === "number" && limit > cap) {
      errors.push(`present.thresholds.${key}=${limit} 超过硬上界 ${cap}`);
    }
    const value = presentMeasured[key];
    if (typeof value !== "number" || !Number.isFinite(value)) {
      errors.push(`present.thresholds.${key} 有阈值但 measured 缺读数`);
    } else if (value > limit) {
      errors.push(`present.measured.${key}=${value} 超过阈值 ${limit}`);
    }
  }
}

for (const key of REQUIRED) {
  if (typeof measured[key] !== "number" || !Number.isFinite(measured[key])) {
    errors.push(`measured.${key} 缺失或非数值`);
  }
}

for (const [key, limit] of Object.entries(thresholds)) {
  if (typeof limit !== "number" || !Number.isFinite(limit)) continue;
  const cap = HARD_LIMITS[key];
  if (typeof cap === "number" && limit > cap) {
    errors.push(`thresholds.${key}=${limit} 超过 gate 硬上界 ${cap}（不允许放宽）`);
  }
  const value = measured[key];
  if (typeof value !== "number" || !Number.isFinite(value)) {
    errors.push(`thresholds.${key} 有阈值但 measured 缺读数`);
  } else if (value > limit) {
    errors.push(`measured.${key}=${value} 超过阈值 ${limit}`);
  }
}

// 20k/50k/100k 三档必须齐：只留 20k 会把 50k/100k 退化解读成通过。
for (const [label, keys] of [
  ["20k", ["startupMs_20k", "wsMB_20k"]],
  ["50k", ["startupMs_50k", "wsMB_50k"]],
  ["100k", ["startupMs_100k", "wsMB_100k"]],
]) {
  const missing = keys.filter((key) => typeof measured[key] !== "number");
  if (missing.length > 0) errors.push(`${label} 数据集缺 ${missing.join(" / ")}`);
}

const fmt = (key, unit = "") =>
  typeof measured[key] === "number" ? `${measured[key]}${unit}` : "—";
const interactionMeasured = rune.interaction?.measured ?? {};
const interactionSummary = INTERACTION_REQUIRED.map((key) => {
  const short = key.replace("UpdateP95Ms", "");
  return `${short} ${typeof interactionMeasured[key] === "number" ? Math.round(interactionMeasured[key] * 10) / 10 : "—"}ms`;
}).join(" · ");
const presentMeasuredSummary = rune.present?.measured ?? {};
const presentSummary = `p50 ${presentMeasuredSummary.p50Ms ?? "—"}/p95 ${presentMeasuredSummary.p95Ms ?? "—"}/max ${presentMeasuredSummary.maxMs ?? "—"}ms`;
const summary =
  `20k ${fmt("startupMs_20k", "ms")}/${fmt("wsMB_20k", "MB")} · ` +
  `50k ${fmt("startupMs_50k", "ms")}/${fmt("wsMB_50k", "MB")} · ` +
  `100k ${fmt("startupMs_100k", "ms")}/${fmt("wsMB_100k", "MB")} · ` +
  `idle ${fmt("idleCpuS5s", "s/5s")} · idle50k ${fmt("idleCpuS5s_50k", "s/5s")} · ` +
  `idle100k ${fmt("idleCpuS5s_100k", "s/5s")} · exe ${fmt("exeMB", "MB")}/installer ${fmt("installerMB", "MB")} · ` +
  `交互 ${interactionSummary} · 呈现 ${presentSummary}`;

if (errors.length > 0) {
  for (const error of errors) console.error(`::error::${error}`);
  console.error(`\nRUNE_GATE_FAILED（${errors.length} 项）`);
  process.exit(GATE ? 1 : 0);
}

console.log(
  `RUNE_GATE_OK（${REQUIRED.length + INTERACTION_REQUIRED.length + PRESENT_REQUIRED.length} 项）${summary}`,
);
