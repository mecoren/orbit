#!/usr/bin/env node
/**
 * cmp-mobile.mjs — CMP / Flutter Android 同口径性能门禁（2026-12-14，R29 fail-closed 加固）
 *
 * 口径与 Flutter `mobile-mem.mjs` / `mobile-jank.mjs` 对齐：
 * - 冷启动：force-stop → `am start -W`，10 次取 p50/p95；
 * - 热启动：HOME 后 `am start -W`，5 次取 p50/p95（响应速度参考）；
 * - PSS：冷启动后 `dumpsys meminfo` 取 TOTAL PSS，3 次中位；
 * - jank：`dumpsys gfxinfo` 的 Janky frames 比例 + 帧耗时百分位，按场景采集。
 *
 * 三条退出码（关键语义）：
 * - 0 = 门禁通过（全部阈值存在且实测达标；jank 无有效样本需显式 `--allow-jank-skip`）
 * - 1 = 超阈值 / 阈值缺失 / 指标缺失（回归）
 * - 2 = SKIP：无 online 设备 / jank 无有效样本且未 allow；**绝不能读成通过**
 *
 * 用法：
 *   node perf-metrics/cmp-mobile.mjs --gate
 *   node perf-metrics/cmp-mobile.mjs --gate --allow-jank-skip --record
 *   node perf-metrics/cmp-mobile.mjs --record
 *   node perf-metrics/cmp-mobile.mjs --list
 *   node perf-metrics/cmp-mobile.mjs --self-test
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
let DEVICE = process.env.ANDROID_SERIAL || process.env.ADB_DEVICE || "";
const COLD_RUNS = 10;
const WARM_RUNS = 5;
const COLD_SLEEP_MS = 1200;
const PSS_SAMPLES = 3;

const argv = process.argv.slice(2);
const GATE = argv.includes("--gate");
const RECORD = argv.includes("--record");
const LIST = argv.includes("--list");
const SELF_TEST = argv.includes("--self-test");
const ALLOW_JANK_SKIP = argv.includes("--allow-jank-skip");
const arg = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : fallback;
};
const PKG = arg("--pkg", process.env.MOBILE_PKG || "cn.wait.orbit.cmp");
const ACTIVITY = arg("--activity", ".MainActivity");
const LABEL = arg("--label", PKG.includes(".cmp") ? "cmp" : "flutter");
const EXPECT_VERSION = arg("--expect-version", process.env.ORBIT_CMP_EXPECT_VERSION || "");
const EXPECT_CODE = arg("--expect-code", process.env.ORBIT_CMP_EXPECT_CODE || "");

const SCENARIOS = [
  { key: "list_scroll", label: "列表滚动", action: "scroll" },
  { key: "view_switch", label: "视图切换", action: "switchViews" },
  { key: "calendar_page", label: "日历翻页", action: "calendar" },
  { key: "sheet_open", label: "快速添加弹层", action: "openSheet" },
  { key: "menu_morph", label: "页头菜单", action: "openMenu" },
];

const REQUIRED_THRESHOLDS = [
  "coldStartP50Ms",
  "coldStartP95Ms",
  "warmStartP50Ms",
  "warmStartP95Ms",
  "pssMedianMb",
  "jankPercent",
];

let SOFTWARE_GPU = false;

/** 纯函数：阈值/指标 fail-closed 判定（不依赖 adb，供 --self-test 与主流程共用）。 */
export function evaluatePerformanceGate({
  measured,
  thresholds,
  allowJankSkip = false,
  expectedVersion = "",
  expectedCode = "",
}) {
  if (!thresholds) return { code: 1, failures: ["thresholds 缺失（门禁配置不可缺失）"], skipped: [], jankMeasured: 0 };
  const failures = [];
  const skipped = [];
  if (expectedVersion && measured?.environment?.versionName !== String(expectedVersion)) {
    failures.push(
      `安装包 versionName=${measured?.environment?.versionName || "(空)"} ≠ 期望 ${expectedVersion}`,
    );
  }
  if (expectedCode && String(measured?.environment?.versionCode ?? "") !== String(expectedCode)) {
    failures.push(
      `安装包 versionCode=${measured?.environment?.versionCode || "(空)"} ≠ 期望 ${expectedCode}`,
    );
  }
  const limitOf = (key) => {
    const value = thresholds[key];
    if (typeof value !== "number" || !Number.isFinite(value)) {
      failures.push(`threshold 缺失/非法: ${key}`);
      return null;
    }
    return value;
  };
  const check = (name, value, key) => {
    const limit = limitOf(key);
    if (limit == null) return;
    if (typeof value !== "number" || !Number.isFinite(value)) {
      failures.push(`${name} 缺失/非法: ${String(value)}`);
      return;
    }
    if (value > limit) failures.push(`${name}=${value} > ${limit}`);
  };
  check("coldStart.p50", measured?.coldStart?.p50, "coldStartP50Ms");
  check("coldStart.p95", measured?.coldStart?.p95, "coldStartP95Ms");
  check("warmStart.p50", measured?.warmStart?.p50, "warmStartP50Ms");
  check("warmStart.p95", measured?.warmStart?.p95, "warmStartP95Ms");
  check("pss.median", measured?.pssMb?.median, "pssMedianMb");
  const jankLimit = limitOf("jankPercent");
  let jankMeasured = 0;
  for (const s of SCENARIOS) {
    const stats = measured?.jank?.[s.key];
    if (stats?.environment === "device" && typeof stats.ratio === "number" && Number.isFinite(stats.ratio)) {
      jankMeasured++;
      if (jankLimit != null && stats.ratio > jankLimit) failures.push(`jank.${s.key}=${stats.ratio}% > ${jankLimit}%`);
    }
  }
  if (failures.length) return { code: 1, failures, skipped, jankMeasured };
  if (jankMeasured < SCENARIOS.length) {
    const reason = `jank 有效样本 ${jankMeasured}/${SCENARIOS.length}（software-gpu/无有效帧）`;
    if (!allowJankSkip) return { code: 2, failures: [], skipped: [reason], jankMeasured };
    skipped.push(`${reason}（--allow-jank-skip）`);
  }
  return { code: 0, failures: [], skipped, jankMeasured };
}

function selfTest() {
  const baseThresholds = {
    coldStartP50Ms: 3000,
    coldStartP95Ms: 5000,
    warmStartP50Ms: 2000,
    warmStartP95Ms: 4500,
    pssMedianMb: 50,
    jankPercent: 3,
  };
  const goodJank = Object.fromEntries(
    SCENARIOS.map((s) => [s.key, { ratio: 1, frames: 120, environment: "device" }]),
  );
  const good = {
    coldStart: { p50: 1000, p95: 1500 },
    warmStart: { p50: 200, p95: 400 },
    pssMb: { median: 30 },
    jank: goodJank,
    environment: { versionName: "0.1.5", versionCode: "11" },
  };
  let checks = 0;
  const assert = (cond, label) => {
    checks += 1;
    if (!cond) throw new Error(`self-test 失败：${label}`);
  };
  assert(evaluatePerformanceGate({ measured: good, thresholds: baseThresholds }).code === 0, "全部达标应 exit 0");
  assert(
    evaluatePerformanceGate({ measured: { ...good, coldStart: { p50: 4000, p95: 4500 } }, thresholds: baseThresholds }).code === 1,
    "冷启动超阈值应 exit 1",
  );
  assert(
    evaluatePerformanceGate({ measured: { ...good, warmStart: { p50: 200, p95: 5000 } }, thresholds: baseThresholds }).code === 1,
    "热启动 p95 超阈值应 exit 1",
  );
  assert(
    evaluatePerformanceGate({ measured: { ...good, pssMb: { median: 80 } }, thresholds: baseThresholds }).code === 1,
    "PSS 超阈值应 exit 1",
  );
  assert(
    evaluatePerformanceGate({
      measured: good,
      thresholds: baseThresholds,
      expectedVersion: "0.1.6",
      expectedCode: "12",
    }).code === 1,
    "安装包版本不符应 exit 1",
  );
  assert(
    evaluatePerformanceGate({
      measured: good,
      thresholds: baseThresholds,
      expectedVersion: "0.1.5",
      expectedCode: "11",
    }).code === 0,
    "安装包版本匹配应放行",
  );
  const missingThreshold = evaluatePerformanceGate({
    measured: good,
    thresholds: { ...baseThresholds, jankPercent: undefined },
  });
  assert(missingThreshold.code === 1 && missingThreshold.failures.some((f) => f.includes("threshold 缺失")), "阈值缺项应 exit 1");
  assert(
    evaluatePerformanceGate({ measured: good, thresholds: null }).code === 1,
    "thresholds 缺失应 exit 1（fail-closed，不得 SKIP）",
  );
  const missingMetric = evaluatePerformanceGate({
    measured: { ...good, coldStart: { p95: 1500 } },
    thresholds: baseThresholds,
  });
  assert(missingMetric.code === 1 && missingMetric.failures.some((f) => f.includes("缺失/非法")), "指标缺项应 exit 1");
  const nullJank = { ...good, jank: Object.fromEntries(SCENARIOS.map((s) => [s.key, null])) };
  assert(evaluatePerformanceGate({ measured: nullJank, thresholds: baseThresholds }).code === 2, "jank 全空默认应 exit 2 SKIP");
  assert(
    evaluatePerformanceGate({ measured: nullJank, thresholds: baseThresholds, allowJankSkip: true }).code === 0,
    "显式 allow-jank-skip 应允许通过",
  );
  const partialJank = { ...good, jank: { ...goodJank, list_scroll: null } };
  assert(evaluatePerformanceGate({ measured: partialJank, thresholds: baseThresholds }).code === 2, "jank 部分缺失默认应 SKIP");
  const badJank = { ...good, jank: { ...goodJank, list_scroll: { ratio: 5, frames: 120, environment: "device" } } };
  assert(evaluatePerformanceGate({ measured: badJank, thresholds: baseThresholds }).code === 1, "jank 超阈值应 exit 1");
  assert(percentile([100, 200, 300], 50) === 200 && percentile([100, 200, 300], 95) === 300, "percentile 计算");
  console.log(`PERF_SELF_TEST_OK（${checks} 项 fail-closed 正/负向断言）`);
}

function adb(args, opts = {}) {
  return execFileSync(ADB, DEVICE ? ["-s", DEVICE, ...args] : args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    timeout: 120_000,
    ...opts,
  });
}

function onlineSerials() {
  let out;
  try {
    out = adb(["devices"]);
  } catch (e) {
    console.error(`[cmp-mobile] FAIL：adb 不可用（ADB=${ADB}）：${e.message}`);
    process.exit(1);
  }
  return out
    .split(/\r?\n/)
    .slice(1)
    .map((line) => line.trim())
    .filter((line) => /\tdevice$/.test(line))
    .map((line) => line.split("\t")[0]);
}

function deviceOnline() {
  const serials = onlineSerials();
  if (serials.length === 0) return false;
  if (!DEVICE) {
    if (serials.length > 1) {
      throw new Error(`检测到多台在线设备（${serials.join(", ")}），请用 ANDROID_SERIAL 或 ADB_DEVICE 指定`);
    }
    DEVICE = serials[0];
  }
  return serials.includes(DEVICE);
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

function goHome() {
  shell("input keyevent KEYCODE_HOME");
  // 软件 GPU 模拟器 HOME 转场慢（1s 内任务仍在前面会报 brought to front 无 TotalTime），
  // 轮询窗口焦点离开被测包后再测回前台耗时。
  for (let i = 0; i < 25; i++) {
    sleep(300);
    try {
      const focus = shell("dumpsys window | grep -m1 mCurrentFocus");
      if (focus && !focus.includes(PKG)) return;
    } catch {
      return;
    }
  }
}

function startWarm() {
  for (let attempt = 0; attempt < 2; attempt++) {
    goHome();
    const out = shell(`am start -W -n ${PKG}/${ACTIVITY}`);
    const match = out.match(/TotalTime:\s*(\d+)/);
    if (match) return Number(match[1]);
    sleep(800);
  }
  throw new Error("warm am start -W 未返回 TotalTime");
}

function pssMb() {
  const out = shell(`dumpsys meminfo ${PKG}`);
  const match = out.match(/TOTAL PSS:\s*(\d+)/) || out.match(/TOTAL\s+(\d+)/);
  if (!match) throw new Error("dumpsys meminfo 未返回 TOTAL PSS");
  return Math.round((Number(match[1]) / 1024) * 10) / 10;
}

function percentile(values, p) {
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1);
  return sorted[Math.max(0, idx)];
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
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
  return [...xml.matchAll(/<node\b([^>]*?)\/?>/g)]
    .map((m) => {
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
    })
    .filter(Boolean);
}

function tapNode(xml, needles) {
  const list = needles.map((n) => n.toLowerCase());
  const all = nodes(xml);
  const exact = (n) => {
    const text = n.text.trim().toLowerCase();
    const desc = n.desc.trim().toLowerCase();
    return list.some((needle) => text === needle || desc === needle);
  };
  const partial = (n) => {
    const hay = `${n.text} ${n.desc}`.toLowerCase();
    return list.some((needle) => hay.includes(needle));
  };
  const node = all.find(exact) ?? all.find(partial);
  if (!node) return false;
  shell(`input tap ${node.x} ${node.y}`);
  sleep(500);
  return true;
}

function screenSize() {
  const size = shell("wm size").match(/(\d+)x(\d+)/);
  return { w: size ? Number(size[1]) : 1344, h: size ? Number(size[2]) : 2992 };
}

function swipeUp() {
  const { w, h } = screenSize();
  shell(`input swipe ${Math.round(w / 2)} ${Math.round(h * 0.75)} ${Math.round(w / 2)} ${Math.round(h * 0.35)} 350`);
  sleep(400);
}

function swipeHorizontal(left = true) {
  const { w, h } = screenSize();
  const from = Math.round(w * (left ? 0.8 : 0.2));
  const to = Math.round(w * (left ? 0.2 : 0.8));
  shell(`input swipe ${from} ${Math.round(h / 2)} ${to} ${Math.round(h / 2)} 300`);
  sleep(500);
}

function gfxReset() {
  try {
    shell(`dumpsys gfxinfo ${PKG} reset`);
  } catch {
    /* 旧系统可能不支持 */
  }
}

function jankStats() {
  const out = shell(`dumpsys gfxinfo ${PKG}`);
  const jank = out.match(/Janky frames:\s*(\d+)\s*\(([\d.]+)%\)/);
  const total = Number(out.match(/Total frames rendered:\s*(\d+)/)?.[1] ?? 0);
  const gpuP50 = Number(out.match(/50th gpu percentile:\s*(\d+)ms/)?.[1] ?? 0);
  // 无头 swiftshader / 软件 GPU 下单帧可达数秒，jank 比例不可外推真机；
  // 与 Flutter mobile-jank 的「仅作相对参考」口径一致：无效样本记 null（SKIP），
  // 绝不把 0 帧写成 0% jank。
  const invalid = total < 10 || gpuP50 > 1000 || SOFTWARE_GPU || !jank;
  if (invalid) return null;
  return {
    ratio: Number(jank[2]),
    frames: total,
    gpuP50Ms: gpuP50 || null,
    p50Ms: Number(out.match(/50th percentile:\s*(\d+)ms/)?.[1] ?? 0) || null,
    p90Ms: Number(out.match(/90th percentile:\s*(\d+)ms/)?.[1] ?? 0) || null,
    p95Ms: Number(out.match(/95th percentile:\s*(\d+)ms/)?.[1] ?? 0) || null,
    p99Ms: Number(out.match(/99th percentile:\s*(\d+)ms/)?.[1] ?? 0) || null,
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
      if (!tapNode(after, ["今天", "视图"])) return null;
      sleep(600);
      break;
    }
    case "calendar":
      if (!tapNode(before, ["日历"])) return null;
      sleep(800);
      // 月历左右滑翻月（CMP/Flutter 月档一致；上滑是收周条，不是翻页）。
      for (let i = 0; i < 3; i++) swipeHorizontal();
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

function deviceMeta() {
  const prop = (name) => {
    try {
      return shell(`getprop ${name}`).trim();
    } catch {
      return "";
    }
  };
  let pkgInfo = "";
  try {
    pkgInfo = shell(`dumpsys package ${PKG}`);
  } catch {
    /* 非 Android 或包未安装 */
  }
  let gpu = "";
  try {
    gpu = shell("dumpsys SurfaceFlinger | grep -i -m1 -E 'GLES: |SwiftShader|Adreno|Mali'").trim();
  } catch {
    /* ignore */
  }
  const { w, h } = screenSize();
  return {
    model: prop("ro.product.model"),
    api: prop("ro.build.version.sdk"),
    fingerprint: prop("ro.build.fingerprint"),
    abi: prop("ro.product.cpu.abi"),
    display: `${w}x${h}`,
    gpu,
    versionName: /versionName=([^\s]+)/.exec(pkgInfo)?.[1] ?? "",
    versionCode: /versionCode=(\d+)/.exec(pkgInfo)?.[1] ?? "",
  };
}

function loadBaselines() {
  if (!existsSync(BASELINES)) return null;
  return JSON.parse(readFileSync(BASELINES, "utf8"));
}

function main() {
  if (SELF_TEST) {
    selfTest();
    return;
  }
  if (LIST) {
    console.log(`[cmp-mobile] 包名 ${PKG}，activity ${ACTIVITY}，label ${LABEL}`);
    for (const s of SCENARIOS) console.log(`  ${s.key.padEnd(14)} ${s.label}`);
    return;
  }
  if (!deviceOnline()) skip("没有 online 的 Android 设备");
  if (RECORD && !GATE) {
    console.error("[cmp-mobile] FAIL：--record 必须与 --gate 同用（先判门禁再写基线，禁止绕过阈值）");
    process.exit(1);
  }
  if (RECORD && PKG !== "cn.wait.orbit.cmp") {
    console.error(`[cmp-mobile] FAIL：--record 只允许精确 CMP 包 cn.wait.orbit.cmp（当前 pkg=${PKG}，禁止污染基线）`);
    process.exit(1);
  }

  console.log(`[cmp-mobile] label=${LABEL} pkg=${PKG} activity=${ACTIVITY} device=${DEVICE}`);
  const environment = deviceMeta();
  if (EXPECT_VERSION && environment.versionName !== String(EXPECT_VERSION)) {
    console.error(
      `[cmp-mobile] FAIL：已安装包 versionName=${environment.versionName || "(空)"} ≠ 期望 ${EXPECT_VERSION}（先安装目标 Release 包）`,
    );
    process.exit(1);
  }
  if (EXPECT_CODE && String(environment.versionCode) !== String(EXPECT_CODE)) {
    console.error(
      `[cmp-mobile] FAIL：已安装包 versionCode=${environment.versionCode || "(空)"} ≠ 期望 ${EXPECT_CODE}`,
    );
    process.exit(1);
  }
  if (GATE && (!environment.versionName || !environment.versionCode)) {
    console.error("[cmp-mobile] FAIL：无法从设备读取已安装包 versionName/versionCode（包未安装或 dumpsys 异常）");
    process.exit(1);
  }
  SOFTWARE_GPU = /swiftshader|software|angle \(google/i.test(environment.gpu);
  const cold = [];
  for (let i = 0; i < COLD_RUNS; i++) {
    cold.push(startCold());
    sleep(COLD_SLEEP_MS);
  }
  const warm = [];
  for (let i = 0; i < WARM_RUNS; i++) {
    warm.push(startWarm());
    sleep(400);
  }
  const pss = [];
  for (let i = 0; i < PSS_SAMPLES; i++) {
    startCold();
    sleep(COLD_SLEEP_MS);
    pss.push(pssMb());
  }
  const result = {
    label: LABEL,
    pkg: PKG,
    measuredAt: new Date().toISOString(),
    environment,
    coldStart: { runs: cold, p50: percentile(cold, 50), p95: percentile(cold, 95) },
    warmStart: { runs: warm, p50: percentile(warm, 50), p95: percentile(warm, 95) },
    pssMb: { samples: pss, median: median(pss) },
    jank: {},
  };
  // jank 场景依赖 App 已在前台；每次先冷启动一次。
  for (const scenario of SCENARIOS) {
    startCold();
    sleep(COLD_SLEEP_MS);
    const value = runScenario(scenario);
    result.jank[scenario.key] = value;
    const detail = value == null ? "SKIP(无有效帧/software-gpu)" : `${value.ratio}% (frames=${value.frames})`;
    console.log(`[cmp-mobile] ${scenario.key.padEnd(14)} jank=${detail}`);
  }

  console.log(`[cmp-mobile] cold p50=${result.coldStart.p50}ms p95=${result.coldStart.p95}ms`);
  console.log(`[cmp-mobile] warm p50=${result.warmStart.p50}ms p95=${result.warmStart.p95}ms`);
  console.log(`[cmp-mobile] PSS median=${result.pssMb.median}MB`);
  console.log(JSON.stringify(result, null, 2));

  const baseline = loadBaselines();
  let verdict = null;
  if (GATE) {
    if (!baseline?.thresholds) {
      console.error("[cmp-mobile] FAIL：缺少 cmp-mobile-baselines.json thresholds（门禁配置缺失不允许 SKIP）");
      process.exit(1);
    }
    verdict = evaluatePerformanceGate({
      measured: result,
      thresholds: baseline.thresholds,
      allowJankSkip: ALLOW_JANK_SKIP,
      expectedVersion: EXPECT_VERSION,
      expectedCode: EXPECT_CODE,
    });
    if (verdict.failures.length) {
      console.error(`[cmp-mobile] FAIL:\n  ${verdict.failures.join("\n  ")}`);
      process.exit(1);
    }
    if (verdict.code === 2) {
      console.error(`[cmp-mobile] SKIP：${verdict.skipped.join("；")}`);
      console.error("[cmp-mobile] 这不等于通过；真机 / 允许 software-gpu 跳过 jank 时加 --allow-jank-skip。");
      process.exit(2);
    }
  }
  if (RECORD) {
    if (!baseline) throw new Error("缺少 cmp-mobile-baselines.json");
    baseline.measured = result;
    baseline.$measuredAt = result.measuredAt;
    writeFileSync(BASELINES, `${JSON.stringify(baseline, null, 2)}\n`);
    console.log(`[cmp-mobile] 已回写 ${path.relative(ROOT, BASELINES)}`);
  }
  if (GATE) {
    const note = verdict.skipped.length ? `（${verdict.skipped.join("；")}）` : "";
    console.log(`[cmp-mobile] 通过${note}`);
  }
}

try {
  main();
} catch (e) {
  console.error(`[cmp-mobile] 执行失败：${e.message}`);
  process.exit(1);
}
