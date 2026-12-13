#!/usr/bin/env node
/**
 * 跨壳 UI 入口一致性门禁（设置分类 + 顶层路由）。
 *
 * 口径：信息架构取 Tauri 桌面版，GPUI 壳必须提供等价入口。按钮级清单误报率高，
 * 这里只锁两类稳定入口：
 *   - 设置分类：Tauri `settingsCategories` 的 key → GPUI `SettingsSection` 标签；
 *   - 顶层路由：Tauri 命令面板 `ROUTES` 的 /todo·/todo/trash·/todo/stats·/settings·/about
 *     → GPUI 侧栏 `Page` 标签。
 *
 * 新增设置分类或顶层路由时必须更新 MAP；只增不改时另一侧缺失即拦停。
 * 说明：GPUI 的「测试数据」是诊断分区内的 DEV 卡片，不单列分区；「同步与备份」
 * 在 GPUI 拆成「同步」「备份」两页，均为有意拆分，MAP 中写明。
 */
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path) => readFileSync(join(root, path), "utf8");

/** Tauri 设置分类 key → GPUI 设置分区标签（1..n）。 */
const SETTINGS_MAP = new Map([
  ["general", ["数据"]],
  ["security", ["安全"]],
  ["theme", ["外观"]],
  ["todo", ["待办"]],
  ["calendar", ["日历"]],
  // Tauri 单页「同步与备份」在 GPUI 拆为两个分区。
  ["sync", ["同步", "备份"]],
  ["conflicts", ["冲突记录"]],
  ["shortcuts", ["快捷键"]],
  ["templates", ["模板"]],
  ["notifications", ["通知"]],
  ["diagnostics", ["诊断"]],
  ["updater", ["关于"]],
  // DEV-only：GPUI 的播种入口是诊断分区顶部的「测试数据（仅开发构建）」卡片。
  ["test-data", ["诊断"]],
]);

/** Tauri 顶层路由 → GPUI Page 变体（`Page::Todo` 标题随视图动态变化）。 */
const PAGE_MAP = new Map([
  ["/todo", "Todo"],
  ["/todo/trash", "Trash"],
  ["/todo/stats", "Stats"],
  ["/settings", "Settings"],
  ["/about", "About"],
]);

function parseTauriSettings(source) {
  return [...source.matchAll(/\{\s*key:\s*"([^"]+)",\s*label:\s*"([^"]+)"/g)].map(
    (match) => ({ key: match[1], label: match[2] }),
  );
}

function parseGpuiSettings(source) {
  const start = source.indexOf("pub fn label(self)");
  const end = source.indexOf("/// 导航图标", start);
  const region = source.slice(start, end > start ? end : undefined);
  if (start < 0) return [];
  return [...region.matchAll(/Self::\w+\s*=>\s*"([^"]+)"/g)].map((match) => match[1]);
}

function parseTauriRoutes(source) {
  return [...source.matchAll(/\{\s*label:\s*"([^"]+)",\s*path:\s*"([^"]+)"/g)].map(
    (match) => ({ label: match[1], path: match[2] }),
  );
}

function parseGpuiPageLabels(source) {
  const labels = new Map();
  for (const match of source.matchAll(
    /Page::(\w+)\s*=>\s*Some\("([^"]+)"\.to_owned\(\)\)/g,
  )) {
    labels.set(match[1], match[2]);
  }
  return labels;
}

const tauriSettings = parseTauriSettings(
  read("apps/desktop/src/components/settings/categories.ts"),
);
const gpuiSettings = parseGpuiSettings(
  read("apps/desktop-gpui/src/views/settings.rs"),
);
const tauriRoutes = parseTauriRoutes(
  read("apps/desktop/src/components/layout/command-palette.tsx"),
);
const gpuiPages = parseGpuiPageLabels(read("apps/desktop-gpui/src/app/sidebar.rs"));

const problems = [];
const tauriKeys = new Set(tauriSettings.map((item) => item.key));
const gpuiLabels = new Set(gpuiSettings);

if (tauriSettings.length === 0) problems.push("未解析到 Tauri settingsCategories");
if (gpuiSettings.length === 0) problems.push("未解析到 GPUI SettingsSection 标签");

for (const key of SETTINGS_MAP.keys()) {
  if (!tauriKeys.has(key)) problems.push(`SETTINGS_MAP 有 Tauri 已删除分类：${key}`);
}
const claimedGpui = new Set();
for (const { key } of tauriSettings) {
  const mapped = SETTINGS_MAP.get(key);
  if (!mapped) {
    problems.push(`Tauri 设置分类未登记：${key}（补 SETTINGS_MAP 或移除入口）`);
    continue;
  }
  for (const label of mapped) {
    claimedGpui.add(label);
    if (!gpuiLabels.has(label)) {
      problems.push(`Tauri 分类 ${key} 映射的 GPUI 分区不存在：${label}`);
    }
  }
}
for (const label of gpuiSettings) {
  if (!claimedGpui.has(label)) {
    problems.push(`GPUI 设置分区无 Tauri 对应入口：${label}`);
  }
}

for (const [path, page] of PAGE_MAP) {
  const route = tauriRoutes.find((item) => item.path === path);
  if (!route) problems.push(`Tauri 顶层路由缺失：${path}`);
  if (page !== "Todo" && !gpuiPages.has(page)) {
    problems.push(`GPUI 顶层页面缺失：Page::${page}（路由 ${path}）`);
  }
}
for (const route of tauriRoutes) {
  if (route.path.startsWith("/") && !route.path.includes("?") && !PAGE_MAP.has(route.path)) {
    // 只拦顶层：/todo 之后的二级路由（如 /todo/stats 已单列）不在此列也允许；
    // 这里用「路径段 ≤ 2」近似顶层，避免把设置子页/未来嵌套页误判。
    const depth = route.path.split("/").filter(Boolean).length;
    if (depth <= 1) {
      problems.push(`Tauri 顶层路由未登记：${route.path}（${route.label}）`);
    }
  }
}

// 双壳共享偏好键：Tauri `UI_PREFERENCE_KEYS` 与 GPUI `SHARED_KEYS` 必须同集
// （集合比较，顺序不限）；新增/改名一侧漏改即拦停。
const tauriPrefKeys = parseStringArray(
  read("apps/desktop/src/lib/ui-preferences.ts"),
  /export const UI_PREFERENCE_KEYS = \[([\s\S]*?)\] as const;/,
  "UI_PREFERENCE_KEYS",
);
const gpuiPrefKeys = parseStringArray(
  read("apps/desktop-gpui/src/settings.rs"),
  /pub const SHARED_KEYS: \[&str; \d+\] = \[([\s\S]*?)\];/,
  "SHARED_KEYS",
);
if (tauriPrefKeys.length === 0) problems.push("未解析到 Tauri UI_PREFERENCE_KEYS");
if (gpuiPrefKeys.length === 0) problems.push("未解析到 GPUI SHARED_KEYS");
const tauriPrefSet = new Set(tauriPrefKeys);
const gpuiPrefSet = new Set(gpuiPrefKeys);
for (const key of tauriPrefSet) {
  if (!gpuiPrefSet.has(key)) problems.push(`共享偏好键 GPUI 缺失：${key}`);
}
for (const key of gpuiPrefSet) {
  if (!tauriPrefSet.has(key)) problems.push(`共享偏好键 Tauri 缺失：${key}`);
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`::error::${problem}`);
  console.error("\n修复：接上缺失入口，或在 perf-metrics/ui-entry-parity.mjs 的 MAP 写明等价关系。");
  process.exit(1);
}

console.log(
  `UI_ENTRY_PARITY_OK（设置 ${tauriSettings.length} 类 → ${gpuiSettings.length} 分区；顶层路由 ${PAGE_MAP.size} 项；共享偏好键 ${tauriPrefKeys.length}）`,
);

function parseStringArray(source, pattern, label) {
  const match = source.match(pattern);
  if (!match) {
    console.error(`::error::无法解析 ${label}`);
    return [];
  }
  return [...match[1].matchAll(/"([^"]+)"/g)].map((item) => item[1]);
}
