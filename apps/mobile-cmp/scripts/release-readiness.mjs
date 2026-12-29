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
    pubspec: readRepo('apps/mobile-flutter/pubspec.yaml'),
    androidGradle: readApp('androidApp/build.gradle.kts'),
    desktopGradle: readApp('desktopApp/build.gradle.kts'),
    buildInfo: readApp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt'),
    about: readApp('composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AboutContent.kt'),
    manifest: readApp('androidApp/src/main/AndroidManifest.xml'),
    catalog: readApp('gradle/libs.versions.toml'),
    changelog: readRepo('CHANGELOG.md'),
    coreLog: readRepo('crates/orbit-core/src/models/changelog/data.rs'),
    ci: readRepo('.github/workflows/mobile-cmp.yml'),
    betaWorkflow: readRepo('.github/workflows/mobile-cmp-beta.yml'),
    nightlyWorkflow: readRepo('.github/workflows/mobile-cmp-nightly.yml'),
    rootCi: readRepo('.github/workflows/ci.yml'),
    releaseWorkflow: readRepo('.github/workflows/mobile-cmp-release.yml'),
    rootReleaseWorkflow: readRepo('.github/workflows/release.yml'),
    releaseDoc: readApp('docs/RELEASE.md'),
    parityDoc: readApp('docs/PARITY.md'),
    plan: readApp('docs/PLAN-2026-12-21-round34.md'),
    plan47: readApp('docs/PLAN-2026-12-29-round47.md'),
    plan48: readApp('docs/PLAN-2026-12-30-round48.md'),
    perfScript: readRepo('perf-metrics/cmp-mobile.mjs'),
    baseline: readRepo('perf-metrics/cmp-mobile-baselines.json'),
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
      betaVersion: existsApp('scripts/beta-version.mjs'),
      depsCheck: existsApp('scripts/deps-check.mjs'),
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
  check('pubspec +build 存在', Boolean(build), 'apps/mobile-flutter/pubspec.yaml 缺少 version: X.Y.Z+N');
  const pubVersion = /^version:\s*(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\+(\d+)\s*$/m.exec(s.pubspec);
  check('pubspec 版本号与主清单一致', Boolean(pubVersion) && pubVersion[1] === version, `实际 ${pubVersion?.[1] ?? '未找到'}`);
  check('Android versionName 同源', Boolean(version) && androidName === version, `实际 ${androidName}`);
  check('Android versionCode 同源', Boolean(build) && androidCode === build, `实际 ${androidCode}，期望 ${build}`);
  check('桌面 packageVersion 同源', Boolean(version) && desktopVersion === version, `实际 ${desktopVersion}`);
  check('BuildInfo 版本同源', Boolean(version) && s.buildInfo.includes(`VERSION = "${version}"`) && s.buildInfo.includes(`VERSION_CODE = ${build}`));
  const aboutHead = /ChangelogEntry\(\s*version = "([^"]+)"/.exec(s.about)?.[1];
  check('关于页日志首条为当前版本', Boolean(version) && aboutHead === version, `首条 ${aboutHead ?? '未找到'}`);
  check('Android release 签名环境变量注入', ['ORBIT_CMP_KEYSTORE', 'ORBIT_CMP_STORE_PASSWORD', 'ORBIT_CMP_KEY_ALIAS', 'ORBIT_CMP_KEY_PASSWORD'].every((k) => s.androidGradle.includes(k)));
  check('Android 签名配置四件齐全且拒绝空字符串', s.androidGradle.includes('takeIf { it.isNotBlank() }') && s.androidGradle.includes('storePassword != null && keyAlias != null && keyPassword != null'));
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
  const publishBlock = rw.split(/\n  publish:/)[1] || '';
  check(
    '发布流水线：publish 仅 tag/非 dry-run 且依赖全部构建作业',
    publishBlock.includes("if: ${{ github.event_name == 'push' || inputs.dry_run == false }}") &&
      publishBlock.includes('needs: [verify-version, ios, android, desktop, desktop-unix]'),
  );
  check(
    '发布流水线：先安装包/校验和后 latest-cmp.json 并远端复核',
    rw.includes("find dist -type f ! -name 'latest-cmp.json'") &&
      rw.includes('RELEASE_UPLOAD_OK') &&
      rw.includes('RELEASE_REMOTE_VERIFY_OK') &&
      rw.includes('cmp -s "$RUNNER_TEMP/remote-check/latest-cmp.json" dist/latest-cmp.json'),
  );
  check('主发布链存在（同一 v* tag 序列）', /tags:\s*\[?\s*["']v\*/.test(s.rootReleaseWorkflow));

  // 4. 日常 CI 门禁
  const ci = s.ci;
  check('CI：版本/单调/对标/token/样式/ktlint/日志门禁', ['sync-version.mjs --check', 'version-monotonic.mjs', 'parity-check.mjs', 'token-parity.mjs', 'style-check.mjs', 'ktlint-check.mjs', 'release-log-check.mjs'].every((k) => ci.includes(k)));
  check('CI：发版就绪（含 --self-test）与对标报告门禁', ci.includes('release-readiness.mjs --self-test') && ci.includes('parity-report.mjs'));
  check('CI：桌面单测 + 双 APK + 桌面分发包', ci.includes(':composeApp:desktopTest') && ci.includes(':androidApp:assembleDebug') && ci.includes(':androidApp:assembleRelease') && ci.includes(':desktopApp:createDistributable'));
  check('CI：性能探针步骤不再 continue-on-error（exit 1 必拦，exit 2 显式 SKIP）', ci.includes('cmp-mobile.mjs --gate') && !ci.includes('continue-on-error: true') && ci.includes('rc=$?') && ci.includes('exit "$rc"'));
  check('CI：触发路径覆盖 Flutter token 真值、基线与发布 workflow', ['apps/mobile-flutter/lib/core/theme/**', 'apps/mobile-flutter/lib/modules/todo/logic/**', 'perf-metrics/cmp-mobile-baselines.json', '.github/workflows/ci.yml', '.github/workflows/release.yml'].every((k) => ci.includes(k)));
  check('CI：对标报告始终上传（if: always）', ci.includes('Upload parity report') && /Upload parity report[\s\S]{0,120}if:\s*always\(\)/.test(ci));
  check('CI：iOS framework job', ci.includes('ios-framework:') && ci.includes('linkDebugFrameworkIosSimulatorArm64') && ci.includes('linkReleaseFrameworkIosArm64') && ci.includes('IOS_SHELL_OK'));
  check(
    '性能脚本：--gate --record 先判门禁、阈值缺失 fail-closed、无效 jank 记 null',
    s.perfScript.includes('[cmp-mobile] FAIL') &&
      s.perfScript.includes('if (invalid) return null') &&
      s.perfScript.includes('缺少 cmp-mobile-baselines.json thresholds（门禁配置缺失不允许 SKIP）') &&
      s.perfScript.includes('--record 必须与 --gate 同用') &&
      s.perfScript.includes('已安装包 versionName=') &&
      s.perfScript.includes('adb 不可用') &&
      s.perfScript.includes('warmStartP95Ms') &&
      s.perfScript.includes('PKG !== "cn.wait.orbit.cmp"'),
  );
  let baseline = null;
  try {
    baseline = JSON.parse(s.baseline);
  } catch {
    baseline = null;
  }
  check('性能基线文件含 thresholds/measured', Boolean(baseline?.thresholds) && Boolean(baseline?.measured));
  check(
    '性能基线 measured 版本与当前安装包一致（防陈旧基线）',
    Boolean(baseline) &&
      baseline.measured?.environment?.versionName === version &&
      String(baseline.measured?.environment?.versionCode ?? '') === String(build),
    `基线 ${baseline?.measured?.environment?.versionName ?? '?'}(${baseline?.measured?.environment?.versionCode ?? '?'})，期望 ${version}(${build ?? '?'})`,
  );
  check('主发布链审计：CMP 签名 Secrets 门禁就位', s.rootReleaseWorkflow.includes('CMP 发布签名就位') && s.rootReleaseWorkflow.includes('ORBIT_CMP_KEYSTORE_BASE64'));
  check('主 CI（release.yml 复用）：含 mobile-cmp job 与完整构建', s.rootCi.includes('\n  mobile-cmp:') && s.rootCi.includes(':composeApp:desktopTest') && s.rootCi.includes(':androidApp:assembleDebug') && s.rootCi.includes(':androidApp:assembleRelease') && s.rootCi.includes(':desktopApp:createDistributable'));

  // 5. 发版文档（灰度/回滚/热修复/检查单）
  for (const heading of ['## 1. 六步发版', '## 2. CI 门禁', '## 3. 签名（Android）', '## 4. 灰度发布与回滚', '### 4.1', '### 4.2 回滚触发标准', '### 4.3 回滚动作', '热修复流程', '## 5. 发布检查单', '## 6. 当前版本矩阵']) {
    check(`发版文档章节：${heading}`, s.releaseDoc.includes(heading));
  }
  check('发版文档：灰度档位与门槛完整', ['Internal testing', 'Closed testing', 'Production 1% → 5% → 20% → 50% → 100%', 'crash-free sessions ≥ 99.5%', 'ANR ≤ 0.5%'].every((k) => s.releaseDoc.includes(k)));
  check('发版文档：回滚动作覆盖三端', ['Google Play', 'GitHub Release', 'MSI/DMG/DEB', 'latest-cmp.json', 'Halt rollout'].every((k) => s.releaseDoc.includes(k)));
  check(
    '预览通道工作流：main 推送 + 静态门禁 + beta 版本改写 + 滚动 prerelease 挂载',
    s.betaWorkflow.includes('branches: [main]') &&
      s.betaWorkflow.includes('beta-version.mjs --self-test') &&
      s.betaWorkflow.includes('beta-version.mjs --apply --run') &&
      s.betaWorkflow.includes('latest-cmp-beta.json') &&
      s.betaWorkflow.includes('gh release upload cmp-beta') &&
      s.betaWorkflow.includes('BETA_RELEASE_OK') &&
      s.betaWorkflow.includes('steps.signing.outputs.ok') &&
      s.betaWorkflow.includes('ORBIT_CMP_KEYSTORE_BASE64'),
  );
  check('发版文档：预览通道灰度与回滚完整', ['### 4.4', 'latest-cmp-beta.json', 'cmp-beta', 'beta-version.mjs'].every((k) => s.releaseDoc.includes(k)));
  check(
    '夜间常态化对标工作流：定时 + 手动 + 14 项报告 + 依赖巡检 + 记分板 + 报告归档',
    s.nightlyWorkflow.includes('schedule:') &&
      s.nightlyWorkflow.includes('cron:') &&
      s.nightlyWorkflow.includes('workflow_dispatch:') &&
      s.nightlyWorkflow.includes('parity-report.mjs --out build/parity-report.md') &&
      s.nightlyWorkflow.includes('deps-check.mjs --check') &&
      s.nightlyWorkflow.includes('cmp-mobile.mjs --self-test') &&
      s.nightlyWorkflow.includes('cmp-scorecard.mjs --self-test') &&
      s.nightlyWorkflow.includes('cmp-scorecard.mjs --run --gate') &&
      s.nightlyWorkflow.includes('upload-artifact') &&
      s.nightlyWorkflow.includes('GITHUB_STEP_SUMMARY'),
  );
  check('发版文档：夜间常态化对标机制说明', s.releaseDoc.includes('mobile-cmp-nightly.yml'));
  check('发版文档：依赖新鲜度巡检说明', s.releaseDoc.includes('deps-check.mjs'));
  check('第四十七轮计划存在', Boolean(s.plan47) && s.plan47.includes('第四十七轮'));
  check('第四十八轮计划存在', Boolean(s.plan48) && s.plan48.includes('第四十八轮') && s.plan48.includes('0.9.5-rc07'));
  check(
    '依赖新鲜度巡检脚本存在且可自检',
    s.scripts.depsCheck &&
      readApp('scripts/deps-check.mjs').includes('DEPS_SELF_TEST_OK') &&
      readApp('scripts/deps-check.mjs').includes('DEPS_LATEST_OK') &&
      readApp('scripts/deps-check.mjs').includes('evaluateDependencies'),
  );
  check('夜间工作流：依赖新鲜度巡检', s.nightlyWorkflow.includes('deps-check.mjs --check'));

  // 6. 对标治理物与依赖唯一性
  check('对标表与第三十四轮计划存在', s.parityDoc.includes('功能与流程对标表') && s.plan.includes('第三十四轮'));
  check('门禁脚本齐全（含 token-parity）', Object.values(s.scripts).every(Boolean));
  check(
    '回滚工具可执行且文档写明命令',
    s.scripts.releaseRollback &&
      readApp('scripts/release-rollback.mjs').includes('release-rollback') &&
      readApp('scripts/release-rollback.mjs').includes('--self-test') &&
      s.releaseDoc.includes('release-rollback.mjs'),
  );
  check(
    '依赖为 Compose + Miuix 全家桶（均精确锁版）',
    s.catalog.includes('top.yukonga.miuix.kmp:miuix-ui') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-blur') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-glass') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-preference') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-nav') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-material') &&
      s.catalog.includes('top.yukonga.miuix.kmp:miuix-icons-symbol') &&
      !s.catalog.includes('moriafly'),
  );

  return failures;
}

function main() {
  const sources = loadSources();
  const failures = evaluate(sources);
  for (const line of failures) console.error(`FAIL  ${line}`);
  if (process.argv.includes('--self-test')) {
    if (failures.length > 0) {
      console.error(`FAIL  self-test：干净基线仍有 ${failures.length} 项失败`);
      process.exit(1);
    }
    const cases = [
      {
        label: 'apksigner 验签',
        needle: 'apksigner',
        mutate: (s) => ({ ...s, releaseWorkflow: s.releaseWorkflow.replace(/apksigner/g, 'apksign') }),
      },
      {
        label: '回滚章节缺失',
        needle: '### 4.3 回滚动作',
        mutate: (s) => ({ ...s, releaseDoc: s.releaseDoc.replace('### 4.3 回滚动作', '### 4.3 removed') }),
      },
      {
        label: '主 CI 禁用 mobile-cmp',
        needle: '主 CI',
        mutate: (s) => ({ ...s, rootCi: s.rootCi.replace('\n  mobile-cmp:', '\n  mobile-cmp-disabled:') }),
      },
      {
        label: 'unix 校验和覆盖',
        needle: '校验和按平台分文件',
        mutate: (s) => ({
          ...s,
          releaseWorkflow: s.releaseWorkflow.replace('SHA256SUMS.cmp-unix-${RUNNER_OS}', 'SHA256SUMS.cmp-unix'),
        }),
      },
      {
        label: 'publish 条件',
        needle: 'publish 仅 tag/非 dry-run',
        mutate: (s) => {
          const cond = "if: ${{ github.event_name == 'push' || inputs.dry_run == false }}";
          const idx = s.releaseWorkflow.lastIndexOf(cond);
          return {
            ...s,
            releaseWorkflow:
              idx < 0
                ? s.releaseWorkflow
                : `${s.releaseWorkflow.slice(0, idx)}if: true${s.releaseWorkflow.slice(idx + cond.length)}`,
          };
        },
      },
      {
        label: '上传顺序',
        needle: '先安装包/校验和后 latest-cmp.json',
        mutate: (s) => ({
          ...s,
          releaseWorkflow: s.releaseWorkflow.replace("find dist -type f ! -name 'latest-cmp.json'", 'find dist -type f'),
        }),
      },
      {
        label: '性能脚本 record 门禁',
        needle: '性能脚本',
        mutate: (s) => ({ ...s, perfScript: s.perfScript.replace('--record 必须与 --gate 同用', '--record 可单独使用') }),
      },
      {
        label: '性能基线陈旧版本',
        needle: '性能基线 measured 版本',
        mutate: (s) => {
          const parsed = JSON.parse(s.baseline);
          parsed.measured.environment.versionName = '0.0.0-stale';
          return { ...s, baseline: JSON.stringify(parsed, null, 2) };
        },
      },
      {
        label: '预览通道工作流缺失版本改写',
        needle: '预览通道工作流',
        mutate: (s) => ({
          ...s,
          betaWorkflow: s.betaWorkflow.replace('beta-version.mjs --apply --run', 'beta-version.mjs --print'),
        }),
      },
      {
        label: '预览通道文档缺失',
        needle: '预览通道灰度与回滚',
        mutate: (s) => ({ ...s, releaseDoc: s.releaseDoc.replace('### 4.4', '### removed') }),
      },
      {
        label: '夜间对标工作流缺记分板或定时',
        needle: '夜间常态化对标工作流',
        mutate: (s) => ({
          ...s,
          nightlyWorkflow: s.nightlyWorkflow
            .replace('cmp-scorecard.mjs --run --gate', 'cmp-scorecard.mjs --help')
            .replace('schedule:', 'push:'),
        }),
      },
      {
        label: '夜间工作流缺依赖新鲜度巡检',
        needle: '夜间工作流：依赖新鲜度巡检',
        mutate: (s) => ({ ...s, nightlyWorkflow: s.nightlyWorkflow.replace('deps-check.mjs --check', 'deps-check.mjs --help') }),
      },
    ];
    let detected = 0;
    for (const c of cases) {
      const bad = evaluate(c.mutate(sources));
      if (!bad.some((line) => line.includes(c.needle))) {
        console.error(`FAIL  self-test：${c.label} 变异未被精确检出（命中 ${bad.length} 项）`);
        process.exit(1);
      }
      detected += bad.length;
    }
    console.log(`RELEASE_READINESS_SELF_TEST_OK（${cases.length} 项精确负向变异，检出 ${detected} 项）`);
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
