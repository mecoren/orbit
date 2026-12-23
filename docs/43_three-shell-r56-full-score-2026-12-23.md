# 43 R56 三壳「UI 表现力 / 功能覆盖 / 运行时性能」满分冲刺复评（Rune / NSH / GPUI，2026-12-23）

> **基线**：[`docs/40`](40_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-22.md) 的 19 项锚点、权重（合计 100%）与本轮前复评
> [`docs/41`](41_rune-r55-full-score-2026-12-23.md)（Rune 87.30）、[`docs/42`](42_gpui-full-score-2026-12-23.md)（GPUI 93.00）、
> NSH 76.70。本轮只在新证据跨档或纠正口径时改分；宿主机边界如实登记，不伪造。
> **证据等级**：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计/门禁输出/源码核查；**C** = 架构推断。

## 一、结论摘要

- **跨壳共享（core）**：新增迁移 `0004_todo_tasks_keyset_updated.sql`——`idx_todo_tasks_keyset_updated (is_deleted, updated_at, id)`；
  20k 首屏快照按 `updated DESC, id DESC` 查询由 `idx_todo_tasks_is_deleted + TEMP B-TREE` 全表重排改为范围扫
  （Python 同库实测 **601ms → 108ms**，5.6×；`EXPLAIN QUERY PLAN` 回归用例断言无 TEMP B-TREE）。
  三壳共享该索引，Rune 键集分页、NSH 首屏快照、GPUI 首屏装载均受益。
- **NSH 76.70 → 83.60（+6.90）**：跨壳几何 **10/10**（`SettingsTitle` 18px 对齐 + 侧栏 900×600 裁切修复）；
  98 场景几何/字号/缩放矩阵全零溢出；时间轴跨零点按日列拆分；`ui_preferences.json` 20 键共享镜像；
  Windows Credential Manager 同步密码缓存（`keystore.selftest` 实测通过）；系统集成真值探针
  （tray=true / hotkey=true / 单实例 secondExit=0）；Inno Setup 安装器编译 **23,414,347 B** 并入产物清单；
  首屏快照单查询 + 直序列化后干净窗口 **interactiveMs 628ms**、稳态 WS **129.3MB**、生产滚动 rAF p95 **13.24ms**
  （dropped 0）；单测 **117 ×2**。
- **Rune 87.30 → 87.90（+0.60）**：release 启用 `lto="thin"` + `codegen-units=1`（保留 `strip`/`panic=abort`），
  生产 exe 57,092,096 → **54,791,168 B**（−4.0%）；20k 干净夹具复采 WS **173.1 / 175.7MB**（private 145.9 / 147.7MB，
  R55 为 183–185MB，≤180 落 **P2 8** 档）；100k WS 256.0MB（P6 维持 8）；暖启 97/131ms；NSIS `/FINAL` 重打
  17,882,648 B（17.05MiB，P5 维持 8）；`cargo test --lib` 全绿。
- **GPUI 93.00 → 93.60（+0.60）**：设置分区由 13 拆出独立 **测试数据** 分区（与 Tauri `test-data` 独立分类对齐，
  生产构建只显示不可用说明），设置分区 14 个；`ui-entry-parity` 映射更新、`pure_logic` 分区断言更新、
  style audit 99/99；release 重打含 core 0004 索引（20k/100k 查询走复合索引）。

### 维度汇总

| 壳 | UI（30%） | 功能（40%） | 性能（30%） | 总分 | 变化 |
|---|---:|---:|---:|---:|---:|
| NSH | 24.80（均分 8.17） | 34.00（均分 8.43） | 24.80（均分 8.17） | **83.60** | +6.90 |
| Rune | 27.10（均分 9.00） | 35.20（均分 8.71） | 25.60（均分 8.50） | **87.90** | +0.60 |
| GPUI | 29.10（均分 9.67） | 35.60（均分 8.86） | 28.90（均分 9.67） | **93.60** | +0.60 |

算术核验：NSH `24.80 + 34.00 + 24.80 = 83.60`；Rune `27.10 + 35.20 + 25.60 = 87.90`；
GPUI `29.10 + 35.60 + 28.90 = 93.60`。

## 二、NSH 19 项复评（76.70 → 83.60）

| 编号 | 细分项 | 权重 | docs/40 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 8 / 4.80 | **10 / 6.00** | 6.00 | `cross-shell-geometry` NSH **10/10**（`SettingsTitle` 18px 对齐 GPUI/Rune）；新增 36 组矩阵用例（1280×832 / 900×600 × uiScale 1/1.5/1.75 × 字号 0/2/4 × 亮暗，列表+设置双态 = 72 场景）+ 13 设置分区 × 2 窗（max 字号 + 1.75）= **98 场景** `layoutTree` 零越界；修侧栏 900×600 底部导航被裁（导航区 ScrollArea，底部动作固定）。 |
| U2 | 原语/组件完整度 | 5% | 7 / 3.50 | **8 / 4.00** | 4.00 | `nsh-style-audit` 27 → **35/35**（新增设置标题 / 侧栏滚动 / 跨零点 / 启动探针 / 凭据库 / 共享偏好 / 集成探针 / 安装器守卫）；仍允许页面级工具类（保留 2 项 P2）。 |
| U3 | 动效/交互反馈 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | 无新增动效探针；既有菜单/对话框 `popupStartingClass`/`motion-reduce` 钩子保持。 |
| U4 | 主题/DPI/字体 | 4% | 8 / 3.20 | **9 / 3.60** | 3.60 | 跨壳 20 键 `ui_preferences.json`（`prefs.get`/`prefs.merge` 走 core 合并写，保留未知键，`ORBIT_DISABLE_SHARED_PREFS` 测试隔离）；5 套预设/自定义/亮暗/Mica/五档字号 + 1.5/1.75 缩放矩阵；nsh 运行时无 fontFamily API 登记边界。 |
| U5 | 复杂视图表现力 | 6% | 8 / 4.80 | **9 / 5.40** | 5.40 | 时间轴跨零点块按日列拆分（`taskTimeBlockDayIndices`，次日列续块 + 续块拖边总时长公式修复）；仍剩 1 项面板深度差。 |
| U6 | 文本/IME/无障碍 | 5% | 6 / 3.00 | 6 / 3.00 | 3.00 | 无头键盘流/可访问性查询用例如常；新增 `scripts/uia-probe.ps1` 实测在 nsh 0.10 宿主 UIA 查询超时（不稳定，登记边界，不冒充通过）；无 OS 级 IME 组合验收。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | `NSH_PARITY_OK`：共享 **133→135**（`ui_preferences_api::read/merge` 共享），Tauri 独有 **28→26**，NSH 独有 **8**（新增 `list_todo_tasks_snapshot_with_description` 替代分页接口白名单），P0=0。 |
| F2 | 页面/入口覆盖 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | `ui-entry-parity` 13 分区 / 5 路由 / 20 共享键全过；新增权限与设置覆盖不降级。 |
| F3 | 系统集成 | 6% | 7 / 4.20 | **8 / 4.80** | 4.80 | `integration-probe.mjs` 实跑打包进程：`tray=true hotkey=true autoStartSupported=true secondExit=0 firstAlive=true`（单实例唤起真实验证）；通知点击与文件对话框实机未验（登记边界）。 |
| F4 | 发布/更新/安装 | 6% | 6 / 3.60 | **8 / 4.80** | 4.80 | Inno Setup 6 安装器编译成功 `Orbit-setup.exe` **23,414,347 B**（sha256 `8c1e136a3f1acb4a…`），写入 `artifact-manifest.json`；`package-windows.mjs` 接 ISCC 自动编译；更新清单/发布作业沿用；签名升级未跑。 |
| F5 | 数据安全/配置 | 5% | 8 / 4.00 | **9 / 4.50** | 4.50 | `keystore.rs`（advapi32 CredWriteW/CredReadW/CredDeleteW，target `sync-password.orbit.sync-crypto` 与 Rune/GPUI 同一凭据）：初始化/解锁/改密缓存，锁定留缓存，启动静默恢复，`sync.crypto.forget` 清除；`keystore.selftest` 实测写入→读回→删除→确认已删通过（独立 test target）。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | Windows 实测；mac/Linux 未接线/未真机（沿用边界）。 |
| F7 | 测试/自动化 | 4% | 8 / 3.20 | **9 / 3.60** | 3.60 | 无头用例 **117/117 ×2**（含 98 几何场景、跨零点、凭据库、共享偏好、时间轴/日历等）；`nsh check .` 0；style audit 35/35；集成探针与探针 workflow；`nsh-probes.yml` 沿用。 |
| P1 | 20k 启动/首帧 | 6% | 7 / 4.20 | **8 / 4.80** | 4.80 | 干净窗口 20k：**interactiveMs 628**（≤700 落 8），`bootRust` open 45ms + snapshot 196ms（单次查询 `tasksMs 158ms`，20k 行），`bootRequest 400ms`（含 JSON 传输/解析），`applySnapshot 77ms`，首帧渲染 ~78ms；噪声窗口（并发编译）1.4–2.0s 不作降档依据。 |
| P2 | 20k 稳态内存 | 6% | 8 / 4.80 | **9 / 5.40** | 5.40 | 20k 稳态 WS **129.3MB**（两跑 125.3 / 129.8 ≤130 落 9；R55 为 131.2）；nsh 运行时底座约 115MB，≤100 档需上游运行时/JS 数据驻留改造。 |
| P3 | 滚动/渲染 p95 | 5% | 6 / 3.00 | 6 / 3.00 | 3.00 | 生产 20k 滚动 rAF p50 **10.68** / p95 **13.24** / max **15.48ms** / frames 109 / dropped **0**（60Hz 锁步口径，落 ≤16.7 档 6）；仍无 JS/渲染 update 成本口径指标。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 稳态 5s idle **0 s/5s**（一跑 0.016 s/5s）落 10；锁屏/后台 rAF 边界沿用。 |
| P5 | 安装包体积 | 3% | 6 / 1.80 | **7 / 2.10** | 2.10 | 安装器 `Orbit-setup.exe` **23.41MB（22.33MiB）≤30MB** 落 7（便携 zip 32.8MB 仍 6；计入交付安装器）；≤20MB 档需压 nsh 宿主 exe 或去 dxcompiler。 |
| P6 | 大数据扩展 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 100k 195.3MB / 200k 键集上限 / `tasksTruncated` 显式提示沿用；core 索引降低 20k 首屏查询成本（不含 100k 重测）。 |
| **合计** | | **100%** | **76.70** | **83.60** | **83.60** | UI 24.80 + 功能 34.00 + 性能 24.80 |

## 三、Rune 19 项复评（87.30 → 87.90）

| 编号 | 细分项 | 权重 | docs/41 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 354 场景矩阵与 10 项几何不变。 |
| U2 | 原语/组件完整度 | 5% | 8 / 4.00 | 8 / 4.00 | 4.00 | 样式审计 60/60；rune-kit 两项上游硬编码沿用边界。 |
| U3 | 动效/交互反馈 | 4% | 8 / 3.20 | 8 / 3.20 | 3.20 | 默认 GPU/Mica、reduced-motion/高对比/文本缩放沿用；present 探针 0 trace（需 tooling 构建）边界。 |
| U4 | 主题/DPI/字体 | 4% | 10 / 4.00 | 10 / 4.00 | 4.00 | 6 预设 × 亮暗 × 字号 × 1.5/1.75 矩阵不变。 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 14 视图模块不变（Logbook 等价承载 1 项深度差沿用）。 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | UIA + IME 实测沿 docs/41。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | 共享 133 / Tauri 独有 28 / Rune 独有 11 白名单沿用；core 新快照 API 未被 Rune 调用。 |
| F2 | 页面/入口覆盖 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 13 分区 / 5 路由 / 20 键沿用。 |
| F3 | 系统集成 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 托盘/热键/通知/单实例/自启沿用；非 Win 边界。 |
| F4 | 发布/更新/安装 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 0.1.5 NSIS 重打 17,882,648 B（含 LTO 新 exe）；签名升级未跑沿用。 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | `KEYRING_OK` / 共享偏好 / 原子写沿用。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | 三平台接线 + Windows 实测沿用。 |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | `cargo test --lib` 268 全绿 ×2；八门禁 ×2；样式审计 60/60 沿用。 |
| P1 | 20k 启动/首帧 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | 20k 暖启 97/131ms（LTO 重建后复采；≤550 落 9）。 |
| P2 | 20k 稳态内存 | 6% | 7 / 4.20 | **8 / 4.80** | 4.80 | LTO 重建后干净 20k 两跑：WS **173.1 / 175.7MB**、private **145.9 / 147.7MB**（R55 183–185MB，≤180 落 8）；门禁阈值未放宽。 |
| P3 | 滚动/渲染 p95 | 5% | 8 / 4.00 | 8 / 4.00 | 4.00 | R50 交互 update p95 上界维持（≤8ms 落 8）；present 探针需 tooling 构建未复采。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 20k/100k idle 0 s/5s 基线维持（本机 30s 内 GPU present 忙等为环境边界）。 |
| P5 | 安装包体积 | 3% | 8 / 2.40 | 8 / 2.40 | 2.40 | 生产 exe **54,791,168 B（52.25MiB，−4.0%）**；0.1.5 NSIS **17,882,648 B（17.05MiB）≤20MiB** 落 8（LTO 后压缩率略升，仍 8 档）。 |
| P6 | 大数据扩展 | 5% | 8 / 4.00 | 8 / 4.00 | 4.00 | 100k 复采 WS **256.0MB** / private 232.4MB（>240 落 8），启动 86ms；200k 不截断沿用。 |
| **合计** | | **100%** | **87.30** | **87.90** | **87.90** | UI 27.10 + 功能 35.20 + 性能 25.60 |

## 四、GPUI 19 项复评（93.00 → 93.60）

| 编号 | 细分项 | 权重 | docs/42 | 本轮 | 折算 | 依据摘要 |
|---|---|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 10 项几何 + 29,400 组合 + 真实 175% 62 场景沿用；`check-geometry` OK。 |
| U2 | 原语/组件完整度 | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | style audit 99/99 沿用（已含 14 分区断言）。 |
| U3 | 动效/交互反馈 | 4% | 9 / 3.60 | 9 / 3.60 | 3.60 | 167ms 双向遮罩/对话框续播/焦点安全沿用；仍无同口径 GPU present p95 探针。 |
| U4 | 主题/DPI/字体 | 4% | 10 / 4.00 | 10 / 4.00 | 4.00 | 20 共享键/6 主题/亮暗/字号 × 175% 零逃逸/对比度择优沿用。 |
| U5 | 复杂视图表现力 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | Tauri 全视图映射（含 Logbook 等价承载）沿用。 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | UIA 20 复选框 + IME 你好实测沿用；三平台读屏边界。 |
| F1 | 业务命令覆盖 | 9% | 9 / 8.10 | 9 / 8.10 | 8.10 | `gpui-parity` 137/24/12 沿用（P0=0，余等价读白名单）。 |
| F2 | 页面/入口覆盖 | 6% | 9 / 5.40 | **10 / 6.00** | 6.00 | 设置分区 13→**14**：新增独立「测试数据」分区（`SettingsSection::TestData`，DEV-only 内容，生产构建显示说明），对齐 Tauri 独立 `test-data` 分类；`ui-entry-parity` 13 类 → GPUI 14 分区全映射；`pure_logic` 分区断言 14；5 路由/弹层齐全。 |
| F3 | 系统集成 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | Windows 托盘/通知/热键/单实例/自启沿用；非 Win 边界。 |
| F4 | 发布/更新/安装 | 6% | 8 / 4.80 | 8 / 4.80 | 4.80 | 0.1.5 exe/NSIS 沿用并随 core 索引重打；真实签名升级未跑。 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 共享偏好/凭据库沿用。 |
| F6 | 平台覆盖 | 4% | 7 / 2.80 | 7 / 2.80 | 2.80 | 三平台脚本接线 + Windows 实测；Unix CI 未实跑。 |
| F7 | 测试/自动化 | 4% | 10 / 4.00 | 10 / 4.00 | 4.00 | pure_logic（含 14 分区）/workflow/ui_behavior/E2E 21 步/视觉基线/DPI 62 场景/99 项审计沿用。 |
| P1 | 20k 启动/首帧 | 6% | 9 / 5.40 | 9 / 5.40 | 5.40 | core 0004 索引重打 release；`gpui-gate` 12 项基线（487ms）维持；≤250 需上游初始化延迟化。 |
| P2 | 20k 稳态内存 | 6% | 10 / 6.00 | 10 / 6.00 | 6.00 | 97.2MB 基线维持（未回退）。 |
| P3 | 滚动/渲染 p95 | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | render p95 0.404ms 基线维持。 |
| P4 | 空闲 CPU | 5% | 10 / 5.00 | 10 / 5.00 | 5.00 | 0 s/5s 基线维持。 |
| P5 | 安装包体积 | 3% | 10 / 3.00 | 10 / 3.00 | 3.00 | NSIS 9.83MiB / exe 36.15MiB 基线维持。 |
| P6 | 大数据扩展 | 5% | 9 / 4.50 | 9 / 4.50 | 4.50 | 100k 157.9MB >150 落 9；core 索引降低 100k 首次装载查询成本（未跨 150 档）。 |
| **合计** | | **100%** | **93.00** | **93.60** | **93.60** | UI 29.10 + 功能 35.60 + 性能 28.90 |

## 五、本轮代码与探针明细

### 5.1 Core（三壳共享）

- `crates/orbit-core/src/db/migrations/0004_todo_tasks_keyset_updated.sql`：`CREATE INDEX IF NOT EXISTS idx_todo_tasks_keyset_updated ON todo_tasks(is_deleted, updated_at, id)`。
- `crates/orbit-core/src/db/repository/generic_repo.rs` + `api/business_api.rs`：新增 `list_todo_tasks_snapshot_with_description(pool, filter, limit)`（单查询、与键集分页同谓词/排序/列裁剪、带 description）。
- `tests/migration_incremental_upgrade.rs`：新增 `task_updated_keyset_index_serves_snapshot_query`（索引存在 + `EXPLAIN QUERY PLAN` 命中该索引且无 `TEMP B-TREE`）；迁移测试 9 passed。
- 性能实测：Python sqlite 20k 键集分页 20 页 601ms → 单查询 108ms；NSH 包内 `snapshotRust` 单查询 tasksMs 158ms（旧 20 页 237ms）。

### 5.2 NSH

- 首屏快照：`SnapshotPayload`（20k 任务强类型直序列化，其余小集合 Value）+ `dispatch` 热路径（boot/unlock/snapshot）直接回 JSON 字符串，跳过 Value 树与二次序列化；`perf-boot.json`（openMs/snapshotMs）与 `perf-snapshot.json`（tasksMs/auxMs/totalMs）探针；JS `perf.mark` 附 `bootRequestMs/bootApplyMs/readyAtMs`。
- 几何：`SettingsTitle`（18px/600/foreground，设置页与设置高级 23 处替换）；侧栏导航区改 `ScrollArea`、底部四动作固定；`cross-shell-geometry` 删除 `settings_title=13` 差异登记，改为全量 10/10。
- 时间轴：`taskTimeBlockDayIndices(block, anchor, dayCount)`（区间相交分列），`calendar.tsx` 按返回列入桶；续块拖边总时长按 `dayMs - block.startMs + endMinutes` 修复；新增跨零点单测。
- 共享偏好：`prefs.get/prefs.merge` 路由（core `ui_preferences_api`）；`SHARED_PREFERENCE_KEYS` 20 键；`loadPreferences` 按 `updated_at > orbit_shared_prefs_at` 采纳本壳子集，各 setter 镜像写入；`ORBIT_DISABLE_SHARED_PREFS=1` 仅测试进程隔离（`test.mjs` 注入；显式 `raw:true` 仍可读回）。
- 凭据库：`orbit-native/src/keystore.rs`（Windows Credential Manager 原始 FFI，service `orbit.sync-crypto`/account `sync-password`，target `sync-password.orbit.sync-crypto` 与 keyring-rs/Rune/GPUI 一致）；init/unlock/change/upgrade/import 缓存、boot/unlock 静默恢复、`sync.crypto.forget` 清除；`keystore.selftest` 独立 target 全链路自检（App 测试实测通过）。
- 系统集成：`perf.mark` 新增 `stage=integration` 落 `perf-integration.json`；`scripts/integration-probe.mjs` 起打包进程读 report 并二次启动验证单实例。
- 安装器：`scripts/package-windows.mjs` 查找 ISCC（`INNO_SETUP_ISCC`/tools/Program Files/LOCALAPPDATA）可选编译 `Orbit.iss` 并把 `files.setup` 写入 `artifact-manifest.json`；本机用 Inno Setup 6.4.3 `ISCC`（7z 捕获的便携文件，放 `D:\DevTools\tools\innosetup6`）编译成功。
- 单测：`App.test.tsx` 新增 1 跨零点 + 36 矩阵 + 2 设置分区 + 1 凭据库 + 1 共享偏好 = 41 新增，总 **117 passed ×2**；`nsh check` / `tsc --noEmit` 0。

### 5.3 Rune

- `Cargo.toml` `[profile.release]` 增 `lto = "thin"` / `codegen-units = 1`（`strip`/`panic="abort"` 保留）；release 重建 54,791,168 B。
- `installer/orbit-rune.nsi` 改 `SetCompressor /FINAL /SOLID lzma`；`scripts/build-installer.ps1` 候选加入 electron-builder 缓存 NSIS（本机 NSIS 3.0.4.1）；重打 17,882,648 B。
- 性能复采：20k 20k 干净夹具 WS 173.1/175.7MB（private 145.9/147.7MB），启动 131/97ms；100k WS 256.0MB / private 232.4MB，启动 86ms；核心 0004 索引覆盖其 `updated DESC, id DESC` 键集分页查询。
- 验证：`cargo test --lib -- --test-threads=1` 268 passed ×2；八门禁 ×2（见 §六）。

### 5.4 GPUI

- `views/settings.rs`：`SettingsSection` 增 `TestData`（第 14 分区，位于诊断与关于之间）+ `ALL[14]` + label/icon/id + `test_data_card`（debug 保留 `dev_seed_section`，release 显示说明）；诊断分区移除内嵌 dev seed 入口。
- `ui/settings.rs`：`SETTINGS_SECTIONS` 14 项（关于索引 12→13）+ 目录增测试数据 3 项。
- `tests/pure_logic.rs`：分区断言 13→14。
- 门禁：`gpui-style-audit` 99/99（分区检查 14）、`ui-entry-parity` GPUI 14 分区通过、`check-geometry` OK、`gpui-parity`/`gpui-gate` 沿用。
- 重打 release（含 core 0004 索引）：exe **37,884,416 B**（sha256 `0035b6e7a1bff3a8…`）；NSIS 重打 **10,310,335 B**（9.83MiB，sha256 `357529d139a80e24…`）。验证：`pure_logic` **152 ×2**、`workflow` **3 ×2**、`ui_behavior` **6 ×2**、fmt/clippy/check 0、`check-geometry` OK、`gpui-parity` OK、`gpui-style-audit` 99/99、`gpui-gate` 12 项。

## 六、复跑命令与产物指纹

```text
# core
cargo test -p orbit-core --test migration_incremental_upgrade --offline     # 9 passed
# NSH
node apps/desktop-nsh/scripts/test.mjs                                      # 117 passed ×2
node apps/desktop-nsh/scripts/package-windows.mjs                           # NSH_PACKAGE_OK + NSH_INSTALLER_OK
node apps/desktop-nsh/scripts/smoke-packaged.mjs                            # ORBIT_NSH_SMOKE_OK version=0.1.5
node apps/desktop-nsh/scripts/perf-probe-fixture.mjs target/tmp/fixture-20k # interactiveMs 628 / WS 129.3 / p95 13.24
node apps/desktop-nsh/scripts/integration-probe.mjs                         # ORBIT_NSH_INTEGRATION_OK
node perf-metrics/nsh-parity.mjs && node perf-metrics/nsh-style-audit.mjs && node perf-metrics/ui-entry-parity.mjs
node perf-metrics/cross-shell-geometry.mjs && node perf-metrics/audit-unbounded.mjs --gate
node perf-metrics/oss-parity.mjs --gate && node scripts/bump-version.mjs --check
# Rune
cd apps/desktop-rune && cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1
cargo build --release --offline --config .cargo/local.toml && powershell -File scripts/build-installer.ps1
python -I scripts/perf_probe.py --exe target/release/orbit-rune.exe --data-dir <20k-copy> --runs 2
node perf-metrics/rune-parity.mjs && node perf-metrics/rune-style-audit.mjs && node perf-metrics/rune-gate.mjs --gate
# GPUI
cd apps/desktop-gpui && cargo test --test pure_logic --offline && cargo test --test workflow --offline
cargo test --features ui-test --test ui_behavior --offline
cargo check --bins --examples --offline && cargo fmt --check && node scripts/check-geometry.mjs
node perf-metrics/gpui-parity.mjs && node perf-metrics/gpui-style-audit.mjs && node perf-metrics/gpui-gate.mjs --gate
```

**产物指纹（2026-12-23）**：

| 壳 | 产物 | 字节 | sha256 前 16 |
|---|---|---:|---|
| NSH | `Orbit/Orbit.exe` | 54,466,048 | `f3aeddd611a673dd` |
| NSH | `Orbit-setup.exe`（Inno Setup 6.4.3） | **23,414,347** | `8c1e136a3f1acb4a` |
| NSH | `Orbit-0.1.5-windows-x86_64.zip` | 32,795,642 | `216f405df1dfd197` |
| Rune | `orbit-rune.exe`（thin LTO） | **54,791,168** | `abf84246f5623bdf` |
| Rune | `Orbit-Rune_0.1.5_x64-setup.exe`（/FINAL） | **17,882,648** | `b33339def2467b62` |
| GPUI | `orbit-gpui.exe`（core 0004 + 14 分区） | **37,884,416** | `0035b6e7a1bff3a8` |
| GPUI | `Orbit-GPUI_0.1.5_x64-setup.exe` | **10,310,335** | `357529d139a80e24` |

## 七、剩余边界（如实登记）

- **宿主机/外部**：非 Windows 真机（macOS/Linux 托盘/凭据库/IME/DPI）、NVDA/VoiceOver/Orca 读屏、真实物理显示器 150%/175% 切换、真实签名跨版本升级、NSH `NSH_UPDATER_SECRET` 未配置（应用内更新不可用）、NSH nsh 宿主 UIA 查询超时（`uia-probe.ps1` 不稳定）、nsh 运行时无 fontFamily API。
- **性能残余**：NSH interactiveMs 628ms 落 8 档（≤550 需进一步压缩 JS JSON 解析/applySnapshot 成本）；NSH 生产滚动 p95 为 rAF 间隔口径（60Hz 锁步）；Rune 20k WS 173–176MB 仍 8 档（≤130 需上游 GPU/文本内存回归治理，R-P1-3 延续）；Rune exe/安装包仍 8 档（≤15MiB 未达）；GPUI P1 487ms / P6 157.9MB 维持 9 档。
- **功能残余**：NSH U6（无 OS 级 UIA/IME 验收）、F3（通知/文件对话框真机未验）、F1 余 26 条等价读白名单；Rune F1 余 28 条白名单、Logbook 等价承载 1 项长尾；GPUI F1 余 24 条等价读白名单、F3/F4/F5/F6 非 Windows/签名边界。
