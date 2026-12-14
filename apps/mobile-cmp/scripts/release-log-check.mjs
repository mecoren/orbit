// 发版日志门禁（零依赖）：版本真值在 apps/desktop/package.json，
// CHANGELOG.md 与 core 版本日志（应用内关于页同源）必须同时含该版本。
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
const version = JSON.parse(
  readFileSync(join(repo, 'apps/desktop/package.json'), 'utf8'),
).version;
const changelog = readFileSync(join(repo, 'CHANGELOG.md'), 'utf8');
const coreLog = readFileSync(join(repo, 'crates/orbit-core/src/models/changelog/data.rs'), 'utf8');

const failures = [];
if (!changelog.includes(`## [${version}]`)) {
  failures.push(`CHANGELOG.md 缺少 ## [${version}] 段`);
}
if (!coreLog.includes(`"${version}"`)) {
  failures.push(`crates/orbit-core/src/models/changelog/data.rs 缺少 ${version} 条目`);
}
if (failures.length > 0) {
  failures.forEach((line) => console.error(`FAIL  ${line}`));
  process.exit(1);
}
console.log(`RELEASE_LOG_OK ${version}`);
