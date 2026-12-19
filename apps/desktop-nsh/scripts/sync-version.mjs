// 版本单一真源：apps/desktop-tauri/package.json → 本壳 nsh.json（version 字段）。
// build 号保持 nsh 自己的递增规则，不由本脚本改写。
//
// 用法：
//   node scripts/sync-version.mjs          写入
//   node scripts/sync-version.mjs --check  只校验（漂移时退出码 1）
import { readFileSync, writeFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const repoRoot = resolve(appDir, "..", "..");
const version = JSON.parse(
  readFileSync(resolve(repoRoot, "apps/desktop-tauri/package.json"), "utf8"),
).version;

const path = resolve(appDir, "nsh.json");
const config = JSON.parse(readFileSync(path, "utf8"));
const check = process.argv.includes("--check");

if (config.version === version) {
  console.log(`NSH_VERSION_OK ${version}`);
  process.exit(0);
}
if (check) {
  console.error(`NSH_VERSION_DRIFT nsh.json=${config.version} desktop=${version}`);
  process.exit(1);
}
config.version = version;
writeFileSync(path, `${JSON.stringify(config, null, 2)}\n`, "utf8");
console.log(`NSH_VERSION_SYNCED ${version}`);
