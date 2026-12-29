#!/usr/bin/env node
/**
 * deps-check.mjs — CMP 依赖版本新鲜度巡检（零依赖，2026-12-30 第四十八轮）。
 *
 * 解析 `gradle/libs.versions.toml` 的 `[versions]` 与 Gradle wrapper 版本，
 * 对照 Maven Central / Google Maven / services.gradle.org 的线上元数据，
 * 判断每个依赖是否已是当前通道的最新版本：
 * - 稳定版依赖只与更新的稳定版比较（忽略 alpha/beta/rc，避免把预览版当升级）；
 * - 预发布依赖（如 Miuix rc）允许提示更新的预发布/正式版；
 * - 多模块依赖（Miuix 全家桶 7 模块）要求所有模块都发布了同一版本；
 * - 元数据请求失败按不通过处理（fail-closed，不静默跳过）。
 *
 * 用法：
 *   node scripts/deps-check.mjs --check
 *   node scripts/deps-check.mjs --json
 *   node scripts/deps-check.mjs --self-test
 */
import { readFileSync } from 'node:fs';
import path, { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const appRoot = join(here, '..');
const CATALOG = join(appRoot, 'gradle', 'libs.versions.toml');
const WRAPPER = join(appRoot, 'gradle', 'wrapper', 'gradle-wrapper.properties');

const MAVEN = 'https://repo1.maven.org/maven2';
const GOOGLE = 'https://dl.google.com/dl/android/maven2';
const maven = (group, artifact) => `${MAVEN}/${group.replace(/\./g, '/')}/${artifact}/maven-metadata.xml`;
const google = (group, artifact) => `${GOOGLE}/${group.replace(/\./g, '/')}/${artifact}/maven-metadata.xml`;

const MIIUX_MODULES = ['miuix-ui', 'miuix-blur', 'miuix-glass', 'miuix-preference', 'miuix-material', 'miuix-nav', 'miuix-icons-symbol'];

/** 依赖目录：key 对应 libs.versions.toml [versions] 键；urls 为待查询的元数据地址。 */
export const DEPENDENCIES = [
  { key: 'kotlin', label: 'Kotlin', source: 'Maven Central', urls: [maven('org.jetbrains.kotlin', 'kotlin-gradle-plugin')] },
  { key: 'composeMultiplatform', label: 'Compose Multiplatform', source: 'Maven Central', urls: [maven('org.jetbrains.compose', 'compose-gradle-plugin')] },
  { key: 'agp', label: 'Android Gradle Plugin', source: 'Google Maven', urls: [google('com.android.tools.build', 'gradle')] },
  {
    key: 'miuix',
    label: 'Miuix 全家桶',
    source: 'Maven Central（7 模块）',
    urls: MIIUX_MODULES.map((m) => maven('top.yukonga.miuix.kmp', m)),
    requireCommon: true,
  },
  { key: 'coroutines', label: 'kotlinx-coroutines', source: 'Maven Central', urls: [maven('org.jetbrains.kotlinx', 'kotlinx-coroutines-core')] },
  { key: 'serialization', label: 'kotlinx-serialization', source: 'Maven Central', urls: [maven('org.jetbrains.kotlinx', 'kotlinx-serialization-json')] },
  { key: 'datetime', label: 'kotlinx-datetime', source: 'Maven Central', urls: [maven('org.jetbrains.kotlinx', 'kotlinx-datetime')] },
  { key: 'ktor', label: 'Ktor', source: 'Maven Central', urls: [maven('io.ktor', 'ktor-client-core')] },
  { key: 'cryptography', label: 'cryptography-kotlin', source: 'Maven Central', urls: [maven('dev.whyoleg.cryptography', 'cryptography-core')] },
  { key: 'activityCompose', label: 'activity-compose', source: 'Google Maven', urls: [google('androidx.activity', 'activity-compose')] },
  { key: 'fragment', label: 'fragment', source: 'Google Maven', urls: [google('androidx.fragment', 'fragment')] },
  { key: 'biometric', label: 'biometric', source: 'Google Maven', urls: [google('androidx.biometric', 'biometric')] },
];

/** 解析 libs.versions.toml 的 [versions] 段为键值表（忽略注释与其它段）。 */
export function parseTomlVersions(text) {
  const out = {};
  let inVersions = false;
  for (const raw of String(text).split(/\r?\n/)) {
    const line = raw.replace(/#.*$/, '').trim();
    if (!line) continue;
    if (/^\[/.test(line)) {
      inVersions = line === '[versions]';
      continue;
    }
    if (!inVersions) continue;
    const m = /^([A-Za-z0-9_]+)\s*=\s*"([^"]*)"\s*$/.exec(line);
    if (m) out[m[1]] = m[2];
  }
  return out;
}

/** 从 Maven metadata XML 提取全部版本号。 */
export function parseMavenVersions(xml) {
  return [...String(xml).matchAll(/<version>([^<]+)<\/version>/g)].map((m) => m[1].trim());
}

/** 从 gradle-wrapper.properties 提取 Gradle 版本。 */
export function parseGradleWrapperVersion(text) {
  const m = /gradle-([0-9][0-9A-Za-z.-]*)-(?:bin|all)\.zip/.exec(String(text));
  return m ? m[1] : '';
}

/** 解析 SemVer 风格版本（major.minor.patch[-prerelease][+build]）。 */
function parseVersion(value) {
  const clean = String(value ?? '').trim().replace(/^v/i, '').replace(/\+.*$/, '');
  const m = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/.exec(clean);
  if (!m) return null;
  return {
    major: Number(m[1]),
    minor: Number(m[2]),
    patch: Number(m[3]),
    pre: m[4] ? m[4].split('.') : null,
  };
}

/** SemVer 2.0 比较：数值核优先，正式版 > 同核预发布，预发布标识符按数字/字典序。 */
export function compareVersions(a, b) {
  const pa = parseVersion(a);
  const pb = parseVersion(b);
  if (pa && pb) {
    for (const field of ['major', 'minor', 'patch']) {
      if (pa[field] !== pb[field]) return pa[field] < pb[field] ? -1 : 1;
    }
    if (pa.pre === null && pb.pre === null) return 0;
    if (pa.pre === null) return 1;
    if (pb.pre === null) return -1;
    const len = Math.min(pa.pre.length, pb.pre.length);
    for (let i = 0; i < len; i++) {
      const x = pa.pre[i];
      const y = pb.pre[i];
      if (x === y) continue;
      const nx = /^\d+$/.test(x);
      const ny = /^\d+$/.test(y);
      if (nx && ny) return Number(x) < Number(y) ? -1 : 1;
      if (nx !== ny) return nx ? -1 : 1;
      return x < y ? -1 : 1;
    }
    return pa.pre.length === pb.pre.length ? 0 : pa.pre.length < pb.pre.length ? -1 : 1;
  }
  const sa = String(a ?? '').trim();
  const sb = String(b ?? '').trim();
  return sa === sb ? 0 : sa < sb ? -1 : 1;
}

/** 是否预发布版本（含 -alpha/-beta/-rc 等）。 */
export function isPrerelease(value) {
  const parsed = parseVersion(value);
  return Boolean(parsed && parsed.pre && parsed.pre.length > 0);
}

/**
 * 选取当前通道的最新版本：
 * - current 为稳定版：只在稳定版中选最高（忽略 alpha/beta/rc/SNAPSHOT）；
 * - current 为预发布：在全部非 SNAPSHOT 版本中选最高；
 * - 候选集为空时回落 current。
 */
export function pickLatest(current, versions) {
  const list = (versions || []).map((v) => String(v).trim()).filter((v) => v && !/snapshot/i.test(v));
  const stableOnly = !isPrerelease(current);
  const candidates = stableOnly ? list.filter((v) => !isPrerelease(v)) : list;
  let best = current;
  for (const v of candidates) {
    if (compareVersions(v, best) > 0) best = v;
  }
  return best;
}

/** 多模块版本取交集（所有模块都发布的版本才参与比较）。 */
export function commonVersions(versionLists) {
  if (!versionLists.length) return [];
  const [first, ...rest] = versionLists.map((list) => new Set(list));
  return [...first].filter((v) => rest.every((set) => set.has(v)));
}

/**
 * 纯评估函数：inputs[key] = { versions: string[] | undefined, error?: string }。
 * 返回 { ok, rows }；任一行过期/缺字段/元数据失败即 ok=false。
 */
export function evaluateDependencies({ currents, inputs, gradle }) {
  const rows = [];
  for (const dep of DEPENDENCIES) {
    const current = currents?.[dep.key];
    const input = inputs?.[dep.key];
    if (!current) {
      rows.push({ key: dep.key, label: dep.label, current: '(缺失)', latest: '', source: dep.source, ok: false, error: 'libs.versions.toml 缺少该版本键' });
      continue;
    }
    if (!input || input.error) {
      rows.push({ key: dep.key, label: dep.label, current, latest: '', source: dep.source, ok: false, error: input?.error || '无元数据' });
      continue;
    }
    const latest = pickLatest(current, input.versions || []);
    const upToDate = compareVersions(latest, current) <= 0;
    rows.push({ key: dep.key, label: dep.label, current, latest, source: dep.source, ok: upToDate, error: upToDate ? '' : `线上已有更新版本 ${latest}` });
  }
  if (gradle) {
    const current = gradle.current;
    if (!current) {
      rows.push({ key: 'gradle', label: 'Gradle', current: '(缺失)', latest: '', source: 'services.gradle.org', ok: false, error: 'gradle-wrapper.properties 缺少版本' });
    } else if (gradle.error) {
      rows.push({ key: 'gradle', label: 'Gradle', current, latest: '', source: 'services.gradle.org', ok: false, error: gradle.error });
    } else {
      const latest = pickLatest(current, gradle.versions || []);
      const upToDate = compareVersions(latest, current) <= 0;
      rows.push({ key: 'gradle', label: 'Gradle', current, latest, source: 'services.gradle.org', ok: upToDate, error: upToDate ? '' : `线上已有更新版本 ${latest}` });
    }
  }
  return { ok: rows.every((r) => r.ok), rows };
}

async function fetchText(url, timeoutMs) {
  const res = await fetch(url, { signal: AbortSignal.timeout(timeoutMs), headers: { 'user-agent': 'orbit-cmp-deps-check' } });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return await res.text();
}

async function collectInputs(timeoutMs) {
  const entries = await Promise.all(
    DEPENDENCIES.map(async (dep) => {
      try {
        const texts = await Promise.all(dep.urls.map((u) => fetchText(u, timeoutMs)));
        const lists = texts.map(parseMavenVersions).filter((l) => l.length > 0);
        if (lists.length !== dep.urls.length) throw new Error(`元数据缺少版本列表（${lists.length}/${dep.urls.length}）`);
        return [dep.key, { versions: dep.requireCommon ? commonVersions(lists) : lists.flat() }];
      } catch (error) {
        return [dep.key, { error: error?.message || String(error) }];
      }
    }),
  );
  let gradle;
  try {
    const text = await fetchText('https://services.gradle.org/versions/current', timeoutMs);
    const version = JSON.parse(text)?.version;
    if (!version) throw new Error('current 响应缺少 version');
    gradle = { versions: [version] };
  } catch (error) {
    gradle = { error: error?.message || String(error) };
  }
  return { inputs: Object.fromEntries(entries), gradle };
}

function selfTest() {
  const cases = [];
  const check = (name, ok) => {
    if (!ok) {
      console.error(`FAIL  self-test：${name}`);
      process.exit(1);
    }
    cases.push(name);
  };

  check('rc07 > rc06', compareVersions('0.9.5-rc07', '0.9.5-rc06') > 0);
  check('正式版 > 同核预发布', compareVersions('0.9.5', '0.9.5-rc07') > 0);
  check('数值核按整数比较', compareVersions('0.9.10', '0.9.9') > 0 && compareVersions('1.10.0', '1.9.9') > 0);
  check('预发布标识符递增', compareVersions('1.0.0-alpha.1', '1.0.0-alpha') > 0);
  check('稳定通道忽略预览版', pickLatest('2.5.0', ['2.5.0', '2.5.20-Beta1', '2.6.0-alpha01']) === '2.5.0');
  check('稳定通道采纳更新稳定版', pickLatest('2.5.0', ['2.5.0', '2.6.0', '2.6.1-rc01']) === '2.6.0');
  check('预发布通道采纳新 rc', pickLatest('0.9.5-rc06', ['0.9.5-rc06', '0.9.5-rc07']) === '0.9.5-rc07');
  check('预发布通道采纳正式版', pickLatest('0.9.5-rc07', ['0.9.5-rc07', '0.9.5']) === '0.9.5');
  check('忽略 SNAPSHOT', pickLatest('1.0.0', ['1.0.0', '1.1.0-SNAPSHOT']) === '1.0.0');
  check('多模块版本取交集', JSON.stringify(commonVersions([['1.0', '2.0'], ['2.0', '3.0']])) === '["2.0"]');
  check('解析 [versions] 忽略其它段与注释', JSON.stringify(parseTomlVersions('[versions]\na = "1.0" # c\n[libraries]\nb = "2.0"\n')) === '{"a":"1.0"}');
  check('解析 Maven 版本列表', JSON.stringify(parseMavenVersions('<versioning><versions><version>1.0</version><version>1.1</version></versions></versioning>')) === '["1.0","1.1"]');
  check('解析 wrapper 版本', parseGradleWrapperVersion('distributionUrl=https\\://services.gradle.org/distributions/gradle-9.9.4-bin.zip') === '9.9.4');

  const baseCurrents = { kotlin: '2.5.0', miuix: '0.9.5-rc07' };
  const baseInputs = {
    kotlin: { versions: ['2.5.0', '2.5.20-Beta1'] },
    miuix: { versions: ['0.9.5-rc07', '0.9.5-rc06'] },
  };
  const fullCurrents = Object.fromEntries(DEPENDENCIES.map((d) => [d.key, '1.0.0']));
  const fullInputs = Object.fromEntries(DEPENDENCIES.map((d) => [d.key, { versions: ['1.0.0'] }]));
  check(
    '评估：全部最新通过',
    evaluateDependencies({ currents: fullCurrents, inputs: fullInputs, gradle: { current: '9.9.4', versions: ['9.9.4'] } }).ok,
  );
  const stale = evaluateDependencies({ currents: baseCurrents, inputs: { ...baseInputs, kotlin: { versions: ['2.5.0', '2.6.0'] } } });
  check('评估：旧稳定版被检出且不误报 Miuix', !stale.ok && stale.rows.find((r) => r.key === 'kotlin')?.ok === false && stale.rows.find((r) => r.key === 'miuix')?.ok === true);
  const failed = evaluateDependencies({ currents: baseCurrents, inputs: { ...baseInputs, miuix: { error: 'HTTP 503' } } });
  check('评估：元数据失败 fail-closed', !failed.ok && failed.rows.find((r) => r.key === 'miuix')?.error.includes('HTTP 503'));
  const missingKey = evaluateDependencies({ currents: {}, inputs: baseInputs });
  check('评估：目录缺键 fail-closed', !missingKey.ok && missingKey.rows.find((r) => r.key === 'kotlin')?.current === '(缺失)');
  const gradleStale = evaluateDependencies({ currents: fullCurrents, inputs: fullInputs, gradle: { current: '9.9.4', versions: ['9.9.4', '10.0.0'] } });
  check('评估：Gradle 过期被检出', !gradleStale.ok && gradleStale.rows.find((r) => r.key === 'gradle')?.ok === false);

  console.log(`DEPS_SELF_TEST_OK（${cases.length} 项正/负向断言）`);
}

async function main() {
  const argv = process.argv.slice(2);
  if (argv.includes('--self-test')) {
    selfTest();
    return;
  }
  const timeoutIdx = argv.indexOf('--timeout');
  const timeoutMs = timeoutIdx >= 0 && Number(argv[timeoutIdx + 1]) > 0 ? Number(argv[timeoutIdx + 1]) : 20_000;
  const currents = parseTomlVersions(readFileSync(CATALOG, 'utf8'));
  const gradleCurrent = parseGradleWrapperVersion(readFileSync(WRAPPER, 'utf8'));
  const { inputs, gradle } = await collectInputs(timeoutMs);
  const result = evaluateDependencies({
    currents,
    inputs,
    gradle: gradle.error ? { current: gradleCurrent, error: gradle.error } : { current: gradleCurrent, versions: gradle.versions },
  });
  for (const row of result.rows) {
    if (row.ok) {
      console.log(`PASS  ${row.label}  ${row.current} == latest ${row.latest}（${row.source}）`);
    } else {
      console.log(`FAIL  ${row.label}  ${row.current} -> ${row.latest || '?'}（${row.source}：${row.error}）`);
    }
  }
  if (argv.includes('--json')) {
    console.log(JSON.stringify(result, null, 2));
  }
  const stale = result.rows.filter((r) => !r.ok);
  if (stale.length > 0) {
    console.error(`DEPS_OUTDATED：${stale.length}/${result.rows.length} 项依赖需要升级或核验（${stale.map((r) => r.label).join('、')}）`);
    process.exit(1);
  }
  console.log(`DEPS_LATEST_OK（${result.rows.length} 项依赖均为当前通道最新版本）`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main();
}
