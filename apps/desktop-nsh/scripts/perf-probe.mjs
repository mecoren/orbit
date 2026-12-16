// NSH 打包版性能探针：启动落库耗时 + 常驻内存/CPU（Windows 本机口径，不入 CI）。
// 用法：node apps/desktop-nsh/scripts/perf-probe.mjs
// 前置：node apps/desktop-nsh/scripts/package-windows.mjs 已产出 .nsh/out/Orbit/Orbit.exe。
// 数据目录放在包输出目录旁（与 smoke-packaged.mjs 同口径，避开本机 release runner 写 TEMP 的拦截）。
import { existsSync, mkdirSync, rmSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn, spawnSync } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const exe = resolve(appDir, ".nsh/out/Orbit/Orbit.exe");
if (!existsSync(exe)) {
  console.error(`missing package: ${exe} (run scripts/package-windows.mjs first)`);
  process.exit(2);
}

const dataDir = join(appDir, ".nsh", `perf-data-${process.pid}`);
rmSync(dataDir, { recursive: true, force: true });
mkdirSync(dataDir, { recursive: true });

const started = performance.now();
const child = spawn(exe, [], {
  env: { ...process.env, ORBIT_DATA_DIR: dataDir },
  stdio: "ignore",
});

const sleep = (ms) => new Promise((wait) => setTimeout(wait, ms));
let bootMs = null;
for (let waited = 0; waited <= 15000; waited += 100) {
  if (existsSync(join(dataDir, "orbit.db")) && existsSync(join(dataDir, "settings.json"))) {
    bootMs = Math.round(performance.now() - started);
    break;
  }
  await sleep(100);
}

/** 读进程 WorkingSet64 / CPU（秒）；失败返回 null。 */
function sampleProcess(pid) {
  const result = spawnSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      `$p = Get-Process -Id ${pid} -ErrorAction SilentlyContinue; if ($p) { "$($p.WorkingSet64);$($p.CPU)" }`,
    ],
    { encoding: "utf8" },
  );
  if (result.status !== 0 || !result.stdout.trim()) return null;
  const [ws, cpu] = result.stdout.trim().split(";");
  const workingSet = Number(ws);
  if (!Number.isFinite(workingSet)) return null;
  return {
    rssMB: Math.round((workingSet / 1024 / 1024) * 10) / 10,
    cpuSec: Number.isFinite(Number(cpu)) ? Math.round(Number(cpu) * 100) / 100 : 0,
  };
}

await sleep(1000);
const idle = sampleProcess(child.pid);
await sleep(3000);
const steady = sampleProcess(child.pid);
spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });

await sleep(700);
try {
  rmSync(dataDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
} catch {
  // 句柄未放开时留待下次覆盖
}

if (bootMs == null) {
  console.error("ORBIT_NSH_PERF_FAILED boot files not created within 15s");
  process.exit(1);
}

const report = {
  generatedAt: new Date().toISOString(),
  bootMs,
  idleRssMB: idle?.rssMB ?? null,
  steadyRssMB: steady?.rssMB ?? null,
  cpuSecAfter4s: steady?.cpuSec ?? null,
};
console.log(JSON.stringify(report));
console.log(
  `ORBIT_NSH_PERF_OK bootMs=${report.bootMs} idleRssMB=${report.idleRssMB} steadyRssMB=${report.steadyRssMB} cpuSec=${report.cpuSecAfter4s}`,
);
