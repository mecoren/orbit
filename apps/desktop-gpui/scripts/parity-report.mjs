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
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "../../..");
// 统一 LF：Windows autocrlf 检出的 Cargo.lock/CI 为 CRLF，精确串匹配（如
// `name = "gpui"\nversion = "0.3.0"`）在 CRLF 下会误报漂移。
const read = (rel) => readFileSync(path.join(ROOT, rel), "utf8").replaceAll("\r\n", "\n");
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
    "build_gpui.bat test --test workflow",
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
  return "job ×2 + check/clippy/fmt/pure_logic/ui_behavior/workflow + parity ×2";
});

check("workflow", "主路径工作流：任务全生命周期 + 同步配置 + 备份恢复", () => {
  const file = "apps/desktop-gpui/tests/workflow.rs";
  assert(existsSync(path.join(ROOT, file)), `缺少 ${file}`);
  const workflow = read(file);
  for (const test of [
    "workflow_create_complete_trash_restore_purge",
    "workflow_sync_config_roundtrip_preserves_credentials",
    "workflow_backup_export_and_restore_roundtrip",
  ]) {
    assert(has(workflow, test), `workflow.rs 缺少用例：${test}`);
  }
  for (const anchor of ["service::create_task", "service::delete_task", "service::restore_task", "service::purge_task", "service::load_snapshot"]) {
    assert(has(workflow, anchor), `workflow.rs 未走 GPUI 服务层：${anchor}`);
  }
  const ci = read(".github/workflows/ci.yml");
  assert(has(ci, "build_gpui.bat test --test workflow"), "CI Windows 未接 workflow 测试");
  assert(has(ci, "cargo test --test workflow"), "CI Unix 未接 workflow 测试");
  return "3 用例（任务生命周期/同步配置/备份恢复）+ CI 双平台步骤";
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
    "build_gpui.bat build --release --locked",
    "needs: [audit, ci, desktop]",
    "startsWith(github.ref, 'refs/tags/v') && inputs.dry_run != true",
    "orbit-gpui.exe missing after update",
    "orbit-gpui.exe not removed",
  ]) {
    assert(has(release, anchor), `release.yml 缺少锚点：${anchor}`);
  }
  assert(
    /gpui-windows:[\s\S]*?needs: \[audit, ci, desktop\]/.test(release) &&
      /gpui-macos:[\s\S]*?needs: \[audit, ci, desktop\]/.test(release) &&
      /gpui-linux:[\s\S]*?needs: \[audit, ci, desktop\]/.test(release),
    "GPUI 三平台作业必须都等 audit/ci/desktop（避免在 Release 未创建时上传 404）",
  );
  return "windows/macos/linux(--locked, needs audit/ci/desktop) + manifest + install/update/uninstall smoke";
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
  const conf = read("apps/desktop-tauri/src-tauri/tauri.conf.json");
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
  assert(has(index, "18aj-gpui-round35.md"), "docs/README 未索引 18aj");
  assert(has(index, "24_gpui-round36-gap-closure.md"), "docs/README 未索引 24（第 36 轮）");
  assert(has(index, "25_gpui-round37-workflow-and-residuals.md"), "docs/README 未索引 25（第 37 轮）");
  assert(existsSync(path.join(ROOT, "docs/20_gpui上游维护与升级策略.md")), "缺少 docs/20");
  assert(existsSync(path.join(ROOT, "docs/24_gpui-round36-gap-closure.md")), "缺少 docs/24");
  assert(existsSync(path.join(ROOT, "docs/25_gpui-round37-workflow-and-residuals.md")), "缺少 docs/25");
  const agents = read("AGENTS.md");
  assert(has(agents, "gpui-parity.mjs"), "AGENTS 未登记跨壳一致性门禁");
  assert(has(agents, "18aj-gpui-round35.md"), "AGENTS 当前状态源未登记 18aj");
  assert(has(agents, "24_gpui-round36-gap-closure.md"), "AGENTS 当前状态源未登记 24");
  assert(has(agents, "25_gpui-round37-workflow-and-residuals.md"), "AGENTS 当前状态源未登记 25");
  return "18ac/18ad/18aj/24/25 已索引；docs/20 与 AGENTS 门禁登记在位";
});

check("updater-keys", "更新清单平台键与 updater.rs 的查找键一致", () => {
  // 清单键写错不会让任何构建变红，只会让对应平台的更新检查报
  // 「清单缺少当前平台产物」——发布后才发现，故在 CI 静态对齐。
  const updater = read("apps/desktop-gpui/src/updater.rs");
  const release = read(".github/workflows/release.yml");
  const known = new Set(
    [...updater.matchAll(/&\[([^\]]+)\]/g)].flatMap((match) =>
      [...match[1].matchAll(/"([a-z0-9_-]+)"/g)].map((key) => key[1]),
    ),
  );
  const shipped = new Set(
    [...release.matchAll(/^\s+"([a-z0-9_-]+)": \{ signature: \$/gm)].map((match) => match[1]),
  );
  assert(known.size > 0, "无法解析 updater.rs platform_keys");
  assert(shipped.size > 0, "无法解析 release.yml latest-gpui.json 平台键");
  const expected = [
    "windows-x86_64",
    "windows-x86_64-nsis",
    "darwin-aarch64",
    "darwin-aarch64-app",
    "linux-x86_64",
    "linux-x86_64-appimage",
  ];
  for (const key of expected) {
    assert(shipped.has(key), `latest-gpui.json 缺少平台键 ${key}`);
    assert(known.has(key), `updater.rs platform_keys 缺少 ${key}`);
  }
  for (const key of shipped) {
    assert(known.has(key), `清单键 ${key} 不在 updater.rs platform_keys 中`);
  }
  return `清单六键（${expected.join(" / ")}）全部可被 updater.rs 命中`;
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

check("style-audit", "GPUI 设计系统与原语守卫（gpui-style-audit）", () => {
  const out = execFileSync(process.execPath, ["perf-metrics/gpui-style-audit.mjs"], {
    cwd: ROOT,
    encoding: "utf8",
  });
  assert(has(out, "GPUI_STYLE_AUDIT_OK"), `gpui-style-audit 未通过：${out.trim()}`);
  return out.trim().split("\n").at(-1);
});

check("e2e-visual", "到屏 e2e 冒烟 + 视觉回归基线资产", () => {
  const e2e = read("apps/desktop-gpui/scripts/e2e-smoke.ps1");
  for (const anchor of [
    "quick-add-input",
    "search-input",
    "command-palette-input",
    "settings-font-family-select",
    "create-title-input",
    "E2E_SMOKE_OK",
  ]) {
    assert(has(e2e, anchor), `e2e-smoke.ps1 缺锚点：${anchor}`);
  }
  const visual = read("apps/desktop-gpui/scripts/visual-baseline.ps1");
  for (const anchor of ["VISUAL_BASELINE_OK", "dhash", "PrintWindow"]) {
    assert(has(visual, anchor), `visual-baseline.ps1 缺锚点：${anchor}`);
  }
  assert(
    existsSync(path.join(ROOT, "apps/desktop-gpui/scripts/visual-baseline.json")),
    "缺少视觉基线 scripts/visual-baseline.json（先跑 -Record）",
  );
  return "e2e 21 步 UIA 到屏链路 + 6 场景 dHash 视觉基线";
});

check("argus-parity", "Argus 原语对齐：滚动条几何 + 设置搜索/定位高亮", () => {
  const scrollbar = read("apps/desktop-gpui/src/ui/scrollbar.rs");
  for (const anchor of [
    "pub fn scrollbar_track",
    "pub fn scrollbar_thumb",
    "pub fn at_frame_edge",
    "pub fn track_margin",
    "right_to_left",
  ]) {
    assert(has(scrollbar, anchor), `scrollbar 原语缺 Argus 锚点：${anchor}`);
  }
  const uiSettings = read("apps/desktop-gpui/src/ui/settings.rs");
  for (const anchor of [
    "pub const SETTINGS_CATALOG",
    "pub fn fold_search",
    "pub fn search_settings",
    "pub fn located_tint",
    "pub const LOCATED_DURATION_SECS",
    "pub struct LocatedScope",
  ]) {
    assert(has(uiSettings, anchor), `设置搜索原语缺锚点：${anchor}`);
  }
  const view = read("apps/desktop-gpui/src/views/settings.rs");
  for (const anchor of [
    "fn search_results",
    "fn locate_setting",
    "search_settings(",
    "LocatedScope::enter",
    "settings-hit-",
    "ORBIT_START_SETTINGS_SEARCH",
    "pub fn overlay_open",
    "pub fn root_overlay",
    "self.overlay_interceptor = Some(cx.intercept_keystrokes",
  ]) {
    assert(has(view, anchor), `设置页缺搜索/定位/模态锚点：${anchor}`);
  }
  const tests = read("apps/desktop-gpui/tests/pure_logic.rs");
  for (const anchor of [
    "scrollbar_track_matches_argus_geometry_and_frame_edge",
    "scrollbar_thumb_mirrors_in_right_to_left_horizontal_track",
    "settings_search_catalog_is_well_formed",
    "settings_search_matches_title_description_and_compact_queries",
    "settings_located_tint_fades_out_over_1_8_seconds",
  ]) {
    assert(has(tests, anchor), `pure_logic 缺回归用例：${anchor}`);
  }
  const capture = read("apps/desktop-gpui/scripts/capture-screens.ps1");
  assert(
    has(capture, "65-settings-search") &&
      has(capture, "66-settings-located") &&
      has(capture, "67-settings-sync-recovery"),
    "截图脚本缺设置搜索/定位/全窗模态场景",
  );
  return "滚动条 RTL/贴框/轨道内缩 + 设置目录/搜索/定位高亮/全窗模态/纯逻辑/截图锚点齐备";
});

check("engine", "引擎锁版：gpui-kit 1.2.0 + 官方 gpui 0.3.0 全链一致、无 vendor patch", () => {
  const manifest = read("apps/desktop-gpui/Cargo.toml");
  assert(has(manifest, 'gpui-kit = "=1.2.0"'), "Cargo.toml 未精确锁 gpui-kit =1.2.0");
  assert(has(manifest, 'gpui = "=0.3.0"'), "Cargo.toml 未精确锁 gpui =0.3.0");
  assert(!has(manifest, "[patch.crates-io]"), "Cargo.toml 不应再含 [patch.crates-io]");
  assert(
    !/^\s*gpui-pre\s*=/m.test(manifest),
    "Cargo.toml 不应直接依赖 vendor gpui-pre",
  );
  const lock = read("apps/desktop-gpui/Cargo.lock");
  for (const [name, version] of [
    ["gpui", "0.3.0"],
    ["gpui_platform", "0.3.0"],
    ["gpui-kit", "1.2.0"],
  ]) {
    assert(
      lock.includes(`name = "${name}"\nversion = "${version}"`),
      `Cargo.lock 缺 ${name} ${version}`,
    );
  }
  for (const name of ["gpui-pre", "gpui-pre-windows"]) {
    assert(
      !lock.includes(`name = "${name}"\nversion =`),
      `Cargo.lock 仍含已退出构建链的 ${name}`,
    );
  }
  const about = read("apps/desktop-gpui/src/about_data.rs");
  assert(
    has(about, "GPUI 0.3.0 · GPUI Kit 1.2.0"),
    "about_data ENGINE_LABEL 与锁版不一致",
  );
  assert(has(about, 'name: "gpui-kit"') && has(about, 'version: "1.2.0"'), "about_data 缺 gpui-kit 1.2.0");
  assert(has(about, 'name: "gpui"') && has(about, 'version: "0.3.0"'), "about_data 缺 gpui 0.3.0");
  const oss = read("crates/orbit-core/src/models/oss_components/data.rs");
  assert(/"gpui-kit",\s*"1\.2\.0"/.test(oss), "core oss_components 未登记 gpui-kit 1.2.0");
  assert(/"gpui",\s*"0\.3\.0"/.test(oss), "core oss_components 未登记 gpui 0.3.0");
  const docs20 = read("docs/20_gpui上游维护与升级策略.md");
  assert(
    has(docs20, "`gpui-kit` | `=1.2.0`") && has(docs20, "`gpui` / `gpui_platform` | `=0.3.0`"),
    "docs/20 锁版表与 Cargo.toml 不一致",
  );
  // 已退出 vendor 后端 API 的代码调用残留（剥掉行注释后扫描）。
  const forbidden = [
    "paint_transform(",
    "LiveTransformValue",
    "OverlayFade",
    "ScrollDelta::Pages",
    "paint_fading_overlay",
    "supports_composition_overlay",
  ];
  const hits = [];
  const walk = (dir) => {
    for (const entry of readdirSync(path.join(ROOT, dir))) {
      const rel = `${dir}/${entry}`;
      const st = statSync(path.join(ROOT, rel));
      if (st.isDirectory()) walk(rel);
      else if (entry.endsWith(".rs")) {
        readFileSync(path.join(ROOT, rel), "utf8")
          .split("\n")
          .forEach((line, index) => {
            const code = line.replace(/\/\/.*/, "");
            for (const token of forbidden) {
              if (code.includes(token)) hits.push(`${rel}:${index + 1} ${token}`);
            }
          });
      }
    }
  };
  walk("apps/desktop-gpui/src");
  assert(hits.length === 0, `源码仍调用已退出 vendor API：${hits.slice(0, 3).join("; ")}`);
  // 关于页本地开源组件清单须覆盖 Cargo.toml 的全部直接依赖（含平台条件依赖）。
  const deps = new Set();
  let section = "";
  for (const raw of manifest.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const sec = /^\[(.+)\]$/.exec(line);
    if (sec) {
      section = sec[1];
      continue;
    }
    if (
      section === "dependencies" ||
      section === "build-dependencies" ||
      /\.dependencies$/.test(section) ||
      /\.build-dependencies$/.test(section)
    ) {
      const m = /^([A-Za-z0-9_-]+)\s*=/.exec(line);
      if (m) deps.add(m[1]);
    }
  }
  const aboutNames = new Set(
    [...about.matchAll(/ComponentRow\s*\{\s*name:\s*"([^"]+)"/g)].flatMap((m) =>
      m[1].split(" / ").map((name) => name.trim()),
    ),
  );
  const missingAbout = [...deps].filter((name) => !aboutNames.has(name)).sort();
  assert(
    missingAbout.length === 0,
    `about_data COMPONENTS 缺直接依赖：${missingAbout.join(", ")}`,
  );
  const coreNotify = /"notify-rust",\s*"([^"]+)"/.exec(oss);
  const aboutNotify = /ComponentRow\s*\{\s*name:\s*"notify-rust",\s*version:\s*"([^"]+)"/.exec(
    about,
  );
  assert(
    coreNotify && aboutNotify && coreNotify[1] === aboutNotify[1],
    `notify-rust 版本不一致：core=${coreNotify?.[1]} about=${aboutNotify?.[1]}`,
  );
  return "gpui-kit 1.2.0 + gpui/gpui_platform 0.3.0；about/oss/docs20/lock 一致；无 vendor patch/API 残留";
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
