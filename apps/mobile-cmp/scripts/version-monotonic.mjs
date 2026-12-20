#!/usr/bin/env node
/**
 * version-monotonic.mjs — CMP 端 versionCode 单调性硬门禁（发版作业 verify-version）。
 *
 * 为什么需要：versionCode 抄自 `apps/mobile/pubspec.yaml` 的 `+build`，但
 * `sync-version.mjs --check` 只验证「本次写入是幂等的」，无法发现「手改版本后
 * versionCode 未递增」——同一 versionCode 覆盖发布会让已安装用户无法升级，
 * 也会破坏 Play 的可追溯性。
 *
 * 口径：与「上一个包含 CMP 工程的 v* tag」比较，当前 versionCode 必须严格大于它。
 * - 只认 HEAD 的祖先 tag（hotfix 分支上的未来 tag 不参与）；
 * - 首个 CMP tag（上一 tag 里还没有 apps/mobile-cmp）视为首版，直接通过；
 * - 无 git / 无 tag 的环境（打包快照）输出 SKIP，退出码 0。
 *
 * 用法：node apps/mobile-cmp/scripts/version-monotonic.mjs
 * 输出：VERSION_MONOTONIC_OK <code> / VERSION_MONOTONIC_SKIP <reason>
 */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const BUILD_FILE = "apps/mobile-cmp/androidApp/build.gradle.kts";
const CURRENT_BUILD = path.join(ROOT, BUILD_FILE);
const PACKAGE_JSON = path.join(ROOT, "apps/desktop-tauri/package.json");

function readCurrentCode() {
  const text = readFileSync(CURRENT_BUILD, "utf8");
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

function main() {
  const currentCode = readCurrentCode();
  const currentVersion = JSON.parse(readFileSync(PACKAGE_JSON, "utf8")).version;
  if (!Number.isInteger(currentCode) || currentCode <= 0) {
    console.error("无法从 androidApp/build.gradle.kts 解析 versionCode");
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
    let shallow = "";
    try {
      shallow = git(["rev-parse", "--is-shallow-repository"]);
    } catch {
      /* 无法判定按非浅仓处理 */
    }
    if (shallow === "true") {
      console.error("VERSION_MONOTONIC_FAIL 浅克隆缺少历史 tag，无法校验单调性（请 fetch-depth: 0 / git fetch --tags）");
      return 1;
    }
    console.log(`VERSION_MONOTONIC_OK ${currentCode}（仓库尚无历史 tag，首个版本）`);
    return 0;
  }

  const currentTag = `v${currentVersion}`;
  let previous = null;
  for (const tag of tags) {
    if (tag === currentTag) continue;
    try {
      git(["merge-base", "--is-ancestor", tag, "HEAD"]);
    } catch {
      continue; // 非 HEAD 祖先：不参与单调口径
    }
    let text;
    try {
      text = git(["show", `${tag}:${BUILD_FILE}`]);
    } catch {
      continue; // 该 tag 里还没有 CMP 工程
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
      `versionCode 未递增：当前 ${currentCode} <= ${previous.tag} 的 ${previous.code}\n` +
        "同一 versionCode 覆盖发布会导致已安装用户无法升级。请先 `pnpm bump X.Y.Z`（同步 +build）。",
    );
    return 1;
  }
  console.log(`VERSION_MONOTONIC_OK ${currentCode} > ${previous.code}（${previous.tag}）`);
  return 0;
}

process.exit(main());
