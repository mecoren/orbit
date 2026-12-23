// NSH 数据集性能探针（20k/50k 共用 core 夹具；Windows 本机口径，不入 CI）。
//
// 与 perf-probe.mjs（空库代理）区分：本脚本把一个已有 `orbit.db` 夹具复制到
// 全新临时目录，启动打包版 Orbit.exe 并测量：
//   - bootMs：进程出现到主窗口句柄可见（PowerShell 轮询 25ms，Node spawn 后计时）
//   - idleRssMB / steadyRssMB：静置窗口前后 WorkingSet64
//   - idleCpu5s：静置窗口内累计 CPU 时间（默认静置 8s 后取 5s；可用
//     ORBIT_NSH_SETTLE_SEC / ORBIT_NSH_WINDOW_SEC 调整以诊断首屏装载溢出）
// 用法：node apps/desktop-nsh/scripts/perf-probe-fixture.mjs <fixtureDir>
// fixtureDir 需含 orbit.db（Rune/GPUI 同口径夹具可直接复用）。
import { existsSync, mkdirSync, rmSync, writeFileSync, readdirSync, copyFileSync, readFileSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn, spawnSync } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const exe = resolve(appDir, ".nsh/out/Orbit/Orbit.exe");
const fixture = process.argv[2] ? resolve(process.argv[2]) : null;
if (!fixture || !existsSync(join(fixture, "orbit.db"))) {
  console.error("usage: node scripts/perf-probe-fixture.mjs <fixtureDir-with-orbit.db>");
  process.exit(2);
}
if (!existsSync(exe)) {
  console.error(`missing package: ${exe} (run scripts/package-windows.mjs first)`);
  process.exit(2);
}

const dataDir = join(appDir, ".nsh", `perf-fixture-${process.pid}`);
const goFile = join(dataDir, "go.pid");
rmSync(dataDir, { recursive: true, force: true });
mkdirSync(dataDir, { recursive: true });
for (const name of readdirSync(fixture)) {
  if (name === "orbit.db" || name.startsWith("orbit.db-")) {
    copyFileSync(join(fixture, name), join(dataDir, name));
  }
}
// 夹具 DB 若带 WAL/SHM 则一并复制；settings.json 不复制，让壳全新生成并校验落库。
rmSync(join(dataDir, "settings.json"), { force: true });
// 探针开关文件（打包版不依赖宿主环境变量透传；Rust 侧同时接受 env/flag）。
writeFileSync(join(dataDir, "perf-probe.flag"), "1");

const settleSec = Math.max(0, Number(process.env.ORBIT_NSH_SETTLE_SEC ?? 8) || 8);
const windowSec = Math.max(1, Number(process.env.ORBIT_NSH_WINDOW_SEC ?? 5) || 5);
const helper = spawn(
  "powershell",
  [
    "-NoProfile",
    "-ExecutionPolicy",
    "Bypass",
    "-File",
    join(here, "perf-probe-fixture.ps1"),
    "-GoFile",
    goFile,
    "-WaitMs",
    "15000",
    "-SettleSec",
    String(settleSec),
    "-WindowSec",
    String(windowSec),
  ],
  { stdio: ["ignore", "pipe", "pipe"] },
);
let helperOut = "";
let helperErr = "";
helper.stdout.on("data", (chunk) => (helperOut += chunk));
helper.stderr.on("data", (chunk) => (helperErr += chunk));

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await sleep(250);

const child = spawn(exe, [], {
  env: { ...process.env, ORBIT_DATA_DIR: dataDir, ORBIT_PERF_PROBE: "1" },
  stdio: "ignore",
});
const startedAt = performance.now();
writeFileSync(goFile, String(child.pid));

// 可交互首帧：应用 phase=ready 后下一帧经 orbit-native 写 perf-interactive.json。
const interactivePath = join(dataDir, "perf-interactive.json");
let interactiveMs = null;
const pollInteractive = (async () => {
  while (performance.now() - startedAt < 15000) {
    if (existsSync(interactivePath)) {
      interactiveMs = Math.round(performance.now() - startedAt);
      break;
    }
    await sleep(20);
  }
})();

const code = await new Promise((resolve) => helper.on("exit", (c) => resolve(c)));
await pollInteractive;
// 滚动帧间隔 p95：探针激活后应用切到「全部任务」并采样 120 帧，写 perf-report.json。
let scrollReport = null;
try {
  scrollReport = JSON.parse(readFileSync(join(dataDir, "perf-report.json"), "utf8"));
} catch {
  scrollReport = null;
}
const readJsonSafe = (name) => {
  try {
    return JSON.parse(readFileSync(join(dataDir, name), "utf8"));
  } catch {
    return null;
  }
};
const interactiveReport = readJsonSafe("perf-interactive.json");
const bootReport = readJsonSafe("perf-boot.json");
const snapshotReport = readJsonSafe("perf-snapshot.json");
const integrationReport = readJsonSafe("perf-integration.json");
spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
await sleep(1200);
try {
  rmSync(dataDir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
} catch (error) {
  console.error("ORBIT_NSH_FIXTURE_PROBE_CLEANUP_WARN", error.message);
}

let report;
try {
  report = JSON.parse(helperOut.trim().split(/\r?\n/).pop());
} catch {
  console.error("ORBIT_NSH_FIXTURE_PROBE_FAILED", { code, helperOut, helperErr });
  process.exit(1);
}
if (report.error) {
  console.error("ORBIT_NSH_FIXTURE_PROBE_FAILED", report, helperErr);
  process.exit(1);
}
// 守卫：PowerShell 5.1 对无 BOM UTF-8 中文注释的误解析曾吞掉 settle 的 Start-Sleep
// （2026-12-20 修复），导致所有读数实际落在启动窗口。耗时必须覆盖 settle + window。
const expectedMinMs = (settleSec + windowSec) * 1000;
if (typeof report.windowAtMs !== "number" || report.windowAtMs < expectedMinMs) {
  console.error("ORBIT_NSH_FIXTURE_PROBE_FAILED settle/window windowAtMs too small", {
    expectedMinMs,
    report,
  });
  process.exit(1);
}
const result = {
  generatedAt: new Date().toISOString(),
  fixture: fixture.replaceAll("\\", "/"),
  ...report,
  interactiveMs,
  interactive: interactiveReport,
  bootRust: bootReport,
  snapshotRust: snapshotReport,
  integration: integrationReport,
  scrollP50Ms: scrollReport?.p50Ms ?? null,
  scrollP95Ms: scrollReport?.p95Ms ?? null,
  scrollMaxMs: scrollReport?.maxMs ?? null,
  scrollFrames: scrollReport?.frames ?? null,
  scrollDroppedFrames: scrollReport?.droppedFrames ?? null,
  scrollUpdateP50Ms: scrollReport?.updateP50Ms ?? null,
  scrollUpdateP95Ms: scrollReport?.updateP95Ms ?? null,
  scrollUpdateMaxMs: scrollReport?.updateMaxMs ?? null,
};
console.log(JSON.stringify(result));
console.log(
  `ORBIT_NSH_FIXTURE_PROBE_OK bootMs=${result.bootMs} interactiveMs=${result.interactiveMs} idleRssMB=${result.idleRssMB} steadyRssMB=${result.steadyRssMB} idleCpu5s=${result.idleCpu5s} scrollP95Ms=${result.scrollP95Ms} scrollUpdateP95Ms=${result.scrollUpdateP95Ms} settleSec=${result.settleSec} windowSec=${result.windowSec}`,
);
