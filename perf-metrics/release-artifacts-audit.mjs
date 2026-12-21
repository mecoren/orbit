#!/usr/bin/env node
/**
 * 本机发布产物新鲜度审计（零依赖；发布前/本地验收用，不依赖 CI）。
 *
 * 为什么需要它：版本单一来源已到 0.1.5 时，旧 0.1.4 包、无清单包或 debug 二进制
 * 仍可能被误当「最新产物」拿去做性能/冒烟；本脚本把「产物是否存在、版本是否
 * 等于 package.json、清单字节/sha256 是否一致」变成可复跑判据。
 *
 * 用法：
 *   node perf-metrics/release-artifacts-audit.mjs            # 打印状态，恒 exit 0
 *   node perf-metrics/release-artifacts-audit.mjs --gate     # 陈旧/清单不一致 exit 1
 *   node perf-metrics/release-artifacts-audit.mjs --require  # 任一壳缺产物也 exit 1
 */
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const GATE = process.argv.includes("--gate");
const REQUIRE = process.argv.includes("--require");
const readJson = (rel) => JSON.parse(readFileSync(path.join(ROOT, rel), "utf8"));
const version = readJson("apps/desktop-tauri/package.json").version;
const info = (rel) => {
  const full = path.join(ROOT, rel);
  if (!existsSync(full)) return null;
  const stat = statSync(full);
  if (!stat.isFile() || stat.size <= 0) return null;
  return { path: rel, bytes: stat.size, sha256: createHash("sha256").update(readFileSync(full)).digest("hex") };
};
const listMatching = (relDir, pattern) => {
  const dir = path.join(ROOT, relDir);
  if (!existsSync(dir)) return [];
  return readdirSync(dir).filter((name) => pattern.test(name)).sort();
};

const rows = [];
const stale = [];
const missing = [];
const record = (shell, status, detail) => rows.push({ shell, status, detail });

// NSH：以 artifact-manifest.json 为版本/字节/sha256 真值（package-windows.mjs 产出）。
{
  const nshVersion = readJson("apps/desktop-nsh/nsh.json").version;
  if (nshVersion !== version) stale.push(`NSH nsh.json=${nshVersion} != ${version}`);
  const manifestRel = "apps/desktop-nsh/.nsh/out/artifact-manifest.json";
  const manifest = existsSync(path.join(ROOT, manifestRel)) ? readJson(manifestRel) : null;
  const exe = info("apps/desktop-nsh/.nsh/out/Orbit/Orbit.exe");
  if (!manifest) {
    if (exe) {
      stale.push("NSH 有旧产物但缺 artifact-manifest.json（无法证明版本/哈希）");
      record("NSH", "STALE", `exe=${exe.bytes}B 无 artifact-manifest.json`);
    } else {
      missing.push("NSH 无打包产物");
      record("NSH", "MISSING", "先运行 scripts/package-windows.mjs");
    }
  } else if (manifest.version !== version) {
    stale.push(`NSH artifact version=${manifest.version} != ${version}`);
    record("NSH", "STALE", `manifest=${manifest.version} 当前=${version}`);
  } else {
    const mismatches = [];
    for (const [key, entry] of Object.entries(manifest.files ?? {})) {
      const actual = info(path.join("apps/desktop-nsh/.nsh/out", entry.path));
      if (!actual) mismatches.push(`${key} 缺失`);
      else if (actual.bytes !== entry.bytes || actual.sha256 !== entry.sha256) {
        mismatches.push(`${key} 字节/sha256 与清单不一致`);
      }
    }
    if (mismatches.length > 0) {
      stale.push(`NSH ${mismatches.join("；")}`);
      record("NSH", "STALE", mismatches.join("；"));
    } else {
      const zip = manifest.files?.versionedZip;
      record(
        "NSH",
        "OK",
        `v${manifest.version} build=${manifest.build} zip=${zip?.bytes}B sha256=${String(zip?.sha256 ?? "").slice(0, 16)} updaterSecret=${manifest.updaterSecretConfigured ? "yes" : "no"}`,
      );
    }
  }
}

// GPUI / Rune：release exe + 当前版本安装器；存在其他版本安装器视为陈旧。
for (const [shell, dir, exeName, installerPrefix] of [
  ["GPUI", "apps/desktop-gpui/target/release", "orbit-gpui.exe", "Orbit-GPUI"],
  ["Rune", "apps/desktop-rune/target/release", "orbit-rune.exe", "Orbit-Rune"],
]) {
  const exe = info(path.join(dir, exeName));
  const installerRel = path.join(dir, `${installerPrefix}_${version}_x64-setup.exe`);
  const installer = info(installerRel);
  const oldInstallers = listMatching(dir, new RegExp(`^${installerPrefix}_.*_x64-setup\.exe$`)).filter(
    (name) => !name.includes(`_${version}_`),
  );
  if (!exe && !installer) {
    missing.push(`${shell} 无 release 产物`);
    record(shell, "MISSING", `${exeName}/安装器均不存在（${oldInstallers.length > 0 ? `仅有旧安装器 ${oldInstallers.join(",")}` : "需先构建 release"}）`);
    if (oldInstallers.length > 0) stale.push(`${shell} 仅有旧安装器 ${oldInstallers.join(",")}`);
    continue;
  }
  if (oldInstallers.length > 0) stale.push(`${shell} 存在旧版本安装器 ${oldInstallers.join(",")}`);
  if (!exe) {
    missing.push(`${shell} 缺 release exe`);
    record(shell, "PARTIAL", `有安装器但无 ${exeName}`);
    continue;
  }
  if (!installer) {
    missing.push(`${shell} 缺当前版本安装器 ${installerPrefix}_${version}_x64-setup.exe`);
    record(shell, "PARTIAL", `exe=${exe.bytes}B 无 v${version} 安装器${oldInstallers.length ? `；旧安装器=${oldInstallers.join(",")}` : ""}`);
    continue;
  }
  record(
    shell,
    "OK",
    `v${version} exe=${exe.bytes}B sha256=${exe.sha256.slice(0, 16)} setup=${installer.bytes}B sha256=${installer.sha256.slice(0, 16)}`,
  );
}

for (const row of rows) {
  console.log(`${row.status.padEnd(7)} ${row.shell.padEnd(4)} ${row.detail}`);
}
if (stale.length > 0) {
  console.error(`\nSTALE（${stale.length} 项）：`);
  for (const item of stale) console.error(` - ${item}`);
}
if (missing.length > 0) {
  console.log(`\nMISSING（${missing.length} 项，非 --require 不拦停）：`);
  for (const item of missing) console.log(` - ${item}`);
}
const failed = stale.length > 0 || (REQUIRE && missing.length > 0);
console.log(
  `\nRELEASE_ARTIFACTS_${failed ? "FAILED" : "OK"} version=${version} stale=${stale.length} missing=${missing.length}`,
);
process.exit(GATE && failed ? 1 : 0);
