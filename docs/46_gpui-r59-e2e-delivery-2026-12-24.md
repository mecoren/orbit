# 46 GPUI R59 端到端开发——功能对齐 / 交互缺陷收口 / 热路径优化（2026-12-24）

> **范围**：`apps/desktop-gpui`（GPUI 0.3.0 + GPUI Kit 1.1.0）。以 `apps/desktop-tauri` 为功能唯一基准，
> 严格按「功能对齐 → UI 优化 → 性能优化」三阶段推进；每个独立大步骤提交并推送 `main`。
>
> **上游/分支核查**：`git fetch/pull origin main` 后为 `f315eff6`（已最新）；远端仅有 `main`，
> 无其它可合并分支；工作区干净。crates.io 当前最新发布 `gpui = 0.3.0`（2026-12-09）、
> `gpui-kit = 1.1.0`（2026-12-21），仓内已精确锁版（`=0.3.0` / `=1.1.0`），无 vendor patch，
> 无需升级或降级。

## 一、基线（已实测）

| 项 | 结果 |
| --- | --- |
| 工具链 | cargo/rustc 1.100.1（`rust-toolchain.toml` 1.100） |
| 测试 | `pure_logic` **156 passed**；`workflow` **3 passed**；`ui_behavior` **6 passed** |
| 静态门禁 | `fmt --check` 0；`gpui-parity` 138/23/12；`gpui-gate --gate` 14 项；`gpui-style-audit` **100/100**；`parity-report` **14/14**；`ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded` 0 / `oss-parity` / `bump-version --check` 0.1.5 / `release-artifacts-audit` 全绿 |
| 性能基线 | 复用 `docs/45` R58 终版：20k first_frame 549–640ms、WS 92.4–95.8MB、render p95 0.402–0.452ms；100k WS 126.5MB；present p95 0.57ms / dirty→present 6.27ms |

## 二、审计结论（只读三路）

- **功能审计**：见阶段一节点；已确认 DEV「测试数据」与 Tauri 存在两步确认 + 3s 冷静期差距。
- **UI 审计**：高置信度交互/焦点缺陷 10 项（勾选冒泡、搜索卡片被遮罩关闭、命令面板执行后不归还焦点、
  根层 Esc 被列表导航截胡、详情日期选择器被 348px 卡片裁切、折叠栏回收站绕过 `switch_page`、
  输入框内 j/k/x/space 冒泡、弹层关闭后焦点失联、两段确认焦点记录被覆盖、无障碍名缺口等）。
- **性能审计**：8 条热路径，优先落地 6 条低风险、可单测/可探针验证的项：
  `quick_counts` 逐任务重建边界回归、`stats()` 三次全表扫描 + 逐任务时区换算、搜索逐任务 `to_lowercase`、
  设置页每帧路径/env 查询、每帧重建 `Font`、`format_due_label` 重复时区换算。

## 三、原子节点计划（交付标准 / 验收条件 / 预估）

### 阶段一 · 功能对齐（Tauri 基准）

| 节点 | 内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| F1 | DEV 测试数据两步确认对齐：`dev_seed_confirm` 改「第 1 步说明 → 第 2 步再次确认」，每步 3s 冷静期（Tauri `test-data-confirm.ts` + `DangerousConfirmDialog holdSeconds=3` 同口径）；文案与千分位计数抽纯函数；结果保留行数/耗时提示；release 仍编译期不出现 | 设置·测试数据分区两步确认 + 倒计时禁用 + 取消复位；`logic::dev_seed_confirm_copy` / `format_count` 纯函数与单测 | `pure_logic` 新增用例通过；`cargo check`（dev + release 条件）0；既有测试全绿 | +15min |
| F2 | 持续提醒默认间隔生效：新建/详情抽屉初始化提醒间隔改为读取 `settings::load().constant_interval_ms`（Tauri `getDefaultConstantIntervalMs()` 同口径），设置变更事件到达时同步已打开抽屉 | 设置页改默认间隔后新建 → 详情添加提醒初始档位即为新值；1–60 分钟钳制与 core 一致 | 新增 `logic::default_constant_interval_min` 纯函数用例；`pure_logic` 全绿 | +20min |
| F3 | 开始日期纯日期语义：详情/新建选择开始日期写入前归一为本地零点（Tauri `T00:00:00` 同口径），避免默认 18:00 污染时间轴与重复规则 | 详情/新建开始日期落库为本地零点；截止日期仍保留时分 | 日期工具/详情/新建代码对照；`pure_logic` 全绿 | +15min |
| F4 | 活动历史格式化对齐 Tauri `describeActivity`：补齐全部动作文案、`label`/`target` 拼接、`changes`/`fields` 回退、优先级/状态/完成/收藏/进度/重复规则/位置/长文本格式化；抽出纯函数并接入详情历史行 | 历史行不再出现英文 action ID；标签/评论/附件等显示对象名；字段值本地化 | 新增 `logic::describe_activity` 多分支等价用例；`pure_logic` 全绿 | +35min |
| F5 | 详情提醒快捷档对齐：提醒菜单改调 `logic::quick_datetime_options`（一小时后 / 今天晚些时候 22:00 / 明天 09:00 / 下周 09:00，Tauri 同档） | 详情新增提醒快捷菜单四档完整、今晚为 22:00 | `pure_logic` 既有 `quick_datetime_options` 用例 + check 0 | +10min |
| F6 | 未纳入本轮的功能差距（如实登记不伪造关闭）：详情提醒编辑/自定义换日历 DatePicker、重复规则结束日期与「下次」预览、日期选择器月/年下拉与滚轮翻月、新建描述 Markdown 双态、保存筛选器四个绝对日期字段换选择器 | 在交付报告 §遗留清单逐条列明 Tauri 证据、现状影响与建议实现 | docs/46 回填，不宣称已关闭 | 登记 |

### 阶段二 · UI 优化（保持 Apple-inspired 设计语言与几何基线）

| 节点 | 内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| U1 | 勾选不再冒泡打开详情：列表行勾选格与看板非多选勾选框 `on_click` 首行 `stop_propagation()` | 勾选只切完成态，不触发 `select_task`/详情 | 源码对照 Tauri `stopPropagation`；`cargo check` 0；e2e 勾选路径通过 | +10min |
| U2 | 全局搜索卡片点击不被遮罩关闭：`search-card` 补 `on_mouse_down(stop_propagation)` | 点击结果/卡片不再关闭浮层，结果点击可打开任务 | 源码核对 + 现有搜索/命令面板测试不回归 | +10min |
| U3 | 命令面板执行/打开最近任务后归还根焦点：`execute`/`execute_task` 统一走 `close`（发 `Closed`）后再发动作事件 | 执行切视图/切页/隐藏已完成等后 Ctrl+N/Ctrl+F 仍有效；`FocusSearch` 仍聚焦搜索框 | `CommandEvent::Closed` 宿主焦点路径回归；e2e/手工路径通过 | +15min |
| U4 | 根层 Esc 优先级：有页内弹层时先关弹层，再轮到列表清选区；补齐搜索/详情选择器等关闭分支 | 待办页打开标签/筛选/规划/周回顾/分诊后 Esc 关闭弹层而非只清列表选中 | 根级按键顺序复核；`pure_logic`/`ui_behavior` 不回归 | +25min |
| U5 | 输入焦点守卫补全：`keyboard_nav_ok` 纳入 `capacity_input` 与 `DetailDrawer::has_text_focus` | 详情/子任务/评论/标签/关联/提醒/重复/容量输入框内按 j/k/x/space 不再触发列表操作 | `pure_logic` 既有 Ctrl+Z/焦点用例 + check 0 | +10min |
| U6 | 详情日期选择器提升根级 overlay：从 348px 详情卡片移出到 `OrbitApp` 根层渲染，全窗遮罩且纳入 `page_overlay_open`/Esc 关闭 | 1280 宽详情中点日期弹出 368px 完整卡、不被裁切、不叠出新建抽屉 | `cargo check` 0；几何/截图/到屏 e2e 通过 | +30min |
| U7 | 折叠栏入口统一走 `switch_page`：rail 回收站/统计不再直接赋值 `page` | 首次点 rail 回收站即懒加载真实列表；离开 Stats 释放缓存 | 源码对照 `switch_page` 唯一入口；e2e/手工验证 | +10min |
| U8 | 弹层焦点闭环：标签/筛选/规划/周回顾打开时聚焦自身；分诊/回顾/筛选/标签/规划/周回顾关闭事件在宿主归还根焦点；评论/项目编辑关闭归还根焦点；两段确认保留首次 `confirm_return_focus` | 关闭任一弹层后全局快捷键立即可用；两段确认取消后焦点不落到已卸载 handle | 源码核对 + check 0；键盘主路径手工/e2e 验证 | +30min |
| U9 | 重复规则/日期格等无障碍名补齐（按审计证据逐项，优先键盘可达） | 可 Tab 到达的 chip/按钮有 `Role::Button` + `aria_label` + 选中态 | `ui_behavior`/check 0；样式审计 100/100 | +25min |

### 阶段三 · 性能优化（低风险热路径 + 探针实测）

| 节点 | 内容 | 交付标准 | 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| P1 | `quick_counts` 单遍 + 预计算 `QuickViewBounds`；`matches_quick_view` 仅 Today/Week 惰性构造边界 | 20k/100k 侧栏计数不再逐任务做时区换算，输出与原实现等价 | 新增纯逻辑等价用例；`perf-probe` 复采 | +20min |
| P2 | `stats()` 单遍收口：`next_overdue` 与 `DailyActivityCounter` 并入主循环；`daily_activity` 复用计数器并用快筛跳过远离 7 日窗口的旧任务 | 全表扫描 3 遍 → 1 遍；输出与旧算法等价（含日界/跨日） | `pure_logic` 新增日界/旧任务边界等价用例；check 0 | +30min |
| P3 | 搜索零分配快速路径：新增 `contains_ci`（ASCII/无大小写字符直接 `contains`，否则回退 `to_lowercase`） | 中文/小写标题搜索不再逐任务分配 String；Unicode 语义等价 | 新增多语种等价用例（ASCII/中文/希腊/İ/ß/全角） | +20min |
| P4 | 设置页每帧路径/env 缓存：`resolve_data_dir` 进程级 `OnceLock`、`ORBIT_START_ACCENT_LOCKED` 一次性读取、settings 路径复用 | 停留外观/数据分区无每帧 FS/env 查询 | `perf-probe` 或 trace 复采；相关测试全绿 | +20min |
| P5 | 字体缓存：`theme::fonts` 按字体家族版本 + 字重档缓存 `Font`（ui/display/mono），`set_*` 递增版本失效 | 每帧根节点 `.font()` 不再重建 `Fallbacks` Vec | 现有字体切换用例加缓存失效断言；check 0 | +20min |
| P6 | `format_due_label` 复用已取 `DateTime` 的时区偏移（4→2 次 Local 换算），输出不变 | ±15 天窗口分支不再重复换算 | 现有日期格式化用例全绿 + 等价用例 | +15min |

### 终验（交付标准）

| 节点 | 内容 | 验收条件 |
| --- | --- | --- |
| V1 | 编译与静态检查 | `fmt --check` 0；`cargo check --bins --examples`（含 present-probe）0；`clippy --lib -D warnings` 0 |
| V2 | 测试 ×2 | `pure_logic`（≥156+新增）、`workflow` 3、`ui_behavior` 6 各连跑两遍全绿 |
| V3 | 到屏/几何/门禁 | release `e2e-smoke` 21 步；`check-geometry` OK；`visual-baseline`；`gpui-parity` / `gpui-gate --gate` / `gpui-style-audit` / `parity-report` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded` / `oss-parity` / `bump-version --check` / `release-artifacts-audit` 全绿 |
| V4 | 性能复采 | 重建 release（+ NSIS）；20k `perf-probe` 至少两跑（first_frame/WS/render p95/idle）；与 R58 基线对照并在 docs/46 如实披露环境噪声与边界 |
| V5 | 文档与提交 | docs/46 交付报告、docs/README、CHANGELOG、AGENTS、baselines `$r59Remarks`、账本回填；逐阶段 commit + push main，最终 `HEAD == origin/main`、工作区干净（除并发 WIP 如实说明） |

## 四、不纳入本轮的既有边界（如实登记）

- 非 Windows 真机、真实 150%/175% 物理多屏矩阵、读屏/NVDA 实机、签名升级链：沿用 `docs/45` 边界。
- 官方 gpui 0.3.0 Windows `VSyncProvider` 常驻唤醒导致的 idle CPU 读数：不改上游线程，保持实测披露。
- 拖拽落点外松手残留（看板/时间轴/列表）与复杂无障碍全量补齐：风险/面较大，若本轮时间窗不足则登记到
  docs/46 遗留清单，不伪造关闭。

## 五、交付结果（R59 执行完成）

### 5.1 提交链（main 已推送）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| 阶段一 · 功能对齐 | `e059a102` | 活动历史 `describe_activity` 移植、持续提醒默认间隔读取/同步、开始日期纯日期归一、详情提醒快捷档四档、DEV 测试数据两步确认 + 3s 冷静期、`docs/46` 计划；`pure_logic` 156→**162** |
| 阶段二 · UI 优化 | `a9cd5488` | 勾选止冒泡、搜索卡片点击不关层、命令面板执行归还焦点、根层 Esc 先关弹层、详情日期选择器提升根级 overlay、输入焦点守卫补全、rail 统一 `switch_page`、弹层关闭焦点闭环、两段确认保留首次焦点、重复规则/日期格无障碍名 |
| 阶段三 · 性能优化 | `ec518ecc` | `quick_counts` 单遍、`stats()` 单遍（逾期边界 + 7 日分桶）、搜索无分配快路径、设置页路径/env 缓存、字体线程本地缓存、`format_due_label` 复用偏移、F1 clippy 修正 |

### 5.2 功能对齐明细

- **F1 DEV 测试数据**：`logic::dev_seed_confirm_copy` / `format_count`（Tauri `test-data-confirm.ts` 同口径）；设置页两步确认文案 + 每步 3 秒冷静期禁用确认钮；release 仍编译期不出现；取消/执行均清冷静期状态。
- **F2 持续提醒默认间隔**：`logic::normalize_constant_interval_ms` / `default_constant_interval_min`；`CreateDrawer` 新建/打开/重置与 `DetailDrawer` 初始化/新增提醒均读取 `settings.constant_interval_ms`；`SettingsEvent::TodoPrefsChanged` 实时同步已打开抽屉。
- **F3 开始日期纯日期语义**：新建/详情选择与默认开始日期统一 `start_of_day` 归一到本地零点；截止日期保持时分。
- **F4 活动历史格式化**：`logic::describe_activity` 覆盖 Tauri 全部动作文案、标签 `label`、从属对象 `target`、`changes`/`fields` 回退、优先级/状态/完成/收藏/进度/重复规则/位置/长文本 30 字截断；详情历史行直接消费该纯函数，不再显示英文 action ID。
- **F5 详情提醒快捷档**：提醒菜单改用 `logic::quick_datetime_options`（一小时后 / 今天晚些时候 22:00 / 明天 09:00 / 下周一 09:00），并展示时刻 hint。

### 5.3 UI 优化明细（对照审计发现）

- 列表行 / 看板非多选勾选框 `stop_propagation`，勾选不再误开详情。
- 全局搜索 `search-card` 拦截 `mouse_down`，点击结果/卡片不被遮罩关闭。
- 命令面板 `execute` / `execute_task` 改走统一 `close()` 发 `Closed`，宿主归还根焦点；执行切视图/切页/隐藏已完成或打开最近任务后全局快捷键可用。
- 根层 Esc 顺序重排：`dismiss_page_overlay_on_escape` 先关最上层弹层（帮助/搜索/命令面板/详情选择器/快照选择器/评论/项目编辑/分诊/回顾/周回顾/规划/标签/筛选/新建），无弹层才交给列表清选区与快速添加/搜索兜底。
- 详情日期选择器从 348px 详情卡片移到根级 overlay 渲染，全窗遮罩且纳入 `page_overlay_open`，不再被 `overflow_hidden` 裁切。
- `keyboard_nav_ok` 纳入 `capacity_input` 与 `DetailDrawer::has_text_focus`（标题/描述/子任务/评论/标签/关联/提醒/重复/日期输入全部让位）。
- 折叠条（rail）回收站/统计统一 `switch_page`，回收站首次进入即懒加载并触发离开页清理。
- 标签/筛选/规划/周回顾打开时聚焦自身；分诊/回顾/筛选/标签/规划/周回顾 `Closed` 经 `subscribe_in` 归还根焦点；评论/项目编辑关闭用渲染态转移归还根焦点；两段确认关闭保留首次 `confirm_return_focus`。
- 重复规则模式/星期/结束 chip 与取消/应用补 `role/aria_label/aria_toggled/tab_index`，间隔 ± 补 aria_label；日期格补年月日/农历 aria_label 与选中态。

### 5.4 性能优化与复采

- 代码项：P1–P6 全部落地（见 §三）；`pure_logic` 新增 `contains_ci` 多语种等价、`DailyActivityCounter` 对旧参考实现等价、`special_quick_view_counts`、活动格式化全集、两步确认/计数、默认间隔归一 6 组用例。
- **20k release `perf-probe`（2026-12-24，`target/tmp/perf-20k-fresh`，两跑）**：

| 指标 | R58 终版 | R59 两跑 | 说明 |
| --- | --- | --- | --- |
| first_frame_ms | 640 / 549 | **553 / 585**（中位 569 vs 594.5） | 约 −4%，仍在阈值 750 内；run1 startup_ms 2784 为冷启离群，不计入 first_frame |
| 12s 稳态 WS（ws_late_mb） | 95.8 / 92.4 | **91.0 / 92.2 MB** | ≤128 阈值 / ≤100 内 |
| render p95 | 0.402 / 0.452 ms | **0.496 / 0.499 ms** | 仍 ≤1ms 档（阈值 2ms）；本轮渲染路径小波动，如实披露 |
| render max | 168.263 / 136.460 ms | **26.878 / 23.940 ms** | 长帧峰值显著下降 |
| idle_cpu_s | 0.094 / 0.156 s/5s | **0.094 / 0.156 s/5s** | 同宿主 VSyncProvider 口径，未改上游 |
| scroll_cpu_s | 1.453 / 1.750 s | 1.734 / 1.797 s | 同量级 |

- **产物**：release `orbit-gpui.exe` **37,969,920 B（36.21MiB）** sha256 `25833f6d4b9c42df…`；NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,323,287 B（9.85MiB）** sha256 `5b733cce7b1a339b…`；`INSTALLER_OK` + `RELEASE_ARTIFACTS_OK`。

### 5.5 终验证据

- **编译/静态**：`cargo fmt --check` 0；`cargo check --bins --examples` 0；`cargo check --lib --features present-probe` 0；`cargo clippy --lib -- -D warnings` 0；release 构建 4m49s 成功。
- **测试 ×2**：`pure_logic` **162 passed ×2**；`workflow` **3 passed ×2**；`ui_behavior` **6 passed ×2**。
- **到屏/视觉**：release `e2e-smoke` **21/21 steps ×2** `E2E_SMOKE_OK`；`check-geometry` OK（1280×832 全项）；`visual-baseline` **6/6** `VISUAL_BASELINE_OK maxDistance=6`（实测 dHash 0–4）。
- **门禁**：`gpui-parity` 138/23/12；`gpui-gate --gate` 14 项；`gpui-style-audit` **100/100**；`parity-report` 14/14；`ui-entry-parity`；`cross-shell-geometry`；`audit-unbounded` 0；`oss-parity`；`bump-version --check` 0.1.5；`release-artifacts-audit` OK。

### 5.6 遗留与边界（不伪造关闭）

1. **F6 功能长尾（审计已确认，建议下轮）**：详情提醒编辑/自定义换日历 DatePicker（当前仍为文本输入 + 快捷档）；重复规则结束日期换选择器与「下次触发日期」预览；日期选择器月/年下拉与滚轮翻月；新建任务描述 Markdown 双态预览；保存筛选器四个绝对日期字段换 date-only 选择器与非法输入阻断。
2. **UI 审计 P2**：拖拽落点外松手时时间轴预览/起点、看板/列表插入线可能残留（根级 `mouse_up` 清理与 `on_drop` 顺序需真机验证后再改，本轮未动）；项目编辑色板/回顾节奏档、禁用态 toggle 的完整无障碍语义仅做了重复规则/日期格部分；详情/项目编辑等复杂弹层的 roving tabindex 未做。
3. **既有宿主边界**：非 Windows 真机、真实 150%/175% 物理多屏矩阵、读屏/NVDA 实机、签名升级链；官方 gpui 0.3.0 Windows `VSyncProvider` 常驻唤醒口径 idle CPU 2–3%；release 首帧仍高于历史干净基线 487ms（本轮 553/585ms，阈值 750ms 内）。
4. **并发仓库**：提交期间远端出现 NSH R76 提交 `465da1f8`，已 `rebase --autostash` 合入后推送；本批只改 `apps/desktop-gpui` 与文档，不触碰 NSH 文件。
