#!/usr/bin/env node
/**
 * version-monotonic.mjs — CMP 端 versionCode 单调性硬门禁（发版作业 verify-version）。
 *
 * 口径：与「上一个包含 CMP 工程的 v* tag」比较，当前 versionCode 必须严格大于它。
 * - 只认 HEAD 的祖先 tag（非祖先 tag 跳过；git 错误 fail-closed）；
 * - 首个 CMP tag（上一 tag 里还没有 apps/mobile-cmp）视为首版，直接通过；
 * - shllow clone 一律 fail-closed（缺历史无法证明单调）；no-git 同样失败。
 *
 * 用法：node apps/mobile-cmp/scripts/version-monotonic.mjs [--self-test]
 * 输出：VERSION_MONOTONIC_OK <code>
 */
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = process.env.ORBIT_VERSION_ROOT
  ? path.resolve(process.env.ORBIT_VERSION_ROOT)
  : path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const BUILD_FILE = "apps/mobile-cmp/androidApp/build.gradle.kts";
const PACKAGE_FILE = "apps/desktop-tauri/package.json";

function readCurrentCode() {
  const text = readFileSync(path.join(ROOT, BUILD_FILE), "utf8");
  const match = /versionCode\s*=\s*(\d+)/.exec(text);
  return match ? Number(match[1]) : NaN;
}

function git(args) {
  return execFileSync("git", args, {
    cwd: ROOT,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  }).trim();
}

function runGit(args, cwd) {
  return execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
}

function main() {
  let currentCode;
  let currentVersion;
  try {
    currentCode = readCurrentCode();
    currentVersion = JSON.parse(readFileSync(path.join(ROOT, PACKAGE_FILE), "utf8")).version;
  } catch (e) {
    console.error(`VERSION_MONOTONIC_FAIL 读取版本文件失败：${e.message}`);
    return 1;
  }
  if (!Number.isInteger(currentCode) || currentCode <= 0) {
    console.error("VERSION_MONOTONIC_FAIL 无法从 androidApp/build.gradle.kts 解析 versionCode");
    return 1;
  }

  try {
    const shallow = git(["rev-parse", "--is-shallow-repository"]);
    if (shallow === "true") {
      console.error(
        "VERSION_MONOTONIC_FAIL 浅克隆缺历史 tag，无法校验单调性（请 fetch-depth: 0 / git fetch --tags）",
      );
      return 1;
    }
  } catch {
    console.error("VERSION_MONOTONIC_FAIL 无法读取 git 仓库状态（fail-closed；请在完整 git 仓库运行）");
    return 1;
  }

  let tags;
  try {
    tags = git(["tag", "--list", "v*", "--sort=-v:refname"]).split("\n").filter(Boolean);
  } catch {
    console.error("VERSION_MONOTONIC_FAIL 无法读取 git 标签（fail-closed；请在完整 git 仓库运行）");
    return 1;
  }
  if (tags.length === 0) {
    console.log(`VERSION_MONOTONIC_OK ${currentCode}（仓库尚无历史 tag，首个版本）`);
    return 0;
  }

  const currentTag = `v${currentVersion}`;
  let previous = null;
  for (const tag of tags) {
    if (tag === currentTag) continue;
    let ancestor = false;
    try {
      git(["merge-base", "--is-ancestor", tag, "HEAD"]);
      ancestor = true;
    } catch (e) {
      if (e?.status === 1) ancestor = false; // 非 HEAD 祖先：不参与单调口径
      else {
        console.error(`VERSION_MONOTONIC_FAIL 检查 tag ${tag} 祖先关系失败：${e.message}`);
        return 1;
      }
    }
    if (!ancestor) continue;
    let text;
    try {
      text = git(["show", `${tag}:${BUILD_FILE}`]);
    } catch {
      let present = "";
      try {
        present = git(["ls-tree", "-r", "--name-only", tag, "--", BUILD_FILE]);
      } catch (e) {
        console.error(`VERSION_MONOTONIC_FAIL 读取 tag ${tag} 文件树失败：${e.message}`);
        return 1;
      }
      if (!present) continue; // 该 tag 里还没有 CMP 工程
      console.error(`VERSION_MONOTONIC_FAIL 无法读取 ${tag}:${BUILD_FILE}`);
      return 1;
    }
    if (!/versionCode\s*=/.test(text)) continue;
    const match = /versionCode\s*=\s*(\d+)/.exec(text);
    if (!match) {
      console.error(`VERSION_MONOTONIC_FAIL ${tag} 内 ${BUILD_FILE} 存在但无法解析 versionCode`);
      return 1;
    }
    previous = { tag, code: Number(match[1]) };
    break;
  }

  if (!previous) {
    console.log(`VERSION_MONOTONIC_OK ${currentCode}（首个 CMP 版本，无上一 tag）`);
    return 0;
  }
  if (currentCode <= previous.code) {
    console.error(
      `VERSION_MONOTONIC_FAIL versionCode 未递增：当前 ${currentCode} <= ${previous.tag} 的 ${previous.code}\n` +
        "同一 versionCode 覆盖发布会导致已安装用户无法升级。请先 `pnpm bump X.Y.Z`（同步 +build）。",
    );
    return 1;
  }
  console.log(`VERSION_MONOTONIC_OK ${currentCode} > ${previous.code}（${previous.tag}）`);
  return 0;
}

function selfTest() {
  const tmp = mkdtempSync(path.join(tmpdir(), "orbit-version-monotonic-"));
  const write = (code, version) => {
    mkdirSync(path.join(tmp, "apps/mobile-cmp/androidApp"), { recursive: true });
    mkdirSync(path.join(tmp, "apps/desktop-tauri"), { recursive: true });
    writeFileSync(path.join(tmp, BUILD_FILE), `versionCode = ${code}\n`);
    writeFileSync(path.join(tmp, PACKAGE_FILE), JSON.stringify({ version }));
  };
  const run = () =>
    spawnSync(process.execPath, [fileURLToPath(import.meta.url)], {
      env: { ...process.env, ORBIT_VERSION_ROOT: tmp },
      encoding: "utf8",
    });
  const assert = (cond, label) => {
    if (!cond) throw new Error(`self-test 失败：${label}`);
  };
  try {
    runGit(["init", "-q"], tmp);
    runGit(["config", "user.email", "selftest@example.com"], tmp);
    runGit(["config", "user.name", "selftest"], tmp);
    write(1, "0.1.0");
    runGit(["add", "."], tmp);
    runGit(["commit", "-qm", "init"], tmp);
    runGit(["tag", "v0.1.0"], tmp);
    write(2, "0.1.1");
    runGit(["add", "."], tmp);
    runGit(["commit", "-qm", "next"], tmp);
    let r = run();
    assert(r.status === 0 && r.stdout.includes("VERSION_MONOTONIC_OK 2"), "递增版本应通过");
    write(1, "0.1.1");
    r = run();
    assert(r.status === 1 && r.stderr.includes("未递增"), "未递增 versionCode 应 fail-closed");
    write(NaN, "0.1.1");
    r = run();
    assert(r.status === 1 && r.stderr.includes("解析 versionCode"), "versionCode 缺失应失败");
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  const noGit = mkdtempSync(path.join(tmpdir(), "orbit-version-nogit-"));
  try {
    mkdirSync(path.join(noGit, "apps/mobile-cmp/androidApp"), { recursive: true });
    mkdirSync(path.join(noGit, "apps/desktop-tauri"), { recursive: true });
    writeFileSync(path.join(noGit, BUILD_FILE), "versionCode = 1\n");
    writeFileSync(path.join(noGit, PACKAGE_FILE), JSON.stringify({ version: "0.1.0" }));
    const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url)], {
      env: { ...process.env, ORBIT_VERSION_ROOT: noGit },
      encoding: "utf8",
    });
    assert(r.status === 1 && r.stderr.includes("fail-closed"), "非 git 目录应 fail-closed");
  } finally {
    rmSync(noGit, { recursive: true, force: true });
  }
  console.log("VERSION_MONOTONIC_SELF_TEST_OK（递增/未递增/解析失败/非 git 4 项）");
}

if (process.argv.includes("--self-test")) {
  selfTest();
} else {
  process.exit(main());
}
