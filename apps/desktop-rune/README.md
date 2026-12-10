# Orbit · Rune 桌面壳

用 [Rune](https://github.com/anomalyco/rune) + Rune Kit 实现的 Orbit 桌面端。
布局/信息架构取本仓 Tauri 版，组件几何/材质/动效/性能架构以 GPUI 壳（Argus 基线）
为 1:1 参照；业务直连 `crates/orbit-core`，与 Tauri/GPUI 壳共用同一 SQLCipher 库、
主密码元数据、备份与云同步目录。

计划与验收口径：[`docs/19_rune-desktop-plan.md`](../../docs/19_rune-desktop-plan.md)。

## 构建 / 运行

```bash
cd apps/desktop-rune
cargo run                 # 开发运行（1280×832，Mica）；需能访问 GitHub 拉 Rune git 依赖
cargo --config .cargo/local.toml run  # 离线：把 Rune 补丁到本机 checkout
ORBIT_OPAQUE_WINDOW=1 cargo run   # 不透明窗（截图/自动化）
cargo test                # 无头 Runtime 用例
cargo clippy --all-targets -- -D warnings
cargo build --release --features tooling  # release 含 --snap/--tree/--script 无头工具
```

Rune 固定 `dev` rev（见 `Cargo.toml` 与 docs/19 §5）；Rust 工具链 1.99.1（本目录
`rust-toolchain.toml`）。数据目录与 Tauri 版同标识：release `cn.wait.orbit`，
debug `cn.wait.orbit.dev`，可用 `ORBIT_DATA_DIR=<绝对路径>` 覆盖。

> 仓库里的 `Cargo.lock` 由本地 path patch 验证生成；带 git 依赖的首次
> `cargo build` 会按 `Cargo.toml` 的 rev 自动重写 lock（不要用 `--locked`）。

本地离线开发：复制下面的补丁配置到 `.cargo/local.toml`（已 gitignore），
把 git 依赖指到本机 Rune checkout，然后所有 cargo 命令加
`--config .cargo/local.toml`：

```toml
[patch."https://github.com/anomalyco/rune"]
rune = { path = "<rune>/crates/rune" }
rune-kit = { path = "<rune>/crates/rune-kit" }

[patch.crates-io]
winit = { path = "<rune>/vendor/winit" }
sctk-adwaita = { path = "<rune>/vendor/sctk-adwaita" }
parley_engine = { path = "<rune>/vendor/parley_engine" }
wgpu-hal = { path = "<rune>/vendor/wgpu-hal" }
naga = { path = "<rune>/vendor/naga" }
```

截图/夹具：
```bash
cargo run --example seed_demo -- --dir <data-dir> --count 40 --reset
ORBIT_DATA_DIR=<data-dir> cargo run -- --snap out.png --size 1280x832 --settle --script script.json
# script: {"events":[{"t":0.2,"type":"tap","key":"view-board"}]}
```

### 本机构建注意（Windows，非代码问题）

1. **`%TEMP%` 对 cargo 子进程拒写**时，MSVC `lib.exe` 会报
   `LNK1104: 无法打开文件 ...\Temp\lnk{...}.tmp`。把 `TEMP`/`TMP` 指到仓库内目录：
   ```powershell
   $env:TEMP="$PWD\..\..\target\tmp"; $env:TMP=$env:TEMP
   ```
2. **OpenSSL**：`orbit-core` 经 `libsqlite3-sys/bundled-sqlcipher-vendored-openssl`
   编译 SQLCipher。本机若已有同项目构建产物，可复用其 OpenSSL：
   ```powershell
   $env:OPENSSL_DIR="<repo>\target\debug\build\openssl-sys-<hash>\out\openssl-build\install"
   $env:OPENSSL_NO_VENDOR="1"; $env:OPENSSL_STATIC="1"
   ```
   没有现成产物时让 `openssl-src` 自建（需要可用的 Perl/nasm）。
3. `vendor/cc` 是 cc-rs 的最小构建补丁：长路径下追加静态库时把归档名以相对路径
   交给 `lib.exe`（见 `vendor/cc/src/lib.rs` 的 Orbit patch 注释）；不改变业务语义。

## 目录

```text
src/main.rs      窗口装配（1280×832 / min 900×600 / Titlebar 48 / Mica）
src/app.rs       根视图：标题栏 + 侧栏 + 页面区 + 状态栏
src/theme.rs     Palette（亮/暗，Argus 令牌）+ 字体/文本样式
src/state.rs     主题档 / 页面 / 快捷视图等 UI 状态
src/service.rs   orbit-core 数据服务（tokio runtime + Msg/poll）
src/settings.rs  rune_settings.json（设备 ID/主题等壳层偏好）
src/ui/          设计 token / lucide 图标 / 原语 / 壳层控件
src/views/       列表 / 表格 / 看板 / 日历 / 详情 / 设置 / 统计 / 搜索
```
