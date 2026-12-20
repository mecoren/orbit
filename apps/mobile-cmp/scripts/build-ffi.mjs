#!/usr/bin/env node
/**
 * build-ffi.mjs — 构建 orbit-cmp-ffi 原生库（Android JNI / 桌面 JNI）
 *
 * 用法：
 *   node scripts/build-ffi.mjs --desktop         # 构建当前桌面宿主动态库
 *   node scripts/build-ffi.mjs --android [triple...] # 构建 Android .so（默认 x86_64/arm64/armv7）
 *   node scripts/build-ffi.mjs --all
 *
 * 产物：
 *   apps/mobile-cmp/build/ffi/desktop/<liborbit_cmp_ffi.{dll,so,dylib}>
 *   apps/mobile-cmp/build/ffi/android/<abi>/liborbit_cmp_ffi.so
 * 说明：产物在 build/ 下（gitignore，不入库）；真机/模拟器联调时把 .so 放进
 * androidApp/src/main/jniLibs/<abi>/ 或通过 ORBIT_CMP_FFI_LIB 指绝对路径（桌面测试）。
 */
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const cmpRoot = path.resolve(here, '..');
const repoRoot = path.resolve(cmpRoot, '..', '..');
const outRoot = path.join(cmpRoot, 'build', 'ffi');

const args = process.argv.slice(2);
const doDesktop = args.includes('--desktop') || args.includes('--all') || args.length === 0;
const doAndroid = args.includes('--android') || args.includes('--all');
const explicitTriples = args.filter((a) => !a.startsWith('--') && a.endsWith('-android'));

function run(cmd, cmdArgs, opts = {}) {
  console.log(`[ffi] $ ${cmd} ${cmdArgs.join(' ')}`);
  const result = spawnSync(cmd, cmdArgs, {
    cwd: repoRoot,
    stdio: 'inherit',
    shell: process.platform === 'win32',
    ...opts,
  });
  if (result.status !== 0) {
    throw new Error(`${cmd} 退出码 ${result.status}`);
  }
}

function desktopLibName() {
  if (process.platform === 'win32') return 'orbit_cmp_ffi.dll';
  if (process.platform === 'darwin') return 'liborbit_cmp_ffi.dylib';
  return 'liborbit_cmp_ffi.so';
}

function buildDesktop() {
  run('cargo', ['build', '-p', 'orbit-cmp-ffi']);
  const name = desktopLibName();
  const src = path.join(repoRoot, 'target', 'debug', name);
  if (!existsSync(src)) throw new Error(`未找到桌面产物 ${src}`);
  const dir = path.join(outRoot, 'desktop');
  mkdirSync(dir, { recursive: true });
  copyFileSync(src, path.join(dir, name));
  console.log(`[ffi] 桌面产物 → ${path.join(dir, name)}`);
}

function findNdk() {
  if (process.env.ANDROID_NDK_HOME && existsSync(process.env.ANDROID_NDK_HOME)) {
    return process.env.ANDROID_NDK_HOME;
  }
  const sdk = process.env.ANDROID_HOME || process.env.ANDROID_SDK_ROOT;
  if (!sdk) throw new Error('缺少 ANDROID_HOME/ANDROID_NDK_HOME');
  const ndkRoot = path.join(sdk, 'ndk');
  if (!existsSync(ndkRoot)) throw new Error(`未找到 NDK 目录 ${ndkRoot}`);
  const versions = readdirSync(ndkRoot)
    .map((name) => ({ name, full: path.join(ndkRoot, name) }))
    .filter((v) => statSync(v.full).isDirectory())
    .sort((a, b) => b.name.localeCompare(a.name, undefined, { numeric: true }));
  if (!versions.length) throw new Error(`NDK 目录为空 ${ndkRoot}`);
  return versions[0].full; // 最新 NDK（29.x）
}

const ABI_BY_TRIPLE = {
  'x86_64-linux-android': 'x86_64',
  'aarch64-linux-android': 'arm64-v8a',
  'armv7-linux-androideabi': 'armeabi-v7a',
};

function hostTag() {
  if (process.platform === 'win32') return 'windows-x86_64';
  if (process.platform === 'darwin') return 'darwin-x86_64';
  return 'linux-x86_64';
}

function buildAndroid() {
  const ndk = findNdk();
  const binDir = path.join(ndk, 'toolchains', 'llvm', 'prebuilt', hostTag(), 'bin');
  const exe = process.platform === 'win32' ? '.cmd' : '';
  const triples = explicitTriples.length ? explicitTriples : Object.keys(ABI_BY_TRIPLE);
  for (const triple of triples) {
    const abi = ABI_BY_TRIPLE[triple];
    if (!abi) throw new Error(`未知 Android triple: ${triple}`);
    const clang = path.join(binDir, `${triple}26-clang${exe}`);
    const clangxx = path.join(binDir, `${triple}26-clang++${exe}`);
    const ar = path.join(binDir, process.platform === 'win32' ? 'llvm-ar.exe' : 'llvm-ar');
    if (!existsSync(clang)) throw new Error(`未找到 NDK clang: ${clang}`);
    const envKey = triple.toUpperCase().replaceAll('-', '_');
    const env = {
      ...process.env,
      [`CARGO_TARGET_${envKey}_LINKER`]: clang,
      [`CC_${triple}`]: clang,
      [`CXX_${triple}`]: clangxx,
      [`AR_${triple}`]: ar,
    };
    run('cargo', ['build', '-p', 'orbit-cmp-ffi', '--target', triple], { env });
    const src = path.join(repoRoot, 'target', triple, 'debug', 'liborbit_cmp_ffi.so');
    if (!existsSync(src)) throw new Error(`未找到 Android 产物 ${src}`);
    const dir = path.join(outRoot, 'android', abi);
    mkdirSync(dir, { recursive: true });
    copyFileSync(src, path.join(dir, 'liborbit_cmp_ffi.so'));
    console.log(`[ffi] Android ${abi} 产物 → ${path.join(dir, 'liborbit_cmp_ffi.so')}`);
  }
}

if (doDesktop) buildDesktop();
if (doAndroid) buildAndroid();
console.log('FFI_BUILD_OK');
