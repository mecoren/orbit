#!/usr/bin/env node
/**
 * 三壳视觉对照采集校验（W0 起；零依赖）。
 *
 * 当前锁：
 * - 共享场景清单与三壳采集产物齐全（截图存在、SHA/尺寸记录）；
 * - Rune `--tree` 布局树在 1280×832 视口下的壳层几何锚点（标题栏 48 / 搜索 384×32 /
 *   侧栏 248×784 / 窗控 32×32）与 `three-shell-baseline.json#anchors` 0px 一致；
 * - 采集报告可随每次阶段验收重跑；像素差与逐状态对照在后续切片继续接入。
 *
 * 自检：--self-test 故意改 1px / 缺锚点，必须被拦下。
 */
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const readText = (rel) => readFileSync(join(root, rel), "utf8");
const readJson = (rel) => JSON.parse(readText(rel).replace(/^\uFEFF/, ""));
const baseline = readJson("perf-metrics/three-shell-baseline.json");
const scenes = readJson("perf-metrics/three-shell-scenes.json").scenes;
const captureDir = (shell) => `docs/screenshots/parity/${shell}`;

function near(a, b, tol = 0.01) {
  return Math.abs(a - b) <= tol;
}

function sameRect(actual, expected, tol = 0.01) {
  return (
    Array.isArray(actual) &&
    actual.length >= 4 &&
    [0, 1, 2, 3].every((index) => near(Number(actual[index]), expected[index], tol))
  );
}

function findElement(tree, suffix) {
  return (tree.elements ?? []).find((element) => {
    const path = String(element.path ?? "");
    return path === suffix || path.endsWith(`/${suffix}`);
  });
}

/** 校验一份 Rune 布局树的壳层几何；返回失败说明数组（空 = 通过）。 */
function checkRuneTree(tree, anchors = baseline.anchors) {
  const failures = [];
  if (!tree || !Array.isArray(tree.elements)) return ["布局树缺少 elements"];
  if (
    !Array.isArray(tree.viewport) ||
    tree.viewport.length < 2 ||
    !near(Number(tree.viewport[0]), anchors.window[0]) ||
    !near(Number(tree.viewport[1]), anchors.window[1])
  ) {
    failures.push(`viewport=${JSON.stringify(tree.viewport)} 期望 ${JSON.stringify(anchors.window)}`);
  }
  const titlebar = findElement(tree, "titlebar");
  if (!titlebar) failures.push("缺少 titlebar");
  else if (!sameRect(titlebar.rect, anchors.titlebar)) {
    failures.push(`titlebar.rect=${JSON.stringify(titlebar.rect)} 期望 ${JSON.stringify(anchors.titlebar)}`);
  }
  const search = findElement(tree, "global-search");
  if (!search) failures.push("缺少 global-search");
  else if (!sameRect(search.rect, anchors.globalSearch)) {
    failures.push(`global-search.rect=${JSON.stringify(search.rect)} 期望 ${JSON.stringify(anchors.globalSearch)}`);
  }
  const sidebar = findElement(tree, "sidebar");
  if (!sidebar) failures.push("缺少 sidebar");
  else if (!sameRect(sidebar.rect, anchors.sidebar)) {
    failures.push(`sidebar.rect=${JSON.stringify(sidebar.rect)} 期望 ${JSON.stringify(anchors.sidebar)}`);
  }
  const pin = findElement(tree, "window-pin");
  if (!pin) failures.push("缺少 window-pin");
  else {
    const [w, h, y] = anchors.windowPin;
    if (!sameRect(pin.rect, [pin.rect[0], y, w, h])) {
      failures.push(`window-pin.rect=${JSON.stringify(pin.rect)} 期望 [x,${y},${w},${h}]`);
    }
  }
  return failures;
}

function selfTest() {
  const checks = [];
  const push = (label, ok) => checks.push({ label, ok: Boolean(ok) });
  const tree = {
    viewport: baseline.anchors.window,
    elements: [
      { path: "orbit-root/titlebar", rect: baseline.anchors.titlebar },
      { path: "orbit-root/titlebar/global-search", rect: baseline.anchors.globalSearch },
      { path: "orbit-root/sidebar", rect: baseline.anchors.sidebar },
      { path: "orbit-root/titlebar/window-pin", rect: [1138, 8, 32, 32] },
    ],
  };
  push("锚点基线通过", checkRuneTree(tree).length === 0);
  const shifted = structuredClone(tree);
  shifted.elements[0].rect = [0, 0, 1280, 49];
  push("1px 标题栏偏差被拦下", checkRuneTree(shifted).length > 0);
  const narrowed = structuredClone(tree);
  narrowed.elements[1].rect = [450, 8, 380, 32];
  push("搜索框 2px 偏移被拦下", checkRuneTree(narrowed).length > 0);
  const missing = structuredClone(tree);
  missing.elements.splice(2, 1);
  push("缺少侧栏锚点被拦下", checkRuneTree(missing).length > 0);
  const failed = checks.filter((check) => !check.ok);
  console.log(
    `${failed.length === 0 ? "THREE_SHELL_VISUAL_SELFTEST_OK" : "THREE_SHELL_VISUAL_SELFTEST_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
  );
  for (const check of failed) console.error(`FAIL ${check.label}`);
  process.exit(failed.length === 0 ? 0 : 1);
}

if (process.argv.includes("--self-test")) selfTest();

const failures = [];
const checks = [];
const ok = (label) => checks.push(label);

// 1) Rune：8 个基础场景的截图 + 布局树
const runeManifestPath = `${captureDir("rune")}/capture-manifest.json`;
if (!existsSync(join(root, runeManifestPath))) {
  failures.push(`缺少 Rune 采集报告：${runeManifestPath}`);
} else {
  const runeManifest = readJson(runeManifestPath);
  for (const scene of scenes) {
    const entry = runeManifest.scenarios?.[scene.id];
    if (!entry) {
      failures.push(`Rune 缺少场景 ${scene.id}`);
      continue;
    }
    const treeRel = `${captureDir("rune")}/${entry.tree ?? `${scene.id}.tree.json`}`;
    const pngRel = `${captureDir("rune")}/${entry.file ?? `${scene.id}.png`}`;
    if (!existsSync(join(root, pngRel))) failures.push(`Rune 缺截图 ${pngRel}`);
    if (!existsSync(join(root, treeRel))) {
      failures.push(`Rune 缺布局树 ${treeRel}`);
      continue;
    }
    const tree = readJson(treeRel);
    const geometryFailures = checkRuneTree(tree);
    for (const failure of geometryFailures) failures.push(`Rune[${scene.id}] ${failure}`);
    if (entry.width != null && tree.scale != null && tree.viewport) {
      const expectedW = Math.round(tree.viewport[0] * tree.scale);
      const expectedH = Math.round(tree.viewport[1] * tree.scale);
      if (entry.width !== expectedW || entry.height !== expectedH) {
        failures.push(
          `Rune[${scene.id}] 截图 ${entry.width}x${entry.height} 与树 viewport×scale ${expectedW}x${expectedH} 不一致`,
        );
      }
    }
    if (geometryFailures.length === 0) ok(`Rune ${scene.id} 几何锚点`);
  }
}

// 2) GPUI 真值基线：8 个基础场景截图
const gpuiManifestPath = `${captureDir("gpui")}/capture-manifest.json`;
if (!existsSync(join(root, gpuiManifestPath))) {
  failures.push(`缺少 GPUI 采集报告：${gpuiManifestPath}`);
} else {
  const gpuiManifest = readJson(gpuiManifestPath);
  for (const scene of scenes) {
    const entry = gpuiManifest.scenarios?.[scene.id];
    if (!entry) {
      failures.push(`GPUI 缺少场景 ${scene.id}`);
      continue;
    }
    const pngRel = `${captureDir("gpui")}/${entry.file ?? `${scene.id}.png`}`;
    if (!existsSync(join(root, pngRel))) failures.push(`GPUI 缺截图 ${pngRel}`);
    else if (!(entry.width > 0 && entry.height > 0)) failures.push(`GPUI[${scene.id}] 尺寸无效`);
    else ok(`GPUI ${scene.id} 基线存在`);
  }
}

// 3) NSH：W0 先校验已采集场景产物齐全（几何探针在后续切片接入）
const nshManifestPath = `${captureDir("nsh")}/capture-manifest.json`;
if (!existsSync(join(root, nshManifestPath))) {
  failures.push(`缺少 NSH 采集报告：${nshManifestPath}`);
} else {
  const nshManifest = readJson(nshManifestPath);
  const expectedScenes = scenes.filter((scene) => scene.nsh?.capture !== false);
  for (const scene of expectedScenes) {
    const entry = nshManifest.scenarios?.[scene.id];
    if (!entry) {
      failures.push(`NSH 缺少场景 ${scene.id}`);
      continue;
    }
    const pngRel = `${captureDir("nsh")}/${entry.file ?? `${scene.id}.png`}`;
    if (!existsSync(join(root, pngRel))) failures.push(`NSH 缺截图 ${pngRel}`);
    else if (!(entry.width > 0 && entry.height > 0)) failures.push(`NSH[${scene.id}] 尺寸无效`);
    else ok(`NSH ${scene.id} 截图存在`);
  }
}

for (const label of checks) console.log(`  ok   ${label}`);
for (const failure of failures) console.error(`  FAIL ${failure}`);
console.log(
  `\n${failures.length === 0 ? "THREE_SHELL_VISUAL_OK" : "THREE_SHELL_VISUAL_FAIL"}（${checks.length} 项通过，${failures.length} 项失败）`,
);
process.exit(failures.length === 0 ? 0 : 1);
