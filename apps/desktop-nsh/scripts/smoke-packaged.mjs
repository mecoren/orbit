// 打包产物冒烟：用全新数据目录启动 Orbit.exe，除进程存活外还要求 boot 真的落库
// （settings.json + orbit.db 出现），否则「活着但停在启动失败页」会被误判为通过。
//
// 数据目录放在包输出目录旁而非 %TEMP%：本机实测该 release runner 写 %TEMP% 会被环境
// 拦下（SQLite code 14，页面显示「数据库初始化失败」），与代码无关；CI/全新机器上两者
// 都可写，就近目录更可复现。
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from "node:fs";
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

// 防陈旧包：冒烟必须对应当前 nsh.json 版本；artifact-manifest.json 由 package-windows.mjs 产出。
const expected = JSON.parse(readFileSync(resolve(appDir, "nsh.json"), "utf8"));
const artifactManifestPath = resolve(appDir, ".nsh/out/artifact-manifest.json");
if (!existsSync(artifactManifestPath)) {
  console.error(
    `ORBIT_NSH_SMOKE_FAILED missing artifact-manifest.json — run scripts/package-windows.mjs (or --verify) first`,
  );
  process.exit(2);
}
const artifact = JSON.parse(readFileSync(artifactManifestPath, "utf8"));
if (artifact.version !== expected.version) {
  console.error(
    `ORBIT_NSH_SMOKE_FAILED stale package version=${artifact.version} manifest=${expected.version} — rebuild package first`,
  );
  process.exit(2);
}

const dataDir = join(appDir, ".nsh", `smoke-data-${process.pid}`);
rmSync(dataDir, { recursive: true, force: true });
mkdirSync(dataDir, { recursive: true });

const child = spawn(exe, [], {
  env: { ...process.env, ORBIT_DATA_DIR: dataDir },
  stdio: "ignore",
});

const exited = await new Promise((resolveExit) => {
  const timer = setTimeout(() => resolveExit(null), 9000);
  child.on("exit", (code) => {
    clearTimeout(timer);
    resolveExit(code ?? 1);
  });
});

const files = existsSync(dataDir) ? readdirSync(dataDir) : [];
const booted = files.includes("orbit.db") && files.includes("settings.json");
spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });

/** 进程刚被杀时 WAL 句柄可能未放开：等一拍再重试清理，仍失败就留在 .nsh/（gitignore）里。 */
async function cleanup() {
  await new Promise((wait) => setTimeout(wait, 700));
  try {
    rmSync(dataDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } catch {
    // 句柄未放开时下次 package 前会被整体覆盖清理
  }
}

if (exited != null || !booted) {
  console.error(
    `ORBIT_NSH_SMOKE_FAILED exited=${exited ?? "no"} files=[${files.join(", ")}]`,
  );
  await cleanup();
  process.exit(1);
}

console.log(`ORBIT_NSH_SMOKE_OK pid=${child.pid} version=${expected.version} booted=true`);
await cleanup();
