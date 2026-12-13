#!/usr/bin/env node
/**
 * GPUI 对齐度校验报告（零依赖，跨平台）。
 *
 * 为什么需要它：GPUI 壳与 Tauri 主线的对齐由多条链路共同保证——版本单一源、
 * CI 双平台 job、三平台发布资产与独立更新清单、NSIS 安装语义、应用内更新验签、
 * 跨壳 core API 白名单。任何一条被单独改动都不会让单测变红，只会让「发版时才发现」
 * （18ab §5 即安装链只在 release job 里跑）。本脚本把这些锚点固化成一个可定期
 * 运行的报告：退出码 0 = 全部对齐；1 = 有漂移。
 *
 * 口径（docs/18ac §0 C-O5）：只校验「存在性 + 关键语义串」，不执行 cargo / 不联网；
 * 与 `perf-metrics/gpui-parity.mjs` 是互补关系——后者查 core API 差集，本脚本查
 * 版本/流程/安装/更新链。
 *
 * 用法：node apps/desktop-gpui/scripts/parity-report.mjs
 */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "../../..");
const read = (rel) => readFileSync(path.join(ROOT, rel), "utf8");
const has = (text, needle) => text.includes(needle);

/** 收集结果：{ id, title, ok, detail }。 */
const results = [];
function check(id, title, fn) {
  try {
    const detail = fn();
    results.push({ id, title, ok: true, detail });
  } catch (error) {
    results.push({ id, title, ok: false, detail: error.message });
  }
}
function assert(condition, message) {
  if (!condition) throw new Error(message);
}

check("version", "版本单一源（pnpm bump:check）", () => {
  const out = execFileSync(process.execPath, ["scripts/bump-version.mjs", "--check"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  assert(has(out, "VERSION_SYNC_OK"), `未输出 VERSION_SYNC_OK：${out.trim()}`);
  return "VERSION_SYNC_OK";
});

check("ci-gpui", "CI：gpui-shell 双平台 job 与门禁步骤", () => {
  const ci = read(".github/workflows/ci.yml");
  for (const job of ["gpui-shell:", "gpui-shell-unix:"]) {
    assert(has(ci, job), `缺少 job ${job}`);
  }
  for (const step of [
    "build_gpui.bat check --bins --examples",
    "build_gpui.bat clippy --lib -- -D warnings",
    "build_gpui.bat test --test pure_logic",
    "build_gpui.bat test --features ui-test --test ui_behavior",
    "cargo fmt --check",
  ]) {
    assert(has(ci, step), `gpui-shell 缺少步骤：${step}`);
  }
  assert(has(ci, "perf-metrics/gpui-parity.mjs"), "perf-gate 未接跨壳一致性审计");
  assert(
    has(ci, "perf-metrics/ui-entry-parity.mjs"),
    "perf-gate 未接跨壳 UI 入口审计",
  );
  assert(
    has(ci, "apps/desktop-gpui/scripts/parity-report.mjs"),
    "perf-gate 未接本对齐度报告",
  );
  return "job ×2 + check/clippy/fmt/pure_logic/ui_behavior + parity ×2";
});

check("release", "发布链：三平台 GPUI 资产 + latest-gpui.json + 安装冒烟", () => {
  const release = read(".github/workflows/release.yml");
  for (const job of [
    "gpui-windows:",
    "gpui-macos:",
    "gpui-linux:",
    "publish-gpui-manifest:",
  ]) {
    assert(has(release, job), `缺少 job ${job}`);
  }
  for (const anchor of [
    "latest-gpui.json",
    "build-installer.ps1",
    "package-macos.sh",
    "package-linux.sh",
    "orbit-gpui.exe missing after update",
    "orbit-gpui.exe not removed",
  ]) {
    assert(has(release, anchor), `release.yml 缺少锚点：${anchor}`);
  }
  return "windows/macos/linux + manifest + install/update/uninstall smoke";
});

check("installer", "安装器：NSIS 语义与卸载保留数据", () => {
  for (const file of [
    "apps/desktop-gpui/installer/orbit-gpui.nsi",
    "apps/desktop-gpui/scripts/build-installer.ps1",
    "apps/desktop-gpui/scripts/package-macos.sh",
    "apps/desktop-gpui/scripts/package-linux.sh",
  ]) {
    assert(existsSync(path.join(ROOT, file)), `缺少 ${file}`);
  }
  const nsi = read("apps/desktop-gpui/installer/orbit-gpui.nsi");
  assert(has(nsi, 'InstallDir "$LOCALAPPDATA\\${INSTALL_SUBDIR}"'), "安装目录不是 LOCALAPPDATA 侧装");
  assert(has(nsi, 'RMDir "$INSTDIR"'), "卸载未清理安装目录");
  // 数据目录（%APPDATA% / %LOCALAPPDATA% 下的库）不得被卸载器递归删除。
  for (const forbidden of ['RMDir /r "$APPDATA', 'RMDir /r "$LOCALAPPDATA']) {
    assert(!has(nsi, forbidden), `卸载器递归删除用户数据：${forbidden}`);
  }
  return "LOCALAPPDATA 侧装；卸载仅清 $INSTDIR，不触碰数据目录";
});

check("updater", "应用内更新：独立清单 + 与 Tauri 同值公钥", () => {
  const updater = read("apps/desktop-gpui/src/updater.rs");
  assert(has(updater, "latest-gpui.json"), "更新器未指向 latest-gpui.json");
  assert(has(updater, "UPDATE_PUBKEY"), "更新器缺少公钥常量");
  assert(has(updater, "verify_signature"), "更新器缺少验签调用");
  const conf = read("apps/desktop/src-tauri/tauri.conf.json");
  const pubkey = updater.match(/UPDATE_PUBKEY: &str = "([^"]+)"/);
  assert(pubkey, "无法解析 UPDATE_PUBKEY");
  assert(has(conf, pubkey[1]), "GPUI 公钥与 Tauri updater.pubkey 不一致");
  assert(has(conf, "latest.json"), "Tauri 更新清单缺失");
  return "latest-gpui.json + minisign 验签 + 与 Tauri 同值公钥";
});

check("docs", "文档链：状态源可索引、上游策略在位", () => {
  const index = read("docs/README.md");
  assert(has(index, "18ac-gpui-parity-cycle-report.md"), "docs/README 未索引 18ac");
  assert(has(index, "18ad-gpui-parity-round29.md"), "docs/README 未索引 18ad");
  assert(existsSync(path.join(ROOT, "docs/20_gpui上游维护与升级策略.md")), "缺少 docs/20");
  const agents = read("AGENTS.md");
  assert(has(agents, "gpui-parity.mjs"), "AGENTS 未登记跨壳一致性门禁");
  return "18ac/18ad 已索引；docs/20 与 AGENTS 门禁登记在位";
});

check("updater-keys", "更新清单平台键与 updater.rs 的查找键一致", () => {
  // 清单键写错不会让任何构建变红，只会让对应平台的更新检查报
  // 「清单缺少当前平台产物」——发布后才发现，故在 CI 静态对齐。
  const updater = read("apps/desktop-gpui/src/updater.rs");
  const release = read(".github/workflows/release.yml");
  const known = new Set(
    [...updater.matchAll(/&\[([^\]]+)\]/g)].flatMap((match) =>
      [...match[1].matchAll(/"([a-z0-9-]+)"/g)].map((key) => key[1]),
    ),
  );
  const shipped = new Set(
    [...release.matchAll(/^\s+"([a-z0-9-]+)": \{ signature: \$/gm)].map((match) => match[1]),
  );
  assert(known.size > 0, "无法解析 updater.rs platform_keys");
  assert(shipped.size > 0, "无法解析 release.yml latest-gpui.json 平台键");
  for (const key of shipped) {
    assert(known.has(key), `清单键 ${key} 不在 updater.rs platform_keys 中`);
  }
  return `清单 ${[...shipped].join(" / ")} 全部可被 updater.rs 命中`;
});

check("cross-shell", "跨壳能力一致性（复用 gpui-parity.mjs）", () => {
  const out = execFileSync(process.execPath, ["perf-metrics/gpui-parity.mjs"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  assert(has(out, "GPUI_PARITY_OK"), `gpui-parity 未通过：${out.trim()}`);
  return out.trim().split("\n").at(-2) ?? "GPUI_PARITY_OK";
});

check("ui-entry", "跨壳 UI 入口（设置分类 + 顶层路由）", () => {
  const out = execFileSync(process.execPath, ["perf-metrics/ui-entry-parity.mjs"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  assert(has(out, "UI_ENTRY_PARITY_OK"), `ui-entry-parity 未通过：${out.trim()}`);
  return out.trim();
});

const failed = results.filter((r) => !r.ok);
const lines = [
  "# GPUI 对齐度校验报告（Tauri 主线 ↔ GPUI 壳）",
  "",
  "| # | 校验项 | 结果 | 证据 / 失败原因 |",
  "| --- | --- | --- | --- |",
  ...results.map(
    (r, i) => `| ${i + 1} | ${r.title} | ${r.ok ? "✅" : "❌"} | ${r.detail.replaceAll("|", "\\|")} |`,
  ),
  "",
  failed.length === 0
    ? `PARITY_REPORT_OK（${results.length}/${results.length}）`
    : `PARITY_REPORT_FAILED（${failed.length}/${results.length} 项漂移）`,
];
console.log(lines.join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
