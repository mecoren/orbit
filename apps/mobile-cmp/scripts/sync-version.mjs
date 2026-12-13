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
const versionCode = buildMatch ? Number(buildMatch[1]) : 1;

const gradlePath = join(appRoot, 'composeApp/build.gradle.kts');
const source = readFileSync(gradlePath, 'utf8');
const next = source
  .replace(/versionCode = \d+/, `versionCode = ${versionCode}`)
  .replace(/versionName = "[^"]*"/, `versionName = "${version}"`)
  .replace(/packageVersion = "[^"]*"/, `packageVersion = "${version}"`);

if (check) {
  const ok = next === source;
  console.log(ok
    ? `VERSION_SYNC_OK ${version} (${versionCode})`
    : `VERSION_SYNC_FAIL 期望 ${version} (${versionCode})；运行 node scripts/sync-version.mjs 修复`);
  process.exit(ok ? 0 : 1);
}

writeFileSync(gradlePath, next);
console.log(`VERSION_SYNC_OK ${version} (${versionCode}) → composeApp/build.gradle.kts`);
