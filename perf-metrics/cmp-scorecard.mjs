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
  const checks = [
    ['missing gated metric fails', failMissing.failures.length > 0],
    ['limit exceeded fails', failGate.failures.length > 0],
    ['missing required metric fails', failMetric.failures.length > 0],
    ['invalid threshold fails', failThreshold.failures.length > 0],
    ['structural write amplification below 1000x fails', lowWriteAmp.failures.length > 0],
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

if (!existsSync(RESULT)) {
  console.error(`[cmp-scorecard] 缺少结果文件 ${RESULT}（先运行 CmpScorecardTest 或加 --run）`);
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
      `  ${count}: filter=${metrics.filterSortMs}ms warmFilter=${metrics.filterWarmMs}ms stats=${metrics.statsMs}ms statsAfterEdit=${metrics.statsAfterEditMs}ms search=${metrics.searchMs}ms searchAfterEdit=${metrics.searchAfterEditMs}ms toggle=${metrics.singleToggleAvgMs}ms encode=${metrics.encodeMs}ms decode=${metrics.decodeMs}ms load=${metrics.coldLoadMs}ms heap=${metrics.heapMb}MB persist=${metrics.singleEditPersistBytes}B amp=${ratio}x batchPersist=${metrics.batchPersistBytes}B batchAmp=${batchRatio}x`,
    );
  }
}
