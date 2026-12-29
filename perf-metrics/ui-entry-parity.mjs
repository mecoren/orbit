#!/usr/bin/env node
/**
 * 跨壳 UI 入口一致性门禁（设置分类 + 顶层路由）。
 *
 * 口径：信息架构取 Tauri 桌面版，GPUI 与 Rune 壳必须提供等价入口。按钮级清单误报率高，
 * 这里只锁两类稳定入口：
 *   - 设置分类：Tauri `settingsCategories` 的 key → GPUI `SettingsSection` / Rune 导航标签 / NSH `SETTINGS_SECTIONS`；
 *     其中 `updater`（关于与更新）三壳均已移出设置、由顶层「关于」页承载（见 *_PAGE_CATEGORIES）；
 *   - 顶层路由：Tauri 命令面板 `ROUTES` 的 /todo·/todo/trash·/todo/stats·/settings·/about
 *     → GPUI 侧栏 `Page` 标签 / Rune `Page` 枚举 / NSH `ViewKey` 视图枚举。
 *
 * 新增设置分类或顶层路由时必须更新 MAP；只增不改时另一侧缺失即拦停。
 * 说明：GPUI/Rune 的「测试数据」为独立 DEV 分区（生产构建显示不可用说明），
 * 对应 Tauri 的 `test-data` 分类；NSH 仍收在诊断分区内（MAP 写明等价关系）。
 * 「同步与备份」在 GPUI/Rune 拆成「同步」「备份」两页，均为有意拆分。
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
  // DEV-only：GPUI 独立「测试数据」分区（生产构建显示不可用说明）。
  ["test-data", ["测试数据"]],
]);

/** 由独立顶层页面承载的 Tauri 设置分类（已移出设置导航）：about 与更新。 */
const GPUI_PAGE_CATEGORIES = new Map([["updater", "About"]]);
const RUNE_PAGE_CATEGORIES = new Map([["updater", "About"]]);
const NSH_PAGE_CATEGORIES = new Map([["updater", "about"]]);

/** Tauri 顶层路由 → GPUI Page 变体（`Page::Todo` 标题随视图动态变化）。 */
const PAGE_MAP = new Map([
  ["/todo", "Todo"],
  ["/todo/trash", "Trash"],
  ["/todo/stats", "Stats"],
  ["/settings", "Settings"],
  ["/about", "About"],
]);

/** Tauri 设置分类 key → Rune 设置分区标签（与 GPUI 同口径，13 分区；关于由顶层页面承载）。 */
const RUNE_SETTINGS_MAP = new Map([
  ["general", ["数据"]],
  ["security", ["安全"]],
  ["theme", ["外观"]],
  ["todo", ["待办"]],
  ["calendar", ["日历"]],
  ["sync", ["同步", "备份"]],
  ["conflicts", ["冲突记录"]],
  ["shortcuts", ["快捷键"]],
  ["templates", ["模板"]],
  ["notifications", ["通知"]],
  ["diagnostics", ["诊断"]],
  ["test-data", ["测试数据"]],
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

// GPUI 页面标签匹配表已随 2026-12-19 Apple 侧栏重构移除；页面真值改为 `app.rs`
// 的 `enum Page` 变体与路由表 `"stats" => Some(Page::Stats)`。这里解析枚举变体，
// 保留「顶层入口必须仍存在」的门禁语义，不依赖具体侧栏组件写法。
function parseGpuiPages(source) {
  const block = source.match(/enum Page \{([\s\S]*?)\}/);
  if (!block) return new Set();
  return new Set(
    [...block[1].matchAll(/^\s*(\w+),/gm)].map((match) => match[1]),
  );
}

/** Rune 设置导航行：`item("set-appearance", "外观", ...)`。 */
function parseRuneSettings(source) {
  return [...source.matchAll(/item\("set-[^"]*",\s*"([^"]+)"/g)].map(
    (match) => match[1],
  );
}

/** Rune 顶层页面枚举变体（`pub enum Page { Todo, Stats, ... }`）。 */
function parseRunePages(source) {
  const block = source.match(/pub enum Page \{([\s\S]*?)\}/);
  if (!block) return new Set();
  return new Set(
    [...block[1].matchAll(/^\s*(\w+),/gm)].map((match) => match[1]),
  );
}

/** NSH 设置分区表：`const SETTINGS_SECTIONS = [{ key, label, icon }, ...]`。 */
function parseNshSettings(source) {
  const block = source.match(/const SETTINGS_SECTIONS[\s\S]*?=\s*\[([\s\S]*?)\];/);
  if (!block) return [];
  return [...block[1].matchAll(/label:\s*"([^"]+)"/g)].map((match) => match[1]);
}

/** NSH 壳内顶层视图枚举（`export type ViewKey = "myday" | ...;`）。 */
function parseNshViews(source) {
  const block = source.match(/export type ViewKey =([\s\S]*?);/);
  if (!block) return new Set();
  return new Set([...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]));
}

const tauriSettings = parseTauriSettings(
  read("apps/desktop-tauri/src/components/settings/categories.ts"),
);
const gpuiSettings = parseGpuiSettings(
  read("apps/desktop-gpui/src/views/settings.rs"),
);
const tauriRoutes = parseTauriRoutes(
  read("apps/desktop-tauri/src/components/layout/command-palette.tsx"),
);
const gpuiPages = parseGpuiPages(read("apps/desktop-gpui/src/app.rs"));
const runeSettings = parseRuneSettings(
  read("apps/desktop-rune/src/views/settings.rs"),
);
const runePages = parseRunePages(read("apps/desktop-rune/src/state.rs"));
const nshSettings = parseNshSettings(
  read("apps/desktop-nsh/app/settings.tsx"),
);
const nshViews = parseNshViews(read("apps/desktop-nsh/app/store.ts"));

const problems = [];
const tauriKeys = new Set(tauriSettings.map((item) => item.key));
const gpuiLabels = new Set(gpuiSettings);
const runeLabels = new Set(runeSettings);
const nshLabels = new Set(nshSettings);

if (tauriSettings.length === 0) problems.push("未解析到 Tauri settingsCategories");
if (gpuiSettings.length === 0) problems.push("未解析到 GPUI SettingsSection 标签");
if (runeSettings.length === 0) problems.push("未解析到 Rune 设置导航标签");
if (nshSettings.length === 0) problems.push("未解析到 NSH SETTINGS_SECTIONS 标签");
if (nshViews.size === 0) problems.push("未解析到 NSH ViewKey 视图枚举");

for (const key of SETTINGS_MAP.keys()) {
  if (!tauriKeys.has(key)) problems.push(`SETTINGS_MAP 有 Tauri 已删除分类：${key}`);
}
const claimedGpui = new Set();
for (const { key } of tauriSettings) {
  const page = GPUI_PAGE_CATEGORIES.get(key);
  if (page) {
    if (!gpuiPages.has(page)) {
      problems.push(`Tauri 分类 ${key} 映射的 GPUI 顶层页面不存在：Page::${page}`);
    }
    continue;
  }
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

// Rune：同一份 Tauri 分类表逐键映射（sync → 同步/备份，updater → 顶层 Page::About）。
const claimedRune = new Set();
for (const { key } of tauriSettings) {
  const page = RUNE_PAGE_CATEGORIES.get(key);
  if (page) {
    if (!runePages.has(page)) {
      problems.push(`Tauri 分类 ${key} 映射的 Rune 顶层页面不存在：Page::${page}`);
    }
    continue;
  }
  const mapped = RUNE_SETTINGS_MAP.get(key);
  if (!mapped) {
    problems.push(`Tauri 设置分类未登记 Rune 映射：${key}`);
    continue;
  }
  for (const label of mapped) {
    claimedRune.add(label);
    if (!runeLabels.has(label)) {
      problems.push(`Tauri 分类 ${key} 映射的 Rune 分区不存在：${label}`);
    }
  }
}
for (const label of runeSettings) {
  if (!claimedRune.has(label)) {
    problems.push(`Rune 设置分区无 Tauri 对应入口：${label}`);
  }
}

// NSH：与 Rune 同一组设置分区标签；updater → 顶层 ViewKey.about。
const claimedNsh = new Set();
for (const { key } of tauriSettings) {
  const page = NSH_PAGE_CATEGORIES.get(key);
  if (page) {
    if (!nshViews.has(page)) {
      problems.push(`Tauri 分类 ${key} 映射的 NSH 顶层视图不存在：ViewKey.${page}`);
    }
    continue;
  }
  const mapped = RUNE_SETTINGS_MAP.get(key);
  if (!mapped) continue;
  for (const label of mapped) {
    claimedNsh.add(label);
    if (!nshLabels.has(label)) {
      problems.push(`Tauri 分类 ${key} 映射的 NSH 分区不存在：${label}`);
    }
  }
}
for (const label of nshSettings) {
  if (!claimedNsh.has(label)) {
    problems.push(`NSH 设置分区无 Tauri 对应入口：${label}`);
  }
}

// NSH 顶层路由 → 壳内 ViewKey（/about 走独立关于视图）。
const NSH_PAGE_VIEWS = new Map([
  ["/todo", "today"],
  ["/todo/trash", "trash"],
  ["/todo/stats", "stats"],
  ["/settings", "settings"],
  ["/about", "about"],
]);
for (const [path] of PAGE_MAP) {
  const route = tauriRoutes.find((item) => item.path === path);
  if (!route) problems.push(`Tauri 顶层路由缺失：${path}`);
  const page = PAGE_MAP.get(path);
  if (page !== "Todo" && !gpuiPages.has(page)) {
    problems.push(`GPUI 顶层页面缺失：Page::${page}（路由 ${path}）`);
  }
  if (!runePages.has(page)) {
    problems.push(`Rune 顶层页面缺失：Page::${page}（路由 ${path}）`);
  }
  const nshView = NSH_PAGE_VIEWS.get(path);
  if (!nshView || !nshViews.has(nshView)) {
    problems.push(`NSH 顶层视图缺失：ViewKey.${nshView ?? "?"}（路由 ${path}）`);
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

// 三壳共享偏好键：Tauri `UI_PREFERENCE_KEYS` / GPUI `SHARED_KEYS` / Rune `SHARED_KEYS`
// 必须同集（集合比较，顺序不限）；新增/改名一侧漏改即拦停。
const tauriPrefKeys = parseStringArray(
  read("apps/desktop-tauri/src/lib/ui-preferences.ts"),
  /export const UI_PREFERENCE_KEYS = \[([\s\S]*?)\] as const;/,
  "UI_PREFERENCE_KEYS",
);
const gpuiPrefKeys = parseStringArray(
  read("apps/desktop-gpui/src/settings.rs"),
  /pub const SHARED_KEYS: \[&str; \d+\] = \[([\s\S]*?)\];/,
  "SHARED_KEYS",
);
const runePrefKeys = parseStringArray(
  read("apps/desktop-rune/src/settings.rs"),
  /pub const SHARED_KEYS: \[&str; \d+\] = \[([\s\S]*?)\];/,
  "Rune SHARED_KEYS",
);
if (tauriPrefKeys.length === 0) problems.push("未解析到 Tauri UI_PREFERENCE_KEYS");
if (gpuiPrefKeys.length === 0) problems.push("未解析到 GPUI SHARED_KEYS");
if (runePrefKeys.length === 0) problems.push("未解析到 Rune SHARED_KEYS");
const tauriPrefSet = new Set(tauriPrefKeys);
const gpuiPrefSet = new Set(gpuiPrefKeys);
const runePrefSet = new Set(runePrefKeys);
for (const key of tauriPrefSet) {
  if (!gpuiPrefSet.has(key)) problems.push(`共享偏好键 GPUI 缺失：${key}`);
  if (!runePrefSet.has(key)) problems.push(`共享偏好键 Rune 缺失：${key}`);
}
for (const key of gpuiPrefSet) {
  if (!tauriPrefSet.has(key)) problems.push(`共享偏好键 Tauri 缺失：${key}`);
}
for (const key of runePrefSet) {
  if (!tauriPrefSet.has(key)) problems.push(`共享偏好键 Tauri 缺失：${key}`);
}

if (problems.length > 0) {
  for (const problem of problems) console.error(`::error::${problem}`);
  console.error("\n修复：接上缺失入口，或在 perf-metrics/ui-entry-parity.mjs 的 MAP 写明等价关系。");
  process.exit(1);
}

console.log(
  `UI_ENTRY_PARITY_OK（设置 ${tauriSettings.length} 类 → GPUI ${gpuiSettings.length} 分区 / Rune ${runeSettings.length} 分区 / NSH ${nshSettings.length} 分区；顶层路由 ${PAGE_MAP.size} 项 → 三壳（NSH ViewKey ${nshViews.size} 项）；共享偏好键 ${tauriPrefKeys.length}）`,
);

function parseStringArray(source, pattern, label) {
  const match = source.match(pattern);
  if (!match) {
    console.error(`::error::无法解析 ${label}`);
    return [];
  }
  return [...match[1].matchAll(/"([^"]+)"/g)].map((item) => item[1]);
}
