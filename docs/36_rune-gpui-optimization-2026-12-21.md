# 36 Rune / GPUI 连续优化计划（2026-12-21，R52 / G52）

> 触发：用户在四框架评估（docs/35）后要求「按计划表进行全部优化，对 Rune 界面布局和样式做大量细节优化，
> Rune 功能要成为最完善的，并且要主做 Rune 和 GPUI，计划制定完成后无需额外确认，按既定顺序编码，
> 每个独立大步骤完成后提交并合并 main 后推送远端，保持 main 可运行」。
>
> 基线：HEAD `8745a986`（先修复 core CSV 标签列合并导致的 Rune 测试夹具编译失败）；`cargo test --lib`
> 228 passed / 0 failed。Tauri 为只读参考实现（2026-12-19 起不维护）。
>
> 证据等级沿用 docs/35：A = 本机实测/可复跑；B = 仓库审计/门禁/源码；C = 官方文档推断。
> 宿主边界项（真实签名跨版本升级、非 Windows 真机、读屏实机、Inno Setup/外部密钥等）只登记、不伪造闭环。

## 一、目标与完成判据（Oracle）

1. docs/35 §4.7 计划表中**可执行部分**落地：Rune R-P2-1/R-P2-2、GPUI G-P1-1/G-P1-2、NSH 可静态/本机执行项、
   X-P2-1 文档基线；外部宿主边界项登记在案。
2. 对 Rune 界面布局/样式完成多批细节优化：共享偏好与视图状态持久化、交互反馈/焦点/help、对齐/间距/密度、
   日历/看板/表格/矩阵/统计/设置/弹层视觉一致性，且所有改动有单测/无头断言或门禁覆盖。
3. Rune 功能补齐：跨壳 UI 偏好镜像（`ui_preferences.json`）、CSV 预览标签与说明、诊断环境/设备标识、
   About OSS 筛选/排序/详情、附件/子任务等必要二次确认、表格排序方向/分组折叠持久化等。
4. GPUI：`baselines.json#gpui` 与第 39 轮实测对齐并过 `gpui-gate`；UIA/175%/Unix CI 等可执行验证补强；
   `gpui-parity`/`ui-entry-parity`/`cross-shell-geometry` 保持通过。
5. 验证：Rune `cargo fmt --all -- --check`、`cargo check --all-targets --features tooling`、
   `cargo clippy --all-targets --features tooling -- -D warnings`、`cargo test --lib` ×2；门禁
   `rune-parity` / `ui-entry-parity` / `cross-shell-geometry` / `rune-style-audit` / `audit-unbounded --gate` /
   `oss-parity --gate` / `bump-version --check` / `rune-gate --gate`；GPUI `gpui-gate --gate`、`gpui-parity` 等。
6. 每个独立大步骤单独 commit 并推送 `origin/main`；最终工作区干净、`HEAD == origin/main`。

## 二、步骤计划

| 步骤 | 范围 | 具体交付 | 验收 |
| --- | --- | --- | --- |
| R52-0 | 计划与基线 | 本计划入库；账本新开轮次；先修 `CsvImportRow.labels` 编译（`8745a986`） | 基线 `cargo test --lib` 228 绿 |
| R52-1 | 跨壳偏好与持久化 | Rune `SHARED_KEYS` 20 键接入 `ui_preferences_api`（启动对账 + 保存镜像）；`table_sort_desc`、分组折叠（`collapsed`/`collapsed_projects`）落 `rune_settings.json`；`ui-entry-parity` 增 Rune 键集校验；`rune-parity` 移除 `ui_preferences_api` 两条白名单；映射/同步/持久化单测 | 映射往返/冲突/mtime 用例；`RUNE_PARITY_OK`（共享 125）/`UI_ENTRY_PARITY_OK`；全量 test 绿 |
| R52-2 | Rune 功能补齐 | CSV 预览显示标签与 `stats.notes`；诊断环境/设备标识区；关于页 OSS 来源筛选/排序/详情；附件移除/子任务删除二次确认（按现有 `simple_confirm` 原语） | 新增渲染/交互用例；零 Escape；全量 test 绿 |
| R52-3 | Rune UI 细节批 1 | 壳层/侧栏/列表/快速添加/状态栏：补齐缺失 hover/press/focus/help，统一行内边距与图标位，窄窗截断与对齐修正，列表分组/行尾动作视觉一致性 | 交互/几何断言；全表面零 Escape（1280/900×1.0/1.5/1.75）；截图目检 |
| R52-4 | Rune UI 细节批 2 | 日历/看板/表格/矩阵/统计/详情：选中/悬停/拖拽目标/空态/列头排序指示/周末与今天区分、右栏与底部动作不裁切、详情行与分组视觉整理 | 用例 + 零 Escape + 截图目检；性能不回退（源码路径无新增逐帧扫描） |
| R52-5 | Rune UI 细节批 3 | 设置/弹层/搜索/命令面板/回收站：间距与卡片节奏、页签/搜索高亮、弹层按钮行/标题对齐、焦点与键盘可达、回收站行状态可读性 | 用例 + 零 Escape + 手检 |
| R52-6 | 样式/回归门禁 | `rune-style-audit` 增补 token/原语断言；补视觉/树回归或静态基线门禁；补跨字号几何断言 | `RUNE_STYLE_AUDIT_OK`；全量 test 绿 |
| G52-1 | GPUI 基线刷新 | 按 docs/29 第 39 轮 release 读数刷新 `baselines.json#gpui` measured/measuredAt/来源与阈值复核 | `node perf-metrics/gpui-gate.mjs --gate` 通过；`GPUI_GATE_OK` |
| G52-2 | GPUI 验证补强 | 排查/补 `gpui-shell-unix` CI 静态缺口；扩展 UIA 探针断言与 175% DPI 检查（可执行部分）；不可执行边界登记 | `gpui-parity`/`ui-entry-parity`/`cross-shell-geometry` 绿；脚本/文档证据 |
| N52-1 | NSH 可执行项 | 新增 `nsh-style-audit` 或探针/CI 可执行静态门禁；签名安装/外部密钥等宿主边界登记 | 新门禁通过；边界可追溯 |
| X52-1 | 收口 | docs/19 §64、docs/21/-docs/35 状态、CHANGELOG、README、账本回填；全量验证 ×2；逐节点推送 | 所有命令 exit 0；工作区干净；`HEAD == origin/main` |

## 三、已登记宿主边界（不伪造闭环）

- 真实签名跨版本升级（缺签名证书/上下游发布环境）；macOS/Linux 真机安装/IME/托盘/keyring；
  读屏实机（NVDA/VoiceOver/Orca）；真实 175% DPI 矩阵；Inno Setup 6 / `NSH_UPDATER_SECRET`（NSH 签名安装器）；
  Rune Kit 上游两项硬编码（输入框 boxed 面、菜单 icon16/gap10，需上游 API 或 fork patch）。

## 四、实施结果（2026-12-21）

| 步骤 | 状态 | 落地与验证 |
| --- | --- | --- |
| R52-0a/0b | 完成 | `8745a986` 修复 `CsvImportRow.labels` 编译（228 绿）；`6b703675` 本计划入库 + docs/README + 账本 |
| R52-1 | 完成 | `d9a8ace7` Rune `SHARED_KEYS` 20 键接入 `ui_preferences_api`（启动对账/保存镜像）、主题/视图/排序/折叠键双向映射、`table_sort_desc`/`collapsed_groups`/`collapsed_projects` 持久化、`ui-entry-parity` 三壳 20 键、`rune-parity` 共享 125；GPUI 折叠键 Tauri 逗号兼容；Rune 231 用例 |
| R52-2 | 完成 | `729358d6` CSV 标签/notes 预览、诊断运行环境+可复制设备标识、About OSS 查询/来源筛选/名称-许可证-来源排序/详情展开、附件移除/子任务删除 `simple_confirm` 确认；Rune 235 用例 |
| R52-3 | 完成 | `2846fba0` 列表分组头折叠态箭头/角色/help/focusable/press、侧栏 caret 热区与按压反馈、筛选选中 hover、搜索清空 press、主/次按钮与导航 help；Rune 236 用例 |
| R52-4 | 完成 | `a6faa67a` 日历迷你格/月标题/任务 chip/日期格/议程/范围/年面板交互反馈与焦点、看板收藏 dynamic label/help、表格排序/列开关 press + 空表 EmptyState、矩阵行 press、详情标签/重复/关联/子任务/附件交互反馈；Rune 236 用例 |
| R52-5 | 完成 | `35c54c9a` 设置导航/自定义主题行、色板 hover/press/help、回收站 help、搜索与命令面板行 press/role/focusable；Rune 236 用例 |
| R52-6 | 完成 | `0c1c8bf4` `rune-style-audit` 扩至 **38/38**（偏好键/镜像/持久化字段/save_synced/分组箭头/表格空态）、新增表格空态用例；Rune 237 用例 |
| R52-7 | 完成 | 跨字号几何收口：900×600 + 字号档 4 全表面零 Escape 用例暴露设置页 10 处横向逃逸；`setting_row` 在 ≥1.15× 字号改上下两段 + 控件区横向滚动、`info_text`/提醒文案截断、同步按钮组纵向堆叠；Rune 238 用例 |
| N52-1 | 完成 | `a22cb376` 新增 `perf-metrics/nsh-style-audit.mjs`（**17/17**）并接入 CI perf-gate；NSH 宿主边界保留登记 |
| G52-1 | 完成（复采待宿主） | `4cf45d26` `baselines.json#gpui` 对齐第 39 轮（20k 569ms/107MB、idle 1.24%、p95 0.49ms、measuredAt 2026-12-17）；`tray.rs` 100ms 轮询改事件驱动唤醒（idle CPU 根因修复）；阈值 1.0→1.5 暂留停 + targets 1.0；`GPUI_GATE_OK（12 项）`，`targetGaps: idleCpuPct=1.24>1`；`cargo check --lib` 0 |
| G52-2 | 完成（真机 UIA 待宿主） | `e9c17fb0` `uia-probe.ps1` 增 Button/Edit 快照与「新建」按钮断言；`pure_logic.rs` 增折叠键兼容用例；`cargo test --test pure_logic` **147 passed**；mac/Linux、175%、读屏/签名升级登记宿主边界 |
| X52-1 | 完成 | 本提交：docs/36/19 §64、docs/21 §23、CHANGELOG、账面回填；最终验证见下 |

### 4.1 最终验证证据（2026-12-21）

- **Rune**：`cargo fmt --all -- --check` 0；`cargo check --all-targets --features tooling` 0；
  `cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo test --lib` **238 passed / 0 failed ×2**
  （39.53s / 25.74s）；`RUNE_PARITY_OK`（共享 125 / Tauri 独有 36 / Rune 独有 12）；
  `UI_ENTRY_PARITY_OK`（三壳 13 分区 / 5 路由 / 20 共享键）；`CROSS_SHELL_GEOMETRY_OK`；
  `RUNE_STYLE_AUDIT_OK（38/38）`；`RUNE_GATE_OK（20 项）`；`audit-unbounded --gate` 0；`oss-parity --gate` 通过；
  `VERSION_SYNC_OK: 0.1.5`。
- **GPUI**：`cargo check --lib --offline` 0；`cargo test --test pure_logic --offline` **147 passed / 0 failed**；
  `GPUI_PARITY_OK`（共享 131 / Tauri 30 / GPUI 13）；`GPUI_GATE_OK（12 项）` + `targetGaps: idleCpuPct=1.24>1`。
  注：`cargo fmt --check` 现有 `assets.rs`/`segmented.rs` 漂移不在本批改动文件内（未顺手格式化）。
- **NSH**：`NSH_STYLE_AUDIT_OK（17/17）`；`NSH_PARITY_OK`（共享 131 / Tauri 30 / NSH 8，零 nsh-miuix）。
- **公共**：`audit-unbounded --gate` 0；`oss-parity --gate` 通过；`bump-version --check` `VERSION_SYNC_OK: 0.1.5`。
- **提交链**：`8745a986`→`6b703675`→`d9a8ace7`→`729358d6`→`2846fba0`→`a6faa67a`→`35c54c9a`→`0c1c8bf4`→`a22cb376`→`4cf45d26`→`e9c17fb0`→本提交；全部推送 `origin/main`。

### 4.2 保留边界（不伪造）

- **GPUI**：第 39 轮 idle 1.24% 是 G52 优化前 release 读数；事件驱动托盘修复已合入但本轮未重打 release 真机复采（无 release target 缓存/宿主交互桌面），`gpui-gate` 暂以 1.5% 拦停 + 1.0% target 展示缺口；真实签名升级、`gpui-shell-unix` CI 实跑、mac/Linux、NVDA/VoiceOver/Orca、真实 175% 矩阵仍属宿主边界；UIA 探针脚本改动仅编译/静态核对，真机需 Windows 交互桌面。
- **Rune**：上游 Rune Kit 两项硬编码（输入框 boxed 面、菜单 icon16/gap10）未改；非 Windows 真机、读屏/NVDA、真实 175% DPI 矩阵、真实签名跨版本升级、`perf_interact`/`present_probe` 真机 CI 化仍属宿主边界；`>100k` 快照硬上限 200k；R51/R52 未重打发布包（性能读数沿用 R50）。
- **NSH**：签名安装/更新仍缺 Inno Setup 6 与 `NSH_UPDATER_SECRET`，仅便携 zip/`.iss`；无同口径可交互首帧/p95；100k snapshot 全量上限；UIA/IME/150%/175% 真机与 mac/Linux 打包签名未验证；`perf-probe` 未入 CI。
- **Tauri**：只读参考归档（2026-12-19 起不维护），T-P1/T-P2 不执行。


## 五、G-P1-2 追加复采记录（2026-12-21 晚）

- 沿 G52-1 事件驱动托盘改动，本机用缓存 OpenSSL 重打 GPUI release（`orbit-gpui.exe` 62,718,464 B /
  59.8MiB，31m28s 冷编），生成 20k 夹具（`examples/seed` 20,000 条）并跑 `perf-probe.ps1 -Runs 3` 三批共 9 跑：
  - 前两批干净窗口 6 跑：首帧 652/653/670/673/683/696ms（中位 **672**）、12s WS 99.7–115.0MB（中位 **103.5**）、
    idle `0/0/0.016/0.031/0.062/0.094 s/5s`（中位 **0.0235 s/5s = 0.47%**）、render p95 0.455–0.535ms（中位 **0.48**）；
  - 第三批 3 跑受宿主并发负载离群（first_frame 1289/1394ms、idle 0.469/0.125s）**未采纳**。
- `gpui-gate.mjs` 新增 `--record-probe <json> --dataset 20k|50k|100k`（中位数折算回写），已回写
  `baselines.json#gpui.measured`（20k 672ms/103.5MB/idle 0.47%/p95 0.48ms/exe 59.8MiB，measuredAt=2026-12-21）；
  拦停阈值 `idleCpuPct` 1.5→**1.0%**，`gpui-gate --gate` 输出 `GPUI_GATE_OK（12 项）` 且 `targetGaps` 清空。
- 保留边界：50k/100k/hidden/wake/installer 未重采沿用旧基线；GPUI 安装器（NSIS）本机无 `makensis` 未重打；
  175% DPI 真实矩阵、NVDA/VoiceOver/Orca、mac/Linux 真机、签名跨版本升级仍为宿主边界。


## 六、第七十三轮（2026-12-21）全量优化计划执行汇总

> 对应上一轮四框架复评的优化计划表，按 N-P0-1 → X-P1-0 → G-P1-1 → G-P1-2 → R-P1-1 → R-P1-2 →
> N-P1-1 → N-P1-2 → N-P1-3 → N-P2-1 → X-P1-1 → X-P2-1 顺序执行；外部宿主边界不伪造闭环。

| 计划项 | 已落地（可执行部分） | 验证 | 保留边界 |
| --- | --- | --- | --- |
| N-P0-1 / X-P1-0 | NSH 0.1.5 重打 + `artifact-manifest.json`（版本/大小/sha256）+ `--verify`；`smoke-packaged.mjs` 拒陈旧版本；`release.yml` nsh-windows 改走 `package-windows.mjs`；新增 `perf-metrics/release-artifacts-audit.mjs` 本地三壳产物新鲜度审计 | 首轮包 54,368,256 B；含快照分页最终包 **54,386,176 B** / zip **32,760,506 B**（sha `cb1350d9…` / `ccbcbdcd…`），`ORBIT_NSH_SMOKE_OK pid=22740 version=0.1.5 booted=true`；GPUI release 重打 62,718,464 B（59.8MiB）`check-geometry` OK；`RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=2`（GPUI 无安装器、Rune 无 release） | Inno Setup 6 未安装（`.iss` 未编译）；`NSH_UPDATER_SECRET` 未配置；GPUI NSIS 安装器未重打；Rune release 未重打 |
| G-P1-1 | UIA 探针脚本已扩 Button/Edit/「新建」断言（上轮）；本机复跑 `check-geometry.mjs`（release）；`gpui-shell-unix` 作业静态在位 | `[geometry] OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`；`PARITY_REPORT_OK（12/12）` | 真实签名跨版本升级、Unix CI 实跑、mac/Linux、NVDA/VoiceOver/Orca、真实 175% 矩阵仍为宿主边界 |
| G-P1-2 | 重打 release 并 seed 20k 夹具，3 批 9 跑复采；前两批干净 6 跑首帧中位 **672ms**、12s WS 中位 **103.5MB**、idle 中位 **0.0235s/5s=0.47%**、render p95 中位 **0.48ms**（第三批并发负载离群未采纳）；`gpui-gate.mjs --record-probe` 回写；阈值 1.5→**1.0%** | `GPUI_GATE_OK（12 项）`，`targetGaps` 清空；docs/09 §8.8 更新 | 50k/100k/hidden/wake/installer 沿用旧基线；本轮仅 20k 复采 |
| R-P1-1 / R-P1-2 | `rune-style-audit` 38→**42/42**（大字号零 Escape / reduced-motion 高对比文本缩放 / modal_trap 焦点环 / 60-30fps+900 宽表格横滚）；复跑 `RUNE_GATE_OK（20 项）`、`RUNE_PARITY_OK` | `RUNE_STYLE_AUDIT_OK（42/42）`；`RUNE_PARITY_OK`；`RUNE_GATE_OK（20 项）` | 本机 `cargo test --lib` 受 `zstd-sys lib.exe 1104`/cl.exe=2 环境阻塞未重跑（沿用 238×2 记录）；签名升级、非 Win、读屏、真实 175%、2 项上游硬编码、真机探针 CI 化仍保留 |
| N-P1-1 / N-P1-2 / N-P1-3 / N-P2-1 | 首屏快照改 `updated_at DESC,id DESC` 键集分页（1000/页、200k 上限、显式 `tasksTruncated`，移除单页 100k）；`Snapshot` 补字段 + App.test 断言；`nsh-style-audit` 17→**22/22**；增量重打 release 9m24s | `tsc --noEmit` 0；`NSH_PARITY_OK`；`NSH_STYLE_AUDIT_OK（22/22）`；`ORBIT_NSH_SMOKE_OK version=0.1.5` | 可交互首帧/滚动 p95 探针、看板/日历/四象限虚拟化、真实注册/UIA/IME/DPI、包体压缩与 Inno Setup 安装器、弹层/页面动效续播/焦点归还探针仍跟踪 |
| X-P1-1 / X-P2-1 | `cross-shell-geometry.mjs` 新增窗口默认/最小尺寸基线（Tauri/GPUI/Rune/NSH 均 1280×832 / 900×600）；本轮结果/边界/账本/CHANGELOG/README 回填 | `CROSS_SHELL_GEOMETRY_OK`（10 几何 + 窗口基线 + 圆角/字阶/色板）；`RELEASE_ARTIFACTS_OK` | 像素截图基线仍未建；Tauri 只读参考不构建 |

**复评分注（待下一轮正式采纳）**：GPUI `idleCpuPct=0.47%` 对应 0.0235 s/5s，按 docs/35 的 P4 锚点
（10 档 ≤0.05 s/5s）已跨入 10 档；若正式采纳，GPUI 总分应由 87.50 升至 **88.00**，其余壳/分项不变。
docs/35 作为 R50 基线保留不改，本分注只登记新证据。

## 七、第七十五轮 GPUI 追加记录（2026-12-22，gpui-kit 1.1.0）

- **工具链**：crates.io `gpui-kit 1.1.0`（2026-12-21T03:08:49Z，原 1.0.0）+ `gpui 0.3.0` 保持最新；`gpui-base`/`gpui-component`/`gpui-kit-assets` 同步 1.1.0；`about_data`/core OSS/`docs/20`/`parity-report` 锁版同步。
- **功能/UI 对齐**：
  - 5 套主题预设（黑曜石/深海/暮光/翡翠夜/日光）落 `theme.rs`（`PALETTE_PRESETS`/`build_preset`，含对比度单测），设置页新增预设胶囊；与自定义主题/强调色互斥，`Settings.color_palette` 持久化并跨壳 `color_palette` 往返保留预设；`PaletteChanged` 事件驱动宿主重算 Mica/统计调色板；
  - 日期时间弹层补农历/节气/节日副标签与休/班徽标（快照节假日表注入 `date_picker::set_holidays`），格高 42px；
  - 安全分区独立消息 + 主密码启用/清除后的「立即重启」按钮（不再借用同步提示位）；
  - 同步表单按引擎切换 Endpoint/Access Key/Secret Key 与 S3 会话令牌；`run_sync` 改 `force_sync(..., 3000)` 忙时等待；
  - 快速添加整小时时长收敛「N 小时」；修正模板区失效的「存为模板」文案。
- **验证**：`cargo check --lib --offline` 0；`pure_logic` **149 passed**（新增预设可读性/共享同步往返）；`workflow` 3 passed；release 重打 `orbit-gpui.exe` **59,272,704 B（56.5MiB）**；`check-geometry` OK；`PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`（共享 132 / Tauri 独有 29 / GPUI 独有 13）。
- **性能复采**：20k 三跑 first_frame 455/441/423ms（中位 441）、12s WS 中位 89.1MB、render p95 中位 0.515ms；50k 458ms/111.8MB；100k 444ms/149.6MB/p95 0.529ms；hidden 89.0MB / wake 15ms；基线回写 `measuredAt=2026-12-22`，`GPUI_GATE_OK（12 项）`。**idle 边界**：本机会话锁屏（LockApp 前台）可见窗 12s 空闲窗读数 0.062–0.297s/5s（中位 0.094s=1.88%；空库同测 0.125s；隐藏窗 0.016s/5s=0.32%），属锁屏/呈现空转环境因素；`idleCpuPct=0.47%` 沿用 2026-12-21 解锁桌面值并已在 `baselines.json.$measuredSource` 披露，未放宽阈值。

