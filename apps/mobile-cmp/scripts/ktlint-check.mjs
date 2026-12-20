#!/usr/bin/env node
/**
 * ktlint 静态检查门禁（基线零新增模式）
 *
 * 下载 ktlint-cli 1.6.0 到 `.tools/`（gitignored），以 `scripts/ktlint-baseline.xml`
 * 为基线检查全部 Kotlin 源集：新增违规即失败；存量风格问题由基线承载。
 *
 * 用法：
 *   node scripts/ktlint-check.mjs                  # 检查（CI 门禁）
 *   node scripts/ktlint-check.mjs --update-baseline # 重建基线（仅存量收敛后使用）
 */
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createWriteStream, existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..');
const VERSION = '1.6.0';
const SHA256 = '049afbda7706aa53a314a0d93b416e5ef5d3cc7a90ff5884818843a5bcbc9485';
const jar = path.join(root, '.tools', `ktlint-cli-${VERSION}-all.jar`);
const baseline = path.join(here, 'ktlint-baseline.xml');
const url = `https://repo1.maven.org/maven2/com/pinterest/ktlint/ktlint-cli/${VERSION}/ktlint-cli-${VERSION}-all.jar`;
const update = process.argv.includes('--update-baseline');
const patterns = ['commonMain', 'androidMain', 'desktopMain', 'iosMain', 'commonTest', 'desktopTest']
  .map((set) => `composeApp/src/${set}/kotlin/**/*.kt`)
  .concat(['desktopApp/src/main/kotlin/**/*.kt']);

function sha256Of(file) {
  return createHash('sha256').update(readFileSync(file)).digest('hex');
}

async function ensureJar() {
  if (existsSync(jar) && statSync(jar).size > 10_000_000 && sha256Of(jar) === SHA256) return;
  if (existsSync(jar)) rmSync(jar, { force: true });
  mkdirSync(path.dirname(jar), { recursive: true });
  console.log(`[ktlint] 下载 ${url}（校验 SHA-256）`);
  const res = await fetch(url);
  if (!res.ok) throw new Error(`下载 ktlint 失败：HTTP ${res.status}`);
  const tmp = `${jar}.tmp`;
  await pipeline(Readable.fromWeb(res.body), createWriteStream(tmp));
  const got = sha256Of(tmp);
  if (got !== SHA256) {
    rmSync(tmp, { force: true });
    throw new Error(`ktlint JAR SHA-256 不匹配：期望 ${SHA256}，实际 ${got}`);
  }
  renameSync(tmp, jar);
}

await ensureJar();

const java = process.env.JAVA_HOME
  ? path.join(process.env.JAVA_HOME, 'bin', process.platform === 'win32' ? 'java.exe' : 'java')
  : 'java';

if (update && existsSync(baseline)) rmSync(baseline);
const args = ['-jar', jar, `--baseline=${baseline}`, ...patterns];
const result = spawnSync(java, args, { cwd: root, stdio: 'inherit' });

if (result.error || result.status === null) {
  console.error(`[ktlint] 无法启动 ktlint：${result.error?.message ?? 'status=null'}`);
  process.exit(1);
}
if (update) {
  console.log(
    result.status === 0
      ? '[ktlint] 无违规，基线无需变更'
      : '[ktlint] 基线已写入 scripts/ktlint-baseline.xml',
  );
  process.exit(0);
}
if (result.status !== 0) {
  console.error('[ktlint] 发现新增违规（或基线缺失）；请修复后重跑，确需重建基线用 --update-baseline');
  process.exit(1);
}
console.log('KTLINT_OK');
