#!/usr/bin/env node
/**
 * cmp-scorecard.mjs — CMP 桌面性能记分板门禁（零依赖，fail-closed）。
 *
 * 读取 `CmpScorecardTest` 产出的 `cmp-scorecard.json`，对照
 * `perf-metrics/cmp-scorecard-baselines.json` 的 gates 判定：
 * - 缺少结果文件、缺少任一必需指标、gate 缺失/非法、指标超限 → exit 1
 * - `--record` 只回写 measured，不改 gates
 * - `--run` 先执行定向 Gradle 测试再判定
 *
 * 用法：
 *   node perf-metrics/cmp-scorecard.mjs --run --gate
 *   node perf-metrics/cmp-scorecard.mjs --gate
 *   node perf-metrics/cmp-scorecard.mjs --record
 *   node perf-metrics/cmp-scorecard.mjs --self-test
 */
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const APP = path.join(ROOT, 'apps', 'mobile-cmp');
const BASELINE = path.join(ROOT, 'perf-metrics', 'cmp-scorecard-baselines.json');
const DEFAULT_RESULT = path.join(APP, 'composeApp', 'build', 'perf', 'cmp-scorecard.json');
const WORKLOADS = ['1000', '20000', '100000'];

const argv = process.argv.slice(2);
const GATE = argv.includes('--gate');
const RECORD = argv.includes('--record');
const RUN = argv.includes('--run');
const SELF_TEST = argv.includes('--self-test');
const arg = (name) => {
  const i = argv.indexOf(name);
  return i >= 0 && argv[i + 1] ? argv[i + 1] : '';
};
const RESULT = path.resolve(arg('--file') || process.env.ORBIT_SCORECARD_OUT || DEFAULT_RESULT);

function valueAt(source, key) {
  return String(key)
    .split('.')
    .reduce((value, part) => (value != null && typeof value === 'object' ? value[part] : undefined), source);
}

export function evaluateScorecard({ result, baseline }) {
  const failures = [];
  if (!result || typeof result !== 'object') return { failures: ['结果文件为空或格式非法'] };
  if (!baseline || typeof baseline !== 'object') return { failures: ['基线文件为空或格式非法'] };
  const required = baseline.requiredMetrics;
  if (!Array.isArray(required) || required.length === 0) failures.push('requiredMetrics 缺失');
  const gates = baseline.gates;
  if (!gates || typeof gates !== 'object' || Object.keys(gates).length === 0) failures.push('gates 缺失');
  for (const workload of WORKLOADS) {
    const metrics = valueAt(result, `workloads.${workload}`);
    if (!metrics || typeof metrics !== 'object') {
      failures.push(`缺少工作负载 ${workload}`);
      continue;
    }
    for (const metric of required || []) {
      const value = metrics[metric];
      if (typeof value !== 'number' || !Number.isFinite(value)) {
        failures.push(`指标缺失/非法: ${workload}.${metric}`);
      }
    }
  }
  for (const [key, gate] of Object.entries(gates || {})) {
    const value = valueAt(result, `workloads.${key}`);
    if (typeof value !== 'number' || !Number.isFinite(value)) {
      failures.push(`gate 指标缺失: ${key}`);
      continue;
    }
    if (!['>=', '<=', '=='].includes(gate?.op) || typeof gate?.limit !== 'number' || !Number.isFinite(gate.limit)) {
      failures.push(`gate 非法: ${key}`);
      continue;
    }
    if (gate.op === '>=' && value < gate.limit) failures.push(`${key}=${value} < 下限 ${gate.limit}`);
    if (gate.op === '<=' && value > gate.limit) failures.push(`${key}=${value} > 上限 ${gate.limit}`);
    if (gate.op === '==' && value !== gate.limit) failures.push(`${key}=${value} != ${gate.limit}`);
  }
  return { failures };
}

function runGradle() {
  const gradlew = process.platform === 'win32' ? 'gradlew.bat' : './gradlew';
  const proc = spawnSync(
    gradlew,
    [':composeApp:desktopTest', '--tests', 'cn.wait.orbit.cmp.CmpScorecardTest', '--console=plain'],
    { cwd: APP, stdio: 'inherit', env: process.env, shell: process.platform === 'win32' },
  );
  if (proc.status !== 0) {
    console.error(`[cmp-scorecard] Gradle 执行失败：exit=${proc.status ?? 'null'}`);
    process.exit(1);
  }
}

function selfTest() {
  const base = {
    requiredMetrics: ['a'],
    gates: {
      '20000.a': { op: '<=', limit: 10 },
      '100000.b': { op: '>=', limit: 1000 },
    },
  };
  const ok = {
    workloads: {
      1000: { a: 1 },
      20000: { a: 5, b: 10 },
      100000: { a: 5, b: 2000 },
    },
  };
  const failMissing = evaluateScorecard({ result: { workloads: ok.workloads }, baseline: { ...base, gates: { ...base.gates, '20000.missing': { op: '<=', limit: 1 } } } });
  const failGate = evaluateScorecard({ result: ok, baseline: { ...base, gates: { ...base.gates, '20000.a': { op: '<=', limit: 4 } } } });
  const failMetric = evaluateScorecard({ result: { workloads: { ...ok.workloads, 20000: { b: 10 } } }, baseline: base });
  const failThreshold = evaluateScorecard({ result: ok, baseline: { ...base, gates: { '20000.a': { op: '<=', limit: Number.NaN } } } });
  const lowWriteAmp = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], createWriteAmplificationRatio: 999 } } },
    baseline: {
      ...base,
      gates: { '20000.createWriteAmplificationRatio': { op: '>=', limit: 1000 } },
    },
  });
  const lowSearchMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], searchMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.searchMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowWarmFilter = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], filterWarmSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.filterWarmSpeedup': { op: '>=', limit: 1000 } } },
  });
  const highMissLatency = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], searchMissMs: 0.03 } } },
    baseline: { ...base, gates: { '100000.searchMissMs': { op: '<=', limit: 0.02 } } },
  });
  const lowStructuredMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], searchStructuredMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.searchStructuredMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowKeywordMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], filterKeywordMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.filterKeywordMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowSummary = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], summarySpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.summarySpeedup': { op: '>=', limit: 1000 } } },
  });
  const highSummaryAfterEdit = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], todaySummaryAfterEditMs: 9 } } },
    baseline: { ...base, gates: { '100000.todaySummaryAfterEditMs': { op: '<=', limit: 4 } } },
  });
  const highToggle = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], singleToggleAvgMs: 50 } } },
    baseline: { ...base, gates: { '100000.singleToggleAvgMs': { op: '<=', limit: 10 } } },
  });
  // 第四十六轮新增负向断言（命中候选 / 列表 / 筛选器 / 日历 / Logbook / 提醒 / 关联索引 / 写路径）。
  const lowSearchHit = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], searchHitSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.searchHitSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowListMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], listStructuredMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.listStructuredMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowSavedMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], savedFilterMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.savedFilterMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowCalendarMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], calendarRangeMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.calendarRangeMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const highCalendarHit = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], calendarRangeHitMs: 30 } } },
    baseline: { ...base, gates: { '100000.calendarRangeHitMs': { op: '<=', limit: 20 } } },
  });
  const lowLogbookMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], logbookMissSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.logbookMissSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowReminderMiss = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], reminderLookupSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.reminderLookupSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowRelationLookup = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], relationLookupSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.relationLookupSpeedup': { op: '>=', limit: 1000 } } },
  });
  const highCommentLatency = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], addCommentAvgMs: 9 } } },
    baseline: { ...base, gates: { '100000.addCommentAvgMs': { op: '<=', limit: 6 } } },
  });
  // 第四十八轮负向断言（拼音倒排命中/索引体积、根装配 O(1) 摘要）。
  const lowPinyinHit = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], pinyinHitSpeedup: 499 } } },
    baseline: { ...base, gates: { '100000.pinyinHitSpeedup': { op: '>=', limit: 500 } } },
  });
  const highPinyinIndex = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], pinyinIndexBytes: 25000000 } } },
    baseline: { ...base, gates: { '100000.pinyinIndexBytes': { op: '<=', limit: 20000000 } } },
  });
  const lowHomeSummary = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], homeSummarySpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.homeSummarySpeedup': { op: '>=', limit: 1000 } } },
  });
  const highHomeAfterEdit = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], homeSummaryAfterEditMs: 3 } } },
    baseline: { ...base, gates: { '100000.homeSummaryAfterEditMs': { op: '<=', limit: 2 } } },
  });
  // 第五十轮负向断言（小组件 Top-7 增量缓存 insights）。
  const lowInsights = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], insightsSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.insightsSpeedup': { op: '>=', limit: 1000 } } },
  });
  const highInsightsAfterEdit = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], insightsAfterEditMs: 5 } } },
    baseline: { ...base, gates: { '100000.insightsAfterEditMs': { op: '<=', limit: 3 } } },
  });
  // 第五十一轮负向断言（设置页小组件刷新与每日摘要预览 O(1)）。
  const lowWidgetRefresh = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], widgetRefreshSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.widgetRefreshSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowSettingsDigest = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], settingsDigestSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.settingsDigestSpeedup': { op: '>=', limit: 1000 } } },
  });
  // 第五十二轮负向断言（四象限分桶 O(1) 缓存）。
  const lowMatrix20k = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], matrixSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.matrixSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowMatrix100k = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], matrixSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.matrixSpeedup': { op: '>=', limit: 1000 } } },
  });
  // 第五十八轮负向断言（周回顾三组归集单槽 memo）。
  const lowWeeklyReview20k = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], weeklyReviewSpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.weeklyReviewSpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowWeeklyReview100k = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], weeklyReviewSpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.weeklyReviewSpeedup': { op: '>=', limit: 1000 } } },
  });
  // 第六十轮负向断言（规划今天预览单槽 memo）。
  const lowPlanDay20k = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 20000: { ...ok.workloads[20000], planDaySpeedup: 999 } } },
    baseline: { ...base, gates: { '20000.planDaySpeedup': { op: '>=', limit: 1000 } } },
  });
  const lowPlanDay100k = evaluateScorecard({
    result: { workloads: { ...ok.workloads, 100000: { ...ok.workloads[100000], planDaySpeedup: 999 } } },
    baseline: { ...base, gates: { '100000.planDaySpeedup': { op: '>=', limit: 1000 } } },
  });
  const checks = [
    ['missing gated metric fails', failMissing.failures.length > 0],
    ['limit exceeded fails', failGate.failures.length > 0],
    ['missing required metric fails', failMetric.failures.length > 0],
    ['invalid threshold fails', failThreshold.failures.length > 0],
    ['structural write amplification below 1000x fails', lowWriteAmp.failures.length > 0],
    ['search miss speedup below 1000x fails', lowSearchMiss.failures.length > 0],
    ['warm filter speedup below 1000x fails', lowWarmFilter.failures.length > 0],
    ['search miss latency over cap fails', highMissLatency.failures.length > 0],
    ['structured search miss speedup below 1000x fails', lowStructuredMiss.failures.length > 0],
    ['keyword filter miss speedup below 1000x fails', lowKeywordMiss.failures.length > 0],
    ['summary speedup below 1000x fails', lowSummary.failures.length > 0],
    ['summary after edit latency over cap fails', highSummaryAfterEdit.failures.length > 0],
    ['single toggle latency over cap fails', highToggle.failures.length > 0],
    ['search hit speedup below 1000x fails', lowSearchHit.failures.length > 0],
    ['list structured miss speedup below 1000x fails', lowListMiss.failures.length > 0],
    ['saved filter miss speedup below 1000x fails', lowSavedMiss.failures.length > 0],
    ['calendar range miss speedup below 1000x fails', lowCalendarMiss.failures.length > 0],
    ['calendar range hit latency over cap fails', highCalendarHit.failures.length > 0],
    ['logbook miss speedup below 1000x fails', lowLogbookMiss.failures.length > 0],
    ['reminder lookup speedup below 1000x fails', lowReminderMiss.failures.length > 0],
    ['relation lookup speedup below 1000x fails', lowRelationLookup.failures.length > 0],
    ['comment write latency over cap fails', highCommentLatency.failures.length > 0],
    ['pinyin hit speedup below threshold fails', lowPinyinHit.failures.length > 0],
    ['pinyin index size over cap fails', highPinyinIndex.failures.length > 0],
    ['home summary speedup below 1000x fails', lowHomeSummary.failures.length > 0],
    ['home summary after edit latency over cap fails', highHomeAfterEdit.failures.length > 0],
    ['insights speedup below 1000x fails', lowInsights.failures.length > 0],
    ['insights after edit latency over cap fails', highInsightsAfterEdit.failures.length > 0],
    ['widget refresh speedup below 1000x fails', lowWidgetRefresh.failures.length > 0],
    ['settings digest speedup below 1000x fails', lowSettingsDigest.failures.length > 0],
    ['matrix 20k speedup below 1000x fails', lowMatrix20k.failures.length > 0],
    ['matrix 100k speedup below 1000x fails', lowMatrix100k.failures.length > 0],
    ['weekly review 20k speedup below 1000x fails', lowWeeklyReview20k.failures.length > 0],
    ['weekly review 100k speedup below 1000x fails', lowWeeklyReview100k.failures.length > 0],
    ['plan day 20k speedup below 1000x fails', lowPlanDay20k.failures.length > 0],
    ['plan day 100k speedup below 1000x fails', lowPlanDay100k.failures.length > 0],
    ['valid gate passes', evaluateScorecard({ result: ok, baseline: base }).failures.length === 0],
  ];
  const failed = checks.filter(([, pass]) => !pass);
  for (const [name, pass] of checks) console.log(`[cmp-scorecard:self-test] ${pass ? 'PASS' : 'FAIL'} ${name}`);
  if (failed.length) process.exit(1);
  console.log('[cmp-scorecard:self-test] SELF_TEST_OK');
  process.exit(0);
}

if (SELF_TEST) selfTest();
if (RUN) runGradle();

/** 源码守卫（第四十四轮）：倒排候选剪枝、结构桶增量与热路径单槽快路径不得被绕过。 */
function sourceGuards() {
  const failures = [];
  const common = path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'data');
  const searchIndex = readFileSync(path.join(common, 'SearchIndex.kt'), 'utf8');
  const repo = readFileSync(path.join(common, 'OrbitRepository.kt'), 'utf8');
  if (!searchIndex.includes('class SearchGramIndex') || !searchIndex.includes('fun candidates(')) {
    failures.push('SearchIndex 缺少 SearchGramIndex/候选剪枝');
  }
  if (!searchIndex.includes('incrementalBuckets(')) {
    failures.push('SearchIndex 结构变更缺少日期桶增量维护');
  }
  if (!repo.includes('index.candidates(qLower)')) {
    failures.push('OrbitRepository.search 未走倒排候选剪枝');
  }
  if (!repo.includes('taskListMemo') || !repo.includes('statsMemo')) {
    failures.push('OrbitRepository 缺少热路径单槽快路径');
  }
  // 第四十五轮：结构化过滤倒排、关键词候选、摘要直方图与写路径定位表不得被绕过。
  const filterIndexPath = path.join(common, 'TaskFilterIndex.kt');
  if (!existsSync(filterIndexPath)) {
    failures.push('缺少 TaskFilterIndex.kt');
  } else {
    const filterIndex = readFileSync(filterIndexPath, 'utf8');
    if (!filterIndex.includes('fun candidates(') || !filterIndex.includes('fun doneOn(')) {
      failures.push('TaskFilterIndex 缺少结构化候选剪枝/完成日 posting');
    }
    if (!filterIndex.includes('withChanges(')) {
      failures.push('TaskFilterIndex 缺少增量 overlay 维护');
    }
  }
  if (!repo.includes('ensureFilterIndex(active)') || !repo.includes('filter.candidates(query')) {
    failures.push('OrbitRepository.searchQuery 未走过滤倒排候选剪枝');
  }
  if (!repo.includes('candidates(options.keyword.lowercase())') || !repo.includes('filterWithCandidates')) {
    failures.push('OrbitRepository.taskList 关键词筛选未走候选剪枝');
  }
  if (!repo.includes('fun todaySummary(') || !repo.includes('fun quickViewCounts(') || !repo.includes('fun doneTasksOn(')) {
    failures.push('OrbitRepository 缺少摘要/完成列表 O(1) 接口');
  }
  if (!repo.includes('sourcePositionsOf(') || !repo.includes('replaceTaskAt(') || !repo.includes('changedActiveIndex')) {
    failures.push('OrbitRepository 写路径定位表/桶索引提示缺失');
  }
  const statsAcc = readFileSync(path.join(common, 'StatsAccumulator.kt'), 'utf8');
  if (!statsAcc.includes('fun todaySummary(') || !statsAcc.includes('fun quickViewCounts(') || !statsAcc.includes('dueLoadByDay')) {
    failures.push('StatsAccumulator 缺少摘要直方图');
  }
  const taskQuery = readFileSync(path.join(common, 'TaskQuery.kt'), 'utf8');
  if (!taskQuery.includes('fun filterWithCandidates(')) {
    failures.push('TaskQuery 缺少关键词候选过滤入口');
  }
  if (!searchIndex.includes('changedActiveIndex')) {
    failures.push('SearchIndex 缺少变更索引桶定位提示');
  }
  const todayStrip = readFileSync(path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'components', 'TodayStrip.kt'), 'utf8');
  if (!todayStrip.includes('summary: TodaySummary')) {
    failures.push('TodayStrip 未接仓库增量摘要');
  }
  // 第四十六轮：日历/Logbook/周回顾/保存筛选器/提醒/关联索引、搜索命中与写路径替换不得被绕过。
  const filterIndex = existsSync(filterIndexPath) ? readFileSync(filterIndexPath, 'utf8') : '';
  for (const token of ['fun listCandidates(', 'fun conditionsCandidates(', 'fun calendarDay(', 'fun dueBetween(', 'fun reminderCandidates(', 'fun stalledOpenCandidates(', 'fun updatedDay(']) {
    if (!filterIndex.includes(token)) failures.push(`TaskFilterIndex 缺少第四十六轮能力：${token}`);
  }
  for (const token of ['fun tasksDueBetween(', 'fun tasksDueOn(', 'fun tasksForCalendarDay(', 'fun logbookTasks(', 'fun savedFilterTasks(', 'fun savedFilterCount(', 'fun weeklyReview(', 'fun pendingReminders(', 'fun openReminderPairs(', 'RelationIndex(', 'tasksAllowedInOrder(', 'replaceTasksById(']) {
    if (!repo.includes(token)) failures.push(`OrbitRepository 缺少第四十六轮索引接口：${token}`);
  }
  const relationIndexPath = path.join(common, 'RelationIndex.kt');
  if (!existsSync(relationIndexPath)) {
    failures.push('缺少 RelationIndex.kt');
  } else {
    const relationIndex = readFileSync(relationIndexPath, 'utf8');
    if (!relationIndex.includes('fun of(') || !relationIndex.includes('fun count(')) {
      failures.push('RelationIndex 缺少 of/count 查询入口');
    }
  }
  const appShell = readFileSync(path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'App.kt'), 'utf8');
  if (!repo.includes('pendingReminders(now).forEach')) {
    failures.push('syncRemindersNow 未走 pendingReminders 候选');
  }
  if (!appShell.includes('repo.pendingReminders(now)') || !appShell.includes('repo.dueReminders(now).forEach')) {
    failures.push('App.kt 提醒启动路径未走 pendingReminders/dueReminders 候选');
  }
  const calendarScreen = readFileSync(path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'screens', 'CalendarScreen.kt'), 'utf8');
  for (const token of ['tasksDueBetween(', 'tasksDueOn(', 'tasksForCalendarDay(']) {
    if (!calendarScreen.includes(token)) failures.push(`CalendarScreen 未接索引查询：${token}`);
  }
  const logbookScreen = readFileSync(path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'screens', 'LogbookScreen.kt'), 'utf8');
  if (!logbookScreen.includes('logbookTasks(')) failures.push('LogbookScreen 未接 logbookTasks');
  const savedFiltersScreen = readFileSync(path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'screens', 'SavedFiltersScreen.kt'), 'utf8');
  if (!savedFiltersScreen.includes('savedFilterTasks(') || !savedFiltersScreen.includes('savedFilterCount(')) {
    failures.push('SavedFiltersScreen 未接 savedFilterTasks/savedFilterCount');
  }
  const weeklyReviewSheet = readFileSync(path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'sheets', 'WeeklyReviewSheet.kt'), 'utf8');
  if (!weeklyReviewSheet.includes('weeklyReview(')) failures.push('WeeklyReviewSheet 未接仓库 weeklyReview');
  if ((repo.match(/updateTaskInData\(d, /g) ?? []).length < 18 || !repo.includes('replaceTasksById(d, ')) {
    failures.push('OrbitRepository 单任务写路径未统一走 updateTaskInData/replaceTasksById 定位替换');
  }
  const commentBlock = repo.slice(repo.indexOf('fun addComment('), repo.indexOf('fun deleteComment('));
  if (commentBlock.includes('d.tasks.map')) failures.push('addComment 仍为全表 map 拷贝');
  // 第四十八轮：拼音检索倒排与根装配 O(1) 摘要不得被绕过。
  if (!searchIndex.includes('class SearchPinyinCache') || !searchIndex.includes('gramPostings') || !searchIndex.includes('charPostings')) {
    failures.push('SearchPinyinCache 缺少拼音倒排 posting');
  }
  if (!repo.includes('pinyin.candidates(qLower)')) {
    failures.push('OrbitRepository.search 拼音分支未走候选剪枝');
  }
  if (!repo.includes('fun homeSummary(') || !statsAcc.includes('fun homeSummary(')) {
    failures.push('缺少 homeSummary O(1) 摘要接口');
  }
  if (!appShell.includes('repo.homeSummary()') || !appShell.includes('.homeSummary(todayLocal().epochDay())')) {
    failures.push('App 角标/摘要未接 homeSummary');
  }
  // 第五十轮：insights 小组件 Top-7 增量缓存不得回退全表扫描。
  const insightsBody = repo.slice(repo.indexOf('fun insights('), repo.indexOf('private fun widgetTopFor('));
  if (insightsBody.includes('AppInsightsCalc.compute(')) {
    failures.push('OrbitRepository.insights 仍回退 AppInsightsCalc.compute 全表扫描');
  }
  for (const token of ['fun widgetTopFor(', 'fun advanceWidgetTop(', 'widgetTopCache', 'homeSummary(today)', 'computeWidgetTop(']) {
    if (!repo.includes(token)) failures.push(`OrbitRepository 缺少第五十轮 insights 增量缓存接线：${token}`);
  }
  const appInsights = readFileSync(path.join(common, 'AppInsights.kt'), 'utf8');
  for (const token of ['fun computeWidgetTop(', 'fun compareWidgetOrder(', 'fun offerWidgetTop(']) {
    if (!appInsights.includes(token)) failures.push(`AppInsights.kt 缺少共享 Top-7 原语：${token}`);
  }
  // 第五十一轮：设置页小组件刷新与每日摘要预览必须走 O(1) 缓存，不得回退界面层全表扫描。
  for (const token of ['fun digestBody(', 'fun widgetSnapshot(', 'insights(today).widgetSnapshot']) {
    if (!repo.includes(token)) failures.push(`OrbitRepository 缺少第五十一轮 O(1) 接口：${token}`);
  }
  const settingsScreens = readFileSync(
    path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'screens', 'SettingsScreens.kt'),
    'utf8',
  );
  if (
    settingsScreens.includes('DigestLogic.body(state.repo.activeTasks') ||
    settingsScreens.includes('WidgetSnapshotBuilder.build(')
  ) {
    failures.push('SettingsScreens 仍调用全表 DigestLogic.body/WidgetSnapshotBuilder.build');
  }
  if (!settingsScreens.includes('state.repo.digestBody(') || !settingsScreens.includes('state.repo.widgetSnapshot(')) {
    failures.push('SettingsScreens 未接 digestBody/widgetSnapshot O(1) 路径');
  }
  // 第五十二轮：四象限分桶 O(1) 缓存（矩阵页共享单槽 memo）不得回退全表分组。
  if (!repo.includes('fun eisenhowerBuckets(') || !repo.includes('eisenhowerMemo')) {
    failures.push('OrbitRepository 缺少第五十二轮四象限分桶 O(1) 缓存');
  }
  const matrixScreen = readFileSync(
    path.join(APP, 'composeApp', 'src', 'commonMain', 'kotlin', 'cn', 'wait', 'orbit', 'cmp', 'ui', 'screens', 'MatrixScreen.kt'),
    'utf8',
  );
  if (!matrixScreen.includes('repo.eisenhowerBuckets(')) {
    failures.push('MatrixScreen 未接 eisenhowerBuckets O(1) 缓存');
  }
  if (matrixScreen.includes('state.repo.activeTasks')) {
    failures.push('MatrixScreen 仍把全量 activeTasks 直接交给矩阵板（应走 eisenhowerBuckets 缓存）');
  }
  if (!/fun groupEisenhower\(\s*tasks: List<Task>,\s*today: Int = todayLocal\(\)\.epochDay\(\)/.test(taskQuery)) {
    failures.push('TaskQuery.groupEisenhower 缺少可注入 today 参数（记分板/缓存复用口径需确定性）');
  }
  // 第五十八轮：周回顾三组归集单槽 memo（同 revision/today/projectId 命中，不得回退全表重算）。
  if (!repo.includes('fun weeklyReview(') || !repo.includes('weeklyReviewMemo') || !repo.includes('WeeklyReviewKey')) {
    failures.push('OrbitRepository 缺少第五十八轮周回顾单槽 memo');
  }
  if (!repo.includes('fun weeklyReviewComputed(')) {
    failures.push('OrbitRepository 缺少周回顾未缓存归集基线 weeklyReviewComputed');
  }
  if (!/weeklyReviewMemo = null/.test(repo)) {
    failures.push('OrbitRepository.restore 缺少 weeklyReviewMemo 清槽');
  }
  // 第六十轮：规划今天预览单槽 memo（同 tasksRevision/偏好/基准日/当分钟命中，不得回退全表重算）。
  if (!repo.includes('fun dayPlanPreview(') || !repo.includes('dayPlanMemo') || !repo.includes('DayPlanKey')) {
    failures.push('OrbitRepository 缺少第六十轮规划今天单槽 memo');
  }
  if (!repo.includes('fun dayPlanPreviewComputed(')) {
    failures.push('OrbitRepository 缺少规划今天未缓存预览基线 dayPlanPreviewComputed');
  }
  if (!/dayPlanMemo = null/.test(repo)) {
    failures.push('OrbitRepository.restore 缺少 dayPlanMemo 清槽');
  }
  return failures;
}

if (!existsSync(RESULT)) {
  console.error(`[cmp-scorecard] 缺少结果文件 ${RESULT}（先运行 CmpScorecardTest 或加 --run）`);
  process.exit(1);
}
const guardFailures = sourceGuards();
if (guardFailures.length) {
  console.error('[cmp-scorecard] 源码守卫 FAIL：');
  for (const failure of guardFailures) console.error(`  ${failure}`);
  process.exit(1);
}
let result;
try {
  result = JSON.parse(readFileSync(RESULT, 'utf8'));
} catch (error) {
  console.error(`[cmp-scorecard] 结果文件不是合法 JSON：${error.message}`);
  process.exit(1);
}

if (RECORD) {
  if (!existsSync(BASELINE)) {
    console.error(`[cmp-scorecard] 缺少基线文件 ${BASELINE}，拒绝建档`);
    process.exit(1);
  }
  const baseline = JSON.parse(readFileSync(BASELINE, 'utf8'));
  baseline.measured = {
    ...result,
    recordedAt: new Date().toISOString(),
    host: `${os.platform()}-${os.arch()}`,
  };
  writeFileSync(BASELINE, `${JSON.stringify(baseline, null, 2)}\n`);
  console.log(`[cmp-scorecard] 已回写 measured：${path.relative(ROOT, BASELINE)}`);
}

if (GATE || !RECORD) {
  if (!existsSync(BASELINE)) {
    console.error(`[cmp-scorecard] 缺少基线文件 ${BASELINE}`);
    process.exit(1);
  }
  const baseline = JSON.parse(readFileSync(BASELINE, 'utf8'));
  const { failures } = evaluateScorecard({ result, baseline });
  if (failures.length) {
    console.error('[cmp-scorecard] FAIL：');
    for (const failure of failures) console.error(`  ${failure}`);
    process.exit(1);
  }
  console.log('[cmp-scorecard] SCORECARD_OK');
  for (const [count, metrics] of Object.entries(result.workloads || {})) {
    const ratio = metrics.writeAmplificationRatio;
    const batchRatio = metrics.batchWriteAmplificationRatio;
    console.log(
      `  ${count}: filter=${metrics.filterSortMs}ms warmFilter=${metrics.filterWarmMs}ms warmFilterSpeedup=${metrics.filterWarmSpeedup}x stats=${metrics.statsMs}ms statsAfterEdit=${metrics.statsAfterEditMs}ms search=${metrics.searchMs}ms searchMiss=${metrics.searchMissMs}ms searchMissSpeedup=${metrics.searchMissSpeedup}x structuredMiss=${metrics.searchStructuredMissMs}ms structuredMissSpeedup=${metrics.searchStructuredMissSpeedup}x keywordMiss=${metrics.filterKeywordMissMs}ms keywordMissSpeedup=${metrics.filterKeywordMissSpeedup}x summarySpeedup=${metrics.summarySpeedup}x indexBuild=${metrics.searchIndexBuildMs}ms/index=${metrics.searchIndexBytes}B filterIndex=${metrics.filterIndexBuildMs}ms/${metrics.filterIndexBytes}B searchAfterEdit=${metrics.searchAfterEditMs}ms toggle=${metrics.singleToggleAvgMs}ms writeLookupSpeedup=${metrics.writeIndexLookupSpeedup}x encode=${metrics.encodeMs}ms decode=${metrics.decodeMs}ms load=${metrics.coldLoadMs}ms heap=${metrics.heapMb}MB persist=${metrics.singleEditPersistBytes}B amp=${ratio}x batchPersist=${metrics.batchPersistBytes}B batchAmp=${batchRatio}x`,
    );
  }
}
