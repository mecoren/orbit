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
// cwd 必须是应用目录：目录级 rust-toolchain.toml（1.99.1）由此生效。
const result = spawnSync(nsh, ["test", "."], {
  cwd: appDir,
  stdio: "inherit",
  env: { ...process.env, ORBIT_DATA_DIR: dataDir, ORBIT_DISABLE_SHARED_PREFS: "1" },
});

rmSync(dataDir, { recursive: true, force: true });
process.exit(result.status ?? 1);
