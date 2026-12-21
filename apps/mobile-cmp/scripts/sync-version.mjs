// 版本同步：apps/desktop-tauri/package.json 为真值，pubspec 的 +build 提供 versionCode
// 用法：node scripts/sync-version.mjs [--check]
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
const appRoot = join(here, '..');
const check = process.argv.includes('--check');

const pkg = JSON.parse(readFileSync(join(repo, 'apps/desktop-tauri/package.json'), 'utf8'));
const version = pkg.version;
if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
  console.error(`VERSION_SYNC_FAIL：apps/desktop-tauri/package.json version 非语义化版本：${version}`);
  process.exit(1);
}
const pubspec = readFileSync(join(repo, 'apps/mobile-flutter/pubspec.yaml'), 'utf8');
const buildMatch = pubspec.match(/^version:\s*(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\+(\d+)\s*$/m);
if (!buildMatch || Number(buildMatch[2]) <= 0) {
  console.error('VERSION_SYNC_FAIL：apps/mobile-flutter/pubspec.yaml 缺少 `version: X.Y.Z+N`（N > 0）');
  process.exit(1);
}
if (buildMatch[1] !== version) {
  console.error(`VERSION_SYNC_FAIL：pubspec 版本 ${buildMatch[1]} ≠ 主清单 ${version}（先运行 pnpm bump 同步版本）`);
  process.exit(1);
}
const versionCode = Number(buildMatch[2]);

const androidPath = join(appRoot, 'androidApp/build.gradle.kts');
const desktopPath = join(appRoot, 'desktopApp/build.gradle.kts');
const buildInfoPath = join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt');
const androidSource = readFileSync(androidPath, 'utf8');
const desktopSource = readFileSync(desktopPath, 'utf8');

function replaceExactlyOnce(source, regex, replacement, label) {
  const matches = source.match(new RegExp(regex.source, regex.flags.includes('g') ? regex.flags : `${regex.flags}g`));
  if (!matches || matches.length !== 1) {
    console.error(`VERSION_SYNC_FAIL：${label} 字段缺失或重复（匹配 ${matches?.length ?? 0} 次）`);
    process.exit(1);
  }
  return source.replace(regex, replacement);
}
const nextAndroid = replaceExactlyOnce(
  replaceExactlyOnce(androidSource, /versionCode = \d+/, `versionCode = ${versionCode}`, 'androidApp versionCode'),
  /versionName = "[^"]*"/,
  `versionName = "${version}"`,
  'androidApp versionName',
);
const nextDesktop = replaceExactlyOnce(
  desktopSource,
  /packageVersion = "[^"]*"/,
  `packageVersion = "${version}"`,
  'desktopApp packageVersion',
);
const buildInfoSource = `// 构建期版本常量：由 scripts/sync-version.mjs 从 apps/desktop-tauri/package.json 生成，勿手改。
package cn.wait.orbit.cmp

object BuildInfo {
    const val VERSION = "${version}"
    const val VERSION_CODE = ${versionCode}
}
`;

if (check) {
  // Windows 检出（core.autocrlf）带 CRLF：比较前归一，避免同内容假红。
  const norm = (s) => s.replace(/\r\n/g, '\n');
  const currentBuildInfo = readFileSync(buildInfoPath, 'utf8');
  const ok = norm(nextAndroid) === norm(androidSource) &&
    norm(nextDesktop) === norm(desktopSource) &&
    norm(currentBuildInfo) === norm(buildInfoSource);
  console.log(ok
    ? `VERSION_SYNC_OK ${version} (${versionCode})`
    : `VERSION_SYNC_FAIL 期望 ${version} (${versionCode})；运行 node scripts/sync-version.mjs 修复`);
  process.exit(ok ? 0 : 1);
}

writeFileSync(androidPath, nextAndroid);
writeFileSync(desktopPath, nextDesktop);
writeFileSync(buildInfoPath, buildInfoSource);
console.log(`VERSION_SYNC_OK ${version} (${versionCode}) → androidApp / desktopApp / BuildInfo`);
