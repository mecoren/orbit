// Windows 打包：先校验版本与 Tauri 真值一致，再调 nsh package。
// 产物：apps/desktop-nsh/.nsh/out/Orbit/（Orbit.exe + nsh/bundle.nshc + assets）。
import { spawnSync } from "node:child_process";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const repoRoot = resolve(appDir, "..", "..");
const node = process.execPath;

const check = spawnSync(node, [resolve(here, "sync-version.mjs"), "--check"], {
  cwd: repoRoot,
  stdio: "inherit",
});
if (check.status !== 0) process.exit(check.status ?? 1);

const nsh = process.platform === "win32" ? "nsh.exe" : "nsh";
// cwd = 应用目录：目录级 rust-toolchain.toml 生效，且产物路径固定在应用内。
const result = spawnSync(
  nsh,
  ["package", ".", "--target", "windows", ...process.argv.slice(2)],
  { cwd: appDir, stdio: "inherit" },
);
process.exit(result.status ?? 1);
