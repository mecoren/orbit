# 18v GPUI 生产化：CI / 安装包 / 独立更新链

> 触发：2026-12-10 用户要求「全面优化 GPUI 至可完全替代 Tauri 的状态」。
>
> 范围裁决（用户未指定平台档位时按推荐档执行）：**Windows x64 全量替代**；Tauri 保留为
> 回退壳，不删除、不改 18o §2.3 的 Argus 壳布局裁决。
>
> **2026-12-11 续批**：macOS/Linux 运行时已从 stub 推进到代码接入——自启
> （LaunchAgent/XDG）、钥匙串（Keychain/Secret Service）、全局热键（global-hotkey，
> Linux X11）、托盘显示、AppImage/.app.tar.gz 更新安装，以及三平台构建/发布 job
> 与 `latest-gpui.json` 的 darwin/linux 键。仍以 CI（`gpui-shell-unix`）与真机复验为准。
>
> 并行会话正在跑 `docs/18u-gpui-p2-zero.md`（18t §2.2 的 P2 长尾）。本文件只做**不与 18u
> 重叠的生产化工作**：CI、版本同步、Windows 安装包、独立更新清单、可访问性与终验。
> 18u 的 P2 项不在本文件重复登记。

## 0. 完成判据

| # | 判据 | 验证方式 | 状态 |
| --- | --- | --- | --- |
| P1 | GPUI 进 CI | `ci.yml` 的 `gpui-shell`（Windows）与 `gpui-shell-unix`：check/fmt/clippy/pure_logic/ui_behavior，失败日志 artifact | ✅ 接线完成；unix 失败用例待 runner artifact（18ab §1/§8） |
| P2 | 版本同步含 GPUI | `pnpm bump:check` 六处清单 + 三个 lock 全等；release audit 覆盖 GPUI lock | ✅ `0a7760d`（`VERSION_SYNC_OK: 0.1.4`） |
| P3 | Windows 安装包 | `scripts/build-installer.ps1` + `installer/orbit-gpui.nsi`；默认侧装 / `-Replace` 替换 | ✅ `5bcd402` + `6b65918`（18ab 终版 14,160,637 B；18ac 复建 14,169,605 B） |
| P4 | 独立更新清单 | `latest-gpui.json` 由 `publish-gpui-manifest` 合成（三平台六键）；Tauri `latest.json` 不动 | ✅ 代码 `5bcd402`；待 tag/secret 实跑 |
| P5 | GPUI 更新入口 | `updater.rs` 默认 `latest-gpui.json`，构建期 `ORBIT_GPUI_UPDATE_MANIFEST` 可回退；检查与安装同源（18ac） | ✅ `5bcd402` + `0eee0e29`（纯逻辑测试 + rustfmt 通过） |
| P6 | 核心控件可访问性 | 菜单/窗口三键已补；列表/复选/图标钮/设置行待补 | 🟡 部分（18w `4fc21e84`/`ca434099` 补命令面板与设置数据行 Role/aria；复选框勾选态受上游 `aria_checked` 缺失限制） |
| P7 | 终验 | release / 63 截图 / geometry / 20k·50k / 安装包 smoke | ✅ 代码与构建全过；安装器运行时 smoke 与 CI runner 待外部环境（18ab §5） |

## 1. 基线（2026-12-10，HEAD `41e00e8`）

- 18t 已推 main：P0/P1 清零，`pure_logic` 81、62/62 截图、release 59,281,408 B。
- 18t §2.2 剩余 P2 由并行 18u 会话处理；本文件不重复。
- 工具链：gpui-kit `0.12.0` / vendor `gpui-pre 0.3.15` / Rust 1.100（2026-12-10 历史基线；2026-12-15 已升级 gpui-kit `1.0.0` + 官方 `gpui 0.3.0`，见 `docs/20` 与 `docs/18aj`）。
- NSIS：本机使用 Tauri 工具链自带 `%LOCALAPPDATA%\tauri\NSIS\makensis.exe`。

## 2. 差距与处置

| # | 差距 | 处置 | 状态 |
| --- | --- | --- | --- |
| C1 | GPUI 独立 workspace 不在 CI，编译/测试无人守 | 新增 Windows `gpui-shell` job（check/fmt/clippy/pure_logic + rust-cache） | ✅ `0a7760d` |
| C2 | `bump-version` 只同步五处清单/两个 lock，GPUI 版本与 lock 可漂移 | 加 `apps/desktop-gpui/Cargo.toml` 与 `apps/desktop-gpui/Cargo.lock`；release-consistency 补断言；release audit 加 GPUI lock | ✅ `0a7760d` |
| C3 | 没有 GPUI 安装包，无法交付/升级 | NSIS 脚本 + PowerShell 构建器；默认侧装、`-Replace` 覆盖 Tauri 主程序；`/UPDATE` 静默升级 | ✅ `5bcd402` |
| C4 | GPUI 更新器读 Tauri 的 `latest.json`，会装回 Tauri 包 | 独立 `latest-gpui.json` + `publish-gpui-manifest`；updater 默认 GPUI 通道 | ✅ `5bcd402`（待实跑） |
| C5 | 核心控件 Role/aria 覆盖薄 | 菜单项由 18u 接入；窗口三键已补 Role/aria；列表/复选/图标钮/设置行待补 | 🟡 部分（`96f2375`） |
| C6 | macOS/Linux 自启/热键/托盘/钥匙串/更新仍是 stub | 2026-12-11 续批接入：LaunchAgent/XDG、apple-native/secret-service、global-hotkey、AppImage/.app 更新；三平台 CI 与发布 job 已接线 | 🟡 代码完成，待 CI/真机验证 |
| C7 | 安装包运行时 smoke 在本机被宿主拦截 | 最小 NSIS 安装器同样 exit 2，判定为宿主限制而非脚本错误；CI smoke 已转硬门禁（`release.yml` 无 `continue-on-error`），本机结论仅作宿主限制记录 | 🟡 CI 复验 |
| C8 | 开源组件清单未覆盖 GPUI 依赖，关于页会静默缺项 | `oss-parity` 增加 GPUI Cargo.toml；补 9 个直接依赖条目 | ✅ `fe4c775` |
| C9 | Tauri 清单收尾会删全部 `*.sig`，与 GPUI 清单 job 竞态 | 清理循环显式保留 `Orbit-GPUI_*.sig` | ✅ `2817c91` |

## 3. 关键实现

### 3.1 CI `gpui-shell`

- Windows runner、Rust 1.100、`Swatinem/rust-cache`（`workspaces: apps/desktop-gpui`）。
- 步骤：`build_gpui.bat check --bins --examples` → `cargo fmt --check`
  → `build_gpui.bat clippy --lib -- -D warnings` → `test --test pure_logic`
  → `test --features ui-test --test ui_behavior`（无头交互）。失败时上传
  `pure-logic.log` / `ui-behavior.log` artifact（未登录也能拿到失败用例）。
- 几何/截图依赖交互桌面，留在本机脚本，不进 CI。

### 3.2 版本同步

- `scripts/bump-version.mjs`：`FILES` 加 GPUI `Cargo.toml`，`LOCKS` 加 GPUI `Cargo.lock`
  （`orbit-gpui` + `orbit-core`）。
- `release-consistency.test.ts`：新增 GPUI Cargo 版本与两个 lock 行的断言。
- `release.yml` audit：`cargo audit` 循环加 GPUI lock；版本步骤文案改六处/三个。

### 3.3 Windows 安装包

- `apps/desktop-gpui/installer/orbit-gpui.nsi`
  - 默认：产品名 `Orbit GPUI`，装到 `%LOCALAPPDATA%\Orbit GPUI`，保留 Tauri 并存；
  - `-Replace`：产品名 `Orbit`，装到 `%LOCALAPPDATA%\Orbit`，二进制命名 `orbit.exe`，覆盖 Tauri；
  - `/UPDATE`：静默覆盖安装，完成后重新拉起应用；不触碰用户数据目录。
  - 侧装包与 Tauri 共用同一用户数据目录；A/B 验收时不要同时运行两个壳（托盘/通知/写路径会重复），
    正式替换用 `-Replace`。
- `apps/desktop-gpui/scripts/build-installer.ps1`
  - 版本取 `apps/desktop-tauri/package.json`；自动查找 `makensis`（Tauri 工具链或 Program Files）；
  - 产出 `Orbit-GPUI_<ver>_x64-setup.exe` / `Orbit_<ver>_x64-setup.exe`。

### 3.4 独立更新通道

- `updater.rs`：`latest-gpui.json` 默认入口；`ORBIT_GPUI_UPDATE_MANIFEST=latest.json`
  可构建期回退到 Tauri 通道。
- `release.yml` 新增：
  - `gpui-windows`：release exe → NSIS → **硬门禁**安装 smoke → minisign → 上传
    `Orbit-GPUI_<ver>_x64-setup.exe` + `.sig`；
  - `gpui-macos` / `gpui-linux`：`.app.tar.gz` / `.AppImage` + `.sig`，与 Windows 同作业族
    （18ac 起三者都等 `desktop` 先建 Release，消除上传 404 竞态）；
  - `publish-gpui-manifest`：合成 `latest-gpui.json`（`windows-x86_64[-nsis]` /
    `darwin-aarch64[-app]` / `linux-x86_64[-appimage]` 三平台六键），不触碰 Tauri 的
    `latest.json`；`dry_run` 时三平台照常构建+安装冒烟，仅上传/清单收紧（18ac `0eee0e29`）。
- 正式切换更新入口前，先验证安装/升级/卸载三条路径；`-Replace` 包只在确认要覆盖 Tauri 时使用。

## 4. 提交记录

| 提交 | 内容 |
| --- | --- |
| `0a7760d` | CI `gpui-shell`、六处清单/三个 lock、release audit 与 release-consistency 护栏 |
| `5bcd402` | NSIS 安装包、构建脚本、独立 `latest-gpui.json`、updater 通道切换 |
| `37672e7` | 安装器仅 `/UPDATE` 时自动重启（`/S` smoke 不启动应用） |
| `fe4c775` | 开源组件清单纳入 GPUI 直接依赖 + `oss-parity` 覆盖 GPUI Cargo.toml |
| `2817c91` | 保留 GPUI `.sig`，避免 Tauri 清单收尾清理与 `latest-gpui.json` 竞态 |
| `ca7a29d` | 18v 计划/边界/证据文档与 README/CHANGELOG 索引 |
| `28a6d0c` / `4a49c3f` / `8a4593d` | 并行 18u 功能批：拼音序、表格导航、空态、日历快加、退出排程；详情删除/清日期/关联；备份时停/冲突徽标/筛选器删除 |
| `dadc6a1` | 并行 18u 性能批：单遍过滤、后台索引、派生缓存、切页释放 |
| `6b65918` | 安装包构建脚本支持 `-Exe` 绝对路径（跨 worktree/CI） |

## 5. 验收证据

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check`（HEAD `dadc6a1`，含 18u 功能+性能批） | **0**，17.21s |
| `fmt --check` / `clippy --lib -- -D warnings`（同上） | **0** / **0**，19.94s |
| `pure_logic`（同上） | **82 passed / 0 failed**（1.94s） |
| `build --release`（clean worktree，含 18u 两批 + U3-fix） | **0**；末版 exe 59,639,296 B（sha256 前 16 `a657e4ee4b3cc3c6`） |
| `node scripts/bump-version.mjs --check` | **VERSION_SYNC_OK: 0.1.4**（六处 + 三个 lock 全 ok） |
| `pnpm vitest run src/test/release-consistency.test.ts` | **9 passed** |
| `pnpm typecheck` | 通过 |
| `pnpm test`（桌面全量） | **77 files / 834 tests passed**（9.41s） |
| YAML 解析 | `ci.yml` / `release.yml` `YAML_OK` |
| `rustfmt --check apps/desktop-gpui/src/updater.rs` | `RUSTFMT_OK` |
| 几何基线 ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 截图全集 | **62 / 62 全过**（`docs/screenshots/gpui/2026-12-10-18u-final/`，本机 gitignore） |
| 20k 性能（3 样本，末版） | 首帧 **264ms**、WS **93.4MB**、p95 **1.47ms**、空闲 0s |
| 50k 性能（3 样本，末版） | 首帧 **263ms**、WS **119.6MB**、p95 **0.69ms**、空闲 0s |
| 同环境 A/B（18t exe 对照） | 18t：20k 424ms/94.5MB、50k 443ms/125.5MB；末版：20k 264ms/93.4MB、50k 263ms/119.6MB。首帧更快，WS 与 18t 同档（详见 `docs/18u` §6.4） |
| NSIS 构建 | `INSTALLER_OK`，**14,074,430 B**（59,639,296 B exe，23.5%）；`7z l` 确认 NSIS-3 Unicode 载荷含 `orbit-gpui.exe` + `uninstall.exe` |
| `node perf-metrics/oss-parity.mjs --gate` | **通过**：128 条清单 / 129 条直接依赖（GPUI 9 个新增已登记） |
| `node perf-metrics/audit-unbounded.mjs --gate` | **0 处 / 0 组**（无未登记的无界累加容器） |
| CI 等价检查（本地） | `cargo check --all-targets` / `fmt --check` / `clippy --lib -D warnings` / `test --test pure_logic` 全 0；GitHub `gpui-shell` job 待首次 runner 验证 |
| 安装器运行 smoke | 本机宿主 exit 2；最小 NSIS 安装器同样 exit 2，判定宿主限制；CI step 为硬门禁（无 `continue-on-error`） |

## 6. 边界与待办

- **跨平台状态（2026-12-12 校正）**：macOS/Linux 的 autostart/keychain/hotkey/tray/updater
  已接真实后端；`gpui-shell-unix`（ubuntu-22.04 + macos-latest）实际步骤为
  `cargo check --bins --examples` → `fmt --check` → `cargo test --test pure_logic`
  → `cargo test --features ui-test --test ui_behavior`（**不是** `--all-targets`）；
  release 增 `gpui-macos`/`gpui-linux` 打包 job。
  **Linux 已在 WSL（Ubuntu 24.04 / Rust 1.100）实跑 `cargo test --test pure_logic`：96/96 通过**；
  GitHub ubuntu-22.04 的 CI 红尚未定位（已加失败日志 artifact），macOS 待结果。
- **安装器实跑**：Windows install → `/UPDATE` → uninstall 已在 0.1.4 包上本机实跑通过；
  其余平台等 `gpui-macos`/`gpui-linux` 的首次 tag 构建。
- **发布链实跑**：`gpui-windows` / `publish-gpui-manifest` 需打 tag 且 secrets 就绪；首次建议
  `workflow_dispatch dry_run` 只构建不发布。
- **P6 可访问性**：菜单项（18u U1）与窗口三键（`96f2375`）已补；18w 补命令面板结果行
  与设置页五类数据行（冲突/模板/通知/本地与云端备份）的 Role/aria_label。GPUI 当前只暴露
  `role/aria_label/aria_selected/aria_expanded/aria_disabled`，没有 `aria_checked`，复选框
  勾选态无法完整进 AccessKit——与 Argus 同档，登记为上游 API 边界。
- **P7 终验**：18u 功能三批 + 性能批（`dadc6a1`）+ U3-fix（`14a26b6` / `fc09f82`）已并入；
  check/fmt/clippy/pure_logic、release **59,639,296 B**、几何 ×2、62/62 截图、
  20k **264ms / 93.4MB**、50k **263ms / 119.6MB**、安装包 **14,074,430 B** 均通过。
  剩余：安装器运行时 smoke 受宿主限制、GitHub `gpui-shell` 首次 runner 验证。
