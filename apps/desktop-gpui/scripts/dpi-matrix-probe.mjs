#!/usr/bin/env node
/**
 * GPUI 高 DPI / 主题 / 字号 / 表面零逃逸矩阵探针（Windows 本机；release/debug exe）。
 *
 * 口径：每个场景独立起进程，用只读启动钩子固定「窗口逻辑尺寸 × 主题预设/亮暗 ×
 * 字号档 × 页面/弹层」，等待 `orbit::geometry` 首帧探针行，校验几何常量
 * （标题栏 48 / 页签 32 / 状态栏随字号 / 导航 184 / 详情 348 / 行 30 / 分组头 30 /
 * 表头 34）与宿主真实 DPI 倍率（`window.scale_factor()`，非测试构建不可伪造，
 * 分数 DPI 的合成倍率由 `ui_behavior` 的 TestAppContext 用例覆盖），并确保
 * 进程未在首帧前崩溃。
 *
 * 用法：
 *   node scripts/dpi-matrix-probe.mjs [--exe target/release/orbit-gpui.exe]
 *     [--data-dir target/tmp/dpi-matrix] [--quick] [--timeout-ms 15000]
 *
 * 退出码：0 = 全部场景通过；1 = 有场景失败；2 = 可执行文件缺失。
 */
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const option = (name, fallback) => {
  const index = args.indexOf(name);
  return index >= 0 && args[index + 1] && !args[index + 1].startsWith("--")
    ? args[index + 1]
    : fallback;
};
const exe = path.resolve(root, option("--exe", "target/release/orbit-gpui.exe"));
const dataDir = path.resolve(root, option("--data-dir", "target/tmp/dpi-matrix-profile"));
const timeoutMs = Number(option("--timeout-ms", "15000"));
const quick = args.includes("--quick");

if (!existsSync(exe)) {
  console.error(`[dpi-matrix] missing executable: ${exe}`);
  process.exit(2);
}
mkdirSync(dataDir, { recursive: true });

const GEOMETRY =
  /window=(\d+)(?:px)?x(\d+)(?:px)?(?: first_frame_ms=([\d.]+))? titlebar=([\d.]+) tabs=([\d.]+) status=([\d.]+) nav=([\d.]+) details=([\d.]+) row=([\d.]+) group_header=([\d.]+) table_header=([\d.]+)(?: scale=([\d.]+))?/;

const THEMES = [
  { name: "system-light", env: { ORBIT_THEME: "light", ORBIT_START_PALETTE_PRESET: "system" } },
  { name: "system-dark", env: { ORBIT_THEME: "dark", ORBIT_START_PALETTE_PRESET: "system" } },
  { name: "obsidian", env: { ORBIT_START_PALETTE_PRESET: "obsidian" } },
  { name: "deep-sea", env: { ORBIT_START_PALETTE_PRESET: "deep-sea" } },
  { name: "twilight", env: { ORBIT_START_PALETTE_PRESET: "twilight" } },
  { name: "emerald-night", env: { ORBIT_START_PALETTE_PRESET: "emerald-night" } },
  { name: "daylight", env: { ORBIT_START_PALETTE_PRESET: "daylight" } },
];

const SURFACES = [
  { name: "todo-list", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "list" } },
  { name: "todo-kanban", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "kanban" } },
  { name: "todo-table", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "table" } },
  { name: "todo-matrix", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "matrix" } },
  { name: "cal-month", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "calendar", ORBIT_START_CAL_MODE: "month" } },
  { name: "cal-week", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "calendar", ORBIT_START_CAL_MODE: "week" } },
  { name: "cal-timeline", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "calendar", ORBIT_START_CAL_MODE: "timeline" } },
  { name: "cal-year", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "calendar", ORBIT_START_CAL_MODE: "year" } },
  { name: "cal-agenda", env: { ORBIT_START_PAGE: "todo", ORBIT_START_VIEW: "calendar", ORBIT_START_CAL_MODE: "agenda" } },
  { name: "stats", env: { ORBIT_START_PAGE: "stats" } },
  { name: "trash", env: { ORBIT_START_PAGE: "trash" } },
  { name: "settings-appearance", env: { ORBIT_START_PAGE: "settings", ORBIT_START_SETTINGS_SECTION: "appearance" } },
  { name: "settings-sync", env: { ORBIT_START_PAGE: "settings", ORBIT_START_SETTINGS_SECTION: "sync" } },
  { name: "settings-diagnostics", env: { ORBIT_START_PAGE: "settings", ORBIT_START_SETTINGS_SECTION: "diagnostics" } },
  { name: "about", env: { ORBIT_START_PAGE: "about" } },
  { name: "detail", env: { ORBIT_START_PAGE: "todo", ORBIT_START_DETAIL: "1" } },
  { name: "create-drawer", env: { ORBIT_START_PAGE: "todo", ORBIT_START_DRAWER: "create" } },
  { name: "command-palette", env: { ORBIT_START_PAGE: "todo", ORBIT_START_PALETTE: "1" } },
  { name: "page-menu", env: { ORBIT_START_PAGE: "todo", ORBIT_START_MENU: "more" } },
  { name: "confirm", env: { ORBIT_START_PAGE: "todo", ORBIT_START_CONFIRM: "1" } },
  { name: "batch-bar", env: { ORBIT_START_PAGE: "todo", ORBIT_START_BATCH: "1" } },
  { name: "settings-recovery", env: { ORBIT_START_PAGE: "settings", ORBIT_START_SETTINGS_SECTION: "sync", ORBIT_START_SYNC_RECOVERY: "1" } },
  { name: "theme-editor", env: { ORBIT_START_PAGE: "settings", ORBIT_START_SETTINGS_SECTION: "appearance", ORBIT_START_THEME_EDITOR: "1" } },
  { name: "settings-search", env: { ORBIT_START_PAGE: "settings", ORBIT_START_SETTINGS_SEARCH: "同步" } },
];

const fontScaleFor = (level) => {
  switch (level) {
    case 0: return 12 / 13;
    case 1: return 1;
    case 2: return 14 / 13;
    case 3: return 15 / 13;
    default: return 16 / 13;
  }
};

const scenarios = [];
if (quick) {
  for (const theme of THEMES.slice(0, 4)) {
    scenarios.push({
      name: theme.name,
      window: "1280x832",
      font: 1,
      env: { ...theme.env },
    });
  }
  scenarios.push({
    name: "900-list-f4",
    window: "900x600",
    font: 4,
    env: { ...THEMES[0].env, ...SURFACES[0].env, ORBIT_START_FONT_SIZE: "4" },
  });
} else {
  // 阶段 A：全部 7 套主题 × 主窗/最小窗。
  for (const theme of THEMES) {
    for (const window of ["1280x832", "900x600"]) {
      scenarios.push({
        name: `theme:${theme.name}:${window}`,
        window,
        font: 1,
        env: { ...theme.env },
      });
    }
  }
  // 阶段 B：全部表面 × 主窗/最小窗 × 字号档 0/2/4 轮转 × 主题轮转。
  for (const window of ["900x600", "1280x832"]) {
    SURFACES.forEach((surface, index) => {
      const font = [0, 2, 4][index % 3];
      const theme = THEMES[index % THEMES.length];
      scenarios.push({
        name: `${surface.name}:${window}-f${font}`,
        window,
        font,
        env: { ...theme.env, ...surface.env, ORBIT_START_FONT_SIZE: String(font) },
      });
    });
  }
}

function cleanEnv(extra) {
  const env = { ...process.env };
  for (const key of Object.keys(env)) {
    if (key.startsWith("ORBIT_") || key === "RUST_LOG") delete env[key];
  }
  return {
    ...env,
    ORBIT_DATA_DIR: dataDir,
    ORBIT_OPAQUE_WINDOW: "1",
    ORBIT_GEOMETRY_PROBE: "1",
    ORBIT_STARTUP_TRACE: "1",
    RUST_LOG: "orbit::geometry=info,orbit::startup=info,error",
    ...extra,
  };
}

function runScenario(scenario) {
  return new Promise((resolve) => {
    const [width, height] = scenario.window.split("x").map(Number);
    const env = cleanEnv({
      ...scenario.env,
      ORBIT_START_WINDOW: scenario.window,
    });
    const child = spawn(exe, [], { env, stdio: ["ignore", "pipe", "pipe"] });
    let buffer = "";
    let settled = false;
    let firstFrameMs = null;
    let hostScale = null;
    const finish = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      // 单实例互斥量是会话级的：必须等旧进程真正退出后再跑下一场景，
      // 否则下一实例会在 logging 后直接 exit 0（「another instance is running」）。
      if (child.exitCode === null && child.signalCode === null) {
        try {
          if (process.platform === "win32") {
            spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], {
              stdio: "ignore",
              timeout: 5000,
            });
          } else {
            child.kill("SIGKILL");
          }
        } catch {
          try {
            child.kill();
          } catch {}
        }
      }
      setTimeout(
        () =>
          resolve(
            error
              ? { ok: false, name: scenario.name, error }
              : { ok: true, name: scenario.name, firstFrameMs, hostScale },
          ),
        150,
      );
    };
    const timer = setTimeout(
      () => finish(`timeout ${timeoutMs}ms waiting for geometry line\n${buffer.slice(-800)}`),
      timeoutMs,
    );
    const onData = (chunk) => {
      buffer += chunk.toString();
      if (buffer.includes("panicked at")) {
        finish(`panic before geometry line\n${buffer.slice(-800)}`);
        return;
      }
      const match = buffer.match(GEOMETRY);
      if (!match) return;
      const actual = {
        window: `${match[1]}x${match[2]}`,
        firstFrameMs: match[3] ? Number(match[3]) : null,
        titlebar: Number(match[4]),
        tabs: Number(match[5]),
        status: Number(match[6]),
        nav: Number(match[7]),
        details: Number(match[8]),
        row: Number(match[9]),
        groupHeader: Number(match[10]),
        tableHeader: Number(match[11]),
        scale: match[12] ? Number(match[12]) : null,
      };
      firstFrameMs = actual.firstFrameMs;
      hostScale = actual.scale;
      const failures = [];
      if (actual.window !== scenario.window) {
        failures.push(`window: expected ${scenario.window}, got ${actual.window}`);
      }
      const expectedStatus = 31 + (12 * fontScaleFor(scenario.font) - 12) * 1.4;
      if (Math.abs(actual.status - expectedStatus) > 0.05) {
        failures.push(`status: expected ${expectedStatus.toFixed(2)}, got ${actual.status}`);
      }
      const expectedGeometry = {
        titlebar: 48,
        tabs: 32,
        nav: 184,
        details: 348,
        row: 30,
        groupHeader: 30,
        tableHeader: 34,
      };
      for (const [key, expected] of Object.entries(expectedGeometry)) {
        if (actual[key] !== expected) failures.push(`${key}: expected ${expected}, got ${actual[key]}`);
      }
      if (actual.scale === null || !Number.isFinite(actual.scale) || actual.scale < 1 || actual.scale > 4) {
        failures.push(`scale: invalid host scale factor ${actual.scale}`);
      }
      finish(failures.length > 0 ? failures.join("; ") : null);
    };
    child.stdout.on("data", onData);
    child.stderr.on("data", onData);
    child.on("error", (error) => finish(`spawn failed: ${error.message}`));
    child.on("exit", (code) => {
      if (!settled) finish(`exited (${code}) before geometry line\n${buffer.slice(-800)}`);
    });
  });
}

let passed = 0;
let failed = 0;
const failures = [];
const hostScales = new Set();
const started = Date.now();
for (const scenario of scenarios) {
  const result = await runScenario(scenario);
  if (result.ok) {
    passed++;
    if (result.hostScale !== null) hostScales.add(result.hostScale);
    if (process.env.DPI_MATRIX_VERBOSE === "1") {
      console.log(
        `ok   ${result.name}${result.firstFrameMs ? ` (${result.firstFrameMs}ms)` : ""} scale=${result.hostScale}`,
      );
    }
  } else {
    failed++;
    failures.push(`${result.name}: ${result.error}`);
    console.log(`FAIL ${result.name}: ${result.error.split("\n")[0]}`);
  }
}
const elapsed = ((Date.now() - started) / 1000).toFixed(1);
if (failed > 0) {
  for (const failure of failures) console.error(failure);
  console.error(`DPI_MATRIX_FAILED scenarios=${scenarios.length} passed=${passed} failed=${failed} (${elapsed}s)`);
  process.exit(1);
}
console.log(
  `DPI_MATRIX_OK scenarios=${scenarios.length} passed=${passed} themes=${THEMES.length} surfaces=${SURFACES.length} windows=1280x832,900x600 hostScale=${[...hostScales].join(",")} (${elapsed}s)`,
);
