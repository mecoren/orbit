# 18ab GPUI 全面替代：8 条判据落地审计

> 触发：2026-12-12 用户给出「可以宣布真正对齐的 8 条完成判据」，要求盘点哪些可以做完并全部做完。
>
> 与前序关系：18a–18aa 已逐批关闭信息架构、功能面、原语、性能与生产化；18aa §7 只剩 R4/R5
> 两项宿主边界。本文件**不重复**前序台账，只逐条回答这 8 条判据：本机能做到哪一步、
> 做了什么、证据在哪、哪一步必须由宿主环境完成。

## 0. 结论速览

| # | 判据 | 本机结论 | 依据 |
| --- | --- | --- | --- |
| 1 | gpui-shell / gpui-shell-unix CI 全绿，日志可查 | ❌ **未达成（CI 现状红）** | 公开 Actions 页可查（无需登录）：`ci#224`（main `5c3c949`）整体 failed；Windows `gpui-shell` 未报错，`gpui-shell-unix (ubuntu-22.04)` 的「纯逻辑测试」步骤 exit 101；job 详情日志需登录。本机 Windows `pure_logic` **96/96**、WSL Ubuntu 同代码 **96/96**（含 `TZ=UTC`），无法据此宣布 CI 绿，需推送重跑。 |
| 2 | 三平台安装/升级/卸载真机通过，数据保留 | 🟡 **产物可建，运行时安装被本机宿主拦截** | Windows NSIS 安装包可复建（终版 v0.1.4 14,160,637 B；模拟旧版 v0.1.3 14,164,465 B）；`/S` 静默安装在当前宿主挂起 >120s、未生成安装目录，与 18v/18w 同源（SmartScreen/降权会话拦截）。macOS/Linux 无宿主，见 §8 R4。 |
| 3 | 真实签名 Release 完成 vN-1→vN 应用内升级 | ❌ **宿主边界** | 本机无 updater 私钥、无已发布签名 `latest-gpui.json`；清单解析、公钥解析、版本比较、失败路径有单测，但「真实签名 Release」不可伪造（§8 R5）。 |
| 4 | 100k 数据集无截断，搜索/排序/筛选/统计正确，内存有界 | ✅ **已完成** | 原代码 50k 硬截断已解除；100k 种子 + `verify_snapshot` 验证（§3）；100k WS/首帧见 §3.3。 |
| 5 | 隐藏 5 分钟 WS 降到目标值，唤起 ≤1s，提醒/同步不中断 | 🟡 **本机可测部分全绿，绝对值口径需裁决** | 5 分钟隐藏 WS **92.2→91.8MB 持平**（无泄漏），唤起可见中位 **46ms**，调度 tick 6 次 / 提醒轮询 16 次（§4）；但 GPUI 无 WebView 可回收，绝对值达不到 Tauri「隐藏 5 分钟销毁 WebView 后 40–53MB」的档位。 |
| 6 | NVDA/VoiceOver/Orca 读出复选框勾选态，纯键盘主路径通过 | 🟡 **Windows UIA 已验证；其余宿主边界** | Windows UIA 读到 20 个复选框（10 Off / 10 On，名称正确；探针切换过一条，前后计数会变）；NVDA 在 Windows 上读同一 UIA 树。VoiceOver/Orca 需 macOS/Linux。纯键盘主路径由 `ui_behavior` 无头用例覆盖 Enter/Space→on_click。 |
| 7 | 三平台 IME 组合输入/候选框实测；三平台截图/几何/性能基线 | 🟡 **仅 Windows 可做** | Windows 中文输入法实测 `nihao`+空格提交为「你好」（§6）；63 场景截图（18aa 已采）/几何 ×2/20k·50k 性能为 Windows 基线；macOS/Linux 无宿主。 |
| 8 | 与 Tauri 的同口径 A/B 报告公开；上游升级/补丁维护策略成文 | ✅ **已完成** | A/B 见 §7（同 20k 数据集、同脚本、进程树口径）；维护策略见 [`20_gpui上游维护与升级策略.md`](20_gpui上游维护与升级策略.md)；文档随仓库公开。 |

## 1. 本机可做与不可做

| 类别 | 项 | 原因 |
| --- | --- | --- |
| 本机可完成 | 100k 上限与正确性、隐藏/唤醒、Windows UIA、Windows IME、Windows 安装链、A/B、策略文档 | 有源码、release 构建、Win32/UIA 工具链与本地数据目录 |
| 需 CI/远端 | CI 全绿与日志详情 | 需推送触发 runner；本会话无 `gh` 登录，且推送属公开动作 |
| 需 macOS/Linux 宿主 | 三平台安装/IME/截图/读屏 | 本机只有 Windows |
| 需发布密钥 | 真实签名 Release 跨版本升级 | 无私钥；伪造签名等于不验签，不能算通过 |

## 2. 本批代码改动

| 文件 | 改动 |
| --- | --- |
| `crates/orbit-core/src/api/dev_seed_api.rs` | `MAX_TASKS` 50k → **100k**（终态压测档） |
| `crates/orbit-core/src/db/repository/generic_repo.rs` | 新增 `list_with_description(..., include_description)`；默认 `list` 仍裁剪 description（Tauri 分页 IPC 体积不变） |
| `crates/orbit-core/src/api/business_api.rs` | 新增 `list_todo_tasks_with_description`（首屏快照专用） |
| `apps/desktop-gpui/src/service.rs` | 快照上限 50k → **100k**；改用带描述通道（**修复内存搜索搜不到任务描述**） |
| `apps/desktop-gpui/src/app/todo_page.rs` | 截断提示文案改用 `SNAPSHOT_TASK_LIMIT` |
| `apps/desktop-gpui/src/app/task_row.rs` / `views/table.rs` | 勾选框补 `Role::CheckBox` + `aria_toggled` + 任务名（UIA/NVDA 可读勾选态） |
| `apps/desktop-gpui/src/scheduler.rs` / `reminder.rs` | 每 tick / 每轮询一条 debug 心跳（隐藏期探针取证用） |
| `apps/desktop-gpui/build_gpui.bat` | 复用新版 cargo 的 `openssl-sys/<hash>` 构建目录（避免 release 重编 OpenSSL 白等约 20 分钟） |
| `apps/desktop-gpui/examples/seed.rs` | 100k 上限；自动创建数据目录 |
| `apps/desktop-gpui/examples/verify_snapshot.rs` | 新增 100k 快照验证探针（无截断/搜索/筛选/排序/统计） |
| `apps/desktop-gpui/scripts/hidden-probe.ps1` | 新增隐藏 5 分钟 WS/唤醒/心跳探针 |
| `apps/desktop-gpui/scripts/uia-probe.ps1` | 新增 Windows UIA 复选框状态探针 |
| `apps/desktop-gpui/scripts/ime-probe.ps1` | 新增 Windows IME 组合输入探针 |
| `apps/desktop-gpui/scripts/ab-probe.ps1` | 新增 Tauri/GPUI 同口径 A/B 探针（进程树 WS、首帧、空闲 CPU） |

## 3. 判据 4：100k 无截断与正确性

### 3.1 原缺口

- `service.rs` 首屏 `page_size = 50_001`，超过 50k 直接 `truncate(50_000)`；
  `dev_seed_api::MAX_TASKS` 也是 50k。100k 数据会静默只显示前 50k（虽然后来补了提示条，
  但判据要求「无截断」）。
- 进一步验证发现：首屏快照走列裁剪通道，`description` 被置为 `NULL`，
  GPUI 内存搜索只能搜标题、搜不到描述（`logic.rs` 谓词本身支持描述）。
  这是 100k 验证抓出来的真实功能缺口，已按 §2 修复。

### 3.2 数据集与验证

- 生成：`seed.exe target/tmp/gpui100k 100000` → `seed ok: tasks=100000 subtasks=48002
  reminders=3381 comments=4262`，库 **98MB**（本机耗时约 39 分钟，单事务 + FTS/拼音索引触发）。
- 验证：`verify_snapshot.exe target/tmp/gpui100k 100000` 断言：
  - `tasks_truncated == false`，装载 **98,001** 条存活行（100k 中 2% 为回收站墓碑）；
  - 描述关键词 `QP9999）`（带全角右括号，避免前缀命中 `QP99990…`）唯一命中；
  - 全量关键词 `【示例】` 命中 98,001 条（过滤不丢行）；
  - 完成/未完成视图计数与快照、core `stats_api::aggregate`（overview）三方一致（28,001 / 70,000）；
  - 六档排序（due/start/priority/title/created/manual）行数不变、可重复，priority 降序单调。
- 状态：**✅ 通过**（复采输出见 §9）。

### 3.3 内存与首帧

`perf-probe.ps1` 100k 三样本（同二进制，`ORBIT_FRAME_TRACE=1`，滚动 80 格）：

| run | startup ms | first_frame ms | ws_mb | ws_late_mb | private_late_mb | 空闲 CPU s/5s |
| --- | --- | --- | --- | --- | --- | --- |
| 1（冷） | 3606 | 996 | 119.5 | 139.3 | 156.6 | 0 |
| 2 | **448** | **372** | 159.3 | 159.1 | 178.4 | 0 |
| 3 | 918 | 936 | 161.7 | 155.0 | 174.6 | 0.016 |

- 稳态 WS **155.0–161.7MB**，三样本无单调上浮（冷首跑 119.5 是快照/缓存未热的中途值）；
  100k 比 50k 的 119–121MB 高约 35–40MB，与数据量线性同档，判据「内存有界」成立。
- 100k 没有既定的首帧阈值；温暖样本 448ms/372ms，冷首跑 3.6s 受 Defender/并行构建影响。
  若后续要把 100k 首帧纳入门禁，建议阈值 ≤1s（温暖档），不要沿用 50k 的 400ms。

## 4. 判据 5：隐藏 5 分钟与唤起

- 探针：`scripts/hidden-probe.ps1`，20k 数据集；本机会话的 `Shell_NotifyIcon` 被拒
  （托盘不可用），故隐藏用 `SW_HIDE` 直接模拟「窗口不可见」，不依赖关窗到托盘。
- 结果（`target/hidden-5m.log`）：
  - 可见 WS **92.2MB** → 隐藏 10 个样本 **91.8MB ×9 / 92.2MB**，5 分钟无上浮；
  - 隐藏期 CPU **0.328s / 5min**，`[scheduler] tick` **6** 次、`[reminder] poll` **16** 次
    （60s / 20s 周期与源码一致，后台提醒/同步调度未停）；
  - 唤起 `SW_RESTORE` 后主窗可见 **26 / 46 / 47ms**，中位 **46ms**（≤1s）；
  - 前台归属 `false`：本会话是无交互桌面的降权 shell，`SetForegroundWindow` 被系统拒绝；
    窗口已可见且 z 序前置，前台归属需交互桌面复验。
- 口径边界：Tauri 的「隐藏 5 分钟」会把 WebView 整树销毁，宿主回落到 40–53MB；
  GPUI 是原生渲染，没有可销毁的 WebView。92MB 的绝对值若与 Tauri 隐藏档位比较则
  **不达标**；若目标是「不泄漏 + 快速唤醒 + 后台不中断」，本机数据全绿。

## 5. 判据 2：Windows 安装/升级/卸载与数据保留

- 构建：`build-installer.ps1 -Version 0.1.3` → `Orbit-GPUI_0.1.3_x64-setup.exe` **14,164,465 B**；
  终版 `build-installer.ps1` → `Orbit-GPUI_0.1.4_x64-setup.exe` **14,160,637 B**
  （源 exe 60,184,122 B，压缩率 23.5%；exe sha256 前 16 `786459b8b224312e`）。脚本、
  NSIS 模板、安装目录（`%LOCALAPPDATA%\Orbit GPUI`）与 `/UPDATE` 语义未变。
- 运行时安装：`Start-Process ... -ArgumentList '/S'` 在当前宿主超过 120s 未退出，
  未生成 `%LOCALAPPDATA%\Orbit GPUI`；与 18v「exit 2」、18w「>180s 人工终止」同源，
  判定为宿主（SmartScreen/降权会话）拦截，不是安装脚本错误。
- 因此 **升级/卸载/数据保留三跳无法在本机执行**。安装器脚本只 `Delete $INSTDIR` 与
  卸载注册表键，不触碰数据目录（`installer/orbit-gpui.nsi:99-105`），数据保留语义
  在源码层可审计；真机执行需交互桌面。
- 复验：在普通桌面双击安装包 → 运行 → 建一条数据 → 装新版（或 `/UPDATE`）→
  核对数据仍在 → 卸载 → 核对数据目录仍在。

## 6. 判据 6/7：可访问性与 Windows IME

### 6.1 Windows UIA（NVDA 同源）

- `uia-probe.ps1`（1,200 条数据 + `hide_done=false`）：
  `checkboxes=20 off=10 on=10`（探针会切一条，前后计数会变），名称如
  `【示例】整理季度报告 #0000`，状态 `On/Off` 正确；即 AccessKit 树已暴露
  `ControlType.CheckBox` + `TogglePattern`。
- `TogglePattern.Toggle()` 返回后未能观测到状态翻转（`toggle_action=false`）；
  勾选框本身不可 `SetFocus`（列表焦点在行/列表层），纯键盘 Space 路径由
  `ui_behavior` 的 Enter/Space→on_click 用例覆盖，未在本探针里伪造通过。
- NVDA 未安装（本机 `Program Files` 无 NVDA），但其 Windows 读屏协议就是 UIA；
  上述读数是 NVDA 可读性的直接证据。VoiceOver/Orca 需 macOS/Linux，见 §8。

### 6.2 Windows IME

- `ime-probe.ps1`：UIA 找到搜索输入框（`ControlType.Edit`，3 个候选中聚焦第一个），
  切中文输入法后键入 `nihao` + 空格，`ValuePattern` 读到 **「你好」**；
  组合输入 → 候选提交链路在 GPUI Windows 后端生效。
- 三平台 IME 组合框/候选框需 macOS/Linux 真机，见 §8。

## 7. 判据 8：Tauri vs GPUI 同口径 A/B

- 同一 20k 数据集、同一 `ab-probe.ps1`、同一台机器、进程树 WS（Tauri 含 WebView2 子进程）、
  启动到主窗可见墙钟、窗口出现后 6s/12s 采样、5s 空闲 CPU。
- Tauri（release，`data_dir_override` 指向同一库，干净整树终止）：
  首帧 **2,464 / 1,309ms**（第三轮受遗留 EBWebView 锁影响未出窗），稳态 WS
  **465.5–472.5MB**、private **337.8–346.6MB**、7 进程、空闲 CPU 0.18–0.26s/5s。
- GPUI（release，同库）：首帧 **342 / 313 / 266ms**，稳态 WS **94.2–94.4MB**、
  private **95.9–96.1MB**、1 进程、空闲 CPU 0–0.01s/5s。
- 结论：同数据同脚本下，GPUI 首帧约为 Tauri 的 **1/4–1/8**，WS 约为 **1/5**，进程数 1 vs 7；
  Tauri 的 WebView2 子进程树是主要差距来源。A/B 只覆盖性能/资源，不替代三平台功能验收。

## 8. 宿主边界与复验清单

| # | 项 | 为什么不能在本机完成 | 复验方式 |
| --- | --- | --- | --- |
| R4 | macOS/Linux 安装、升级、卸载、IME、读屏、CI unix job | 本机只有 Windows；无交互式 mac/linux 宿主 | 用 `gpui-shell-unix` 与三平台安装包在真机跑；截图/几何脚本已有 Windows 版，unix 需补同类脚本 |
| R5 | 真实签名 Release 跨版本升级 | 无私钥、无已发布 `latest-gpui.json` | 发版流水线签名后，用 vN-1 安装包 → 应用内检查 → 下载验签 → NSIS `/UPDATE` → 数据保留 |
| CI | `gpui-shell-unix` 绿色 | 本会话无推送授权/`gh` 登录；公开页只能看到 exit 101，日志详情需登录 | 推送后看 job 日志；本机 WSL 已复现 96/96 绿，若仍红按 runner 环境差异排查 |
| 托盘 | 关窗到托盘的隐藏路径 | 本机会话拒 `Shell_NotifyIcon`（access denied） | 交互桌面启动安装版，点关闭验证托盘驻留与唤起 |
| 前台 | 唤起后前台归属 | 降权 shell 下 `SetForegroundWindow` 被拒 | 交互桌面点托盘/热键验证 |

## 9. 终验证据（本会话）

### 9.1 隐藏/唤醒（5 分钟，20k）

```text
visible_ws_mb=92.2 hidden_ws_samples=[91.8×9, 92.2] cpu_hidden_s=0.328
scheduler_ticks=6 reminder_polls=16 wake_visible_ms=[26,46,47] wake_median_ms=46
```

### 9.2 Windows UIA / IME

```text
UIA_RESULT checkboxes=20 off=10 on=10 toggle_action=False keyboard_note=focus-not-focusable
IME_RESULT edits=3 attempts=[nihao ] | [你好]
```

### 9.3 Tauri A/B（20k，同脚本，进程树）

```text
orbit.exe run0 startup=2464ms ws=465.5MB private=346.6MB procs=7 idle_cpu=0.26s/5s
orbit.exe run1 startup=1309ms ws=466.0MB private=337.8MB procs=7 idle_cpu=0.18s/5s
```

### 9.5 静态检查与单测

```text
build_gpui.bat test --test pure_logic        : 96 passed / 0 failed（Windows，1.18s）
WSL Ubuntu cargo test --test pure_logic      : 96 passed / 0 failed（TZ=UTC）
cargo test -p orbit-core --lib generic_repo  : 39 passed / 0 failed（含新增 description 通道用例）
cargo fmt --check（GPUI 目录）                : 0
cargo clippy -p orbit-core --lib -D warnings : 0（1m00s）
build_gpui.bat clippy --lib -- -D warnings   : 0（11.75s）
```


```text
VERIFY_SNAPSHOT_OK total=100000 active=98001 done=28001 undone=70000 search=1 all_keyword=98001

100k perf: 3606/996ms 119.5→139.3MB | 448/372ms 159.3→159.1MB | 918/936ms 161.7→155.0MB

GPUI A/B 20k: 342ms/94.2MB | 313ms/94.2MB | 266ms/94.4MB（1 proc, idle 0–0.01s/5s）
Tauri A/B 20k: 2464ms/465.5MB | 1309ms/466.0MB（7 procs, idle 0.18–0.26s/5s）

geometry ×2: OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184
             details=348 row=30 group_header=30 table_header=34
```

安装包：`Orbit-GPUI_0.1.4_x64-setup.exe` **14,160,637 B**（源 exe 60,184,122 B，
sha256 前 16 `786459b8b224312e`）；模拟旧版 `Orbit-GPUI_0.1.3_x64-setup.exe`
**14,164,465 B**（运行时安装被宿主拦截，见 §5）。



## 10. 复现命令

```powershell
# 100k 数据
cargo run --release --example seed -- target/tmp/gpui100k 100000
cargo run --release --example verify_snapshot -- target/tmp/gpui100k 100000

# 隐藏/唤醒（交互桌面）
powershell -File scripts/hidden-probe.ps1 -DataDir target/tmp/gpui20k -Minutes 5

# Windows 可访问性 / IME
powershell -File scripts/uia-probe.ps1 -DataDir target/tmp/gpui1k
powershell -File scripts/ime-probe.ps1 -DataDir target/tmp/gpui1k

# Tauri vs GPUI（Tauri 需 data_dir_override）
powershell -File scripts/ab-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/gpui20k -ClassPrefix Zed
powershell -File scripts/ab-probe.ps1 -Exe <repo>/apps/desktop-tauri/src-tauri/target/release/orbit.exe `
  -DataDir target/tmp/gpui20k -ClassPrefix "Tauri Window" -UseDataDirOverride
```

## 11. 2026-12-12 续批：P0/P1/P2 整改状态

用户按三平台替代审计给出 P0/P1/P2 清单并要求全部落地。本批只改代码与验收设施，
**不宣称 CI/发布/跨平台运行时已闭环**（仍缺宿主证据）：

| 项 | 本批落地 | 仍缺 |
| --- | --- | --- |
| P0-1 Linux CI | 两个 GPUI job 测试输出 `tee` 到日志、失败上传 artifact、`RUST_BACKTRACE=1`/`--nocapture`；`ui_behavior` 进 CI | ubuntu-22.04 失败用例（下次 run 的 artifact）；WSL 24.04 同代码 `pure_logic` 96/96 通过，未复现 |
| P0-2 签名发布 | release job 与 `latest-gpui.json` 合成脚本已就位；文档明确首个 tag 前先 `workflow_dispatch dry_run` | v0.1.0–0.1.4 无 GPUI 资产；真实签名 vN-1→vN 升级需私钥与 tag |
| P0-3 平台能力 | Linux/macOS 单实例改 Unix socket + 原子唤起；设置页新增「平台能力」行明示托盘/关机提醒/热键/Wayland/强调色差异；Wayland 热键显式告警 | 托盘真隐藏、关机计划通知、系统读屏与跨平台运行时需真机复验 |
| P0-4 无障碍 | 行/卡 `tab_index` + 焦点环 + Enter/Space；勾选框显式 `AccessibleAction::Click`（UIA TogglePattern 不再依赖合成鼠标）；Toast `Role::Alert` | NVDA/VoiceOver/Orca 实机、焦点归还（仅确认框有 focus trap；其余弹层补 Esc/卡面吞事件，未逐个加 trap） |
| P1 UI | 项目编辑/评论/周回顾/日期/新建抽屉卡面真正 `stop_propagation`；Esc 根层兜底；新建项目 Esc 改取消；Markdown 链接可点 | 完整焦点陷阱/关闭归还焦点仍只在确认弹层 |
| P1 数据安全 | 备份调度补 minute/weekday/day/month 选择器；恢复预览补全表计数、统计、前 5 条样例；两段确认 + 5 秒冷静期；schema 不一致需单独勾选 | 无 |
| P1 工程 | `ui_behavior` 独立进 CI；`baselines.json` 新增 `gpui` 段；安装 smoke 文档统一为硬门禁 | GPUI 探针 JSON 需本机交互桌面回写；macOS/Linux 安装 smoke |
| P2 | 冲突字段级 diff、明文导出确认、诊断环境信息、系统主题实时跟随、日期快捷档、重复间隔 ±、看板出口、取消归档确认、描述一键复制、日期时分手输 | 死代码清理（`views/matrix.rs` 等，按项目规则仅登记不删除） |

## 12. 第 27 轮：残余 P2 清零（2026-12-12）

用户再次给出「全程 gpui + gpui-kit、以 Argus 为唯一 1:1 基准、分阶段提交并交付可投产版本」。
§11 的 P0/P1 与本批代码已在工作区完成、待收口；本轮继续清 §11 P2 行可本机闭环的三项，
宿主边界项只登记、不伪造证据。

### 12.1 阶段与交付标准

| 阶段 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| P1 收口 | 18ab §11 整改批次入库 | `check` 0、`clippy --lib -D warnings` 0、`cargo fmt --check` 0、`pure_logic` 全绿；按功能拆独立 commit | 0.5h |
| P2-A IME 守卫 | `InputState::is_composing()` 介入全部 `PressEnter` 提交点（快速添加/搜索/新建/详情/评论/密码） | 组合输入期间 Enter 不提交、不触发即时动作；`pure_logic` 与 `ui_behavior` 不回归 | 0.5h |
| P2-B 文本可选 | 详情 Markdown 预览改 `gpui_base::SelectableText`（无链接行），复用根 `TextSelectionLayer` | 鼠标拖选/双击选词/Ctrl+C 复制；链接行仍走 `InteractiveText` 可点击 | 0.5h |
| P2-C 高对比度 | Windows `SPI_GETHIGHCONTRAST` 检测 → 主题高对比调色板 + 窗口退 Opaque（不透明 Mica 关闭） | 检测函数与调色板为纯逻辑可测（对比度断言 ≥7:1）；非 Windows 恒 false | 0.5h |
| P2-D 焦点陷阱 | 评论/项目编辑/标签管理/保存筛选/周回顾/规划今天/新建抽屉卡面 `focus_trap` | Tab 不逃出弹层；Esc 根层兜底保持；`ui_behavior`/定向用例全绿 | 0.5h |
| P3 终验 | 全量复验 + 文档 | `check`/`clippy`/`fmt` 0、`pure_logic`/`ui_behavior` ×2、geometry ×2、176 截图脚本可复跑；CHANGELOG/README/AGENTS/账本/18ab 回填 | 1h |
| P4 交付 | 独立 commit 推 main | `git log origin/main..HEAD` 仅本轮提交；`git status` 只剩并发 WIP | 0.25h |

### 12.2 落地结果（2026-12-13）

| 项 | 落地内容 | 验证 |
| --- | --- | --- |
| P2-A IME 守卫 | 9 处 `PressEnter` 提交点（容量/快速添加/主密码/详情标题/新建项目/抽屉标题/子任务/新标签/全局搜索）以 `InputState::is_composing()` 拦截；组合输入期间回车只提交候选 | `check` 0、`clippy --lib -D warnings` 0、`pure_logic` 97 passed |
| P2-B 文本可选 | 详情 Markdown 无链接行改 `gpui_base::SelectableText`（复用根 `TextSelectionLayer` 做拖选/双击/Ctrl+C）；链接行保留 `InteractiveText` 可点击 | 编译通过；根层选择器为 gpui_base `Root` 既有能力 |
| P2-C 高对比度 | Windows `SPI_GETHIGHCONTRAST` 检测；`Palette::high_contrast_palette` 纯黑白文字/描边 + 不透明表面；主窗高对比时退 Opaque（不开 Mica）；系统档位变化时调色板即时跟随 | `pure_logic` 断言正文/次级/弱化文字对背景 ≥7:1、基准白/黑 21:1；真机开高对比度模式需交互桌面复验 |
| P2-D 焦点陷阱 | 确认/日期既有之外，补评论、项目编辑、新建抽屉、标签管理、保存筛选、周回顾、规划今天 7 处 `focus_trap` | `check`/`clippy` 0；geometry ×2 OK；Tab 真机行为待交互桌面复验 |
| 仍缺 | NVDA/VoiceOver/Orca 实机、高对比度模式真机切换、macOS/Linux 焦点行为、死代码清理（仅登记） | — |

### 12.3 明确不在本机闭环（不宣称完成）

- `gpui-shell-unix` 的 ubuntu-22.04 失败用例：需下一次 CI artifact；WSL 24.04 同代码已绿。
- 真实签名 Release vN-1→vN：需 updater 私钥与已发布 `latest-gpui.json`。
- macOS/Linux 安装/IME/读屏/托盘/前台归属：无宿主，按 §8 复验清单执行。
- `views/matrix.rs` 等死代码：按项目规则只登记，不删除。
