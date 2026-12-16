// 版本同步：apps/desktop/package.json 为真值，pubspec 的 +build 提供 versionCode
// 用法：node scripts/sync-version.mjs [--check]
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
const appRoot = join(here, '..');
const check = process.argv.includes('--check');

const pkg = JSON.parse(readFileSync(join(repo, 'apps/desktop/package.json'), 'utf8'));
const version = pkg.version;
const pubspec = readFileSync(join(repo, 'apps/mobile/pubspec.yaml'), 'utf8');
const buildMatch = pubspec.match(/^version:\s*\S+\+(\d+)/m);
if (!buildMatch || Number(buildMatch[1]) <= 0) {
  console.error('VERSION_SYNC_FAIL：apps/mobile/pubspec.yaml 缺少 `version: X.Y.Z+N`（N > 0）');
  process.exit(1);
}
const versionCode = Number(buildMatch[1]);

const androidPath = join(appRoot, 'androidApp/build.gradle.kts');
const desktopPath = join(appRoot, 'desktopApp/build.gradle.kts');
const buildInfoPath = join(appRoot, 'composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt');
const androidSource = readFileSync(androidPath, 'utf8');
const desktopSource = readFileSync(desktopPath, 'utf8');

const nextAndroid = androidSource
  .replace(/versionCode = \d+/, `versionCode = ${versionCode}`)
  .replace(/versionName = "[^"]*"/, `versionName = "${version}"`);
const nextDesktop = desktopSource
  .replace(/packageVersion = "[^"]*"/, `packageVersion = "${version}"`);
const buildInfoSource = `// 构建期版本常量：由 scripts/sync-version.mjs 从 apps/desktop/package.json 生成，勿手改。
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
