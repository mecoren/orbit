#!/usr/bin/env node
/**
 * release-rollback.mjs — CMP 应用内更新回滚清单生成/校验（第二十九轮，零依赖）。
 *
 * 背景：`latest-cmp.json` 是 CMP 端「检查更新」的唯一清单。坏版本不删除该资产，
 * 而是把坏版本 Release 上的 `latest-cmp.json` 替换为指向上一稳定版的清单
 * （`UpdateService` 只提示严格更高的版本，因此已升级用户不会被降级、未升级用户
 * 也不会被推坏版本）。本脚本把该回滚动作从文档命令变成可校验工具：
 * - 校验上一稳定版清单（版本号严格低于当前、APK 命名与版本一致、SHA-256 合法）；
 * - 生成仅含 `version/pub_date/notes/apk/sha256` 的回滚清单；
 * - `--apply` 时要求输出文件名必须为 `latest-cmp.json`，再经 `gh release upload` 覆盖挂载；
 * - `--self-test` 用正/负向样例验证校验逻辑（CI/发版前可执行）。
 *
 * 用法：
 *   node scripts/release-rollback.mjs --self-test
 *   node scripts/release-rollback.mjs --previous-manifest /tmp/stable-cmp/latest-cmp.json \
 *     --current-version 0.1.4 --out /tmp/stable-cmp/latest-cmp.json
 *   node scripts/release-rollback.mjs ... --apply --tag v0.1.4
 */
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const VERSION_RE = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/;
const SHA256_RE = /^[0-9a-f]{64}$/;

function parseVersion(value) {
  const match = VERSION_RE.exec(String(value ?? '').trim());
  if (!match) return null;
  return { core: [Number(match[1]), Number(match[2]), Number(match[3])], pre: match[4] ?? '' };
}

function comparePre(a, b) {
  if (a === b) return 0;
  if (!a) return 1; // 同核心版本稳定版高于预发布版
  if (!b) return -1;
  const as = a.split('.');
  const bs = b.split('.');
  for (let i = 0; i < Math.max(as.length, bs.length); i++) {
    if (as[i] === undefined) return -1;
    if (bs[i] === undefined) return 1;
    if (as[i] === bs[i]) continue;
    const an = /^\d+$/.test(as[i]);
    const bn = /^\d+$/.test(bs[i]);
    if (an && bn) {
      const d = Number(as[i]) - Number(bs[i]);
      if (d !== 0) return d > 0 ? 1 : -1;
    } else if (an !== bn) {
      return an ? -1 : 1; // 数字标识符 < 字母数字标识符（SemVer 2.0）
    } else {
      return as[i] < bs[i] ? -1 : 1;
    }
  }
  return 0;
}

function compareVersions(a, b) {
  for (let i = 0; i < 3; i++) {
    if (a.core[i] !== b.core[i]) return a.core[i] > b.core[i] ? 1 : -1;
  }
  return comparePre(a.pre, b.pre);
}

/** 校验上一稳定版清单并返回清洗后的回滚字段。 */
export function validateRollbackManifest(previousRaw, currentVersion) {
  const current = parseVersion(currentVersion);
  if (!current) throw new Error(`当前版本号非法：${currentVersion}`);
  let doc;
  try {
    doc = JSON.parse(String(previousRaw ?? ''));
  } catch (error) {
    throw new Error(`上一稳定版清单不是合法 JSON：${error.message}`);
  }
  if (!doc || typeof doc !== 'object' || Array.isArray(doc)) {
    throw new Error('上一稳定版清单必须是 JSON 对象');
  }
  const version = String(doc.version ?? '').trim();
  const previous = parseVersion(version);
  if (!previous) throw new Error(`清单 version 非法：${version || '(空)'}`);
  if (compareVersions(previous, current) >= 0) {
    throw new Error(`回滚目标必须严格低于当前版本：previous=${version} current=${String(currentVersion).trim()}`);
  }
  const expectedApk = `Orbit-CMP_${version}.apk`;
  const apk = String(doc.apk ?? '').trim();
  if (apk !== expectedApk) {
    throw new Error(`清单 apk 与版本不一致：期望 ${expectedApk}，实际 ${apk || '(空)'}`);
  }
  const sha256 = String(doc.sha256 ?? '').trim().toLowerCase();
  if (!SHA256_RE.test(sha256)) throw new Error('清单 sha256 必须是 64 位十六进制');
  const pubDate = doc.pub_date == null ? '' : String(doc.pub_date);
  const notes = doc.notes == null ? '' : String(doc.notes);
  let versionCode;
  if (doc.version_code != null) {
    versionCode = Number(doc.version_code);
    if (!Number.isInteger(versionCode) || versionCode < 1) throw new Error('清单 version_code 必须是正整数');
  }
  const tagRaw = doc.tag == null ? '' : String(doc.tag).trim();
  if (tagRaw && !/^[0-9A-Za-z._-]+$/.test(tagRaw)) throw new Error('清单 tag 非法');
  return {
    version,
    ...(versionCode != null ? { version_code: versionCode } : {}),
    ...(tagRaw ? { tag: tagRaw } : {}),
    pub_date: pubDate,
    notes,
    apk,
    sha256,
  };
}

export function buildRollbackManifest(previousRaw, currentVersion) {
  return `${JSON.stringify(validateRollbackManifest(previousRaw, currentVersion), null, 2)}\n`;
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
  const sha = 'a'.repeat(64);
  const valid = JSON.stringify({
    version: '0.1.3',
    pub_date: '2026-12-18T00:00:00Z',
    notes: '上一稳定版',
    apk: 'Orbit-CMP_0.1.3.apk',
    sha256: sha.toUpperCase(),
  });
  const out = JSON.parse(buildRollbackManifest(valid, '0.1.4'));
  if (out.version !== '0.1.3' || out.apk !== 'Orbit-CMP_0.1.3.apk' || out.sha256 !== sha) {
    throw new Error('self-test 失败：合法回滚清单字段被改变');
  }
  assertThrows(() => buildRollbackManifest(valid, '0.1.3'), '同版本回滚');
  assertThrows(() => buildRollbackManifest(valid, '0.1.2'), '目标高于当前');
  assertThrows(() => buildRollbackManifest('not-json', '0.1.4'), '非法 JSON');
  assertThrows(() => buildRollbackManifest(JSON.stringify({ ...JSON.parse(valid), sha256: 'xyz' }), '0.1.4'), '非法 SHA-256');
  assertThrows(() => buildRollbackManifest(JSON.stringify({ ...JSON.parse(valid), apk: 'Orbit-CMP_0.1.2.apk' }), '0.1.4'), 'APK 命名不一致');
  assertThrows(() => buildRollbackManifest(JSON.stringify({ ...JSON.parse(valid), version: '0.1' }), '0.1.4'), '非法版本号');
  assertThrows(() => buildRollbackManifest(valid, 'v0.1.4'), '非法当前版本号');
  assertThrows(() => buildRollbackManifest('[]', '0.1.4'), '非对象清单');
  const rc = JSON.stringify({
    version: '0.1.4-rc.1',
    pub_date: '2026-12-19T00:00:00Z',
    notes: '候选版',
    apk: 'Orbit-CMP_0.1.4-rc.1.apk',
    sha256: sha,
  });
  const rc3 = JSON.stringify({
    version: '0.1.4-rc.10',
    pub_date: '2026-12-19T00:00:00Z',
    notes: '候选版',
    apk: 'Orbit-CMP_0.1.4-rc.10.apk',
    sha256: sha,
  });
  const rcOut = JSON.parse(buildRollbackManifest(rc, '0.1.4'));
  if (rcOut.version !== '0.1.4-rc.1') throw new Error('self-test 失败：预发布版回滚目标被拒');
  const rcNumeric = JSON.parse(buildRollbackManifest(rc, '0.1.4-rc.10'));
  if (rcNumeric.version !== '0.1.4-rc.1') throw new Error('self-test 失败：rc.1 应低于 rc.10（数值排序）');
  assertThrows(() => buildRollbackManifest(rc3, '0.1.4-rc.2'), 'rc.10 不得低于 rc.2');
  assertThrows(() => buildRollbackManifest(valid, '0.1.3-rc.1'), '稳定版不得回滚到更低的预发布当前版本');
  // 第四十轮：预览通道（cmp-beta）滚动清单回滚保留 tag/version_code。
  const beta = JSON.stringify({
    version: '0.1.6-beta.7',
    version_code: 11,
    tag: 'cmp-beta',
    pub_date: '2026-12-25T00:00:00Z',
    notes: '预览构建',
    apk: 'Orbit-CMP_0.1.6-beta.7.apk',
    sha256: sha,
  });
  const betaOut = JSON.parse(buildRollbackManifest(beta, '0.1.6-beta.8'));
  if (betaOut.version !== '0.1.6-beta.7' || betaOut.tag !== 'cmp-beta' || betaOut.version_code !== 11) {
    throw new Error('self-test 失败：beta 回滚清单未保留 tag/version_code');
  }
  assertThrows(() => buildRollbackManifest(beta, '0.1.6-beta.7'), '同版本 beta 回滚');
  assertThrows(() => buildRollbackManifest(beta, '0.1.6-beta.6'), 'beta 目标高于当前');
  assertThrows(
    () => buildRollbackManifest(JSON.stringify({ ...JSON.parse(beta), version_code: 0 }), '0.1.6-beta.8'),
    '非法 version_code',
  );
  assertThrows(
    () => buildRollbackManifest(JSON.stringify({ ...JSON.parse(beta), tag: '../evil' }), '0.1.6-beta.8'),
    '非法 tag',
  );
  console.log('RELEASE_ROLLBACK_SELF_TEST_OK（18 项正/负向断言）');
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
  const previousPath = arg(args, '--previous-manifest', '');
  const currentVersion = arg(args, '--current-version', '');
  if (!previousPath || !currentVersion) {
    console.error('用法：node scripts/release-rollback.mjs --previous-manifest <file> --current-version <X.Y.Z> [--out <file>] [--apply --tag vX.Y.Z | --tag cmp-beta]');
    process.exit(1);
  }
  const outPath = path.resolve(arg(args, '--out', 'latest-cmp.json'));
  const apply = args.includes('--apply');
  const tagArg = arg(args, '--tag', '');
  const betaChannel = tagArg === 'cmp-beta';
  const tag = tagArg || `v${currentVersion.trim()}`;
  if (apply && tag !== `v${currentVersion.trim()}` && !betaChannel) {
    console.error(`--apply 的 --tag 必须等于 v${currentVersion.trim()} 或 cmp-beta（实际 ${tag}）`);
    process.exit(1);
  }
  const expectedOutName = betaChannel ? 'latest-cmp-beta.json' : 'latest-cmp.json';
  if (apply && path.basename(outPath) !== expectedOutName) {
    console.error(`--apply 时输出文件名必须是 ${expectedOutName}（GitHub Release 资产名必须匹配）`);
    process.exit(1);
  }
  let manifest;
  try {
    manifest = buildRollbackManifest(readFileSync(previousPath, 'utf8'), currentVersion);
  } catch (error) {
    console.error(`RELEASE_ROLLBACK_FAIL：${error.message}`);
    process.exit(1);
  }
  mkdirSync(path.dirname(outPath), { recursive: true });
  writeFileSync(outPath, manifest, 'utf8');
  const target = JSON.parse(manifest).version;
  if (!apply) {
    console.log(`RELEASE_ROLLBACK_MANIFEST_OK ${target}（当前 ${currentVersion}）→ ${outPath}`);
    console.log(`如需挂载：node scripts/release-rollback.mjs --previous-manifest ${previousPath} --current-version ${currentVersion} --out ${outPath} --apply --tag ${tag}`);
    return;
  }
  // 回滚前校验上一稳定版 Release 资产真实存在且 SHA-256 与清单一致。
  const targetManifest = JSON.parse(manifest);
  if (betaChannel && targetManifest.tag !== 'cmp-beta') {
    console.error('RELEASE_ROLLBACK_FAIL：beta 通道回滚目标清单必须带 tag=cmp-beta');
    process.exit(1);
  }
  const downloadTag = betaChannel ? 'cmp-beta' : `v${targetManifest.version}`;
  const verifyDir = mkdtempSync(path.join(tmpdir(), 'orbit-rollback-'));
  try {
    const dl = spawnSync(
      'gh',
      ['release', 'download', downloadTag, '-p', targetManifest.apk, '-D', verifyDir, '--clobber'],
      { encoding: 'utf8' },
    );
    if (dl.status !== 0) {
      console.error(
        `RELEASE_ROLLBACK_APPLY_FAIL：无法下载上一稳定版资产 ${downloadTag}/${targetManifest.apk}（${(dl.stderr || '').trim()}）`,
      );
      process.exit(1);
    }
    const actual = createHash('sha256')
      .update(readFileSync(path.join(verifyDir, targetManifest.apk)))
      .digest('hex');
    if (actual !== targetManifest.sha256) {
      console.error(`RELEASE_ROLLBACK_APPLY_FAIL：上一稳定版 APK SHA-256 不匹配（实际 ${actual}，清单 ${targetManifest.sha256}）`);
      process.exit(1);
    }
  } finally {
    rmSync(verifyDir, { recursive: true, force: true });
  }
  const result = spawnSync('gh', ['release', 'upload', tag, outPath, '--clobber'], { stdio: 'inherit' });
  if (result.status !== 0) {
    console.error(`RELEASE_ROLLBACK_APPLY_FAIL：gh release upload ${tag} 退出码 ${result.status}`);
    process.exit(1);
  }
  console.log(`RELEASE_ROLLBACK_APPLIED ${tag} ← ${expectedOutName}(version=${target})（上一稳定版资产/哈希已复核）`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main();
}
