// 版本单一真源：apps/desktop/package.json → 本壳 nsh.json（version 字段）。
// build 号保持 nsh 自己的递增规则，不由本脚本改写。
import { readFileSync, writeFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const repoRoot = resolve(appDir, "..", "..");
const version = JSON.parse(
  readFileSync(resolve(repoRoot, "apps/desktop/package.json"), "utf8"),
).version;

const path = resolve(appDir, "nsh.json");
const config = JSON.parse(readFileSync(path, "utf8"));
if (config.version === version) {
  console.log(`NSH_VERSION_OK ${version}`);
  process.exit(0);
}
config.version = version;
writeFileSync(path, `${JSON.stringify(config, null, 2)}\n`, "utf8");
console.log(`NSH_VERSION_SYNCED ${version}`);
