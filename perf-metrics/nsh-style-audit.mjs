#!/usr/bin/env node
/**
 * NSH 桌面壳 Arke / GPUI 对齐设计审计（零依赖，CI 可跑）。
 *
 * 口径（docs/72）：GPUI 为唯一视觉真值——NSH 的色板/圆角/字阶/壳层几何必须与
 * `apps/desktop-gpui` 逐项一致；旧 Apple-inspired 色板/同心圆角/胶囊按钮/
 * 主题预设与自定义主题 UI 一律退场（旧数据保留但不生效）。
 * NSH 组件只用 nsh / nsh/base 自建原语（kit.tsx）与主题 token
 * （themes/orbit.json）；像素回归与真机 UIA/DPI 属宿主边界，
 * 但「误引第三方 UI 库 / 清单窗口几何漂移 / 主题预设数据缺失 / 虚拟化退场」都能静态拦住。
 *
 * 用法：node perf-metrics/nsh-style-audit.mjs
 * 退出码：0 = 全部通过；1 = 有违规。
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";

const ROOT = path.resolve(import.meta.dirname, "..");
const APP = path.join(ROOT, "apps", "desktop-nsh");
const read = (rel) => fs.readFileSync(path.join(APP, rel), "utf8");
const readJson = (rel) => JSON.parse(read(rel));

const checks = [];
const ok = (name, cond, detail = "") => {
  checks.push({ name, ok: cond, detail });
  console.log(`${cond ? "PASS" : "FAIL"}  ${name}${cond ? "" : ` — ${detail}`}`);
};

// ── 1. 应用清单窗口几何与系统集成 ─────────────────────────────────────────
const manifest = readJson("nsh.json");
const win = manifest.window ?? {};
ok(
  "窗口默认 1280×832 / 最小 900×600",
  win.defaultSize?.width === 1280 &&
    win.defaultSize?.height === 832 &&
    win.minSize?.width === 900 &&
    win.minSize?.height === 600,
);
ok(
  "自绘标题栏 48 + controls app + Mica backdrop",
  win.titleBar?.height === 48 &&
    win.titleBar?.controls === "app" &&
    win.backdrop === "window",
);
ok("单实例与更新清单已配置", manifest.singleInstance === true && Boolean(manifest.updater?.url));

// ── 2. 主题 token / 预设 ──────────────────────────────────────────────────
const theme = readJson("themes/orbit.json");
const vars = theme.cssVars?.theme ?? {};
ok(
  "设计 token：控件 32 / 卡片 8 / 触控 44 / 圆角 4·8·12",
  vars["control-height"] === "32px" &&
    vars["card-radius"] === "8px" &&
    vars["touch-target"] === "44px" &&
    vars["radius-xs"] === "4px" &&
    vars["radius-md"] === "8px" &&
    vars["radius-xl"] === "12px" &&
    vars["button-radius"] === "8px" &&
    vars["text-field-radius"] === "8px" &&
    vars["checkbox-radius"] === "4px" &&
    vars["dialog-radius"] === "12px" &&
    vars["menu-radius"] === "12px" &&
    vars["menu-item-radius"] === "8px" &&
    vars["snackbar-radius"] === "12px" &&
    vars["text-footnote2"] === "11px" &&
    vars["text-body1"] === "14px" &&
    vars["text-title1"] === "24px",
  JSON.stringify({
    control: vars["control-height"],
    card: vars["card-radius"],
    touch: vars["touch-target"],
    radius: vars["radius-md"],
  }),
);
const presets = read("app/themepresets.ts");
for (const id of ["obsidian", "deep-sea", "twilight", "emerald-night", "daylight"]) {
  ok(`主题预设 ${id} 存在`, presets.includes(`"${id}"`));
}
ok("默认预设与自定义主题模型保留", presets.includes('DEFAULT_THEME_PRESET_ID = "default"'));

// ── 3. 组件层只走 nsh / nsh/base（零第三方 UI 库）──────────────────────────
const appFiles = [];
const walk = (dir) => {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full);
    else if (/\.(ts|tsx)$/.test(entry.name)) appFiles.push(full);
  }
};
walk(path.join(APP, "app"));
appFiles.push(path.join(APP, "App.tsx"));
const allowedPrefixes = [".", "nsh", "nsh/", "orbit-native"];
const forbiddenImports = [];
for (const file of appFiles) {
  const text = fs.readFileSync(file, "utf8");
  for (const match of text.matchAll(/from\s+["']([^"']+)["']/g)) {
    const spec = match[1];
    if (!allowedPrefixes.some((prefix) => spec === prefix || spec.startsWith(prefix))) {
      forbiddenImports.push(`${path.relative(APP, file)} → ${spec}`);
    }
  }
}
ok(
  "零第三方 UI 库导入（仅 nsh/nsh-base/orbit-native/相对路径）",
  forbiddenImports.length === 0,
  forbiddenImports.slice(0, 5).join(" | "),
);
const manifestText = fs.readFileSync(path.join(APP, "nsh.json"), "utf8");
ok("零 nsh-miuix 依赖", !manifestText.includes("nsh-miuix"));

const kit = read("app/kit.tsx");
const ui = read("app/ui.tsx");
ok("组件原语层 kit.tsx 导出统一入口", /export function (Button|Card|IconButton|Input|Switch|Badge)/.test(kit));
ok(
  "窗口钮 32×32 圆角 8，垂直居中于 48 标题栏（Arke caption）",
  ui.includes("w-[32px] h-[32px]") && ui.includes("rounded-[8px]"),
);
ok("字号五档走 setFontScale（只缩文字不缩几何）", kit.includes("setFontScale("));

// ── 4. 列表虚拟化 / 设置分区 ──────────────────────────────────────────────
const views = read("app/views.tsx");
const moreViews = read("app/more_views.tsx");
ok(
  "任务列表/表格/回收站走 List 虚拟化",
  (ui.match(/<List\b/g) ?? []).length >= 1 &&
    views.includes("<List") &&
    moreViews.includes("<List"),
);
const settings = read("app/settings.tsx");
const sectionBlock = settings.match(/const SETTINGS_SECTIONS[\s\S]*?\];/)?.[0] ?? "";
const sectionKeys = [
  "appearance",
  "data",
  "todo",
  "calendar",
  "security",
  "sync",
  "backup",
  "shortcuts",
  "templates",
  "conflicts",
  "notifications",
  "diagnostics",
];
const sectionPositions = sectionKeys.map((key) => sectionBlock.indexOf(`key: "${key}"`));
ok(
  "设置分区齐全且顺序与 GPUI/Tauri 一致（关于已迁到独立关于视图）",
  sectionPositions.every((pos) => pos >= 0) &&
    sectionPositions.every((pos, index) => index === 0 || pos > sectionPositions[index - 1]) &&
    !sectionBlock.includes('key: "about"'),
  JSON.stringify(sectionPositions),
);
const calendar = read("app/calendar.tsx");
const actions = read("app/actions.tsx");
const appEntry = read("App.tsx");
ok(
  "看板列/四象限/日历周·日·议程走 List 虚拟化",
  moreViews.includes("board-list-") &&
    moreViews.includes("matrix-list-") &&
    calendar.includes("week-day-list-") &&
    calendar.includes("calendar-day-list") &&
    calendar.includes("agenda-day-list"),
);
ok(
  "全局快速添加条与任务右键菜单面板齐全",
  ui.includes("export function QuickAddBar") &&
    appEntry.includes("<QuickAddBar />") &&
    ui.includes("修改标签") &&
    ui.includes("设置提醒") &&
    ui.includes("添加评论") &&
    ui.includes("选择日期和时间…"),
);
ok(
  "撤销栈/分诊键盘/托盘降级接线",
  fs.readFileSync(path.join(APP, "app/store.ts"), "utf8").includes("pushUndo") &&
    appEntry.includes("canUndo()") &&
    actions.includes('keymap.bind("t"') &&
    actions.includes('keymap.bind("backspace"') &&
    appEntry.includes("!trayAvailable()"),
);

// ── 5. 大库快照/原语使用/交互语义/产物防陈旧（N-P1/N-P2 静态守卫） ──────────
const service = read("ext/orbit-native/src/service.rs");
ok(
  "首屏快照单次查询（200k 上限、显式 tasksTruncated、直序列化线格式）",
  service.includes("list_todo_tasks_snapshot_with_description") &&
    service.includes("SNAPSHOT_TASK_LIMIT") &&
    service.includes("tasksTruncated") &&
    service.includes("struct SnapshotPayload"),
);
ok(
  "移除首屏任务单页 100k 全量读取",
  !/page_size:\s*100_000\s*,/.test(service),
);
ok(
  "计数改全库 SQL 聚合（inbox/planned + myDay）且补 trash.meta/import.limits 路由",
  service.includes("任务计数失败") &&
    service.includes('"inbox": inbox') &&
    service.includes('"trash.meta"') &&
    service.includes('"import.limits"'),
);
const perfFixtureScript = read("scripts/perf-probe-fixture.mjs");
ok(
  "可交互首帧/滚动帧间隔探针接线（perf.mark / perf.report / ORBIT_PERF_PROBE）",
  service.includes('"perf.mark"') &&
    service.includes('"perf.report"') &&
    ui.includes("reportPerfScroll") &&
    appEntry.includes("armPerfProbe") &&
    perfFixtureScript.includes("ORBIT_PERF_PROBE") &&
    perfFixtureScript.includes("perf-interactive.json") &&
    perfFixtureScript.includes("scrollP95Ms") &&
    perfFixtureScript.includes("scrollUpdateP95Ms"),
);
const storeForWire = fs.readFileSync(path.join(APP, "app/store.ts"), "utf8");
ok(
  "首屏紧凑快照线格式（列式数组 + taskColumns 表头 + 解码）与首屏静默换值",
  service.includes("COMPACT_TASK_COLUMNS") &&
    service.includes("CompactSnapshotPayload") &&
    service.includes("compact_snapshot_json") &&
    storeForWire.includes("decodeCompactTasks") &&
    storeForWire.includes("setSilent") &&
    ui.includes("updateP95Ms"),
);
const rawControls = [];
for (const file of appFiles) {
  if (file.endsWith("kit.tsx")) continue;
  const text = fs.readFileSync(file, "utf8");
  for (const match of text.matchAll(/<(button|input|select|textarea)/g)) {
    rawControls.push(`${path.relative(APP, file)} → <${match[1]}>`);
  }
}
ok(
  "页面层零裸原生控件（button/input/select/textarea 均经 kit 原语）",
  rawControls.length === 0,
  rawControls.slice(0, 5).join(" | "),
);
ok(
  "Dialog 语义 role/accessibilityLabel + 菜单/控件动效降级钩子（入退场 + 减少动效）",
  kit.includes('role={props.destructive ? "alertdialog" : "dialog"}') &&
    kit.includes("accessibilityLabel={props.title}") &&
    kit.includes('animation={appReduceMotion() ? "none" : "fade"}') &&
    kit.includes("popupStartingClass=") &&
    kit.includes("popupEndingClass=") &&
    kit.includes("motion-reduce:transition-none"),
);
const packageScript = read("scripts/package-windows.mjs");
const smokeScript = read("scripts/smoke-packaged.mjs");
ok(
  "打包产物清单记录版本/大小/sha256，冒烟拒绝陈旧包",
  packageScript.includes("artifact-manifest.json") &&
    packageScript.includes("sha256") &&
    smokeScript.includes("artifact-manifest.json") &&
    smokeScript.includes("expected.version"),
);

// ── 6. R56：几何对齐/时间轴跨零点/启动探针/系统凭据库（可复跑静态守卫） ─────
const settingsAdvanced = read("app/settings_advanced.tsx");
ok(
  "设置分区页标题 24px semibold 行高 38 下距 8（GPUI page_title）",
  /export function SettingsTitle\([\s\S]*?text-\[24px\] leading-\[38px\] font-semibold/.test(kit) &&
    /pb-\[8px\]/.test(kit) &&
    settings.includes("<SettingsTitle") &&
    settingsAdvanced.includes("<SettingsTitle") &&
    !settings.includes("<SmallTitle"),
);
ok(
  "侧栏导航区可滚动且底部动作固定（900×600 最小窗不裁掉设置入口）",
  /<ScrollArea class="flex-1 min-h-0 w-full" testID="sidebar-scroll">[\s\S]*?<Each of=\{NAV_ITEMS\}/.test(ui) &&
    /<\/ScrollArea>[\s\S]*?accessibilityLabel="设置"/.test(ui),
);
const timeblock = read("app/timeblock.ts");
ok(
  "时间轴跨零点块按日列拆分（taskTimeBlockDayIndices + 次日列续块）",
  timeblock.includes("export function taskTimeBlockDayIndices") &&
    calendar.includes("taskTimeBlockDayIndices(block, anchor, span)") &&
    calendar.includes("dayMs - block.startMs"),
);
ok(
  "启动阶段探针埋点（perf-boot/perf-snapshot + JS boot 分项）",
  service.includes("perf-boot.json") &&
    service.includes("perf-snapshot.json") &&
    service.includes("\"tasksMs\"") &&
    fs.readFileSync(path.join(APP, "app/store.ts"), "utf8").includes("bootRequestMs"),
);
const keystore = read("ext/orbit-native/src/keystore.rs");
ok(
  "同步密码接入 Windows 凭据管理器（Credential Manager 同 target + 静默恢复 + 自检路由）",
  keystore.includes("CredWriteW") &&
    keystore.includes("CredReadW") &&
    keystore.includes("sync-password.orbit.sync-crypto") &&
    keystore.includes("pub fn self_test") &&
    service.includes("restore_sync_session") &&
    service.includes("cache_sync_password") &&
    service.includes('"keystore.selftest"') &&
    service.includes('"sync.crypto.forget"'),
);

const store = fs.readFileSync(path.join(APP, "app/store.ts"), "utf8");
ok(
  "跨壳共享偏好 20 键 + prefs.get/prefs.merge（core ui_preferences.json 合并写）",
  service.includes('"prefs.get"') &&
    service.includes('"prefs.merge"') &&
    service.includes("ui_preferences_api::merge") &&
    store.includes("SHARED_PREFERENCE_KEYS") &&
    store.includes("adoptSharedPreferences") &&
    store.includes("mirrorShared"),
);
ok(
  "系统集成真值上报（perf-integration）与集成探针脚本（托盘/热键/自启/单实例）",
  service.includes('"integration" => "perf-integration.json"') &&
    store.includes("quickAddHotkeyRegistered") &&
    fs.existsSync(path.join(APP, "scripts/integration-probe.mjs")) &&
    read("scripts/integration-probe.mjs").includes("singleInstance"),
);
const packageScriptText = read("scripts/package-windows.mjs");
ok(
  "Inno Setup 安装器可选编译并记入产物清单（Orbit-setup.exe）",
  packageScriptText.includes("INNO_SETUP_ISCC") &&
    packageScriptText.includes("Orbit-setup.exe") &&
    packageScriptText.includes("files.setup") &&
    packageScriptText.includes("NSH_INSTALLER_OK"),
);

// ── 7. 第 76 轮：新建任务深度/测试数据/短窗适配/动效守卫 ──────────────────
const dialogs = read("app/dialogs.tsx");
const layoutModule = read("app/layout.ts");
ok(
  "新建任务弹层深度对齐 Tauri（状态/日期选择器/完整重复/子任务/持续提醒）",
  dialogs.includes("NEW_TASK_STATUS") &&
    dialogs.includes("DatePickerDialog") &&
    dialogs.includes("repeatEndType") &&
    dialogs.includes("subtasks") &&
    dialogs.includes("remindInterval") &&
    store.includes("repeat_end_type"),
);
ok(
  "DEV 测试数据与启动空闲轻维护接线（dev.seed_demo / dev.clear_demo / maintenance.routine）",
  service.includes('"dev.seed_demo"') &&
    service.includes('"dev.clear_demo"') &&
    service.includes('"maintenance.routine"') &&
    settingsAdvanced.includes("devSeedDemo") &&
    settingsAdvanced.includes("info.development") &&
    store.includes("maintenance.routine"),
);
ok(
  "短窗/高缩放下弹层与菜单不越界（动态 maxHeight + 紧凑 chrome）",
  kit.includes("Math.max(140, Math.min(420, Math.floor(windowSize().height - 120)))") &&
    dialogs.includes("Math.max(110, Math.min(400, Math.floor(windowSize().height - 210)))") &&
    layoutModule.includes("shortLayout") &&
    appEntry.includes("shortLayout(windowSize().height)") &&
    ui.includes("shortLayout(windowSize().height)"),
);
ok(
  "行级交互动效统一（transition-colors + motion-reduce 守卫）",
  (ui.match(/transition-colors duration-150 motion-reduce:transition-none/g) ?? []).length >= 6 &&
    dialogs.includes("transition-colors duration-150 motion-reduce:transition-none"),
);
ok(
  "首屏并发读取与紧凑 v2 哨兵线格式（tasks/aux/counts 并行 + 状态编码 + 纯解码器）",
  service.includes("let tasks_handle") &&
    service.includes("let aux_handle") &&
    service.includes("let counts_handle") &&
    service.includes("task.duration_minutes.unwrap_or(0)") &&
    fs.existsSync(path.join(APP, "app/snapshot_wire.ts")) &&
    store.includes("./snapshot_wire"),
);
ok(
  "可交互首帧兜底与轮询口径（20ms ≈ 一帧；夹具 5ms 轮询）",
  store.includes("setTimeout(mark, 20)") && perfFixtureScript.includes("await sleep(5)"),
);

// ── 8. 第 77 轮：功能对齐/UI 优化/性能优化静态守卫 ───────────────────────────
const activity = read("app/activity.ts");
const quickdates = read("app/quickdates.ts");
const testdata = read("app/testdata.ts");
const detail = read("app/detail.tsx");
const filterFormSource = read("app/filterform.ts");
ok(
  "活动历史详情格式化（全量动作文案 + target/label + changes/fields 回退）",
  activity.includes("export function describeActivity") &&
    activity.includes("repeat_rollover") &&
    activity.includes("已滚动下一周期") &&
    detail.includes("describeActivity(row().action, row().detail)"),
);
ok(
  "快捷日期时间与提醒相对档统一口径（quickdates + 详情/右键接线）",
  quickdates.includes("buildQuickDateTimeOptions") &&
    quickdates.includes("buildReminderDueOptions") &&
    quickdates.includes("reminderEndMs") &&
    detail.includes("buildQuickDateTimeOptions()") &&
    detail.includes("buildReminderOptionGroups") &&
    ui.includes("buildQuickDateTimeOptions()") &&
    ui.includes("buildReminderOptionGroups"),
);
ok(
  "开始日期纯日期语义 + 新建默认今天（无时刻输入、本地零点归一）",
  /const startValue[\s\S]*?return todayZero\(\);/.test(dialogs) &&
    detail.includes("start_date: ms == null ? null : localDayZero(ms)") &&
    !/testID="new-task-start-picker"[\s\S]{0,200}withTime/.test(dialogs),
);
ok(
  "DEV 测试数据两步确认（第 1/2 步 + 再次确认标题 + 千分位）",
  testdata.includes("TestDataConfirmStep") &&
    testdata.includes("第 1 步 / 共 2 步") &&
    testdata.includes("再次确认") &&
    settingsAdvanced.includes("testDataConfirmCopy") &&
    settingsAdvanced.includes("confirm.step === 1"),
);
const dialogSource = read("app/saved_filter_dialog.tsx");
const batchBar = read("app/batch_bar.tsx");
ok(
  "保存筛选器健壮性（严格日期解析/损坏条件禁写/区间倒置提示/清除区间）",
  filterFormSource.includes("export function parseDateInputMs") &&
    settings.includes("parseFilterConditionsSafe") &&
    dialogSource.includes("parseDateInputMs") &&
    dialogSource.includes("清除截止区间") &&
    store.includes("parseFilterConditionsSafe"),
);
ok(
  "任务字段/完成撤销与新建草稿保护（字段快照 + 重复下一期软删 + 详情回读）",
  store.includes("UNDOABLE_TASK_FIELDS") &&
    store.includes("completeWithUndo") &&
    store.includes("detailResetEpoch") &&
    detail.includes("detailResetEpoch") &&
    dialogs.includes("放弃这份草稿？") &&
    dialogs.includes("draftDirty"),
);
ok(
  "刷新紧凑快照与热路径缓存（compact snapshot / top-k 面板 / 排序 collator / taskById / 看板单遍）",
  service.includes('body.get("compact")') &&
    store.includes('{ compact: true }') &&
    store.includes("options?.detail !== false") &&
    store.includes("TITLE_COLLATOR") &&
    store.includes("const reminderTaskIds = computed") &&
    store.includes("export const taskById = computed") &&
    actions.includes("const recentTasks = computed") &&
    actions.includes("let searchSeq = 0") &&
    moreViews.includes("const buckets = new Map"),
);
ok(
  "共享批量操作条与规划今天细节（表格/看板/四象限 + 原因/午休/撤销）",
  fs.existsSync(path.join(APP, "app/batch_bar.tsx")) &&
    (moreViews.match(/<BatchActionBar \/>/g) ?? []).length >= 3 &&
    store.includes("prev_my_day_date") &&
    dialogs.includes("lunch_start_minute") &&
    dialogs.includes("slot().reason") &&
    dialogs.includes("unscheduled"),
);
ok(
  "动效降级与焦点环补齐（snackbar/日历格/看板列/表格行/看板卡/右键菜单）",
  appEntry.includes("transition duration-150 motion-reduce:transition-none") &&
    (calendar.match(/motion-reduce:transition-none/g) ?? []).length >= 2 &&
    moreViews.includes("transition-colors duration-150 motion-reduce:transition-none") &&
    moreViews.includes("focus-visible:ring-2 focus-visible:ring-primary/50") &&
    ui.includes("panelMaxHeight") &&
    ui.includes("focus-visible:ring-2 focus-visible:ring-primary/50"),
);

const dragSource = read("app/drag.ts");
const syncStatus = read("app/syncstatus.ts");
const conflictHelpers = read("app/conflict.ts");
ok(
  "列表状态多选/优先级筛选与开始日期排序（nulls-last + 默认方向 + 过滤菜单）",
  store.includes("export function statusFilterMatches") &&
    store.includes("export const BASE_SORT_DIR") &&
    store.includes('"start"') &&
    store.includes("const activePriority") &&
    ui.includes("开始时间") &&
    ui.includes("全部优先级") &&
    ui.includes("清除过滤") &&
    moreViews.includes("按开始日期排序"),
);
ok(
  "看板按标签/截止日期分组 + 跨列换主标签/代表时刻 + 列内完成与提醒徽标",
  dragSource.includes("BOARD_GROUP_LABEL") &&
    dragSource.includes("export function dueBucketOf") &&
    dragSource.includes("export function dueBucketRepresentative") &&
    dragSource.includes("export function primaryLabelId") &&
    moreViews.includes("按截止日期") &&
    moreViews.includes("未贴标签") &&
    moreViews.includes("board-complete-") &&
    moreViews.includes("标记完成") &&
    store.includes("task.label.add") &&
    store.includes("dueBucketRepresentative"),
);
ok(
  "同步冲突记录对齐 Tauri（载荷解析/字段 diff/待处理-全部/恢复与清空确认/损坏禁用）",
  fs.existsSync(path.join(APP, "app/conflict.ts")) &&
    conflictHelpers.includes("parseConflictPayload") &&
    conflictHelpers.includes("diffConflictFields") &&
    settingsAdvanced.includes("查看差异（") &&
    settingsAdvanced.includes("被覆盖（败方") &&
    settingsAdvanced.includes("载荷损坏") &&
    settingsAdvanced.includes("恢复为败方版本") &&
    settingsAdvanced.includes("清空冲突记录") &&
    store.includes('resolution: onlyPending ? "unresolved" : null'),
);
ok(
  "同步生命周期与标题栏状态钮（启动强制同步/退出 flush/状态派生/KeyMismatch 路由）",
  syncStatus.includes("deriveSyncStatus") &&
    syncStatus.includes("syncErrorAction") &&
    store.includes("startupForceSync") &&
    store.includes("quitWithSync") &&
    store.includes('runSyncNow(true, "force", "exit")') &&
    store.includes("syncRunPhase") &&
    ui.includes("SyncStatusButton") &&
    ui.includes('testID="sync-status-button"') &&
    appEntry.includes('testID="exit-sync-mask"') &&
    appEntry.includes("keyMismatchRouted") &&
    appEntry.includes("quitWithSync"),
);
ok(
  "KeyMismatch 恢复对齐（解锁引导/重置确认/v1→v2 升级/强制导入确认）",
  settingsAdvanced.includes("解锁密钥") &&
    settingsAdvanced.includes("以本机为准重置云端") &&
    settingsAdvanced.includes("升级密钥方案到 v2") &&
    settingsAdvanced.includes("仍然导入") &&
    store.includes("keyMismatch.set(false)"),
);
ok(
  "新建任务描述 Markdown 双态与提醒快捷档/选择器（5000 上限 + 相对档分组）",
  dialogs.includes("MarkdownView") &&
    dialogs.includes("点击编辑描述（支持 Markdown）") &&
    dialogs.includes("Ctrl+Enter 完成 · Esc 收起") &&
    dialogs.includes("/5000") &&
    dialogs.includes("结束与截止") &&
    dialogs.includes("new-task-remind-picker") &&
    dialogs.includes("buildReminderOptionGroups"),
);
ok(
  "QuickAdd 内联日期/提醒/优先级/项目控件（NLP 显式优先于手动选择）",
  ui.includes("快速添加截止") &&
    ui.includes("快速添加提醒") &&
    ui.includes("快速添加优先级") &&
    ui.includes("快速添加项目") &&
    ui.includes("自定义日期…") &&
    store.includes("opts.projectId !== undefined") &&
    store.includes("parsed.priority > 0 ? parsed.priority : (opts.priority ?? 0)"),
);
ok(
  "附件立即同步/缩略图有界缓存/Ctrl+V/移除确认/未缓存预览守卫",
  detail.includes("AttachmentThumb") &&
    detail.includes("cacheThumb(attachmentThumbCache") &&
    read("app/thumb_cache.ts").includes("THUMB_CACHE_MAX_ENTRIES") &&
    detail.includes("立即同步") &&
    detail.includes("移除附件") &&
    detail.includes("附件尚未从云端同步到本机") &&
    detail.includes("Ctrl+V 粘贴") &&
    appEntry.includes('"mod+v"') &&
    store.includes("已移除附件") &&
    store.includes("粘贴图片_"),
);
ok(
  "热路径单遍过滤与有界缩略图缓存（20k 库少分配/少重算）",
  store.includes("单遍过滤") &&
    store.includes("const out: Task[] = []") &&
    read("app/thumb_cache.ts").includes("THUMB_CACHE_MAX_ENTRIES = 24") &&
    moreViews.includes("const buckets: Record<DueBucket, Task[]>"),
);
const trashHelpers = read("app/trash.ts");
const planDayHelpers = read("app/plan_day.ts");
const reminderQueue = read("app/reminder_queue.ts");
ok(
  "第 79 轮 F1 回收站安全对齐（保留期文案/guarded 汇报/5s 撤销/两段确认）",
  trashHelpers.includes("trashExpiresLabel") &&
    trashHelpers.includes("purgeExpiredToast") &&
    store.includes("pendingTrashPurges") &&
    store.includes("已彻底删除") &&
    store.includes("已清空回收站") &&
    store.includes("trash.purge_expired") &&
    views.includes("trash-empty-read-dialog") &&
    views.includes("trash-empty-final-dialog") &&
    views.includes("trash-purge-dialog") &&
    views.includes("trash-restore-dialog") &&
    store.includes("guarded"),
);
ok(
  "W2 片一 回收站对齐 GPUI（44 固定行/多选批量/刷新/页头/保留期摘要）",
  trashHelpers.includes("trashRetentionSummary") &&
    store.includes("export async function refreshTrash") &&
    store.includes("export async function restoreTasks") &&
    store.includes("export async function purgeTasks") &&
    views.includes("trash-restore-selected-dialog") &&
    views.includes("trash-purge-selected-dialog") &&
    views.includes("h-[44px]") &&
    views.includes("trashRetentionSummary") &&
    views.includes("清理已过期") &&
    views.includes("删除的任务会先来到这里，保留期内可以随时恢复。"),
);
ok(
  "第 79 轮 F2/F3 备份恢复闭环与同步安全细节（本地导入/云端强制确认/忘记缓存/HTTP 警告/导出确认）",
  store.includes("pickBackupFilePath") &&
    store.includes("FileDialog.openFile") &&
    store.includes("exclude_deleted: !includeDeleted") &&
    store.includes("forgetSyncPasswordCache") &&
    store.includes("sync.crypto.forget") &&
    store.includes("isPlainHttpEndpoint") &&
    settingsAdvanced.includes("cloud-restore-dialog") &&
    settingsAdvanced.includes("忽略 schema 差异并继续恢复") &&
    settingsAdvanced.includes("forget-sync-cache-dialog") &&
    settings.includes("导入本地文件") &&
    settings.includes("包含已删除（回收站墓碑）任务") &&
    syncStatus.includes("isPlainHttpEndpoint") &&
    syncStatus.includes("syncHistoryDuration"),
);
ok(
  "第 79 轮 F4-F8 批量/详情/提醒队列/写入可靠性/规划今天",
  read("app/batch_bar.tsx").includes("batch-delete-dialog") &&
    read("app/batch_bar.tsx").includes("batchSetStatus") &&
    read("app/batch_bar.tsx").includes("取消收藏") &&
    detail.includes("createLabelForTask") &&
    detail.includes("detail-labels-dialog") &&
    detail.includes("detail-delete-comment-dialog") &&
    detail.includes("detail-delete-subtask-dialog") &&
    detail.includes("maxLength={5000}") &&
    reminderQueue.includes("appendReminderQueue") &&
    store.includes("pendingReminderToasts") &&
    store.includes("reloadDetailIfSelected") &&
    store.includes("updateReminder") &&
    store.includes("nextInstanceIds") &&
    actions.includes("triageBusy") &&
    moreViews.includes("activeIds.has(task.project_id)") &&
    store.includes("narrow = windowSize().width < 760") &&
    planDayHelpers.includes("DAY_PLAN_TIME_OPTIONS") &&
    planDayHelpers.includes("planDayOverloadWarning") &&
    dialogs.includes("planDayOverloadWarning") &&
    dialogs.includes("formatPlanSlotRange") &&
    dialogs.includes("DAY_PLAN_GRANULARITY_OPTIONS"),
);
ok(
  "第 79 轮 U1 看板/矩阵收口（批量选择换框+禁拖拽/短窗列高/空态新建/进度时长徽标）",
  moreViews.includes("const draggable = () => dragGroup != null && !batchMode()") &&
    moreViews.includes("board-select-") &&
    moreViews.includes("shortLayout(windowSize().height)") &&
    moreViews.includes("没有可展示的任务") &&
    moreViews.includes("newTaskOpen.set(true)") &&
    moreViews.includes("批量选择卡片") &&
    moreViews.includes("percent_done"),
);
ok(
  "第 79 轮 U2 月历可达性（+N 全量弹层/日格角色焦点/迷你月历 28 热区）",
  calendar.includes("onShowAll") &&
    calendar.includes("overflowDay") &&
    calendar.includes("calendar-day-overflow-dialog") &&
    calendar.includes("查看 ${dateLabel(dayMs())} 全部") &&
    calendar.includes("accessibilityLabel={`${dateLabel(dayMs())}，${props.tasks.length} 项任务`}") &&
    calendar.includes("h-[28px] items-center justify-center"),
);
ok(
  "列表双行 56 高/元信息/行动作（逾期徽标、行尾 56 槽位、我的一天/收藏、主题循环、Esc 项目菜单、持久化侧栏）",
  ui.includes("已逾期") &&
    ui.includes("listRowHeightClass()") &&
    store.includes('"h-[56px]"') &&
    ui.includes("w-[56px]") &&
    ui.includes("我的一天") &&
    ui.includes("toggleFavorite") &&
    ui.includes("formatMinutesShort") &&
    ui.includes("切换主题（当前") &&
    ui.includes("closeProjectContextMenu") &&
    appEntry.includes("const modalOpen = () =>") &&
    settings.includes("setSidebarCollapsed(e.checked)") &&
    theme.cssVars?.light?.["muted-foreground"] === "#646a73" &&
    theme.cssVars?.dark?.["muted-foreground"] === "#a0a0a8" &&
    moreViews.includes("w-[116px]") &&
    moreViews.includes("tooltip={<Text"),
);
ok(
  "第 79 轮 P1-P3 性能热路径（刷新单飞合并/附件序号与有界缩略图/渲染 computed/设置去重/容量防抖）",
  fs.existsSync(path.join(APP, "app/refresh_coalesce.ts")) &&
    fs.existsSync(path.join(APP, "app/thumb_cache.ts")) &&
    store.includes("createRefreshCoalescer") &&
    store.includes("attachmentsRequestSeq") &&
    store.includes("capacityPersistTimer") &&
    detail.includes("attachmentsTaskId") &&
    detail.includes("cacheThumb(attachmentThumbCache") &&
    detail.includes("const relationSearchResults = computed") &&
    ui.includes("const projectTitleById = computed") &&
    settings.includes('section === "backup"') &&
    !settings.includes('section === "conflicts"') &&
    !settings.includes('section === "calendar"') &&
    !settings.includes('section === "diagnostics"') &&
    !settings.includes('section === "about"') &&
    read("app/thumb_cache.ts").includes("THUMB_CACHE_MAX_TOTAL_CHARS"),
);

ok(
  "第 80 轮 F1 保存筛选器完整工作流（工具栏预填/共享弹层/侧栏编辑删除确认）",
  fs.existsSync(path.join(APP, "app/saved_filter_dialog.tsx")) &&
    filterFormSource.includes("export function toolbarToFilterConditions") &&
    store.includes("openSavedFilterEditor") &&
    store.includes("openSavedFilterDelete") &&
    dialogSource.includes("SavedFilterDeleteDialog") &&
    dialogSource.includes("该筛选器的条件数据已损坏") &&
    ui.includes("保存当前筛选…") &&
    ui.includes("function FilterRow") &&
    ui.includes("编辑筛选器 ${props.filter.name}") &&
    ui.includes("删除筛选器 ${props.filter.name}") &&
    settings.includes("openSavedFilterEditor({ filter: filter() })") &&
    appEntry.includes("<SavedFilterEditorDialog />"),
);
ok(
  "第 80 轮 F2 描述悬停预览延迟档（五档/容错/共享偏好/Tooltip delay）",
  fs.existsSync(path.join(APP, "app/desc_preview.ts")) &&
    read("app/desc_preview.ts").includes("DESC_PREVIEW_DELAY_CHOICES") &&
    store.includes("descPreviewDelayMs") &&
    store.includes('mirrorShared("desc_preview_delay"') &&
    settings.includes("DESC_PREVIEW_DELAY_CHOICES") &&
    ui.includes("delay={descPreviewDelayMs()}"),
);
ok(
  "第 80 轮 F3 诊断/关于运行时信息（app.info 扩展/运行时采样/日志路径/不伪造 DOM）",
  fs.existsSync(path.join(APP, "app/about.ts")) &&
    service.includes('"encrypted": encrypted') &&
    service.includes('"platform": std::env::consts::OS') &&
    read("app/about_view.tsx").includes("NSH_SHELL_LABEL") &&
    read("app/about_view.tsx").includes("databaseModeLabel") &&
    settingsAdvanced.includes("perfStats()") &&
    settingsAdvanced.includes("setFpsEnabled(true)") &&
    settingsAdvanced.includes("process.logFile") &&
    settingsAdvanced.includes("Clipboard.writeText") &&
    settingsAdvanced.includes("NSH 无 DOM / JS 堆等价 API"),
);

ok(
  "第 80 轮 U1 表格/四象限批量入口与页头（工具行/批量钮/计数）",
  moreViews.includes("表格视图") &&
    moreViews.includes('accessibilityLabel="批量选择表格"') &&
    moreViews.includes("四象限") &&
    moreViews.includes('accessibilityLabel="批量选择四象限"') &&
    moreViews.includes("visibleTasks().length") &&
    moreViews.includes("quadrants().reduce"),
);
ok(
  "第 80 轮 U2 批量条可见集提示与筛选行焦点微交互",
  fs.existsSync(path.join(APP, "app/batch_selection.ts")) &&
    read("app/batch_selection.ts").includes("export function hiddenSelectionCount") &&
    batchBar.includes("visibleHint") &&
    batchBar.includes("hiddenSelectionCount(selectedIds(), visibleTaskIdSet())") &&
    store.includes("export const visibleTaskIdSet = computed") &&
    ui.includes("focus-within:opacity-100") &&
    ui.includes("filter-row-"),
);
ok(
  "第 80 轮 U3 关于/诊断信息层级（分组小标题/许可证行/复制路径无障碍标签）",
  read("app/about_view.tsx").includes("border-b border-border") &&
    read("app/about_view.tsx").includes("LICENSE_ROWS") &&
    read("app/about_view.tsx").includes("应用策略") === false &&
    read("app/about_view.tsx").includes("界面框架") &&
    settingsAdvanced.includes("运行时与日志") &&
    settingsAdvanced.includes("本地存储与维护") &&
    settingsAdvanced.includes('accessibilityLabel="复制数据目录路径"') &&
    settingsAdvanced.includes('accessibilityLabel="切换运行时采样"'),
);

ok(
  "第 80 轮 P1 节假日 O(1) 索引（共享 computed Map/日历复用/首条语义）",
  fs.existsSync(path.join(APP, "app/holiday_index.ts")) &&
    read("app/holiday_index.ts").includes("export function buildHolidayMap") &&
    store.includes("export const holidayByDate = computed") &&
    store.includes("lookupHoliday(holidayByDate(), dayMs)") &&
    calendar.includes("holidayByDate().get(") &&
    !calendar.includes("const holidayMap = computed"),
);
ok(
  "第 80 轮 P2 搜索小写索引复用（按快照引用缓存/非搜索零构建）",
  fs.existsSync(path.join(APP, "app/search_cache.ts")) &&
    read("app/search_cache.ts").includes("export function buildTaskSearchIndex") &&
    store.includes("taskSearchCache") &&
    store.includes("searchIndexFor(source)") &&
    store.includes("matchesTaskSearchIndex(searchIndex, i, q)") &&
    !store.includes("t.title.toLowerCase().includes(q) ||"),
);
ok(
  "第 80 轮 P3 启动偏好并行读取（Promise.all 保持顺序与容错）",
  store.includes("const PREFERENCE_STORAGE_KEYS = [") &&
    store.includes("PREFERENCE_STORAGE_KEYS.map(async (key) => [key, await Storage.getItem(key)] as const)") &&
    store.includes("const pref: Record<string, string | null> = Object.fromEntries(entries)"),
);

ok(
  "W2 片二 页工具行/今日条移入列表卡/空态与分组头对齐 GPUI",
  ui.includes("function ListToolbarControls()") &&
    ui.includes("<ListToolbarControls />") &&
    !ui.includes("h-[40px] w-full shrink-0 flex-row items-center gap-[6px]") &&
    ui.includes("function TodayStrip()") &&
    ui.includes("mx-[8px] my-[6px] min-h-[32px]") &&
    ui.includes("bg-accent") &&
    ui.includes("没有符合条件的任务") &&
    ui.includes("暂无任务") &&
    !ui.includes("function tagBg") &&
    read("app/format.ts").includes("export function tagBg") &&
    read("app/format.ts").includes("export function tagFg") &&
    ui.includes("已逾期") &&
    ui.includes("TriangleAlert"),
);

ok(
  "W2 片三 NSH Logbook 专属过滤条/列头/日头/行与 store 筛选",
  store.includes("export const logbookRange") &&
    store.includes("export const logbookProject") &&
    store.includes("export const logbookSummary") &&
    store.includes("export function setLogbookRange") &&
    store.includes("export function setLogbookProject") &&
    ui.includes("function LogbookFilterBar()") &&
    ui.includes("function LogbookColumnHeader()") &&
    ui.includes("function LogbookDayHeader") &&
    ui.includes("function LogbookRow(") &&
    ui.includes("Logbook 范围") &&
    ui.includes("活跃 {summary().activeDays} 天") &&
    ui.includes("ArchiveRestore") &&
    ui.includes('w-[164px]') &&
    ui.includes('w-[64px]'),
);

ok(
  "W2 片四 未分组虚拟视图与侧栏入口",
  store.includes('"ungrouped"') &&
    store.includes('case "ungrouped":') &&
    store.includes('return "未分组";') &&
    ui.includes('label="未分组"') &&
    ui.includes('icon="Inbox"') &&
    read("app/icons.ts").includes("Inbox:"),
);

ok(
  "W5 片一 NSH 设置跨分区搜索（内容区顶部搜索框 + 分组结果 + 跳转）",
  fs.existsSync(path.join(APP, "app/settings_catalog.ts")) &&
    read("app/settings_catalog.ts").includes("export function searchSettings") &&
    settings.includes("function SettingsView()") &&
    settings.includes("searchSettings(query())") &&
    settings.includes('accessibilityLabel="搜索设置"') &&
    settings.includes("没有找到匹配的设置") &&
    settings.includes("openResult(entry().section)"),
);

ok(
  "W5 片二 NSH 关于内容对齐（品牌头/信息行/更新运行时/产品能力/许可清单/组件筛选展开）",
  read("app/about.ts").includes("export const LICENSE_ROWS") &&
    read("app/about.ts").includes("export function formatChangelogCategory") &&
    read("app/about_view.tsx").includes("appIcon") &&
    read("app/about_view.tsx").includes("桌面优先 · 本地优先 · 端到端加密") &&
    read("app/about_view.tsx").includes("更新与运行时") &&
    read("app/about_view.tsx").includes("产品能力") &&
    read("app/about_view.tsx").includes("LICENSE_ROWS") &&
    read("app/about_view.tsx").includes("筛选开源组件") &&
    read("app/about_view.tsx").includes("打开主页") &&
    read("app/about_view.tsx").includes("复制链接") &&
    read("nsh.json").includes('"openUrl": true'),
);

ok(
  "W4 片一 NSH 菜单几何统一（8 圆角/160 起/行 30 r4/右键加分组标题）",
  kit.includes("rounded-[8px] border p-[4px]") &&
    kit.includes("min-w-[160px] max-w-[420px]") &&
    kit.includes("h-[30px] w-full flex-row items-center gap-[8px] rounded-[4px] px-[8px]") &&
    kit.includes("my-[2px] h-[1px] w-full bg-border") &&
    kit.includes("rounded-[12px] border border-border bg-card px-[24px]") &&
    ui.includes("rounded-[8px] border p-[4px] overflow-hidden") &&
    !ui.includes("rounded-[26px] border p-[4px] overflow-hidden") &&
    ui.includes("快捷优先级") &&
    ui.includes("快捷日期") &&
    ui.includes("rounded-[4px]"),
);

ok(
  "W3 片一 NSH 看板/四象限对齐（列 248/卡片 8 圆角 12 标题/象限 3px 带与徽标）",
  moreViews.includes("w-[248px]") &&
    moreViews.includes("rounded-[8px] bg-card border border-border hover:bg-muted/40") &&
    moreViews.includes("estimatedItemSize={76}") &&
    moreViews.includes("w-[3px] h-[18px]") === false &&
    moreViews.includes('["Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ"]') &&
    moreViews.includes("h-[3px] shrink-0") &&
    !moreViews.includes("rounded-[26px] bg-card border border-border shadow"),
);

ok(
  "W5 片三 NSH 外观主题模式行/设置文件脚注/数据分区单 H1",
  settings.includes('title="主题模式"') &&
    settings.includes("设置文件：") &&
    settings.includes("ui_preferences.json") &&
    settings.includes("<GeneralSection />") &&
    settings.indexOf("<DataSection />") < settings.indexOf("<GeneralSection />") &&
    !settings.includes('<SettingsTitle text="通用" />') &&
    settings.includes('text-[13px] font-semibold text-muted-foreground">通用</Text>'),
);

ok(
  "W2 片五 NSH 详情单行头（去任务详情栏，勾选/标题/动作/分隔/关闭同行）",
  !read("app/detail.tsx").includes("任务详情</Text>") &&
    read("app/detail.tsx").includes("完成当前任务") &&
    read("app/detail.tsx").includes('accessibilityLabel="任务标题"') &&
    read("app/detail.tsx").includes('accessibilityLabel="关闭详情"') &&
    read("app/detail.tsx").includes("w-[1px] h-[14px] bg-border") &&
    !read("app/detail.tsx").includes('font-semibold text-foreground">任务详情</Text>') &&
    read("app/detail.tsx").includes("flex-row items-center gap-[8px]"),
);


ok(
  "W3 片二 NSH 统计页 vitals 卡/热力格/星期竖柱对齐 GPUI",
  read("app/stats.tsx").includes("function VitalCard(") &&
    read("app/stats.tsx").includes("完成趋势与分布") &&
    read("app/stats.tsx").includes("h-[128px]") &&
    read("app/stats.tsx").includes("w-[11px] h-[11px] rounded-[2px]") &&
    read("app/stats.tsx").includes("function WeekdayBars(") &&
    read("app/stats.tsx").includes("function CardHeader("),
);

ok(
  "W4 片二 NSH 搜索 2.0 与命令面板 2.0 顶置浮层",
  read("app/actions.tsx").includes("最近搜索") &&
    read("app/actions.tsx").includes("清空搜索历史") &&
    read("app/actions.tsx").includes("在列表中查看") &&
    read("app/actions.tsx").includes("SEARCH_FILTERS") &&
    read("app/actions.tsx").includes("function fuzzyMatch(") &&
    read("app/actions.tsx").includes("highlightSegments(") &&
    read("app/actions.tsx").includes("orbit_recent_commands") &&
    read("app/actions.tsx").includes("top: 84") &&
    read("app/actions.tsx").includes("top: 96") &&
    read("app/actions.tsx").includes("h-[44px]") &&
    read("app/actions.tsx").includes("max-h-[380px]") &&
    read("app/actions.tsx").includes("↑↓ 选择") &&
    read("app/kit.tsx").includes('props.size === "bare"'),
);

ok(
  "W5 片四 NSH 测试数据 3s 冷静期 + 快捷键键帽分片对齐 GPUI",
  read("app/settings_advanced.tsx").includes("devSeedHold") &&
    read("app/settings_advanced.tsx").includes("请阅读后果（${devSeedHold()}s）") &&
    read("app/settings_advanced.tsx").includes("startDevSeedHold();") &&
    read("app/settings_advanced.tsx").includes("confirmDisabled={devSeedConfirm()?.step === 2 && devSeedHold() > 0}") &&
    read("app/kit.tsx").includes("confirmDisabled?: boolean") &&
    read("app/settings.tsx").includes(".keys.split(\"+\")") &&
    read("app/settings.tsx").includes("min-w-[128px] shrink-0 flex-row items-center gap-[4px]") &&
    read("app/settings.tsx").includes("rounded-[4px] border border-b-2 border-border bg-muted"),
);

ok(
  "W6 片一 NSH 应用内减少动效覆写原语（按钮/图标钮/开关/菜单/对话框/Spinner）",
  read("app/kit.tsx").includes('import { appReduceMotion } from "./store";') &&
    (read("app/kit.tsx").match(/appReduceMotion\(\) && "transition-none"/g) ?? []).length >= 6 &&
    read("app/kit.tsx").includes('animation={appReduceMotion() ? "none" : "fade"}') &&
    read("app/kit.tsx").includes("if (appReduceMotion()) {"),
);

const failed = checks.filter((check) => !check.ok);
console.log(
  `\n${failed.length === 0 ? "NSH_STYLE_AUDIT_OK" : "NSH_STYLE_AUDIT_FAIL"}（${checks.length - failed.length}/${checks.length}）`,
);
process.exit(failed.length === 0 ? 0 : 1);
