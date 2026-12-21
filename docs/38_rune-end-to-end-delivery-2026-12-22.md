# 38 Rune 桌面壳端到端全流程交付计划（2026-12-22）

> 触发：用户要求执行完整端到端开发任务（需求分析 → 计划 → 编码 → 验收 → 生产交付）：
> 使用互联网最新 Rune / Rune Kit（允许测试版），先拉取主分支并合并可合并分支，按
> 「功能对齐 → UI 优化 → 性能优化」三阶段拆解原子节点，每大步骤提交并推送 `main`；
> 功能基准为 `apps/desktop-tauri`（只读参考），UI 以现有 Rune Apple-inspired 设计语言为准；
> 最终必须可编译运行、无功能缺失、可投入生产。
>
> 本文件 = 本轮 R53 的阶段计划、验收口径与结果回填的唯一状态源；历史计划与批次见
> [`docs/19`](19_rune-desktop-plan.md) §1–§65、[`docs/36`](36_rune-gpui-optimization-2026-12-21.md)、
> [`docs/37`](37_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md)。

## 一、基线与目标

| 项 | 取值 |
| --- | --- |
| 代码基线 | `main` @ `a48108e8`（`git fetch` 后已是最新；远程仅 `main`，无其他分支可合并） |
| Rune / Rune Kit | 从 `c5cfdca44d` 升级到 `c43facd477adbae0c5ea95717e046e9df0780620`（2026-12-22 02:18 +1100 dev HEAD，自旧 pin +601 提交），终验前再次追新至互联网最新 dev `4093099addc2f708d949d522ac76e7f7194f5a95`（2026-12-22 05:09 +1100：SVG 渐变 LUT / ICC TRC LUT / BlurAtlas 复用 / AAC·Opus 解码表缓存等性能提交） |
| 依赖写法 | 参考 `darkline` / `CodeNomad` / `opencode` / `rune`：`git = "https://github.com/anomalyco/rune"` 固定同一 `rev`，`default-features = false` 按本壳真实消费裁剪特性；本地离线用同 rev worktree path patch |
| 工具链 | Rust 1.99.1（本目录 `rust-toolchain.toml`）；Windows 构建：`TEMP`/`TMP` 指向仓库内绝对路径 + 复用缓存 OpenSSL（`OPENSSL_NO_VENDOR=1`） |
| 功能基准 | `apps/desktop-tauri`（React 19 + Tauri 2，2026-12-19 起只读参考） |
| UI 基准 | 现有 Rune 桌面壳 Apple-inspired 设计令牌（`src/theme.rs`、`src/ui/tokens.rs`、`src/ui/widgets.rs`） |

### 完成判据（Oracle）

1. `cargo fmt -p orbit-rune -- --check`（及改动文件 `rustfmt --check`）、`cargo check --all-targets --features tooling`、
   `cargo clippy --all-targets --features tooling -- -D warnings` 退出码 0（`cargo fmt --all` 会带入路径依赖 `crates/orbit-cmp-ffi` 既有未格式化文件，非本批范围）；
2. `cargo test --lib` 全绿且用例数只增不减（基线 238，终验 ≥242）两遍复跑通过；
3. 八门禁通过：`rune-parity`、`ui-entry-parity`、`cross-shell-geometry`、`rune-style-audit`、
   `audit-unbounded --gate`、`oss-parity --gate`、`bump-version --check`、`rune-gate --gate`；
4. Tauri↔Rune 用户可见功能审计发现项全部关闭或明确登记边界，不出现空壳/假交互；
5. 生产 release 可构建（`cargo build --release` 产出可启动 `orbit-rune.exe`），文档/CHANGELOG/账本同步；
6. 每个独立大步骤单独 commit 并推送 `origin/main`，最终 `git status --short` 干净、`HEAD == origin/main`。

### 技术基线核验（本机，2026-12-22）

- 基线测试：修复 MSVC `lib.exe` 的 `TEMP=/tmp` 环境问题后，
  `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` → **238 passed / 0 failed**。
- 上游 API 兼容性：`cargo check --all-targets --features tooling --offline` 在当前最终 pin `4093099add` 上零 API 适配通过；
  `Cargo.lock` 仅补 `rune-text-types` 依赖（其余依赖图不变，rev/关于页版本文案随行更新）。

## 二、三阶段原子节点计划

> 时间节点为相对本轮启动时刻 `T0` 的估算预算；每阶段验收通过后才进入下一阶段。
> 每节点独立 commit → `git push origin main`。

### 阶段 0 · 基线同步与上游追新

| 节点 | 范围与交付 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| R53-0-1 | 拉取 `main`、检查远程分支；`Cargo.toml` 两处 Rune/Rune Kit rev 升 `c43facd4`；关于页 OSS/诊断版本串同步；README 基线/环境说明；`cargo check --all-targets --features tooling` | 编译 0；版本防漂移单测通过 | `cargo test --lib` 238 全绿；`cargo fmt --check` 0 | T0+0.5h |
| R53-0-2 | 本计划落盘 + docs/README 索引 + 账本开轮 + CHANGELOG 登记 | 文档齐备 | 逐文件提交并推送；工作区干净 | T0+0.7h |

### 阶段 1 · 功能对齐（Tauri 基准，功能第一）

| 节点 | 范围与交付 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| R53-1-1 | **云端孤儿附件逐项勾选**（对齐 Tauri `cloud-unused-attachments-dialog`）：诊断卡逐项复选框/全选-取消全选/已选汇总（项数+体积）；删除已选/全部走 5s 冷静期；删除请求只传勾选 hash + epoch CAS；stale manifest 自动重扫；部分失败/跳过引用文案；删后刷新清单；`logic.rs` 纯函数（体积口径/形态/显示名/最后修改日期）；空态与禁用态 | 新状态/消息/服务链路完整；新增纯函数测试 + headless 渲染/点击用例；行为与 Tauri 同口径 | `cargo test --lib` 全绿（≥242）；`RUNE_PARITY_OK`；无新增白名单 | T0+2.0h |
| R53-1-2 | **字体族设置跨壳对齐**（补齐 `docs/37` U4 缺口）：Rune `Prefs.font_family` + `shared_values`/`apply_shared_values` 镜像；启动恢复并应用到全局 sans 字体；外观页「字体族」输入 + 应用/清除 + help/空态；`theme::set_font_family` 使用 Rune 内置 `Family::intern`（有界排版池）；设置搜索目录/定位补充 | `font_family` 跨壳往返用例；`theme` 纯函数/全局设置用例；外观页输入/清除/搜索命中用例 | `UI_ENTRY_PARITY_OK`；`RUNE_STYLE_AUDIT_OK`；`cargo test --lib` 全绿 | T0+3.0h |
| R53-1-3 | **功能长尾复核**：表格排序方向/分组折叠/项目折叠持久化回归断言；复核 Tauri 设置/诊断/附件/详情入口无遗漏；`undo`/确认链路复核 | 审计记录落 docs/19 §66；缺口补齐或显式登记 | 新增回归用例全绿；`rune-parity` 仅收紧不放宽 | T0+3.7h |

### 阶段 2 · UI 优化（保持既有设计语言）

| 节点 | 范围与交付 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| R53-2-1 | 云端孤儿清单视觉/交互：行 hover/焦点/role/help、复选框对齐、形态/本地副本徽标、显示名截断、窄窗与暗色对比；清单超长时限定高度滚动 | 零 Escape（1280/900×600、亮暗、字号 1/4）；交互元素键盘可达 | headless 渲染/点击用例 + `rune-style-audit` | T0+4.5h |
| R53-2-2 | 外观页字体族行与诊断卡节奏：输入框/按钮间距、空态、设置搜索高亮定位；文案与现有卡片语言一致 | 新增行在 900×600/字号 4 无溢出；搜索可命中并定位 | headless 用例 + 零 Escape | T0+5.2h |
| R53-2-3 | **全字号档布局矩阵**：900×600 + 字号档 0/2/4 覆盖主视图/页面/设置分区，暴露并修复横向逃逸；扩展回归用例 | 矩阵零 Escape；修复项有记录 | 新用例通过；截图目检（如可构建 tooling） | T0+6.2h |
| R53-2-4 | 样式审计扩项（字体族 UI/镜像、云端孤儿逐项选择/汇总/冷静期、布局矩阵守卫）；docs/README 与 CHANGELOG 回填 | `rune-style-audit` 条目增加且全绿 | `RUNE_STYLE_AUDIT_OK` | T0+6.7h |

### 阶段 3 · 性能优化（Rune 技术栈特性）

| 节点 | 范围与交付 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| R53-3-1 | 字体族热路径无锁化：`theme::style()` 以原子指针/长度缓存已 intern 的 `Family::Named`，每帧文本样式零锁/零分配 | 新 API 单测；`style()` 不引入锁读 | 单测全绿；clippy 0 | T0+7.3h |
| R53-3-2 | 设置搜索动态目录缓存：查询非空时不再每帧重建/排序动态索引（诊断表/日志/备份/模板/OSS/更新日志），按查询串 + 数据指纹命中缓存；避免重复分配与排序 | 缓存命中/失效单测；搜索功能与定位不变 | 用例通过；无行为回归 | T0+8.0h |
| R53-3-3 | 性能与生产终验：上游 601 提交收益复核；headless 帧耗时/内存口径可复跑项复测；`cargo build --release` 产物验证；全量测试 ×2、fmt/check/clippy、八门禁；文档/CHANGELOG/账本收口 | 生产 exe 产出并可启动；所有验证命令输出留证 | Oracle 1–6 全部满足 | T0+9.5h |

## 三、风险与边界

- **Rune 为 dev 分支**：API 可能漂移；本轮已固定互联网最新 dev `4093099add` 并通过全量编译检查，后续升级须单独批次。
- **宿主边界（不伪造闭环）**：真实签名跨版本升级、非 Windows 真机（macOS/Linux keyring/IME/托盘）、读屏/NVDA、
  真实 175% DPI 矩阵、`>200k` 任务快照硬上限、上游 rune-kit 两项硬编码（输入框 boxed 面、菜单 icon16/gap10）
  仍登记为边界；本轮只交付可执行项与静态/无头回归证据。
- **本机环境**：MSVC `lib.exe`/`zstd-sys` 需 `TEMP`/`TMP` 指向仓库内绝对路径；OpenSSL 复用既有缓存；
  测试默认 `--offline --config .cargo/local.toml`，提交清单仍为官方 git rev。

## 四、实施结果

| 节点 | 状态 | 落地与验证 |
| --- | --- | --- |
| R53-0-1 | 完成 | `402b41f6`：基线 `git fetch/pull`（仅 main，无其他分支）；上游 rev `c5cfdca44d → c43facd477`（+601 提交）→ 终验前追新至互联网最新 `4093099add`（2026-12-22 05:09 +1100）；`Cargo.lock` 补 `rune-text-types`；关于页/诊断版本串同步 `dev 4093099a`；README 更新 rev 与 Windows TEMP/TMP+OpenSSL 构建说明；`cargo check --all-targets --features tooling` 0 |
| R53-0-2 | 完成 | `515660ed`：`docs/38` 三阶段计划落盘、docs/README 索引、CHANGELOG 与账本开轮 |
| R53-1-1 | 完成 | `f2b2f204`：云端孤儿附件逐项勾选（对齐 Tauri `cloud-unused-attachments-dialog`）：逐项复选框/全选-取消全选/已选汇总、5s 冷静期确认、选中/全部删除按 hash+epoch CAS、stale/部分失败/跳过文案、删后自动重扫；`logic.rs` 体积/形态/显示名/日期/汇总/删除 hash 纯函数；新增 2 类用例（纯函数 + 无头渲染/点击/冷静期/重扫）；**240 passed** |
| R53-1-2 | 完成 | `c9625e3f`：字体族跨壳对齐：`Prefs.font_family` + 共享镜像往返（空串显式清空）；外观页「字体族」输入/应用/清除/回车提交；`theme::set_font_family` 用 `Family::intern` 有界池并接管默认 sans 槽（Mono/Display 不覆盖）；设置搜索目录/元数据/动态目录补充；新增共享往返、外观交互、主题字族用例；**242 passed**；`UI_ENTRY_PARITY_OK` |
| R53-1-3 | 完成 | `2822bff4`：DEV-only 测试数据区（300/1,200/5,000 规模、两步确认、生成/清除、结果提示，release 无入口且 service 返回不可用）；移除 `rune-parity` 两条 `dev_seed_api` 白名单；表格排序方向/分组折叠/项目折叠/字体族持久化回归用例；**244 passed**；`RUNE_PARITY_OK` |
| R53-2-1 | 完成 | `166b3f17`：云端孤儿行 hover 反馈与复选框 tooltip、两行截断保持卡片节奏；新增长文件名/字体族清除钮/DEV 测试数据确认条夹具并验证零 Escape |
| R53-2-2 | 完成 | `166b3f17`/`c9625e3f`：外观页字体族行接入 `field-字体族` 行原语，900×600 字号 0/2/4 矩阵无溢出；搜索可定位「字体族」与开发构建测试数据 |
| R53-2-3 | 完成 | `166b3f17`：900×600 × 字号档 0/2/4 × 全视图/全页面/13 设置分区零横向 Escape（含新行夹具）；新增 `preferences_persist_table_sort_and_collapsed_state` 回归 |
| R53-2-4 | 完成 | `c3904298`：`rune-style-audit` 42→**48/48**（云端孤儿逐项、字体族跨壳/无锁热路径、DEV 测试数据、布局矩阵、搜索缓存 6 项）；clippy `collapsible_if` 修复 |
| R53-3-1 | 完成 | `c9625e3f`：`theme::style()` 字体族热路径无锁（`FONT_FAMILY_PTR/LEN` 原子 Acquire/Release，interned `&'static str`，无锁无分配）；`font_family_applies_to_sans_slot_and_clears` 用例 |
| R53-3-2 | 完成 | `831203cb`：设置搜索命中缓存（查询串 + 动态来源指纹 → 命中列表，单条有界，切分区/清搜索释放）；搜索页每帧不再重建动态目录；缓存复用/数据变化失效/清空用例；**245 passed** |
| R53-3-3 | 完成 | 终验前追新 `853120a0`（Rune/Rune Kit 至最新 `4093099a`）+ 收口提交：fmt（`cargo fmt -p orbit-rune -- --check` 0）、check 0、clippy（tooling）`-D warnings` 0、`cargo test --lib` **245 passed ×2**、八门禁复跑全绿；生产 release **79,917,568 B / sha256 前 16 `61f5ef0c7763481a`**，`perf_probe.py` 真窗启动/退出两跑成功；文档/CHANGELOG/README/账本回填 |

## 五、终验证据（2026-12-22）

- **提交链**：`402b41f6` → `515660ed` → `f2b2f204` → `c9625e3f` → `2822bff4` → `166b3f17` → `831203cb` → `c3904298` → `853120a0`（终验前追新 `4093099a`）→ 本提交；均已推送 `origin/main`。
- **源码检查**：`cargo fmt -p orbit-rune -- --check` 0、改动文件 `rustfmt --edition 2024 --check` 0；
  `cargo check --all-targets --features tooling --offline --config .cargo/local.toml` 0；
  `cargo clippy --all-targets --features tooling --offline --config .cargo/local.toml -- -D warnings` 0。
  说明：`cargo fmt --all -- --check` 会递归格式化路径依赖 `crates/orbit-cmp-ffi/src/lib.rs`（HEAD 既有未格式化文件，非本批改动，不顺手修改），故以 `-p orbit-rune` + 改动文件校验为准。
- **单测**：`cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **245 passed / 0 failed ×2**（基线 238，新增 7 条：云端孤儿纯函数/交互、字体族共享往返/外观交互/主题字族、DEV 测试数据、偏好持久化回归、搜索缓存；终验在最终 pin `4093099a` 上复跑通过）。
- **八门禁**：`RUNE_PARITY_OK`（共享 127 / Tauri 独有 34 / Rune 独有 12；`dev_seed_api` 两条转入共享）；
  `UI_ENTRY_PARITY_OK`（13 分区 / 5 路由 / 20 共享键）；`CROSS_SHELL_GEOMETRY_OK`；
  `RUNE_STYLE_AUDIT_OK（48/48）`；`audit-unbounded --gate` 0 命中；`oss-parity --gate` 通过；
  `VERSION_SYNC_OK: 0.1.5`；`RUNE_GATE_OK（20 项）`（性能基线沿用 R50 真机读数；上游 c43facd4 +601 提交与最新 4093099a 的 SVG/ICC/BlurAtlas/AAC 解码性能提交均已并入本次 release 构建）。
- **功能对齐复核**：`rune-parity` 两侧共享 **127** 项、Tauri 独有 **34** 项全部为数据层/IPC 白名单、Rune 独有 **12** 项全部登记理由；
  `ui-entry-parity` 设置 13 分区 / 顶层 5 路由 / 共享偏好 20 键三壳一致；Tauri 主页面（列表/表格/看板/日历五档/四象限/统计/回收站/详情/设置/周回顾/项目回顾/分诊）、全局搜索、命令面板、批量操作、右键菜单、导入导出、模板/筛选、通知历史、托盘/热键/自启动/单实例/应用内更新在 Rune 壳均已有对应入口与 core 调用，无 P0/P1 功能缺口（宿主边界见下条）。
- **持久化/跨壳回归**：`preferences_persist_table_sort_and_collapsed_state` 覆盖 `table_sort_desc`/`collapsed_groups`/`collapsed_projects`/`font_family` 经 `save_prefs → load_synced → ui_preferences → apply_shared_values` 往返；`font_family` 显式清空写空串镜像。
- **生产构建与冒烟**：`cargo build --release --offline --config .cargo/local.toml` 在最终 pin `4093099a` 上成功（9m42s），`apps/desktop-rune/target/release/orbit-rune.exe` **79,917,568 B（76.22 MiB）**，sha256 `61f5ef0c7763481a60cd11a90f545535c4d36e5f3a2ea5fdaf863edaf666a161`；`perf_probe.py --runs 1` 以 `ORBIT_DATA_DIR=target/tmp/rune-r53-release-data` 真窗启动两跑均成功并正常退出（首跑冷启 startup 6432ms / WS 60.8→159.0MB / idle 0.625s/5s；二跑暖启 1704ms / WS 154.1→152.4MB / idle 1.406s/5s——当时其他会话 cargo/rustc 并发构建占满 CPU，仅作可启动证据，不作性能门禁读数；性能门禁沿用 `rune-gate` 基线）；测试库/日志/设置仅写入 `target/tmp/rune-r53-release-data`，未碰正式数据目录。
- **构建环境**：MSVC `lib.exe` 需 `TEMP/TMP` 指向仓库内绝对路径（否则 `zstd-sys` 报 1104）；OpenSSL 复用缓存 + `OPENSSL_NO_VENDOR=1`；离线构建使用 `.cargo/local.toml` 指向同 rev 本地 worktree（不提交），提交清单仍为官方 git rev。
- **保留边界（不伪造）**：真实签名跨版本升级、非 Windows 真机（macOS/Linux keyring/IME/托盘）、读屏/NVDA、真实 175% DPI 矩阵、`>200k` 任务快照硬上限、rune-kit 上游两项硬编码（输入框 boxed 面、菜单 icon16/gap10）、真机 `perf_interact`/`present_probe` 未入 CI；本轮未重打 NSIS/发布包（性能读数沿用 R50 0.1.4 真机基线；版本 0.1.5）；生产 release 可执行构建与测试数据目录冒烟已验证。
