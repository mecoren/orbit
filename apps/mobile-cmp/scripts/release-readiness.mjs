#!/usr/bin/env node
/**
 * release-readiness.mjs — CMP 发版就绪静态门禁（零依赖，2026-12-17 第二十二轮）。
 *
 * 把 Flutter/仓库发版全流程（版本同步 → 测试/构建 → 签名 → 三端产物 → 灰度/回滚 →
 * 常态化对标）固化为可执行检查：任一关键工作流 job、签名门禁、产物清单、回滚章节
 * 或版本源缺失即退出码 1。`--self-test` 用故意破坏的副本做负向自检。
 *
 * 用法：
 *   node scripts/release-readiness.mjs
 *   node scripts/release-readiness.mjs --self-test
 */
import { existsSync, readFileSync } from 'node:fs';
import path, { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..', '..');
const appRoot = join(here, '..');
const readRepo = (rel) => {
  const full = join(repo, rel);
  return existsSync(full) ? readFileSync(full, 'utf8') : '';
};
const readApp = (rel) => readRepo(join('apps/mobile-cmp', rel));
const existsApp = (rel) => existsSync(join(appRoot, rel));

function loadSources() {
  return {
    pkg: (() => {
      try {
        return JSON.parse(readRepo('apps/desktop-tauri/package.json') || '{}');
      } catch {
        return {};
      }
    })(),
    pubspec: readRepo('apps/mobile/pubspec.yaml'),
    androidGradle: readApp('androidApp/build.gradle.kts'),
    desktopGradle: readApp('desktopApp/build.gradle.kts'),
    buildInfo: readApp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt'),
    about: readApp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AboutContent.kt'),
    manifest: readApp('androidApp/src/main/AndroidManifest.xml'),
    catalog: readApp('gradle/libs.versions.toml'),
    changelog: readRepo('CHANGELOG.md'),
    coreLog: readRepo('crates/orbit-core/src/models/changelog/data.rs'),
    ci: readRepo('.github/workflows/mobile-cmp.yml'),
    rootCi: readRepo('.github/workflows/ci.yml'),
    releaseWorkflow: readRepo('.github/workflows/mobile-cmp-release.yml'),
    rootReleaseWorkflow: readRepo('.github/workflows/release.yml'),
    releaseDoc: readApp('docs/RELEASE.md'),
    parityDoc: readApp('docs/PARITY.md'),
    plan: readApp('docs/PLAN-2026-12-19-round27.md'),
    scripts: {
      syncVersion: existsApp('scripts/sync-version.mjs'),
      versionMonotonic: existsApp('scripts/version-monotonic.mjs'),
      parityCheck: existsApp('scripts/parity-check.mjs'),
      tokenParity: existsApp('scripts/token-parity.mjs'),
      styleCheck: existsApp('scripts/style-check.mjs'),
      ktlintCheck: existsApp('scripts/ktlint-check.mjs'),
      releaseLogCheck: existsApp('scripts/release-log-check.mjs'),
      parityReport: existsApp('scripts/parity-report.mjs'),
      releaseRollback: existsApp('scripts/release-rollback.mjs'),
    },
    ios: [
      'iosApp/iosApp/iOSApp.swift',
      'iosApp/iosApp/Info.plist',
      'iosApp/iosApp/Orbit.entitlements',
      'iosApp/OrbitWidget/OrbitWidget.swift',
      'iosApp/OrbitWidget/Info.plist',
      'iosApp/OrbitWidget/OrbitWidget.entitlements',
    ].every(existsApp),
  };
}

export function evaluate(s) {
  const failures = [];
  const check = (name, ok, detail = '') => {
    if (!ok) failures.push(`${name}${detail ? ` — ${detail}` : ''}`);
  };
  const version = s.pkg?.version;
  const build = /^version:\s*\S+\+(\d+)/m.exec(s.pubspec)?.[1];
  const androidCode = /versionCode\s*=\s*(\d+)/.exec(s.androidGradle)?.[1];
  const androidName = /versionName\s*=\s*"([^"]*)"/.exec(s.androidGradle)?.[1];
  const desktopVersion = /packageVersion\s*=\s*"([^"]*)"/.exec(s.desktopGradle)?.[1];

  // 1. 版本单一来源与同步
  check('版本真值存在（apps/desktop-tauri/package.json）', Boolean(version), '缺少 version');
  check('pubspec +build 存在', Boolean(build), 'apps/mobile/pubspec.yaml 缺少 version: X.Y.Z+N');
  const pubVersion = /^version:\s*(\d+\.\d+\.\d+)\+(\d+)\s*$/m.exec(s.pubspec);
  check('pubspec 版本号与主清单一致', Boolean(pubVersion) && pubVersion[1] === version, `实际 ${pubVersion?.[1] ?? '未找到'}`);
  check('Android versionName 同源', Boolean(version) && androidName === version, `实际 ${androidName}`);
  check('Android versionCode 同源', Boolean(build) && androidCode === build, `实际 ${androidCode}，期望 ${build}`);
  check('桌面 packageVersion 同源', Boolean(version) && desktopVersion === version, `实际 ${desktopVersion}`);
  check('BuildInfo 版本同源', Boolean(version) && s.buildInfo.includes(`VERSION = "${version}"`) && s.buildInfo.includes(`VERSION_CODE = ${build}`));
  const aboutHead = /ChangelogEntry\(\s*version = "([^"]+)"/.exec(s.about)?.[1];
  check('关于页日志首条为当前版本', Boolean(version) && aboutHead === version, `首条 ${aboutHead ?? '未找到'}`);
  check('Android release 签名环境变量注入', ['ORBIT_CMP_KEYSTORE', 'ORBIT_CMP_STORE_PASSWORD', 'ORBIT_CMP_KEY_ALIAS', 'ORBIT_CMP_KEY_PASSWORD'].every((k) => s.androidGradle.includes(k)));
  check('Release 构建未签名硬失败门禁（显式属性才放行）', s.androidGradle.includes('orbitCmpAllowUnsignedRelease') && s.androidGradle.includes('throw GradleException'));
  check('R8 规则含 kotlinx-datetime 0.9 ZoneRulesProvider dontwarn', readApp('androidApp/proguard-rules.pro').includes('-dontwarn java.time.zone.ZoneRulesProvider'));
  check('Android 关闭系统备份/迁移', s.manifest.includes('android:allowBackup="false"') && s.manifest.includes('dataExtractionRules') && s.manifest.includes('fullBackupContent="false"'));
  check('miuix-blur 低版本安全声明存在', s.manifest.includes('tools:overrideLibrary="top.yukonga.miuix.kmp.blur"'));
  check('桌面三平台打包格式齐全', ['TargetFormat.Msi', 'TargetFormat.Dmg', 'TargetFormat.Deb'].every((k) => s.desktopGradle.includes(k)));
  check('桌面安装包命名与 Tauri 隔离', s.desktopGradle.includes('packageName = "Orbit CMP"') && s.desktopGradle.includes('bundleID = "cn.wait.orbit.cmp"'));
  check('iOS 壳与 Widget 文件齐全', s.ios);

  // 2. 更新日志同源
  check('CHANGELOG 当前版本段存在', Boolean(version) && s.changelog.includes(`## [${version}]`));
  check('core 版本日志含当前版本', Boolean(version) && s.coreLog.includes(`"${version}"`));

  // 3. 发布流水线结构
  const rw = s.releaseWorkflow;
  check('发布流水线：tag v* 触发', rw.includes("tags:") && rw.includes("- 'v*'"));
  check('发布流水线：workflow_dispatch 且 dry_run 默认 true', rw.includes('workflow_dispatch:') && /dry_run:[\s\S]{0,200}default:\s*true/.test(rw));
  for (const job of ['verify-version:', 'test:', 'ios:', 'android:', 'desktop:', 'desktop-unix:', 'publish:']) {
    check(`发布流水线 job：${job.replace(':', '')}`, rw.includes(`\n  ${job}`));
  }
  check('发布流水线：tag 与包版本强校验', rw.includes('TAG') && rw.includes('package.json') && rw.includes('tag $TAG != package version'));
  check('发布流水线：非 tag 禁正式发布', rw.includes('dry_run') && rw.includes('非 tag 触发不允许正式发布'));
  check('发布流水线：单测 + Debug/Release 编译门禁', rw.includes(':composeApp:desktopTest') && rw.includes(':androidApp:assembleDebug') && rw.includes(':androidApp:assembleRelease'));
  check('发布流水线：三端构建命令', rw.includes('bundleRelease') && rw.includes('packageMsi') && rw.includes('packageDmg') && rw.includes('packageDeb'));
  const verifyBlock = rw.split(/\n  test:/)[0] || '';
  check('发布流水线：verify-version 固定 Node 22 + Java 25', verifyBlock.includes("node-version: '22'") && verifyBlock.includes("java-version: '25'"));
  check('发布流水线：verify-version 跑发版就绪负向自检', rw.includes('release-readiness.mjs --self-test'));
  check('发布流水线：iOS framework 编译验证（debug sim + release sim/device）与 6 壳文件', rw.includes('linkDebugFrameworkIosSimulatorArm64') && rw.includes('linkReleaseFrameworkIosSimulatorArm64') && rw.includes('linkReleaseFrameworkIosArm64') && ['Orbit.entitlements', 'OrbitWidget.swift', 'OrbitWidget.entitlements'].every((k) => rw.includes(k)));
  check('发布流水线：签名四件缺失即失败', ['ORBIT_CMP_KEYSTORE_BASE64', 'ORBIT_CMP_STORE_PASSWORD', 'ORBIT_CMP_KEY_ALIAS', 'ORBIT_CMP_KEY_PASSWORD'].every((k) => rw.includes(k)) && rw.includes('missing=1'));
  check('发布流水线：apksigner 验签', rw.includes('apksigner') && rw.includes('verify --print-certs'));
  check(
    '发布流水线：证书指纹从 keystore 推导并同时复核 APK/AAB（dry_run 同样执行）',
    rw.includes('ORBIT_CMP_EXPECTED_CERT_SHA256') &&
      rw.includes('keytool -printcert -jarfile') &&
      rw.includes('AAB 证书指纹不匹配') &&
      rw.includes('APK 证书指纹不匹配'),
  );
  check('发布流水线：产物元数据校验（包名/versionName/minSdk）', rw.includes('aapt2') && rw.includes('dump badging') && rw.includes('APK_BADGING_OK'));
  check('发布流水线：publish 前校验资产集合完整与 manifest 版本/命名', rw.includes('CMP_ASSETS_OK') && rw.includes('latest-cmp.json version 不匹配') && rw.includes('latest-cmp.json apk 命名不匹配'));
  check(
    '发布流水线：校验和按平台分文件（unix 防矩阵覆盖）',
    rw.includes('SHA256SUMS.cmp-android') &&
      rw.includes('SHA256SUMS.cmp-desktop') &&
      rw.includes('SHA256SUMS.cmp-unix-${RUNNER_OS}') &&
      !rw.includes('> SHA256SUMS.cmp-unix\n'),
  );
  check(
    '发布流水线：只上传版本化产物（无未版本化裸 APK/AAB/MSI）',
    rw.includes('Orbit-CMP_*.apk') &&
      rw.includes('Orbit-CMP_*.aab') &&
      rw.includes('Orbit-CMP_*.msi') &&
      !rw.includes('- apps/mobile-cmp/androidApp/build/outputs/apk/release/*.apk') &&
      !rw.includes('- apps/mobile-cmp/androidApp/build/outputs/bundle/release/*.aab') &&
      !rw.includes('- apps/mobile-cmp/desktopApp/build/compose/binaries/main/msi/*.msi'),
  );
  check(
    '发布流水线：publish 前校验 SHA256SUMS 与 latest-cmp.json',
    rw.includes('sha256sum -c') && rw.includes('LATEST_CMP_OK') && rw.includes('latest-cmp.json sha256 不匹配'),
  );
  check('发布流水线：latest-cmp.json 生成', rw.includes('latest-cmp.json') && rw.includes('"version"') && rw.includes('"sha256"'));
  check('发布流水线：等待主 Release 后只挂载资产', rw.includes('gh release view') && rw.includes('gh release upload') && !rw.includes('gh release create'));
  check('主发布链存在（同一 v* tag 序列）', /tags:\s*\[?\s*["']v\*/.test(s.rootReleaseWorkflow));

  // 4. 日常 CI 门禁
  const ci = s.ci;
  check('CI：版本/单调/对标/token/样式/ktlint/日志门禁', ['sync-version.mjs --check', 'version-monotonic.mjs', 'parity-check.mjs', 'token-parity.mjs', 'style-check.mjs', 'ktlint-check.mjs', 'release-log-check.mjs'].every((k) => ci.includes(k)));
  check('CI：发版就绪（含 --self-test）与对标报告门禁', ci.includes('release-readiness.mjs --self-test') && ci.includes('parity-report.mjs'));
  check('CI：桌面单测 + 双 APK + 桌面分发包', ci.includes(':composeApp:desktopTest') && ci.includes(':androidApp:assembleDebug') && ci.includes(':androidApp:assembleRelease') && ci.includes(':desktopApp:createDistributable'));
  check('CI：性能探针步骤不再 continue-on-error（exit 1 必拦，exit 2 显式 SKIP）', ci.includes('cmp-mobile.mjs --gate') && !ci.includes('continue-on-error: true') && ci.includes('rc=$?') && ci.includes('exit "$rc"'));
  check('CI：触发路径覆盖 Flutter token 真值、基线与发布 workflow', ['apps/mobile/lib/core/theme/**', 'apps/mobile/lib/modules/todo/logic/**', 'perf-metrics/cmp-mobile-baselines.json', '.github/workflows/ci.yml', '.github/workflows/release.yml'].every((k) => ci.includes(k)));
  check('CI：对标报告始终上传（if: always）', ci.includes('Upload parity report') && /Upload parity report[\s\S]{0,120}if:\s*always\(\)/.test(ci));
  check('CI：iOS framework job', ci.includes('ios-framework:') && ci.includes('linkDebugFrameworkIosSimulatorArm64') && ci.includes('linkReleaseFrameworkIosArm64') && ci.includes('IOS_SHELL_OK'));
  check(
    '性能脚本：--gate --record 先判门禁、阈值缺失 fail-closed、无效 jank 记 null',
    readRepo('perf-metrics/cmp-mobile.mjs').includes('[cmp-mobile] FAIL') &&
      readRepo('perf-metrics/cmp-mobile.mjs').includes('if (invalid) return null') &&
      readRepo('perf-metrics/cmp-mobile.mjs').includes('缺少 cmp-mobile-baselines.json thresholds（门禁配置缺失不允许 SKIP）'),
  );
  check('性能基线文件含 thresholds/measured', readRepo('perf-metrics/cmp-mobile-baselines.json').includes('"thresholds"') && readRepo('perf-metrics/cmp-mobile-baselines.json').includes('"measured"'));
  check('主发布链审计：CMP 签名 Secrets 门禁就位', s.rootReleaseWorkflow.includes('CMP 发布签名就位') && s.rootReleaseWorkflow.includes('ORBIT_CMP_KEYSTORE_BASE64'));
  check('主 CI（release.yml 复用）：含 mobile-cmp job 与完整构建', s.rootCi.includes('\n  mobile-cmp:') && s.rootCi.includes(':composeApp:desktopTest') && s.rootCi.includes(':androidApp:assembleDebug') && s.rootCi.includes(':androidApp:assembleRelease') && s.rootCi.includes(':desktopApp:createDistributable'));

  // 5. 发版文档（灰度/回滚/热修复/检查单）
  for (const heading of ['## 1. 六步发版', '## 2. CI 门禁', '## 3. 签名（Android）', '## 4. 灰度发布与回滚', '### 4.1', '### 4.2 回滚触发标准', '### 4.3 回滚动作', '热修复流程', '## 5. 发布检查单', '## 6. 当前版本矩阵']) {
    check(`发版文档章节：${heading}`, s.releaseDoc.includes(heading));
  }
  check('发版文档：灰度档位与门槛完整', ['Internal testing', 'Closed testing', 'Production 1% → 5% → 20% → 50% → 100%', 'crash-free sessions ≥ 99.5%', 'ANR ≤ 0.5%'].every((k) => s.releaseDoc.includes(k)));
  check('发版文档：回滚动作覆盖三端', ['Google Play', 'GitHub Release', 'MSI/DMG/DEB', 'latest-cmp.json', 'Halt rollout'].every((k) => s.releaseDoc.includes(k)));

  // 6. 对标治理物与依赖唯一性
  check('对标表与第二十七轮计划存在', s.parityDoc.includes('功能与流程对标表') && s.plan.includes('第二十七轮'));
  check('门禁脚本齐全（含 token-parity）', Object.values(s.scripts).every(Boolean));
  check(
    '回滚工具可执行且文档写明命令',
    s.scripts.releaseRollback &&
      readApp('scripts/release-rollback.mjs').includes('release-rollback') &&
      readApp('scripts/release-rollback.mjs').includes('--self-test') &&
      s.releaseDoc.includes('release-rollback.mjs'),
  );
  check(
    '依赖为 Compose + Miuix + SaltUI（均精确锁版）',
    s.catalog.includes('io.github.moriafly:salt-ui') &&
      s.catalog.includes('saltui = "3.1.0"') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-blur'),
  );

  return failures;
}

function main() {
  const sources = loadSources();
  const failures = evaluate(sources);
  for (const line of failures) console.error(`FAIL  ${line}`);
  if (process.argv.includes('--self-test')) {
    const tampered = { ...sources, releaseWorkflow: sources.releaseWorkflow.replace(/apksigner/g, 'apksign') };
    const badA = evaluate(tampered);
    const tamperedB = { ...sources, releaseDoc: sources.releaseDoc.replace('### 4.3 回滚动作', '### 4.3 removed') };
    const badB = evaluate(tamperedB);
    const tamperedC = { ...sources, rootCi: sources.rootCi.replace('\n  mobile-cmp:', '\n  mobile-cmp-disabled:') };
    const badC = evaluate(tamperedC);
    const tamperedD = { ...sources, releaseWorkflow: sources.releaseWorkflow.replace('SHA256SUMS.cmp-unix-${RUNNER_OS}', 'SHA256SUMS.cmp-unix') };
    const badD = evaluate(tamperedD);
    if (badA.length === 0 || badB.length === 0 || badC.length === 0 || badD.length === 0) {
      console.error('FAIL  self-test：破坏关键项后未检出失败');
      process.exit(1);
    }
    console.log(`RELEASE_READINESS_SELF_TEST_OK（负向检出 ${badA.length + badB.length + badC.length + badD.length} 项）`);
  }
  if (failures.length > 0) {
    console.error(`RELEASE_READINESS_FAIL：${failures.length} 项不通过`);
    process.exit(1);
  }
  console.log(`RELEASE_READINESS_OK ${sources.pkg.version}（CI/发版/文档/依赖口径）`);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  main();
}
