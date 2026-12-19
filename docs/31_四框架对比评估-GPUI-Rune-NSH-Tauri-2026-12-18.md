# 31 GPUI / Rune / NSH / Tauri 四框架系统性对比评估（2026-12-18）

> 范围：本仓桌面四壳 `apps/desktop-tauri`（Tauri 2 + React 19）、`apps/desktop-gpui`（GPUI 0.3.0 + gpui-kit 1.0.0）、
> `apps/desktop-rune`（Rune + Rune Kit，R42 / `78e03cdc`）、`apps/desktop-nsh`（Native Shell 0.10 nightly + 纯 `nsh` / `nsh/base`）。
> 移动端 Flutter 与 `apps/mobile-cmp` 不在评分范围内。
>
> 目的：在 [`docs/30`](30_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-17.md) 的 19 项（UI 6 + 功能 7 + 性能 6）、
> 1–10 分锚点框架上，补齐**逐项权重、100 分制折算、四段评分表结构与可复算规则**，并刷新 2026-12-18 的当前证据。
> `docs/22` 保留历史原样；`docs/30` 中 NSH 仍按 0.9/无 Mica/无虚拟化/29 用例/18.1 MB 的旧口径，**已被本报告更正，以本报告为准**。
>
> 证据等级：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计文档/门禁输出/源码核查；**C** = 官方文档/架构能力推断。
> 关键指标缺失时按「缺失」处理（不编造读数、不把「计划已写」当成「已经实现」）。
>
> 快照说明：HEAD = `7af10dc5`（2026-12-18 NSH Apple-inspired 设计体系提交）；同日本机工作区还包含
> GPUI / Rune / NSH 的 Apple-inspired 未提交改动与 Rune R42（见 `.goal-loop-ledger.md` 第五十六/五十七轮、`docs/19 §53`）。
> 本报告把它们作为「当前工作区状态」记录，并在文末单列未提交/边界项；Tauri 壳未参与本轮 Apple 风格重构。
>
> 后续更新（2026-12-19）：Rune R44（[`docs/19 §54`](19_rune-desktop-plan.md)）已将上游升至 `79686255`，
> 关闭本报告 R-P1-2 的「开关 17×14 非等比按压」与 R-P2-1 的 Apple 令牌审计项（`rune-style-audit.mjs` 28/28），
> 并修掉全表面 772 处布局 Escape；Windows AMD 驱动 GPU idle CPU 仍高，维持 CpuPainter 默认 + `ORBIT_RUNE_GPU=1` 可选。
> 再更新（2026-12-19，R45，[`docs/19 §55`](19_rune-desktop-plan.md)）：上游升至 `9442f6c11`（+40 提交），
> 关于页版本账本修复、设置搜索动态行索引、900×600/高 DPI 全表面零 Escape（表格/列表/统计/日历自适应），
> 并收口看板固定列/隐藏已完成默认/快速添加项目归属/同步恢复跳转/测试连接令牌/列表 Space 语义等 Tauri 对齐缺口；
> Windows AMD GPU idle 仍高（1.359s/5s·WS 289.4MB）维持 CpuPainter 默认与 GPU 逃生开关。

## 一、填写说明（模块 1）

### 1.1 评分对象与使用场景

本项目是**本地优先、端到端加密的桌面待办应用**：用户日常在 Windows 上完成「打开 → 列表/日历/看板/详情 → 快速添加（中文输入）→
同步/备份」主路径，持有 20k 量级任务库并期望向 50k/100k 扩展。四壳共用 `crates/orbit-core`（同一 SQLCipher 数据目录、同一同步/备份协议），
所以业务正确性不是壳层差异的主要来源，差异集中在**壳层表达、系统集成、交付链与运行时成本**。

### 1.2 评分口径与计算规则

1. **维度**：UI 表现力（30%）、功能覆盖（40%）、运行时性能（30%），共 19 个细分项（6 + 7 + 6）。
2. **原始分**：每个细分项按 §2.3 的可数锚点落 **1–10 整数分**；维度内「原始均分」= 该维度细项原始分的算术平均（保留两位小数）。
3. **权重**：按 §3 的逐项权重（总和 100%）分配；权重按「用户日常使用优先级」设定，不以框架名气或实现难度赋权。
4. **折算分**：`折算分 = 原始分 ÷ 10 × 权重占比 × 100`（等价于 `原始分 × 权重占比 × 10`），即该项在 100 分制中的贡献。
5. **维度折算**：维度内各细项折算分求和（UI 满分 30、功能满分 40、性能满分 30）。
6. **总得分**：三维折算分求和（满分 100）；展示保留两位小数，**总分由未舍入分项直接求和后再四舍五入**，因此分项显示值相加可能有 ±0.1 舍入差。
7. **可比性红线**：
   - 启动口径：Tauri 为「进程启动 → 主窗可见」，GPUI/Rune 为「首帧/窗口可见」；只用于方向性比较，不直接相除。
   - 内存口径：Tauri 为 `orbit.exe` + WebView2 子进程树 WS；GPUI/Rune/NSH 为单进程 WS。
   - `p95`：Tauri / NSH 无同口径 render p95，**按「关键指标缺失」封顶 6 分**；Rune 的 input→present p95 含 60 Hz 等待，不与 GPUI render p95 等值。
   - NSH 无 20k/50k/100k 数据集读数；其旧包空库启动/RSS/4s 累计 CPU 只作代理证据，不能当 20k 正式读数。
8. **2026-12-18 相对 `docs/30` 的重评点**（只在新证据跨档时改分，其余沿用 `docs/22 §13.2` 终评整数分以便纵向可比）：
   - **Rune P3：9 → 7**。R42 起 Windows 真窗口默认从 GPU Mica 路径回退到 CpuPainter（`opaque + CpuFirst::Only + wheel_glide(false)`），
     `perf_interact` 20k update p95 变为 scroll 9.58 ms / tapBoard 11.46 ms / tapList 17.35 ms / openTask 12.10 ms；
     旧的 at-rest scroll 0.126–0.357 ms 不再是生产默认路径读数，按「滚动 update p95 ≤12 ms、但 tapList 17.4 ms 超 60 Hz 预算」落 7。
   - **NSH P5：8 → 6**。nsh 0.10 nightly 重建包归档为 32,301,875 B（32.3 MB），不再满足 `≤20 MB` 的 8 档（旧 18.1 MB 是 0.9 runner 的旧包），
     落在 `≤40 MB` 的 6 档；同时它只是便携 zip（`.iss` 未编译），安装器缺口在 F4 扣分。
   - **NSH 事实刷新**：nsh 0.10 nightly（`cff5125`）已接 Windows 11 Mica（`backdrop: "window"`）、应用自绘 46×32 窗口钮、`setFontScale` 五档字号、
     任务列表与表格 `List` 虚拟化、33 条无头用例 ×2、13 设置分区、Apple-inspired 设计体系；但 **20k/首帧/5s 空闲/p95 仍缺失**，
     仍缺时间轴/周日历/年视图/议程/周回顾/Logbook/分诊/命令面板、OSS/后台备份调度/节假日流式/农历、签名安装器与更新密钥。
   - **新增跨壳风险**：当前工作区 GPUI/Rune/NSH 已切到 Apple-inspired token，Tauri 仍保留 `docs/04` 旧规格；几何门禁仍全绿，
     但四壳视觉语言出现临时漂移（列入 §4.7 优化计划，不改变「UI 表现力」能力分）。

### 1.3 四段结构对照

本报告严格包含四段：§一 **填写说明** → §二 **评分维度定义与量化标准** → §三 **权重分配依据** → §四 **评分结果汇总**
（逐项折算明细、总评表、分维度结论、逐项依据、官方特性交叉印证、最优适用场景、优化计划表）。

## 二、评分维度定义与量化标准（模块 2）

### 2.1 统一 1–10 分判定规则（全部 19 项共用）

| 分值 | 判定规则（须同时满足证据等级） |
|---:|---|
| 10 | 本机同口径实测达到或优于参考基线一个档位，无已知功能/平台/交付缺口；A 级证据 |
| 9 | 主路径全面对齐，仅剩 1 项已登记 P2 或宿主边界；A/B 级证据 |
| 8 | 主路径对齐，存在 2–3 项 P2，或 1 项 P1 但已有明确绕行；A/B 级证据 |
| 7 | 主路径可用，但存在 1 项关键缺口（如签名更新未实跑、>50k 截断、关键指标缺失）；A/B 或 A/B+C 级证据 |
| 6 | 只覆盖部分主路径，关键场景需要回退到其他壳/其他路径，或缺失 2+ 项关键指标/主视图；B 级证据 |
| 5 | 功能基线可用，但差距明显，不能作为主壳 |
| 4 | 大量主路径缺失，仅能演示 |
| 3 | 原型级，核心链路未闭环 |
| 2 | 零星能力 |
| 1 | 未实现/不可用 |

### 2.2 维度与细分项定义（19 项）

| 维度 | 编号 | 细分项 | 定义（本项目口径） | 量化证据来源 |
|---|---|---|---|---|
| UI 表现力（30%） | U1 | 几何/像素一致性 | 1280×832 主窗口、标题栏 48、动作行 32、状态栏 31、侧栏 184/折叠 48、详情 348、行高 30、表头 34、设置行 68 等几何；高 DPI 与响应式 | 跨壳几何门禁、几何断言、场景/DPI 截图 |
| | U2 | 原语/组件完整度 | 共享原语层覆盖与一次性样式/手搓控件残留 | 原语文件/行数/导出、页面样式审计、P2 清单 |
| | U3 | 动效/交互反馈 | 弹层/菜单/页面入退场、焦点安全、键盘可达、减少动效 | 动效时长/行为测试、交互探针、源码核查 |
| | U4 | 主题/DPI/字体 | 亮暗/自定义主题、字体家族/字号/字重/状态栏字号、Mica/材质、共享偏好键、DPI 矩阵 | 20 偏好键门禁、主题 token、DPI 截图/断言 |
| | U5 | 复杂视图表现力 | 列表/表格/看板/日历五档/四象限/统计/时间轴/周回顾/Logbook/分诊/规划/搜索/命令面板/设置等 | 视图文件数、入口门禁、`ui-entry-parity`、截图 |
| | U6 | 文本/IME/无障碍 | 中文 IME 组合输入、UIA/读屏树、键盘语义 | UIA 探针、IME 实测、无头可访问性查询 |
| 功能覆盖（40%） | F1 | 业务命令覆盖 | 对齐 Tauri `orbit-core` 命令面，白名单外无缺口，P0=0，P1 缺口计数 | `gpui-parity` / `rune-parity` / `nsh-parity` |
| | F2 | 页面/入口覆盖 | 5 顶层路由 + 13 设置分区 + 全部弹层/二级入口 | `ui-entry-parity`、源码路由/设置分区 |
| | F3 | 系统集成 | 托盘/通知/全局热键/单实例/自启/文件对话框/静默启动/退出模式，真机注册验证 | `nsh.json`、系统插件/原生 API、真机验证记录 |
| | F4 | 发布/更新/安装 | 安装包、更新清单、签名校验、真实跨版本升级、CI/发布作业 | `release.yml`、`latest-*.json`、安装器/升级记录 |
| | F5 | 数据安全/配置 | core SQLCipher/PBKDF2 600k/AES-256-GCM；主密码、同步密钥、凭据库/CEK、共享偏好隔离与原子写 | 源码、门禁、文档记录 |
| | F6 | 平台覆盖 | Windows/macOS/Linux 真机验证、构建/CI 与交付审批 | 真机记录、CI job、发布脚本 |
| | F7 | 测试/自动化 | 单测、无头交互、e2e、视觉/几何、性能门禁、CI 接入 | 测试命令输出、CI 配置、门禁脚本 |
| 运行时性能（30%） | P1 | 20k 启动/首帧 | 20k 数据集冷/暖启动到窗口可见或可交互首帧 | `perf_probe`、`gpui-gate`、`rune-gate`、`ab-probe` |
| | P2 | 20k 稳态内存 | 20k 数据集启动后 6s/12s 稳态 WS（Tauri 为进程树） | 同 P1 探针/基线 JSON |
| | P3 | 滚动/渲染 p95 | 滚动/交互更新或渲染帧 p95；无同口径数据视为关键指标缺失 | `ORBIT_FRAME_TRACE`、`perf_interact`、源码虚拟化核查 |
| | P4 | 空闲 CPU | 首帧后稳态 5s 空闲窗口 CPU 时间 | 探针（`s/5s`） |
| | P5 | 安装包体积 | NSIS/DMG/AppImage/zip 或可交付包体（代理证据需标注） | 构建产物字节数/门禁 |
| | P6 | 大数据扩展 | 50k/100k 首帧、内存、快照不截断、列表虚拟窗/分页 | 大库探针、快照探针、源码 |

### 2.3 分项判定锚点（每个分值对应规则）

#### UI 表现力（6 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| U1 | 几何/像素一致性 | 10 项几何 + 64 场景 + 亮暗 + 150% + 175% + 跨壳门禁 | 主几何门禁全过 + 1280×832/150% 场景，无 175% 全矩阵 | 主几何断言通过，无跨壳门禁/无高 DPI 矩阵 | 主几何对齐但有可见布局残差 | 仅大块布局对齐 | 仅窗口尺寸对齐 | 未对齐 |
| U2 | 原语/组件完整度 | 所有页面只用共享原语，无一次性样式 | ≥95% 页面走原语，1–2 项 P2 | ≥90%，3–5 项 P2 | ≥80% 或存在关键控件手搓/无审计门禁 | 60–80% | <60% | 无原语层 |
| U3 | 动效/交互反馈 | 所有弹层/菜单/页面有入退场 + 减少动效 + 键盘焦点安全 | 1–2 项 P2 | 3–5 项 P2 | 关键弹层/菜单缺动效或平台回退打断动效/材质 | 仅基础 hover/press + 局部 transition | 无统一动效 | 无 |
| U4 | 主题/DPI/字体 | 亮暗 + 自定义 + 字体三轴 + Mica + 175% 验证 + 共享键 | 亮暗 + 自定义 + 字体三轴，无 175% | 亮暗 + 字体/缩放档位 + 自有/共享偏好，无 175%/无跨平台全验 | 仅亮暗 | 仅跟随系统 | 单主题 | 无 |
| U5 | 复杂视图表现力 | Tauri 全部视图（含 logbook/timeline/triage/weekly review/plan day）+ 交互 | 全部主视图 + 1 项长尾 | 全部主视图，2 项长尾 | 缺 1 个主视图 | 缺 2 个以上主视图 | 仅列表/看板 | 仅列表 |
| U6 | 文本/IME/无障碍 | 三平台 IME + 三平台读屏 | Windows UIA + IME 实测（或 WebView 同口径已知） | 仅 UIA 探针 | 键盘可达 + 非稳定 IME 探针 | 基础输入 + accessibilityLabel/role，无 OS 级验证 | 输入可用但无验证 | 不可用 |

#### 功能覆盖（7 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| F1 | 业务命令覆盖 | Tauri 独有 0 项 | 仅白名单形态差异，P0=0 | 1–2 项 P1 缺口 | 3–5 项 P1 缺口 | 半数主路径 | 仅 CRUD | 只读 |
| F2 | 页面/入口覆盖 | 5 路由 + 13 设置分区 + 全部弹层 | 同左，深度差 1 项 | 缺 1 个入口/分区 | 缺 2 项二级入口 | 缺 3 项以上 | 仅主列表 | 仅单页 |
| F3 | 系统集成 | 托盘/通知/热键/单实例/自启/文件对话框，三平台 | 全部 Windows 真实验证 | 1 项缺失或部分 | 2 项缺失或真实注册未验证 | 仅托盘 | 仅通知 | 无 |
| F4 | 发布/更新/安装 | 三平台签名 + 真实跨版本升级 | 三平台接线 + Windows 真实升级 | Windows 安装包 + 更新清单 + 发布作业，签名升级未跑 | 仅 NSIS/清单接线但签名升级未跑、CI 未绿 | 仅便携包/脚本，安装器未编译、清单未签名 | 仅构建 | 无安装包 |
| F5 | 数据安全/配置 | 加密配置 + 三平台凭据库 | Windows CEK/凭据库 | Windows only，mac/Linux 降级或配置存库 | 仅有 core 加密 | 部分配置明文 | 仅主密码 | 无 |
| F6 | 平台覆盖 | 三平台真机验收 | 三平台 CI 绿 + Windows 真机 | Win 验证 + 三平台接线（CI 有缺口） | 仅 Windows 验证/单平台打包 | 仅 Windows 构建 | 单平台实验 | 无 |
| F7 | 测试/自动化 | 单测 + e2e + 视觉 + 性能门禁 | 单测 + e2e/无头工作流 + 性能 + 对齐门禁 | 单测 + 无头交互 + 性能 + 多门禁 | 单测 + 冒烟/parity，缺几何/视觉/DPI/e2e/性能 CI | 仅单测 | 仅手动 | 无 |

#### 运行时性能（6 项，阈值锚）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| P1 | 20k 启动/首帧 | ≤250 ms 且无已知缺口 | ≤550 ms | ≤700 ms | ≤1200 ms 或关键指标缺失 | ≤1800 ms | ≤2500 ms | >2500 ms |
| P2 | 20k 稳态内存（进程树/壳进程） | ≤100 MB | ≤130 MB | ≤180 MB | ≤260 MB 或关键指标缺失 | ≤390 MB | ≤500 MB | >500 MB |
| P3 | 滚动/渲染 p95 | ≤1 ms | ≤4 ms | ≤8 ms | ≤12 ms | ≤16.7 ms 或同口径指标缺失 | ≤33 ms | >33 ms |
| P4 | 空闲 CPU | ≤0.05 s/5s | ≤0.2 s/5s | ≤0.5 s/5s | ≤1.5 s/5s 或缺失 5s 口径 | ≤3 s/5s | ≤5 s/5s | >5 s/5s |
| P5 | 安装包体积 | ≤10 MB | ≤15 MB | ≤20 MB | ≤30 MB | ≤40 MB | ≤50 MB | >50 MB |
| P6 | 大数据扩展 | 100k 验证 + ≤150 MB + 无截断 + 首帧可用 | 100k 验证 + ≤240 MB + 无截断 | 50k 验证 + 100k 快照不截断 | 50k/100k 探针已做但启动读数待干净复采 | 仅 20k/20k+ 无实测 | ≤10k | <10k |

> 缺指标落档原则：P1/P2/P4 缺失 20k/5s 数据落 7（关键指标缺失）；P3 缺失同口径 p95 落 6；P6 无 20k+ 实测落 6。
> 这是「缺失上限分」，**不代表实测已追平 Tauri**。

## 三、权重分配依据（模块 3）

### 3.1 维度权重（总和 100%）

| 维度 | 权重 | 分配依据（结合本项目实际使用优先级） |
|---|---:|---|
| UI 表现力 | 30% | 每天打开即见：布局几何、主视图、中文输入与主题直接影响使用；动效/DPI 是体验增益，故低于功能与性能。 |
| 功能覆盖 | 40% | 待办应用首先要「功能齐全且可靠」：业务命令、页面入口、系统集成、同步备份安全与发布闭环是能否成为日常主壳的硬门槛；权重最高。 |
| 运行时性能 | 30% | 20k 日常库 + 50k/100k 扩展目标下，启动、内存、滚动和空闲 CPU 是桌面常驻应用的核心成本；包体与 100k 极端场景次之。 |

### 3.2 逐项权重（19 项，总和 100%）

| 维度 | 编号 | 细分项 | 权重 | 分配依据 |
|---|---|---|---:|---|
| UI（30%） | U1 | 几何/像素一致性 | 6% | 布局错位每天可见；但几何只是视觉基础，部分被 U2/U5 承接。 |
| | U2 | 原语/组件完整度 | 5% | 决定一致性与维护成本，用户感知间接。 |
| | U3 | 动效/交互反馈 | 4% | 增量体验，不能凌驾于功能/性能。 |
| | U4 | 主题/DPI/字体 | 4% | 中文可读性与显示适配；多为设置一次、长期受益。 |
| | U5 | 复杂视图表现力 | 6% | 列表/日历/看板/统计/回顾是每天的主要工作面，缺失视图直接损失功能。 |
| | U6 | 文本/IME/无障碍 | 5% | 中文快速添加/搜索/详情输入是高频刚需，且无障碍是可用性底线。 |
| 功能（40%） | F1 | 业务命令覆盖 | 9% | 单项最高：业务能力缺失无法用其他维度弥补，是四壳对齐的核心。 |
| | F2 | 页面/入口覆盖 | 6% | 决定「能否在主路径上不切壳」；13 设置分区/5 顶层路由是完整度硬指标。 |
| | F3 | 系统集成 | 6% | 托盘/通知/热键/单实例/自启决定桌面常驻与低摩擦日常使用。 |
| | F4 | 发布/更新/安装 | 6% | 正式发行硬门槛（签名、升级、安装器）；日常使用频率低但缺了不能交付。 |
| | F5 | 数据安全/配置 | 5% | 本地加密/同步/凭据是本地优先产品底线；四壳共用 core，差异主要在壳层配置存储。 |
| | F6 | 平台覆盖 | 4% | 长期三平台目标；当前日常使用以 Windows 为主，故权重次之。 |
| | F7 | 测试/自动化 | 4% | 防回归与持续交付保障，属工程侧支撑。 |
| 性能（30%） | P1 | 20k 启动/首帧 | 6% | 每天启动若干次，直接感知。 |
| | P2 | 20k 稳态内存 | 6% | 桌面常驻进程，决定多任务与低配机器可用性。 |
| | P3 | 滚动/渲染 p95 | 5% | 大列表/日历滚动流畅度，日常高频但短时。 |
| | P4 | 空闲 CPU | 5% | 常驻托盘时的电量/风扇/后台负担。 |
| | P5 | 安装包体积 | 3% | 下载安装频率低，但影响分发门槛。 |
| | P6 | 大数据扩展 | 5% | 50k/100k 余量保障未来增长；当前日均数据量低于 20k，故略低于 P1/P2。 |
| **合计** | | | **100%** | 6+5+4+4+6+5 + 9+6+6+6+5+4+4 + 6+6+5+5+3+5 = 100 |

> 权重是「本项目用户优先级」参数，不是框架固有属性。若调整权重，只改本表与 §4.1 的折算列即可重算总分，原始分档规则不变。

## 四、评分结果汇总（模块 4）

### 4.1 逐项原始得分、权重与折算明细

> 单元格格式：**原始分 / 折算分**（折算分满分 = 该细项权重×10，如 U1 6% → 满分 6.0）。四列顺序：Tauri / GPUI / Rune / NSH。

| 编号 | 细分项 | 权重 | Tauri | GPUI | Rune | NSH | 依据摘要（详见 §4.4） |
|---|---|---:|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 9 / 5.40 | 9 / 5.40 | 8 / 4.80 | 8 / 4.80 | Tauri 规格源；GPUI/Rune 10 项跨壳几何全过；NSH 主场景断言过但未入跨壳门禁 |
| U2 | 原语/组件完整度 | 5% | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | 7 / 3.50 | Tauri shadcn/Radix；GPUI gpui-kit 1.0.0；Rune 3 项硬编码；NSH 自建 kit 但页面仍一次性样式 |
| U3 | 动效/交互反馈 | 4% | 8 / 3.20 | 9 / 3.60 | 7 / 2.80 | 6 / 2.40 | GPUI 167ms 双向遮罩/焦点；Rune 图标动效但回退打断；NSH 仅 hover/active + 局部 transition |
| U4 | 主题/DPI/字体 | 4% | 9 / 3.60 | 8 / 3.20 | 8 / 3.20 | 8 / 3.20 | Tauri/GPUI/Rune 20 共享键；GPUI 150%/Rune 非 Win 边界；NSH Mica+字号五档但自管偏好、无 DPI 矩阵 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | 6 / 3.60 | Tauri 28 视图；GPUI 20 视图；Rune 14 视图五档日历；NSH 仅列表/表/看板/月历/四象限/统计等 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 7 / 3.50 | 6 / 3.00 | Tauri WebView2（C）；GPUI UIA 20 复选框 + IME「你好」；Rune UIA 探针/IME 不稳；NSH 无 OS 级验证 |
| F1 | 业务命令覆盖 | 9% | 10 / 9.00 | 9 / 8.10 | 9 / 8.10 | 8 / 7.20 | Tauri 187 命令参考；三壳 parity 各 131/121/117 共享；NSH 缺 OSS/后台备份/节假日流式 |
| F2 | 页面/入口覆盖 | 6% | 10 / 6.00 | 9 / 5.40 | 9 / 5.40 | 7 / 4.20 | ui-entry-parity 13/5/20 全 OK（GPUI/Rune）；NSH 13 分区但缺多个二级入口 |
| F3 | 系统集成 | 6% | 10 / 6.00 | 9 / 5.40 | 8 / 4.80 | 7 / 4.20 | Tauri 插件全；GPUI 六项 Windows 验证；Rune 缺少非 Win 凭据/真机；NSH 代码全但真实注册未验 |
| F4 | 发布/更新/安装 | 6% | 10 / 6.00 | 7 / 4.20 | 8 / 4.80 | 6 / 3.60 | Tauri 三平台签名更新参考；GPUI/Rune 真实签名升级未跑；NSH 便携 zip、安装器未编译、清单未签名 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | 8 / 4.00 | 共用 core 加密；Tauri/GPUI 系统凭据库；Rune Windows keyring only；NSH 凭据存 SyncConfigRepo |
| F6 | 平台覆盖 | 4% | 9 / 3.60 | 7 / 2.80 | 7 / 2.80 | 7 / 2.80 | Tauri 三平台发布；GPUI/Rune Windows 验证 + 跨平台接线；NSH 仅 Windows |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | 9 / 3.60 | 8 / 3.20 | 7 / 2.80 | Tauri 839 vitest+86 e2e；GPUI 146×2+workflow+门禁；Rune 170×2+七门禁；NSH 33×2 但门禁面窄 |
| P1 | 20k 启动/首帧 | 6% | 5 / 3.00 | 8 / 4.80 | 9 / 5.40 | 7 / 4.20 | Tauri 1309–2464ms；GPUI 497–631ms（中位 595）；Rune warm 192/195ms；NSH 无 20k 读数 |
| P2 | 20k 稳态内存 | 6% | 5 / 3.00 | 9 / 5.40 | 9 / 5.40 | 7 / 4.20 | Tauri 359–472MB 进程树；GPUI 98.3–120MB；Rune 122.4–122.7MB；NSH 无 20k 读数 |
| P3 | 滚动/渲染 p95 | 5% | 6 / 3.00 | 10 / 5.00 | 7 / 3.50 | 6 / 3.00 | GPUI render p95 0.49ms；Rune CPU 路径 scroll update p95 9.58ms、tapList 17.35ms；Tauri/NSH 无同口径 p95 |
| P4 | 空闲 CPU | 5% | 8 / 4.00 | 10 / 5.00 | 9 / 4.50 | 7 / 3.50 | Tauri 0.18–0.43 s/5s；GPUI 0.016–0.047；Rune 0.0×3；NSH 无 5s 空闲口径 |
| P5 | 安装包体积 | 3% | 8 / 2.40 | 9 / 2.70 | 8 / 2.40 | 6 / 1.80 | Tauri exe 16.3MB 无安装包（C）；GPUI NSIS 13.8–14.5MB；Rune 18.6MB；NSH zip 32.3MB |
| P6 | 大数据扩展 | 5% | 7 / 3.50 | 9 / 4.50 | 8 / 4.00 | 6 / 3.00 | Tauri 50k/100k 探针待干净复采；GPUI 100k 172–181.6MB；Rune 50k 验证/100k 快照不截断；NSH 无 20k+ 实测 |
| **合计** | | **100%** | **84.20** | **88.00** | **82.00** | **69.00** | 分项折算分求和（未舍入直加） |

### 4.2 总评表（按要求的维度汇总格式）

| 维度（权重） | 指标 | Tauri | GPUI | Rune | NSH | 相对 Tauri 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| UI 表现力（30%） | 6 项原始均分 / 折算 | 8.83 / 26.60 | 8.83 / 26.60 | 7.83 / 23.70 | 6.83 / 20.50 | GPUI 全面对齐+局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显 |
| 功能覆盖（40%） | 7 项原始均分 / 折算 | 9.57 / 38.70 | 8.43 / 34.00 | 8.14 / 33.10 | 7.14 / 28.80 | GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距 |
| 运行时性能（30%） | 6 项原始均分 / 折算 | 6.50 / 18.90 | 9.17 / 27.40 | 8.33 / 25.20 | 6.50 / 19.70 | GPUI / Rune 全面超越；NSH 证据不足，无法判定对齐或超越（6.50 均分含缺失指标上限分） |
| 100 分制总分 | 加权求和 | **84.20** | **88.00** | **82.00** | **69.00** | 按本项目日常使用优先级排序：**GPUI > Tauri > Rune > NSH** |

> 读表提醒：NSH 的性能折算 19.70 比 Tauri 18.90 高 0.80，仅来自 Tauri 自身的 WebView2 启动/内存弱项与 P5 代理证据；
> NSH 没有任何 20k/首帧/5s 空闲/p95 实测，不能据此宣称「性能追平或超越」。若把缺失指标按 0 计，NSH 性能会显著低于 Tauri。

### 4.3 分维度结论（对齐 / 超越 / 差距判定）

#### 4.3.1 UI 表现力：GPUI 全面对齐并局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显

- **GPUI（26.60 / 30，原始均分 8.83，与 Tauri 同分）**：
  - **全面对齐**：10 项几何门禁（1280×832、标题栏 48、动作行 32、状态栏 31、侧栏 184、详情 348、行 30、分组头 30、表头 34、设置行 68）与 64 场景 150% DPI 一致；
    `ui-entry-parity` 13 设置分区/5 顶层路由/20 偏好键全过；20 个视图文件覆盖日历五档、看板、矩阵、统计、周回顾、规划今天、分诊、命令面板。
  - **局部超越**：U3 动效 9 > 8（167ms 共享遮罩双向、对话框出入场续播、焦点安全、首帧 paint 重锚、Enter 焦点安全），
    原生 GPU 渲染无 WebView 文本栈/布局抖动。
  - **未全面**：175% 全场景、NVDA/VoiceOver/Orca、mac/Linux 真机与验证仍是宿主边界；U4 8 < 9 因无 175% 矩阵；当前 Apple 风格未提交改动需补视觉回归。
- **Rune（23.70 / 30，原始均分 7.83）**：
  - **主体对齐**：10 项跨壳几何与 GPUI 同值；14 视图含月/周/日/时间轴/年五档日历、看板五维分组、表格列显隐、矩阵格内虚拟化、统计热力图、周回顾；
    13 设置分区/5 路由/20 偏好键全过；Apple 风格收口修复暗色卡片 sRGB 合成、分段选中文字、表格 1280 溢出与日历「+N 条」。
  - **差距**：rune-kit 仍有输入框 boxed 面、开关 17×14 非等比按压、菜单 icon16/gap10 硬编码；R42 Windows 真窗口默认 CpuPainter opaque + `wheel_glide(false)`，
    失去 Mica 半透明材质且滚动惯性/动效被截断；设置动态搜索、字段级错误、条件块折叠仍缺；IME 探针不稳定、无读屏实机、175% 未验。
- **NSH（20.50 / 30，原始均分 6.83）**：
  - **已对齐部分**：1280×832 主场景布局断言（侧栏 184/折叠 48、标题栏 48、状态栏 31、详情 348、设置 184+720、标题栏搜索 280–480±2px、1200/840/760 响应式）；
    nsh 0.10 接入 Windows 11 Mica + 自绘 46×32 窗口钮 + `setFontScale` 五档字号；Apple-inspired token（同心圆角 26/22/16/14/12/10、字阶 32/22/17/15/13/12）；
    `kit.tsx` 951 行/28 导出原语、零第三方 UI 库。
  - **未对齐/差距明显**：未进 `cross-shell-geometry` / `ui-entry-parity`；无 150%/175% 矩阵；页面仍有大量一次性工具类与自绘控件，无原语审计门禁；
    弹层/菜单无统一入退场与 reduced-motion；U5 缺时间轴、周日历/年视图/议程、周回顾、Logbook、分诊、命令面板；
    无 OS 级 UIA/IME/读屏验证（仅原生 Input + accessibilityLabel/role/keymap 与无头可访问性查询）。

#### 4.3.2 功能覆盖：GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距

- **GPUI（34.00 / 40，原始均分 8.43）**：
  - **基本全面对齐**：`gpui-parity` 共享 131 项，Tauri 独有 30/GPUI 独有 13 全部白名单、P0=0；`ui-entry-parity` 全过；F1/F2/F3/F5/F7 均 9；
    Windows 托盘/通知/热键/单实例/自启/文件对话框已验证；146×2 `pure_logic` + workflow 3 + ui_behavior 5 + parity 12/12 + gpui-gate 12 项。
  - **发行闭环未完成**：F4=7（NSIS 13.8–14.5 MB、`latest-gpui.json` 与 release 作业已接线，但真实签名 vN-1→vN 升级未跑，`gpui-shell-unix` CI 未绿）；
    F6=7（mac/Linux 真机未验，仅 Windows 实测）。
- **Rune（33.10 / 40，原始均分 8.14）**：
  - **核心对齐**：`rune-parity` 共享 121 项，Tauri 独有 40/Rune 独有 12 全白名单；170×2 单测、workflow、七门禁、present probe；
    13 设置分区/5 路由/20 偏好键全过；密钥箱/共享偏好/同步/备份/sidecar 路径共用 core。
  - **长尾差距**：F3=8（托盘/热键/通知/单实例/文件对话框有，但非 Windows 凭据/真机未验）；F4=8（NSIS 18.6 MB 沿用 R40，R42 本机缺 `makensis` 未重打；签名升级未跑）；
    F5=8（keyring 仅 Windows-native，非 Win 降级）；F6=7；>100k keyset 分页、100k 首帧、设置搜索/深链/字段级错误未闭环。
- **NSH（28.80 / 40，原始均分 7.14）**：
  - **部分对齐**：`nsh-parity` 共享 117 项、Tauri 独有 44/NSH 独有 8 全白名单、流程 19 项 + 零 `nsh-miuix` 通过；13 设置分区（含快捷键）与 5 类顶层入口已接；
    nsh 0.10 已接 Mica/窗口钮/字号缩放/列表虚拟化；33×2 无头用例、打包冒烟、版本/更新清单脚本存在；F5=8（主密码/同步加密/重加密/备份/冲突恢复）。
  - **明显差距**：F1=8 有真实语义缺口——`save_sync_config` 仅接受 `webdav`/`s3`（**不支持阿里云 OSS**）、无后台备份调度器、节假日只接 list/meta/auto.set/update/year，
    5 个流式 holiday API 未接且农历未显式验证；F2=7/U5=6 缺时间轴/周日历/年视图/议程/周回顾/Logbook/分诊/命令面板；
    F3=7 系统集成代码齐全但真实注册表/热键/自启未真机验证、拖放/系统保存对话框未接；F4=6 仅便携 zip（32.3 MB）+ `.iss` 未编译 + `NSH_UPDATER_SECRET` 未配置致清单未签名/应用内安装不可用；
    F6=7 仅 Windows；F7=7 缺少几何/视觉/DPI/e2e 门禁，`perf-probe` 未入 CI。

#### 4.3.3 运行时性能：GPUI / Rune 全面超越 Tauri；NSH 证据不足，无法判定对齐或超越

- **GPUI（27.40 / 30，原始均分 9.17）**：
  - 20k 首帧 497–631 ms（中位 595，门禁 600 ms）vs Tauri 1309–2464 ms；20k WS 98.3–120 MB vs Tauri 359–472 MB；
    空闲 CPU 0.016–0.047 s/5s vs Tauri 0.18–0.43 s/5s；render p95 0.43–0.51 ms（干净窗 0.49）；100k 已验证 172–181.6 MB（门禁 180 MB/0.4 ms）；
    `gpui-gate --gate` 12 项全过。**全面超越**。
- **Rune（25.20 / 30，原始均分 8.33）**：
  - 20k warm 启动 192/195 ms（首跑 2616 ms 为冷扫离群），50k 77/118/128 ms；20k WS 122.4–122.7 MB、private 112.5–113.1 MB；
    空闲 CPU 0.0×3；50k WS 153.1–160.6 MB；`rune-gate` 14 项全过。
  - **代价与降档**：R42 Windows 默认 CpuPainter 修复了 AMD 驱动下 `amdxc64.dll` 100% CPU 空转（GPU ~250 MB），但真实交互 update p95 升至
    scroll 9.58 ms / tapBoard 11.46 ms / tapList 17.35 ms / openTask 12.10 ms；P3 由 9 降 7。启动/内存/空闲/50k 仍明显优于 Tauri，**总体仍全面超越**，但交互流畅度优势缩小且失去 Windows Mica。
- **NSH（19.70 / 30，原始均分 6.50）**：
  - 无 20k/50k/100k 数据集；nsh 0.10 新包空库 `bootMs=126 ms`（旧包 797 ms）、空库 idle/steady RSS 78.7 MB、启动后累计 4s CPU 0.39 s；
    任务列表与表格已用 `List` 虚拟化（`estimatedItemSize=30`），但看板/日历/四象限仍全量 `<Each>`，`snapshot` 仍 `page_size=100_000` 全量取任务；
  - 没有首帧、20k 稳态内存、5s 空闲 CPU、render/滚动 p95，故 P1/P2/P4=7（缺失上限）、P3=6（缺失上限）；**证据不足，无法判定对齐或超越**。
    空库 78.7 MB 不能与 Tauri 20k 359–472 MB 横比，需先重建当前源包并跑 20k/50k 同口径探针。

### 4.4 逐项判定依据（实测 / 仓库证据 / 文档）

#### UI 表现力

- **U1 几何/像素一致性**：
  - Tauri（9，B）：本仓 1280×832、标题栏 48、动作行 32、状态栏 31、侧栏 184、详情 348、行高 30 的设计源（`docs/04`）；扣分在 WebView 字体度量/滚动条/系统缩放可能 1–2px 差且无 175% 矩阵。
  - GPUI（9，A/B）：`docs/18ai §5`、`docs/25 §5` 10 项几何门禁 + 64 场景 150% DPI；175% 与全暗色矩阵未完成；gpui 0.3.0 无全局 RTL API。
  - Rune（8，A/B）：当前 `cross-shell-geometry.mjs` 输出 10 项 × GPUI/Rune 同值、`CROSS_SHELL_GEOMETRY_OK`；`docs/19 §52.3/§53.3` 仍登记设置卡/输入框/开关/菜单残差，无 150%/175% 全矩阵。
  - NSH（8，B）：`App.test.tsx` 断言 1280 下侧栏 184/折叠 48、标题栏 48、搜索 435×32@x=423、控件组 x=1142、960 搜索 326@x=317、600 搜索隐藏控件贴右；
    `docs/21 §15.2` 设置导航 184 + 内容 720；未进跨壳几何门禁、无 DPI 矩阵与全量场景截图。
- **U2 原语/组件完整度**：
  - Tauri（9，B）：约 276 个 TS/TSX 源文件/5.69 万行，shadcn/Radix 原语齐全；仍有少量页面级样式耦合。
  - GPUI（9，B）：88 个文件/74,069 行，`ui/` + gpui-kit 1.0.0 经 30+ 轮收口；无 vendor 补丁。
  - Rune（8，B）：37 个文件/48,828 行，`ui/widgets.rs` + rune-kit；`docs/19 §53.3` 硬编码三项仍在；Apple 风格收口补了同心圆角/按钮/阴影/表格胶囊芯片。
  - NSH（7，B）：`app/` + `App.tsx` 10,381 行；`kit.tsx` 951 行/28 导出/Canvas 图标路径；纯 `nsh`/`nsh/base` 零第三方库，但页面仍有大量 `h-[..]/px-[..]/rounded-[..]` 一次性工具类和自绘控件，无原语审计门禁。
- **U3 动效/交互反馈**：
  - Tauri（8，B）：CSS transition + Radix 弹层统一 13 设置分区/5 路由；Web 主线程长任务可打断，无系统级 reduced-motion 门禁。
  - GPUI（9，A/B）：167 ms 共享遮罩双向、对话框出入场续播、选择浮层焦点留触发钮、页面首帧 paint 重锚、确认弹层 Enter 焦点安全；`pure_logic` 146×2、`ui_behavior` 5 条。
  - Rune（7，B）：页面入场 250 ms、侧栏指示条、modal_trap、轻提示栈、导航/内容图标动效（R40/R41）已接；但开关非等比、输入/菜单硬编码；
    R42 Windows CpuPainter `wheel_glide(false)` 去掉滚动滑行惯性、opaque 失去 Mica，动效/材质连续性下降。
  - NSH（6，B）：`themes/orbit.json` 定义 duration=167、scale-active、duration-fast/slow，开关有 transition；Apple 风格胶囊按钮/hover/active 过渡已有；
    但源码未见弹层/菜单统一入退场动画与 reduced-motion 开关，按「仅基础 hover/press + 局部 transition」落 6。
- **U4 主题/DPI/字体**：
  - Tauri（9，B/C）：`theme_mode`、自定义色板、字体家族/字号/字重、20 共享偏好键；DPI 交 WebView2/OS，无 175% 专项。
  - GPUI（8，B）：20 共享键双向镜像、深色 Mica、字体档位、150% 64 场景；175% 未验，有首次迁移防覆盖边界（`docs/18ac §7.5`）。
  - Rune（8，B）：13 设置分区/5 路由/20 偏好键，主题/字号/字重/状态栏字号自适应；R42 Windows 真窗口 opaque 无 Mica（AMD 驱动回退），非 Windows/175% 未实机。
  - NSH（8，B）：nsh 0.10 `backdrop:"window"` Mica（Windows 11 22H2+ 真窗截图目检）、亮/暗/跟随系统、强调色、字号五档（`setFontScale` 只缩文字不缩几何）、字重五档；
    偏好自管未接入 Tauri↔GPUI/Rune 的 20 共享键镜像，不在 `ui-entry-parity`，无 DPI 矩阵。
- **U5 复杂视图表现力**：
  - Tauri（9，B）：`features/todo/desktop` 28 个视图/面板文件：列表、表格、看板、日历五档、四象限、统计、时间轴、回顾中心、Logbook、年度概览、分诊、周回顾、规划今天、标签、筛选器、命令面板、Markdown 等。
  - GPUI（9，A/B）：20 个视图文件：命令面板、新建、日期选择、详情、看板、标签、Markdown、矩阵、规划今天、重复规则、回顾、保存筛选器、搜索、设置、统计、表格、分诊、周回顾；日历五档在 R38 补齐。
  - Rune（9，A/B）：14 个视图文件：看板、日历五档、日期选择、详情、弹层、列表、Markdown、矩阵、回顾、设置、统计、表格、回收站；看板五维分组、矩阵格内虚拟化、表格列宽/显隐、周回顾、统计热力图。
  - NSH（6，B）：当前只有列表/表格/看板/月历（仅月网格）/四象限/统计/回收站/详情/规划今天预览/项目回顾；缺时间轴、周日历/年视图/议程、周回顾、Logbook、分诊、命令面板（`more_views.tsx`/`views.tsx`/`stats.tsx` 核查）。
- **U6 文本/IME/无障碍**：
  - Tauri（9，C）：WebView2/Chromium 自带 IME 与可访问性树；本仓无 Tauri 侧 UIA/IME 实测探针，不能把平台能力当已验证。
  - GPUI（9，A/B）：`docs/18ab §6` 实测 Windows UIA 读到 20 个复选框（10 Off/10 On，名称正确）、IME 组合 `nihao` + 空格提交「你好」；NVDA/VoiceOver/Orca 与 mac/Linux 未验。
  - Rune（7，B）：AccessKit UIA 探针可读复选框/TogglePattern；脚本化 IME 在非交互宿主不稳定，无读屏实机验收。
  - NSH（6，B/C）：原生 `Input`/TextField 承载输入/IME/密码语义，`kit.tsx` 与页面有 `accessibilityLabel`/`role`/`keymap`（mod+f / mod+n / shift+/）与无头可访问性查询；
    无 OS 级 UIA 探针、IME 组合测试、读屏实机或 175% 验证。

#### 功能覆盖

- **F1 业务命令覆盖**：
  - Tauri（10，A）：`#[tauri::command]` 当前源码统计 187 个（`docs/30` 记 186 条/32 模块，统计口径差异）；是命令面唯一参考实现。
  - GPUI（9，A）：`node perf-metrics/gpui-parity.mjs` 当前输出：两侧共 131 项；Tauri 独有 30（白名单 30）；GPUI 独有 13（白名单 13）；`GPUI_PARITY_OK`。
  - Rune（9，A）：`node perf-metrics/rune-parity.mjs`：共享 121 项；Tauri 独有 40（白名单 40）；Rune 独有 12（白名单 12）；`RUNE_PARITY_OK`。
  - NSH（8，A/B）：`node perf-metrics/nsh-parity.mjs`：两侧共 117 项；Tauri 独有 44（白名单 44）；NSH 独有 8（白名单 8）；流程 19 项 + 零 `nsh-miuix` 依赖；`NSH_PARITY_OK`。
    源码核查确认缺口：`save_sync_config` 仅接受 `webdav`/`s3`（无 OSS）、白名单明确 NSH 无后台备份调度器（`update_scheduler_state_after_trigger`）、
    5 个 holiday 流式/农历 API 仍在白名单（`is_holiday_on`/`fetch_holiday_range`/`cancel_holiday_range_fetch`/`subscribe_holiday_progress`/`auto_update_holidays`）。
- **F2 页面/入口覆盖**：
  - Tauri（10，A/B）：13 设置分类、5 顶层路由与全部弹层/视图参考源。
  - GPUI（9，A）：`ui-entry-parity` 输出 `UI_ENTRY_PARITY_OK`（13 设置类 → GPUI 13 分区；5 路由；20 共享偏好键）。
  - Rune（9，A）：同门禁 Rune 13 分区/5 路由/20 键全 OK。
  - NSH（7，A/B）：`settings.tsx` 实际 `SETTINGS_SECTIONS` 13 项（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于）；
    缺时间轴、周回顾、Logbook、分诊、年视图/议程等二级入口，且不在 `ui-entry-parity` 门禁内。
- **F3 系统集成**：
  - Tauri（10，B）：tray/notification/global-shortcut/single-instance/autostart/window-state 插件 + tray.rs/mica_cmd.rs/AUMID/通知调度器，三平台方案成熟。
  - GPUI（9，B）：托盘/通知/热键/单实例/自启/文件对话框六项 Windows 验证；mac/Linux 真机未验。
  - Rune（8，B）：托盘/热键/通知/单实例/文件对话框/keyring 已有；非 Windows 凭据/真机未验。
  - NSH（7，B/C）：代码覆盖 `singleInstance` + `secondInstance`/`reopen`、`GlobalShortcut("alt+shift+o")`、`Tray`、`Application.launchAtLogin`/`setLaunchAtLogin`、
    `setQuitMode("explicit")`、通知点击路由、`window.backdrop="window"` Mica、`titleBar.controls="app"` 自绘 46×32 窗口钮（真窗截图目检）；
    但 `docs/21 §14.4` 明确无头测试不触达真实注册表/热键/自启，需打包版人工验证；拖放/系统保存对话框未接。
- **F4 发布/更新/安装**：
  - Tauri（10，B/C）：三平台六键清单、GitHub Release、`latest.json` 单点合成与签名 updater 参考实现；本机无签名安装包读数。
  - GPUI（7，B/C）：NSIS 13.8–14.5 MB、`latest-gpui.json`、验签链与 release 作业已接线；真实签名 vN-1→vN 升级未跑，`gpui-shell-unix` CI 未绿，mac/Linux 安装未验。
  - Rune（8，B/C）：NSIS 18.6 MB（R40 实测；R42 本机缺 `makensis` 未重打）、`latest-rune.json`、三平台 release 作业、updater 平台键齐备；真实签名跨版本升级未跑。
  - NSH（6，B/C）：`docs/21 §15.4` 当前 nsh 0.10 重建包：`Orbit.exe` 53,474,816 B、`Orbit-0.1.4-windows-x86_64.zip` 32,301,875 B、冒烟 `ORBIT_NSH_SMOKE_OK`；
    `.iss` 本机未编译（缺 Inno Setup 6），仅便携 zip；`nsh.json` 已配 `updater.url` + `publicKey`，但 `release.yml` 在 `NSH_UPDATER_SECRET` 未配置时只打 warning、清单未签名，应用内安装不可用。
- **F5 数据安全/配置**：
  - 四壳共用 `orbit-core`：SQLCipher 本地库、PBKDF2 600k 单调不降级、同步 E2E AES-256-GCM、全量备份加密容器；无账号、无遥测。
  - Tauri（9，B）：系统凭据库 + `EncryptedConfigStorage` 基线。
  - GPUI（9，B）：共享 `ui_preferences.json`（20 键合并写/None 删除/未知键保留/`updated_at` 防倒流/损坏 `.corrupt-*` 隔离/原子写）+ Windows CEK/凭据库。
  - Rune（8，B）：keyring 仅 `windows-native` 实跑，非 Windows 凭据库降级/真机未验；其余安全路径共用 core。
  - NSH（8，B）：主密码 init/unlock/change/clear、同步加密 init/unlock/change/rekey/bundle 导入导出、本地/云端备份与恢复均已接；
    同步 `credential`/`session_token` 存在 `SyncConfigRepo` 记录字段，未接系统凭据库或 CEK 隔离层。
- **F6 平台覆盖**：
  - Tauri（9，B/C）：三平台发布与更新作业齐全，唯一跨三平台交付壳。
  - GPUI（7，B/C）：Windows 本机实测 + CI 含 Unix job（未绿）+ 三平台发版脚本接线；mac/Linux 安装/IME/读屏/托盘真机未验。
  - Rune（7，B/C）：Windows 本机实测 + 三平台 release 作业；mac/Linux 真机未验，非 Win 凭据库只做平台开关。
  - NSH（7，B/C）：Windows 源码/检查/无头测试/打包/冒烟记录齐全；macOS/Linux 打包与签名未接线、无编译安装器与签名更新。
- **F7 测试/自动化**：
  - Tauri（9，A/B）：839 vitest + 86 Playwright 冒烟（`docs/30` 记录；本次 `grep` 计 770 个 `it/test` 调用点，差异来自计数口径）；无同口径性能门禁。
  - GPUI（9，A/B）：`pure_logic` 146×2、`ui_behavior` 5、`workflow` 3、`parity-report` 12/12、`gpui-parity`、`gpui-gate` 12 项、几何/对齐门禁与 Windows/Unix CI；无 WebDriver 等价到屏 e2e。
  - Rune（8，A/B）：`cargo test --lib` 170×2（R42）、主路径 workflow、五门禁 + `present_probe`、`perf_interact` 五场景；交互门禁不含 GPU present/100k 首帧。
  - NSH（7，A/B）：`docs/21 §15.4` 与 `.goal-loop-ledger.md` 记录 `node apps/desktop-nsh/scripts/test.mjs` **33 tests: 33 passed ×2**（20.0/20.8 s，Apple 后复跑 18.0 s）、`nsh check` 0、打包冒烟、`nsh-parity` 流程 19 项；无几何/场景/DPI/视觉/e2e 门禁，`perf-probe` 未入 CI。

#### 运行时性能

**统一读数表（2026-12-18）**

| 指标 | Tauri | GPUI | Rune | NSH |
|---|---|---|---|---|
| 20k 启动/首帧 | 1309–2464 ms（18ab）；12-15 补测 9.9–16.6 s 冷启动异常待干净复采 | 497–631 ms，中位 595（门禁 600 ms） | R42 warm 192/195 ms（首跑 2616 ms 冷扫离群）；50k 77/118/128 ms | 无 20k/首帧；nsh 0.10 新包空库 bootMs=126 ms（旧包 797） |
| 20k 稳态内存 | 359–472 MB WS（进程树 7 进程） | 98.3–120 MB（12s） | 122.4–122.7 MB WS / 112.5–113.1 MB private | 无 20k；空库 idle/steady 78.7 MB |
| 空闲 CPU | 0.18–0.43 s/5s | 0.016–0.047 s/5s | 0.0 s/5s ×3（20k/50k） | 无 5s 空闲；启动后累计 4s 0.39 s |
| 滚动/渲染 p95 | 无同口径 p95 | render p95 0.43–0.51 ms（干净 0.49） | R42 Windows CPU 路径 update p95：scroll 9.58 / tapBoard 11.46 / tapList 17.35 / openTask 12.10 ms；旧 headless at-rest 0.126–0.357 ms 非默认 Win 路径 | 无 p95；任务列表/表格 `List` 虚拟化（estimatedItemSize=30），看板/日历/四象限全量 `<Each>` |
| 安装包/体积 | exe 16.3 MB；本机无签名安装包 | NSIS 13.8–14.5 MB；exe 59.2–62.0 MB | NSIS 18.6 MB（R40 沿用）；exe 77,017,088 B（R42） | 便携 zip 32,301,875 B；exe 53,474,816 B；无编译安装器 |
| 大数据 | 50k 9030–9603 ms、100k 16557 ms（cold anomaly 待复采）；WS 363–380 MB | 50k 312.5 ms/119.2 MB；100k 172–181.6 MB（门禁 180 MB/0.4 ms） | 50k 153.1–160.6 MB；100k 快照 98,001 条不截断，无 100k 首帧 | 无 20k+ 实测；`snapshot` page_size=100_000 全量取任务 |

- **P1（20k 启动/首帧）：Tauri 5、GPUI 8、Rune 9、NSH 7。** Tauri 1309–2464 ms 落 5（≤2500 ms）；GPUI 497–631 ms 落 8（≤700 ms，最坏 631 不满足 9 档 ≤550）；Rune 192/195 ms 满足 9 档 ≤550 但非 Win/签名/读屏边界使其不落 10（且启动是窗口可见口径）；NSH 无 20k/首帧，空库 126 ms 只能证明可启动，按关键指标缺失落 7。
- **P2（20k 稳态内存）：Tauri 5、GPUI 9、Rune 9、NSH 7。** Tauri 359–472 MB 落 5（≤500 MB）；GPUI 98.3–120 MB 落 9（≤130 MB）；Rune 122.4–122.7 MB 落 9（≤130 MB）；NSH 空库 78.7 MB 与数据集/版本不匹配，落 7。
- **P3（滚动/渲染 p95）：Tauri 6、GPUI 10、Rune 7、NSH 6。** Tauri 无同口径 p95 落 6；GPUI 0.49 ms 落 10（≤1 ms）；Rune R42 生产 CPU 路径 scroll update p95 9.58 ms 落 7（≤12 ms；tapList 17.35 ms 超 16.7 ms 预算，且旧 at-rest 0.126–0.357 ms 不再代表默认 Windows 路径）；NSH 无 p95 且部分视图仍全量渲染，落 6。
- **P4（空闲 CPU）：Tauri 8、GPUI 10、Rune 9、NSH 7。** Tauri 0.18–0.43 s/5s 落 8；GPUI 0.016–0.047 落 10；Rune 0.0×3（历史有外部负载离群）落 9；NSH 无 5s 空闲口径（只有启动后累计 4s，含启动工作），落 7。
- **P5（安装包体积）：Tauri 8、GPUI 9、Rune 8、NSH 6。** GPUI NSIS 13.8–14.5 MB 落 9（≤15 MB）；Rune NSIS 18.6 MB 落 8（≤20 MB）；Tauri 无本机签名安装包读数，按共享 WebView 架构 + exe 16.3 MB（C 级）落 8；NSH 当前 zip 32.3 MB 落 6（≤40 MB，且非安装器只作代理）。
- **P6（大数据扩展）：Tauri 7、GPUI 9、Rune 8、NSH 6。** Tauri 50k/100k 探针已做但 9.9–16.6 s 启动异常待干净复采，落 7；GPUI 100k 172–181.6 MB（>150、≤240）落 9；Rune 50k 已验证、100k 快照 98,001 条不截断但无 100k 首帧，落 8；NSH 无 20k+ 实测且全量快照 + 部分视图全量渲染，落 6。

#### 官方框架特性与本项目实测交叉印证

- **Tauri 2**（<https://v2.tauri.app/>）：系统 WebView（Windows WebView2 / macOS WKWebView / Linux WebKitGTK）+ 插件/NSIS/MSI/DMG/AppImage/签名 updater。
  本项目 F4/F6/F7 印证其跨平台交付/更新链最完整；同时 P1/P2/P4 印证 WebView2 进程树的架构成本（20k 进程树 359–472 MB、空闲 CPU 0.18–0.43 s/5s、启动 1.3–2.5 s）。
- **GPUI 0.3.0 + gpui-kit 1.0.0**（<https://gpui.rs/>、<https://github.com/zed-industries/gpui>）：Zed 的 GPU 加速 Rust UI 框架，无 WebView、单进程、原生布局绘制。
  本项目 P1/P2/P3/P6 与 U3/U6 印证其性能与交互细节优势；`docs/20` 登记的 0.3.0 无全局 RTL/任意子树绘制期变换 API 边界对应 U1/U4 的 175% 矩阵留档。
- **Rune + Rune Kit**（<https://github.com/anomalyco/rune>，R42 pin `78e03cdc`，dev）：原生 DX12/DirectComposition/Win32 + CpuPainter 回退。
  本项目 R42 实测印证其 warm 启动 192/195 ms、20k WS 122.7 MB、idle 0；同时 AMD 驱动 `amdxc64.dll` 100% CPU 问题揭示 GPU/驱动生态风险，
  被迫在 Windows 真窗口回退 CpuPainter，带来 Mica 缺失与 P3 降档，这是当前项目最具体的框架适配证据。
- **Native Shell 0.10 nightly**（`docs/21 §15`，nightly `cff5125` 0.10.0 系列）：纯 `nsh`/`nsh/base` 原生组件、TSX 应用 + `ext/orbit-native` Rust JSON 路由、0.10 新增 Mica/自绘窗口钮/字号缩放/List 虚拟化。
  本项目 117 共享 core API、13 设置分区、33×2 无头用例、32.3 MB 打包包/冒烟印证「薄 TSX + 原生组件」交付速度；但零 20k 实测、无 UIA/IME、缺 OSS/后台调度/多个视图/签名安装更新，属早期框架真实边界。

### 4.5 最优适用场景判断

| 场景 | 首选 | 理由与边界 |
|---|---|---|
| 跨平台正式发行、签名自动更新、macOS/Linux 同步交付 | **Tauri** | 三平台发布/更新链/插件生态最完整，是发版参考实现；代价是 20k 进程树 359–472 MB、启动 1.3–2.5 s。 |
| Windows 单平台日常主壳、20k–100k 大库、低内存、高帧率、高保真交互 | **GPUI** | 20k 首帧 497–631 ms、WS 98–120 MB、render p95 0.49 ms、100k 172–181.6 MB、功能 P0=0；差在签名升级、mac/Linux、175%/读屏。 |
| Windows 极速启动/低空闲 CPU、技术预览/追新并行壳 | **Rune** | warm 启动 192/195 ms、WS 122.7 MB、idle 0；但 R42 回退 CpuPainter（无 Mica、交互 update p95 9.6–17.4 ms）、硬编码原语、>100k/非 Win/签名/读屏未闭环。 |
| Windows 内测/小数据原型、纯 `nsh` 0.10 + TSX 薄 Rust 桥快速迭代 | **NSH** | 10.4k 行 TSX、13 设置分区、33×2 无头用例、Mica/窗口钮/列表虚拟化、可打包启动；缺 20k 性能证据、签名安装更新、OSS/后台调度/农历流式、多个复杂视图。 |
| 双壳并行/渐进替换 | **Tauri + GPUI**（Rune 作预览/极速并行，NSH 只作第四实验轨） | Tauri 保跨平台与签名更新，GPUI 做 Windows 高性能壳，共用 core/数据目录；NSH 不纳入正式交付矩阵。 |
| 唯一发行主壳 | **暂只建议 Tauri** | GPUI/Rune 真实签名升级与 mac/Linux 真机未验收；NSH 缺签名安装/更新、20k 性能证据与多个功能/视图闭环。 |
| 「轻量/低内存」单独作为卖点 | **暂只有 GPUI/Rune 成立；NSH 不成立** | GPUI/Rune 有 20k/50k/100k 同口径证据；NSH 只有空库 78.7 MB 与 32.3 MB 便携包，需先补 20k 实测。 |

**两类框架的最优适用场景（框架类别层结论）**：

- **WebView 类（Tauri 2）**：最优场景是「**跨平台正式发行 + 生态/插件齐全 + 签名自动更新 + 团队前端栈复用**」。
  渲染与输入依赖系统 WebView，UI 迭代成本低、平台覆盖最完整；代价是启动、进程树内存与空闲 CPU 的架构成本无法靠壳层优化消除。
- **原生渲染类（GPUI / Rune / NSH）**：最优场景是「**Windows 本地优先、大库常驻、低内存、高帧率、沉浸式原生交互**」。
  在 Windows 单平台内它们能明显超越 Tauri 的运行时表现；但跨平台真机、签名升级、无障碍/IME/高 DPI 与生态成熟度是共同短板。
  三者内部按当前项目成熟度：**GPUI（Windows 日常主壳首选）> Rune（极速/技术预览）> NSH（早期试验）**。

### 4.6 未验证 / 不可比项（不宣称完成）

- **NSH 当前源性能**：无 20k/50k/100k 数据集、无首帧、无 5s 空闲、无 p95；当前仅空库 `perf-probe`（bootMs 126 ms/78.7 MB/4s CPU 0.39 s），不可与 Tauri 20k 横比。
- **NSH 无头测试**：`docs/21 §15.4` 33/33 ×2 为历史记录；本轮并发构建负载下未重新独立复跑（Apple 后记录 33/33 18.0 s），仍需干净宿主复核与入 CI。
- **外部宿主边界**：macOS/Linux 真机安装/IME/读屏/托盘/175% DPI、签名跨版本升级、NVDA/VoiceOver/Orca 对四壳均未完整覆盖。
- **Tauri**：无本机签名安装包体积、无同口径 render p95；50k/100k 启动 9.9–16.6 s 与 20k 1309–2464 ms 的冷/热口径差异待干净复采。
- **GPUI**：175% 全场景、NVDA 等读屏、mac/Linux 真机与真实签名升级未完成；Apple 风格未提交改动缺视觉回归证据。
- **Rune**：R42 未重打 NSIS；Windows CpuPainter 无 Mica、`wheel_glide(false)` 与交互 update p95 9.6–17.4 ms 为已知代价；非 Win keyring、读屏、175%、签名升级未验；100k 无首帧、>100k keyset 未做。
- **NSH**：当前 Apple 风格改动未重打包/未采新性能；shapshots/包体以 12-17 nsh 0.10 包 32.3 MB 为准。
- **范围外**：Flutter 移动端、`apps/mobile-cmp` 的并发 WIP 不在本次评估内。

### 4.7 优化计划表

> 优先级：**P0** = 阻塞作为正式发行主壳的数据/安全/发布问题；**P1** = 主路径功能深度、性能证据、平台验证与关键闭环；**P2** = 打磨与自动化。
> 工作量：S ≤0.5 天、M 1–2 天、L ≥3 天。

| 编号 | 优先级 | 壳 | 缺口/证据 | 优化动作 | 验收指标 | 工作量 |
|---|---|---|---|---|---|---|
| N-P0-1 | P0 | NSH | 签名安装/更新不可用：`.iss` 未编译（缺 Inno Setup）、`NSH_UPDATER_SECRET` 未配置致 `latest-nsh.json` 未签名、无真实跨版本升级；当前仅 32.3 MB 便携 zip | 在干净 Windows/CI 配置 `NSH_UPDATER_SECRET`、编译 Inno Setup 安装器、上传签名清单并实跑 vN-1→vN 升级 | 签名安装器可安装；应用内更新验签并成功升级；release 工件与源码一致（无 `@nsh-miuix` 残留） | L |
| N-P1-1 | P1 | NSH | 性能证据缺失：无 20k/首帧/5s 空闲/p95；`perf-probe` 只测空库启动落盘 + 4s 累计 CPU；33×2 测试未复跑入 CI | 重建当前源包（Apple 风格后），建 20k/50k/100k 共用夹具与 NSH 探针：首帧、进程树 WS、5s 空闲 CPU、滚动/输入 p95；补 CI 与干净宿主 2× 测试 | 产出与 `docs/23` 同表的 NSH 20k/50k 行；`nsh perf` A 级读数；`test.mjs` 2× 全绿 | L |
| N-P1-2 | P1 | NSH | 全量快照 `page_size=100_000` 仍保留；仅任务列表/表格 `List` 虚拟化，看板/日历/四象限仍全量 `<Each>`；无 20k+ 实测 | 把看板/日历/四象限/矩阵也窗口化或虚拟化；梳理首屏快照为 keyset/受控分页，限制首屏载荷 | 20k/50k 各主视图可滚动；render p95 ≤8 ms（目标 50k ≤4 ms）；20k 内存/首帧有基线 | L |
| N-P1-3 | P1 | NSH | 功能语义缺口：`save_sync_config` 仅 webdav/s3（无 OSS）；无后台备份调度器；节假日流式 5 API/农历未接；`sync_on_change` 闭环未验证 | 接 OSS 引擎与配置校验；实现或登记后台备份调度；验证 db-change→自动同步链；接入 holiday 流式 API + 农历显示 | WebDAV/S3/OSS 保存-测试-同步 3 引擎用例；自动同步/备份触发用例；节假日进度/农历展示用例 | M |
| N-P1-4 | P1 | NSH | 视图长尾：缺时间轴、周日历/年视图/议程、周回顾、Logbook、分诊、命令面板（U5=6、F2=7） | 按 Tauri 信息架构补入口/组件与 JSON 路由，优先时间轴/周日历/年视图/周回顾/Logbook/分诊 | 与 Tauri 入口差集清零或白名单写明；NSH 无头用例覆盖每个新增入口 | L |
| N-P1-5 | P1 | NSH | 系统集成真实注册未验、拖放/系统保存对话框未接；未进 `ui-entry-parity`/`cross-shell-geometry`；无 150%/175%/IME/UIA | 打包版真机已验证托盘/热键/自启/单实例/通知路由；补 NSH 到入口/几何门禁或独立等价门禁；补 UIA/IME 探针与 175% 矩阵 | 真实系统注册清单通过；入口/几何门禁 NSH 列 OK；Windows UIA 复选框/IME 组合用例通过；175% 无布局溢出 | M |
| N-P1-6 | P1 | NSH | 包体回退：nsh 0.10 重建 zip 由旧 18.1 MB → 32.3 MB（runner 体积增长），P5 落 6 | 分析 runner/资源构成，启用 strip/压缩/无用资产裁剪；编译 `.iss` 安装器并测安装后体积 | zip/安装器回到 ≤20 MB（或登记不可压缩原因）；安装器可安装冒烟 | S/M |
| G-P1-1 | P1 | GPUI | 真实签名跨版本升级未跑、`gpui-shell-unix` CI 未绿、mac/Linux 与 175%/读屏宿主边界 | 跑签名 vN-1→vN 升级；修绿 Unix CI；补 NVDA 读屏与 175% 亮/暗截图/几何断言 | 签名升级成功；Unix CI 绿；读屏能读勾选/按钮名；175% 几何通过 | M/L |
| G-P1-2 | P1 | GPUI/Rune/NSH/Tauri | 2026-12-18 Apple-inspired 只在 GPUI/Rune/NSH 工作区落地，Tauri 未同步，跨壳视觉语言漂移；几何门禁未覆盖颜色/圆角/字阶 | 决定并执行：把 Apple token 同步到 Tauri（或给 Tauri 建等价映射）；在 `cross-shell-geometry` 增加 token/圆角/字阶断言与截图对比 | 四壳同一设计 token 来源；token/圆角/字阶门禁通过；关键场景截图目检一致 | M |
| R-P1-1 | P1 | Rune | R42 Windows 回退 CpuPainter：失去 Mica、滚动滑行关闭、交互 update p95 9.6–17.4 ms（tapList 超 16.7 ms 预算） | 跟踪 AMD 驱动/Rune DX12 sRGB 修复后恢复 GPU/Mica 路径（保留 CpuPainter 兜底开关）；或优化 CPU 路径（局部重绘/缓存/滚动合并） | 真窗口可切回 GPU/Mica 且 idle 0 CPU；scroll/tapList p95 ≤8 ms；视觉与 GPUI 对齐 | M/L |
| R-P1-2 | P1 | Rune | 剩余 rune-kit 硬编码（输入框 boxed、开关 17×14、菜单 icon16/gap10）；>100k keyset、100k 首帧、设置搜索动态行未闭环；非 Win 凭据/签名/读屏/175% 未验 | 对 rune-kit 做 vendor patch 或上游 PR；补 >100k keyset 与 100k 首帧；重打 NSIS（安装 makensis）；跑签名升级/非 Win/读屏/175% 验证 | 3 项硬编码清零或登记；100k 首帧与 >100k 列表可用；安装包/签名升级/非 Win/读屏验收记录 | L |
| T-P1-1 | P1 | Tauri | 50k/100k 启动 9.9–16.6 s 口径待干净复采；无同口径 render p95；175%/暗色/a11y 缺基线；无签名安装包体积读数 | 干净宿主复采 20k/50k/100k 启动与内存；加 render p95 探针；补 175%/暗色/a11y 矩阵与签名安装包读数 | 同表可复算；P3/P6 有 A 级数据；175% 无溢出；安装包体积记入 `baselines.json` | M |
| N-P2-1 | P2 | NSH | 弹层/菜单无统一入退场、无 reduced-motion；页面一次性工具类与自绘控件未审计 | 补统一动效与减少动效开关；按 token 收口页面样式；原语使用率审计 | 主要弹层/菜单有入退场+reduced-motion；原语覆盖率 ≥90%；视觉目检通过 | M |
| N-P2-2 | P2 | NSH | `perf-probe` 未入 CI；`nsh-parity` 白名单注释陈旧（关系区/维护/节假日）；文档/包体易与源码脱节 | 清理陈旧白名单注释并加防漂移检查；把打包+无头+探针纳入 CI/定时；每次提交后更新产物校验 | 注释与路由一致；CI 产当前源包并跑冒烟/探针；版本/文档/产物一致 | S/M |
| R-P2-1 | P2 | Rune | Apple 风格收口后 11 张截图仅本机留存，缺稳定视觉回归；CPU 路径 175% 软件滚动 CPU 占用未量化 | 增加视觉回归/像素基线与 175% CPU 采样；把 Apple token 审计纳入门禁 | 视觉回归可复跑；175% CPU 有阈值/记录；Apple token 违规 0 | S/M |
| T-P2-1 | P2 | Tauri | `docs/30` 关于 NSH 的旧口径未更新；四壳汇总表缺逐项权重/折算公式 | 以 docs/31 为准更新 README 索引与 `docs/08`/对比文档引用；后续每轮评测按本报告四段结构回填 | 文档索引指向 docs/31；无旧口径残留；下一轮评测可直接按权重表复算 | S |

## 五、证据索引与复跑命令

| 证据 | 命令/位置 | 本轮结果（2026-12-18） |
|---|---|---|
| GPUI 命令差集 | `node perf-metrics/gpui-parity.mjs` | 共享 131；Tauri 独有 30（白名单 30）；GPUI 独有 13（白名单 13）；`GPUI_PARITY_OK` |
| Rune 命令差集 | `node perf-metrics/rune-parity.mjs` | 共享 121；Tauri 独有 40（白名单 40）；Rune 独有 12（白名单 12）；`RUNE_PARITY_OK` |
| NSH 命令/流程门禁 | `node perf-metrics/nsh-parity.mjs` | 共享 117；Tauri 独有 44（白名单 44）；NSH 独有 8（白名单 8）；流程 19 项 + 零 `nsh-miuix`；`NSH_PARITY_OK` |
| 三壳入口一致性 | `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK`（设置 13 类 → GPUI/Rune 13 分区；顶层路由 5 项；共享偏好键 20；NSH 未纳入） |
| 跨壳几何 | `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK`（10 项 × GPUI/Rune；标题栏 48 / tabs 32 / status 31 / nav 184 / details 348 / row 30 / group_header 30 / table_header 34 / settings_row 68 / settings_title 18；NSH 未纳入） |
| GPUI 门禁 | `node perf-metrics/gpui-gate.mjs --gate` | `GPUI_GATE_OK` 12 项：20k 600 ms/120 MB、50k 312.5 ms/119.2 MB、100k 180 MB/0.4 ms、p95 0.49 ms、hidden 91.8 MB、exe 59.2 MB/installer 13.8 MB |
| Rune 门禁 | `node perf-metrics/rune-gate.mjs --gate` | `RUNE_GATE_OK` 14 项：20k 195 ms/122.7 MB、50k 128 ms/160.6 MB、idle 0 s/5s、exe 73.4 MB/installer 18.6 MB、交互 idle 0.3 / tapBoard 11.5 / tapList 17.4 / scroll 9.6 / openTask 12.1 ms |
| 无界容器审计 | `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 处 / 0 组（拦停 0、已登记 0、提示 0） |
| GPUI 对齐报告 | `node apps/desktop-gpui/scripts/parity-report.mjs` | 12/12 OK |
| NSH 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` | `docs/21 §15.4` 与账本记录 33 tests/33 passed ×2（20.0/20.8 s）；Apple 后记录 33/33（18.0 s） |
| NSH 性能探针 | `node apps/desktop-nsh/scripts/perf-probe.mjs` | 空库代理：bootMs=126、idleRssMB=78.7、steadyRssMB=78.7、cpuSecAfter4s=0.39（非 20k，不作正式性能分） |
| NSH 产物 | `apps/desktop-nsh/.nsh/out` | 2026-12-17 13:19：`Orbit.exe` 53,474,816 B、`Orbit-0.1.4-windows-x86_64.zip` 32,301,875 B、`Orbit.iss` 未编译 |
| 基线文件 | `perf-metrics/baselines.json` | `gpui` measured 2026-12-16；`rune` measured 2026-12-18（R43/R42 复采，含 interaction）；`desktopExe` 2026-10-23；NSH 无专属 20k 基线 |
| 依据文档 | `docs/19 §53`（Rune R42）、`docs/21 §14–§15`（NSH 0.14/0.15）、`docs/18ai §5`/`docs/18aj §5`（GPUI 几何/35 轮性能）、`docs/18ab §6`（GPUI UIA/IME）、`docs/29`（GPUI 39 轮）、`docs/22`/`docs/23`/`docs/30`、`.goal-loop-ledger.md` 第五十六/五十七轮 | 评分锚点、历史读数、系统边界与各轮增量 |

> 更新规则：任何数字变化必须同时写「日期 + 数据集 + 脚本 + 基线文件」；只改表格数字不写来源视为无效修改。
> 本报告是 2026-12-18 的快照；后续批次请按本报告四段结构回填，并保留 `docs/22` 的历史原样。
