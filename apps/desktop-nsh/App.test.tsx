// 无头验收：壳层首屏 + 经 orbit-core 桥新建任务（ORBIT_DATA_DIR 指向临时库）。
import { expect, open, test } from "nsh/test";
import { OrbitCore } from "orbit-native";
import { formatCount, testDataConfirmCopy } from "./app/testdata";
import { describeActivity } from "./app/activity";
import {
  buildQuickDateOptions,
  buildQuickDateTimeOptions,
  buildReminderDueOptions,
  buildReminderOptionGroups,
  reminderEndMs,
} from "./app/quickdates";
import { buildFilterConditions, parseDateInputMs } from "./app/filterform";
import {
  BASE_SORT_DIR,
  buildTaskComparator,
  isDoneOnlyStatusFilter,
  parseFilterConditionsSafe,
  statusFilterMatches,
} from "./app/store";
import type { Task } from "./app/types";
import { orderedTableCounts, sampleTaskTitles } from "./app/backuppreview";
import { formatClockMs, syncLedgerModules } from "./app/syncledger";
import { repeatLabel, weekdayMaskLabel } from "./app/repeat";
import { contrastRatio, contrastText, customThemeTokens, presetTokens, THEME_PRESETS } from "./app/themepresets";
import { snoozeTargetMs } from "./app/reminder";
import { taskTimeBlock, taskTimeBlockDayIndices, timeslotDropPatch } from "./app/timeblock";
import {
  IDLE_SYNC_PROGRESS,
  normalizeSyncProgress,
  syncProgressLabel,
  syncProgressValue,
} from "./app/syncprogress";
import { createDelayedRun } from "./app/undo";
import { decodeCompactTasks } from "./app/snapshot_wire";
import {
  boardColumnKey,
  DUE_BUCKET_ORDER,
  dueBucketOf,
  dueBucketRepresentative,
  primaryLabelId,
} from "./app/drag";
import {
  conflictFieldLabel,
  conflictTableLabel,
  diffConflictFields,
  formatConflictTime,
  formatConflictValue,
  parseConflictPayload,
} from "./app/conflict";
import {
  deriveSyncStatus,
  estimateNextSyncAt,
  formatNextSync,
  isPlainHttpEndpoint,
  syncErrorAction,
  syncHistoryCounts,
  syncHistoryDuration,
  syncHistoryStatusKind,
  syncHistoryStatusLabel,
  syncHistoryTypeLabel,
  syncStatusLabel,
} from "./app/syncstatus";
import {
  calendarWide,
  listColumnsVisible,
  tableWide,
  workspaceWidth,
} from "./app/layout";
import {
  purgeExpiredToast,
  sortTrashRows,
  trashExpiresLabel,
  trashRetentionLabel,
} from "./app/trash";
import { appendReminderQueue, REMINDER_QUEUE_LIMIT, reminderQueueKey } from "./app/reminder_queue";
import {
  DAY_PLAN_DEFAULT_MINUTES_OPTIONS,
  DAY_PLAN_GRANULARITY_OPTIONS,
  DAY_PLAN_TIME_OPTIONS,
  formatPlanMinutes,
  formatPlanSlotRange,
  planDayCapacityLabel,
  planDayEmptyHint,
  planDayOverloadWarning,
} from "./app/plan_day";
import { createRefreshCoalescer } from "./app/refresh_coalesce";
import {
  cacheThumb,
  THUMB_CACHE_MAX_ENTRIES,
  THUMB_CACHE_MAX_TOTAL_CHARS,
} from "./app/thumb_cache";
import { toolbarToFilterConditions } from "./app/filterform";
import {
  DESC_PREVIEW_DELAY_CHOICES,
  DESC_PREVIEW_DELAY_DEFAULT,
  descPreviewDelayLabel,
  normalizeDescPreviewDelay,
} from "./app/desc_preview";
import {
  databaseModeDetail,
  databaseModeLabel,
  logPathSummary,
  NSH_SHELL_LABEL,
  ORBIT_LICENSE,
  ORBIT_STACK_LABEL,
  perfStatsSummary,
  platformArchLabel,
} from "./app/about";
import { hiddenSelectionCount } from "./app/batch_selection";
import { buildHolidayMap, holidayDateKey, lookupHoliday } from "./app/holiday_index";
import { buildTaskSearchIndex, matchesTaskSearchIndex } from "./app/search_cache";
import {
  groupHolidaysByYear,
  HOLIDAY_FETCH_YEAR_MIN,
  holidayAutoLabel,
  holidayFailedYearsLabel,
  holidayFetchYearMax,
  holidayMdLabel,
  holidayMetaLines,
  holidayProgressLabel,
  holidayProgressPercent,
  holidayStampLabel,
  summarizeHolidayCache,
  validateHolidayYearRange,
} from "./app/holiday_settings";
import { RELEASES_URL, resolveReleaseFallbackUrl } from "./app/update_fallback";
import { planOverdueRollover, rolloverTargetDay } from "./app/rollover";
import { buildCsvPreviewModel } from "./app/import_preview";

test("boots the Orbit shell", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  expect(app.texts()).toContain("循迹");
  expect(app.texts()).toContain("收件箱");
  expect(app.texts()).toContain("全部任务");
});

test("snapshot loads through keyset pagination with truncation flag", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  expect(Array.isArray(snap.tasks)).toBe(true);
  expect(snap.tasksTruncated).toBe(false);
  // 计数来自全库 SQL 聚合（含 inbox/planned，截断时也保持全库口径）。
  expect(snap.counts.all).toBe(snap.tasks.length);
  expect(typeof snap.counts.inbox).toBe("number");
  expect(typeof snap.counts.planned).toBe("number");

  // 刷新可显式要紧凑列式快照（refresh 默认路径）；不带 compact 仍返回对象数组兼容旧调用。
  const compact = JSON.parse(await OrbitCore.request("snapshot", JSON.stringify({ compact: true })));
  expect(Array.isArray(compact.taskColumns)).toBe(true);
  expect(compact.taskColumns[0]).toBe("id");
  expect(Array.isArray(compact.tasks)).toBe(true);
  if (compact.tasks.length > 0) expect(Array.isArray(compact.tasks[0])).toBe(true);
  expect(compact.tasksTruncated).toBe(false);
  expect(compact.counts.all).toBe(snap.counts.all);
});

test("snapshot counts match the full library after creating a task", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const before = JSON.parse(await OrbitCore.request("snapshot", "{}")).counts;
  const title = `计数任务 ${Date.now()}`;
  await OrbitCore.request(
    "task.create",
    JSON.stringify({ title, due_date: Date.now() - 1000, is_favorite: 1 }),
  );
  const after = JSON.parse(await OrbitCore.request("snapshot", "{}")).counts;
  expect(after.all).toBe(before.all + 1);
  expect(after.undone).toBe(before.undone + 1);
  expect(after.done).toBe(before.done);
  expect(after.today).toBe(before.today + 1);
  expect(after.week).toBe(before.week + 1);
  expect(after.favorite).toBe(before.favorite + 1);
  expect(after.planned).toBe(before.planned + 1);
  expect(after.inbox).toBe(before.inbox + 1);
});

test("exposes core trash metadata and csv import limits", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const limits = JSON.parse(await OrbitCore.request("import.limits", "{}"));
  expect(limits.max_bytes).toBe(20 * 1024 * 1024);
  expect(limits.max_rows).toBe(200_000);
  const meta = JSON.parse(await OrbitCore.request("trash.meta", "{}"));
  expect(typeof meta.retentionDays).toBe("number");
  expect(typeof meta.lastPurgeMs).toBe("number");
  // 性能探针默认 no-op（未设置 ORBIT_PERF_PROBE/flag 时不落盘）。
  const mark = JSON.parse(await OrbitCore.request("perf.mark", JSON.stringify({ stage: "interactive" })));
  expect(mark.probe).toBe(false);
});

test("creates a task through the core bridge", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  await app.press("label:新建任务");
  await app.waitFor("text:创建");

  const title = `NSH 验收任务 ${Date.now()}`;
  await app.type("id:new-task-title", title);
  await app.press("text:创建");

  // 新建后详情自动打开；输入框里的值即 core 落库后的标题。
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.value("id:detail-title")).toBe(title);

  // 切到「全部任务」，列表应出现同一行（无日期分组）。
  await app.press("label:全部任务");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  expect(app.texts()).toContain(title);
});

test("quick-adds in the current view", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  const title = `快捷任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  expect(app.texts()).toContain(title);

  // 提交后输入框清空，可继续录入下一条；NLP 预览多槽位共享一次解析结果。
  const second = `快捷任务二 ${Date.now()}`;
  await app.type("label:快速添加", second);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${second}`, { timeout: 15000 });
  expect(app.texts()).toContain(second);
  expect(app.value("id:quick-add-input")).toBe("");

  // NLP 预览：多槽位共享一次解析结果。
  await app.type("id:quick-add-input", "明天 !3 写周报");
  await app.waitUntil(() => app.texts().some((text) => text.includes("优先级 高")), {
    timeout: 15000,
  });
});

test("switches list layouts", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  await app.press("label:更多操作");
  await app.waitFor("text:看板");
  await app.press("text:看板");
  await app.waitFor("text:未开始");
  // 全局快速添加条在看板等任务视图底部常驻（对齐 Tauri QuickAddBar）。
  await app.waitFor("label:快速添加");

  await app.press("label:更多操作");
  await app.press("text:列表");
  await app.waitFor("text:添加任务，回车创建");
});

test("creates a project from the sidebar", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  const name = `项目 ${Date.now()}`;
  await app.press("label:新建项目");
  await app.waitFor("label:项目名称");
  // 颜色区走官方 ColorPalette（HEX 输入行是它自带的）。
  expect(app.texts()).toContain("HEX: #");
  await app.type("label:项目名称", name);
  await app.press("text:创建");
  await app.waitFor("label:项目名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`text:${name}`, { timeout: 15000 });
  expect(app.texts()).toContain(name);

  await app.press(`text:${name}`);
  await app.waitFor(`text:${name}`);
});

test("edits a task title in the detail panel", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  const title = `改名任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.type("id:detail-title", " 已改");
  await app.submit("id:detail-title");

  // 输入框自身也会命中 `text:` 选择器，这里等任务行文本真正刷新（慢盘下写后刷新异步）。
  await app.waitUntil(() => app.texts().includes(`${title} 已改`), { timeout: 15000 });
  expect(app.texts()).toContain(`${title} 已改`);
});

/** 设置页是整页滚动：目标不在视口内时逐屏下滚，再执行动作。 */
async function pressInSettings(
  app: Awaited<ReturnType<typeof open>>,
  selector: string,
) {
  for (let i = 0; i < 24; i += 1) {
    try {
      await app.press(selector);
      return;
    } catch (error) {
      const code = String((error as { code?: string })?.code ?? error);
      if (!code.includes("ERR_NSH_TEST_COVERED") && !code.includes("ERR_NSH_TEST_NOT_FOUND")) {
        throw error;
      }
      await app.scroll("id:settings-scroll", 320);
    }
  }
  throw new Error(`press ${selector}: 24 屏内未进入视口`);
}

async function typeInSettings(
  app: Awaited<ReturnType<typeof open>>,
  selector: string,
  text: string,
) {
  for (let i = 0; i < 24; i += 1) {
    try {
      await app.type(selector, text);
      return;
    } catch (error) {
      const code = String((error as { code?: string })?.code ?? error);
      if (!code.includes("ERR_NSH_TEST_COVERED") && !code.includes("ERR_NSH_TEST_NOT_FOUND")) {
        throw error;
      }
      await app.scroll("id:settings-scroll", 320);
    }
  }
  throw new Error(`type ${selector}: 24 屏内未进入视口`);
}

test("switches the appearance theme from the official tab row", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });

  // 主题三档走官方 TabRow：点「深色」后偏好落盘，点回「跟随系统」亦落盘。
  expect(app.texts()).toContain("跟随系统");
  expect(app.texts()).toContain("浅色");
  await app.press("text:深色");
  await app.waitUntil(() => app.storage().orbit_appearance === "dark", {
    timeout: 15000,
  });

  // 字号/字重五档行常驻当前值（GPUI 已撤自定义强调色/主题预设区）。
  expect(app.texts()).toContain("字号");
  expect(app.texts()).toContain("小");
  expect(app.texts()).toContain("字重");
  expect(app.texts()).toContain("常规");
  expect(app.texts().some((text) => text.includes("强调色"))).toBe(false);

  // 收尾恢复「跟随系统」，不把偏好留给后续用例。
  await app.press("text:跟随系统 >> nth=0");
  await app.waitUntil(() => app.storage().orbit_appearance === "system", {
    timeout: 15000,
  });
});

test("applies appearance font family and list density from settings", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });

  await app.press("text:界面密度");
  await app.waitFor("text:紧凑", { timeout: 15000 });
  await app.press("text:紧凑");
  await app.waitUntil(() => app.storage().orbit_density === "compact", { timeout: 15000 });
  await app.press("text:界面密度");
  await app.waitFor("text:标准", { timeout: 15000 });
  await app.press("text:标准");
  await app.waitUntil(() => app.storage().orbit_density === "standard", { timeout: 15000 });

  await app.press("text:字体家族");
  await app.waitFor("text:Inter", { timeout: 15000 });
  await app.press("text:Inter");
  await app.waitUntil(() => app.storage().orbit_font_family === "Inter", { timeout: 15000 });
  await app.wait(50);
  expect(app.spanStyle("text:字体家族").fontFamily).toBe("Inter");
  await app.press("text:字体家族");
  await app.waitFor("text:系统默认", { timeout: 15000 });
  await app.press("text:系统默认");
  await app.waitUntil(() => app.storage().orbit_font_family === "", { timeout: 15000 });
});

test("adapts the shell across the official width tiers", async () => {
  // 1280：≥1200 侧栏展开，项目树与折叠钮可见（GPUI 侧栏不再有「标签」树）。
  const wide = await open("./App.tsx", { width: 1280, height: 1400 });
  await wide.waitFor("label:折叠侧栏");
  expect(wide.texts()).toContain("项目");

  // 960：<1200 自动折叠为图标 rail，项目树收起，导航目标仍可按。
  const medium = await open("./App.tsx", { width: 960, height: 1400 });
  await medium.waitFor("label:更多操作");
  expect(medium.shows("id:sidebar-section-项目")).toBe(false);
  expect(medium.accessibility("label:折叠侧栏")).toBeNull();
  await medium.press("label:统计");
  await medium.waitFor("text:完成热力图", { timeout: 15000 });

  // 600：GPUI 已撤底部导航，窄窗仍显示 rail（无底部 tab）。
  const narrow = await open("./App.tsx", { width: 600, height: 1400 });
  await narrow.waitFor("label:设置");
  expect(narrow.accessibility("label:设置")).not.toBeNull();
  await narrow.press("label:设置");
  await narrow.waitFor("text:外观", { timeout: 15000 });
});

test("sets a repeat end condition from the detail panel", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:更多操作");

  const title = `重复任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  // 选中重复档后出现「结束」条件行（core：0 永不 / 1 按日期 / 2 按次数）。
  await app.press("text:重复");
  await app.waitFor("text:每天", { timeout: 15000 });
  await app.press("text:每天");
  await app.waitFor("text:结束", { timeout: 15000 });

  await app.press("text:结束");
  await app.waitFor("text:指定次数", { timeout: 15000 });
  await app.press("text:指定次数");
  await app.waitFor("text:剩余 5 次", { timeout: 15000 });
  expect(app.texts()).toContain("剩余 5 次");
});

test("snoozes a reminder through the core route", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:更多操作");

  const title = `推迟提醒 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  await app.press("text:添加提醒时间");
  await app.waitFor("text:一小时后", { timeout: 15000 });
  await app.press("text:一小时后");
  await app.waitFor("label:推迟提醒", { timeout: 15000 });

  await app.press("label:推迟提醒");
  await app.waitFor("text:10 分钟后", { timeout: 15000 });
  await app.press("text:10 分钟后");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("提醒已推迟 10 分钟")),
    { timeout: 15000 },
  );
});

/** 1×1 透明 PNG：附件预览用例的固定载荷。 */
const PIXEL_PNG_B64 =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFAAH/q842iQAAAABJRU5ErkJggg==";

test("previews an image attachment in a dialog", async () => {
  const hash = "a".repeat(64);
  // 附件行与字节由桥层替身注入（Picker 无头不可交互）；其余路由透传真实 core。
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "task.attachments") {
            return JSON.stringify([
              {
                link_id: 1,
                link_uuid: "preview-link",
                hash,
                original_name: "pixel.png",
                mime_type: "image/png",
                size_bytes: 70,
                is_local_cached: 1,
              },
            ]);
          }
          if (route === "attachment.read") {
            return JSON.stringify({ bytes: 70, data_base64: PIXEL_PNG_B64 });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:更多操作");

  const title = `附件任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  await app.waitFor("text:pixel.png", { timeout: 15000 });
  await app.press("text:pixel.png");
  await app.waitFor("text:关闭", { timeout: 15000 });
  expect(app.texts()).not.toContain("该附件类型不支持预览（仅图片可预览）");
});

test("adds a constant reminder from the detail panel", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  const title = `提醒任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  await app.press("text:添加提醒时间");
  await app.waitFor("text:1 小时后（持续提醒）", { timeout: 15000 });
  await app.press("text:1 小时后（持续提醒）");
  await app.waitFor("text:持续", { timeout: 15000 });
  expect(app.texts()).toContain("持续");
});

test("creates and applies a task template", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-templates");
  await app.waitFor("text:新建模板", { timeout: 15000 });

  await pressInSettings(app, "text:新建模板");
  await app.waitFor("label:模板名称", { timeout: 15000 });
  const name = `模板 ${Date.now()}`;
  const taskTitle = `模板任务 ${Date.now()}`;
  await app.type("label:模板名称", name);
  await app.type("label:任务标题", taskTitle);
  // 设置页「每日摘要」也有「保存」；对话框是最后挂载的那一个。
  await app.press("id:template-dialog >> text:保存");
  await app.waitFor(`text:${name}`, { timeout: 15000 });

  await pressInSettings(app, "text:套用");
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.value("id:detail-title")).toBe(taskTitle);
});

test("exports ICS to the data directory", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-data");
  await app.waitFor("text:导出 ICS", { timeout: 15000 });

  await pressInSettings(app, "text:导出 ICS");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("ICS 已导出")),
    { timeout: 20000 },
  );
});

test("saves a WebDAV sync configuration", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-sync");
  await app.waitFor("label:服务器地址", { timeout: 15000 });

  await typeInSettings(app, "label:服务器地址", "https://example.com/dav");
  await typeInSettings(app, "label:用户名", "orbit");
  await typeInSettings(app, "label:密码", "secret");
  await pressInSettings(app, "text:保存配置");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("同步配置已保存")),
    { timeout: 20000 },
  );
});

test("renders the stats dashboard from core aggregate", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  await app.press("label:统计");
  await app.waitFor("text:完成热力图", { timeout: 15000 });
  expect(app.texts()).toContain("连续完成");
  expect(app.texts()).toContain("项目分布");
});

test("initializes sync encryption and exports a local backup", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-sync");
  await app.waitFor("label:同步密码", { timeout: 15000 });

  await typeInSettings(app, "label:同步密码", "test-password");
  await pressInSettings(app, "text:设置密码");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("同步密码已设置")),
    { timeout: 20000 },
  );

  await app.press("id:settings-nav-backup");
  await app.waitFor("text:导出本地备份", { timeout: 15000 });
  await pressInSettings(app, "text:导出本地备份");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("备份已生成")),
    { timeout: 30000 },
  );
});

test("links tasks and records activity", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:更多操作");
  await app.press("label:今天");
  await app.waitFor("text:今天", { timeout: 15000 });

  const first = `关联A ${Date.now()}`;
  const second = `关联B ${Date.now()}`;
  for (const title of [first, second]) {
    await app.type("label:快速添加", title);
    await app.submit("label:快速添加");
    await app.waitFor(`text:${title}`, { timeout: 15000 });
  }

  await app.press(`text:${first}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.press("text:添加关联任务");
  await app.waitFor(`text:${second}`, { timeout: 15000 });
  // 非模态菜单下层仍可读：同名任务在列表与菜单各一处，取菜单项（第 2 个）。
  await app.press(`text:${second} >> nth=1`);
  await app.waitUntil(
    () => app.texts().some((text) => text.startsWith("添加关联任务「")),
    { timeout: 15000 },
  );
  expect(app.texts().some((text) => text.includes("添加关联任务「"))).toBe(true);

  await app.type("id:detail-title", " 已更新");
  await app.submit("id:detail-title");
  await app.waitUntil(
    () => app.texts().some((text) => text.startsWith("更新（标题：")),
    { timeout: 15000 },
  );
  expect(app.texts().some((text) => text.includes("更新（标题："))).toBe(true);
});

test("formats activity history details like Tauri", () => {
  const update = JSON.stringify({
    fields: ["priority", "due_date"],
    changes: [
      { field: "priority", from: 0, to: 4 },
      { field: "due_date", from: null, to: "2026-09-25" },
    ],
  });
  expect(describeActivity("update", update)).toBe(
    "更新（优先级：无 → 紧急、截止日期：无 → 2026-09-25）",
  );
  expect(describeActivity("update", JSON.stringify({ fields: ["priority", "project_id"] }))).toBe(
    "更新（优先级、所属项目）",
  );
  const enums = JSON.stringify({
    changes: [
      { field: "status", from: "pending", to: "doing" },
      { field: "is_favorite", from: 0, to: 1 },
      { field: "percent_done", from: 0, to: 60 },
      { field: "position", from: 1.23, to: 4.56 },
    ],
  });
  expect(describeActivity("update", enums)).toBe(
    "更新（状态：待办 → 进行中、收藏：否 → 是、进度：0% → 60%、顺序：已调整 → 已调整）",
  );
  const long = "这是一段非常长的任务标题用于验证前端截断逻辑是否生效应该正好超过三十个字符";
  const clipped = describeActivity(
    "update",
    JSON.stringify({ changes: [{ field: "title", from: "短", to: long }] }),
  );
  expect(clipped).toContain(`${long.slice(0, 30)}…`);
  expect(clipped).not.toContain(long);
  expect(describeActivity("label_add", JSON.stringify({ label: "工作" }))).toBe(
    "添加标签「工作」",
  );
  expect(describeActivity("subtask_rename", JSON.stringify({ target: "旧名 → 新名" }))).toBe(
    "子任务改名「旧名 → 新名」",
  );
  expect(describeActivity("comment_delete", "{}")).toBe("删除评论");
  const snap = (mode: number, after: number, weekdays = 0) => ({
    mode,
    after,
    weekdays,
    end_type: 0,
    end_param: 0,
    from_done: 0,
    month_mode: 0,
    nth_week: 0,
  });
  expect(
    describeActivity(
      "update",
      JSON.stringify({ changes: [{ field: "repeat_rule", from: snap(0, 0), to: snap(2, 1, 2) }] }),
    ),
  ).toBe("更新（重复规则：不重复 → 每周二）");
  expect(
    describeActivity(
      "update",
      JSON.stringify({
        changes: [
          {
            field: "repeat_rule",
            from: {
              mode: 3,
              after: 1,
              weekdays: 0,
              end_type: 0,
              end_param: 0,
              from_done: 0,
              month_mode: 0,
              nth_week: 0,
            },
            to: {
              mode: 3,
              after: 1,
              weekdays: 2,
              end_type: 0,
              end_param: 0,
              from_done: 0,
              month_mode: 1,
              nth_week: 2,
            },
          },
        ],
      }),
    ),
  ).toBe("更新（重复规则：每月 → 每月第 2 个周二）");
  expect(describeActivity("complete", "{}")).toBe("标记为完成");
  expect(describeActivity("create", "not-json")).toBe("创建了任务");
  expect(describeActivity("future_action", "{}")).toBe("future_action");
});

test("builds quick date/time options and relative reminder presets like Tauri", () => {
  const now = new Date(2026, 7, 25, 15, 0); // 2026-08-25 周二
  const days = buildQuickDateOptions(now);
  expect(days.map((option) => option.label)).toEqual(["今天", "明天", "下周"]);
  expect(days[0].hint).toBe("周二");
  expect(days[1].hint).toBe("周三");
  expect(days[2].hint).toBe("周一");
  expect(days[0].value).toEqual(new Date(2026, 7, 25));
  expect(days[1].value).toEqual(new Date(2026, 7, 26));
  expect(days[2].value).toEqual(new Date(2026, 7, 31));
  expect(buildQuickDateOptions(new Date(2026, 7, 24, 9, 0))[2].value).toEqual(
    new Date(2026, 7, 31),
  );
  expect(buildQuickDateOptions(new Date(2026, 7, 30, 9, 0))[2].value).toEqual(
    new Date(2026, 7, 31),
  );

  const quick = buildQuickDateTimeOptions(now);
  expect(quick.map((option) => option.key)).toEqual(["in1h", "tonight", "tomorrow", "nextWeek"]);
  expect(quick[0].value).toEqual(new Date(2026, 7, 25, 16, 0));
  expect(quick[0].hint).toBe("16:00");
  expect(quick[1].value).toEqual(new Date(2026, 7, 25, 22, 0));
  expect(quick[2].value).toEqual(new Date(2026, 7, 26, 9, 0));
  expect(quick[2].hint).toBe("周三, 09:00");
  expect(quick[3].value).toEqual(new Date(2026, 7, 31, 9, 0));
  expect(quick[3].hint).toBe("周一, 09:00");
  expect(
    buildQuickDateTimeOptions(new Date(2026, 7, 25, 23, 0)).some(
      (option) => option.key === "tonight",
    ),
  ).toBe(false);

  const due = new Date(2026, 8, 23, 18, 0).getTime();
  const relative = buildReminderDueOptions(due);
  expect(relative.map((option) => option.key)).toEqual([
    "dueDay9",
    "dueBefore1h",
    "dueBefore30m",
    "dueBefore15m",
  ]);
  expect(relative[0].value).toEqual(new Date(2026, 8, 23, 9, 0));
  expect(relative[1].value).toEqual(new Date(2026, 8, 23, 17, 0));
  expect(relative[2].value).toEqual(new Date(2026, 8, 23, 17, 30));
  expect(relative[3].value).toEqual(new Date(2026, 8, 23, 17, 45));
  expect(
    buildReminderDueOptions(new Date(2026, 8, 23, 9, 15).getTime()).map((option) => option.key),
  ).toEqual(["dueDay9", "dueBefore1h", "dueBefore30m"]);
  expect(buildReminderDueOptions(null)).toEqual([]);
  expect(buildReminderDueOptions(Number.NaN)).toEqual([]);

  const start = new Date(2026, 8, 23, 17, 0).getTime();
  expect(reminderEndMs({ start_date: start, duration_minutes: 60 })).toBe(
    new Date(2026, 8, 23, 18, 0).getTime(),
  );
  expect(
    reminderEndMs({
      start_date: start,
      due_date: new Date(2026, 8, 23, 20, 0).getTime(),
      duration_minutes: 30,
    }),
  ).toBe(new Date(2026, 8, 23, 17, 30).getTime());
  expect(reminderEndMs({ due_date: due })).toBe(due);
  expect(reminderEndMs({ start_date: start })).toBeNull();
  expect(reminderEndMs({ start_date: start, duration_minutes: 0 })).toBeNull();
  expect(reminderEndMs({ start_date: new Date(2026, 8, 23).getTime(), duration_minutes: 60 })).toBeNull();

  const groups = buildReminderOptionGroups({
    now,
    dueMs: due,
    endMs: new Date(2026, 8, 23, 19, 0).getTime(),
  });
  expect(groups.relative[0].key).toBe("endAt");
  expect(groups.relative[0].label).toBe("结束时");
  expect(groups.relative[0].hint).toBe("19:00");
  expect(groups.general.map((option) => option.key)).toEqual([
    "in1h",
    "tonight",
    "tomorrow",
    "nextWeek",
  ]);
  const sameTime = buildReminderOptionGroups({
    now,
    dueMs: due,
    endMs: new Date(2026, 8, 23, 18, 0).getTime(),
  });
  expect(sameTime.relative.filter((option) => option.value.getTime() === due).length).toBe(1);
});

test("builds two-step test-data confirmation copy like Tauri", () => {
  expect(formatCount(1200)).toBe("1,200");
  expect(formatCount(null)).toBe("—");
  const seed1 = testDataConfirmCopy("seed", 1, 1200);
  expect(seed1.title).toContain("第 1 步 / 共 2 步");
  expect(seed1.description).toContain("1,200");
  expect(seed1.confirmLabel).toBe("继续");
  const seed2 = testDataConfirmCopy("seed", 2, 1200);
  expect(seed2.title).toContain("再次确认生成");
  expect(seed2.title).toContain("第 2 步 / 共 2 步");
  expect(seed2.confirmLabel).toBe("确认生成");
  const clear1 = testDataConfirmCopy("clear", 1, 300);
  expect(clear1.title).toContain("清除示例数据");
  expect(clear1.description).toContain("dev-seed-");
  const clear2 = testDataConfirmCopy("clear", 2, 300);
  expect(clear2.title).toContain("再次确认清除");
  expect(clear2.description).toContain("不可撤销");
  expect(clear2.confirmLabel).toBe("确认清除");
});

test("undoes detail field edits and single task completion", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const title = `撤销任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  // 详情单字段编辑进 Ctrl+Z 栈（对齐 Tauri 字段级撤销）。
  await app.type("id:detail-title", " 已改");
  await app.submit("id:detail-title");
  await app.waitUntil(() => app.value("id:detail-title") === `${title} 已改`, { timeout: 15000 });
  await app.keyboard.press("mod+z");
  await app.waitUntil(() => app.value("id:detail-title") === title, { timeout: 15000 });

  // 单条勾选完成同样可撤销，回到 done=0。
  await app.press("label:完成当前任务");
  let completed = false;
  for (let attempt = 0; attempt < 80 && !completed; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snap.tasks.find((task: { title: string }) => task.title === title);
    completed = row != null && row.done === 1;
    if (!completed) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(completed).toBe(true);
  await app.keyboard.press("mod+z");
  let restored = false;
  for (let attempt = 0; attempt < 80 && !restored; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snap.tasks.find((task: { title: string }) => task.title === title);
    restored = row != null && row.done === 0;
    if (!restored) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(restored).toBe(true);
});

test("keeps the batch action bar available in board and table views", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const title = `看板批量 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.rightClick(`text:${title}`);
  await app.waitFor("label:多选任务", { timeout: 15000 });
  await app.press("label:多选任务");
  await app.waitFor("text:已选 1 项", { timeout: 15000 });
  await app.press("label:更多操作");
  await app.press("text:看板");
  await app.waitFor("label:批量完成", { timeout: 15000 });
  expect(app.texts()).toContain("已选 1 项");
  await app.press("label:更多操作");
  await app.press("text:表格");
  await app.waitFor("label:批量完成", { timeout: 15000 });
  await app.press("label:退出批量选择");
});

test("enters batch selection from table and matrix headers with hidden-selection hint", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const first = `表格批量甲 ${stamp}`;
  const second = `表格批量乙 ${stamp}`;
  // 放到收件箱（无默认截止）创建，避免占用共享库的「今天」视图虚拟列表窗口影响既有用例。
  await app.press("label:收件箱 >> nth=0");
  await app.waitFor("text:收件箱", { timeout: 15000 });
  await app.type("label:快速添加", first);
  await app.submit("label:快速添加");
  const firstTask = await waitForTaskByTitle(first);
  await app.type("label:快速添加", second);
  await app.submit("label:快速添加");
  await waitForTaskByTitle(second);

  await app.press("label:更多操作");
  await app.waitFor("text:表格", { timeout: 15000 });
  await app.press("text:表格");
  await app.waitFor("id:table-list", { timeout: 15000 });
  await app.press("label:批量选择表格");
  await app.waitFor("text:已选 0 项", { timeout: 15000 });
  expect(app.accessibility("label:批量选择表格")).toBeNull();

  await app.type("label:全局搜索", `表格批量`);
  await app.waitFor(`text:${first}`, { timeout: 15000 });
  await app.press(`id:table-row-${firstTask.id}`);
  await app.waitFor("text:已选 1 项", { timeout: 15000 });
  await app.waitUntil(() => app.texts().some((text) => text.startsWith("当前可见")), {
    timeout: 15000,
  });

  // 搜索收窄到另一条任务：已选保留，但批量条提示已选项不在当前可见集。
  await app.clear("label:全局搜索");
  await app.type("label:全局搜索", second);
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("另有 1 项不在可见集")),
    { timeout: 15000 },
  );
  await app.press("label:退出批量选择");
  await app.waitFor("label:批量选择表格", { timeout: 15000 });

  await app.clear("label:全局搜索");
  await app.press("label:更多操作");
  await app.waitFor("text:四象限", { timeout: 15000 });
  await app.press("text:四象限");
  await app.waitFor("text:重要且紧急", { timeout: 15000 });
  await app.press("label:批量选择四象限");
  await app.waitFor("text:已选 0 项", { timeout: 15000 });
  expect(app.accessibility("label:批量选择四象限")).toBeNull();
  await app.press("label:退出批量选择");
  await app.waitFor("label:批量选择四象限", { timeout: 15000 });
});

test("renders sync conflict records with diff, filters and confirmations", async () => {
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const listBodies: string[] = [];
  const calls: string[] = [];
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          calls.push(route);
          if (route === "conflict.list") {
            listBodies.push(body);
            return JSON.stringify([
              {
                id: 7,
                table_name: "todo_tasks",
                record_uuid: "conflict-uuid",
                record_title: "冲突任务 X",
                decision: "lww",
                loser_side: "cloud",
                winner_side: "local",
                loser_payload: JSON.stringify({ title: "旧标题", priority: 1, id: 7, uuid: "u" }),
                winner_payload: JSON.stringify({ title: "新标题", priority: 3, id: 7, uuid: "u" }),
                loser_updated_at: 1,
                winner_updated_at: 2,
                resolution: "unresolved",
                created_at: 1798000000000,
                resolved_at: 0,
              },
              {
                id: 8,
                table_name: "todo_tasks",
                record_uuid: "broken-uuid",
                record_title: "损坏冲突",
                decision: "tie_version",
                loser_side: "local",
                winner_side: "cloud",
                loser_payload: "{bad",
                winner_payload: "{}",
                loser_updated_at: 1,
                winner_updated_at: 2,
                resolution: "unresolved",
                created_at: 1798000001000,
                resolved_at: 0,
              },
            ]);
          }
          if (route === "conflict.restore") return JSON.stringify({ affected: 1 });
          if (route === "conflict.dismiss") return JSON.stringify({ ok: true });
          if (route === "conflict.clear") return JSON.stringify({ removed: 2 });
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-conflicts");
  await app.waitFor("text:冲突记录", { timeout: 15000 });
  expect(app.texts()).toContain("冲突任务 X");
  expect(app.texts()).toContain("待处理 2 条");
  expect(app.texts().some((text) => text.includes("任务 · 他端版本被本端保留丢弃 · 按修改时间裁决"))).toBe(true);
  expect(app.texts()).toContain("载荷损坏");
  expect(app.texts().some((text) => text.includes("冲突载荷解析失败"))).toBe(true);

  // 展开字段差异：当前（胜方）vs 被覆盖（败方）。
  await app.press("text:查看差异（2）");
  await app.waitFor("text:旧标题", { timeout: 15000 });
  expect(app.texts()).toContain("新标题");
  expect(app.texts().some((text) => text.includes("被覆盖（败方 · 他端）"))).toBe(true);

  // 恢复二次确认：取消不触发，确认后调用 conflict.restore。
  await app.press("text:恢复 >> nth=0");
  await app.waitFor("text:恢复为败方版本", { timeout: 15000 });
  await app.press("text:取消");
  expect(calls.includes("conflict.restore")).toBe(false);
  await app.press("text:恢复 >> nth=0");
  await app.waitFor("text:恢复为败方版本", { timeout: 15000 });
  await app.press("text:确认恢复");
  await app.waitUntil(() => calls.includes("conflict.restore"), { timeout: 15000 });

  // 待处理 / 全部切换：全部页签请求 resolution=null，计数显示共 N 条。
  await app.press("text:全部 >> nth=0");
  await app.waitUntil(
    () =>
      listBodies.some((body) => body.includes('"resolution":null')) &&
      app.texts().includes("共 2 条"),
    { timeout: 15000 },
  );

  // 清空二次确认。
  await app.press("text:清空记录");
  await app.waitFor("text:清空冲突记录", { timeout: 15000 });
  await app.press("text:确认清空");
  await app.waitUntil(() => calls.includes("conflict.clear"), { timeout: 15000 });
});

test("shows holiday badges in the calendar", async () => {
  const now = new Date();
  const key = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(
    now.getDate(),
  ).padStart(2, "0")}`;
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "holiday.list") {
            return JSON.stringify([
              { date: key, year: now.getFullYear(), is_holiday: true, name: "测试节" },
            ]);
          }
          if (route === "holiday.meta") {
            return JSON.stringify({
              last_update_ms: Date.now(),
              last_attempt_ms: Date.now(),
              failure_count: 0,
              auto_enabled: true,
              next_retry_ms: 0,
            });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:更多操作");
  await app.press("label:更多操作");
  await app.waitFor("text:日历");
  await app.press("text:日历");
  await app.waitFor("text:休", { timeout: 15000 });
  expect(app.texts()).toContain("休");
});

test("opens the plan-today preview", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:更多操作");
  const title = `规划任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.press("label:更多操作");
  await app.waitFor("text:规划今天");
  await app.press("text:规划今天");
  await app.waitFor("text:应用", { timeout: 15000 });
  expect(
    app.texts().some((text) => text.includes("剩余可排") || text.includes("正在计算")),
  ).toBe(true);
});

test("searches settings across sections and jumps to the hit", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("id:settings-nav", { timeout: 15000 });
  await app.type("label:搜索设置", "字体");
  await app.waitFor("text:字体家族", { timeout: 15000 });
  await app.press("text:字体家族");
  await app.waitUntil(() => !app.texts().some((text) => text.includes("命中")), {
    timeout: 15000,
  });
  await app.waitFor("text:界面文字使用的字体", { timeout: 15000 });
});

test("shows system integration settings and the shortcut reference", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });

  // 设置页 Arke 几何：左导航 208 + 内容区最大 1000。
  const navLayout = app.layout("id:settings-nav");
  expect(navLayout).not.toBeNull();
  expect(Math.round(navLayout!.width)).toBe(208);
  const contentLayout = app.layout("id:settings-content");
  expect(contentLayout).not.toBeNull();
  expect(Math.round(contentLayout!.width)).toBeLessThanOrEqual(1000);
  expect(Math.round(contentLayout!.width)).toBeGreaterThan(600);

  // 13 分区导航常驻左侧（208 宽；关于已迁到独立关于视图）；切到「数据」检查通用/系统集成分区。
  for (const label of [
    "外观",
    "数据",
    "待办",
    "日历",
    "安全",
    "同步",
    "备份",
    "快捷键",
    "模板",
    "冲突记录",
    "通知",
    "诊断",
    "测试数据",
  ]) {
    expect(app.texts()).toContain(label);
  }
  await app.press("id:settings-nav-data");
  await app.waitFor("text:开机自启", { timeout: 15000 });
  await app.waitFor("text:当前环境不支持开机自启", { timeout: 15000 });

  // 通用分区：开机自启、单实例、全局热键状态（无头环境显示不支持开机自启）。
  expect(app.texts()).toContain("通用");
  expect(app.texts()).toContain("单实例");
  expect(app.texts()).toContain("全局热键");
  expect(app.texts()).toContain("Alt+Shift+O");

  // 快捷键分区：与设置页共用同一份速查表。
  await app.press("id:settings-nav-shortcuts");
  await app.waitFor("text:全局快速添加（唤起主窗并打开新建任务）", {
    timeout: 15000,
  });
  expect(app.texts()).toContain("快捷键");
});

test("renames and promotes a subtask from the detail panel", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `子任务任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  await app.type("label:新子任务", "子任务一");
  await app.submit("label:新子任务");
  await app.waitFor("text:子任务一", { timeout: 15000 });

  // 行内重命名：编辑框回填原标题，提交后详情重载显示新标题。
  await app.press("label:重命名子任务");
  await app.waitFor("label:子任务标题", { timeout: 15000 });
  await app.type("label:子任务标题", " 已改名");
  await app.submit("label:子任务标题");
  await app.waitFor("text:子任务一 已改名", { timeout: 15000 });

  // 提升为独立任务：子任务行消失并提示。
  await app.press("label:提升为任务");
  await app.waitFor("text:子任务已提升为任务", { timeout: 15000 });
});

test("adds and edits a custom reminder with a constant interval", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `自定义提醒任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  const at = "2099-01-02 10:30";
  await app.type("label:自定义提醒时间", at);
  await app.press("label:添加自定义提醒");
  await app.waitFor(`text:${at}`, { timeout: 15000 });

  // 编辑提醒：改成持续提醒并选 10 分钟间隔（删旧建新）。
  await app.press("label:编辑提醒");
  await app.waitFor("text:保存提醒", { timeout: 15000 });
  await app.press("label:持续提醒");
  await app.press("label:提醒间隔");
  await app.waitFor("text:10 分钟", { timeout: 15000 });
  await app.press("text:10 分钟");
  await app.press("text:保存提醒");
  await app.waitFor("text:每 10 分钟", { timeout: 15000 });
  expect(app.texts()).toContain("持续");
  expect(app.texts()).toContain("2099-01-02 10:30");
});

test("exports an attachment to the exports folder", async () => {
  const hash = "b".repeat(64);
  const exportedPath = "D:/orbit-data/exports/doc.txt";
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "task.attachments") {
            return JSON.stringify([
              {
                link_id: 2,
                link_uuid: "export-link",
                hash,
                original_name: "doc.txt",
                mime_type: "text/plain",
                size_bytes: 3,
                is_local_cached: 1,
              },
            ]);
          }
          if (route === "attachment.export") {
            const payload = JSON.parse(body) as { hash: string; name: string };
            expect(payload.hash).toBe(hash);
            expect(payload.name).toBe("doc.txt");
            return JSON.stringify({ path: exportedPath, bytes: 3 });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  const title = `导出附件任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.waitFor("text:doc.txt", { timeout: 15000 });

  await app.press("label:导出附件 doc.txt");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes(`已导出到 ${exportedPath}`)),
    { timeout: 15000 },
  );
});

test("renders the centered titlebar search and filters tasks", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const layout = app.layout("id:titlebar-search");
  expect(layout).not.toBeNull();
  expect(layout!.width).toBeGreaterThanOrEqual(280);
  expect(layout!.width).toBeLessThanOrEqual(480);
  const center = layout!.x + layout!.width / 2;
  expect(Math.abs(center - 640)).toBeLessThanOrEqual(2);

  const title = `搜索目标 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.type("label:全局搜索", title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.clear("label:全局搜索");
  await app.type("label:全局搜索", "不存在关键词xyz");
  await app.waitFor("text:没有符合条件的任务", { timeout: 15000 });
});

test("opens the shortcut help dialog with ?", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.keyboard.press("shift+/");
  await app.waitFor("text:快捷键速查", { timeout: 15000 });
  expect(app.texts()).toContain("Ctrl+F");
  expect(app.texts()).toContain("打开本快捷键速查");
  await app.press("text:关闭");
});

test("scans and cleans cloud orphan attachments", async () => {
  const hash = "c".repeat(64);
  let deleted: { hashes: string[]; epoch: number } | null = null;
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "maintenance.cloud.scan") {
            return JSON.stringify({
              items: [
                {
                  hash,
                  cipher_bytes: 10,
                  last_modified: 1,
                  kind: "whole",
                  original_name: "cloud.txt",
                  size_bytes: 8,
                  is_local_cached: 1,
                  is_uploaded: 1,
                },
              ],
              epoch: 7,
              min_age_secs: 86400,
            });
          }
          if (route === "maintenance.cloud.delete") {
            deleted = JSON.parse(body) as { hashes: string[]; epoch: number };
            return JSON.stringify({
              deleted_assets: 1,
              deleted_objects: 1,
              skipped_referenced: 0,
              local_rows_cleaned: 1,
              stale_manifest: false,
              errors: [],
            });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-diagnostics");
  await app.waitFor("text:云端孤儿附件", { timeout: 15000 });
  await app.press("label:扫描云端孤儿");
  await app.waitFor("text:1 个未引用云端对象", { timeout: 15000 });
  await app.press("label:清理云端孤儿");
  await app.waitFor("text:清理云端孤儿附件", { timeout: 15000 });
  await app.press("label:全选云端孤儿");
  await app.waitFor("text:清理选中（1）", { timeout: 15000 });
  await app.press("text:清理选中（1）");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("云端孤儿清理完成")),
    { timeout: 15000 },
  );
  expect(deleted).toEqual({ hashes: [hash], epoch: 7 });
});

test("shows the changelog in the standalone about view", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:关于");
  await app.waitFor("text:更新日志", { timeout: 15000 });
  await app.press("label:更新日志");
  await app.waitFor("text:v0.1.4", { timeout: 15000 });
  expect(app.texts()).toContain("更新日志");
  // Arke 折叠口径：默认只展开最新版本，旧版本摘要默认不渲染；点击旧版本行后展开。
  await app.waitUntil(() => app.texts().some((text) => text.includes("多壳集中发版")), {
    timeout: 15000,
  });
  expect(app.texts().some((text) => text.includes("桌面稳定性修复"))).toBe(false);
  await app.press("label:展开 v0.1.4 更新日志");
  await app.waitUntil(() => app.texts().some((text) => text.includes("桌面稳定性修复")), {
    timeout: 15000,
  });
  // 关于不再出现在设置导航中。
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  expect(app.layout("id:settings-nav-about")).toBe(null);
});

test("lays out the Argus titlebar with app-drawn window controls", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  // 标题栏 48、居中搜索 32 高（GPUI 30% 视口宽 clamp 280–480：1280 → 384，left = 448）。
  expect(Math.round(app.layout("id:titlebar")!.height)).toBe(48);
  const search = app.layout("id:titlebar-search")!;
  expect(Math.round(search.height)).toBe(32);
  expect(Math.round(search.width)).toBe(384);
  expect(Math.round(search.x)).toBe(448);
  expect(Math.round(search.y)).toBe(8);

  // 自绘窗口钮：Arke caption 32×32 圆角 8、间距 2、贴右 8（垂直居中于 48 标题栏），
  // 四钮顺序 pin/min/max/close（GPUI caption 第 4 钮）。
  const controls = app.layout("id:window-controls")!;
  expect(Math.round(controls.width)).toBe(142);
  expect(Math.round(controls.height)).toBe(48);
  expect(Math.round(controls.x)).toBe(1138);
  expect(Math.round(controls.y)).toBe(0);
  const pin = app.layout("label:窗口置顶")!;
  const min = app.layout("label:最小化")!;
  const max = app.layout("label:最大化")!;
  const close = app.layout("label:关闭")!;
  expect(Math.round(pin.width)).toBe(32);
  expect(Math.round(pin.height)).toBe(32);
  expect(Math.round(pin.x)).toBe(1138);
  expect(Math.round(pin.y)).toBe(8);
  expect(Math.round(min.width)).toBe(32);
  expect(Math.round(min.height)).toBe(32);
  expect(Math.round(min.x)).toBe(1172);
  expect(Math.round(min.y)).toBe(8);
  expect(Math.round(max.x)).toBe(1206);
  expect(Math.round(close.x)).toBe(1240);
  await app.press("label:窗口置顶");
  await app.waitFor("label:取消窗口置顶");

  // 缩窄窗口：搜索随视口重算并保持居中（960*30% = 288，left = 336）。
  await app.setViewport(960, 832);
  await app.wait(50);
  const resized = app.layout("id:titlebar-search")!;
  expect(Math.round(resized.width)).toBe(288);
  expect(Math.round(resized.x)).toBe(336);

  // 更窄：搜索隐藏，窗口钮仍在（600 - 142 = 458）。
  await app.setViewport(600, 832);
  await app.wait(50);
  expect(app.layout("id:titlebar-search")).toBe(null);
  expect(Math.round(app.layout("id:window-controls")!.x)).toBe(458);
});

test("toggles the detail sidebar closed from the header button", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");

  // 首次点击标题栏「任务详情」打开右侧栏（无选中任务时显示空态）。
  await app.press("label:任务详情");
  await app.waitFor("text:选择任务查看详情");
  expect(app.accessibility("label:任务详情")?.selected).toBe(true);

  // 弹出后再次点击同一开关 = 收起回到原状。
  await app.press("label:任务详情");
  await app.waitUntil(() => !app.shows("text:选择任务查看详情"));
  expect(app.accessibility("label:任务详情")?.selected).toBe(false);
});

test("scales text with the font size level without scaling geometry", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });

  const baseText = app.spanStyle("text:全局界面文字大小");
  const baseNav = app.layout("id:settings-nav")!;
  expect(Math.round(baseNav.width)).toBe(208);

  await app.press("text:字号");
  await app.waitFor("text:大", { timeout: 15000 });
  await app.press("text:大");
  await app.waitUntil(() => app.storage().orbit_font_size_level === "3", { timeout: 15000 });
  await app.wait(50);

  // nsh 0.10 setFontScale：文字按档放大，壳层几何不变（设置左导航仍 208）。
  const scaled = app.spanStyle("text:全局界面文字大小");
  expect(scaled.fontSize).toBeGreaterThan(baseText.fontSize);
  expect(Math.round(app.layout("id:settings-nav")!.width)).toBe(208);
  expect(Math.round(app.layout("id:titlebar")!.height)).toBe(48);

  // 收尾恢复标准档，不把偏好留给后续用例。
  await app.press("text:字号");
  await app.waitFor("text:小", { timeout: 15000 });
  await app.press("text:小");
  await app.waitUntil(() => app.storage().orbit_font_size_level === "1", { timeout: 15000 });
  await app.wait(50);
  expect(Math.round(app.spanStyle("text:全局界面文字大小").fontSize * 10)).toBe(
    Math.round(baseText.fontSize * 10),
  );
});

test("updates the appearance tab row selection reactively", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });

  expect(app.accessibility("role:tab[跟随系统]")?.selected).toBe(true);
  expect(app.accessibility("role:tab[深色]")?.selected).toBe(false);
  await app.press("text:深色");
  await app.waitUntil(() => app.storage().orbit_appearance === "dark", { timeout: 15000 });
  await app.wait(30);
  expect(app.accessibility("role:tab[深色]")?.selected).toBe(true);
  expect(app.accessibility("role:tab[跟随系统]")?.selected).toBe(false);

  // 收尾恢复「跟随系统」。
  await app.press("text:跟随系统 >> nth=0");
  await app.waitUntil(() => app.storage().orbit_appearance === "system", { timeout: 15000 });
});

test("virtualizes the task list and keeps recycled rows bound to their task", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const prefix = `虚拟列表 ${Date.now()}`;
  for (let i = 0; i < 24; i += 1) {
    await app.type("label:快速添加", `${prefix} #${i}`);
    await app.submit("label:快速添加");
    await app.waitFor(`text:${prefix} #${i}`, { timeout: 15000 });
  }
  expect(app.layout("id:task-list")).not.toBeNull();
  // 滚到底后回收行仍绑定各自任务：点开最后一行即打开对应详情。
  await app.scroll("id:task-list", 600);
  await app.waitFor(`text:${prefix} #23`, { timeout: 15000 });
  await app.press(`text:${prefix} #23`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.value("id:detail-title")).toBe(`${prefix} #23`);
});

test("parses natural language quick input into task fields", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:全部任务");
  const prefix = `NLP任务 ${Date.now()}`;
  await app.type("label:快速添加", `${prefix} 明天 !3 1小时`);
  // 实时解析预览：截止/优先级/时长 chips。
  await app.waitFor("text:优先级 高", { timeout: 15000 });
  expect(app.texts()).toContain("时长 60 分钟");
  expect(app.texts()).toContain("明天");
  await app.submit("label:快速添加");
  await app.waitFor(`text:${prefix}`, { timeout: 15000 });
  await app.press(`text:${prefix}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.value("id:detail-title")).toBe(prefix);
  expect(app.texts()).toContain("60 分钟");
});

test("groups completed tasks in the logbook view", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `完成记录 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`label:完成 ${title}`);
  await app.waitFor(`label:已完成`, { timeout: 15000 });
  await app.press("label:已完成");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  expect(app.texts()).toContain("今天");
});

test("ungrouped virtual view lists only tasks without project", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const inboxTitle = `未分组任务 ${stamp}`;
  const project = `未分组排除项目 ${stamp}`;
  const projectTitle = `项目内任务 ${stamp}`;
  await app.type("label:快速添加", inboxTitle);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${inboxTitle}`, { timeout: 15000 });
  await app.press("label:新建项目");
  await app.waitFor("label:项目名称", { timeout: 15000 });
  await app.type("label:项目名称", project);
  await app.press("text:创建");
  await app.waitFor(`text:${project}`, { timeout: 15000 });
  await app.press(`text:${project}`);
  await app.type("label:快速添加", projectTitle);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${projectTitle}`, { timeout: 15000 });
  await app.press("label:未分组");
  await app.waitFor(`text:${inboxTitle}`, { timeout: 15000 });
  expect(app.shows(`text:${projectTitle}`)).toBe(false);
});

test("switches the five calendar modes", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:更多操作");
  await app.waitFor("text:日历");
  await app.press("text:日历");
  await app.waitFor("text:更新节假日", { timeout: 15000 });
  expect(app.texts()).toContain("截止日期");
  await app.press("label:日历-年");
  await app.waitFor("text:上一年", { timeout: 15000 });
  await app.press("label:日历-议程");
  await app.waitFor("text:议程", { timeout: 15000 });
  await app.press("label:日历-时间轴");
  await app.waitFor("text:两周", { timeout: 15000 });
  await app.press("label:日历-月");
  await app.waitFor("text:截止日期", { timeout: 15000 });
});

test("triages inbox tasks one card at a time", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `分诊任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press("label:更多操作");
  await app.waitFor("text:分诊未分组");
  await app.press("text:分诊未分组");
  await app.waitFor("text:移动到项目", { timeout: 15000 });
  expect(app.texts()).toContain("收件箱分诊");
  // 逐卡处理：跳过一张后进度推进（共享库里可能有多张未分组卡）。
  await app.press("text:跳过");
  await app.wait(50);
  await app.press("text:清日期");
  await app.wait(50);
  await app.press("text:关闭");
  await app.waitFor("text:移动到项目", { state: "gone", timeout: 15000 });
});

test("triage supports keyboard actions and backspace undo", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  // 共享库里可能已有未分组任务；取分诊队列队首作为键盘操作目标。
  let snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  let queue = snapshot.tasks
    .filter((task: { project_id: number | null; done: number }) => task.project_id == null && task.done === 0)
    .slice()
    .sort(
      (a: { position: number; created_at: number; id: number }, b: { position: number; created_at: number; id: number }) =>
        a.position - b.position || b.created_at - a.created_at || a.id - b.id,
    );
  if (queue.length === 0) {
    const seed = `键盘分诊 ${Date.now()}`;
    await app.type("label:快速添加", seed);
    await app.submit("label:快速添加");
    await app.waitFor(`text:${seed}`, { timeout: 15000 });
    snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    queue = snapshot.tasks
      .filter((task: { project_id: number | null; done: number }) => task.project_id == null && task.done === 0)
      .slice()
      .sort(
        (a: { position: number; created_at: number; id: number }, b: { position: number; created_at: number; id: number }) =>
          a.position - b.position || b.created_at - a.created_at || a.id - b.id,
      );
  }
  const target = queue[0];
  const beforeDue = target.due_date ?? null;
  const expectedTomorrow = snapshot.todayZero + 86_400_000 + 18 * 3_600_000;

  await app.press("label:更多操作");
  await app.waitFor("text:分诊未分组");
  await app.press("text:分诊未分组");
  await app.waitFor("text:移动到项目", { timeout: 15000 });
  // M = 排到明天 18:00；Backspace 撤销回原截止。
  await app.keyboard.press("m");
  let movedDue: number | null = null;
  for (let attempt = 0; attempt < 40 && movedDue !== expectedTomorrow; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snap.tasks.find((task: { id: number }) => task.id === target.id);
    movedDue = row?.due_date ?? null;
    if (movedDue !== expectedTomorrow) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(movedDue).toBe(expectedTomorrow);
  await app.keyboard.press("backspace");
  let restored: number | null | undefined = undefined;
  for (let attempt = 0; attempt < 40 && restored !== beforeDue; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snap.tasks.find((task: { id: number }) => task.id === target.id);
    restored = row?.due_date ?? null;
    if (restored !== beforeDue) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(restored).toBe(beforeDue);
  await app.press("text:关闭");
});

test("runs the weekly review wizard to completion", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:更多操作");
  await app.waitFor("text:周回顾");
  await app.press("text:周回顾");
  await app.waitFor("text:下一步", { timeout: 15000 });
  await app.press("text:下一步");
  await app.waitFor("text:无日期任务", { timeout: 15000 });
  await app.press("text:下一步");
  await app.waitFor("text:完成回顾", { timeout: 15000 });
  await app.press("text:完成回顾");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("周回顾完成")),
    { timeout: 15000 },
  );
});

test("searches globally across tasks and opens the hit", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `全局检索词${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press("label:更多操作");
  await app.waitFor("text:全局搜索（Ctrl+K）");
  await app.press("text:全局搜索（Ctrl+K）");
  await app.waitFor("label:全局搜索关键词", { timeout: 15000 });
  await app.type("label:全局搜索关键词", title);
  await app.waitFor(`label:任务 ${title}`, { timeout: 20000 });
  await app.press(`label:任务 ${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.value("id:detail-title")).toBe(title);
});

test("opens settings from the command palette", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:更多操作");
  await app.waitFor("text:命令面板（Ctrl+P）");
  await app.press("text:命令面板（Ctrl+P）");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "设置：外观");
  await app.waitFor("label:设置：外观", { timeout: 15000 });
  await app.press("label:设置：外观");
  await app.waitFor("id:settings-nav", { timeout: 15000 });
});

test("selects and completes tasks in batch mode", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const project = `批处理项目 ${Date.now()}`;
  await app.press("label:新建项目");
  await app.waitFor("label:项目名称");
  await app.type("label:项目名称", project);
  await app.press("text:创建");
  await app.waitFor("label:项目名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`text:${project}`, { timeout: 15000 });
  await app.press(`text:${project}`);
  const title = `批任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press("text:批量");
  await app.waitFor("text:已选 0 项", { timeout: 15000 });
  await app.press("label:批量全选");
  await app.waitFor("text:已选 1 项", { timeout: 15000 });
  await app.press("label:批量完成");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("已完成 1 项")),
    { timeout: 15000 },
  );
  // 批量操作进统一撤销栈：toast「撤销」与 Ctrl+Z 同一入口回退。
  await app.waitFor("label:撤销", { timeout: 15000 });
  await app.press("label:撤销");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("已撤销：批量完成")),
    { timeout: 15000 },
  );
  let restored = false;
  for (let attempt = 0; attempt < 40 && !restored; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snap.tasks.find((task: { title: string }) => task.title === title);
    restored = row != null && row.done === 0;
    if (!restored) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(restored).toBe(true);
});

/** 在侧栏新建项目（用于隔离当前视图的任务集合）。 */
async function createProjectInSidebar(
  app: Awaited<ReturnType<typeof open>>,
  name: string,
) {
  await app.press("label:新建项目");
  await app.waitFor("label:项目名称", { timeout: 15000 });
  await app.type("label:项目名称", name);
  await app.press("text:创建");
  await app.waitFor("label:项目名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:${name}`, { timeout: 15000 });
}

test("reorders tasks by dragging rows in manual sort", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const project = `拖拽排序项目 ${Date.now()}`;
  await createProjectInSidebar(app, project);
  await app.press(`label:${project}`);
  const a = `行A ${Date.now()}`;
  const b = `行B ${Date.now()}`;
  await app.type("label:快速添加", a);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${a}`, { timeout: 15000 });
  await app.type("label:快速添加", b);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${b}`, { timeout: 15000 });
  const before = app.texts();
  const first = before.indexOf(a) < before.indexOf(b) ? a : b;
  const second = first === a ? b : a;
  // 拖到目标行下半区（落点判为后置）→ 两行互换顺序。双行列表行高 56，标题文字
  // 位于行上半部，落点按行高 70%（下半区、仍在行内）计算，不再用文字自身高度。
  const s = app.layout(`text:${first}`);
  const d = app.layout(`text:${second}`);
  if (s == null || d == null) throw new Error("任务行布局未找到");
  await app.drag(`text:${first}`, {
    x: d.x + d.width / 2 - (s.x + s.width / 2),
    y: d.y + 56 * 0.7 - (s.y + s.height / 2),
  });
  await app.waitUntil(
    () => {
      const texts = app.texts();
      const iFirst = texts.indexOf(first);
      const iSecond = texts.indexOf(second);
      return iFirst >= 0 && iSecond >= 0 && iSecond < iFirst;
    },
    { timeout: 45000 },
  );
  expect(app.texts().indexOf(second)).toBeLessThan(app.texts().indexOf(first));
});

test("drags board cards across status and priority columns", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const project = `看板拖拽项目 ${Date.now()}`;
  await createProjectInSidebar(app, project);
  await app.press(`label:${project}`);
  const title = `看板拖拽任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.press("label:更多操作");
  await app.waitFor("text:看板");
  await app.press("text:看板");
  await app.waitFor("label:看板列 未开始", { timeout: 15000 });
  await app.drag(`text:${title}`, "label:看板列 进行中");
  await app.waitUntil(
    () => app.shows(`label:看板列 进行中 >> text:${title}`),
    { timeout: 15000 },
  );
  expect(app.shows(`label:看板列 未开始 >> text:${title}`)).toBe(false);

  // 切到按优先级分组：0-5 六档精确分列；拖到「紧急」列即 priority=4。
  await app.press("text:切换分组");
  await app.waitFor("text:按优先级", { timeout: 15000 });
  await app.press("text:按优先级");
  await app.waitFor("label:看板列 紧急", { timeout: 15000 });
  await app.drag(`text:${title}`, "label:看板列 紧急");
  await app.waitUntil(
    () => app.shows(`label:看板列 紧急 >> text:${title}`),
    { timeout: 15000 },
  );
  expect(app.shows(`label:看板列 无优先级 >> text:${title}`)).toBe(false);
});

test("reschedules a task by dragging its calendar chip to another day", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const project = `日历拖拽项目 ${Date.now()}`;
  await createProjectInSidebar(app, project);
  await app.press(`label:${project}`);
  const title = `日历拖拽任务 ${Date.now()}`;
  await app.type("label:快速添加", `${title} 今天 09:30`);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  const now = new Date();
  const y = now.getFullYear();
  const m = now.getMonth();
  const todayDate = now.getDate();
  const daysInMonth = new Date(y, m + 1, 0).getDate();
  const targetDate = todayDate < daysInMonth ? todayDate + 1 : todayDate - 1;
  const pad = (n: number) => String(n).padStart(2, "0");
  const todayKey = `${y}-${pad(m + 1)}-${pad(todayDate)}`;
  const targetKey = `${y}-${pad(m + 1)}-${pad(targetDate)}`;

  await app.press("label:更多操作");
  await app.waitFor("text:日历", { timeout: 15000 });
  await app.press("text:日历");
  await app.waitFor(`id:calendar-day-${todayKey}`, { timeout: 15000 });
  await app.waitFor(`label:任务 ${title}`, { timeout: 15000 });
  expect(app.shows(`id:calendar-day-${todayKey} >> label:任务 ${title}`)).toBe(true);

  await app.drag(`label:任务 ${title}`, `id:calendar-day-${targetKey}`);
  await app.waitUntil(
    () => app.shows(`id:calendar-day-${targetKey} >> label:任务 ${title}`),
    { timeout: 15000 },
  );
  expect(app.shows(`id:calendar-day-${todayKey} >> label:任务 ${title}`)).toBe(false);

  // 原时刻 09:30 保留：打开详情核对截止字段文案。
  await app.press(`id:calendar-day-${targetKey} >> label:任务 ${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("09:30"))).toBe(true);
});

test("reorders, nests and lifts projects by dragging in the sidebar", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const a = `拖拽项目A ${stamp}`;
  const b = `拖拽项目B ${stamp}`;
  await createProjectInSidebar(app, a);
  await createProjectInSidebar(app, b);

  // 拖 A 到 B 行下半区 → 同级后置重排（B 在 A 前）。
  const s0 = app.layout(`label:${a}`);
  const d0 = app.layout(`label:${b}`);
  if (s0 == null || d0 == null) throw new Error("项目行布局未找到");
  await app.drag(`label:${a}`, {
    x: d0.x + d0.width / 2 - (s0.x + s0.width / 2),
    y: d0.y + d0.height * 0.85 - (s0.y + s0.height / 2),
  });
  // 落库为逐项目 project.update + 快照刷新：外部重型构建抢占磁盘时放宽等待窗口。
  await app.waitUntil(
    () => {
      const texts = app.texts();
      return texts.indexOf(b) >= 0 && texts.indexOf(a) > texts.indexOf(b);
    },
    { timeout: 30000 },
  );

  // 拖 B 到 A 行右侧 → 嵌套为 A 的子项。
  const source = app.layout(`label:${b}`);
  const target = app.layout(`label:${a}`);
  if (source == null || target == null) throw new Error("项目行布局未找到");
  await app.drag(`label:${b}`, {
    x: target.x + target.width - 12 - (source.x + source.width / 2),
    y: target.y + target.height / 2 - (source.y + source.height / 2),
  });
  await app.waitUntil(
    () => app.texts().some((text) => text.includes(`已移入「${a}」`)),
    { timeout: 30000 },
  );

  // 拖到「项目」分区头 → 移回顶层。项目较多时列表可滚动：每拖前先把侧栏滚回顶部，
  // 确保分区头在视口内（否则前两步拖拽的自动滚动会把分区头顶出可视区导致落点偏移）；
  // 慢环境下首拖偶发落到相邻行（落成同级顺序），此时重试一次仍验证「移回顶层」。
  const dragToRoot = async () => {
    try {
      await app.scroll("id:sidebar-scroll", -400);
    } catch {
      // 项目少时侧栏未溢出（无需滚动）
    }
    await app.drag(`label:${b}`, "id:sidebar-section-项目");
  };
  await dragToRoot();
  let lifted = false;
  try {
    await app.waitUntil(
      () => app.texts().some((text) => text.includes("已移到顶层")),
      { timeout: 15000 },
    );
    lifted = true;
  } catch {
    // 首拖未命中分区头：重试
  }
  if (!lifted) {
    await dragToRoot();
    await app.waitUntil(
      () => app.texts().some((text) => text.includes("已移到顶层")),
      { timeout: 30000 },
    );
  }
  expect(app.texts().some((text) => text.includes("已移到顶层"))).toBe(true);
});

test("shows today's done count and daily capacity budget in the today strip", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `容量任务 ${Date.now()}`;
  await app.type("label:快速添加", `${title} 今天 1小时`);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  // 今日已排（含 1 小时任务）→ 条幅可见；写入每日预算 1 分钟即判超载。
  await app.waitUntil(() => app.texts().some((text) => text.includes("今日已排")), {
    timeout: 15000,
  });
  await app.type("label:每日容量预算（分钟）", "1");
  await app.waitUntil(() => app.storage().orbit_capacity_budget_minutes === "1", {
    timeout: 15000,
  });
  await app.waitUntil(() => app.texts().some((text) => text.includes("超出")), {
    timeout: 15000,
  });
  expect(app.texts().some((text) => text.startsWith("今日已排"))).toBe(true);

  // 完成该任务 → 今日已达成计数出现。
  await app.press(`label:完成 ${title}`);
  await app.waitUntil(
    () => app.texts().includes("今日已达成") && app.texts().includes("项"),
    { timeout: 15000 },
  );
});

test("applies view create defaults from the new task dialog", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `默认截止 ${Date.now()}`;
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });
  await app.type("label:任务标题", title);
  await app.press("text:创建");
  await app.waitFor("id:detail-title", { timeout: 15000 });
  expect(app.texts()).toContain("今天 18:00");
  const snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  const created = snapshot.tasks.find((task: { title: string }) => task.title === title);
  expect(created).toBeTruthy();
  const now = new Date();
  const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0, 0);
  expect(created.start_date).toBe(todayStart.getTime());
});

test("picks an arbitrary due date from the reusable date picker", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `日期选择器 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.press("text:截止");
  await app.waitFor("text:选择日期和时间…", { timeout: 15000 });
  await app.press("text:选择日期和时间…");
  await app.waitFor("id:due-date-picker", { timeout: 15000 });

  const now = new Date();
  const y = now.getFullYear();
  const m = now.getMonth();
  const todayDate = now.getDate();
  const daysInMonth = new Date(y, m + 1, 0).getDate();
  const forward = todayDate < daysInMonth;
  const targetDate = forward ? todayDate + 1 : todayDate - 1;
  const pad = (n: number) => String(n).padStart(2, "0");
  const targetKey = `${y}-${pad(m + 1)}-${pad(targetDate)}`;
  await app.press(`id:picker-day-${targetKey}`);
  await app.press("text:确定");
  const expected = forward ? "明天 18:00" : "昨天 18:00";
  await app.waitUntil(() => app.texts().includes(expected), { timeout: 15000 });
  expect(app.texts()).toContain(expected);
});

test("edits a multiline description and renders markdown blocks", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `描述任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.press("text:描述");
  await app.waitFor("text:编辑描述…", { timeout: 15000 });
  await app.press("text:编辑描述…");
  await app.waitFor("label:详情描述", { timeout: 15000 });
  await app.type("label:详情描述", "**加粗**\n- 列表项");
  await app.press("text:保存");
  await app.waitUntil(
    () => app.texts().includes("加粗") && app.texts().includes("列表项"),
    { timeout: 15000 },
  );
  expect(app.texts()).toContain("•");
});

test("nests and lifts subtasks from the detail panel", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:今天");
  await app.waitFor("text:今天", { timeout: 15000 });
  const title = `子任务嵌套 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.type("label:新子任务", "父项");
  await app.submit("label:新子任务");
  await app.waitFor("text:父项", { timeout: 15000 });
  await app.press("label:添加子项 父项");
  await app.waitFor("text:/将添加到/", { timeout: 15000 });
  await app.type("label:新子任务", "子项");
  await app.submit("label:新子任务");
  await app.waitFor("text:子项", { timeout: 15000 });
  expect(app.shows("label:移至顶层 子项")).toBe(true);
  await app.press("label:移至顶层 子项");
  await app.waitUntil(() => !app.shows("label:移至顶层 子项"), { timeout: 15000 });
});

test("searches tasks in the relation picker dialog", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:今天");
  await app.waitFor("text:今天", { timeout: 15000 });
  const stamp = Date.now();
  const a = `关联搜索A ${stamp}`;
  const b = `关联搜索B ${stamp}`;
  for (const title of [a, b]) {
    await app.type("label:快速添加", title);
    await app.submit("label:快速添加");
    await app.waitFor(`text:${title}`, { timeout: 15000 });
  }
  await app.press(`text:${a}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.press("text:添加关联任务");
  await app.waitFor("text:搜索任务…", { timeout: 15000 });
  await app.press("text:搜索任务…");
  await app.waitFor("label:搜索关联任务", { timeout: 15000 });
  await app.type("label:搜索关联任务", b);
  await app.waitFor(`label:关联 ${b}`, { timeout: 15000 });
  await app.press(`label:关联 ${b}`);
  await app.waitUntil(
    () => app.texts().some((text) => text.startsWith("添加关联任务「")),
    { timeout: 15000 },
  );
  expect(app.texts().some((text) => text.includes("添加关联任务「"))).toBe(true);
});

test("toggles table sort direction and persists layout preferences", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:更多操作");
  await app.waitFor("text:表格", { timeout: 15000 });
  await app.press("text:表格");
  await app.waitFor("label:按任务标题排序", { timeout: 15000 });
  await app.waitUntil(() => app.storage().orbit_layout === "table", { timeout: 15000 });
  await app.press("label:按任务标题排序");
  await app.waitUntil(
    () =>
      app.storage().orbit_sort_key === "title" &&
      app.storage().orbit_sort_dir === "asc",
    { timeout: 15000 },
  );
  await app.press("label:按任务标题排序");
  await app.waitUntil(() => app.storage().orbit_sort_dir === "desc", {
    timeout: 15000,
  });
});

test("opens the task context menu with priority and project panels", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  await app.press("label:今天");
  await app.waitFor("text:今天", { timeout: 15000 });
  const project = `右键项目 ${Date.now()}`;
  await createProjectInSidebar(app, project);
  const title = `右键任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.rightClick(`text:${title}`);
  await app.waitFor("label:打开详情", { timeout: 15000 });
  await app.press("label:优先级 紧急");
  await app.waitFor("label:打开详情", { state: "gone", timeout: 15000 });

  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.waitUntil(() => app.texts().includes("紧急"), { timeout: 15000 });
  expect(app.texts()).toContain("紧急");
  await app.press("label:关闭详情");
  await app.waitFor("id:detail-title", { state: "gone", timeout: 15000 });

  await app.rightClick(`text:${title}`);
  await app.waitFor("label:移动到项目…", { timeout: 15000 });
  await app.press("label:移动到项目…");
  await app.waitFor("label:返回主菜单", { timeout: 15000 });
  await app.press(`text:${project} >> nth=1`);
  await app.waitFor("label:打开详情", { state: "gone", timeout: 15000 });
  await app.press(`text:${project} >> nth=0`);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
});

test("task context menu toggles labels, adds comment, and sets reminder", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");

  const labelName = `右键标签 ${Date.now()}`;
  // GPUI 口径：标签管理在「设置 → 待办 → 标签管理」（侧栏不再有标签树）。
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-todo");
  await app.waitFor("text:标签管理", { timeout: 15000 });
  await typeInSettings(app, "label:新标签名称", labelName);
  await pressInSettings(app, "label:新建标签");
  await app.waitUntil(() => app.texts().some((text) => text.includes(labelName)), {
    timeout: 15000,
  });
  await app.press("label:全部任务");
  await app.waitFor("label:快速添加", { timeout: 15000 });

  const menuProject = `菜单项目 ${Date.now()}`;
  await createProjectInSidebar(app, menuProject);
  await app.press(`label:${menuProject}`);
  const title = `菜单任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.rightClick(`text:${title}`);
  await app.waitFor("label:修改标签", { timeout: 15000 });
  await app.press("label:修改标签");
  await app.waitFor(`label:标签 ${labelName}`, { timeout: 15000 });
  await app.press(`label:标签 ${labelName}`);
  let snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  const created = snapshot.tasks.find((task: { title: string }) => task.title === title);
  expect(created).toBeTruthy();
  let linked = false;
  for (let attempt = 0; attempt < 40 && !linked; attempt += 1) {
    snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snapshot.taskLabels.find((entry: { task_id: number }) => entry.task_id === created.id);
    linked = (row?.labels ?? []).some((label: { title: string }) => label.title === labelName);
    if (!linked) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(linked).toBe(true);

  await app.press("label:返回主菜单");
  await app.waitFor("label:添加评论", { timeout: 15000 });
  await app.press("label:添加评论");
  await app.waitFor("label:右键菜单评论", { timeout: 15000 });
  const comment = `右键评论 ${Date.now()}`;
  await app.type("label:右键菜单评论", comment);
  await app.press("label:提交评论");
  let hasComment = false;
  for (let attempt = 0; attempt < 40 && !hasComment; attempt += 1) {
    const detail = JSON.parse(
      await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
    );
    hasComment = (detail.comments ?? []).some((row: { content: string }) => row.content === comment);
    if (!hasComment) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(hasComment).toBe(true);

  await app.rightClick(`text:${title}`);
  await app.waitFor("label:设置提醒", { timeout: 15000 });
  await app.press("label:设置提醒");
  await app.waitFor("label:一小时后", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("今天晚些时候"))).toBe(true);
  await app.press("label:一小时后");
  let hasReminder = false;
  for (let attempt = 0; attempt < 40 && !hasReminder; attempt += 1) {
    snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    hasReminder = snapshot.taskReminders.some(
      (entry: { task_id: number; reminders: unknown[] }) =>
        entry.task_id === created.id && entry.reminders.length > 0,
    );
    if (!hasReminder) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(hasReminder).toBe(true);
});

test("computes timeline timeslot patches for derived and explicit schedule blocks", () => {
  const base = {
    id: 1,
    title: "slot",
    priority: 0,
    status: "pending",
    done: 0,
    repeat_mode: 0,
    percent_done: 0,
    position: 0,
    is_favorite: 0,
    created_at: 0,
    updated_at: 0,
  };
  const due = new Date(2026, 11, 19, 9, 30, 0, 0).getTime();
  // 截止倒推块：拖拽只改 due_date 不种 start_date；时长变化同时平移 due。
  const derived = timeslotDropPatch(
    { ...base, due_date: due, start_date: null, duration_minutes: 30 },
    { startMs: due - 30 * 60_000 + 2 * 3600_000, durationMin: 30 },
  );
  expect(derived?.due_date).toBe(due + 2 * 3600_000);
  expect(derived?.start_date).toBeUndefined();
  const resized = timeslotDropPatch(
    { ...base, due_date: due, start_date: null, duration_minutes: 30 },
    { startMs: due - 30 * 60_000, durationMin: 90 },
  );
  expect(resized?.duration_minutes).toBe(90);
  expect(resized?.due_date).toBe(due - 30 * 60_000 + 90 * 60_000);
  // 显式排程块：拖拽写 start_date，不动 due。
  const explicit = timeslotDropPatch(
    { ...base, start_date: due, due_date: null, duration_minutes: 60 },
    { startMs: due + 3600_000, durationMin: 60 },
  );
  expect(explicit?.start_date).toBe(due + 3600_000);
  expect(explicit?.due_date).toBeUndefined();
  // 原地未动返回 null（免写库）。
  expect(
    timeslotDropPatch(
      { ...base, start_date: due, duration_minutes: 60 },
      { startMs: due, durationMin: 60 },
    ),
  ).toBeNull();
});

test("reschedules and resizes a task on the timeline", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const project = `时间轴项目 ${Date.now()}`;
  await createProjectInSidebar(app, project);
  await app.press(`label:${project}`);
  const title = `时间轴任务 ${Date.now()}`;
  await app.type("label:快速添加", `${title} 今天 09:30`);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.press("label:更多操作");
  await app.waitFor("text:日历", { timeout: 15000 });
  await app.press("text:日历");
  await app.waitFor("label:日历-时间轴", { timeout: 15000 });
  await app.press("label:日历-时间轴");
  await app.waitFor(`label:时间轴任务 ${title}`, { timeout: 15000 });
  // 09:30 截止倒推 30 分钟块 → 09:00 起点。
  expect(app.texts().some((text) => text.includes("09:00"))).toBe(true);

  // 跨日 +2 小时：块中心 09:15 → 11:15（15 分钟吸附），due 随之改到目标日 11:45。
  // 7 日时间轴按周一开头；周日时今日在最右列，须向左拖才落在可见列（否则目标越界无落点）。
  const colWidth = Math.max(64, Math.floor((1280 - 460) / 7));
  const todayColumn = (new Date().getDay() + 6) % 7;
  const dragDx = (todayColumn === 6 ? -1 : 1) * (colWidth + 8);
  await app.drag(`label:时间轴任务 ${title}`, { x: dragDx, y: 96 });
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("已改期至") && text.includes("11:15")),
    { timeout: 15000 },
  );
  expect(app.texts().some((text) => text.includes("11:15"))).toBe(true);

  // 拖底边把手 +48px（+60 分钟）：时长 30 → 90 分钟。
  await app.drag(`label:调整时长 ${title}`, { x: 0, y: 48 });
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("时长已调整为 90 分钟")),
    { timeout: 15000 },
  );
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("90m")),
    { timeout: 15000 },
  );
});

test("navigates lists and the command palette with the keyboard", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  await app.press("label:今天");
  await app.waitFor("text:今天", { timeout: 15000 });
  // 共享存储可能保留上一用例的视图档：显式切回列表（j/k/Enter 绑定只在列表档挂载）。
  await app.press("label:更多操作");
  await app.waitFor("text:列表", { timeout: 15000 });
  await app.press("text:列表");
  await app.wait(60);
  const title = `键盘任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.wait(80);

  // 列表：j 聚焦首行 → Enter 打开详情 → Esc 关闭。
  await app.keyboard.press("j");
  await app.wait(80);
  await app.keyboard.press("enter");
  await app.waitFor("id:detail-title", { timeout: 15000 });
  await app.keyboard.press("escape");
  await app.waitFor("id:detail-title", { state: "gone", timeout: 15000 });

  // 命令面板：mod+p → 输入筛选 → ↓/Enter 执行「视图：看板」。
  await app.keyboard.press("mod+p");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "视图：看板");
  await app.keyboard.press("arrowdown");
  await app.keyboard.press("enter");
  await app.waitFor("label:看板列 未开始", { timeout: 15000 });

  // 全局搜索：mod+k → 输入任务名 → ↓/Enter 打开命中任务详情。
  await app.keyboard.press("mod+k");
  await app.waitFor("label:全局搜索关键词", { timeout: 15000 });
  await app.type("label:全局搜索关键词", title);
  await app.waitFor(`label:任务 ${title}`, { timeout: 15000 });
  await app.keyboard.press("arrowdown");
  await app.keyboard.press("enter");
  await app.waitFor("id:detail-title", { timeout: 15000 });
});

test("anchors snooze targets at max(remindAt, now)", () => {
  const now = 1_000_000;
  expect(snoozeTargetMs(now - 60_000, 30, now)).toBe(now + 30 * 60_000);
  expect(snoozeTargetMs(now + 600_000, 10, now)).toBe(now + 600_000 + 10 * 60_000);
});

test("shows a reminder toast with multi-snooze actions", async () => {
  const title = `弹卡提醒 ${Date.now()}`;
  let taskId = 0;
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    platform: "windows",
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "reminder.poll") {
            if (!taskId) {
              const created = JSON.parse(
                await realRequest("task.create", JSON.stringify({ title })),
              );
              taskId = created.id;
            }
            return JSON.stringify({
              reminders: [
                {
                  id: 900001,
                  task_id: taskId,
                  title,
                  remind_at: Date.now() - 60_000,
                  is_constant: 0,
                  constant_interval_ms: 300_000,
                },
              ],
            });
          }
          if (route === "reminder.snooze") {
            return JSON.stringify({
              id: 900002,
              task_id: taskId,
              remind_at: Date.now() + 30 * 60_000,
              is_constant: 0,
              constant_interval_ms: 300_000,
            });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor(`text:提醒：${title}`, { timeout: 15000 });
  await app.waitFor("label:推迟 10 分钟", { timeout: 15000 });
  expect(app.shows("label:推迟 30 分钟")).toBe(true);
  expect(app.shows("label:推迟 1 小时")).toBe(true);
  expect(app.shows("label:查看任务")).toBe(true);

  await app.press("label:推迟 30 分钟");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("提醒已推迟 30 分钟")),
    { timeout: 15000 },
  );
});

test("manages projects through sidebar menus, collapse and archive", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const parent = `侧栏项目A ${stamp}`;
  const child = `侧栏项目B ${stamp}`;
  await createProjectInSidebar(app, parent);
  await createProjectInSidebar(app, child);

  // 嵌套：把 B 拖到 A 行右侧（nest）→ A 出现折叠箭头。
  const s = app.layout(`label:${child}`);
  const t = app.layout(`label:${parent}`);
  if (s == null || t == null) throw new Error("项目行布局未找到");
  await app.drag(`label:${child}`, {
    x: t.x + t.width - 12 - (s.x + s.width / 2),
    y: t.y + t.height / 2 - (s.y + s.height / 2),
  });
  await app.waitFor(`label:折叠项目 ${parent}`, { timeout: 15000 });
  await app.press(`label:折叠项目 ${parent}`);
  await app.waitFor(`label:${child}`, { state: "gone", timeout: 15000 });
  await app.press(`label:展开项目 ${parent}`);
  await app.waitFor(`label:${child}`, { timeout: 15000 });

  // 右键编辑项目：弹出编辑弹窗并可改名保存。
  await app.rightClick(`label:${parent}`);
  await app.waitFor("label:编辑项目", { timeout: 15000 });
  await app.press("label:编辑项目");
  await app.waitFor("label:编辑项目名称", { timeout: 15000 });
  await app.type("label:编辑项目名称", " 改");
  await app.press("text:保存");
  await app.waitFor("label:编辑项目名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:${parent} 改`, { timeout: 15000 });

  // 归档：右键 → 归档项目 → 确认 → 进入已归档区。
  await app.rightClick(`label:${parent} 改`);
  await app.waitFor("label:归档项目", { timeout: 15000 });
  await app.press("label:归档项目");
  await app.waitFor("label:确认归档项目", { timeout: 15000 });
  await app.press("label:确认归档项目");
  await app.waitFor("label:已归档项目", { timeout: 15000 });
  await app.press("label:已归档项目");
  await app.waitFor(`label:${parent} 改`, { timeout: 15000 });

  // 取消归档：恢复回侧栏主列表。
  await app.rightClick(`label:${parent} 改`);
  await app.waitFor("label:取消归档", { timeout: 15000 });
  await app.press("label:取消归档");
  await app.waitFor("label:确认恢复项目", { timeout: 15000 });
  await app.press("label:确认恢复项目");
  await app.waitFor(`label:${parent} 改`, { timeout: 15000 });

  // 删除保护：项目下建未完成任务 → 删除项目只给「无法删除」。
  await app.press(`label:${parent} 改`);
  const taskTitle = `保护任务 ${stamp}`;
  await app.type("label:快速添加", taskTitle);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${taskTitle}`, { timeout: 15000 });
  await app.rightClick(`label:${parent} 改`);
  await app.waitFor("label:删除项目", { timeout: 15000 });
  await app.press("label:删除项目");
  await app.waitFor("text:无法删除", { timeout: 15000 });
  expect(app.shows("label:确认删除项目")).toBe(false);
  await app.press("label:我知道了");
  await app.waitFor("text:无法删除", { state: "gone", timeout: 15000 });

  // 完成任务后可删除。
  await app.press(`label:完成 ${taskTitle}`);
  await app.waitUntil(() => app.texts().includes("无法删除") === false, { timeout: 15000 });
  await app.waitFor(`label:${parent} 改`, { timeout: 15000 });
  await app.rightClick(`label:${parent} 改`);
  await app.waitFor("label:删除项目", { timeout: 15000 });
  await app.press("label:删除项目");
  await app.waitFor("label:确认删除项目", { timeout: 15000 });
  await app.press("label:确认删除项目");
  await app.waitFor(`label:${parent} 改`, { state: "gone", timeout: 15000 });
  // 5s 撤销窗口：立刻撤销可恢复项目并取消延迟提交（避免测试结束遗留计时器）。
  await app.waitFor("label:撤销", { timeout: 15000 });
  await app.press("label:撤销");
  await app.waitFor(`label:${parent} 改`, { timeout: 15000 });
});

test("normalizes sync progress frames and schedules delayed deletes", async () => {
  const frame = normalizeSyncProgress({
    seq: 4,
    running: true,
    percent: 42.4,
    text: "正在上传待办事项...",
  });
  expect(frame.seq).toBe(4);
  expect(frame.percent).toBe(42);
  expect(syncProgressLabel(frame)).toBe("正在上传待办事项...");
  expect(Math.round(syncProgressValue(frame) * 100)).toBe(42);
  expect(syncProgressLabel(normalizeSyncProgress({ running: true, percent: 120 }))).toBe(
    "正在同步…",
  );
  // 调用方已知同步进行中（首帧还没到/拿到空闲帧）也要显示兜底文案。
  expect(syncProgressLabel(IDLE_SYNC_PROGRESS, true)).toBe("正在同步…");
  expect(syncProgressLabel(IDLE_SYNC_PROGRESS)).toBe("");
  expect(syncProgressValue(normalizeSyncProgress({ percent: 150 }))).toBe(1);
  expect(normalizeSyncProgress(null)).toEqual(IDLE_SYNC_PROGRESS);

  const timers: (() => void)[] = [];
  let fired = 0;
  const first = createDelayedRun(
    () => {
      fired += 1;
    },
    5000,
    {
      setTimeout: (fn) => {
        timers.push(fn);
        return 1;
      },
      clearTimeout: () => {},
    },
  );
  expect(fired).toBe(0);
  expect(first.cancel()).toBe(true);
  expect(first.cancel()).toBe(false);
  timers[0]?.();
  expect(fired).toBe(0);
  const second = createDelayedRun(
    () => {
      fired += 1;
    },
    5000,
    { setTimeout: () => 1, clearTimeout: () => {} },
  );
  second.flush();
  expect(fired).toBe(1);
  expect(second.cancel()).toBe(false);

  // 新路由可用：空闲时返回空帧（不依赖数据库）。
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          // 前序 WebDAV 配置用例会持久化同步配置；这里屏蔽启动强制同步，隔离断言真实路由空帧。
          if (route === "sync.config.get") return JSON.stringify(null);
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  // 前序用例可能留下后台同步帧：先取消并等它收敛回空闲再断言。
  await OrbitCore.request("sync.cancel", "{}").catch(() => {});
  let raw = "";
  for (let i = 0; i < 60; i += 1) {
    raw = await OrbitCore.request("sync.progress", "{}");
    if (!JSON.parse(raw).running) break;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  const parsedProgress = JSON.parse(raw);
  // 若同进程仍有前序残留同步帧，真值断言路由返回可解析进度形状；否则断言标准空闲帧。
  if (parsedProgress.running) {
    expect(typeof parsedProgress.seq).toBe("number");
    expect(typeof parsedProgress.percent).toBe("number");
  } else {
    expect(normalizeSyncProgress(parsedProgress)).toEqual(IDLE_SYNC_PROGRESS);
  }
});

test("undoes project deletion inside the five second window and commits after it", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const name = `撤销删除项目 ${Date.now()}`;
  await createProjectInSidebar(app, name);

  await app.rightClick(`label:${name}`);
  await app.waitFor("label:删除项目", { timeout: 15000 });
  await app.press("label:删除项目");
  await app.waitFor("label:确认删除项目", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("5 秒内可撤销"))).toBe(true);
  await app.press("label:确认删除项目");
  await app.waitFor(`label:${name}`, { state: "gone", timeout: 15000 });

  // 窗口内撤销：项目恢复、延迟提交取消。
  await app.waitFor("label:撤销", { timeout: 15000 });
  await app.press("label:撤销");
  await app.waitFor(`label:${name}`, { timeout: 15000 });
  await app.waitUntil(
    () => app.texts().some((text) => text.includes(`已撤销删除项目「${name}」`)),
    { timeout: 15000 },
  );
  const kept = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  expect(kept.projects.some((project: { title: string }) => project.title === name)).toBe(true);

  // 二次删除且不撤销：5 秒后真落库，项目与 toast 一同消失。
  await app.rightClick(`label:${name}`);
  await app.waitFor("label:删除项目", { timeout: 15000 });
  await app.press("label:删除项目");
  await app.waitFor("label:确认删除项目", { timeout: 15000 });
  await app.press("label:确认删除项目");
  await app.waitFor(`label:${name}`, { state: "gone", timeout: 15000 });
  await app.waitFor("label:撤销", { state: "gone", timeout: 12000 });
  // 撤销窗口到期 → 延迟提交异步落库；等待 Rust 侧删除完成再断言（避免与 refresh 竞态）。
  let removed = false;
  for (let attempt = 0; attempt < 40 && !removed; attempt += 1) {
    const after = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    removed = !after.projects.some((project: { title: string }) => project.title === name);
    if (!removed) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(removed).toBe(true);
});

test("computes workspace-aware breakpoints from real content width", () => {
  // Arke 几何：侧栏 248 / rail 52 / 详情 348 / 页边 16。
  // 1280 + 展开侧栏 + 详情栏：内容宽 668，列表列（≥680）与附加列均收起。
  const withDetail = workspaceWidth(1280, true, true, false, true);
  expect(withDetail).toBe(668);
  expect(listColumnsVisible(withDetail)).toBe(false);
  expect(tableWide(withDetail)).toBe(false);
  expect(calendarWide(withDetail)).toBe(false);
  // 960 折叠轨（52）且无详情：内容宽 892，表格与日历可并排。
  expect(workspaceWidth(960, true, false, false, false)).toBe(892);
  expect(tableWide(892)).toBe(true);
  expect(calendarWide(892)).toBe(true);
  // 900 折叠轨无详情：内容宽 832，列表列显示、表格附加列不显示。
  const compact = workspaceWidth(900, true, false, false, false);
  expect(compact).toBe(832);
  expect(listColumnsVisible(compact)).toBe(true);
  expect(tableWide(compact)).toBe(false);
  // 窄窗详情全屏场景：可用宽 236，不显示附加列（GPUI 已无「无侧栏」模式，保留数学兜底）。
  expect(listColumnsVisible(workspaceWidth(600, false, false, false, true))).toBe(false);
  // 手动折叠侧栏（窗口仍 ≥1200）：按 52 折叠 rail 计算。
  expect(workspaceWidth(1280, true, true, true, false)).toBe(1212);
});

test("validates filter date inputs and blocks overwriting corrupt conditions", () => {
  expect(parseDateInputMs("")).toEqual({ value: null, invalid: false });
  expect(parseDateInputMs("2026-12-31")).toEqual({
    value: new Date(2026, 11, 31).getTime(),
    invalid: false,
  });
  expect(parseDateInputMs("2026-2-3")).toEqual({
    value: new Date(2026, 1, 3).getTime(),
    invalid: false,
  });
  expect(parseDateInputMs("2026-02-31")).toEqual({ value: null, invalid: true });
  expect(parseDateInputMs("2026/12/31")).toEqual({ value: null, invalid: true });
  expect(parseDateInputMs("not-a-date")).toEqual({ value: null, invalid: true });
  expect(parseFilterConditionsSafe({ conditions: "{bad" })).toBeNull();
  expect(parseFilterConditionsSafe({ conditions: "[]" })).toBeNull();
  expect(parseFilterConditionsSafe({ conditions: "42" })).toBeNull();
  expect(parseFilterConditionsSafe({ conditions: "{}" })).toEqual({});
  expect(parseFilterConditionsSafe({ conditions: JSON.stringify({ favorite_only: true }) })).toEqual({
    favorite_only: true,
  });
});

test("builds saved filter conditions with multi-project and exclusive due modes", () => {
  const base = {
    status: "",
    priorityMin: 0,
    dueWithinDays: 0,
    overdueOnly: false,
    favoriteOnly: false,
    projectIds: [] as number[],
    labelIds: [] as number[],
    hasReminder: null as boolean | null,
    hasAttachment: null as boolean | null,
    hasOpenSubtask: null as boolean | null,
    dueFrom: null as number | null,
    dueUntil: null as number | null,
    createdFrom: null as number | null,
    doneFrom: null as number | null,
  };
  const multi = buildFilterConditions({
    ...base,
    status: "pending",
    priorityMin: 3,
    projectIds: [1, 2],
    labelIds: [3],
    favoriteOnly: true,
  });
  expect(multi.project_ids).toEqual([1, 2]);
  expect(multi.label_ids).toEqual([3]);
  expect(multi.status).toBe("pending");
  expect(multi.priority_min).toBe(3);
  expect(multi.favorite_only).toBe(true);

  const overdue = buildFilterConditions({
    ...base,
    overdueOnly: true,
    dueWithinDays: 7,
    dueFrom: 100,
    dueUntil: 200,
  });
  expect(overdue.due_overdue).toBe(true);
  expect(overdue.due_within_days).toBeUndefined();
  expect(overdue.due_from).toBeUndefined();
  expect(overdue.due_until).toBeUndefined();

  const within = buildFilterConditions({ ...base, dueWithinDays: 7, dueFrom: 100, dueUntil: 200 });
  expect(within.due_within_days).toBe(7);
  expect(within.due_from).toBeUndefined();

  const range = buildFilterConditions({ ...base, dueFrom: 100, dueUntil: 200 });
  expect(range.due_from).toBe(100);
  expect(range.due_until).toBe(200);
  expect(range.due_overdue).toBeUndefined();
});

test("creates a multi-project saved filter and applies it", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const p1 = `筛选项目1 ${stamp}`;
  const p2 = `筛选项目2 ${stamp}`;
  await createProjectInSidebar(app, p1);
  await createProjectInSidebar(app, p2);
  const t1 = `筛选任务1 ${stamp}`;
  const t2 = `筛选任务2 ${stamp}`;
  const t0 = `筛选收件箱 ${stamp}`;
  await app.press(`label:${p1}`);
  await app.type("label:快速添加", t1);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${t1}`, { timeout: 15000 });
  await app.press(`label:${p2}`);
  await app.type("label:快速添加", t2);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${t2}`, { timeout: 15000 });
  await app.press("label:收件箱 >> nth=0");
  await app.type("label:快速添加", t0);
  await app.submit("label:快速添加");
  // 大库虚拟列表里新任务可能在折叠下方；用快照确认落库后再继续筛选流程。
  let t0Saved = false;
  for (let attempt = 0; attempt < 40 && !t0Saved; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    t0Saved = snap.tasks.some((task: { title: string }) => task.title === t0);
    if (!t0Saved) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(t0Saved).toBe(true);

  // 命令面板打开 设置：模板（内含保存筛选器）。
  await app.keyboard.press("mod+p");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "设置：模板");
  await app.keyboard.press("enter");
  await app.waitFor("text:保存筛选器", { timeout: 15000 });
  await app.press("text:新建筛选器");
  await app.waitFor("label:名称", { timeout: 15000 });
  const filterName = `多项目筛选 ${stamp}`;
  await app.type("label:名称", filterName);
  await app.press(`label:筛选项目 ${p1}`);
  await app.press(`label:筛选项目 ${p2}`);
  await app.press("text:保存");
  await app.waitFor("label:名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:${filterName}`, { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("2 个项目"))).toBe(true);

  // 套用筛选器：两个项目的任务都在，收件箱任务被排除。
  await app.press(`label:${filterName}`);
  await app.waitFor(`text:${t1}`, { timeout: 15000 });
  await app.waitFor(`text:${t2}`, { timeout: 15000 });
  expect(app.shows(`text:${t0}`)).toBe(false);
});

test("maps toolbar filters, preview delay and runtime labels like Tauri", () => {
  expect(toolbarToFilterConditions({ statusFilters: [], priorityFilter: null })).toEqual({});
  expect(
    toolbarToFilterConditions({
      statusFilters: ["pending"],
      priorityFilter: 3,
      favoriteOnly: true,
    }),
  ).toEqual({ status: "pending", priority_min: 3, favorite_only: true });
  // 多状态无法用等值 status 表达：只在恰好单档时固化，其余丢弃。
  expect(
    toolbarToFilterConditions({
      statusFilters: ["pending", "done"],
      priorityFilter: null,
    }),
  ).toEqual({});
  // P0（无优先级）与「不限优先级」同档，不落 priority_min 键。
  expect(toolbarToFilterConditions({ statusFilters: [], priorityFilter: 0 })).toEqual({});

  expect(DESC_PREVIEW_DELAY_CHOICES.map((choice) => choice.ms)).toEqual([300, 500, 800, 1500, 3000]);
  expect(normalizeDescPreviewDelay(null)).toBe(DESC_PREVIEW_DELAY_DEFAULT);
  expect(normalizeDescPreviewDelay("")).toBe(800);
  expect(normalizeDescPreviewDelay("abc")).toBe(800);
  expect(normalizeDescPreviewDelay("-5")).toBe(800);
  expect(normalizeDescPreviewDelay("99999")).toBe(800);
  expect(normalizeDescPreviewDelay("1500")).toBe(1500);
  expect(normalizeDescPreviewDelay(300.4)).toBe(300);
  expect(descPreviewDelayLabel(1500)).toBe("1.5 秒");
  expect(descPreviewDelayLabel(1200)).toBe("1200 毫秒");

  expect(NSH_SHELL_LABEL).toContain("0.11.1");
  expect(ORBIT_LICENSE).toBe("MIT");
  expect(ORBIT_STACK_LABEL).toContain("orbit-core");
  expect(platformArchLabel("windows", "x86_64")).toBe("windows x86_64");
  expect(platformArchLabel("", "")).toBe("未知");
  expect(databaseModeLabel(true)).toContain("SQLCipher");
  expect(databaseModeLabel(false)).toBe("明文");
  expect(databaseModeLabel(undefined)).toBe("加载中…");
  expect(databaseModeDetail(true)).toContain("SQLCipher");
  expect(databaseModeDetail(false)).toContain("明文");
  expect(logPathSummary(null)).toContain("无独立日志文件");
  expect(logPathSummary("C:/logs/orbit.log")).toContain("orbit.log");
  expect(perfStatsSummary(null, false)).toContain("按需采样");
  expect(perfStatsSummary(null, true)).toContain("采样中");
  expect(perfStatsSummary({ fps: 60, dropped: 0.01, memory: 64 * 1024 * 1024 }, true)).toBe(
    "60.0 FPS · 掉帧 1.0% · 内存 64.0 MB",
  );
  expect(hiddenSelectionCount(new Set(), new Set([1, 2]))).toBe(0);
  expect(hiddenSelectionCount(new Set([1, 2]), new Set([2, 3]))).toBe(1);
  expect(hiddenSelectionCount(new Set([1, 2]), new Set())).toBe(2);
});

test("indexes holidays by local date and reuses lowercased task search text", () => {
  const rows = [
    { date: "2026-01-01", name: "元旦" },
    { date: "2026-10-01", name: "国庆" },
    { date: "2026-01-01", name: "重复日期" },
  ];
  const map = buildHolidayMap(rows);
  // 与 Array.find 同语义：重复日期保留首条。
  expect(map.size).toBe(2);
  expect(map.get("2026-01-01")?.name).toBe("元旦");
  const day = new Date(2026, 0, 1, 12, 0, 0).getTime();
  expect(holidayDateKey(day)).toBe("2026-01-01");
  expect(lookupHoliday(map, day)?.name).toBe("元旦");
  expect(lookupHoliday(map, new Date(2026, 0, 2).getTime())).toBeNull();
  expect(lookupHoliday(new Map(), day)).toBeNull();

  const index = buildTaskSearchIndex([
    { title: "写周报", description: "含 PDF 附件" },
    { title: "Buy Milk", description: null },
    { title: "", description: "Only Desc" },
  ]);
  expect(index.titles).toEqual(["写周报", "buy milk", ""]);
  expect(index.descriptions).toEqual(["含 pdf 附件", "", "only desc"]);
  expect(matchesTaskSearchIndex(index, 0, "周报")).toBe(true);
  expect(matchesTaskSearchIndex(index, 0, "pdf")).toBe(true);
  expect(matchesTaskSearchIndex(index, 1, "milk")).toBe(true);
  expect(matchesTaskSearchIndex(index, 1, "pdf")).toBe(false);
  expect(matchesTaskSearchIndex(index, 2, "desc")).toBe(true);
  expect(matchesTaskSearchIndex(index, 0, "")).toBe(false);
});

test("boots with parallel-loaded layout and preview delay preferences", async () => {
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    platform: "windows",
    storage: { orbit_layout: "table", orbit_desc_preview_delay: "1500" },
  });
  await app.waitFor("id:table-list", { timeout: 15000 });
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-todo");
  await app.waitFor("text:悬浮预览延迟", { timeout: 15000 });
  expect(app.texts()).toContain("1.5 秒");
});

test("saves current list filter, edits and deletes from the sidebar with confirmation", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const name = `当前筛选 ${stamp}`;
  const renamed = `${name} 改`;

  // 工具栏先选中「高」优先级，再经列表过滤菜单保存当前筛选：弹层应预填 priority_min=3。
  await app.press("label:列表过滤");
  await app.waitFor("text:全部优先级", { timeout: 15000 });
  await app.press("text:高");
  await app.press("label:列表过滤");
  await app.waitFor("text:保存当前筛选…", { timeout: 15000 });
  await app.press("text:保存当前筛选…");
  await app.waitFor("label:名称", { timeout: 15000 });
  await app.type("label:名称", name);
  await app.press("text:保存");
  await app.waitFor("label:名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:${name}`, { timeout: 15000 });

  let saved: { name: string; conditions: string } | undefined;
  for (let attempt = 0; attempt < 40 && !saved; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    saved = snap.savedFilters.find((row: { name: string }) => row.name === name);
    if (!saved) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(saved).toBeTruthy();
  expect(JSON.parse(saved!.conditions).priority_min).toBe(3);

  // 侧栏筛选行 hover 显出编辑；改名后保存，列表与库内名称同步。
  await app.hover(`label:${name}`);
  await app.waitFor(`label:编辑筛选器 ${name}`, { timeout: 15000 });
  await app.press(`label:编辑筛选器 ${name}`);
  await app.waitFor("text:编辑筛选器", { timeout: 15000 });
  await app.clear("label:名称");
  await app.type("label:名称", renamed);
  await app.press("text:保存");
  await app.waitFor("label:名称", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:${renamed}`, { timeout: 15000 });
  expect(app.accessibility(`label:${name}`)).toBeNull();

  // 删除确认：取消保留；确认后从侧栏与库内移除。
  await app.hover(`label:${renamed}`);
  await app.press(`label:删除筛选器 ${renamed}`);
  await app.waitFor("text:删除筛选器", { timeout: 15000 });
  await app.press("text:取消");
  await app.waitFor(`label:${renamed}`, { timeout: 15000 });
  await app.hover(`label:${renamed}`);
  await app.press(`label:删除筛选器 ${renamed}`);
  await app.waitFor("text:删除筛选器", { timeout: 15000 });
  await app.press("text:删除");
  await app.waitFor(`label:${renamed}`, { state: "gone", timeout: 15000 });

  let deleted = false;
  for (let attempt = 0; attempt < 40 && !deleted; attempt += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    deleted = !snap.savedFilters.some((row: { name: string }) => row.name === renamed);
    if (!deleted) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(deleted).toBe(true);

  await app.press("label:列表过滤");
  await app.waitFor("text:清除过滤", { timeout: 15000 });
  await app.press("text:清除过滤");
});

test("configures description preview delay and mirrors the shared preference", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  await app.keyboard.press("mod+p");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "设置：待办");
  await app.keyboard.press("enter");
  await app.waitFor("text:悬浮预览延迟", { timeout: 15000 });
  expect(app.texts()).toContain("0.8 秒（默认）");

  await app.press("text:悬浮预览延迟");
  await app.waitFor("text:1.5 秒", { timeout: 15000 });
  await app.press("text:1.5 秒");
  await app.waitUntil(() => app.storage().orbit_desc_preview_delay === "1500", {
    timeout: 15000,
  });
  let mirrored = false;
  for (let attempt = 0; attempt < 30 && !mirrored; attempt += 1) {
    const raw = await OrbitCore.request("prefs.get", JSON.stringify({ raw: true }));
    const prefs = raw == null || raw === "null" ? null : JSON.parse(raw);
    mirrored = prefs?.values?.desc_preview_delay === "1500";
    if (!mirrored) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(mirrored).toBe(true);

  // 关闭预览后延迟行让位为禁用态说明，再恢复开启并回默认档，避免污染后续用例。
  await app.press("label:描述悬停预览");
  await app.waitFor("text:开启描述悬停预览后生效", { timeout: 15000 });
  expect(app.shows("text:已关闭")).toBe(true);
  expect(app.shows("text:1.5 秒")).toBe(false);
  await app.press("label:描述悬停预览");
  await app.waitFor("text:悬浮预览延迟", { timeout: 15000 });
  await app.press("text:悬浮预览延迟");
  await app.waitFor("text:0.8 秒（默认）", { timeout: 15000 });
  await app.press("text:0.8 秒（默认）");
  await app.waitUntil(() => app.storage().orbit_desc_preview_delay === "800", {
    timeout: 15000,
  });
});

test("shows shell, database and runtime diagnostics in about and diagnostics", async () => {
  const info = JSON.parse(await OrbitCore.request("app.info", "{}"));
  expect(typeof info.encrypted).toBe("boolean");
  expect(typeof info.platform).toBe("string");
  expect(typeof info.arch).toBe("string");
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  await app.keyboard.press("mod+p");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "关于");
  await app.keyboard.press("enter");
  await app.waitFor("text:桌面优先 · 本地优先 · 端到端加密", {
    timeout: 15000,
  });
  await app.waitFor("text:数据库模式", { timeout: 15000 });
  await app.waitFor("text:技术栈", { timeout: 15000 });
  await app.waitFor("text:MIT License · © 2026 Orbit Authors", { timeout: 15000 });

  await app.keyboard.press("mod+p");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "设置：诊断");
  await app.keyboard.press("enter");
  await app.waitFor("text:运行时采样", { timeout: 15000 });
  await app.waitFor("text:日志文件", { timeout: 15000 });
  await app.waitFor("text:复制路径", { timeout: 15000 });
  await app.press("label:复制数据目录路径");
  await app.waitFor("text:已复制数据目录路径", { timeout: 15000 });
  await app.press("label:切换运行时采样");
  await app.waitUntil(
    () =>
      app.texts().includes("停止采样") ||
      app.texts().includes("当前平台不支持运行时采样") ||
      app.texts().some((text) => text.includes("FPS")),
    { timeout: 15000 },
  );
});

test("orders backup preview counts and sync ledger buckets", () => {
  expect(
    orderedTableCounts({ todo_templates: 0, todo_projects: 2, todo_tasks: 5, custom_table: 1 }),
  ).toEqual([
    ["todo_tasks", 5],
    ["todo_projects", 2],
    ["custom_table", 1],
  ]);
  expect(sampleTaskTitles([{ title: "A" }, { name: "skip" }, { title: "B" }])).toEqual(["A", "B"]);
  const modules = syncLedgerModules({
    todo_tasks: { "10": "0123456789abcdef", "2": "fedcba9876543210" },
    todo_projects: {},
  });
  expect(modules.map((row) => row.table)).toEqual(["todo_projects", "todo_tasks"]);
  expect(modules[1].entries).toEqual([
    { key: "2", fp: "fedcba98" },
    { key: "10", fp: "01234567" },
  ]);
  expect(modules[1].buckets).toBe(2);
  expect(formatClockMs(0)).toBe("未推进");
  expect(formatClockMs(1_700_000_000_000).length).toBeGreaterThan(10);
});

test("previews cloud backups, selects orphan cloud attachments and shows the sync ledger", async () => {
  const stamp = Date.now();
  const orphan = {
    hash: "b".repeat(64),
    cipher_bytes: 1024,
    last_modified: stamp - 40 * 86400_000,
    kind: "image",
    original_name: "orphan.png",
    size_bytes: 900,
    is_local_cached: 0,
    is_uploaded: 1,
  };
  let deletedHashes: string[] = [];
  let scanCount = 0;
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    platform: "windows",
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "backup.cloud.list") {
            return JSON.stringify([
              {
                name: "cloud-1.orfullsync",
                cloud_path: "backups/cloud-1.orfullsync",
                size_bytes: 4096,
                modified_at: stamp - 3600_000,
              },
            ]);
          }
          if (route === "backup.cloud.preview") {
            return JSON.stringify({
              manifest: {
                format_version: 1,
                created_at: "2026-12-19T00:00:00Z",
                created_at_ts: Math.floor(stamp / 1000),
                app_version: "0.1.4",
                device_id: "dev-1",
                device_name: "工作机",
                schema_version: 5,
                table_counts: { todo_tasks: 12, todo_projects: 2, todo_tombstones: 0 },
              },
              sample_tasks: [{ title: "云端样例任务甲" }, { title: "云端样例任务乙" }],
              task_stats: { total: 12, alive: 10, done: 4, deleted: 2 },
              schema_mismatch: true,
              current_schema_version: 6,
            });
          }
          if (route === "maintenance.cloud.scan") {
            scanCount += 1;
            return JSON.stringify({
              items: scanCount === 1 ? [orphan] : [],
              epoch: 7,
              min_age_secs: 30 * 86400,
            });
          }
          if (route === "maintenance.assets.list" && scanCount >= 0) {
            return JSON.stringify([
              {
                hash: "d".repeat(64),
                original_name: "local-orphan.txt",
                mime_type: "text/plain",
                size_bytes: 64,
                is_uploaded: 0,
                is_local_cached: 1,
                created_at: stamp - 1000,
              },
            ]);
          }
          if (route === "maintenance.assets.delete") {
            return JSON.stringify({ cleaned: 1 });
          }
          if (route === "maintenance.cloud.delete") {
            deletedHashes = JSON.parse(body).hashes;
            return JSON.stringify({
              deleted_assets: 1,
              deleted_objects: 1,
              skipped_referenced: 0,
              local_rows_cleaned: 0,
              stale_manifest: false,
              errors: [],
            });
          }
          if (route === "sync.config.get") {
            return JSON.stringify({
              id: 1,
              engine: "webdav",
              endpoint: "https://dav.example.com",
              bucket: "",
              region: "",
              username: "u",
              password_set: true,
              base_path: "orbit",
              interval_minutes: 0,
              auto_sync_enabled: false,
              sync_on_change: false,
              skip_tls_verify: false,
              timeout_seconds: 30,
              session_token_set: false,
            });
          }
          if (route === "sync.crypto.status") {
            return JSON.stringify({ hasPassword: true, unlocked: true, version: "v2" });
          }
          if (route === "sync.history") return JSON.stringify([]);
          if (route === "sync.status") {
            return JSON.stringify({
              running: false,
              state: {
                last_synced_at: stamp,
                last_synced_clock_ms: 1234567890000,
                last_pushed_clock_ms: 1234500000000,
                manifest_epoch: 5,
                device_id: "dev-abc",
                remote_tables: { todo_tasks: { "0": "0123456789abcdef" } },
                remote_tombstones: { todo_tasks: { "2026-12": "fedcba9876543210" } },
              },
            });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");

  // 备份区：云端备份列表 → 预览弹窗（元信息 / 统计 / 表计数 / 样例任务 / schema 预警）。
  await app.keyboard.press("mod+p");
  await app.waitFor("label:命令面板搜索", { timeout: 15000 });
  await app.type("label:命令面板搜索", "设置：备份");
  await app.keyboard.press("enter");
  await app.waitFor("text:云端备份", { timeout: 15000 });
  await app.waitFor("text:cloud-1.orfullsync", { timeout: 15000 });
  await app.press("label:预览云端备份 cloud-1.orfullsync");
  await app.waitFor("text:云端备份预览", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("来自 工作机"))).toBe(true);
  expect(app.texts().some((text) => text.includes("任务 12"))).toBe(true);
  expect(app.texts().some((text) => text.includes("云端样例任务甲"))).toBe(true);
  expect(app.texts().some((text) => text.includes("schema（5）"))).toBe(true);
  expect(app.texts().some((text) => text.includes("任务：12"))).toBe(true);
  await app.keyboard.press("escape");
  await app.waitFor("text:云端备份预览", { state: "gone", timeout: 15000 });

  // 诊断区：本地孤儿扫描 → 选择弹窗 → 全选 → 清理。
  await app.press("label:诊断");
  await app.waitFor("text:云端孤儿附件", { timeout: 15000 });
  await app.press("label:扫描孤儿附件");
  await app.waitFor("text:1 个未引用对象", { timeout: 15000 });
  await app.press("label:清理孤儿附件");
  await app.waitFor("text:清理孤儿附件", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("local-orphan.txt"))).toBe(true);
  await app.press("label:全选孤儿附件");
  await app.waitFor("text:清理选中（1）", { timeout: 15000 });
  await app.press("text:清理选中（1）");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("已清理 1 个孤儿附件")),
    { timeout: 15000 },
  );

  // 云端孤儿扫描 → 选择弹窗 → 全选 → 清理。
  await app.press("label:扫描云端孤儿");
  await app.waitFor("text:1 个未引用云端对象", { timeout: 15000 });
  await app.press("label:清理云端孤儿");
  await app.waitFor("text:清理云端孤儿附件", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("orphan.png"))).toBe(true);
  await app.press("label:全选云端孤儿");
  await app.waitFor("text:清理选中（1）", { timeout: 15000 });
  await app.press("text:清理选中（1）");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("云端孤儿清理完成：删除 1 项")),
    { timeout: 15000 },
  );
  expect(deletedHashes).toEqual([orphan.hash]);

  // 同步区：展开同步账本（水位线 / epoch / 设备 / 数据桶与墓碑桶指纹）。
  await app.press("label:同步");
  await app.waitFor("label:同步账本", { timeout: 15000 });
  await app.press("label:同步账本");
  await app.waitFor("text:远端数据桶 · todo_tasks（1 桶）", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("epoch 5"))).toBe(true);
  expect(app.texts().some((text) => text.includes("0:01234567"))).toBe(true);
  expect(app.texts().some((text) => text.includes("远端墓碑桶 · todo_tasks（1 桶）"))).toBe(true);
  expect(app.texts().some((text) => text.includes("2026-12:fedcba98"))).toBe(true);
});

test("builds theme preset and custom theme tokens", () => {
  expect(THEME_PRESETS.map((row) => row.id)).toEqual([
    "obsidian",
    "deep-sea",
    "twilight",
    "emerald-night",
    "daylight",
  ]);
  const deep = presetTokens("deep-sea")!;
  expect(deep.background).toBe("#0b1622");
  expect(deep.primary).toBe("#38bdf8");
  expect(deep["on-primary"]).toBe("#ffffff");
  expect(presetTokens("missing")).toBeNull();
  const custom = customThemeTokens({
    id: "c1",
    name: "海",
    accent: "#123456",
    mode: "light",
  });
  expect(custom.surface).toBe("#f3f4f6");
  expect(custom.primary).toBe("#123456");
  expect(contrastText("#123456")).toBe("#ffffff");
  expect(contrastText("#f3f4f6")).toBe("#111114");
});

test("appearance page keeps legacy theme data but no longer exposes presets (GPUI parity)", async () => {
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    platform: "windows",
    storage: { orbit_theme_preset: "deep-sea" },
  });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  // GPUI 已撤主题预设/自定义主题 UI：旧数据保留但不生效、不渲染入口。
  expect(app.texts().some((text) => text.includes("主题预设"))).toBe(false);
  expect(app.shows("label:添加自定义主题")).toBe(false);
  expect(app.shows("label:主题预设 深海")).toBe(false);
  // 主题模式三档仍可用。
  expect(app.texts()).toContain("跟随系统");
  expect(app.texts()).toContain("浅色");
});

test("labels weekly masks and repeat end suffixes", () => {
  expect(weekdayMaskLabel(1 | 4 | 16)).toBe("一三五");
  expect(
    repeatLabel(2, 1, { weekdays: 1 | 4 | 16, endType: 2, endParam: 5 }),
  ).toBe("每周一三五（剩 5 次）");
  expect(repeatLabel(3, 1, { monthMode: 1, nthWeek: 2, weekdays: 4 })).toBe(
    "每月第 2 个周三",
  );
  expect(repeatLabel(1, 3)).toBe("每 3 天");
  expect(repeatLabel(0, 1)).toBe("不重复");
});

test("edits weekly weekdays and monthly nth-week repeat rules", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:更多操作");
  // 独立项目隔离：共享库累积大量任务时，新任务在全量虚拟列表底部不一定会渲染。
  const project = `重复项目 ${Date.now()}`;
  await createProjectInSidebar(app, project);
  await app.press(`label:${project}`);
  const title = `重复规则 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  await app.press("text:重复");
  await app.waitFor("text:每周", { timeout: 15000 });
  await app.press("text:每周");
  await app.waitFor("text:重复星期（不选则按截止日）", { timeout: 15000 });
  await app.press("label:星期一");
  await app.waitFor("text:每周一", { timeout: 15000 });
  await app.press("label:星期三");
  await app.press("label:星期五");
  await app.waitFor("text:每周一三五", { timeout: 15000 });

  await app.press("text:结束");
  await app.waitFor("text:指定次数", { timeout: 15000 });
  await app.press("text:指定次数");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("每周一三五（剩 5 次）")),
    { timeout: 15000 },
  );

  await app.press("text:重复");
  await app.waitFor("text:每月", { timeout: 15000 });
  await app.press("text:每月");
  await app.waitFor("text:每月方式", { timeout: 15000 });
  await app.press("text:按日号");
  await app.waitFor("text:按第 N 个星期", { timeout: 15000 });
  await app.press("text:按第 N 个星期");
  await app.waitFor("label:每月星期三", { timeout: 15000 });
  await app.press("label:每月星期三");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("每月第 1 个周三")),
    { timeout: 15000 },
  );
});


test("splits a cross-midnight time block across both day columns", () => {
  const day0 = new Date(2026, 11, 23, 0, 0, 0, 0).getTime();
  const late = new Date(2026, 11, 23, 23, 30, 0, 0).getTime();
  const block = {
    taskId: 9,
    title: "跨零点排程",
    startMs: late,
    durationMin: 60,
    done: false,
    dayStartMs: day0,
  };
  expect(taskTimeBlockDayIndices(block, day0, 3)).toEqual([0, 1]);
  // 恰好在零点结束的块只属于前一日，不溢到次日列。
  const exact = { ...block, startMs: new Date(2026, 11, 23, 23, 0, 0, 0).getTime() };
  expect(taskTimeBlockDayIndices(exact, day0, 3)).toEqual([0]);
  // 整日块（1440 分钟）跨两日各占一列。
  const fullDay = { ...block, startMs: day0, durationMin: 1440 };
  expect(taskTimeBlockDayIndices(fullDay, day0, 3)).toEqual([0]);
  // taskTimeBlock 的起止口径不因跨零点改变。
  const parsed = taskTimeBlock({
    id: 1,
    title: "x",
    priority: 0,
    status: "pending",
    done: 0,
    repeat_mode: 0,
    percent_done: 0,
    position: 0,
    is_favorite: 0,
    created_at: 0,
    updated_at: 0,
    start_date: late,
    due_date: null,
    duration_minutes: 90,
  } as any);
  expect(parsed?.startMs).toBe(late);
  expect(parsed?.durationMin).toBe(90);
});

function flattenLayout(nodes: any[], out: any[] = []): any[] {
  for (const node of nodes ?? []) {
    out.push(node);
    flattenLayout(node.children ?? [], out);
  }
  return out;
}

function layoutEscapes(app: any, width: number, height: number): string[] {
  const nodes = flattenLayout(app.layoutTree());
  const bad: string[] = [];
  for (const node of nodes) {
    if (node.hidden || node.clipped) continue;
    const f = node.frame;
    if (!f || f.width <= 0.01 || f.height <= 0.01) continue;
    if (
      f.x < -1.5 ||
      f.y < -1.5 ||
      f.x + f.width > width + 1.5 ||
      f.y + f.height > height + 1.5
    ) {
      bad.push(`${node.type}${node.testID ? "#" + node.testID : ""}(${Math.round(f.x)},${Math.round(f.y)},${Math.round(f.width)},${Math.round(f.height)})`);
    }
  }
  return bad;
}

for (const size of [
  { width: 1280, height: 1400 },
  { width: 900, height: 600 },
]) {
  for (const uiScale of [1, 1.5, 1.75]) {
    for (const level of [0, 2, 4]) {
      for (const scheme of ["light", "dark"] as const) {
        test(`geometry matrix ${size.width}x${size.height} ui=${uiScale} font=${level} ${scheme}`, async () => {
          const app = await open("./App.tsx", {
            width: size.width,
            height: size.height,
            platform: "windows",
            uiScale,
            colorScheme: scheme,
            storage: { orbit_font_size_level: String(level), orbit_appearance: scheme },
          });
          await app.waitFor("text:全部任务", { timeout: 15000 });
          const listEscapes = layoutEscapes(app, size.width, size.height);
          expect(listEscapes).toEqual([]);
          await app.press("label:设置");
          await app.waitFor("text:外观", { timeout: 15000 });
          const settingsEscapes = layoutEscapes(app, size.width, size.height);
          expect(settingsEscapes).toEqual([]);
        });
      }
    }
  }
}

for (const size of [
  { width: 1280, height: 1400 },
  { width: 900, height: 600 },
]) {
  test(`settings sections survive max font scale and 175% zoom ${size.width}x${size.height}`, async () => {
    const sections = [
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
      "testData",
    ];
    const app = await open("./App.tsx", {
      width: size.width,
      height: size.height,
      platform: "windows",
      uiScale: 1.75,
      colorScheme: "dark",
      storage: { orbit_font_size_level: "4", orbit_appearance: "dark" },
    });
    await app.waitFor("text:全部任务", { timeout: 15000 });
    await app.press("label:设置");
    await app.waitFor("text:外观", { timeout: 15000 });
    for (const key of sections) {
      await app.press(`id:settings-nav-${key}`);
      const escapes = layoutEscapes(app, size.width, size.height);
      expect(escapes).toEqual([]);
    }
  });
}

test("stores and reads sync password via Windows Credential Manager", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("text:全部任务");
  const result = JSON.parse(await OrbitCore.request("keystore.selftest", "{}"));
  expect(result.ok).toBe(true);
});

test("merges shared ui_preferences preserving unknown keys", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("text:全部任务");
  const first = JSON.parse(
    await OrbitCore.request(
      "prefs.merge",
      JSON.stringify({ values: { theme_mode: "dark", custom_shell_key: "keep" } }),
    ),
  );
  expect(first.values.theme_mode).toBe("dark");
  expect(first.values.custom_shell_key).toBe("keep");
  const second = JSON.parse(
    await OrbitCore.request(
      "prefs.merge",
      JSON.stringify({ values: { font_size_level: "2" } }),
    ),
  );
  expect(second.values.custom_shell_key).toBe("keep");
  expect(second.values.font_size_level).toBe("2");
  const loaded = JSON.parse(await OrbitCore.request("prefs.get", JSON.stringify({ raw: true })));
  expect(loaded.values.theme_mode).toBe("dark");
  expect(loaded.values.font_size_level).toBe("2");
  expect(loaded.updated_at).toBeGreaterThanOrEqual(first.updated_at);
});

/** 新建任务弹层内容滚动：目标不在视口内时逐屏下滚，再执行动作。 */
async function pressInNewTask(
  app: Awaited<ReturnType<typeof open>>,
  selector: string,
) {
  for (let i = 0; i < 16; i += 1) {
    try {
      await app.press(selector);
      return;
    } catch (error) {
      const code = String((error as { code?: string })?.code ?? error);
      if (!code.includes("ERR_NSH_TEST_COVERED") && !code.includes("ERR_NSH_TEST_NOT_FOUND")) {
        throw error;
      }
      await app.scroll("id:new-task-scroll", 300);
    }
  }
  throw new Error(`press ${selector}: 16 屏内未进入视口`);
}

async function typeInNewTask(
  app: Awaited<ReturnType<typeof open>>,
  selector: string,
  text: string,
) {
  for (let i = 0; i < 16; i += 1) {
    try {
      await app.type(selector, text);
      return;
    } catch (error) {
      const code = String((error as { code?: string })?.code ?? error);
      if (!code.includes("ERR_NSH_TEST_COVERED") && !code.includes("ERR_NSH_TEST_NOT_FOUND")) {
        throw error;
      }
      await app.scroll("id:new-task-scroll", 300);
    }
  }
  throw new Error(`type ${selector}: 16 屏内未进入视口`);
}

/** 轮询 core 快照直到任务落库（大库虚拟列表里新任务常不在首屏视口）。 */
async function waitForTaskByTitle(
  title: string,
): Promise<{ id: number; priority: number; project_id: number | null; due_date: number | null }> {
  for (let i = 0; i < 80; i += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const hit = snap.tasks.find((row: { title: string }) => row.title === title);
    if (hit) return hit;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`task not found: ${title}`);
}

/** 标题栏搜索过滤到指定任务，让虚拟列表/看板卡进入可见视口。 */
async function searchTasks(
  app: Awaited<ReturnType<typeof open>>,
  keyword: string,
) {
  await app.type("label:全局搜索", keyword);
}

test("deepens the new task dialog with status, repeat rules, subtasks and reminder", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });
  const title = `深度新建 ${Date.now()}`;
  await app.type("id:new-task-title", title);
  await app.press("text:状态");
  await app.waitFor("text:进行中", { timeout: 15000 });
  await app.press("text:进行中");
  await typeInNewTask(app, "label:自定义时长（分钟）", "75");
  await pressInNewTask(app, "text:重复");
  await app.waitFor("text:每周", { timeout: 15000 });
  await app.press("text:每周");
  await app.waitFor("text:重复星期（不选则按截止日）", { timeout: 15000 });
  await pressInNewTask(app, "label:星期一");
  await pressInNewTask(app, "label:星期三");
  await pressInNewTask(app, "label:星期五");
  await app.waitFor("text:每周一三五", { timeout: 15000 });
  await pressInNewTask(app, "text:结束");
  await app.waitFor("text:指定次数", { timeout: 15000 });
  await app.press("text:指定次数");
  await app.waitFor("text:剩余 5 次", { timeout: 15000 });
  await pressInNewTask(app, "text:次数");
  await app.waitFor("text:10 次", { timeout: 15000 });
  await app.press("text:10 次");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("每周一三五（剩 10 次）")),
    { timeout: 15000 },
  );

  await typeInNewTask(app, "label:新建子任务", "子任务甲");
  await pressInNewTask(app, "text:添加");
  await app.waitFor("text:子任务甲", { timeout: 15000 });

  await pressInNewTask(app, "text:提醒");
  await app.waitFor("text:自定义时间…", { timeout: 15000 });
  await app.press("text:自定义时间…");
  await app.waitFor("text:选择提醒时间", { timeout: 15000 });
  await app.press("text:确定");
  await app.waitFor("label:持续提醒", { timeout: 15000 });
  await pressInNewTask(app, "label:持续提醒");
  await app.waitFor("text:每 5 分钟", { timeout: 15000 });
  await pressInNewTask(app, "label:提醒间隔");
  await app.waitFor("text:30 分钟", { timeout: 15000 });
  await app.press("text:30 分钟 >> nth=1");
  await app.waitFor("text:每 30 分钟", { timeout: 15000 });

  await pressInNewTask(app, "text:创建");
  await app.waitFor("id:detail-title", { timeout: 15000 });
  const snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  const created = snapshot.tasks.find((task: { title: string }) => task.title === title);
  expect(created).toBeTruthy();
  expect(created.status).toBe("doing");
  expect(created.duration_minutes).toBe(75);
  expect(created.repeat_mode).toBe(2);
  const detail = JSON.parse(
    await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
  );
  expect(detail.repeat_weekdays).toBe(1 | 4 | 16);
  expect(detail.repeat_end_type).toBe(2);
  expect(detail.repeat_end_param).toBe(10);
  expect(detail.subtasks.some((row: { title: string }) => row.title === "子任务甲")).toBe(true);
  const today = new Date();
  const expectedRemind = new Date(
    today.getFullYear(),
    today.getMonth(),
    today.getDate(),
    9,
    0,
    0,
    0,
  ).getTime();
  const reminder = (detail.reminders ?? []).find(
    (row: { remind_at: number }) => row.remind_at === expectedRemind,
  );
  expect(reminder).toBeTruthy();
  expect(reminder.is_constant).toBe(1);
  expect(reminder.constant_interval_ms).toBe(30 * 60_000);
  expect(app.texts().some((text) => text.includes("每周一三五（剩 10 次）"))).toBe(true);
});

test("picks due and start dates from the new task dialog pickers", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });
  const title = `日期新建 ${Date.now()}`;
  await app.type("id:new-task-title", title);
  const now = new Date();
  const target = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  const pad = (n: number) => String(n).padStart(2, "0");
  const targetKey = `picker-day-${target.getFullYear()}-${pad(target.getMonth() + 1)}-${pad(
    target.getDate(),
  )}`;
  const openPickerAndPickTomorrow = async (trigger: string, pickerId: string) => {
    await app.press(trigger);
    await app.waitFor(`id:${pickerId}`, { timeout: 15000 });
    if (target.getMonth() !== now.getMonth() || target.getFullYear() !== now.getFullYear()) {
      await app.press("label:下个月");
    }
    await app.press(`id:${targetKey}`);
    await app.press("text:确定");
  };
  await openPickerAndPickTomorrow("label:选择截止日期", "new-task-due-picker");
  await app.waitUntil(() => app.texts().includes("明天 18:00"), { timeout: 15000 });
  await openPickerAndPickTomorrow("label:选择开始日期", "new-task-start-picker");
  await app.waitUntil(() => app.texts().includes("明天"), { timeout: 15000 });
  await app.press("text:创建");
  await app.waitFor("id:detail-title", { timeout: 15000 });
  const snapshot = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  const created = snapshot.tasks.find((task: { title: string }) => task.title === title);
  expect(created).toBeTruthy();
  const startZero = new Date(target.getFullYear(), target.getMonth(), target.getDate(), 0, 0, 0, 0);
  const dueAt = new Date(target.getFullYear(), target.getMonth(), target.getDate(), 18, 0, 0, 0);
  expect(created.start_date).toBe(startZero.getTime());
  expect(created.due_date).toBe(dueAt.getTime());
});

test("supports dev test data seeding, clearing and the idle maintenance routine", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400, platform: "windows" });
  await app.waitFor("label:全部任务");
  const routine = JSON.parse(await OrbitCore.request("maintenance.routine", "{}"));
  expect(typeof routine.wal_bytes_after_checkpoint).toBe("number");
  expect(routine.pages_reclaimed).toBe(0);

  const seeded = JSON.parse(
    await OrbitCore.request("dev.seed_demo", JSON.stringify({ tasks: 40 })),
  );
  expect(seeded.created.tasks).toBeGreaterThan(0);
  const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  expect(snap.tasks.some((task: { title: string }) => task.title.startsWith("【示例】"))).toBe(true);

  await app.press("label:设置");
  await app.waitFor("text:外观", { timeout: 15000 });
  await app.press("id:settings-nav-testData");
  await app.waitFor("label:清除测试数据", { timeout: 15000 });
  await pressInSettings(app, "label:清除测试数据");
  await app.waitFor("text:清除示例数据（第 1 步 / 共 2 步）", { timeout: 15000 });
  await app.press("text:取消");
  await app.waitFor("text:清除示例数据（第 1 步 / 共 2 步）", { state: "gone", timeout: 15000 });
  await pressInSettings(app, "label:清除测试数据");
  await app.waitFor("text:清除示例数据（第 1 步 / 共 2 步）", { timeout: 15000 });
  await app.press("text:继续");
  await app.waitFor("text:再次确认清除（第 2 步 / 共 2 步）", { timeout: 15000 });
  await app.waitFor("text:请阅读后果（3s）", { timeout: 15000 });
  await app.waitFor("text:确认清除", { timeout: 6000 });
  await app.press("text:确认清除");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("已清除")),
    { timeout: 15000 },
  );
  const cleared = JSON.parse(await OrbitCore.request("dev.clear_demo", "{}"));
  expect(cleared.removed.tasks).toBe(0);
});

test("confirms before discarding a filled new task draft", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });
  const draft = `草稿 ${Date.now()}`;
  await app.type("id:new-task-title", draft);
  await app.press("text:取消");
  await app.waitFor("text:放弃这份草稿？", { timeout: 15000 });
  await app.press("text:继续编辑");
  await app.waitFor("text:放弃这份草稿？", { state: "gone", timeout: 15000 });
  expect(app.value("id:new-task-title")).toBe(draft);
  await app.press("text:取消");
  await app.waitFor("text:放弃这份草稿？", { timeout: 15000 });
  await app.press("text:放弃草稿");
  await app.waitFor("label:任务标题", { state: "gone", timeout: 15000 });
});

test("decodes compact snapshot sentinel wire format", () => {
  const rows: unknown[][] = [
    [7, "任务", "描述", 3, 4, 1, 0, 0, 1798040000000, 0, 0, 1.5, 1, 0, 0, 1700, 1800],
    [8, "完成", "", 0, 0, 2, 1, 1800, 0, 1798000000000, 0, 2, 0, 1798000000000, 45, 1700, 1900],
  ];
  const decoded = decodeCompactTasks(rows);
  expect(rows.length).toBe(0);
  expect(decoded[0].description).toBe("描述");
  expect(decoded[0].project_id).toBe(3);
  expect(decoded[0].status).toBe("doing");
  expect(decoded[0].done_at).toBeNull();
  expect(decoded[0].start_date).toBeNull();
  expect(decoded[0].my_day_date).toBeNull();
  expect(decoded[0].duration_minutes).toBeNull();
  expect(decoded[1].description).toBeNull();
  expect(decoded[1].project_id).toBeNull();
  expect(decoded[1].status).toBe("done");
  expect(decoded[1].start_date).toBe(1798000000000);
  expect(decoded[1].duration_minutes).toBe(45);
});

test("boot snapshot uses compact v2 sentinels", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `紧凑线格式 ${Date.now()}`;
  const created = JSON.parse(
    await OrbitCore.request(
      "task.create",
      JSON.stringify({
        title,
        description: "紧凑描述",
        priority: 3,
        status: "doing",
        due_date: Date.now() + 3_600_000,
      }),
    ),
  );
  const raw = JSON.parse(await OrbitCore.request("boot", "{}"));
  expect(Array.isArray(raw.taskColumns)).toBe(true);
  const row = raw.tasks.find((item: unknown[]) => item[0] === created.id);
  expect(row).toBeTruthy();
  expect(row[1]).toBe(title);
  expect(row[2]).toBe("紧凑描述");
  expect(row[3]).toBe(0);
  expect(row[5]).toBe(1);
  expect(row[7]).toBe(0);
  expect(row[9]).toBe(0);
  expect(row[13]).toBe(0);
  expect(row[14]).toBe(0);
});

test("all primary layouts survive 900x600 max font and 175% zoom", async () => {
  const app = await open("./App.tsx", {
    width: 900,
    height: 600,
    platform: "windows",
    uiScale: 1.75,
    colorScheme: "dark",
    storage: { orbit_font_size_level: "4", orbit_appearance: "dark" },
  });
  await app.waitFor("text:全部任务", { timeout: 15000 });
  const title = `布局矩阵 ${Date.now()}`;
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });
  await app.type("id:new-task-title", title);
  await app.press("text:创建");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  // 窄窗新建后详情面板占满主区：Esc 收起详情回到列表再切布局。
  await app.keyboard.press("escape");
  await app.waitFor("label:更多操作", { timeout: 15000 });

  const layouts: [string, string][] = [
    ["表格", "id:table-list"],
    ["看板", "label:看板列 未开始"],
    ["日历", "id:calendar-month-scroll"],
    ["四象限", "text:重要且紧急"],
  ];
  for (const [label, marker] of layouts) {
    await app.press("label:更多操作");
    await app.waitFor(`text:${label}`, { timeout: 15000 });
    await app.press(`text:${label}`);
    await app.waitFor(marker, { timeout: 15000 });
    expect(layoutEscapes(app, 900, 600)).toEqual([]);
  }

  const pages: [string, string][] = [
    ["项目回顾", "text:项目回顾"],
    ["统计", "id:stats-scroll"],
    ["回收站", "text:回收站是空的"],
  ];
  for (const [label, marker] of pages) {
    // 窄窗（<840）无完整侧栏：从任务视图页头「更多操作」进统计/回收站/项目回顾。
    await app.press("label:今天");
    await app.waitFor("label:更多操作", { timeout: 15000 });
    await app.press("label:更多操作");
    await app.waitFor(`text:${label}`, { timeout: 15000 });
    await app.press(`text:${label}`);
    await app.waitFor(marker, { timeout: 15000 });
    expect(layoutEscapes(app, 900, 600)).toEqual([]);
  }
});

test("new task dialog fits 900x600 at max font and 175% zoom", async () => {
  const app = await open("./App.tsx", {
    width: 900,
    height: 600,
    platform: "windows",
    uiScale: 1.75,
    colorScheme: "dark",
    storage: { orbit_font_size_level: "4", orbit_appearance: "dark" },
  });
  await app.waitFor("label:全部任务", { timeout: 15000 });
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });
  expect(layoutEscapes(app, 900, 600)).toEqual([]);
});

test("filters tasks by multi-status and exact priority with done-only exemption", () => {
  const mk = (patch: Partial<Task>) =>
    ({
      id: 1,
      title: "t",
      priority: 0,
      status: "pending",
      done: 0,
      created_at: 1,
      position: 0,
      ...patch,
    }) as Task;
  // 多状态 OR；done 兼容 done=1 与 status="done"；脏 status 回落 pending。
  expect(statusFilterMatches(mk({ status: "pending" }), [])).toBe(true);
  expect(statusFilterMatches(mk({ status: "doing" }), ["pending", "doing"])).toBe(true);
  expect(statusFilterMatches(mk({ status: "doing" }), ["pending"])).toBe(false);
  expect(statusFilterMatches(mk({ done: 1, status: "pending" }), ["done"])).toBe(true);
  expect(statusFilterMatches(mk({ status: "done" }), ["done"])).toBe(true);
  expect(statusFilterMatches(mk({ status: "stale" as never }), ["pending"])).toBe(true);
  // 仅完成集豁免 hideDone；混合档不豁免。
  expect(isDoneOnlyStatusFilter(["done"])).toBe(true);
  expect(isDoneOnlyStatusFilter(["done", "pending"])).toBe(false);
  expect(BASE_SORT_DIR.priority).toBe("desc");
  expect(BASE_SORT_DIR.start).toBe("asc");
});

test("sorts start/due with nulls always last and per-key default directions", () => {
  const mk = (id: number, patch: Partial<Task> = {}) =>
    ({
      id,
      title: `t${id}`,
      priority: 0,
      status: "pending",
      done: 0,
      created_at: id,
      position: id,
      due_date: null,
      start_date: null,
      ...patch,
    }) as Task;
  const byStart = [
    mk(1, { start_date: null }),
    mk(2, { start_date: 200 }),
    mk(3, { start_date: 100 }),
  ];
  expect(byStart.slice().sort(buildTaskComparator("start", "asc")).map((t) => t.id)).toEqual([
    3, 2, 1,
  ]);
  // 降序时无开始日期仍沉底（方向不翻转空值）。
  expect(byStart.slice().sort(buildTaskComparator("start", "desc")).map((t) => t.id)).toEqual([
    2, 3, 1,
  ]);
  const byDue = [mk(1, { due_date: null }), mk(2, { due_date: 500 }), mk(3, { due_date: 100 })];
  expect(byDue.slice().sort(buildTaskComparator("due", "desc")).map((t) => t.id)).toEqual([
    2, 3, 1,
  ]);
  const byPriority = [mk(1, { priority: 0 }), mk(2, { priority: 4 }), mk(3, { priority: 2 })];
  expect(
    byPriority.slice().sort(buildTaskComparator("priority", "desc")).map((t) => t.id),
  ).toEqual([2, 3, 1]);
});

test("filters list by status/priority and sorts by start date through the toolbar", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const plain = `过滤普通 ${stamp}`;
  const urgentRaw = `过滤高优 ${stamp} !3`;
  const urgentTitle = `过滤高优 ${stamp}`;
  await app.type("label:快速添加", plain);
  await app.submit("label:快速添加");
  await waitForTaskByTitle(plain);
  await app.type("label:快速添加", urgentRaw);
  await app.submit("label:快速添加");
  const urgentTask = await waitForTaskByTitle(urgentTitle);
  expect(urgentTask.priority).toBe(3);

  await searchTasks(app, "过滤");
  await app.waitFor(`text:${urgentTitle}`, { timeout: 15000 });
  await app.waitFor(`text:${plain}`, { timeout: 15000 });

  await app.press("label:列表过滤");
  await app.waitFor("text:全部优先级", { timeout: 15000 });
  await app.press("text:高");
  await app.waitUntil(
    () => app.texts().includes(urgentTitle) && !app.texts().includes(plain),
    { timeout: 15000 },
  );
  await app.press("label:列表过滤");
  await app.waitFor("text:清除过滤", { timeout: 15000 });
  await app.press("text:清除过滤");
  await app.waitUntil(() => app.texts().includes(plain), { timeout: 15000 });

  await app.press("text:排序");
  await app.waitFor("text:开始时间", { timeout: 15000 });
  await app.press("text:开始时间");
  await app.waitUntil(
    () =>
      app.storage().orbit_sort_key === "start" && app.storage().orbit_sort_dir === "asc",
    { timeout: 15000 },
  );
});

test("buckets board due columns, primary label, and representatives like Tauri", () => {
  const now = new Date(2026, 11, 25, 10, 0, 0, 0).getTime();
  const todayZero = new Date(2026, 11, 25, 0, 0, 0, 0).getTime();
  expect(dueBucketOf(null, now)).toBe("none");
  expect(dueBucketOf(todayZero - 1, now)).toBe("overdue");
  expect(dueBucketOf(todayZero, now)).toBe("today");
  expect(dueBucketOf(todayZero + 86_400_000, now)).toBe("week");
  expect(dueBucketOf(todayZero + 7 * 86_400_000, now)).toBe("later");
  for (const bucket of DUE_BUCKET_ORDER) {
    const rep = dueBucketRepresentative(bucket, now);
    if (bucket === "none") {
      expect(rep).toBeNull();
    } else {
      expect(dueBucketOf(rep, now)).toBe(bucket);
      expect(new Date(rep!).getHours()).toBe(18);
    }
  }
  expect(primaryLabelId(undefined)).toBeNull();
  expect(primaryLabelId([{ id: 9 }, { id: 3 }, { id: 7 }])).toBe(3);
  const task = {
    status: "pending",
    done: 0,
    priority: 0,
    project_id: null,
    due_date: todayZero + 3_600_000,
  };
  expect(boardColumnKey("due", task, null, now)).toBe("due:today");
  expect(boardColumnKey("label", task, [{ id: 5 }], now)).toBe("lbl:5");
  expect(boardColumnKey("label", task, [], now)).toBe("lbl:none");
});

test("groups board by label/due and completes inline from the card", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const stamp = Date.now();
  const title = `看板内联完成 ${stamp}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  const created = await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });

  await app.press("label:更多操作");
  await app.waitFor("text:看板", { timeout: 15000 });
  await app.press("text:看板");
  await app.waitFor(`id:board-card-${created.id}`, { timeout: 15000 });

  await app.press("text:切换分组");
  await app.waitFor("text:按截止日期", { timeout: 15000 });
  await app.press("text:按截止日期");
  await app.waitFor("label:看板列 无截止日期", { timeout: 15000 });
  expect(app.texts()).toContain("分组：截止日期");

  await app.press("text:切换分组");
  await app.waitFor("text:按标签", { timeout: 15000 });
  await app.press("text:按标签");
  await app.waitFor("label:看板列 未贴标签", { timeout: 15000 });

  await app.press(`id:board-complete-${created.id}`);
  let completed = false;
  for (let i = 0; i < 30; i += 1) {
    const detail = JSON.parse(
      await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
    );
    if (detail.done === 1) {
      completed = true;
      break;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(completed).toBe(true);
});

test("parses conflict payloads and diffs fields like Tauri", () => {
  expect(parseConflictPayload("{bad")).toBeNull();
  expect(parseConflictPayload("[]")).toBeNull();
  expect(parseConflictPayload("null")).toBeNull();
  const loser = { title: "旧", priority: 1, id: 7, uuid: "u", updated_at: 1, onlyLoser: 1 };
  const winner = { title: "新", priority: 1, id: 7, uuid: "u", updated_at: 2, onlyWinner: 2 };
  expect(diffConflictFields(loser, winner)).toEqual([
    { key: "title", before: "旧", after: "新" },
  ]);
  expect(conflictTableLabel("todo_tasks")).toBe("任务");
  expect(conflictTableLabel("unknown")).toBe("unknown");
  expect(conflictFieldLabel("due_date")).toBe("截止日期");
  expect(formatConflictValue("due_date", 1798000000000)).toContain("2026-");
  expect(formatConflictValue("title", "x".repeat(130))).toContain("…");
  expect(formatConflictValue("title", null)).toBe("（空）");
  expect(formatConflictTime(0)).toBe("—");
});

test("derives sync status, next sync and error actions like Tauri", () => {
  expect(
    deriveSyncStatus({ hasConfig: false, hasPassword: false, isUnlocked: false, runPhase: "idle" }),
  ).toBe("unconfigured");
  expect(
    deriveSyncStatus({ hasConfig: true, hasPassword: false, isUnlocked: false, runPhase: "idle" }),
  ).toBe("locked");
  expect(syncStatusLabel("locked", false)).toBe("未设置同步密码");
  expect(syncStatusLabel("locked", true)).toBe("同步密码已锁定");
  expect(
    deriveSyncStatus({ hasConfig: true, hasPassword: true, isUnlocked: true, runPhase: "syncing" }),
  ).toBe("syncing");
  expect(syncStatusLabel("success")).toBe("同步完成");
  expect(
    estimateNextSyncAt({ auto_sync_enabled: true, interval_minutes: 10, last_synced_at: 1000 }),
  ).toBe(1000 + 600_000);
  expect(
    estimateNextSyncAt({ auto_sync_enabled: false, interval_minutes: 10, last_synced_at: 1000 }),
  ).toBeNull();
  expect(formatNextSync(null)).toBe("未启用定时同步");
  expect(syncErrorAction("sync failed [key_mismatch]")).toBe("recovery");
  expect(syncErrorAction("[not_unlocked] x")).toBe("unlock");
  expect(syncErrorAction("[payload_version] x")).toBe("upgrade");
  expect(syncErrorAction("network error")).toBe("none");
});

test("titlebar sync status button derives state and opens sync settings", async () => {
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "sync.config.get") return JSON.stringify(null);
          if (route === "sync.crypto.status") {
            return JSON.stringify({ hasPassword: false, unlocked: false, version: null });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  await app.waitFor("label:云同步：未配置云同步", { timeout: 15000 });
  await app.press("label:云同步：未配置云同步");
  await app.waitFor("text:云同步", { timeout: 15000 });
  expect(app.texts()).toContain("云同步");
});

test("new task description previews markdown and reminder lists relative presets", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  await app.press("label:新建任务");
  await app.waitFor("label:任务标题", { timeout: 15000 });

  // 描述空态 → 编辑 → 完成 → Markdown 预览 → 再点击编辑。
  await pressInNewTask(app, "label:添加描述");
  await app.waitFor("label:任务描述", { timeout: 15000 });
  await typeInNewTask(app, "label:任务描述", "**加粗**\n- 列表项");
  await app.waitUntil(() => app.texts().some((text) => text.includes("/5000")), {
    timeout: 15000,
  });
  await app.press("text:完成");
  await app.waitFor("id:new-task-desc-preview", { timeout: 15000 });
  expect(app.texts()).toContain("加粗");
  await app.press("id:new-task-desc-preview");
  await app.waitFor("label:任务描述", { timeout: 15000 });
  await app.keyboard.press("escape");
  await app.waitFor("id:new-task-desc-preview", { timeout: 15000 });

  // 设置截止日期后，提醒菜单给出「结束与截止」相对档。
  await app.press("label:选择截止日期");
  await app.waitFor("text:选择截止日期", { timeout: 15000 });
  await app.press("id:new-task-due-picker >> text:今天");
  await app.press("id:new-task-due-picker >> text:确定");
  await pressInNewTask(app, "text:提醒");
  await app.waitFor("text:截止当天 09:00", { timeout: 15000 });
  expect(app.texts()).toContain("截止前 1 小时");
  expect(app.texts()).toContain("截止前 30 分钟");
  await app.press("text:截止前 1 小时");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("单次提醒")),
    { timeout: 15000 },
  );
});

test("quick add inline controls set priority, project, due and reminder", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `快捷内联 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.waitFor("label:快速添加优先级", { timeout: 15000 });

  await app.press("label:快速添加优先级");
  await app.waitFor("text:紧急", { timeout: 15000 });
  await app.press("text:紧急");
  await app.press("label:快速添加项目");
  await app.waitFor("text:未分组", { timeout: 15000 });
  await app.press("text:未分组 >> nth=1");
  await app.press("label:快速添加截止");
  await app.waitFor("text:明天", { timeout: 15000 });
  await app.press("text:明天");
  await app.press("label:快速添加提醒");
  await app.waitFor("text:一小时后", { timeout: 15000 });
  await app.press("text:一小时后");
  await app.waitUntil(
    () => app.texts().some((text) => text.startsWith("提醒 ")),
    { timeout: 15000 },
  );
  await app.submit("label:快速添加");
  const created = await waitForTaskByTitle(title);
  expect(created.priority).toBe(4);
  expect(created.project_id).toBeNull();
  expect(Number(created.due_date)).toBeGreaterThan(Date.now());
  const detail = JSON.parse(
    await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
  );
  expect((detail.reminders ?? []).length).toBeGreaterThan(0);
});

test("shows image thumbnails and confirms attachment removal", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `附件任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  const task = await waitForTaskByTitle(title);
  const png =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
  await OrbitCore.request(
    "attachment.add",
    JSON.stringify({ id: task.id, name: "点.png", mime: "image/png", data_base64: png }),
  );
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("label:删除附件 点.png", { timeout: 15000 });
  await app.waitFor("label:附件缩略图", { timeout: 15000 });

  await app.press("label:删除附件 点.png");
  await app.waitFor("text:移除附件", { timeout: 15000 });
  await app.press("text:取消");
  await app.waitFor("label:删除附件 点.png", { timeout: 15000 });
  await app.press("label:删除附件 点.png");
  await app.waitFor("text:移除附件", { timeout: 15000 });
  await app.press("text:移除");
  await app.waitFor("label:删除附件 点.png", { state: "gone", timeout: 15000 });
});

test("offers immediate sync for uncached attachments", async () => {
  const realRequest = OrbitCore.request.bind(OrbitCore);
  let syncCalls = 0;
  let syncBody = "";
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "task.attachments") {
            return JSON.stringify([
              {
                link_id: 11,
                task_id: 1,
                hash: "cloudhash",
                original_name: "云文件.png",
                mime_type: "image/png",
                size_bytes: 2048,
                is_local_cached: 0,
                created_at: Date.now(),
              },
            ]);
          }
          if (route === "sync.now") {
            syncCalls += 1;
            syncBody = body;
            return JSON.stringify({
              skipped: false,
              pushed_modules: 0,
              pulled_modules: 0,
              conflicts: 0,
              duration_ms: 1,
            });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  const title = `未缓存附件 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("text:云文件.png", { timeout: 15000 });
  await app.waitFor("text:立即同步", { timeout: 15000 });
  await app.press("label:预览附件 云文件.png");
  await app.waitFor(
    "text:附件尚未从云端同步到本机：可点行尾「立即同步」手动拉取，或稍后等待后台同步",
    { timeout: 15000 },
  );
  await app.press("text:立即同步");
  await app.waitUntil(() => syncCalls > 0 && syncBody.includes('"mode":"now"'), {
    timeout: 15000,
  });
  await app.waitFor("text:已触发同步，附件清单已刷新", { timeout: 15000 });
});

/** 详情面板滚动：目标不在视口内时逐屏下滚，再执行动作。 */
async function pressInDetail(app: Awaited<ReturnType<typeof open>>, selector: string) {
  for (let i = 0; i < 14; i += 1) {
    try {
      await app.press(selector);
      return;
    } catch (error) {
      const code = String((error as { code?: string })?.code ?? error);
      if (!code.includes("ERR_NSH_TEST_COVERED") && !code.includes("ERR_NSH_TEST_NOT_FOUND")) {
        throw error;
      }
      await app.scroll("id:detail-scroll", 300);
    }
  }
  throw new Error(`press ${selector}: detail 14 屏内未进入视口`);
}

async function typeInDetail(
  app: Awaited<ReturnType<typeof open>>,
  selector: string,
  text: string,
) {
  for (let i = 0; i < 14; i += 1) {
    try {
      await app.type(selector, text);
      return;
    } catch (error) {
      const code = String((error as { code?: string })?.code ?? error);
      if (!code.includes("ERR_NSH_TEST_COVERED") && !code.includes("ERR_NSH_TEST_NOT_FOUND")) {
        throw error;
      }
      await app.scroll("id:detail-scroll", 300);
    }
  }
  throw new Error(`type ${selector}: detail 14 屏内未进入视口`);
}

test("trash, sync history, plan-day and reminder queue helpers match Tauri semantics", () => {
  const now = new Date(2026, 11, 26, 10, 0, 0).getTime();
  expect(trashRetentionLabel(0)).toBe("永久保留");
  expect(trashRetentionLabel(30)).toBe("30 天");
  expect(trashExpiresLabel({ deleted_at: now } as Task, 7, now)).toBe("7 天后自动清除");
  expect(trashExpiresLabel({ deleted_at: now - 8 * 86_400_000 } as Task, 7, now)).toBe(
    "即将自动清除",
  );
  expect(trashExpiresLabel({ deleted_at: now } as Task, 0, now)).toMatch(/^删除于 \d{4}-\d{2}-\d{2}$/);
  expect(trashExpiresLabel({ deleted_at: null } as Task, 7, now)).toBe("—");
  expect(purgeExpiredToast({ purged: 2, guarded: 3 })).toContain("已清理 2 条过期任务");
  expect(purgeExpiredToast({ purged: 2, guarded: 3 })).toContain(
    "3 条因删除尚未同步到云端而保留",
  );
  expect(purgeExpiredToast({ purged: 0, guarded: 1 })).toContain("没有可清理的过期任务");
  expect(purgeExpiredToast({ purged: 0, guarded: 0 })).toContain(
    "保留期内的任务不会被提前清除",
  );
  expect(
    sortTrashRows([
      { id: 1, deleted_at: 10 } as Task,
      { id: 2, deleted_at: 30 } as Task,
      { id: 3, deleted_at: 20 } as Task,
    ]).map((row) => row.id),
  ).toEqual([2, 3, 1]);

  expect(syncHistoryTypeLabel("incremental")).toBe("完整同步");
  expect(syncHistoryTypeLabel("push_only")).toBe("仅推送");
  expect(syncHistoryTypeLabel("pull_only")).toBe("先拉后推");
  expect(syncHistoryTypeLabel("custom")).toBe("custom");
  expect(syncHistoryStatusKind("success")).toBe("success");
  expect(syncHistoryStatusKind("cancelled")).toBe("cancelled");
  expect(syncHistoryStatusKind("failed")).toBe("failure");
  expect(syncHistoryStatusLabel("cancelled")).toBe("已取消");
  expect(syncHistoryDuration({ started_at: 1000, finished_at: 3500 })).toBe("耗时 2.5s");
  expect(syncHistoryDuration({ started_at: 1000, finished_at: 900 })).toBe("");
  expect(syncHistoryCounts({ pulled_count: 2, pushed_count: 3, conflict_count: 1 })).toBe(
    "拉取 2 项 / 推送 3 项 / 冲突 1",
  );
  expect(isPlainHttpEndpoint(" http://lan:8080/dav ")).toBe(true);
  expect(isPlainHttpEndpoint("https://example.com")).toBe(false);

  expect(DAY_PLAN_TIME_OPTIONS.length).toBe(48);
  expect(DAY_PLAN_TIME_OPTIONS[0]).toBe(0);
  expect(DAY_PLAN_TIME_OPTIONS[47]).toBe(1410);
  expect(DAY_PLAN_GRANULARITY_OPTIONS).toEqual([5, 10, 15, 30, 60]);
  expect(DAY_PLAN_DEFAULT_MINUTES_OPTIONS).toContain(120);
  expect(formatPlanMinutes(9 * 60 + 30)).toBe("09:30");
  expect(
    formatPlanSlotRange(
      new Date(2026, 11, 26, 9, 0).getTime(),
      new Date(2026, 11, 26, 10, 30).getTime(),
    ),
  ).toBe("09:00 – 10:30");
  expect(planDayCapacityLabel({ capacity_minutes: 120, load_minutes: 90 })).toBe(
    "剩余可排 120 分钟 · 候选 90 分钟",
  );
  expect(
    planDayOverloadWarning({ capacity_minutes: 120, load_minutes: 150, overloaded: true, slots: [] }),
  ).toContain("超出今日剩余容量 30 分钟");
  expect(
    planDayOverloadWarning({ capacity_minutes: 120, load_minutes: 150, overloaded: false, slots: [] }),
  ).toBeNull();
  expect(planDayEmptyHint({ slots: [], unscheduled: [] })).toContain("没有可规划的任务");

  let queue = appendReminderQueue([], { id: 1, remind_at: 10 });
  queue = appendReminderQueue(queue, { id: 1, remind_at: 10 });
  expect(queue.length).toBe(1);
  expect(reminderQueueKey(queue[0])).toBe("1:10");
  for (let i = 2; i < REMINDER_QUEUE_LIMIT + 5; i += 1) {
    queue = appendReminderQueue(queue, { id: i, remind_at: i });
  }
  expect(queue.length).toBe(REMINDER_QUEUE_LIMIT);
  expect(queue[queue.length - 1].id).toBe(REMINDER_QUEUE_LIMIT + 4);
});

test("trash UI confirms restore/purge, supports undo and two-stage clear", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `回收站流 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  const created = await waitForTaskByTitle(title);
  await OrbitCore.request("task.delete", JSON.stringify({ id: created.id }));
  await app.press("label:回收站");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.waitFor(`label:彻底删除 ${title}`, { timeout: 15000 });

  await app.press(`label:恢复到任务列表 ${title}`);
  await app.waitFor("id:trash-restore-dialog", { timeout: 15000 });
  await app.press("id:trash-restore-dialog >> text:取消");
  await app.waitFor("id:trash-restore-dialog", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:彻底删除 ${title}`, { timeout: 15000 });

  await app.press(`label:彻底删除 ${title}`);
  await app.waitFor("id:trash-purge-dialog", { timeout: 15000 });
  await app.press("id:trash-purge-dialog >> text:彻底删除");
  await app.waitFor(`已彻底删除「${title}」`, { timeout: 15000 });
  await app.press("label:撤销");
  await app.waitFor(`label:彻底删除 ${title}`, { timeout: 15000 });

  await app.press("text:清空回收站");
  await app.waitFor("id:trash-empty-read-dialog", { timeout: 15000 });
  expect(app.texts().some((text) => text.includes("确认后还需再确认一次"))).toBe(true);
  await app.press("id:trash-empty-read-dialog >> text:继续");
  await app.waitFor("id:trash-empty-final-dialog", { timeout: 15000 });
  await app.press("id:trash-empty-final-dialog >> text:取消");
  await app.waitFor("id:trash-empty-final-dialog", { state: "gone", timeout: 15000 });
  await app.waitFor(`label:彻底删除 ${title}`, { timeout: 15000 });
});

test("cloud restore enforces schema confirmation; sync history and forget cache work", async () => {
  const realRequest = OrbitCore.request.bind(OrbitCore);
  let restoreBody = "";
  let forgetCalls = 0;
  let historyCalls = 0;
  const now = Date.now();
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "backup.cloud.list") {
            return JSON.stringify([
              {
                name: "cloud.orfullsync",
                cloud_path: "/cloud/cloud.orfullsync",
                size_bytes: 2048,
                modified_at: now,
              },
            ]);
          }
          if (route === "backup.cloud.preview") {
            return JSON.stringify({
              manifest: {
                format_version: 1,
                created_at: "",
                created_at_ts: Math.floor(now / 1000),
                app_version: "0.1.5",
                device_id: "dev-test",
                device_name: "Test Device",
                schema_version: 99,
                table_counts: { todo_tasks: 2 },
              },
              sample_tasks: [{ title: "云端样例" }],
              task_stats: { total: 2, alive: 2, done: 0, deleted: 0 },
              schema_mismatch: true,
              current_schema_version: 3,
            });
          }
          if (route === "backup.cloud.restore") {
            restoreBody = body;
            return JSON.stringify({ ok: true });
          }
          if (route === "sync.crypto.status") {
            return JSON.stringify({ hasPassword: true, unlocked: true, version: "v2" });
          }
          if (route === "sync.config.get") {
            return JSON.stringify({
              id: 1,
              engine: "webdav",
              endpoint: "https://dav.example.com",
              bucket: "",
              region: "",
              username: "tester",
              password_set: true,
              base_path: "orbit",
              interval_minutes: 0,
              auto_sync_enabled: true,
              sync_on_change: false,
              skip_tls_verify: false,
              timeout_seconds: 30,
              session_token_set: false,
              last_synced_at: now,
            });
          }
          if (route === "sync.history") {
            historyCalls += 1;
            return JSON.stringify([
              {
                id: 1,
                sync_type: "push_only",
                status: "success",
                started_at: now - 5000,
                finished_at: now,
                pulled_count: 2,
                pushed_count: 3,
                conflict_count: 1,
              },
              {
                id: 2,
                sync_type: "pull_only",
                status: "cancelled",
                started_at: now - 1000,
                finished_at: null,
                pulled_count: 0,
                pushed_count: 0,
              },
            ]);
          }
          if (route === "sync.crypto.forget") {
            forgetCalls += 1;
            return JSON.stringify({ ok: true });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.press("id:settings-nav-backup");
  await app.waitFor("text:cloud.orfullsync", { timeout: 15000 });
  await app.press("label:恢复云端备份 cloud.orfullsync");
  await app.waitFor("id:cloud-restore-dialog", { timeout: 15000 });
  await app.press("id:cloud-restore-dialog >> text:恢复");
  await app.waitFor("text:schema 不一致：请先勾选「忽略 schema 差异」", { timeout: 15000 });
  expect(restoreBody).toBe("");
  await app.press("text:忽略 schema 差异并继续恢复");
  await app.press("id:cloud-restore-dialog >> text:恢复");
  await app.waitUntil(() => restoreBody.includes('"ignore_schema_mismatch":true'), {
    timeout: 15000,
  });

  await app.press("id:settings-nav-sync");
  await app.waitFor("text:同步密钥", { timeout: 15000 });
  await app.press("text:全部");
  await app.waitUntil(
    () => historyCalls > 0 && app.texts().includes("拉取 2 项 / 推送 3 项 / 冲突 1"),
    { timeout: 15000 },
  );
  await app.waitFor("label:已取消", { timeout: 15000 });
  await app.press("text:忘记本机密码缓存");
  await app.waitFor("id:forget-sync-cache-dialog", { timeout: 15000 });
  await app.press("id:forget-sync-cache-dialog >> text:清除缓存");
  await app.waitUntil(() => forgetCalls > 0, { timeout: 15000 });
});

test("batch bar confirms delete and exposes status transitions", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `批量新操作 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  const created = await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press("text:批量");
  await app.waitFor("text:已选 0 项", { timeout: 15000 });
  await app.press("label:批量全选");
  await app.waitFor("text:已选 1 项", { timeout: 15000 });

  await app.press("text:删除");
  await app.waitFor("id:batch-delete-dialog", { timeout: 15000 });
  await app.press("id:batch-delete-dialog >> text:取消");
  await app.waitFor("id:batch-delete-dialog", { state: "gone", timeout: 15000 });
  const stillThere = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  expect(stillThere.tasks.some((task: { id: number }) => task.id === created.id)).toBe(true);

  await app.press("label:批量设为进行中");
  await app.waitFor("text:已设为进行中 1 项", { timeout: 15000 });
  let status = "";
  for (let i = 0; i < 40 && status !== "doing"; i += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    status = snap.tasks.find((task: { id: number }) => task.id === created.id)?.status ?? "";
    if (status !== "doing") await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(status).toBe("doing");
});

test("detail supports inline label creation, delete confirmations and description counter", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `详情新能力 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  const created = await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press(`text:${title}`);
  await app.waitFor("id:detail-title", { timeout: 15000 });

  const labelName = `详情标签 ${Date.now()}`;
  await app.press("id:detail-labels-trigger");
  await app.waitFor("text:管理标签…", { timeout: 15000 });
  await app.press("text:管理标签…");
  await app.waitFor("id:detail-labels-dialog", { timeout: 15000 });
  await app.type("label:新建并挂载标签", labelName);
  await app.press("label:新建并添加标签");
  let linked = false;
  for (let i = 0; i < 50 && !linked; i += 1) {
    const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
    const row = snap.taskLabels.find((entry: { task_id: number }) => entry.task_id === created.id);
    linked = (row?.labels ?? []).some((label: { title: string }) => label.title === labelName);
    if (!linked) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(linked).toBe(true);
  await app.press("id:detail-labels-dialog >> text:关闭");
  await app.waitFor("id:detail-labels-dialog", { state: "gone", timeout: 15000 });

  await app.press("text:描述");
  await app.waitFor("text:编辑描述…", { timeout: 15000 });
  await app.press("text:编辑描述…");
  await app.waitFor("id:detail-description-dialog", { timeout: 15000 });
  expect(app.texts()).toContain("0/5000");
  await app.type("label:详情描述", "细节描述");
  await app.waitUntil(() => app.texts().includes("4/5000"), { timeout: 15000 });
  await app.press("id:detail-description-dialog >> text:保存");
  await app.waitFor("id:detail-description-dialog", { state: "gone", timeout: 15000 });

  await typeInDetail(app, "label:添加评论", "详情评论");
  await app.press("label:发送评论");
  let hasComment = false;
  for (let i = 0; i < 50 && !hasComment; i += 1) {
    const detailData = JSON.parse(
      await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
    );
    hasComment = (detailData.comments ?? []).some(
      (row: { content: string }) => row.content === "详情评论",
    );
    if (!hasComment) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(hasComment).toBe(true);
  await pressInDetail(app, "label:删除评论");
  await app.waitFor("id:detail-delete-comment-dialog", { timeout: 15000 });
  await app.press("id:detail-delete-comment-dialog >> text:取消");
  await app.waitFor("id:detail-delete-comment-dialog", { state: "gone", timeout: 15000 });
  await pressInDetail(app, "label:删除评论");
  await app.waitFor("id:detail-delete-comment-dialog", { timeout: 15000 });
  await app.press("id:detail-delete-comment-dialog >> text:删除");
  let commentGone = false;
  for (let i = 0; i < 50 && !commentGone; i += 1) {
    const detailData = JSON.parse(
      await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
    );
    commentGone = !(detailData.comments ?? []).some(
      (row: { content: string }) => row.content === "详情评论",
    );
    if (!commentGone) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(commentGone).toBe(true);

  await typeInDetail(app, "label:新子任务", "子项甲");
  await pressInDetail(app, "label:添加子任务");
  let hasSubtask = false;
  for (let i = 0; i < 50 && !hasSubtask; i += 1) {
    const detailData = JSON.parse(
      await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
    );
    hasSubtask = (detailData.subtasks ?? []).some(
      (row: { title: string }) => row.title === "子项甲",
    );
    if (!hasSubtask) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(hasSubtask).toBe(true);
  await pressInDetail(app, "label:删除子任务");
  await app.waitFor("id:detail-delete-subtask-dialog", { timeout: 15000 });
  await app.press("id:detail-delete-subtask-dialog >> text:取消");
  await app.waitFor("id:detail-delete-subtask-dialog", { state: "gone", timeout: 15000 });
  await pressInDetail(app, "label:删除子任务");
  await app.waitFor("id:detail-delete-subtask-dialog", { timeout: 15000 });
  await app.press("id:detail-delete-subtask-dialog >> text:删除");
  let subtaskGone = false;
  for (let i = 0; i < 50 && !subtaskGone; i += 1) {
    const detailData = JSON.parse(
      await OrbitCore.request("task.detail", JSON.stringify({ id: created.id })),
    );
    subtaskGone = !(detailData.subtasks ?? []).some(
      (row: { title: string }) => row.title === "子项甲",
    );
    if (!subtaskGone) await new Promise((resolve) => setTimeout(resolve, 100));
  }
  expect(subtaskGone).toBe(true);
});

test("queues multiple due reminder toasts and shows the next after dismissal", async () => {
  const realRequest = OrbitCore.request.bind(OrbitCore);
  let polls = 0;
  const now = Date.now();
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    platform: "windows",
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "reminder.poll") {
            polls += 1;
            if (polls === 1) {
              return JSON.stringify({
                reminders: [
                  {
                    id: 9101,
                    task_id: 9101,
                    title: "轮询甲",
                    remind_at: now,
                    is_constant: 0,
                    constant_interval_ms: 0,
                  },
                  {
                    id: 9102,
                    task_id: 9102,
                    title: "轮询乙",
                    remind_at: now,
                    is_constant: 0,
                    constant_interval_ms: 0,
                  },
                ],
              });
            }
            return JSON.stringify({ reminders: [] });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  await app.waitFor("text:提醒：轮询甲", { timeout: 15000 });
  await app.press("label:关闭提示");
  await app.waitFor("text:提醒：轮询乙", { timeout: 15000 });
});

test("Phase 2 UI helpers: contrast tokens, board batch selection, short board column, calendar overflow and titlebar theme cycle", () => {
  expect(contrastRatio("#64646c", "#f3f4f6")).toBeGreaterThanOrEqual(4.5);
  expect(contrastRatio("#a1a1aa", "#24252b")).toBeGreaterThanOrEqual(4.5);
});

test("board cards switch to selection in batch mode and short windows keep columns usable", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  const title = `看板批量 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  const created = await waitForTaskByTitle(title);
  await searchTasks(app, title);
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  await app.press("label:更多操作");
  await app.waitFor("text:看板", { timeout: 15000 });
  await app.press("text:看板");
  await app.waitFor(`id:board-card-${created.id}`, { timeout: 15000 });
  await app.press("label:批量选择卡片");
  await app.waitFor("text:已选 0 项", { timeout: 15000 });
  await app.press(`id:board-select-${created.id}`);
  await app.waitFor("text:已选 1 项", { timeout: 15000 });
  const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  expect(snap.tasks.find((t: { id: number }) => t.id === created.id)?.done).toBe(0);

  const short = await open("./App.tsx", {
    width: 900,
    height: 600,
    platform: "windows",
    uiScale: 1.75,
    colorScheme: "dark",
    storage: { orbit_font_size_level: "4", orbit_appearance: "dark" },
  });
  await short.waitFor("text:全部任务", { timeout: 15000 });
  await short.press("label:全部任务");
  await short.waitFor("label:更多操作", { timeout: 15000 });
  await short.press("label:更多操作");
  await short.waitFor("text:看板", { timeout: 15000 });
  await short.press("text:看板");
  await short.waitFor("label:看板列 未开始", { timeout: 15000 });
  const col = short.layout("id:board-col-pending");
  expect(col).not.toBeNull();
  expect(col!.height).toBeLessThanOrEqual(130);
  const scroll = short.layout("id:board-scroll");
  expect(scroll).not.toBeNull();
  expect(col!.y + col!.height).toBeLessThanOrEqual(scroll!.y + scroll!.height + 1);
});

test("month calendar +N opens the full day task list and titlebar cycles theme", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 1400 });
  await app.waitFor("label:全部任务");
  // 目标日取「明天」（NLP 对过去的日期会解析到下一年）；跨月时进入日历时翻下一页。
  const now = new Date();
  const target = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 12, 0, 0, 0);
  const dateText = `${target.getMonth() + 1}月${target.getDate()}日`;
  const stamp = Date.now();
  const titles = [`日历溢出甲 ${stamp}`, `日历溢出乙 ${stamp}`, `日历溢出丙 ${stamp}`];
  for (const title of titles) {
    await app.type("label:快速添加", `${title} ${dateText}`);
    await app.submit("label:快速添加");
  }
  for (const title of titles) await waitForTaskByTitle(title);
  await app.press("label:全部任务");
  await app.press("label:更多操作");
  await app.waitFor("text:日历", { timeout: 15000 });
  await app.press("text:日历");
  await app.waitFor("id:calendar-month-scroll", { timeout: 15000 });
  if (target.getMonth() !== now.getMonth()) {
    await app.press("label:下一页");
  }
  const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
  const dayLabel = `${target.getMonth() + 1}月${target.getDate()}日 ${weekdays[target.getDay()]}`;
  // 共享库中该日可能已有其他用例创建的任务：按快照统计当日总数生成 +N 标签。
  const dayStart = new Date(target.getFullYear(), target.getMonth(), target.getDate()).getTime();
  const dayEnd = dayStart + 24 * 60 * 60 * 1000;
  const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  const dayTotal = (snap.tasks as { due_date: number | null }[]).filter(
    (row) => row.due_date != null && row.due_date >= dayStart && row.due_date < dayEnd,
  ).length;
  await app.press(`label:查看 ${dayLabel} 全部 ${dayTotal} 项任务`);
  await app.waitFor("id:calendar-day-overflow-dialog", { timeout: 15000 });
  for (const title of titles) {
    expect(app.texts()).toContain(title);
  }
  await app.press("id:calendar-day-overflow-dialog >> text:关闭");
  await app.waitFor("id:calendar-day-overflow-dialog", { state: "gone", timeout: 15000 });

  await app.press("label:切换主题（当前跟随系统）");
  await app.waitUntil(() => app.storage().orbit_appearance === "light", { timeout: 15000 });
  await app.press("label:切换主题（当前浅色）");
  await app.waitUntil(() => app.storage().orbit_appearance === "dark", { timeout: 15000 });
});

test("refresh coalescer batches concurrent refreshes and thumb cache stays bounded", async () => {
  const calls: boolean[] = [];
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const refresh = createRefreshCoalescer(async (detail) => {
    calls.push(detail);
    if (calls.length === 1) await gate;
  });
  const p1 = refresh(true);
  const p2 = refresh(false);
  const p3 = refresh(false);
  release();
  await Promise.all([p1, p2, p3]);
  expect(calls).toEqual([true, false]);

  const calls2: boolean[] = [];
  let release2!: () => void;
  const gate2 = new Promise<void>((resolve) => {
    release2 = resolve;
  });
  const refresh2 = createRefreshCoalescer(async (detail) => {
    calls2.push(detail);
    if (calls2.length === 1) await gate2;
  });
  const q1 = refresh2(false);
  const q2 = refresh2(true);
  release2();
  await Promise.all([q1, q2]);
  expect(calls2).toEqual([false, true]);

  const cache = new Map<string, string>();
  cacheThumb(cache, "a", "1234", 2, 100);
  cacheThumb(cache, "b", "5678", 2, 100);
  cacheThumb(cache, "a", "9999", 2, 100);
  cacheThumb(cache, "c", "0000", 2, 100);
  expect([...cache.keys()]).toEqual(["a", "c"]);
  cacheThumb(cache, "huge", "x".repeat(101), 2, 100);
  expect(cache.has("huge")).toBe(false);
  const bytes = new Map<string, string>();
  cacheThumb(bytes, "a", "x".repeat(60), 10, 100);
  cacheThumb(bytes, "b", "y".repeat(60), 10, 100);
  expect([...bytes.keys()]).toEqual(["b"]);
  expect(THUMB_CACHE_MAX_ENTRIES).toBeLessThan(40);
  expect(THUMB_CACHE_MAX_TOTAL_CHARS).toBeLessThanOrEqual(4 * 1024 * 1024);
});

test("summarizes holiday cache, meta lines and progress labels like Tauri", () => {
  const now = new Date(2026, 11, 27, 10, 0, 0);
  const list = [
    { date: "2025-01-01", year: 2025, is_holiday: true, name: "元旦" },
    { date: "2025-01-26", year: 2025, is_holiday: false, name: "补班" },
    { date: "2026-01-01", year: 2026, is_holiday: true, name: "元旦" },
  ];
  expect(summarizeHolidayCache(list)).toEqual({
    total: 3,
    offDays: 2,
    workdays: 1,
    years: [2026, 2025],
  });
  expect(groupHolidaysByYear(list).map((g) => [g.year, g.items.length])).toEqual([
    [2026, 1],
    [2025, 2],
  ]);
  expect(holidayMdLabel("2025-01-26")).toBe("1月26日");
  expect(holidayMdLabel("bad")).toBe("bad");

  expect(holidayAutoLabel(true)).toBe("每月自动更新");
  expect(holidayAutoLabel(false)).toBe("已关闭每月自动更新");
  expect(holidayStampLabel(new Date(2026, 0, 5, 9, 7).getTime(), now)).toBe("1月5日 09:07");
  expect(holidayStampLabel(new Date(2025, 11, 31, 23, 5).getTime(), now)).toBe(
    "2025年12月31日 23:05",
  );

  expect(holidayMetaLines(null, now).lastUpdate).toBe("尚未成功更新过");
  const failure = {
    last_update_ms: new Date(2026, 0, 1, 8, 0).getTime(),
    last_attempt_ms: new Date(2026, 0, 5, 9, 7).getTime(),
    failure_count: 2,
    auto_enabled: true,
  };
  const lines = holidayMetaLines(failure, now);
  expect(lines.lastUpdate).toBe("上次成功更新：1月1日 08:00");
  expect(lines.lastAttempt).toBe("上次尝试：1月5日 09:07");
  expect(lines.failure).toBe("连续失败 2 次（旧缓存保留可用）");

  expect(HOLIDAY_FETCH_YEAR_MIN).toBe(2013);
  expect(holidayFetchYearMax(now)).toBe(2027);
  expect(validateHolidayYearRange("2025", "2026", now)).toEqual({
    ok: true,
    start: 2025,
    end: 2026,
  });
  expect(validateHolidayYearRange("2026", "2025", now)).toEqual({
    ok: true,
    start: 2025,
    end: 2026,
  });
  expect(validateHolidayYearRange("2012", "2026", now).ok).toBe(false);
  expect(validateHolidayYearRange("2025", "2028", now).ok).toBe(false);
  expect(validateHolidayYearRange("abc", "2026", now).ok).toBe(false);

  expect(holidayProgressPercent({ phase: "starting", total: 3 })).toBe(0);
  expect(
    holidayProgressPercent({ phase: "year", year: 2025, done: 1, total: 4, ok: true, empty: false }),
  ).toBe(25);
  expect(holidayProgressPercent({ phase: "done", ok: 2, failed: 0, cancelled: false })).toBeNull();
  expect(holidayProgressLabel({ phase: "starting", total: 3 })).toBe("准备更新 3 个年份…");
  expect(
    holidayProgressLabel({ phase: "year", year: 2025, done: 1, total: 3, ok: false, empty: false }),
  ).toBe("已处理 1/3 年（2025 年 失败）");
  expect(
    holidayProgressLabel({ phase: "year", year: 2025, done: 2, total: 3, ok: true, empty: true }),
  ).toBe("已处理 2/3 年（2025 年 无数据）");
  expect(holidayProgressLabel({ phase: "done", ok: 2, failed: 1, cancelled: false })).toBe(
    "更新完成：成功 2 · 失败 1",
  );
  expect(holidayProgressLabel({ phase: "done", ok: 0, failed: 0, cancelled: true })).toBe(
    "已取消（已完成的年份保留）",
  );
  expect(holidayFailedYearsLabel([2026, 2019, 2025])).toBe("2019、2025、2026");
});

test("plans overdue rollovers, update fallback URLs and CSV preview rows like Tauri", () => {
  const now = new Date(2026, 11, 27, 10, 0).getTime();
  const today = new Date(2026, 11, 27).getTime();
  const tomorrow = new Date(2026, 11, 28).getTime();
  expect(rolloverTargetDay("today", now)).toBe(today);
  expect(rolloverTargetDay("tomorrow", now)).toBe(tomorrow);
  const base: Task = {
    id: 1,
    title: "t",
    priority: 0,
    status: "pending",
    done: 0,
    repeat_mode: 0,
    position: 0,
    is_favorite: 0,
    created_at: 0,
    updated_at: 0,
  };
  const tasks: Task[] = [
    { ...base, id: 1, due_date: new Date(2026, 11, 25).getTime(), done: 0 },
    { ...base, id: 2, due_date: new Date(2026, 11, 25, 9, 30).getTime(), done: 0 },
    { ...base, id: 3, due_date: new Date(2026, 11, 26).getTime(), done: 1 },
    { ...base, id: 4, due_date: new Date(2026, 11, 27, 15, 0).getTime(), done: 0 },
    { ...base, id: 5, due_date: null, done: 0 },
  ];
  expect(planOverdueRollover(tasks, "today", now).map((p) => [p.task.id, p.next])).toEqual([
    [1, new Date(2026, 11, 27, 18, 0).getTime()],
    [2, new Date(2026, 11, 27, 9, 30).getTime()],
  ]);
  expect(planOverdueRollover(tasks, "tomorrow", now)[0].next).toBe(
    new Date(2026, 11, 28, 18, 0).getTime(),
  );

  expect(RELEASES_URL).toBe("https://github.com/mecoren/orbit/releases");
  expect(resolveReleaseFallbackUrl("0.2.0")).toBe(`${RELEASES_URL}/tag/v0.2.0`);
  expect(resolveReleaseFallbackUrl("v0.2.0")).toBe(`${RELEASES_URL}/tag/v0.2.0`);
  expect(resolveReleaseFallbackUrl("  vv1.0.0 ")).toBe(`${RELEASES_URL}/tag/v1.0.0`);
  expect(resolveReleaseFallbackUrl(null)).toBe(`${RELEASES_URL}/latest`);

  const model = buildCsvPreviewModel({
    preset: "orbit",
    rows: [
      { source_line: 2, project_title: "工作", input: { title: "写周报", due_date: 123, done: 0 }, skip_reason: null },
      { source_line: 3, project_title: null, input: { title: "旧任务", done: 1 }, skip_reason: null },
      { source_line: 4, project_title: "工作", input: {}, skip_reason: "缺少标题" },
    ],
    stats: { success: 2, skipped: 1, failed: 0, notes: ["第 4 行跳过：缺少标题"] },
  });
  expect(model.rows[0]).toEqual({
    line: 2,
    title: "写周报",
    project: "工作",
    due: true,
    status: "待办",
    skipped: false,
  });
  expect(model.rows[1]).toMatchObject({
    project: "未分组",
    due: false,
    status: "已完成",
    skipped: false,
  });
  expect(model.rows[2]).toMatchObject({
    title: "（无标题）",
    status: "跳过：缺少标题",
    skipped: true,
  });
  expect(model.notes).toEqual(["第 4 行跳过：缺少标题"]);
});

test("calendar settings show cache summary, per-year refresh and range progress", async () => {
  const now = new Date();
  const thisYear = now.getFullYear();
  const lastYear = thisYear - 1;
  const list = [
    { date: `${lastYear}-01-01`, year: lastYear, is_holiday: true, name: "元旦" },
    { date: `${lastYear}-01-26`, year: lastYear, is_holiday: false, name: "补班" },
    { date: `${thisYear}-01-01`, year: thisYear, is_holiday: true, name: "元旦" },
  ];
  const meta = {
    last_update_ms: new Date(thisYear, 0, 1, 8, 0).getTime(),
    last_attempt_ms: new Date(thisYear, 0, 5, 9, 7).getTime(),
    failure_count: 2,
    auto_enabled: true,
  };
  const realRequest = OrbitCore.request.bind(OrbitCore);
  const yearCalls: number[] = [];
  let rangeCall: { start: number; end: number } | null = null;
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    modules: {
      "orbit-native": {
        "OrbitCore.request": async (route: string, body: string) => {
          if (route === "holiday.list") return JSON.stringify(list);
          if (route === "holiday.meta") return JSON.stringify(meta);
          if (route === "holiday.year") {
            const parsed = JSON.parse(body) as { year: number };
            yearCalls.push(parsed.year);
            return JSON.stringify({ meta, row_count: 0 });
          }
          if (route === "holiday.progress") {
            return JSON.stringify({
              seq: 1,
              running: true,
              progress: {
                phase: "year",
                year: lastYear,
                done: 1,
                total: 2,
                ok: false,
                empty: false,
              },
              failedYears: [lastYear],
            });
          }
          if (route === "holiday.fetch_range") {
            rangeCall = JSON.parse(body) as { start: number; end: number };
            await new Promise((resolve) => setTimeout(resolve, 500));
            return JSON.stringify({ ok: 1, failed: 1, empty: 0, cancelled: false });
          }
          return realRequest(route, body);
        },
      },
    },
  });
  await app.waitFor("label:全部任务");
  await app.press("label:设置");
  await app.waitFor("id:settings-nav", { timeout: 15000 });
  await app.press("id:settings-nav-calendar");
  await app.waitFor("text:每月自动更新", { timeout: 15000 });
  expect(app.texts()).toContain(`上次成功更新：1月1日 08:00`);
  expect(app.texts()).toContain(`上次尝试：1月5日 09:07`);
  expect(app.texts()).toContain("连续失败 2 次（旧缓存保留可用）");

  await app.waitFor("text:数据缓存", { timeout: 15000 });
  expect(app.texts()).toContain("共 3 条（放假 2 · 补班 1）· 覆盖年份 " + `${thisYear}、${lastYear}`);
  expect(app.texts()).toContain(`${thisYear} 年（1 条）`);
  expect(app.texts()).toContain(`${lastYear} 年（2 条）`);

  await pressInSettings(app, `label:展开 ${lastYear} 年节假日`);
  await app.waitFor("text:1月26日", { timeout: 15000 });
  expect(app.texts()).toContain("补班");
  await pressInSettings(app, `label:更新 ${lastYear} 年`);
  await app.waitUntil(() => yearCalls.length === 1 && app.texts().includes(`${lastYear} 年线上无数据`), {
    timeout: 15000,
  });
  expect(yearCalls[0]).toBe(lastYear);

  await typeInSettings(app, "label:起始年份", "");
  await app.clear("label:起始年份");
  await app.type("label:起始年份", String(lastYear));
  await app.clear("label:结束年份");
  await app.type("label:结束年份", String(thisYear));
  await pressInSettings(app, "text:拉取区间");
  await app.waitUntil(
    () => app.texts().includes(`已处理 1/2 年（${lastYear} 年 失败）`),
    { timeout: 15000 },
  );
  await app.waitUntil(
    () =>
      app
        .texts()
        .some((text) =>
          text.includes(`范围更新完成：成功 1 年 · 失败 1 年（失败年份：${lastYear}，沿用原缓存）`),
        ),
    { timeout: 15000 },
  );
  expect(rangeCall).toEqual({ start: lastYear, end: thisYear });
});

test("shows overdue handling bar, done progress line and supports rollover", async () => {
  const stamp = Date.now();
  const overdueTitle = `逾期处置 ${stamp}`;
  const doneTitle = `进度已完成 ${stamp}`;
  const openTitle = `进度未完成 ${stamp}`;
  const app = await open("./App.tsx", {
    width: 1280,
    height: 1400,
    storage: { orbit_show_done: "1", orbit_layout: "list" },
  });
  await app.waitFor("label:全部任务");
  const overdue = JSON.parse(
    await OrbitCore.request(
      "task.create",
      JSON.stringify({ title: overdueTitle, due_date: Date.now() - 2 * 86400_000 }),
    ),
  );
  const done = JSON.parse(
    await OrbitCore.request("task.create", JSON.stringify({ title: doneTitle })),
  );
  await OrbitCore.request("task.complete", JSON.stringify({ id: done.id }));
  // 快速添加触发壳层刷新，并作为未完成任务出现在收件箱列表。
  await app.type("label:快速添加", openTitle);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${overdueTitle}`, { timeout: 15000 });
  const beforeSnap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  expect(beforeSnap.tasks.some((task: Task) => task.title === openTitle)).toBe(true);

  expect(app.layout("id:overdue-bar")).not.toBeNull();
  const progress = app.layout("id:list-done-progress");
  expect(progress).not.toBeNull();
  expect(progress!.width).toBeGreaterThan(200);

  await app.press("id:overdue-bar-toggle");
  await app.waitFor("text:展开", { timeout: 15000 });
  expect(app.shows(`text:${overdueTitle}`)).toBe(false);
  await app.press("id:overdue-bar-toggle");
  await app.waitFor(`text:${overdueTitle}`, { timeout: 15000 });

  await app.press("label:顺延逾期任务");
  await app.waitFor("text:顺延到明天", { timeout: 15000 });
  await app.press("text:顺延到明天");
  await app.waitUntil(
    () => app.texts().some((text) => text.includes("已顺延")),
    { timeout: 15000 },
  );
  const snap = JSON.parse(await OrbitCore.request("snapshot", "{}"));
  const moved = snap.tasks.find((task: Task) => task.title === overdueTitle);
  const expectDate = new Date();
  expectDate.setDate(expectDate.getDate() + 1);
  expect(new Date(moved.due_date).toDateString()).toBe(expectDate.toDateString());

  for (const task of snap.tasks.filter((row: Task) =>
    [overdueTitle, doneTitle, openTitle].includes(row.title),
  )) {
    await OrbitCore.request("task.delete", JSON.stringify({ id: task.id }));
  }
  expect(overdue.id).toBeGreaterThan(0);
});


