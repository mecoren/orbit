// 打包产物冒烟：用临时数据目录启动 Orbit.exe，8 秒后仍在运行即通过。
// 桌面锁屏/无头会话下也能证明宿主与 bundle 加载成功（窗口不可见不影响进程存活）。
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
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

const dataDir = mkdtempSync(join(tmpdir(), "orbit-nsh-smoke-"));
const child = spawn(exe, [], {
  env: { ...process.env, ORBIT_DATA_DIR: dataDir },
  stdio: "ignore",
});

const exited = await new Promise((resolveExit) => {
  const timer = setTimeout(() => resolveExit(null), 8000);
  child.on("exit", (code) => {
    clearTimeout(timer);
    resolveExit(code ?? 1);
  });
});

if (exited != null) {
  console.error(`ORBIT_NSH_SMOKE_FAILED exited early with code ${exited}`);
  rmSync(dataDir, { recursive: true, force: true });
  process.exit(1);
}

console.log(`ORBIT_NSH_SMOKE_OK pid=${child.pid}`);
spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
rmSync(dataDir, { recursive: true, force: true });
