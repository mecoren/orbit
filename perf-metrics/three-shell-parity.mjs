#!/usr/bin/env node
/**
 * 三壳 GPUI 视觉真值基线门禁（零依赖）。
 *
 * W0 契约（docs/76）：
 * - GPUI 关键视觉源码必须仍停在 manifest 钉住的 commit（Git blob 哈希 + 已提交 src 无漂移；
 *   并发会话未提交 WIP 不触发误报）；
 * - Rune / Rune Kit 与 NSH 的上游锁定版本必须与 manifest、关于/OSS 版本串、工具链一致；
 * - 三壳设置分区与关于页签信息架构一致（当前 13 分区 + 独立关于页 4 标签）。
 *
 * 只锁稳定、可复算的事实；页面像素/交互的逐项对照由三壳场景采集脚本负责。
 * 新增/调整基线时改 `three-shell-baseline.json`，不要放宽这里的比较。
 */
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => readFileSync(join(root, rel), "utf8");
const sha256At = (commit, rel) =>
  createHash("sha256")
    .update(execFileSync("git", ["-C", root, "show", `${commit}:${rel}`], { maxBuffer: 64 * 1024 * 1024 }))
    .digest("hex");
const sameList = (a, b) => a.length === b.length && a.every((item, index) => item === b[index]);

function parseGpuiSettings(source) {
  const start = source.indexOf("pub fn label(self)");
  const end = source.indexOf("/// 导航图标", start);
  if (start < 0) return [];
  const region = source.slice(start, end > start ? end : undefined);
  return [...region.matchAll(/Self::\w+\s*=>\s*"([^"]+)"/g)].map((match) => match[1]);
}

function parseGpuiAboutTabs(source) {
  const start = source.indexOf("impl AboutTab");
  const end = source.indexOf("fn icon(self)", start);
  if (start < 0) return [];
  const region = source.slice(start, end > start ? end : undefined);
  return [...region.matchAll(/AboutTab::\w+\s*=>\s*"([^"]+)"/g)].map((match) => match[1]);
}

/** Rune 设置导航按 `.child(item(...))` / `.child(变量)` 顺序解析，避免定义行先于导航行。 */
function parseRuneSettings(source) {
  const navStart = source.indexOf('.child(item("set-appearance"');
  const navEnd = source.indexOf(".scroll_with_bar(p)", navStart);
  if (navStart < 0 || navEnd < 0) return [];
  const defs = new Map(
    [...source.matchAll(/let (\w+) = item\("set-[^"]*",\s*"([^"]+)"[^;]*;/g)].map(
      (match) => [match[1], match[2]],
    ),
  );
  const region = source.slice(navStart, navEnd);
  const labels = [];
  for (const match of region.matchAll(/\.child\((?:item\("[^"]*",\s*"([^"]+)"|(\w+))/g)) {
    const label = match[1] ?? defs.get(match[2]);
    if (label) labels.push(label);
  }
  return labels;
}

function parseRuneAboutTabs(source) {
  const block = source.match(/const TABS: \[&str; \d+\] = \[([^\]]+)\]/);
  if (!block) return [];
  return [...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
}

function parseNshSettings(source) {
  const start = source.indexOf("const SETTINGS_SECTIONS");
  const end = source.indexOf("];", start);
  if (start < 0 || end < 0) return [];
  const region = source.slice(start, end);
  return [...region.matchAll(/label:\s*"([^"]+)"/g)].map((match) => match[1]);
}

function parseRuneRevs(cargoSource) {
  return [...cargoSource.matchAll(/rev = "([0-9a-f]{40})"/g)].map((match) => match[1]);
}

function git(args) {
  return execFileSync("git", ["-C", root, ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
}

function collectChecks(manifest) {
  const checks = [];
  const push = (label, ok, detail = "") => checks.push({ label, ok: Boolean(ok), detail });

  // ── GPUI 基线锁定 ──────────────────────────────────────────────────────
  // 基线取「钉住的 commit」，不取工作区：并发会话可能正在改 GPUI 其它功能，
  // 未提交 WIP 不改变本条视觉基线；已提交变更（HEAD 前进）才会触发基线重定。
  for (const [rel, expected] of Object.entries(manifest.gpui.referenceFiles)) {
    const actual = sha256At(manifest.gpui.commit, rel);
    push(`GPUI 基线提交文件未漂移：${rel}`, actual === expected, actual === expected ? "" : `期望 ${expected}，实际 ${actual}`);
  }
  let gpuiDrift = "";
  try {
    gpuiDrift = git(["diff", "--name-only", manifest.gpui.commit, "HEAD", "--", "apps/desktop-gpui/src"]);
  } catch (error) {
    gpuiDrift = `git 检查失败：${error.message}`;
  }
  push(
    `GPUI 已提交 src 相对基线提交 ${manifest.gpui.commit.slice(0, 8)} 无漂移`,
    gpuiDrift === "",
    gpuiDrift === "" ? "" : gpuiDrift,
  );

  // ── 上游版本锁 ────────────────────────────────────────────────────────
  const rune = manifest.upstream.rune;
  const runeCargo = read("apps/desktop-rune/Cargo.toml");
  const runeRevs = parseRuneRevs(runeCargo);
  push(
    "Rune/Rune Kit 五处 rev 与基线一致",
    runeRevs.length === 5 && runeRevs.every((rev) => rev === rune.rev),
    `找到 ${runeRevs.length} 处：${[...new Set(runeRevs)].join(", ")}`,
  );
  push(
    "Rune 工具链与基线一致",
    new RegExp(`channel\\s*=\\s*"${rune.toolchain.replaceAll(".", "\\.")}"`).test(
      read("apps/desktop-rune/rust-toolchain.toml"),
    ),
  );
  const runeSettings = read("apps/desktop-rune/src/views/settings.rs");
  for (const needle of rune.aboutStrings) {
    push(`Rune 关于/诊断版本串含「${needle}」`, runeSettings.includes(needle));
  }
  push(
    "Rune 设置页版本单测存在（OSS 版本随 rev 同步）",
    runeSettings.includes("oss_rune_version_tracks_cargo_manifest_rev"),
  );

  const nsh = manifest.upstream.nsh;
  const nshAbout = read("apps/desktop-nsh/app/about.ts");
  push(`NSH 关于页版本串为「${nsh.versionLabel}」`, nshAbout.includes(nsh.versionLabel));
  push(
    `NSH nsh-core 精确锁版 =${nsh.nshCore}`,
    read("apps/desktop-nsh/ext/orbit-native/Cargo.toml").includes(`nsh-core = "=${nsh.nshCore}"`),
  );
  push(
    "NSH 工具链与基线一致",
    new RegExp(`channel\\s*=\\s*"${nsh.toolchain.replaceAll(".", "\\.")}"`).test(
      read("apps/desktop-nsh/rust-toolchain.toml"),
    ),
  );

  // ── 信息架构：设置分区 / 关于标签 ──────────────────────────────────────
  const gpuiSettings = parseGpuiSettings(read("apps/desktop-gpui/src/views/settings.rs"));
  const runeSettingsLabels = parseRuneSettings(runeSettings);
  const nshSettingsLabels = parseNshSettings(read("apps/desktop-nsh/app/settings.tsx"));
  const expectedSettings = manifest.inventory.settingsSections;
  push(
    `GPUI 设置分区清单 = ${expectedSettings.length} 项`,
    sameList(gpuiSettings, expectedSettings),
    `实际 ${gpuiSettings.length} 项：${gpuiSettings.join("/")}`,
  );
  push(
    "Rune 设置分区顺序与 GPUI 一致",
    sameList(runeSettingsLabels, expectedSettings),
    `实际 ${runeSettingsLabels.length} 项：${runeSettingsLabels.join("/")}`,
  );
  push(
    "NSH 设置分区顺序与 GPUI 一致",
    sameList(nshSettingsLabels, expectedSettings),
    `实际 ${nshSettingsLabels.length} 项：${nshSettingsLabels.join("/")}`,
  );

  const gpuiAboutTabs = parseGpuiAboutTabs(read("apps/desktop-gpui/src/app.rs"));
  const runeAboutTabs = parseRuneAboutTabs(runeSettings);
  const expectedTabs = manifest.inventory.aboutTabs;
  push(
    "GPUI 关于页签 = 4 项",
    sameList(gpuiAboutTabs, expectedTabs),
    `实际：${gpuiAboutTabs.join("/")}`,
  );
  push(
    "Rune 关于页签顺序与 GPUI 一致",
    sameList(runeAboutTabs, expectedTabs),
    `实际：${runeAboutTabs.join("/")}`,
  );

  return checks;
}

function selfTest(manifest) {
  const checks = [];
  const assert = (label, condition) => checks.push({ label, ok: Boolean(condition) });
  assert(
    "解析 GPUI 设置标签",
    sameList(
      parseGpuiSettings('    pub fn label(self) -> &\'static str {\n        match self {\n            Self::A => "外观",\n            Self::B => "数据",\n        }\n    }\n/// 导航图标'),
      ["外观", "数据"],
    ),
  );
  assert(
    "解析 Rune 导航顺序（变量项不抢序）",
    sameList(
      parseRuneSettings(
        'let conflicts = item("set-conflicts", "冲突记录", &icons::X, 9);\n.child(item("set-appearance", "外观", &icons::Y, 0))\n.child(conflicts)\n.child(item("set-data", "数据", &icons::Z, 1))\n.scroll_with_bar(p)',
      ),
      ["外观", "冲突记录", "数据"],
    ),
  );
  assert(
    "解析 NSH 设置标签",
    sameList(
      parseNshSettings('const SETTINGS_SECTIONS = [\n  { key: "appearance", label: "外观", icon: "A" },\n  { key: "data", label: "数据", icon: "B" },\n];'),
      ["外观", "数据"],
    ),
  );
  assert("设置清单顺序差异可被拦下", !sameList(["外观", "数据"], ["数据", "外观"]));
  assert("上游 rev 读取", parseRuneRevs('rev = "' + "a".repeat(40) + '"').length === 1);
  assert("基线 manifest 分区数非空", manifest.inventory.settingsSections.length > 0);
  const failed = checks.filter((check) => !check.ok);
  console.log(
    `${failed.length === 0 ? "THREE_SHELL_PARITY_SELFTEST_OK" : "THREE_SHELL_PARITY_SELFTEST_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
  );
  for (const check of failed) console.log(`  FAIL ${check.label}`);
  process.exit(failed.length === 0 ? 0 : 1);
}

const manifest = JSON.parse(read("perf-metrics/three-shell-baseline.json"));
if (process.argv.includes("--self-test")) selfTest(manifest);

const checks = collectChecks(manifest);
const failed = checks.filter((check) => !check.ok);
for (const check of checks) {
  if (check.ok) console.log(`  ok   ${check.label}`);
  else console.log(`  FAIL ${check.label}${check.detail ? ` — ${check.detail}` : ""}`);
}
console.log(
  `\n${failed.length === 0 ? "THREE_SHELL_PARITY_OK" : "THREE_SHELL_PARITY_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
);
process.exit(failed.length === 0 ? 0 : 1);
