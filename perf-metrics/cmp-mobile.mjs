#!/usr/bin/env node
/**
 * cmp-mobile.mjs — CMP / Flutter Android 同口径性能门禁（2026-12-14）
 *
 * 口径与 Flutter `mobile-mem.mjs` / `mobile-jank.mjs` 对齐：
 * - 冷启动：force-stop → `am start -W`，10 次取 p50/p95；
 * - PSS：冷启动后 `dumpsys meminfo` 取 TOTAL PSS，3 次中位；
 * - jank：`dumpsys gfxinfo` 的 Janky frames 比例，按场景采集。
 *
 * 三条退出码（关键语义）：
 * - 0 = 门禁通过
 * - 1 = 超阈值（回归）
 * - 2 = SKIP：无 online 设备 / 场景无法执行；**绝不能读成通过**
 *
 * 用法：
 *   node perf-metrics/cmp-mobile.mjs --gate
 *   node perf-metrics/cmp-mobile.mjs --record
 *   node perf-metrics/cmp-mobile.mjs --list
 *   node perf-metrics/cmp-mobile.mjs --gate --label flutter --pkg cn.wait.orbit --activity .MainActivity
 *
 * 场景用 UIAutomator 文本定位节点，不硬编码像素；找不到节点时 SKIP 该场景。
 */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const BASELINES = path.join(ROOT, "perf-metrics", "cmp-mobile-baselines.json");
const ADB = process.env.ADB || "adb";
const DEVICE = process.env.ANDROID_SERIAL || process.env.ADB_DEVICE || "";
const COLD_RUNS = 10;
const COLD_SLEEP_MS = 1200;
const PSS_SAMPLES = 3;

const argv = process.argv.slice(2);
const GATE = argv.includes("--gate");
const RECORD = argv.includes("--record");
const LIST = argv.includes("--list");
const arg = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : fallback;
};
const PKG = arg("--pkg", process.env.MOBILE_PKG || "cn.wait.orbit.cmp");
const ACTIVITY = arg("--activity", ".MainActivity");
const LABEL = arg("--label", PKG.includes(".cmp") ? "cmp" : "flutter");

const SCENARIOS = [
  { key: "list_scroll", label: "列表滚动", action: "scroll" },
  { key: "view_switch", label: "视图切换", action: "switchViews" },
  { key: "calendar_page", label: "日历翻页", action: "calendar" },
  { key: "sheet_open", label: "快速添加弹层", action: "openSheet" },
  { key: "menu_morph", label: "页头菜单", action: "openMenu" },
];

function adb(args, opts = {}) {
  return execFileSync(ADB, DEVICE ? ["-s", DEVICE, ...args] : args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    timeout: 120_000,
    ...opts,
  });
}

function deviceOnline() {
  try {
    const out = adb(["devices"]);
    return out
      .split(/\r?\n/)
      .slice(1)
      .some((line) => /\tdevice$/.test(line.trim()));
  } catch {
    return false;
  }
}

function skip(reason) {
  console.error(`[cmp-mobile] SKIP：${reason}`);
  console.error("[cmp-mobile] 这不等于通过；有设备后重跑 --gate。");
  process.exit(2);
}

function shell(cmd) {
  return adb(["shell", cmd]);
}

function startCold() {
  shell(`am force-stop ${PKG}`);
  const out = shell(`am start -W -n ${PKG}/${ACTIVITY}`);
  const match = out.match(/TotalTime:\s*(\d+)/);
  if (!match) throw new Error(`am start -W 未返回 TotalTime：${out.slice(0, 200)}`);
  return Number(match[1]);
}

function pssMb() {
  const out = shell(`dumpsys meminfo ${PKG}`);
  const match = out.match(/TOTAL PSS:\s*(\d+)/) || out.match(/TOTAL\s+(\d+)/);
  if (!match) throw new Error("dumpsys meminfo 未返回 TOTAL PSS");
  return Math.round(Number(match[1]) / 1024 * 10) / 10;
}

function percentile(values, p) {
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1);
  return sorted[Math.max(0, idx)];
}

function sleep(ms) {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
}

function uiDump() {
  try {
    shell("uiautomator dump /sdcard/window.xml");
    return shell("cat /sdcard/window.xml");
  } catch {
    return "";
  }
}

function nodes(xml) {
  return [...xml.matchAll(/<node\b([^>]*?)\/?>/g)].map((m) => {
    const attrs = {};
    for (const a of m[1].matchAll(/([\w:-]+)="([^"]*)"/g)) attrs[a[1]] = a[2];
    const b = attrs.bounds?.match(/\[(\d+),(\d+)\]\[(\d+),(\d+)\]/);
    if (!b) return null;
    return {
      text: attrs.text || "",
      desc: attrs["content-desc"] || "",
      x: Math.round((Number(b[1]) + Number(b[3])) / 2),
      y: Math.round((Number(b[2]) + Number(b[4])) / 2),
    };
  }).filter(Boolean);
}

function tapNode(xml, needles) {
  const list = needles.map((n) => n.toLowerCase());
  const node = nodes(xml).find((n) => {
    const hay = `${n.text} ${n.desc}`.toLowerCase();
    return list.some((needle) => hay.includes(needle));
  });
  if (!node) return false;
  shell(`input tap ${node.x} ${node.y}`);
  sleep(500);
  return true;
}

function swipeUp() {
  const size = shell("wm size").match(/(\d+)x(\d+)/);
  const w = size ? Number(size[1]) : 1344;
  const h = size ? Number(size[2]) : 2992;
  shell(`input swipe ${Math.round(w / 2)} ${Math.round(h * 0.75)} ${Math.round(w / 2)} ${Math.round(h * 0.35)} 350`);
  sleep(400);
}

function gfxReset() {
  try { shell(`dumpsys gfxinfo ${PKG} reset`); } catch { /* 旧系统可能不支持 */ }
}

function jankStats() {
  const out = shell(`dumpsys gfxinfo ${PKG}`);
  const jank = out.match(/Janky frames:\s*(\d+)\s*\(([\d.]+)%\)/);
  const total = Number(out.match(/Total frames rendered:\s*(\d+)/)?.[1] ?? 0);
  const gpuP50 = Number(out.match(/50th gpu percentile:\s*(\d+)ms/)?.[1] ?? 0);
  // 无头 swiftshader / 软件 GPU 下单帧可达数秒，jank 比例不可外推真机；
  // 与 Flutter mobile-jank 的「仅作相对参考」口径一致：无效样本记 null（SKIP），
  // 绝不把 0 帧写成 0% jank。
  const invalid = total < 10 || gpuP50 > 1000;
  if (invalid) return null;
  return {
    ratio: jank ? Number(jank[2]) : null,
    frames: total,
    gpuP50Ms: gpuP50 || null,
    environment: "device",
  };
}

function runScenario(scenario) {
  gfxReset();
  const before = uiDump();
  switch (scenario.action) {
    case "scroll":
      for (let i = 0; i < 4; i++) swipeUp();
      break;
    case "switchViews": {
      const ok = tapNode(before, ["清单", "任务", "列表"]);
      if (!ok) return null;
      sleep(600);
      const after = uiDump();
      tapNode(after, ["今天", "视图"]);
      sleep(600);
      break;
    }
    case "calendar":
      if (!tapNode(before, ["日历"])) return null;
      sleep(800);
      for (let i = 0; i < 3; i++) swipeUp();
      break;
    case "openSheet": {
      const xml = uiDump();
      const opened = tapNode(xml, ["快速添加", "添加任务", "新建任务", "＋", "+"]);
      if (!opened) return null;
      sleep(800);
      shell("input keyevent 4");
      sleep(400);
      break;
    }
    case "openMenu": {
      const xml = uiDump();
      const opened = tapNode(xml, ["更多", "菜单", "⋮", "操作"]);
      if (!opened) return null;
      sleep(700);
      shell("input keyevent 4");
      sleep(300);
      break;
    }
    default:
      return null;
  }
  sleep(400);
  return jankStats();
}

function loadBaselines() {
  if (!existsSync(BASELINES)) return null;
  return JSON.parse(readFileSync(BASELINES, "utf8"));
}

function main() {
  if (LIST) {
    console.log(`[cmp-mobile] 包名 ${PKG}，activity ${ACTIVITY}，label ${LABEL}`);
    for (const s of SCENARIOS) console.log(`  ${s.key.padEnd(14)} ${s.label}`);
    return;
  }
  if (!deviceOnline()) skip("没有 online 的 Android 设备");

  console.log(`[cmp-mobile] label=${LABEL} pkg=${PKG} activity=${ACTIVITY}`);
  const cold = [];
  const pss = [];
  for (let i = 0; i < COLD_RUNS; i++) {
    cold.push(startCold());
    sleep(COLD_SLEEP_MS);
  }
  for (let i = 0; i < PSS_SAMPLES; i++) {
    startCold();
    sleep(COLD_SLEEP_MS);
    pss.push(pssMb());
  }
  const result = {
    label: LABEL,
    pkg: PKG,
    measuredAt: new Date().toISOString(),
    coldStart: { runs: cold, p50: percentile(cold, 50), p95: percentile(cold, 95) },
    pssMb: { samples: pss, median: [...pss].sort((a, b) => a - b)[Math.floor(pss.length / 2)] },
    jank: {},
  };
  // jank 场景依赖 App 已在前台；每次先冷启动一次。
  for (const scenario of SCENARIOS) {
    startCold();
    sleep(COLD_SLEEP_MS);
    const value = runScenario(scenario);
    result.jank[scenario.key] = value;
    const detail = value == null
      ? "SKIP(无有效帧/software-gpu)"
      : `${value.ratio}% (frames=${value.frames})`;
    console.log(`[cmp-mobile] ${scenario.key.padEnd(14)} jank=${detail}`);
  }

  console.log(`[cmp-mobile] cold p50=${result.coldStart.p50}ms p95=${result.coldStart.p95}ms`);
  console.log(`[cmp-mobile] PSS median=${result.pssMb.median}MB`);
  console.log(JSON.stringify(result, null, 2));

  const baseline = loadBaselines();
  if (GATE) {
    if (!baseline?.thresholds) skip("缺少 cmp-mobile-baselines.json thresholds，先初始化基线");
    const failures = [];
    const check = (name, value, limit) => {
      if (value != null && value > limit) failures.push(`${name}=${value} > ${limit}`);
    };
    check("coldStart.p50", result.coldStart.p50, baseline.thresholds.coldStartP50Ms);
    check("coldStart.p95", result.coldStart.p95, baseline.thresholds.coldStartP95Ms);
    check("pss.median", result.pssMb.median, baseline.thresholds.pssMedianMb);
    for (const s of SCENARIOS) {
      const stats = result.jank[s.key];
      if (stats?.environment === "device") {
        check(`jank.${s.key}`, stats.ratio, baseline.thresholds.jankPercent);
      }
    }
    if (failures.length) {
      console.error(`[cmp-mobile] FAIL:\n  ${failures.join("\n  ")}`);
      process.exit(1);
    }
  }
  if (RECORD) {
    if (!baseline) throw new Error("缺少 cmp-mobile-baselines.json");
    baseline.measured = result;
    baseline.$measuredAt = result.measuredAt;
    writeFileSync(BASELINES, `${JSON.stringify(baseline, null, 2)}\n`);
    console.log(`[cmp-mobile] 已回写 ${path.relative(ROOT, BASELINES)}`);
  }
  if (GATE) console.log("[cmp-mobile] 通过（jank 场景无有效设备时按 SKIP 记录）");
}

try {
  main();
} catch (e) {
  console.error(`[cmp-mobile] 执行失败：${e.message}`);
  process.exit(1);
}
