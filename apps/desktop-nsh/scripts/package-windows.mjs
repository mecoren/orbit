// Windows 打包：先校验版本与 Tauri 真值一致，再调 nsh package。
// 产物：apps/desktop-nsh/.nsh/out/Orbit/（Orbit.exe + nsh/bundle.nshc + assets）。
// --verify 只校验现有产物并回写 artifact-manifest.json，不重新打包（供已构建产物快速核验）。
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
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
const existingSetup = resolve(outDir, "Orbit-setup.exe");
if (existsSync(existingSetup) && statSync(existingSetup).size > 0) {
  files.setup = {
    path: "Orbit-setup.exe",
    bytes: statSync(existingSetup).size,
    sha256: sha256(existingSetup),
  };
}

// 可选安装器编译：nsh package 生成 Orbit.iss（Inno Setup 6）；找到 ISCC 就编译出
// `.nsh/out/Orbit-setup.exe` 并记入产物清单（未装 ISCC 时保持仅便携 zip，不阻断）。
if (!verifyOnly) {
  const iss = resolve(outDir, "Orbit.iss");
  const isccCandidates = [
    process.env.INNO_SETUP_ISCC,
    "D:/DevTools/tools/innosetup6/ISCC.exe",
    "C:/Program Files (x86)/Inno Setup 6/ISCC.exe",
    "C:/Program Files/Inno Setup 6/ISCC.exe",
    resolve(process.env.LOCALAPPDATA ?? "", "Programs", "Inno Setup 6", "ISCC.exe"),
  ].filter(Boolean);
  const iscc = isccCandidates.find((candidate) => existsSync(candidate));
  if (iscc && existsSync(iss)) {
    // Inno Setup 默认 lzma2 字典档偏保守：切 ultra64 让同样载荷压得更小
    // （23,414,347 → 23,134,582 B），不改载荷/安装语义。
    const issText = readFileSync(iss, "utf8");
    const tight = issText.replace("Compression=lzma2\n", "Compression=lzma2/ultra64\n");
    if (tight !== issText) writeFileSync(iss, tight, "utf8");
    const compiled = spawnSync(iscc, [iss], { cwd: appDir, stdio: "inherit" });
    const built = resolve(outDir, "Output", "Orbit-setup.exe");
    if (compiled.status === 0 && existsSync(built)) {
      const setupPath = resolve(outDir, "Orbit-setup.exe");
      rmSync(setupPath, { force: true });
      copyFileSync(built, setupPath);
      files.setup = {
        path: "Orbit-setup.exe",
        bytes: statSync(setupPath).size,
        sha256: sha256(setupPath),
      };
      console.log(
        `NSH_INSTALLER_OK path=${setupPath} bytes=${files.setup.bytes} sha256=${files.setup.sha256.slice(0, 16)}`,
      );
    } else {
      console.warn("[package] ISCC 编译失败，保持仅便携 zip");
    }
  } else if (existsSync(iss)) {
    console.warn("[package] 未找到 ISCC（Inno Setup 6），保持仅便携 zip");
  }
}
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
