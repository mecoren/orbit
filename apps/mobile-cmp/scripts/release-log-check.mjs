// 发版日志门禁（零依赖）：版本真值在 apps/desktop-tauri/package.json，
// CHANGELOG.md、core 版本日志（应用内关于页同源）与 CMP AboutContent 日志首条
// 必须同时对应当前版本。
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
const version = JSON.parse(
  readFileSync(join(repo, 'apps/desktop-tauri/package.json'), 'utf8'),
).version;
const changelog = readFileSync(join(repo, 'CHANGELOG.md'), 'utf8');
const coreLog = readFileSync(join(repo, 'crates/orbit-core/src/models/changelog/data.rs'), 'utf8');
const aboutLog = readFileSync(
  join(here, '../composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AboutContent.kt'),
  'utf8',
);

const failures = [];
const cleanChangelog = changelog.replace(/\r\n/g, '\n');
const esc = version.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// 顶层顺序：Unreleased 之后的首个版本段必须是当前版本（防止旧版本段里同名条目假通过）。
const releasedHeads = [...cleanChangelog.matchAll(/^## \[(?!Unreleased\])([^\]]+)\][^\n]*$/gm)].map((m) => m[0]);
const topReleased = [...cleanChangelog.matchAll(/^## \[(?!Unreleased\])([^\]]+)\]/gm)][0]?.[1];
if (topReleased !== version) {
  failures.push(`CHANGELOG.md 首个已发布版本段 ${topReleased ?? '未找到'} ≠ ${version}`);
}
const changelogHead = new RegExp(`^## \\[${esc}\\] - \\d{4}-\\d{2}-\\d{2}$`, 'm');
if (!changelogHead.test(cleanChangelog) || !releasedHeads.some((h) => h.startsWith(`## [${version}]`))) {
  failures.push(`CHANGELOG.md 缺少 ## [${version}] - YYYY-MM-DD 标题段`);
}
// core 日志首条（ALL_VERSIONS 头部）必须等于当前版本，避免旧条目/注释里的
// 字符串子串让门禁假通过。
const coreHead = /vec!\[\s*v\(\s*"([^"]+)"/.exec(coreLog)?.[1];
if (coreHead !== version) {
  failures.push(`core 日志首条 ${coreHead ?? '未找到'} ≠ ${version}`);
}
const aboutHead = /ChangelogEntry\(\s*version = "([^"]+)"/.exec(aboutLog)?.[1];
if (aboutHead !== version) {
  failures.push(`AboutContent.kt 日志首条 ${aboutHead ?? '未找到'} ≠ ${version}`);
}
if (failures.length > 0) {
  failures.forEach((line) => console.error(`FAIL  ${line}`));
  process.exit(1);
}
console.log(`RELEASE_LOG_OK ${version}`);
