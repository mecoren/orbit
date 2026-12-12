// 跑 NSH 无头用例：每次用全新临时数据目录，避免污染真实库。
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const repoRoot = resolve(appDir, "..", "..");
const dataDir = mkdtempSync(join(tmpdir(), "orbit-nsh-test-"));

const nsh = process.platform === "win32" ? "nsh.exe" : "nsh";
const result = spawnSync(nsh, ["test", appDir], {
  cwd: repoRoot,
  stdio: "inherit",
  env: { ...process.env, ORBIT_DATA_DIR: dataDir },
});

rmSync(dataDir, { recursive: true, force: true });
process.exit(result.status ?? 1);
