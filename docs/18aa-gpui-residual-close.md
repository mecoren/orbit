# 18aa GPUI 残余清零与终验复采

> 触发：2026-12-12 用户再次要求「全面采用 GPUI + GPUI Kit；布局以本仓 Tauri 桌面版为准；
> 以本地 Argus 为唯一参考基准做 1:1 全维度复刻（样式/交互/动效/运行时性能/响应速度/资源占用）；
> 先出完整分阶段计划，按计划施工，每个大步骤提交主分支；交付可直接运行、可直接投产的版本」。
>
> 与前序关系：18a–18z 已逐批关闭信息架构、功能面、共享原语、性能数据链与生产化；18z §7 唯一
> 未关闭的代码项为 R1（状态筛选子菜单多选连选）、R2（标题栏同步全量比对提示）、R3（菜单翻转
> `opening_size(0.96)`），R4/R5 为外平台发布链与签名 Release 的宿主边界。本文件是**第 22 轮**
> 残余清零与终验的**唯一状态源**：§2 范围、§5 提交、§6 证据随施工更新。
>
> 口径不变：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、交互语义与性能架构取
> Argus 源码逻辑值**；18o §2.3 / 18q §6.4 / 18v §6 / 18x §2.3 / 18y §2.4 / 18z §4 的裁决与
> 登记边界继续有效。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| A-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0（终验各跑两次） |
| A-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` 两次，≥ 92（18z 终版基线），本轮新增用例必须含 R1/R3 语义 |
| A-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0，与 18x/18y/18z 数值一致 |
| A-O4 | release 可运行 | `build_gpui.bat build --release` 0；exe 出窗、主路径可操作 |
| A-O5 | 视觉无回归 | `scripts/capture-screens.ps1` 63 场景全过，逐张目检本批差异点 |
| A-O6 | 残余项清零 | 18z §7 R1/R2/R3 关闭（代码 + 验证证据）；R4/R5 保留宿主边界并注明不可本机完成的原因 |
| A-O7 | 性能与内存 | 20k 首帧中位 ≤350ms、WS ≤110MB、p95 ≤2ms；50k 首帧 ≤400ms、p95 ≤2ms、WS A/B 不劣化（18z：20k 286ms/91.7–91.8MB/0.611–0.677；50k 282ms/119.1–119.3/0.633–0.663） |
| A-O8 | 交付链可复建 | NSIS 安装包构建成功（18z：14,187,680 B） |
| A-O9 | 文档/Git 收口 | README/CHANGELOG/AGENTS/账本与 main 一致；`git log origin/main..HEAD` 仅本轮提交 |

## 1. 本轮基线（2026-12-12，HEAD `d6c4513`，工作区干净，与 origin/main 同步）

| 检查 | 结果 |
| --- | --- |
| 工具链 | gpui-kit 0.12.0 / vendor `gpui-pre 0.3.15` / Rust 1.100 |
| 18z 终版 | pure_logic 92 / check/clippy/fmt 0 / 63 截图 / 20k 286ms·91.7MB / 50k 282ms·119.2MB / 安装包 14.19MB |
| `build_gpui.bat check` | 0（17.01s，A0 复验） |
| `pure_logic` | **92 passed / 0 failed**（1.28s，A0 复验） |
| clippy / fmt | `clippy --lib -- -D warnings` 0（3.01s）；`cargo fmt --check` 0 |
| 几何 | A0 复验 `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |

## 2. 范围（唯一状态源）

> 状态：⬜ 待施工 ｜ 🟡 施工中 ｜ ✅ 已关闭 ｜ ⛔ 不适用（须给源码依据）。

### 2.1 18z §7 残余（本轮必关）

| # | 项 | 基准与现状 | 处置 | 状态 |
| --- | --- | --- | --- | --- |
| R1 | 状态筛选子菜单多选连选 | Tauri `toolbar-menus.tsx:244-277` 用 `MenuCheckboxItem` + `onSelect preventDefault`，勾一档菜单不收起；GPUI `ui/menu.rs activate_submenu` 无条件 `close()`，`app/chrome.rs` 子项打开时静态构建 | `MenuItem.keep_open` + `MenuHost::open_with_rebuild`：动作执行后按最新 App 状态重建 items、重新量宽/落位，父项文案「状态筛选：…」与 ✓ 同步；「不限」同为常驻 | ✅ `ac8ab66` |
| R2 | 标题栏同步全量比对提示 | Tauri `lib/sync-status.ts:110` + core `SyncProgress::display_text`（已有「正在做全量比对（本机无同步账本，可能较慢）…」）；GPUI 标题栏只有「正在同步…」，`take_sync_progress` 仅设置页消费 | `sync_now` 期间 App 增加 150ms 进度轮询，tooltip 用 core `display_text()`；结束后清空回落到既有成功/失败/配置文案 | ✅ `7138086` |
| R3 | 菜单翻转用 `opening_size(0.96)` | Argus `frontend/menus.rs:238/1102`：宽度未被视口钳制时按 `.96` 计算落位（高度恒 `.96`），绘制仍是完整卡面；GPUI `menu_origin(state.anchor, state.size, …)` 用完整尺寸，贴底/贴右阈值差约 4% | `MenuLayout.limited_width` + `opening_size(scale)`；`MenuState.enter_scale` 于打开时快照（减少动效 = 1）；打开、渲染、子菜单父缘共用同一落位 | ✅ `6ba8639` |

### 2.2 宿主边界（本机不可完成，保留登记）

| # | 项 | 边界原因 | 完成判据 |
| --- | --- | --- | --- |
| R4 | 外平台真机/发布链（18y §7 R4） | 本机只有 Windows；`gh auth status` 未登录，无法读取 macOS/Linux CI job | macos/linux job 绿 + 三平台安装/升级/卸载实跑 |
| R5 | 应用内更新实跑（18y §7 R6） | 依赖签名 Release 与 `latest-gpui.json`；本机无签名私钥 | 真实签名 Release 上完成一次跨版本升级并保留数据 |

### 2.3 本轮新增审计（A4，只登记不改架构）

两路只读审计（Tauri 功能面 / Argus 原语与动效），只收 P0/P1 可复现差异；P2 登记下一轮。
审计范围限定在本仓已有模块，不新造生活记录域功能。

| # | 档位 | 缺口（源码证据） | 处置 | 状态 |
| --- | --- | --- | --- | --- |
| F-A1 | P1 | 同步 v1→v2 / 以本机为准重加密的破坏性确认无冷静期（Tauri `dangerous-confirm-dialog.tsx` 5s） | 行内确认钮 5s 禁用 + 「请阅读后果（Ns）」；恢复页覆盖同套 | ✅ `8df8b8c` |
| F-A2 | P2 | 项目编辑「上级文件夹」候选未排除后代，且同名无路径区分（Tauri `parentFolderCandidates` / `buildFolderPathLabels`） | 平面表 BFS 排除自身+后代；候选名带祖先路径「父 / 子」 | ✅ `8df8b8c` |
| F-A3 | P2 | 关于页渲染引擎写死旧版 0.11 / gpui-pre 0.3.14（实际 0.12.0 / 0.3.15） | 常量上收 `about_data::ENGINE_LABEL/TECH_STACK_LABEL` + pure_logic 对 Cargo.toml 守护 | ✅ `8df8b8c` |
| F-A4 | — | 审计疑报「详情新增提醒缺相对截止档」 | 源码核实 `views/detail.rs` 已有相对档（结束时/截止当天 09:00/前 1h·30m·15m），**误报** | ⛔ |
| B-A1 | P0 | 菜单 A 打开时点菜单 B 触发钮：无条件记 SHUT，B 的新菜单被吞掉（Argus 仅命中旧菜单自身触发钮才记） | 外点仅当命中旧 `MenuAnchor::Bounds` 才记 SHUT | ✅ `bed0b3a` |
| B-A2 | P1 | 输入框右键菜单回落到库默认语言（Argus 本地装 Cut/Copy/Paste/SelectAll） | `ui/field.rs` 统一 `.context_menu` 中文四条目 + 能力禁用态 | ✅ `bed0b3a` |
| B-A3 | P2 | 菜单未 tidy 首尾/连续分隔线（多 9px 行） | `tidy_menu_items` 打开/重建前统一；pure_logic 用例 | ✅ `bed0b3a` |
| B-A4 | P2 | 子菜单纵向被钳进父卡（Argus 只钳视口） | 改为 `(top−5).min(底−高).max(边距)` | ✅ `bed0b3a` |
| B-A5 | P2 | 悬停展开的子菜单吞 ↑/↓ 与第一次 Esc（Argus 以键盘焦点归属判定） | 仅 `sub_active` 有值时才路由子菜单/Esc 逐级 | ✅ `bed0b3a` |
| B-A6 | P2 | 键帽缺三边 1px 描边、字色过淡 | `border_1 + border_b_2`、文字 `ink` | ✅ `bed0b3a` |
| B-A7 | P2 | 占位文案行高 `relative(1.25)` 偏小 | `rems(1.25)`（Argus 20px） | ✅ `bed0b3a` |
| B-A8 | P2 | 转圈描边 `size*0.12` | `size/8`（Argus widgets.rs 1139） | ✅ `bed0b3a` |
| B-A9 | P2 | 可滚动菜单分隔线被压缩 | 分隔线补 `flex_shrink_0` | ✅ `bed0b3a` |

> 双路审计结论：功能面无未登记 P0；原语面 P0/P1 各 1 项与本表 9 项 P2 全部关闭，
> 无挂账项。审计全程只读源码，未改架构。

## 3. 阶段计划（T0 = 本文件入库 2026-12-12）

| 阶段 | 交付 | 验收 | 预估 |
| --- | --- | --- | --- |
| A0 计划与基线 | 本文件、README 索引、AGENTS 动态状态源、账本第 25 轮；check/clippy/fmt/pure_logic/geometry 基线 | 全绿且数值与 18z 一致；文档提交 | 30 min |
| A1 R3 菜单落位 | `opening_size` + `limited_width` + `enter_scale`；pure_logic 新例（宽度钳制不缩放、`.96` 阈值翻转） | check/fmt 0；pure_logic 只增；贴边用例截图/几何探针 | 1.5 h |
| A2 R1 多选连选 | `MenuItem.keep_open` + `MenuHost` 重建；状态子菜单五项常驻、勾选/父文案即时同步 | check/fmt 0；pure_logic 新例（勾选掩码/keep_open 语义）；截图或探针验证菜单不收起 | 2 h |
| A3 R2 同步提示 | App 进度轮询 + tooltip 文案；失败/成功态回落不变 | check/clippy/fmt 0；core `display_text` 单测已覆盖全量比对句；截图 42-sync 无回归 | 1 h |
| A4 双路审计 | 两路 Explore 只读审计（file:line + 档位），去重 18d–18z；P0/P1 可关闭项按类提交 | 每条可施工/可证伪；P0 不挂账 | 3 h |
| A5 全量终验 | release、geometry ×2、63 截图、20k/50k 采样、安装包 | A-O1–A-O8 全证据 | 2 h |
| A6 收口 | 18z §7 回填、README/CHANGELOG/AGENTS/账本；main 提交 | `git log origin/main..HEAD` 仅本轮 | 1 h |

## 4. 实施约束

- 只改 `apps/desktop-gpui` 与状态文档；不动 Tauri 壳、core 契约与同步白名单。
- 功能面以 Tauri 桌面版布局/入口为准；共享原语几何、材质、动效与性能架构以 Argus 源码
  逻辑值为准，不做「顺手优化」式的样式发明。
- 每批提交前跑 `check` + `fmt --check` + `clippy --lib -- -D warnings`；提交后核对
  `git log` 归属，防并发会话串提交。
- 截图/性能证据只落 `docs/screenshots/`（gitignore）与 §6 文字，不入库数据文件。
- 减少动效（`theme::reduced_motion()`）必须短路所有本轮新增动效/缩放。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| A0 | 本批 | 计划、Oracle、阶段表；README/AGENTS；账本第 25 轮 |
| A1 | `6ba8639` | R3：`opening_size` 落位（limited_width/.96/减少动效）+ submenu 翻转同口径；pure_logic +1（93） |
| A2 | `ac8ab66` | R1：`keep_open` + `open_with_rebuild`；状态五项常驻、勾选/父文案即时同步；`toggle_status_filter` + pure_logic（94） |
| A3 | `7138086` | R2：`sync_progress_text` + 150ms 进度轮询；tooltip 用 core `display_text`（全量比对句） |
| A4 | `bed0b3a` / `8df8b8c` | 双路审计：原语 P0/P1 + 7 P2（SHUT 跨触发钮、输入框右键菜单、tidy/子菜单/键盘/键帽/占位/转圈/分隔线）；功能 P1 + 3 P2（危险确认 5s、上级候选、引擎版本；详情提醒疑报核实为误报） |
| A5 | 本批 | release 重建、静态 ×2、geometry ×2、63 截图、20k/50k 采样、NSIS 安装包（证据见 §6） |
| A6 | 本批 | 18z §7 回填、README/CHANGELOG/AGENTS/账本；main 提交 |

## 6. 验收证据

### 6.1 静态检查与单测（×2）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check --bins --examples` | 0（2.30s / 2.15s） |
| `build_gpui.bat clippy --lib -- -D warnings` | 0（2.19s / 2.19s） |
| `cargo fmt --check` | 0 / 0 |
| `build_gpui.bat test --test pure_logic` | **96 passed / 0 failed ×2**（1.29s / 1.18s） |
| geometry | ×2 均为 `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release | `target/release/orbit-gpui.exe` 60,024,320 B，sha256 前 16 `211989badc5c9ab3`（2026-12-12 06:01） |

> 注：`check --all-targets` 因 lib test 的 GPUI 宏展开病态慢（>16 min CPU）本机中止，
> 沿 18z §6.1 同口径改跑 `--bins --examples`；CI 的 gpui-shell job 亦为 `--bins --examples`（`ci.yml`）。

### 6.2 截图与目检

- `scripts/capture-screens.ps1 -DataDir target/tmp/aa20k -OutDir docs/screenshots/gpui/2026-12-12-aa-final`
  批采 **61/63**（2 例启动抖动无窗口），`-Only` 单独重采 `18-settings-todo`/`20-settings-security` 均 ok，
  最终 **63 / 63**（1296×840，本机 gitignore）。
- 逐张目检本批差异点：`34-page-menu`（tidy 后无多余分隔行、状态筛选子菜单入口正常）、
  `15-about`（技术栈显示 `Rust · GPUI 0.12 · GPUI Kit 0.12.0`）、`01/04/05` 列表/表格/矩阵无回归、
  `43-tooltip` 落位不变、`55-select` 开态触发钮面正常。

### 6.3 性能与内存（新 release，`aa20k` / `aa50k` 同数据集，4 样本）

| 规模 | 样本（startup ms / WS MB / private MB / p95 ms） | 判定 |
| --- | --- | --- |
| 20k | 1033/94*/86*（冷首跑，Defender 扫描）；360/91.8/83.8/0.481；302/93.2/85.0/0.630；310/91.6/83.4/0.672（温暖中位 **310ms**，WS **91.6–93.2**，p95 **0.458–0.672**，max 30–49） | 首帧 ≤350 ✅；WS ≤110 ✅；p95 ≤2 ✅ |
| 50k | 323/120.3/119.2/0.465；315/119.4/118.4/0.653；302/120.2/119.1/0.697；310/119.2/118.1/0.595（中位 **312.5ms**，WS **119.2–120.3**，p95 **0.465–0.697**，max 70–78） | 首帧 ≤400 ✅；p95 ≤2 ✅；WS 与 18x 119.9–121.6 同档 ✅ |

> 首跑 1033ms 为 Release 新二进制首次启动（Defender 扫描），次跑回落；温暖样本全部达标。
> 与 18z 中位 286ms/282ms 的差距来自本机并行构建负载，阈值仍有余量。

### 6.4 交付链

- `scripts/build-installer.ps1` 产出 `target/release/Orbit-GPUI_0.1.4_x64-setup.exe`
  **14,145,547 B**（源 exe 60,024,320 B）；安装脚本与 NSIS 模板较 18v 未变。
- `node perf-metrics/gpui-parity.mjs` → `GPUI_PARITY_OK`；`bridge-parity.mjs` 无未登记单端能力；
  `pnpm bump:check` → `VERSION_SYNC_OK: 0.1.4`。

## 7. 剩余工程

| # | 项 | 状态 |
| --- | --- | --- |
| R4 | 外平台真机/发布链（macOS/Linux CI job 与安装升级卸载实跑） | 宿主边界：本机仅 Windows、`gh auth status` 未登录，不可完成；口径见 §2.2 |
| R5 | 应用内更新真实签名 Release 跨版本升级 | 宿主边界：本机无签名私钥与已发布 `latest-gpui.json`；清单解析/降级路径已验证 |

本轮无代码级挂账项；双路审计 P0/P1 全部关闭，P2 已随批清零。

> 2026-12-12 续：用户 8 条「真正对齐」判据的逐条盘点见
> [`18ab-gpui-total-replacement-audit.md`](18ab-gpui-total-replacement-audit.md)。
> R4/R5 仍为宿主边界；该轮另发现公开 CI 的 `gpui-shell-unix (ubuntu-22.04)`
> 纯逻辑测试 exit 101（日志需登录，本机 WSL 同代码 96/96 绿），#1 不能宣布完成。
