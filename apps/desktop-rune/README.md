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

## 功能面（R3，2026-12-11）

- **壳层**：1280×832 / min 900×600、48 标题栏（品牌/搜索/动作/窗控）、184 侧栏
  （rail 48）、32 动作行、31 状态栏；亮/暗 Palette 与 GPUI/Argus 同源。
- **任务**：列表/看板（项目·标签·优先级·截止·状态五维 + 跨列拖拽）/日历（月·周·议程·年，
  农历/节气/节假日）/表格（排序 + 列宽拖拽 + 四列显隐）/矩阵；新建、快速添加、详情编辑、
  勾选、收藏、我的一天、删除撤销、多选批量、右键菜单、列表拖拽排序。
- **筛选与标签**：保存筛选器 14 键编辑（状态/优先级/截止范围/收藏/项目/标签/日期区间/
  存在条件）与侧栏一键应用；标签管理弹层（新建/改名/改色/删除）。
- **详情**：标签勾选与新建、子任务、评论、提醒、附件（文件选择/拖入/打开/移除）、
  项目/日期/重复规则、活动流。
- **搜索**：全局搜索（任务/项目/评论分组、键盘上下/回车）；命令面板 25 条动作。
- **设置**：外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于
  13 分区；WebDAV/S3 配置与连接测试、同步密钥、手动同步、同步历史；本地/云端备份
  列表与恢复预览、自动备份 6 档调度；冲突恢复/忽略/清空；模板结构化编辑器；
  明文 JSON/CSV、ICS、数据库维护、主密码设置/修改/清除。
- **系统集成**：托盘（显示/退出）、单实例、原生文件对话框、20 秒提醒轮询 + 应用内
  toast、`Alt+Shift+O` 全局快速添加、`notify-rust` 系统通知（完成/推迟/点击打开）；
  自动更新签名链仍由 Tauri 壳承担（docs/19 §6 D2）。

## 功能面（R4 增量，2026-12-11）

- **数据真源**：订阅 core db-change（250ms 合并 + 显式 reload 去重）；自动同步（间隔/
  失败退避/启动先拉后推）与 60s 管家（节假日/回收站 TTL/日志 TTL/每日摘要系统通知）；
  同步密码经 Windows Credential Manager 静默恢复；提醒轮询不再截断；自动备份本地失败
  不再误判成功。
- **壳层/原语**：右键与文本菜单改应用内浮层（Argus 卡面/30 行高/描边/无投影），
  「模板」「更多」接真实菜单；21 处滚动视口 4px 拇指滚动条；单键键帽；tooltip 上方
  弹出；页面 24px 上滑 250ms；右下角 4 条轻提示栈；弹层 modal_trap；标题栏搜索聚焦/
  清空/30% 夹 280–480；侧栏 5px 拖拽并持久化；X 收托盘 + 窗口尺寸恢复；Ctrl+P/K/Z。
- **内容面**：完整新建抽屉（日期/优先级/项目/标签/重复/子任务）；项目树/折叠/归档/
  项目编辑器（含父项目与删除确认）/后代作用域；列表键盘导航；详情状态/开始/时长/
  进度；看板卡片勾选收藏与已完成列；日历芯片拖拽改期；项目回顾中心。
- **登记未做**：docs/19 §14.3（CSV/ICS 导入 UI、周回顾向导/规划今天/分诊、时间轴、
  统计改 core 聚合、AUMID、图标动效/环形 spinner、菜单进出动画等）。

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
src/service.rs   orbit-core 数据服务（快照/CRUD/同步/备份/提醒轮询）
src/settings.rs  rune_settings.json（设备 ID/主题/日历等壳层偏好）
src/ui/          设计 token / lucide 图标 / 原语 / 壳层控件
src/views/       列表 / 表格 / 看板 / 日历 / 详情 / 设置 / 统计 / 回收站
```
