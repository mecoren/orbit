# Orbit（循迹）

跨平台任务管理应用：待办（项目/任务/子任务/标签/提醒/评论）+ 云同步 + 全量备份。
业务逻辑全量下沉 Rust 核心，各端仅保留薄壳 UI 与桥接层。

> 本地优先 · 端到端加密 · 无账号 · 无遥测。许可证：[MIT](LICENSE)。隐私承诺见 [PRIVACY.md](PRIVACY.md)。

| 端 | 技术栈 | 位置 |
|---|---|---|
| 桌面 | Tauri 2 + React 19 + Vite | `apps/desktop-tauri`（Rust 壳：`apps/desktop-tauri/src-tauri`） |
| 移动（只读参考） | Flutter + flutter_rust_bridge 2.12 | `apps/mobile-flutter`（FRB 桥：`crates/orbit-flutter`；2026-12-21 起只读参考） |
| 移动（活跃） | Compose Multiplatform + Miuix UI（`cn.wait.orbit.cmp`） | `apps/mobile-cmp`（Android / 桌面 JVM / iOS 共享壳；发版见 `apps/mobile-cmp/docs/RELEASE.md`） |
| 核心 | Rust（SQLCipher / 云同步 / 备份 / 事件总线） | `crates/orbit-core` |

## 目录结构

```text
orbit/
├── crates/                  # 根 Cargo workspace 成员
│   ├── orbit-core/          # 业务核心（零 FFI 依赖）
│   └── orbit-flutter/ # FRB 薄壳，导出 API 给 Flutter
├── apps/
│   ├── desktop/             # Tauri 桌面端（src-tauri 为嵌套独立 workspace）
│   ├── mobile-flutter/      # Flutter 只读参考（不入任何 Cargo workspace）
│   └── mobile-cmp/          # 活跃 CMP 壳（Android/iOS/Desktop；独立版本同步与发布清单）
├── docs/
│   ├── NN_主题.md           # 编号文档（01 产品需求、02 技术架构…）
│   └── adr/                 # 架构决策记录
├── Cargo.toml               # 根 workspace：单点管控 crates/* 依赖版本
├── package.json             # 仅声明 packageManager，pnpm workspace 入口
└── pnpm-workspace.yaml
```

## 快速开始

前置依赖：Rust ≥ 1.96、Node 22、pnpm（由 corepack 按 `packageManager` 字段自动锁定）、Flutter stable、Tauri 2 CLI。

```bash
# 前端依赖安装（在仓库根执行，lockfile 在根）
pnpm install

# 桌面端开发 / 构建
pnpm --filter orbit dev        # Vite 开发服务器
pnpm --filter orbit tauri dev  # Tauri 完整桌面应用

# Rust 检查（仓库根覆盖 crates/*；desktop 壳需单独进入其目录）
cargo check --workspace --all-targets
cd apps/desktop-tauri/src-tauri && cargo check

# FRB codegen（移动端桥接产物一致性由 CI 门禁校验）
flutter_rust_bridge_codegen generate \
  --config-file crates/orbit-flutter/flutter_rust_bridge.yaml

# GPUI 桌面壳（独立 workspace；Windows 构建必须走 build_gpui.bat，
# 它负责 vcvars / Strawberry Perl / 项目内 TEMP 与 OpenSSL 复用）
cd apps/desktop-gpui
build_gpui.bat check
build_gpui.bat build --release
powershell -File scripts/build-installer.ps1   # NSIS 侧装包
node scripts/check-geometry.mjs                # 几何基线断言
```

## 安装与更新

- **安装包**：桌面 NSIS/MSI、DMG、deb/AppImage，Android APK——发布渠道
  为 GitHub Releases（打 tag 后归档）。
- **更新方式**：
  - 桌面：应用内 **设置 → 关于与更新 → 检查更新**（Tauri 壳读取本仓库
    Release 的 `latest.json`；GPUI 壳读取独立通道 `latest-gpui.json`，
    安装包同样经 minisign 验签。发现新版本后下载 → 校验签名 →
    安装 → 重启）。按本地优先口径**不自动轮询**，更新时机归用户掌控；
  - 移动端：APK 覆盖安装（同包名 `cn.wait.orbit` + **同一 release keystore 签名**，
    本地数据目录不受影响）。发布流水线用固定 keystore；本地 release 构建需先运行
    `pnpm keystore:android` 生成 `apps/mobile-flutter/android/key.properties`，否则 Gradle 直接失败；
  - 移动端 CMP 壳（`cn.wait.orbit.cmp`，Compose Multiplatform）：APK/AAB/MSI/DMG/DEB 随同一
    `v*` tag 由 `mobile-cmp-release.yml` 构建挂载，应用内更新读取 `latest-cmp.json` 并校验
    APK SHA-256；发起版清单/灰度/回滚与检查单见
    [apps/mobile-cmp/docs/RELEASE.md](apps/mobile-cmp/docs/RELEASE.md)；
  - 任何安装包均可从 Release 页手动下载，未签名平台以 `SHA256SUMS` / `SHA256SUMS.cmp-*` 校验。
- **版本与变更记录**：版本号语义化（semver），每版本变更见
  [CHANGELOG.md](CHANGELOG.md) 与应用内「关于 → 更新日志」（同源双写）。
  版本**唯一数据源**为 `apps/desktop-tauri/package.json#version`，其余清单
  （`tauri.conf.json`、三处 `Cargo.toml`（含 `apps/desktop-gpui`）、`pubspec.yaml`、
  三个 `Cargo.lock`）由 `pnpm bump X.Y.Z` 同步，禁止手改；`pnpm bump:check` 校验一致性。
- **签名与发布流程**：签名矩阵与证书清单见
  [docs/adr/0004-release-engineering.md](docs/adr/0004-release-engineering.md)；
  触发条件、流水线作业、密钥轮换与异常处置见
  [docs/08_发布与更新流程.md](docs/08_发布与更新流程.md)。

## 隐私

本地优先、端到端加密、零遥测零崩溃上报、无账号体系——完整承诺与
平台加密边界（Android 明文库降级）见 [PRIVACY.md](PRIVACY.md)。

## 工程约定

- **crate 命名**：`<产品>-<模块>` kebab-case，目录名与包名一致；
  lib 名用 snake_case（如包 `orbit-core` → lib `orbit_core`），依赖方代码统一以 lib 名 import
- **包管理器**：只允许 pnpm；lockfile 固定在仓库根，禁止 npm / yarn；
  版本由根 `package.json` 的 `packageManager` 字段单点锁定
- **Cargo workspace**：根 workspace 只管 `crates/*`，内部依赖版本一律
  `[workspace.dependencies]` 单点声明、成员以 `xxx.workspace = true` 引用；
  desktop 壳为嵌套独立 workspace；mobile 不入任何 workspace
- **测试位置**：Rust 单元测试写在对应 crate 内（`#[cfg(test)]`）、集成测试放
  `crates/orbit-core/tests/`；桌面前端测试与源码共置 `*.test.ts`；Playwright e2e
  在**仓库根 `e2e/`**（跑 mock IPC，不启动 Tauri 壳）；移动端在 `apps/mobile-flutter/test/`
- **文档**：`docs/NN_主题.md` 编号递增；架构决策写 `docs/adr/`；
  功能规格按 `prd/<功能>/{requirements,design}.md` 两件套存放
