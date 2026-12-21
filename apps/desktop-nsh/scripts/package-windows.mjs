// Windows 打包：先校验版本与 Tauri 真值一致，再调 nsh package。
// 产物：apps/desktop-nsh/.nsh/out/Orbit/（Orbit.exe + nsh/bundle.nshc + assets）。
// --verify 只校验现有产物并回写 artifact-manifest.json，不重新打包（供已构建产物快速核验）。
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const appDir = resolve(here, "..");
const repoRoot = resolve(appDir, "..", "..");
const node = process.execPath;
const verifyOnly = process.argv.includes("--verify");

const check = spawnSync(node, [resolve(here, "sync-version.mjs"), "--check"], {
  cwd: repoRoot,
  stdio: "inherit",
});
if (check.status !== 0) process.exit(check.status ?? 1);

if (!verifyOnly) {
  const nsh = process.platform === "win32" ? "nsh.exe" : "nsh";
  // cwd = 应用目录：目录级 rust-toolchain.toml 生效，且产物路径固定在应用内。
  const result = spawnSync(
    nsh,
    ["package", ".", "--target", "windows", ...process.argv.slice(2)],
    { cwd: appDir, stdio: "inherit" },
  );
  if (result.status !== 0) process.exit(result.status ?? 1);
}

const manifest = JSON.parse(readFileSync(resolve(appDir, "nsh.json"), "utf8"));
const version = manifest.version;
const build = manifest.build ?? 0;
const outDir = resolve(appDir, ".nsh/out");
const expected = {
  exe: resolve(outDir, "Orbit/Orbit.exe"),
  versionedZip: resolve(outDir, `Orbit-${version}-windows-x86_64.zip`),
  zip: resolve(outDir, "Orbit.zip"),
};
const missing = Object.entries(expected).filter(([, path]) => {
  try {
    return !existsSync(path) || statSync(path).size <= 0;
  } catch {
    return true;
  }
});
if (missing.length > 0) {
  for (const [name, path] of missing) {
    console.error(`[package] 缺少或空产物 ${name}: ${path}`);
  }
  console.error(`NSH_PACKAGE_FAILED expected version=${version} (先运行 nsh package 或去掉 --verify)`);
  process.exit(1);
}

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
const files = {
  exe: { path: "Orbit/Orbit.exe", bytes: statSync(expected.exe).size, sha256: sha256(expected.exe) },
  versionedZip: {
    path: `Orbit-${version}-windows-x86_64.zip`,
    bytes: statSync(expected.versionedZip).size,
    sha256: sha256(expected.versionedZip),
  },
  zip: { path: "Orbit.zip", bytes: statSync(expected.zip).size, sha256: sha256(expected.zip) },
};
const artifactManifest = {
  name: manifest.name ?? "Orbit",
  version,
  build,
  generatedAt: new Date().toISOString(),
  updaterSecretConfigured: Boolean(process.env.NSH_UPDATER_SECRET),
  files,
};
writeFileSync(
  resolve(outDir, "artifact-manifest.json"),
  `${JSON.stringify(artifactManifest, null, 2)}\n`,
  "utf8",
);
console.log(
  `NSH_PACKAGE_OK version=${version} build=${build} exe=${files.exe.bytes} zip=${files.versionedZip.bytes} sha256=${files.versionedZip.sha256.slice(0, 16)}`,
);
