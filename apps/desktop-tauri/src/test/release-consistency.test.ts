/**
 * 发版一致性护栏（流程见 docs/08_发布与更新流程.md）
 *
 * 守四件事：
 * 1. 版本号清单必须全部等于唯一数据源 `apps/desktop-tauri/package.json#version`
 *    —— 含三个 Cargo.lock 的本地包版本行（漏改会让 `cargo --locked` 直接失败）；
 * 2. 应用内更新日志头部条目 = 当前版本
 *    —— 数据源在 `crates/orbit-core/src/models/changelog/data.rs`（双端共用），
 *    只写 CHANGELOG.md 漏写它会让关于页永久缺失该版本（qraft 0.2.7 教训）；
 * 3. 仓库 `CHANGELOG.md` 存在当前版本的归档段（发版时两份日志同一次提交写完）；
 * 4. 更新日志头部日期为 YYYY-MM-DD，防手滑写成其它格式。
 *
 * 此处刻意不复用 scripts/bump-version.mjs 的实现：独立重读文件才能真正交叉验证脚本，
 * 复用同一份解析代码等于自证。Rust 数据文件用最小正则读取，不引 Rust 工具链。
 */
import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

const DESKTOP = path.resolve(import.meta.dirname, "../..");
const ROOT = path.resolve(DESKTOP, "../..");
const RUST_CHANGELOG = path.join(ROOT, "crates/orbit-core/src/models/changelog/data.rs");

const read = (abs: string) => readFileSync(abs, "utf8");

/** 取 Cargo.toml 指定段落内的 version（段落外是依赖版本，不能顺手匹配到） */
function cargoSectionVersion(text: string, section: string): string | null {
  let inSection = false;
  for (const line of text.split(/\r?\n/)) {
    if (line.startsWith("[")) inSection = line.trim() === section;
    else if (inSection) {
      const m = /^version\s*=\s*"([^"]+)"/.exec(line);
      if (m) return m[1];
    }
  }
  return null;
}

/** 取 Cargo.lock 内本地包的版本行 */
function lockVersion(text: string, pkg: string): string | null {
  const m = new RegExp(`\\[\\[package\\]\\]\\r?\\nname = "${pkg}"\\r?\\nversion = "([^"]+)"`).exec(text);
  return m ? m[1] : null;
}

/** 取 Rust 更新日志数据文件的首条 `vec![v("x.y.z","YYYY-MM-DD", …)` */
function rustChangelogHead(text: string): { version: string; date: string } | null {
  // rustfmt 会把单行 `vec![v(...)]` 展开成多行（2026-12-15 全量格式化后触发），
  // 解析必须容忍 `vec![` 与 `v(` 之间的换行/缩进，否则护栏会误报「日志缺失」。
  const m = /vec!\[\s*v\(\s*"([^"]+)",\s*"([^"]+)"/.exec(text);
  return m ? { version: m[1], date: m[2] } : null;
}

describe("发版一致性", () => {
  const sourceVersion = JSON.parse(read(path.join(DESKTOP, "package.json"))).version as string;

  it("数据源本身是合法 semver", () => {
    expect(sourceVersion).toMatch(/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/);
  });

  it("tauri.conf.json 与源一致（打包与 latest.json 取此值）", () => {
    const conf = JSON.parse(read(path.join(DESKTOP, "src-tauri/tauri.conf.json")));
    expect(conf.version).toBe(sourceVersion);
  });

  it("desktop 壳 Cargo.toml 与源一致（CARGO_PKG_VERSION → 应用内版本/更新检查）", () => {
    const version = cargoSectionVersion(read(path.join(DESKTOP, "src-tauri/Cargo.toml")), "[package]");
    expect(version).toBe(sourceVersion);
  });

  it("GPUI 壳 Cargo.toml 与源一致（CARGO_PKG_VERSION → 更新检查基准）", () => {
    const version = cargoSectionVersion(
      read(path.join(ROOT, "apps/desktop-gpui/Cargo.toml")),
      "[package]",
    );
    expect(version).toBe(sourceVersion);
  });

  it("Rune 壳 Cargo.toml 与源一致（CARGO_PKG_VERSION → 关于页/latest-rune.json 比较基准）", () => {
    const version = cargoSectionVersion(
      read(path.join(ROOT, "apps/desktop-rune/Cargo.toml")),
      "[package]",
    );
    expect(version).toBe(sourceVersion);
  });

  it("NSH 壳 nsh.json 与源一致（version/build → latest-nsh.json 比较基准）", () => {
    const manifest = JSON.parse(read(path.join(ROOT, "apps/desktop-nsh/nsh.json")));
    expect(manifest.version).toBe(sourceVersion);
    expect(Number(manifest.build)).toBeGreaterThan(0);
  });

  it("根 Cargo.toml workspace.package 与源一致（orbit-core / orbit-flutter）", () => {
    const version = cargoSectionVersion(read(path.join(ROOT, "Cargo.toml")), "[workspace.package]");
    expect(version).toBe(sourceVersion);
  });

  it("移动端 pubspec.yaml 与源一致（+build 号每次发版自增）", () => {
    const m = /^version:\s*(\d+\.\d+\.\d+)\+(\d+)\s*$/m.exec(
      read(path.join(ROOT, "apps/mobile-flutter/pubspec.yaml")),
    );
    expect(m, "pubspec.yaml 应形如 version: x.y.z+build").not.toBeNull();
    expect(m?.[1]).toBe(sourceVersion);
    expect(Number(m?.[2])).toBeGreaterThan(0);
  });

  it("四个 Cargo.lock 的本地包版本行与源一致", () => {
    expect(lockVersion(read(path.join(ROOT, "Cargo.lock")), "orbit-core")).toBe(sourceVersion);
    expect(lockVersion(read(path.join(ROOT, "Cargo.lock")), "orbit-flutter")).toBe(sourceVersion);
    expect(lockVersion(read(path.join(ROOT, "Cargo.lock")), "orbit-cmp-ffi")).toBe(
      sourceVersion,
    );
    expect(lockVersion(read(path.join(DESKTOP, "src-tauri/Cargo.lock")), "orbit")).toBe(
      sourceVersion,
    );
    // 桌面壳 lock 还记录 path 依赖 orbit-core（0.1.3 曾漏同步，bump:check 已纳入）
    expect(lockVersion(read(path.join(DESKTOP, "src-tauri/Cargo.lock")), "orbit-core")).toBe(
      sourceVersion,
    );
    // GPUI 独立 workspace：lock 同时记录 orbit-gpui 与 path 依赖 orbit-core
    expect(lockVersion(read(path.join(ROOT, "apps/desktop-gpui/Cargo.lock")), "orbit-gpui")).toBe(
      sourceVersion,
    );
    expect(lockVersion(read(path.join(ROOT, "apps/desktop-gpui/Cargo.lock")), "orbit-core")).toBe(
      sourceVersion,
    );
    // Rune 独立 workspace：lock 同样记录轨道包与 path 依赖 orbit-core
    expect(lockVersion(read(path.join(ROOT, "apps/desktop-rune/Cargo.lock")), "orbit-rune")).toBe(
      sourceVersion,
    );
    expect(lockVersion(read(path.join(ROOT, "apps/desktop-rune/Cargo.lock")), "orbit-core")).toBe(
      sourceVersion,
    );
  });

  it("CMP 壳版本清单与构建号与源一致（Android/桌面/BuildInfo/关于日志首条）", () => {
    const pubspec = read(path.join(ROOT, "apps/mobile-flutter/pubspec.yaml"));
    const build = /^version:\s*\d+\.\d+\.\d+\+(\d+)\s*$/m.exec(pubspec)?.[1];
    expect(build, "pubspec.yaml 应形如 version: x.y.z+build").toBeTruthy();

    const cmpAndroid = read(path.join(ROOT, "apps/mobile-cmp/androidApp/build.gradle.kts"));
    expect(/versionName\s*=\s*"([^"]+)"/.exec(cmpAndroid)?.[1]).toBe(sourceVersion);
    expect(/versionCode\s*=\s*(\d+)/.exec(cmpAndroid)?.[1]).toBe(build);

    const cmpDesktop = read(path.join(ROOT, "apps/mobile-cmp/desktopApp/build.gradle.kts"));
    expect(/packageVersion\s*=\s*"([^"]+)"/.exec(cmpDesktop)?.[1]).toBe(sourceVersion);

    const buildInfo = read(
      path.join(ROOT, "apps/mobile-cmp/composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/BuildInfo.kt"),
    );
    expect(buildInfo).toContain(`const val VERSION = "${sourceVersion}"`);
    expect(buildInfo).toContain(`const val VERSION_CODE = ${build}`);

    const about = read(
      path.join(ROOT, "apps/mobile-cmp/composeApp/src/commonMain/kotlin/cn/wait/orbit/cmp/data/AboutContent.kt"),
    );
    const firstAbout = /ChangelogEntry\(\s*version = "([^"]+)"/.exec(about)?.[1];
    expect(firstAbout, "CMP 关于页日志首条应解析出版本号").toBe(sourceVersion);
  });

  it("应用内更新日志头部条目 = 当前版本（Rust 数据源，发版时两处日志同一次提交写完）", () => {
    const head = rustChangelogHead(read(RUST_CHANGELOG));
    expect(head, "应能在 data.rs 中解析出首条 vec![v(...)]").not.toBeNull();
    expect(head?.version).toBe(sourceVersion);
    expect(head?.date).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  });

  it("仓库 CHANGELOG.md 存在当前版本的归档段（about 日志与仓库记录不漂移）", () => {
    expect(read(path.join(ROOT, "CHANGELOG.md"))).toContain(`## [${sourceVersion}]`);
  });
});
