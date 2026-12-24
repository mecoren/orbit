#!/usr/bin/env node
/**
 * beta-version.mjs — CMP 预览通道（beta）滚动预发布版本工具（第四十轮，零依赖）。
 *
 * 预览通道把 main 的最新构建以 `X.Y.(Z+1)-beta.<run>` 滚动发布到 GitHub prerelease
 * `cmp-beta`（不占用正式 tag `v*` 序列）。版本名按 SemVer 严格高于当前正式版
 * （0.1.5 → 0.1.6-beta.N），正式版 0.1.6 发布后自然高于全部 beta；versionCode 保持
 * 当前 pubspec `+build`（装同 versionCode 覆盖安装合法，正式版升版后 versionCode 递增）。
 *
 * 用法：
 *   node scripts/beta-version.mjs --self-test
 *   node scripts/beta-version.mjs --run 123                        # 打印 beta 元数据 JSON
 *   node scripts/beta-version.mjs --apply --run 123                # 改写 BuildInfo/android versionName（仅 CI 工作区）
 *   node scripts/beta-version.mjs --write-manifest --run 123 --sha256 <hex> \
 *     --apk-name Orbit-CMP_0.1.6-beta.123.apk --out <path> [--notes <text>]
 */
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path, { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const BETA_TAG = 'cmp-beta';
export const BETA_MANIFEST_NAME = 'latest-cmp-beta.json';

const VERSION_RE = /^v?(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;
const SHA256_RE = /^[0-9a-f]{64}$/;

export function parseBaseVersion(version) {
  const match = VERSION_RE.exec(String(version ?? '').trim());
  if (!match) return null;
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

/** 下一补丁预发布版本：0.1.5 + run 42 → 0.1.6-beta.42。 */
export function nextBetaVersion(baseVersion, runNumber) {
  const core = parseBaseVersion(baseVersion);
  if (!core) throw new Error(`基础版本号非法：${baseVersion}`);
  if (!Number.isInteger(runNumber) || runNumber < 1) throw new Error(`run 序号必须是正整数：${runNumber}`);
  return `${core[0]}.${core[1]}.${core[2] + 1}-beta.${runNumber}`;
}

export function betaMeta(baseVersion, versionCode, runNumber) {
  const version = nextBetaVersion(baseVersion, runNumber);
  return {
    version,
    versionCode,
    apkName: `Orbit-CMP_${version}.apk`,
    tag: BETA_TAG,
    manifestName: BETA_MANIFEST_NAME,
  };
}

export function buildBetaManifest({
  version,
  versionCode,
  apkName,
  sha256,
  pubDate = new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
  notes = '见 Release 说明',
}) {
  if (!/^\d+\.\d+\.\d+-beta\.\d+$/.test(String(version ?? ''))) throw new Error(`beta 版本号非法：${version}`);
  if (!Number.isInteger(versionCode) || versionCode < 1) throw new Error(`versionCode 非法：${versionCode}`);
  const expectedApk = `Orbit-CMP_${version}.apk`;
  if (apkName !== expectedApk) throw new Error(`apk 与版本不一致：期望 ${expectedApk}，实际 ${apkName}`);
  if (!SHA256_RE.test(String(sha256 ?? ''))) throw new Error('sha256 必须是 64 位小写十六进制');
  return {
    version,
    version_code: versionCode,
    tag: BETA_TAG,
    pub_date: pubDate,
    notes,
    apk: apkName,
    sha256,
  };
}

/** 把构建期版本写入 BuildInfo.kt 与 androidApp versionName（versionCode 保持正式基线）。 */
export function applyBetaVersion({ buildInfoPath, androidGradlePath }, version) {
  if (!/^\d+\.\d+\.\d+-beta\.\d+$/.test(String(version ?? ''))) throw new Error(`beta 版本号非法：${version}`);
  const replaceOnce = (source, regex, replacement, label) => {
    const matches = source.match(new RegExp(regex.source, regex.flags.includes('g') ? regex.flags : `${regex.flags}g`));
    if (!matches || matches.length !== 1) {
      throw new Error(`${label} 字段缺失或重复（匹配 ${matches?.length ?? 0} 次）`);
    }
    return source.replace(regex, replacement);
  };
  const buildInfo = readFileSync(buildInfoPath, 'utf8');
  const nextBuildInfo = replaceOnce(buildInfo, /VERSION = "[^"]*"/, `VERSION = "${version}"`, 'BuildInfo VERSION');
  const android = readFileSync(androidGradlePath, 'utf8');
  const nextAndroid = replaceOnce(android, /versionName = "[^"]*"/, `versionName = "${version}"`, 'androidApp versionName');
  writeFileSync(buildInfoPath, nextBuildInfo, 'utf8');
  writeFileSync(androidGradlePath, nextAndroid, 'utf8');
}

function readBase(repoRoot) {
  const pkg = JSON.parse(readFileSync(join(repoRoot, 'apps/desktop-tauri/package.json'), 'utf8'));
  const pubspec = readFileSync(join(repoRoot, 'apps/mobile-flutter/pubspec.yaml'), 'utf8');
  const build = /^version:\s*\S+\+(\d+)\s*$/m.exec(pubspec)?.[1];
  if (!build || Number(build) <= 0) throw new Error('pubspec 缺少 version: X.Y.Z+N');
  return { version: pkg.version, versionCode: Number(build) };
}

function assertThrows(fn, label) {
  let threw = false;
  try {
    fn();
  } catch {
    threw = true;
  }
  if (!threw) throw new Error(`self-test 失败：${label} 未抛错`);
}

function selfTest() {
  if (nextBetaVersion('0.1.5', 1) !== '0.1.6-beta.1') throw new Error('self-test：下一补丁版本计算错误');
  if (nextBetaVersion('v1.9.9', 42) !== '1.9.10-beta.42') throw new Error('self-test：多位数进位错误');
  if (nextBetaVersion('0.1.6-beta.3', 7) !== '0.1.7-beta.7') throw new Error('self-test：基础预发布版本应取核心段');
  assertThrows(() => nextBetaVersion('0.1.5', 0), 'run=0');
  assertThrows(() => nextBetaVersion('0.1.5', 1.5), '非整数 run');
  assertThrows(() => nextBetaVersion('v0.1', 1), '非法基础版本');
  const sha = 'a'.repeat(64);
  const meta = betaMeta('0.1.5', 11, 7);
  if (meta.version !== '0.1.6-beta.7' || meta.apkName !== 'Orbit-CMP_0.1.6-beta.7.apk' || meta.tag !== BETA_TAG) {
    throw new Error('self-test：betaMeta 字段错误');
  }
  const manifest = buildBetaManifest({
    version: meta.version,
    versionCode: 11,
    apkName: meta.apkName,
    sha256: sha,
    pubDate: '2026-12-25T00:00:00Z',
    notes: '预览构建',
  });
  if (manifest.tag !== 'cmp-beta' || manifest.version_code !== 11 || manifest.apk !== meta.apkName) {
    throw new Error('self-test：beta 清单字段错误');
  }
  assertThrows(
    () => buildBetaManifest({ version: '0.1.6', versionCode: 11, apkName: 'Orbit-CMP_0.1.6.apk', sha256: sha }),
    '正式版本不得写 beta 清单',
  );
  assertThrows(
    () => buildBetaManifest({ version: '0.1.6-beta.7', versionCode: 11, apkName: 'Orbit-CMP_0.1.6.apk', sha256: sha }),
    'apk 名不一致',
  );
  assertThrows(
    () => buildBetaManifest({ version: '0.1.6-beta.7', versionCode: 11, apkName: meta.apkName, sha256: 'xyz' }),
    '非法 sha256',
  );
  assertThrows(
    () => buildBetaManifest({ version: '0.1.6-beta.7', versionCode: 0, apkName: meta.apkName, sha256: sha }),
    '非法 versionCode',
  );
  // --apply 改写仅在临时目录验证，不触碰工作树。
  const dir = mkdtempSync(path.join(tmpdir(), 'orbit-beta-'));
  try {
    const buildInfo = join(dir, 'BuildInfo.kt');
    const android = join(dir, 'build.gradle.kts');
    writeFileSync(buildInfo, 'object BuildInfo {\n    const val VERSION = "0.1.5"\n    const val VERSION_CODE = 11\n}\n');
    writeFileSync(android, 'defaultConfig {\n        versionCode = 11\n        versionName = "0.1.5"\n}\n');
    applyBetaVersion({ buildInfoPath: buildInfo, androidGradlePath: android }, meta.version);
    if (!readFileSync(buildInfo, 'utf8').includes('VERSION = "0.1.6-beta.7"')) throw new Error('self-test：BuildInfo 未改写');
    if (!readFileSync(buildInfo, 'utf8').includes('VERSION_CODE = 11')) throw new Error('self-test：VERSION_CODE 不应变化');
    if (!readFileSync(android, 'utf8').includes('versionName = "0.1.6-beta.7"')) throw new Error('self-test：versionName 未改写');
    if (!readFileSync(android, 'utf8').includes('versionCode = 11')) throw new Error('self-test：versionCode 不应变化');
    assertThrows(
      () => applyBetaVersion({ buildInfoPath: buildInfo, androidGradlePath: android }, '1.0.0'),
      '非 beta 版本不得 apply',
    );
    writeFileSync(buildInfo, 'object BuildInfo { }\n');
    assertThrows(
      () => applyBetaVersion({ buildInfoPath: buildInfo, androidGradlePath: android }, meta.version),
      '字段缺失应失败',
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  console.log('BETA_VERSION_SELF_TEST_OK（14 项正/负向断言）');
}

function arg(args, name, fallback) {
  const index = args.indexOf(name);
  return index >= 0 && args[index + 1] ? args[index + 1] : fallback;
}

function main() {
  const args = process.argv.slice(2);
  if (args.includes('--self-test')) {
    selfTest();
    return;
  }
  const here = dirname(fileURLToPath(import.meta.url));
  const appRoot = join(here, '..');
  const repoRoot = join(here, '..', '..', '..');
  const runNumber = Number(arg(args, '--run', ''));
  let base;
  try {
    base = readBase(repoRoot);
    if (!Number.isInteger(runNumber) || runNumber < 1) throw new Error('缺少或非法的 --run <正整数>');
  } catch (error) {
    console.error(`BETA_VERSION_FAIL：${error.message}`);
    process.exit(1);
  }
  const meta = betaMeta(base.version, base.versionCode, runNumber);
  if (args.includes('--apply')) {
    const buildInfoPath = join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt');
    const androidGradlePath = join(appRoot, 'androidApp/build.gradle.kts');
    try {
      applyBetaVersion({ buildInfoPath, androidGradlePath }, meta.version);
    } catch (error) {
      console.error(`BETA_VERSION_FAIL：${error.message}`);
      process.exit(1);
    }
    console.log(`BETA_VERSION_APPLIED ${meta.version}（versionCode ${meta.versionCode}）`);
    console.log(JSON.stringify(meta));
    return;
  }
  if (args.includes('--write-manifest')) {
    const outPath = path.resolve(arg(args, '--out', join(appRoot, 'build', BETA_MANIFEST_NAME)));
    const sha256 = arg(args, '--sha256', '');
    const apkName = arg(args, '--apk-name', meta.apkName);
    const notes = arg(args, '--notes', 'main 预览构建（可能不稳定）');
    try {
      const manifest = buildBetaManifest({
        version: meta.version,
        versionCode: meta.versionCode,
        apkName,
        sha256,
        notes,
      });
      mkdirSync(dirname(outPath), { recursive: true });
      writeFileSync(outPath, `${JSON.stringify(manifest)}\n`, 'utf8');
      console.log(`BETA_MANIFEST_OK ${manifest.version} → ${outPath}`);
    } catch (error) {
      console.error(`BETA_VERSION_FAIL：${error.message}`);
      process.exit(1);
    }
    return;
  }
  console.log(JSON.stringify(meta));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main();
}
