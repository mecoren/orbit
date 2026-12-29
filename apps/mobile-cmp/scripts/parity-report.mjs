#!/usr/bin/env node
/**
 * parity-report.mjs — CMP 常态化对齐度与发版检查报告生成器（零依赖，2026-12-17）。
 *
 * 依次执行全部静态门禁（版本同步/单调/功能对标/样式/ktlint/日志同源/发版就绪），
 * 汇总为一份 Markdown 报告；同时从 docs/PARITY.md §二 抽取当前 🟡/⛔ 差距。
 * 任一静态门禁失败则报告仍落盘（便于留证）但退出码为 1。
 *
 * 用法：
 *   node scripts/parity-report.mjs
 *   node scripts/parity-report.mjs --out build/parity-report.md
 */
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path, { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const appRoot = join(here, '..');
const repo = join(here, '..', '..', '..');

const args = process.argv.slice(2);
const outIndex = args.indexOf('--out');
const localNow = new Date();
const date = `${localNow.getFullYear()}-${String(localNow.getMonth() + 1).padStart(2, '0')}-${String(localNow.getDate()).padStart(2, '0')}`;
const outFile = path.resolve(
  appRoot,
  outIndex >= 0 && args[outIndex + 1] ? args[outIndex + 1] : `docs/对齐报告-CMP-${date}.md`,
);

const gates = [
  { name: '版本同步', script: 'sync-version.mjs', args: ['--check'] },
  { name: 'versionCode 单调', script: 'version-monotonic.mjs', args: [] },
  { name: 'versionCode 单调自检', script: 'version-monotonic.mjs', args: ['--self-test'] },
  { name: '功能面对标', script: 'parity-check.mjs', args: [] },
  { name: 'Flutter token 逐值对拍', script: 'token-parity.mjs', args: [] },
  { name: 'UI token / 静态样式', script: 'style-check.mjs', args: [] },
  { name: 'ktlint 基线零新增', script: 'ktlint-check.mjs', args: [] },
  { name: '更新日志同源', script: 'release-log-check.mjs', args: [] },
  { name: '发版就绪静态门禁', script: 'release-readiness.mjs', args: [] },
  { name: '发布回滚工具自检', script: 'release-rollback.mjs', args: ['--self-test'] },
  { name: '预览通道版本工具自检', script: 'beta-version.mjs', args: ['--self-test'] },
  {
    name: '性能探针门禁自检',
    script: '../../perf-metrics/cmp-mobile.mjs',
    args: ['--self-test'],
    cmd: 'node ../../perf-metrics/cmp-mobile.mjs --self-test',
  },
  {
    name: '运行时记分板自检',
    script: '../../perf-metrics/cmp-scorecard.mjs',
    args: ['--self-test'],
    cmd: 'node ../../perf-metrics/cmp-scorecard.mjs --self-test',
  },
  { name: '依赖新鲜度自检', script: 'deps-check.mjs', args: ['--self-test'] },
];

function tailLine(text) {
  const lines = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean);
  if (!lines.length) return '(无输出)';
  // JVM / npm 警告可能落在 stderr 末尾；优先取带成功标记的那一行。
  const marker = [...lines].reverse().find((l) => /(?:KTLINT_OK|PARITY_OK|TOKEN_PARITY_OK|VERSION_SYNC_OK|VERSION_MONOTONIC_OK|VERSION_MONOTONIC_SELF_TEST_OK|RELEASE_LOG_OK|RELEASE_READINESS_OK|RELEASE_ROLLBACK_SELF_TEST_OK|BETA_VERSION_SELF_TEST_OK|PERF_SELF_TEST_OK|DEPS_SELF_TEST_OK|DEPS_LATEST_OK|SELF_TEST_OK)|通过/.test(l));
  return (marker ?? lines[lines.length - 1]).slice(0, 180);
}

const results = [];
for (const gate of gates) {
  const scriptPath = gate.script.startsWith('..')
    ? path.resolve(appRoot, gate.script)
    : join(appRoot, 'scripts', gate.script);
  const proc = spawnSync(process.execPath, [scriptPath, ...gate.args], {
    cwd: appRoot,
    encoding: 'utf8',
    env: process.env,
    timeout: 300_000,
  });
  const output = `${proc.stdout ?? ''}\n${proc.stderr ?? ''}`.trim();
  results.push({
    ...gate,
    code: proc.status ?? 1,
    summary: tailLine(proc.status === 0 ? output : output || (proc.error?.message ?? '执行失败')),
  });
}

const failures = results.filter((r) => r.code !== 0);
const pkg = JSON.parse(readFileSync(join(repo, 'apps/desktop-tauri/package.json'), 'utf8'));
const pubspec = readFileSync(join(repo, 'apps/mobile-flutter/pubspec.yaml'), 'utf8');
const build = /^version:\s*\S+\+(\d+)/m.exec(pubspec)?.[1] ?? '?';

function currentGaps() {
  const parity = readFileSync(join(appRoot, 'docs', 'PARITY.md'), 'utf8');
  const start = parity.indexOf('## 二、');
  if (start < 0) return ['未找到 `docs/PARITY.md` §二 差距表。'];
  const rest = parity.slice(start);
  const end = rest.indexOf('\n## ', 5);
  const section = end >= 0 ? rest.slice(0, end) : rest;
  const rows = section
    .split(/\r?\n/)
    .filter((line) => line.startsWith('|') && (line.includes('🟡') || line.includes('⛔')))
    .map((line) => {
      const cells = line.split('|').slice(1, -1).map((cell) => cell.trim());
      const [name = '', status = '', ...detail] = cells;
      return `- **${name}** ${status}：${detail.join(' | ').replace(/\|/g, ' / ')}`;
    });
  return rows.length ? rows : ['- 当前差距表无 🟡/⛔ 项。'];
}

const now = new Date().toISOString();
const md = [
  `# CMP 对齐度与发版检查报告（${date}）`,
  '',
  `- 版本：\`${pkg.version}\`（versionCode ${build}）`,
  `- 生成时间：${now}`,
  `- 对标对象：\`apps/mobile-flutter\`（Flutter 移动端）+ 仓库发版口径 \`docs/08\``,
  `- 静态门禁结论：${failures.length === 0 ? `全部通过（${results.length}/${results.length}）` : `未通过 ${failures.length} 项`}`,
  '',
  '## 一、静态门禁结果',
  '',
  '| 门禁 | 命令 | 退出码 | 摘要 |',
  '| --- | --- | --- | --- |',
  ...results.map((r) => `| ${r.name} | \`${r.cmd ?? `node scripts/${r.script}${r.args.length ? ' ' + r.args.join(' ') : ''}`}\` | ${r.code} | ${r.summary.replace(/\|/g, '\\|')} |`),
  '',
  '## 二、当前差距与平台边界（摘自 docs/PARITY.md §二）',
  '',
  ...currentGaps(),
  '',
  '## 三、常态化机制',
  '',
  '- 每次改动 / CI：`node scripts/parity-report.mjs`（14 项静态/发版门禁，含单调/回滚/预览/性能/记分板/依赖新鲜度自检）、`token-parity`、`parity-check`、`style-check`、`ktlint-check`、`release-log-check`、`release-readiness`。',
  '- 发版前：`mobile-cmp-release.yml` 强校验版本/单调/签名/三端构建/清单；灰度与回滚见 `docs/RELEASE.md` §4。',
  '- 夜间常态化（每日 UTC 18:30 / 北京时间 02:30）：`.github/workflows/mobile-cmp-nightly.yml` 定时跑全量静态门禁 + 14 项对标报告 + `deps-check.mjs --check` 依赖新鲜度巡检 + `cmp-scorecard --run --gate`，始终上传 `orbit-cmp-nightly-report` artifact 并写 Job Summary。',
  '- 本报告由 `scripts/parity-report.mjs` 生成；CI 将 `build/parity-report.md` 作为 artifact 上传，每轮计划文档回写验证读数。',
  '',
].join('\n');

mkdirSync(dirname(outFile), { recursive: true });
writeFileSync(outFile, md, 'utf8');
for (const r of results) {
  console.log(`${r.code === 0 ? 'PASS' : 'FAIL'}  ${r.name} — ${r.summary}`);
}
console.log(`PARITY_REPORT ${failures.length === 0 ? 'OK' : 'FAIL'} → ${outFile}`);
process.exit(failures.length === 0 ? 0 : 1);
