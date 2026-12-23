// 系统集成真值探针（Windows 本机口径，不入 CI）：未配置外部账号/密钥也能验证
// 托盘注册、全局热键、开机自启回读与单实例唤起，结果写入 stdout JSON。
//
// 用法：node apps/desktop-nsh/scripts/integration-probe.mjs
// 前置：先跑 `node apps/desktop-nsh/scripts/package-windows.mjs` 产出打包版。
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const exe = resolve(appDir, ".nsh/out/Orbit/Orbit.exe");
if (!existsSync(exe)) {
  console.error(`ORBIT_NSH_INTEGRATION_FAILED missing package: ${exe}`);
  process.exit(2);
}
// 数据目录放在应用内（系统 %TEMP% 对子进程可能拒写，见 docs/21）。
const dataDir = resolve(appDir, ".nsh", `integration-probe-${process.pid}`);
rmSync(dataDir, { recursive: true, force: true });
mkdirSync(dataDir, { recursive: true });
writeFileSync(join(dataDir, "perf-probe.flag"), "1");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

try {
  const env = { ...process.env, ORBIT_DATA_DIR: dataDir, ORBIT_PERF_PROBE: "1" };
  const first = spawn(exe, [], { env, stdio: "ignore" });
  const reportPath = join(dataDir, "perf-integration.json");
  let integration = null;
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) {
    if (first.exitCode != null) break;
    if (existsSync(reportPath)) {
      try {
        integration = JSON.parse(readFileSync(reportPath, "utf8"));
        break;
      } catch {
        // 文件写入窗口内，稍后重试
      }
    }
    await sleep(100);
  }
  if (!integration) {
    console.error("ORBIT_NSH_INTEGRATION_FAILED integration report missing", {
      elapsed: 20000,
      exited: first.exitCode,
    });
    first.kill();
    process.exit(1);
  }
  // 单实例：同数据目录再起一个进程，应迅速退出且首进程存活。
  const second = spawn(exe, [], { env, stdio: "ignore" });
  const secondExit = await new Promise((resolveExit) => {
    const timer = setTimeout(() => resolveExit("timeout"), 6000);
    second.on("exit", (code) => {
      clearTimeout(timer);
      resolveExit(code ?? -1);
    });
  });
  const firstAlive = first.exitCode == null;
  if (secondExit === "timeout") second.kill();
  first.kill();
  await sleep(600);
  const result = {
    generatedAt: new Date().toISOString(),
    integration,
    singleInstance: { secondExit, firstAlive },
    ok:
      integration.platform === "windows" &&
      integration.trayAvailable === true &&
      integration.quickAddHotkeyRegistered === true &&
      firstAlive &&
      secondExit !== "timeout",
  };
  console.log(JSON.stringify(result));
  if (!result.ok) {
    console.error("ORBIT_NSH_INTEGRATION_FAILED", JSON.stringify(result));
    process.exitCode = 1;
  } else {
    console.log(
      `ORBIT_NSH_INTEGRATION_OK tray=${integration.trayAvailable} hotkey=${integration.quickAddHotkeyRegistered} autoStart=${integration.autoStartEnabled} secondExit=${secondExit}`,
    );
  }
} finally {
  await sleep(300);
  try {
    rmSync(dataDir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch (error) {
    console.error("ORBIT_NSH_INTEGRATION_CLEANUP_WARN", error.message);
  }
}
