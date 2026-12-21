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
| Rune / Rune Kit | 从 `c5cfdca44d` 升级到互联网最新 dev `c43facd477adbae0c5ea95717e046e9df0780620`（2026-12-22 02:18 +1100，自旧 pin +601 提交；含大量 paint/layout/text/runtime 性能提交与 a11y/input 修复） |
| 依赖写法 | 参考 `darkline` / `CodeNomad` / `opencode` / `rune`：`git = "https://github.com/anomalyco/rune"` 固定同一 `rev`，`default-features = false` 按本壳真实消费裁剪特性；本地离线用同 rev worktree path patch |
| 工具链 | Rust 1.99.1（本目录 `rust-toolchain.toml`）；Windows 构建：`TEMP`/`TMP` 指向仓库内绝对路径 + 复用缓存 OpenSSL（`OPENSSL_NO_VENDOR=1`） |
| 功能基准 | `apps/desktop-tauri`（React 19 + Tauri 2，2026-12-19 起只读参考） |
| UI 基准 | 现有 Rune 桌面壳 Apple-inspired 设计令牌（`src/theme.rs`、`src/ui/tokens.rs`、`src/ui/widgets.rs`） |

### 完成判据（Oracle）

1. `cargo fmt --all -- --check`、`cargo check --all-targets --features tooling`、
   `cargo clippy --all-targets --features tooling -- -D warnings` 退出码 0；
2. `cargo test --lib` 全绿且用例数只增不减（基线 238，终验 ≥242）两遍复跑通过；
3. 八门禁通过：`rune-parity`、`ui-entry-parity`、`cross-shell-geometry`、`rune-style-audit`、
   `audit-unbounded --gate`、`oss-parity --gate`、`bump-version --check`、`rune-gate --gate`；
4. Tauri↔Rune 用户可见功能审计发现项全部关闭或明确登记边界，不出现空壳/假交互；
5. 生产 release 可构建（`cargo build --release` 产出可启动 `orbit-rune.exe`），文档/CHANGELOG/账本同步；
6. 每个独立大步骤单独 commit 并推送 `origin/main`，最终 `git status --short` 干净、`HEAD == origin/main`。

### 技术基线核验（本机，2026-12-22）

- 基线测试：修复 MSVC `lib.exe` 的 `TEMP=/tmp` 环境问题后，
  `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` → **238 passed / 0 failed**。
- 上游 API 兼容性：`cargo check --all-targets --features tooling --offline` 在 `c43facd4` 上零 API 适配通过；
  `Cargo.lock` 依赖图无需重解析（仅 rev/关于页版本文案随行更新）。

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

- **Rune 为 dev 分支**：API 可能漂移；本轮已固定 `c43facd4` 并通过全量编译检查，后续升级须单独批次。
- **宿主边界（不伪造闭环）**：真实签名跨版本升级、非 Windows 真机（macOS/Linux keyring/IME/托盘）、读屏/NVDA、
  真实 175% DPI 矩阵、`>200k` 任务快照硬上限、上游 rune-kit 两项硬编码（输入框 boxed 面、菜单 icon16/gap10）
  仍登记为边界；本轮只交付可执行项与静态/无头回归证据。
- **本机环境**：MSVC `lib.exe`/`zstd-sys` 需 `TEMP`/`TMP` 指向仓库内绝对路径；OpenSSL 复用既有缓存；
  测试默认 `--offline --config .cargo/local.toml`，提交清单仍为官方 git rev。

## 四、实施结果（执行中回填）

| 节点 | 状态 | 落地与验证 |
| --- | --- | --- |
| R53-0-1 | 进行中 | 待回填 |
| R53-0-2 | 待开始 | — |
| R53-1-1 | 待开始 | — |
| R53-1-2 | 待开始 | — |
| R53-1-3 | 待开始 | — |
| R53-2-1 | 待开始 | — |
| R53-2-2 | 待开始 | — |
| R53-2-3 | 待开始 | — |
| R53-2-4 | 待开始 | — |
| R53-3-1 | 待开始 | — |
| R53-3-2 | 待开始 | — |
| R53-3-3 | 待开始 | — |
