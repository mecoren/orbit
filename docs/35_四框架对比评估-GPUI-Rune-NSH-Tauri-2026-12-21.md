# 35 GPUI / Rune / NSH / Tauri 四框架系统性对比评估（2026-12-21，R50 复评与 R51 计划）

> **范围**：本仓桌面四壳 `apps/desktop-tauri`（Tauri 2 + React 19，2026-12-19 起为**只读参考项目**，不再维护）、
> `apps/desktop-gpui`（GPUI 0.3.0 + gpui-kit 1.0.0）、`apps/desktop-rune`（Rune + Rune Kit，R50，上游
> `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`，2026-12-20 复验）、`apps/desktop-nsh`（Native Shell 0.10 nightly
> 2026-12-19 `f82061a` + 纯 `nsh` / `nsh/base`，第 21 轮 + 续终版）。
> 移动端 Flutter 与 `apps/mobile-cmp` 不在评分范围内。
>
> **目的**：在 [`docs/34`](34_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md)（R49 复评）基础上，纳入 Rune **R50**
> 终验证据（GPU/Mica 恢复、主题预设、回收站 3s 时停、`>100k` 键集分页、NSIS 19.85MiB、present 趋势门禁、
> 跨壳 token 门禁），重新逐项复算并给出 **R51「Rune UI/功能全对齐并局部超出」实施计划**；`docs/22`、`docs/30`–`docs/34`
> 保留原样作为历史版本，**本轮结论以本报告为准**。
>
> **证据等级**：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计文档/门禁输出/源码核查；**C** = 官方文档/架构能力推断。
> 关键指标缺失时按「缺失封顶」处理（不编造读数、不把「计划已写」当成「已经实现」）。

## 一、填写说明（模块 1）

### 1.1 评分对象与使用场景

本项目是**本地优先、端到端加密的桌面待办应用**：用户日常在 Windows 上完成「打开 → 列表/日历/看板/详情 →
快速添加（中文输入）→ 同步/备份」主路径，持有 20k 量级任务库并期望向 50k/100k 扩展。四壳共用
`crates/orbit-core`（同一 SQLCipher 数据目录、同一同步/备份协议），所以业务正确性不是壳层差异的主要来源，
差异集中在**壳层表达、系统集成、交付链与运行时成本**。

按 2026-12-19 用户决策：**Tauri 壳退为只读参考实现（reference project）**，不再新增功能/修复缺陷/跟进发布，
但保留作能力/性能基线；当前活跃桌面壳为 **GPUI / Rune / NSH**。本报告总分回答「活跃三壳相对 Tauri 基线
各自到了哪里、下一批该补什么」，不替代发版硬边界（签名升级、跨平台真机、无障碍/高 DPI 等）。

**2026-12-21 R50 快照要点（相对 `docs/34` 的新证据）**：

- **Rune R50**（`docs/19 §62`，`f46d0aa` / `dca6171` / `58344d3` / `7286003` / `df5a1cb` / `03dcea6` / `aaeaef2`）：
  上游 `c5cfdca44d`；`cargo test --lib` **214 passed ×2**；`cargo fmt/check/clippy` 0；八门禁
  `RUNE_PARITY_OK`（123/38/12）、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`（10 几何 + 圆角/字阶/色板 token）、
  `RUNE_STYLE_AUDIT_OK（32/32）`、`RUNE_GATE_OK（17 项）`、`audit-unbounded --gate` 0、`oss-parity --gate` 通过、
  `VERSION_SYNC_OK 0.1.4`；生产无 tooling release **78,930,432 B（75.27MiB）**；NSIS
  `Orbit-Rune_0.1.4_x64-setup.exe` **20,809,649 B（19.85MiB，≤20MiB）**；Windows 真窗默认恢复 **GPU/Mica +
  wheel_glide**（`ORBIT_RUNE_CPU=1` 保留 CPU 回退）：20k 暖启 84/86ms、WS 125.2/124.9MB、private 92.9/92.8MB、
  idle 0.0×2；50k 65/62ms、158.9/157.3MB；100k 62ms、**193.0MB**、idle 0.0；`verify_snapshot 100001` 全量不截断；
  `perf_interact` 上界 idle 0.06 / tapBoard **7.981** / tapList 6.349 / scroll 4.582 / openTask 5.058ms；
  `present_probe` GPU/Mica 20k p50 **10.453** / p95 **26.692** / max 59.4ms；主题预设补齐 Tauri 5 套 + 默认墨色；
  回收站清空/清理过期对齐 3s 冷静期；`>100k` 键集分页支持至 200k；900×600 表格横向滚动；present 趋势段与
  `rune-probes.yml`（定时 headless 交互探针）；跨壳圆角/字阶/色板 14 项 token 断言。
- **GPUI**：最新 `d333daa`（Apple 风格浮起侧栏/详情卡与满高窗控）；`PARITY_REPORT_OK 12/12`、`GPUI_PARITY_OK`、
  `GPUI_GATE_OK 12 项`。性能沿用 `docs/29` 第 39 轮：20k 首帧 561/569/607ms、WS 106.8–107.0MB、idle 0.094/0.062/0s/5s、
  render p95 0.49ms；无新功能/UI/性能读数。
- **NSH**（`docs/21 §21–§22`，`f82061a`）：第 21 轮 + 续后无新变更；71/71 ×2 入 CI `nsh-shell`；最终包
  `Orbit.exe` 54,268,928 B / zip 32,716,099 B；20k 窗口可见 91ms / WS 123.5MB / idle 0.016s/5s、50k 22ms /
  155.9MB / 0、100k 43ms / 195.3MB / 0；`nsh-parity` 共享 131；无同口径首帧/p95、签名安装更新/UIA/IME/DPI。
- **Tauri**：只读参考基线，无新一轮壳层变更；CI/Release 触发已恢复（`eb0e12d`）。
- **本机复跑（2026-12-21）**：`rune-parity`、`ui-entry-parity`、`cross-shell-geometry`、`rune-style-audit`、
  `rune-gate --gate` 全绿；`apps/desktop-rune` `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1`
  **214 passed / 0 failed**（5.74s）。

### 1.2 评分口径与计算规则

1. **维度**：UI 表现力（30%）、功能覆盖（40%）、运行时性能（30%），共 **19 个细分项**（6 + 7 + 6）。
2. **原始分**：每个细分项按 §2.3 的可量化锚点落 **1–10 整数分**；维度内「原始均分」= 该维度 6/7 项原始分的
   算术平均（保留两位小数，仅展示用）。
3. **权重**：按 §3 的逐项权重（总和 **100%**）分配；权重按「本项目用户的日常使用优先级」设定，不以框架名气或
   实现难度赋权。本轮沿用 2026-12-19 已确认权重，保持跨轮可比。
4. **折算分**：`折算分 = 原始分 ÷ 10 × 权重占比 × 100`（等价于 `原始分 × 权重占比 × 10`）。例如 U1 权重 6%、
   原始 9 分 → `9 ÷ 10 × 6 = 5.40`，该项满分 6.00。
5. **维度折算**：维度内各细项折算分求和（UI 满分 30、功能满分 40、性能满分 30）。
6. **总得分**：三维折算分求和（满分 100）；展示保留两位小数，**总分由未舍入分项直接求和后再四舍五入**；
   本报告 19 项权重×10 后均为 0.05 的整数倍，四壳总分无舍入漂移。
7. **证据等级**：每个判定至少标注 A/B/C；同一项混合证据时以最低等级说明其边界。
8. **缺失指标封顶**（不改写实测、不把缺失当达标）：
   - P1（启动/首帧）、P2（20k 稳态内存）、P4（空闲 CPU）**缺 20k 或 5s 口径 → 最高 7 分**；
   - P3（滚动/渲染 p95）**缺同口径 p95 → 最高 6 分**；P3 补充：以主滚动/交互 update p95 落基础档位（9 档
     ≤4ms、8 档 ≤8ms），默认路径无 GPU present 时最高 7 分；
   - P6（大数据扩展）**无 20k+ 实测 → 最高 6 分**。
9. **可比性红线**：
   - 启动口径：Tauri 为「进程启动 → 主窗可见」；GPUI/Rune 为「首帧/窗口可见」；NSH 的 `bootMs` 为
     「进程出现 → 主窗口句柄可见」，**不是可交互首帧**。只用于方向性比较，不直接相除。
   - 内存口径：Tauri 为 `orbit.exe` + WebView2 子进程树 WS；GPUI/Rune/NSH 为单进程 WS（Rune 另报 private）。
   - `p95`：Tauri / NSH 无同口径 render p95，按缺失封顶 6 分；Rune 的交互 update p95 不含 GPU present，
     `present_probe` p95 26.692ms 含 60Hz 等待，不与 GPUI render p95（0.49ms）等值。
   - P5 包体：Tauri 无本机签名安装包读数，以 exe 16.3MB（C 级代理）记；NSH 只有便携 zip（非安装器）。
10. **2026-12-21 R50 复评相对 `docs/34` 的评分变化（只在新证据跨档或纠正旧口径时改分）**：

    | 壳 | 分项 | docs/34（12-20 R49） | 本轮 | 依据 |
    |---|---|---:|---:|---|
    | Tauri / GPUI / NSH | 全部 19 项 | 原样 | 原样（84.20 / 87.50 / 78.00） | 无新壳层变更/新读数 |
    | Rune | U3 | 7（默认 CpuPainter opaque、无 Mica、`wheel_glide(false)`） | **8** | R50 恢复 Windows 真窗默认 GPU/Mica + 滚轮滑行，`present_probe` GPU 20k p95 26.692ms / 交互 update p95 ≤7.981ms，`ORBIT_RUNE_CPU=1` 仅回退；未到 9 档（present p95 仍高于 16.7ms 帧预算，且上游输入/菜单 2 项硬编码仍在） |
    | Rune | P2 | 10（93.8/93.6MB） | **9** | R50 默认 GPU/Mica 20k WS **125.2/124.9MB**（≤130MB 落 9；≤100MB 的 10 档不再满足）；CPU 回退 `ORBIT_RUNE_CPU=1` 96.4/96.3MB 作为降级路径登记 |
    | Rune | P3 | 7（默认无 GPU present 封顶） | **8** | 默认路径已启用 GPU present；`perf_interact` 上界 tapBoard 7.981 / tapList 6.349 / scroll 4.582 / openTask 5.058ms（≤8ms 落 8；≤4ms 的 9 档未达）；`present_probe` p95 26.692ms（阈值 30ms，趋势段守基线） |
    | Rune | P5 / P6 | 8 / 9 | 8 / 9（维持，读数刷新） | NSIS **19.85MiB**（≤20MB 落 8；≤15MB 的 9 档未达）；100k **193.0MB**（≤240 落 9；≤150MB 的 10 档未达）；`verify_snapshot 100001` >100k 键集分页到 200k 不截断 |
    | Rune | U4 / U5 / F4 / F5 / F7 | 8 / 9 / 8 / 8 / 8 | 维持 | 主题预设/Mica 恢复改善体验但仍无真实 175% 矩阵、跨平台单测与读屏；NSIS 已重打但真实签名升级未跑；非 Win 真机未验；无 e2e/视觉/DPI CI |

    > **与 `docs/34` 的差异**：Rune U3 7→8（+0.40）、P2 10→9（−0.60）、P3 7→8（+0.50）净 **+0.30**，总分
    > **84.20 → 84.50**；Tauri 84.20、GPUI 87.50、NSH 78.00 不变。排序变为 **GPUI 87.50 > Rune 84.50 >
    > Tauri 84.20（参考基线，不再维护）> NSH 78.00**。算术核验见 §4.1 与 §4.8。

### 1.3 四段结构对照

本报告严格包含四段：§一 **填写说明** → §二 **评分维度定义与量化标准** → §三 **权重分配依据** → §四 **评分结果汇总**
（逐项折算明细、总评表、分维度结论、逐项依据、官方特性交叉印证、最优适用场景、未验证边界、R51 优化计划表）。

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
| | U3 | 动效/交互反馈 | 弹层/菜单/页面入退场、焦点安全、键盘可达、减少动效、材质连续性 | 动效时长/行为测试、交互探针、present 探针、源码核查 |
| | U4 | 主题/DPI/字体 | 亮暗/自定义主题/主题预设、字体家族/字号/字重/状态栏字号、Mica/材质、共享偏好键、DPI 矩阵 | 偏好门禁、主题 token、DPI 截图/断言 |
| | U5 | 复杂视图表现力 | 列表/表格/看板/日历五档/四象限/统计/时间轴/周回顾/Logbook/分诊/规划/搜索/命令面板/设置等 | 视图文件数、入口门禁、`ui-entry-parity`、截图 |
| | U6 | 文本/IME/无障碍 | 中文 IME 组合输入、UIA/读屏树、键盘语义 | UIA 探针、IME 实测、无头可访问性查询 |
| 功能覆盖（40%） | F1 | 业务命令覆盖 | 对齐 Tauri `orbit-core` 命令面，白名单外无缺口，P0=0，P1 缺口计数 | `gpui-parity` / `rune-parity` / `nsh-parity` |
| | F2 | 页面/入口覆盖 | 5 顶层路由 + 13 设置分区 + 全部弹层/二级入口 | `ui-entry-parity`、源码路由/设置分区 |
| | F3 | 系统集成 | 托盘/通知/全局热键/单实例/自启/文件对话框/静默启动/退出模式，真机注册验证 | `nsh.json`、系统插件/原生 API、真机验证记录 |
| | F4 | 发布/更新/安装 | 安装包、更新清单、签名校验、真实跨版本升级、CI/发布作业 | `release.yml`、`latest-*.json`、安装器/升级记录 |
| | F5 | 数据安全/配置 | core SQLCipher/PBKDF2 600k/AES-256-GCM；主密码、同步密钥、凭据库/CEK、共享偏好隔离与原子写 | 源码、门禁、文档记录 |
| | F6 | 平台覆盖 | Windows/macOS/Linux 真机验证、构建/CI 与交付审批 | 真机记录、CI job、发布脚本 |
| | F7 | 测试/自动化 | 单测、无头交互、e2e、视觉/几何、性能门禁、CI 接入 | 测试命令输出、CI 配置、门禁脚本 |
| 运行时性能（30%） | P1 | 20k 启动/首帧 | 20k 数据集冷/暖启动到窗口可见或可交互首帧 | `perf_probe`、`gpui-gate`、`rune-gate`、NSH fixture 探针 |
| | P2 | 20k 稳态内存 | 20k 数据集启动后 6s/12s 稳态 WS（Tauri 为进程树） | 同 P1 探针/基线 JSON |
| | P3 | 滚动/渲染 p95 | 滚动/交互更新或渲染帧 p95；无同口径数据视为关键指标缺失 | `ORBIT_FRAME_TRACE`、`perf_interact`、`present_probe`、源码虚拟化核查 |
| | P4 | 空闲 CPU | 首帧后稳态 5s 空闲窗口 CPU 时间 | 探针（`s/5s`） |
| | P5 | 安装包体积 | NSIS/DMG/AppImage/zip 或可交付包体（代理证据需标注） | 构建产物字节数/门禁 |
| | P6 | 大数据扩展 | 50k/100k 首帧、内存、快照不截断、列表虚拟窗/分页 | 大库探针、快照探针、源码 |

### 2.3 分项判定锚点（每个分值对应规则）

#### UI 表现力（6 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| U1 | 几何/像素一致性 | 10 项几何 + 64 场景 + 亮暗 + 150% + 175% + 跨壳门禁 | 主几何门禁全过 + 1280×832/150% 场景，无 175% 全矩阵 | 主几何断言通过，无跨壳门禁/无高 DPI 矩阵 | 主几何对齐但有可见布局残差 | 仅大块布局对齐 | 仅窗口尺寸对齐 | 未对齐 |
| U2 | 原语/组件完整度 | 所有页面只用共享原语，无一次性样式 | ≥95% 页面走原语，1–2 项 P2 | ≥90%，3–5 项 P2 | ≥80% 或存在关键控件手搓/无审计门禁 | 60–80% | <60% | 无原语层 |
| U3 | 动效/交互反馈 | 所有弹层/菜单/页面有入退场 + 减少动效 + 键盘焦点安全 + 默认 GPU present 且 present p95 ≤16.7ms | 主路径对齐，默认 GPU/Mica 成立，存在 1–2 项 P2（如 present p95 16.7–33.4ms） | 主路径动效成立，交互 update p95 ≤8ms，3–5 项 P2/材质回退 | 关键弹层/菜单缺动效，或平台回退打断动效/材质 | 仅基础 hover/press + 局部 transition | 无统一动效 | 无 |
| U4 | 主题/DPI/字体 | 亮暗 + 自定义/预设 + 字体三轴 + Mica + 175% 验证 + 共享键 | 亮暗 + 自定义/预设 + 字体/缩放档位 + Mica，无真实 175% 全矩阵 | 亮暗 + 字体/缩放档位 + 自有或共享偏好，无 175%/无跨平台全验 | 仅亮暗 | 仅跟随系统 | 单主题 | 无 |
| U5 | 复杂视图表现力 | Tauri 全部视图（含 logbook/timeline/triage/weekly review/plan day）+ 交互 | 全部主视图 + 1 项长尾深度差 | 全部主视图，2 项长尾 | 缺 1 个主视图 | 缺 2 个以上主视图 | 仅列表/看板 | 仅列表 |
| U6 | 文本/IME/无障碍 | 三平台 IME + 三平台读屏 | Windows UIA + IME 实测（或 WebView 同口径已知） | 仅 UIA 探针 | 键盘可达 + 非稳定 IME 探针 | 基础输入 + accessibilityLabel/role，无 OS 级验证 | 输入可用但无验证 | 不可用 |

#### 功能覆盖（7 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| F1 | 业务命令覆盖 | Tauri 独有 0 项 | 仅白名单形态差异，P0=0 | 1–2 项 P1 缺口 | 3–5 项 P1 缺口 | 半数主路径 | 仅 CRUD | 只读 |
| F2 | 页面/入口覆盖 | 5 路由 + 13 设置分区 + 全部弹层 | 同左，深度差 1 项 | 缺 1 个入口/分区 | 缺 2 项二级入口 | 缺 3 项以上 | 仅主列表 | 仅单页 |
| F3 | 系统集成 | 托盘/通知/热键/单实例/自启/文件对话框，三平台 | 全部 Windows 真实验证 | 1 项缺失或部分 | 2 项缺失或真实注册未验证 | 仅托盘 | 仅通知 | 无 |
| F4 | 发布/更新/安装 | 三平台签名 + 真实跨版本升级 | 三平台接线 + Windows 真实升级 | Windows 安装包 + 更新清单 + 发布作业，签名升级未跑 | 仅 NSIS/清单接线但签名升级未跑、CI 未绿 | 仅便携包/脚本，安装器未编译、清单未签名 | 仅构建 | 无安装包 |
| F5 | 数据安全/配置 | 加密配置 + 三平台凭据库（真机） | Windows CEK/凭据库 | Windows only，mac/Linux 降级或配置存库 | 仅有 core 加密 | 部分配置明文 | 仅主密码 | 无 |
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
> P3 补充：以主滚动/交互 update p95 落档；最差主交互 update p95 >8ms 或默认路径无 GPU present 时最高 7 分；
> `present_probe`（含 60Hz 等待）作为趋势门禁证据，不与 render p95 等值。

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

> 权重是「本项目用户优先级」参数，不是框架固有属性。本轮保持与 `docs/34` 相同权重以确保跨轮可比。

## 四、评分结果汇总（模块 4）

### 4.1 逐项原始得分、权重与折算明细

> 单元格格式：**原始分 / 折算分**（折算分满分 = 该细项权重×10，如 U1 6% → 满分 6.0）。四列顺序：Tauri / GPUI / Rune / NSH。

| 编号 | 细分项 | 权重 | Tauri | GPUI | Rune | NSH | 依据摘要（详见 §4.4） |
|---|---|---:|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | 8 / 4.80 | Tauri 规格源；GPUI 10 项几何+64 场景 150%；Rune 10 项跨壳 + 1280/900×600×1.0/1.5/1.75 零 Escape；NSH 9/10 且无 DPI 矩阵 |
| U2 | 原语/组件完整度 | 5% | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | 7 / 3.50 | Tauri shadcn/Radix；GPUI gpui-kit 1.0.0；Rune 样式审计 32/32，余 2 项上游硬编码；NSH 自建 kit，页面仍一次性样式 |
| U3 | 动效/交互反馈 | 4% | 8 / 3.20 | 9 / 3.60 | 8 / 3.20 | 7 / 2.80 | GPUI 167ms 双向遮罩/焦点；Rune R50 默认 GPU/Mica + wheel_glide、reduced-motion/对比度/文本缩放，present p95 26.692ms、交互 update p95 ≤7.981ms；NSH 菜单/拖拽过渡但缺全量对话框/页面续播探针 |
| U4 | 主题/DPI/字体 | 4% | 9 / 3.60 | 8 / 3.20 | 8 / 3.20 | 8 / 3.20 | Tauri 主题/自定义/字体三轴；GPUI 20 共享键、无真实 175%；Rune R50 默认+5 主题预设/Mica/字号/字重，独立 settings.json 无跨壳镜像、无真实 175%/读屏全验；NSH Mica+预设/自定义/字号/字重但无共享键/DPI 矩阵 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | 8 / 4.80 | Tauri 28 视图；GPUI 20 视图；Rune 14 视图覆盖列表/五档日历/看板/表格/矩阵/统计/回顾/分诊/规划/搜索/命令面板；NSH 全主视图，时间轴跨零点/面板深度差 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 7 / 3.50 | 6 / 3.00 | Tauri WebView2（C）；GPUI Windows UIA 20 复选框 + IME「你好」；Rune AccessKit/UIA 探针、IME 不稳；NSH 原生输入+角色/键盘导航，无 OS 级探针 |
| F1 | 业务命令覆盖 | 9% | 10 / 9.00 | 9 / 8.10 | 9 / 8.10 | 9 / 8.10 | Tauri 187 命令参考；GPUI 131/30/13、Rune 123/38/12、NSH 131/30/8 全白名单；R50 Rune 增 `list_todo_tasks_page_with_description` |

| F2 | 页面/入口覆盖 | 6% | 10 / 6.00 | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | `ui-entry-parity` 13 设置分区/5 路由/20 共享偏好键；三壳入口全过；NSH 余 1 项深度差 |
| F3 | 系统集成 | 6% | 10 / 6.00 | 9 / 5.40 | 8 / 4.80 | 7 / 4.20 | Tauri 插件全；GPUI 六项 Windows 验证；Rune 托盘/热键/通知/单实例/自启/文件对话框有，非 Win 真机未验；NSH 代码齐全但真实注册未验、仅 Windows |
| F4 | 发布/更新/安装 | 6% | 10 / 6.00 | 7 / 4.20 | 8 / 4.80 | 6 / 3.60 | Tauri 三平台签名更新参考；GPUI/Rune 真实签名升级未跑（Rune R50 NSIS 19.85MiB + latest-rune + 三平台作业）；NSH 便携 zip 32.7MB、无编译安装器/签名清单 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | 8 / 4.00 | 共用 core 加密；Tauri/GPUI 系统凭据库；Rune keyring 三平台目标已接线但仅 Windows 实测；NSH 凭据/session_token 存 SyncConfigRepo |
| F6 | 平台覆盖 | 4% | 9 / 3.60 | 7 / 2.80 | 7 / 2.80 | 7 / 2.80 | Tauri 三平台发布；GPUI/Rune Windows 验证 + 跨平台接线；NSH 仅 Windows |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | 9 / 3.60 | 8 / 3.20 | 8 / 3.20 | Tauri 839 vitest+86 e2e；GPUI 146×2+workflow+门禁；Rune 214×2+workflow+17 项 gate+定时交互探针，无 e2e/视觉/DPI CI；NSH 71×2 入 CI+门禁，缺视觉/DPI/e2e/性能 CI |
| P1 | 20k 启动/首帧 | 6% | 5 / 3.00 | 8 / 4.80 | 9 / 5.40 | 9 / 5.40 | Tauri 1309–2464ms；GPUI 561–607ms（中位 569）；Rune 86ms（50k 65ms、100k 62ms）；NSH 窗口可见 91ms（代理口径） |
| P2 | 20k 稳态内存 | 6% | 5 / 3.00 | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | Tauri 359–472MB 进程树；GPUI 106.8–107.0MB；Rune GPU/Mica 默认 125.2/124.9MB（CPU 回退 96.4/96.3MB）；NSH 123.5–125.8MB |
| P3 | 滚动/渲染 p95 | 5% | 6 / 3.00 | 10 / 5.00 | 8 / 4.00 | 6 / 3.00 | GPUI render p95 0.49ms；Rune update p95 tapBoard 7.981/tapList 6.349/scroll 4.582/openTask 5.058ms，present p95 26.692ms（GPU 默认）；Tauri/NSH 无同口径 p95 |
| P4 | 空闲 CPU | 5% | 8 / 4.00 | 9 / 4.50 | 10 / 5.00 | 10 / 5.00 | Tauri 0.18–0.43s/5s；GPUI 0.094/0.062/0s/5s（中位 0.062）；Rune 0.0×3（20k/50k/100k）；NSH 0–0.047/0–0.016/0s/5s |
| P5 | 安装包体积 | 3% | 8 / 2.40 | 9 / 2.70 | 8 / 2.40 | 6 / 1.80 | Tauri exe 16.3MB 无签名安装器（C）；GPUI NSIS 13.8MB；Rune NSIS 19.85MiB（exe 75.27MiB）；NSH zip 32.7MB |
| P6 | 大数据扩展 | 5% | 7 / 3.50 | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | Tauri 50k/100k 探针待干净复采；GPUI 100k 172–181.6MB；Rune 100k 62ms/193.0MB、100001 行不截断、分页上限 200k；NSH 100k 43ms/195.3MB、snapshot 仍 100k 全量 |
| **合计** | | **100%** | **84.20** | **87.50** | **84.50** | **78.00** | 分项折算分求和（19 项权重×10） |

### 4.2 总评表（按要求的维度汇总格式）

| 维度（权重） | 指标 | Tauri | GPUI | Rune | NSH | 相对 Tauri 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| UI 表现力（30%） | 6 项原始均分 / 折算 | 8.83 / 26.60 | 8.83 / 26.60 | 8.17 / 24.70 | 7.33 / 22.10 | GPUI 全面对齐+局部超越；Rune 主体对齐未全面（动效/材质已补齐，主题/DPI/IME 仍有边界）；NSH 未对齐、差距明显 |
| 功能覆盖（40%） | 7 项原始均分 / 折算 | 9.57 / 38.70 | 8.43 / 34.00 | 8.14 / 33.10 | 7.71 / 31.30 | GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距 |
| 运行时性能（30%） | 6 项原始均分 / 折算 | 6.50 / 18.90 | 9.00 / 26.90 | 8.83 / 26.70 | 8.00 / 24.60 | GPUI / Rune 全面超越；NSH 已测项部分超越，但缺可交互首帧与同口径 p95、包体落后，未全面对齐 |
| 100 分制总分 | 加权求和 | **84.20** | **87.50** | **84.50** | **78.00** | 按本项目日常使用优先级排序：**GPUI > Rune > Tauri（参考基线，不再维护）> NSH** |

> 读表提醒：Rune P2 由 10→9（GPU/Mica 默认 125MB）而 P3 由 7→8（默认启用 GPU present），
> U3 由 7→8（Mica/滚轮滑行恢复），净 +0.30，Rune 首次在总分上超过参考基线 Tauri（84.50 vs 84.20）；
> 但 Rune 的 U6、F3/F4/F5/F6/F7、U4 等边界仍在，**不能据此宣称全面替代 Tauri 的三平台发行能力**。

### 4.3 分维度结论（对齐 / 超越 / 差距判定）

#### 4.3.1 UI 表现力：GPUI 全面对齐并局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显

- **GPUI（26.60 / 30，原始均分 8.83，与 Tauri 持平）**：10 项几何门禁 + 64 场景 150% DPI、13 设置分区/5 路由/
  20 共享偏好键全过；20 视图文件覆盖日历五档/看板/矩阵/统计/周回顾/规划今天/分诊/命令面板；`d333daa` 完成
  Apple 风格浮起侧栏/详情卡与满高窗控。U3 9 > 8（167ms 共享遮罩双向、对话框续播、焦点安全、原生 GPU）；
  U4 8 < 9（175% 全场景、NVDA/VoiceOver/Orca、mac/Linux 真机仍是宿主边界）。
- **Rune（24.70 / 30，原始均分 8.17）**：
  - **主体对齐**：10 项跨壳几何与 GPUI 同值；R45/R48/R49 全表面零 Escape（1280×832、900×600 × 1.0/1.5/1.75 七组，
    含日历五档 + 详情并排 + 状态栏长撤销块）；R50 补主题预设（默认墨色 + 5 套 Tauri 预设）、恢复默认 GPU/Mica +
    `wheel_glide`、900×600 表格横向滚动、跨壳圆角/字阶/色板 token 门禁；14 视图覆盖五档日历、看板、表格、矩阵、
    统计热力图、回顾/项目回顾、分诊、规划今天、全局搜索、命令面板；样式审计 32/32。
  - **改善但未全面**：U3 由 7→8（Mica/滚轮滑行/减少动效/高对比/文本缩放已接，但 `present_probe` p95 26.692ms
    仍高于 16.7ms 帧预算，CPU 回退与上游 2 项硬编码保留）；U4 8（默认+5 预设/Mica/字号/字重成立，但真实 175%
    DPI 矩阵、读屏实机、跨平台以及跨壳偏好镜像未闭环）；U6 7（IME 探针不稳、无读屏实机）；U2 8（输入框 boxed 面、
    菜单 icon16/gap10 两项上游硬编码）。**R51 继续对齐**：矩阵象限标签/罗马徽标/顶缘色带、统计页页面级空态、
    今日条容量标签等（见 §4.7）。
- **NSH（22.10 / 30，原始均分 7.33）**：几何门禁 9/10（`settings_title=13` 设计差异）、Mica/自绘窗口钮/五档字号、
  5 套主题预设 + 自定义、Apple-inspired token；但无 DPI 矩阵、页面一次性样式与无原语审计（U2 7）、无全量
  对话框/页面入退场续播与焦点归还探针（U3 7）、无字体家族/共享键/DPI 矩阵（U4 8）、时间轴跨零点截断与面板
  深度差（U5 8）、无 OS 级 UIA/IME/读屏验证（U6 6）。

#### 4.3.2 功能覆盖：GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距

- **GPUI（34.00 / 40，原始均分 8.43）**：`gpui-parity` 共享 131 项、Tauri 独有 30 / GPUI 独有 13 全白名单、P0=0；
  `ui-entry-parity` 全过；F1/F2/F3/F5/F7 均 9；Windows 托盘/通知/热键/单实例/自启/文件对话框已验证；
  146×2 `pure_logic` + workflow 3 + ui_behavior 5 + parity-report 12/12 + gpui-gate 12 项。F4=7（真实签名升级未跑、
  `gpui-shell-unix` CI 未验）、F6=7（mac/Linux 真机未验）。
- **Rune（33.10 / 40，原始均分 8.14）**：
  - **核心对齐**：`rune-parity` 共享 123 项，Tauri 独有 38 / Rune 独有 12 全白名单（R50 增 `list_todo_tasks_page_with_description`）；
  214×2 单测、workflow、八门禁、present probe、perf_interact（阈值 2/8/8/8/8ms）、`rune-probes.yml` 定时 headless
  交互探针；13 设置分区/5 路由/20 偏好键全过；R50 补 NSIS 19.85MiB 重打、`>100k` 键集分页至 200k、主题预设、
  回收站 3s 冷静期、跨壳 token 门禁。
  - **长尾差距**：F3=8（非 Windows 真机凭据/注册未验）；F4=8（真实签名跨版本升级未跑）；F5=8（keyring 三平台目标
  已接线但仅 Windows 实测）；F6=7（mac/Linux 真机未验）；F7=8（无 e2e/视觉/DPI CI）；U6=7（IME/读屏）。
    **功能面并无主路径缺失**，剩余为验证/平台/发行闭环与少量 UI 细节（R51 计划补齐矩阵/统计/批量/搜索/更新细节）。
- **NSH（31.30 / 40，原始均分 7.71）**：`nsh-parity` 共享 131 项、Tauri 独有 30 / NSH 独有 8 全白名单、流程 50+ 项、
  零 `nsh-miuix`；13 设置分区/主入口全部接入；第 16–21 轮落地 NLP v2、日历五档、分诊、周回顾、项目回顾、
  Logbook、命令面板、全局搜索、规划今天、Markdown、拖拽、批量、提醒、键盘导航、筛选器、主题预设、云备份、
  后台备份、`sync_on_change`、STS `session_token`；71/71 ×2 入 CI。F3=7（真实注册未验、仅 Windows）、F4=6
  （仅便携 zip、`.iss` 未编译、清单未签名）、F5=8（凭据存 SyncConfigRepo）、F6=7、F7=8。

#### 4.3.3 运行时性能：GPUI / Rune 全面超越 Tauri；NSH 已测项部分超越、未全面对齐

- **GPUI（26.90 / 30，原始均分 9.00）**：20k 首帧 561–607ms vs Tauri 1309–2464ms；20k WS 106.8–107.0MB vs
  Tauri 359–472MB；idle 0.094/0.062/0s/5s（中位 0.062）；render p95 0.49ms；100k 172–181.6MB；`gpui-gate --gate`
  12 项全过。**全面超越**（P4 因新读数由 10 校正为 9）。
- **Rune（26.70 / 30，原始均分 8.83）**：R50 真窗 GPU/Mica 默认 20k 暖启 **84/86ms**、WS **125.2/124.9MB**、
  private 92.9/92.8MB、idle 0.0×2；50k 65/62ms、157.3/158.9MB；100k 62ms、**193.0MB**、idle 0.0；`perf_interact`
  上界 idle 0.06 / tapBoard **7.981** / tapList 6.349 / scroll 4.582 / openTask 5.058ms；`present_probe` p50 10.453 /
  p95 26.692 / max 59.4ms（阈值 12/30/60）；`rune-gate` 17 项全过；`>100k` 键集分页到 200k、100001 行
  `verify_snapshot` 全量。相对 Tauri 启动/内存/空闲/50k/100k 明显领先，**全面超越**（P2 因 GPU 默认 125MB 落 9，
  CPU 回退 96.4MB 保留；P5 与 Tauri 同档 8）。
- **NSH（24.60 / 30，原始均分 8.00）**：20k 窗口可见 91ms（非可交互首帧）、WS 123.5–125.8MB、idle 0–0.047s/5s；
  50k 22ms/155.9MB/0；100k 43ms/195.3MB/0；无同口径 render/scroll p95（P3 封顶 6）；看板/日历/四象限仍窗口化；
  snapshot 100k 全量上限；包体 zip 32.7MB（P5=6）。已测项部分超越，**不能判定全面超越**。

### 4.4 逐项判定依据（实测 / 仓库证据 / 文档）

#### UI 表现力

- **U1 几何/像素一致性**：
  - Tauri（9，B）：`docs/04` 定义 1280×832、标题栏 48、动作行 32、状态栏 31、侧栏 184、详情 348、行高 30；
    扣分在 WebView 字体度量/滚动条/系统缩放可能 1–2px 差且无 175% 矩阵。
  - GPUI（9，A/B）：10 项几何门禁 + 64 场景 150% DPI；175% 与全暗色矩阵未完成。
  - Rune（9，A/B）：`cross-shell-geometry` 10 项 × GPUI/Rune 同值 + R50 圆角 4/字阶 4/色板 6 token；R45/R48/R49
    全表面零 Escape 七组（含日历五档+详情并排+状态栏长撤销块）；R50 900×600 表格横向滚动用例；真实 175%
    实机矩阵与非 Win 未验。
  - NSH（8，B）：`App.test.tsx` 几何断言 1280/960/600/1200/840/760 响应式；`cross-shell-geometry` 9/10
    （`settings_title=13` 登记）；无 DPI 矩阵与全量截图。
- **U2 原语/组件完整度**：
  - Tauri（9，B）：shadcn/Radix 原语齐全，仍有少量页面级样式耦合。
  - GPUI（9，B）：gpui-kit 1.0.0 经 30+ 轮收口，无 vendor 补丁。
  - Rune（8，B）：`ui/widgets.rs` + rune-kit；`rune-style-audit` **32/32**；仍余输入框 boxed 面、菜单
    icon16/gap10 两项上游硬编码。
  - NSH（7，B）：`kit.tsx` 986 行/28 导出，页面仍有大量一次性工具类与自绘控件，无原语审计门禁。
- **U3 动效/交互反馈**：
  - Tauri（8，B）：CSS transition + Radix 弹层统一；Web 主线程长任务可打断，无系统级 reduced-motion 门禁。
  - GPUI（9，A/B）：167ms 共享遮罩双向、对话框续播、焦点安全、首帧 paint 重锚。
  - Rune（8，A/B）：R49 接系统 reduced-motion/高对比/文本缩放与 60/30fps 上限；R50 恢复 Windows 真窗默认
    GPU/Mica + `wheel_glide`（`ORBIT_RUNE_CPU=1` 回退），`present_probe` GPU 20k p50 10.453/p95 26.692/max 59.4ms，
    `perf_interact` tapBoard 7.981/tapList 6.349/scroll 4.582/openTask 5.058ms（≤8ms）；modal 退场 167ms、
    菜单进场 167ms、页面入场 250ms。未到 9 档：present p95 26.692ms 仍高于 16.7ms 帧预算，上游 2 项硬编码，
    并行构建时交互读数会离群需安静窗口复采（R50 已记录）。
  - NSH（7，B）：菜单入退场 `popupStartingClass`、按钮/图标钮/开关/色板/拖拽区 transition + `motion-reduce:`、
    toast；缺全量对话框/页面入退场续播与焦点归还探针。
- **U4 主题/DPI/字体**：
  - Tauri（9，B/C）：主题模式、自定义/预设、字体字号/字重、20 共享偏好键；DPI 交 WebView2/OS，无 175% 专项。
  - GPUI（8，B）：20 共享键双向镜像、深色 Mica、字体档位、150% 场景；175% 未验。
  - Rune（8，B）：13 分区/5 路由；R50 默认墨色 + 5 套 Tauri 同 id 预设（黑曜石/深海/暮光/翡翠夜/日光）与自定义
    强调色互斥、Mica 默认恢复、字号/字重/状态栏字号；`settings.json` 独立（与 GPUI 镜像不同），无真实 175% DPI
    矩阵与读屏实机，非 Windows 未验。
  - NSH（8，B）：nsh 0.10 Mica + 5 套主题预设 + 自定义 + 五档字号/字重；无字体家族/共享键/DPI 矩阵。
- **U5 复杂视图表现力**：
  - Tauri（9，B）：28 个视图/面板文件，覆盖列表/表格/看板/日历五档/四象限/统计/时间轴/回顾/Logbook/年度/
    分诊/周回顾/规划今天/标签/筛选器/命令面板/Markdown。
  - GPUI（9，A/B）：20 视图文件覆盖命令面板/新建/日期/详情/看板/标签/Markdown/矩阵/规划/重复/回顾/筛选/
    搜索/设置/统计/表格/分诊/周回顾/五档日历。
  - Rune（9，A/B）：14 视图模块覆盖看板（五维分组）、日历五档（月/周/日时间轴/议程/年）、日期选择、详情
    （子任务/评论/提醒/附件/关联/活动）、弹层、列表（Logbook 由「已完成」按完成日分组等价承载）、Markdown、
    矩阵（格内虚拟化）、回顾（周回顾/规划今天/分诊/项目回顾）、设置（检索/定位高亮）、统计（热力图月份刻度/
    星期标/图例）、表格（列显隐/拖拽列宽/窄窗横滚）、回收站；R50 增主题预设色板与 900 宽表格；R51 计划补
    矩阵视觉与统计空态。
  - NSH（8，B）：列表/表格/看板/日历五档/矩阵/统计/Logbook/分诊/周回顾/项目回顾/规划今天/全局搜索/命令面板/
    Markdown/标签/模板/筛选器/云备份；长尾：时间轴跨零点截断与部分面板深度差。
- **U6 文本/IME/无障碍**：
  - Tauri（9，C）：WebView2/Chromium 自带 IME 与可访问性树；本仓无 Tauri 侧 UIA/IME 实测探针。
  - GPUI（9，A/B）：实测 Windows UIA 20 个复选框（Off/On 名称正确）、IME 组合 `nihao` + 空格提交「你好」；
    NVDA/VoiceOver/Orca 与 mac/Linux 未验。
  - Rune（7，B）：AccessKit UIA 探针可读复选框/TogglePattern；脚本化 IME 非交互宿主不稳；无读屏实机验收；
    R48 补 48 处 focusable/Tab/focus ring，R49 补系统 reduced-motion/高对比/文本缩放，但不等同 OS 级无障碍验收。
  - NSH（6，B/C）：原生 `Input`/TextField + `accessibilityLabel`/`role`/`keymap` + 列表 j/k/↑↓/Enter 导航 +
    无头可访问性查询；无 OS 级 UIA/IME/读屏/175% 验证。

#### 功能覆盖

- **F1 业务命令覆盖**：
  - Tauri（10，A）：`#[tauri::command]` 187 个，参考实现。
  - GPUI（9，A）：`gpui-parity` 共享 131；Tauri 独有 30（白名单 30）；GPUI 独有 13（白名单 13）。
  - Rune（9，A）：`rune-parity` 共享 **123**；Tauri 独有 38（白名单 38）；Rune 独有 12（白名单 12）；流程 20 项全 ok；
    R50 新增 `list_todo_tasks_page_with_description`（RUNE_ONLY 登记）并保持 `RUNE_PARITY_OK`。
  - NSH（9，A/B）：`nsh-parity` 共享 131；Tauri 独有 30（白名单 30）；NSH 独有 8（白名单 8）；流程 50+ 项全 ok +
    零 `nsh-miuix`；同步进度/项目删除 5s 撤销已闭环。
- **F2 页面/入口覆盖**：
  - Tauri（10，A/B）：13 设置分类、5 顶层路由与全部弹层/视图参考源。
  - GPUI（9，A）：`ui-entry-parity` 13 设置分区/5 路由/20 共享偏好键全过。
  - Rune（9，A）：同门禁 13 分区/5 路由全 OK；R50 设置检索补主题预设；所有弹层（标签/筛选器/模板/项目/
    任务新建/周回顾/规划/分诊/CSV/日期/确认/主题编辑/删除确认）接入。
  - NSH（9，A/B）：13 设置分区齐全；`ViewKey` 15 项纳入 `ui-entry-parity`；剩余深度差 1 项。
- **F3 系统集成**：
  - Tauri（10，B）：tray/notification/global-shortcut/single-instance/autostart/window-state + tray.rs/
    mica_cmd/AUMID/通知调度器，三平台成熟。
  - GPUI（9，B）：托盘/通知/热键/单实例/自启/文件对话框六项 Windows 验证；mac/Linux 真机未验。
  - Rune（8，B）：托盘/全局热键 Alt+Shift+O/通知（含 AUMID/计划通知）/单实例/自启（`--hidden`）/文件对话框/
    keyring 三平台接线与 Windows 实测；非 Windows 真机未验。
  - NSH（7，B/C）：单实例/热键/托盘/自启/显式退出/Mica/46×32 窗口钮/保存对话框/附件拖放代码齐全；无头测试不触达
    真实注册表/热键/自启，仅 Windows。
- **F4 发布/更新/安装**：
  - Tauri（10，B/C）：三平台六键清单、GitHub Release、`latest.json` 单点合成与签名 updater 参考。
  - GPUI（7，B/C）：NSIS 13.8MB、`latest-gpui.json`、验签链与 release 作业接线；真实签名升级未跑，Unix CI 未验。
  - Rune（8，B/C）：R50 NSIS **20,809,649 B（19.85MiB）**、`latest-rune.json`、三平台 release 作业与平台键齐备、
    生产 release 78,930,432 B（75.27MiB）/ tooling 84,754,944 B；真实签名跨版本升级仍未跑 → 8。
  - NSH（6，B/C）：最终包 exe 54,268,928 B / zip 32,716,099 B、冒烟通过；`.iss` 未编译、`NSH_UPDATER_SECRET`
    未配置导致清单未签名/应用内安装不可用。
- **F5 数据安全/配置**：
  - 四壳共用 `orbit-core`：SQLCipher、PBKDF2 600k 单调不降级、同步 E2E AES-256-GCM、全量备份加密容器；无账号、无遥测。
  - Tauri（9，B）：系统凭据库 + `EncryptedConfigStorage`。
  - GPUI（9，B）：共享 `ui_preferences.json`（20 键合并写/None 删除/未知保留/`updated_at` 防倒流/损坏隔离/原子写）+
    Windows CEK/凭据库。
  - Rune（8，B）：keyring 三平台 target 依赖已接线（Windows Credential Manager / macOS Keychain / Linux Secret
    Service 同服务名账号），但仅 Windows 实测；同步/主密码/备份加密链路共用 core；偏好独立 `settings.json`
    原子写。非 Win 凭据未真机验证 → 8。
  - NSH（8，B）：主密码/同步加密/备份恢复/冲突恢复已接；同步凭据/`session_token` 存 `SyncConfigRepo` 字段，
    未接系统凭据库/CEK。
- **F6 平台覆盖**：
  - Tauri（9，B/C）：三平台发布与更新作业齐全，唯一跨三平台交付壳（参考归档）。
  - GPUI（7，B/C）：Windows 本机实测 + CI Unix job 未验 + 三平台脚本接线；mac/Linux 真机未验。
  - Rune（7，B/C）：Windows 本机实测 + 三平台 release 作业/打包脚本；mac/Linux 真机与凭据未验。
  - NSH（7，B/C）：Windows 源码/检查/无头测试/打包/冒烟记录齐全；mac/Linux 打包签名未接线。
- **F7 测试/自动化**：
  - Tauri（9，A/B）：839 vitest + 86 Playwright 冒烟；无同口径性能门禁。
  - GPUI（9，A/B）：`pure_logic` 146×2、`ui_behavior` 5、`workflow` 3、`parity-report` 12/12、`gpui-parity`、
    `gpui-gate` 12 项、几何/对齐门禁与 Windows/Unix CI；无 WebDriver 等价到屏 e2e。
  - Rune（8，A/B）：`cargo test --lib` **214×2**；`rune-gate` 17 项（含 present 趋势段）；`rune-probes.yml`
    定时 headless 交互探针；八门禁（parity/入口/跨壳几何含 token/样式审计/无界容器/OSS/版本/rune-gate）入 CI
    perf-gate；无 e2e/视觉回归/DPI CI，`perf_interact`/`present_probe` 真机路径不在 CI 实跑 → 8。
  - NSH（8，A/B）：`test.mjs` 71/71 ×2 入 CI `nsh-shell`、`nsh-parity` 131 + 流程 50+、`ui-entry-parity`、
    `cross-shell-geometry` 9/10、版本/无界/OSS 门禁；无视觉/DPI/e2e/性能 CI。

#### 运行时性能

**统一读数表（2026-12-21 R50 复评；`*` 为验收记录/历史基线，本日未重跑）**

| 指标 | Tauri | GPUI | Rune | NSH |
|---|---|---|---|---|
| 20k 启动/首帧 | 1309–2464 ms*（18ab）；12-15 冷启动异常待复采 | 首帧 561/569/607 ms（第 39 轮，中位 569） | GPU/Mica 暖启 **84/86 ms**（R50）；CPU 回退 65/68ms；50k 62–65ms；100k 62ms | 窗口可见 **91 ms**（非可交互首帧）；50k 22；100k 43 |
| 20k 稳态内存 | 359–472 MB WS（进程树）* | 106.8–107.0 MB（第 39 轮） | **125.2/124.9 MB** WS / private 92.9/92.8 MB（GPU/Mica 默认）；CPU 回退 96.4/96.3MB | **123.5–125.8 MB** WS |
| 空闲 CPU | 0.18–0.43 s/5s* | 0.094/0.062/0 s/5s（中位 0.062） | **0.0 s/5s** ×2（20k/50k/100k） | 20k 0–0.047 / 50k 0–0.016 / 100k 0 s/5s |
| 滚动/渲染 p95 | 无同口径 p95* | render p95 **0.49 ms** | update p95 idle 0.06 / tapBoard **7.981** / tapList 6.349 / scroll 4.582 / openTask 5.058 ms；present p50 10.453/p95 26.692/max 59.4（GPU 20k） | 无 p95；列表/表格/回收站 `List` 虚拟化，看板/四象限/日历窗口化 |
| 安装包/体积 | exe 16.3 MB*；无本机签名安装包 | NSIS 13.8 MB；exe 59.7 MiB | NSIS **19.85 MiB**；exe 75.27 MiB | 便携 zip **32.7 MB**；exe 54.3 MB；无编译安装器 |
| 大数据 | 50k/100k cold anomaly 待复采* | 50k 312.5 ms/119.2 MB；100k 172–181.6 MB* | 50k 62–65ms/157.3–158.9MB；100k 62ms/**193.0MB**；100001 行不截断 | 50k 22ms/155.9MB；100k 43ms/195.3MB（snapshot 100k 全量） |

- **P1：Tauri 5、GPUI 8、Rune 9、NSH 9。** Rune 86ms 满足 9 档（≤550；≤250 的 10 档因非 Win/真实 DPI/读屏边界不落）；
  NSH 91ms 为窗口可见代理，严格不承认则回落 7。
- **P2：Tauri 5、GPUI 9、Rune 9、NSH 9。** Rune 默认 GPU/Mica 125.2MB 落 9（≤130；≤100 的 10 档因默认路径不再满足）；
  CPU 回退 96.4MB 仅作降级路径记录，不改默认口径。
- **P3：Tauri 6、GPUI 10、Rune 8、NSH 6。** Rune 默认 GPU present，tapBoard 7.981/tapList 6.349/scroll 4.582/
  openTask 5.058ms（≤8 落 8；≤4 的 9 档未达）；present p95 26.692ms 入趋势门禁（12/30/60）。Tauri/NSH 无同口径 p95 落 6。
- **P4：Tauri 8、GPUI 9、Rune 10、NSH 10。** Rune 0.0×3 落 10；GPUI 中位 0.062 落 9；NSH 0–0.047 落 10。
- **P5：Tauri 8、GPUI 9、Rune 8、NSH 6。** Rune NSIS 19.85MiB 落 8（≤20；≤15 的 9 档未达）；GPUI 13.8MB 落 9；
  NSH zip 32.7MB 落 6。
- **P6：Tauri 7、GPUI 9、Rune 9、NSH 8。** Rune 100k 193.0MB/不截断（≤240 落 9；≤150 的 10 档未达），>100k
  键集分页至 200k；NSH 100k 195.3MB 但缺可交互首帧/p95、snapshot 仍 100k 全量上限落 8。

#### 官方框架特性与本项目实测交叉印证

- **Tauri 2**（<https://v2.tauri.app/>）：系统 WebView + 插件生态 + NSIS/MSI/DMG/AppImage/签名 updater，
  本项目 F4/F6/F7 印证其跨平台交付/更新链最完整；同时 P1/P2/P4 印证 WebView2 进程树架构成本
  （20k 进程树 359–472MB、idle 0.18–0.43s/5s、启动 1.3–2.5s）。现为参考项目。
- **GPUI 0.3.0 + gpui-kit 1.0.0**（<https://gpui.rs/>）：Zed 的 GPU 原生 UI 框架，无 WebView、单进程；
  本项目 P1/P2/P3/P6 与 U3/U6 印证其性能/交互细节优势；0.3.0 无全局 RTL/任意子树绘制期变换 API（docs/20）。
- **Rune + Rune Kit**（<https://github.com/anomalyco/rune>，R50 pin `c5cfdca44d`，dev）：原生 DX12/
  DirectComposition/Win32 + CpuPainter 回退。R50 实测印证 GPU/Mica 默认下窗口可见 86ms、20k WS 125.2MB、
  idle 0、100k 193MB、交互 update p95 ≤8ms、present p95 26.692ms、主题预设/3s 冷静期/键集分页/NSIS 19.85MiB；
  AMD 驱动 `amdxc64.dll` 高 CPU 问题以 `ORBIT_RUNE_CPU=1` 明确回退（96.4MB/65ms/idle 0）并文档化。
- **Native Shell 0.10 nightly**（docs/21，nightly `f82061a`）：纯 `nsh`/`nsh/base` 原生组件、TSX + Rust JSON
  路由、零第三方 UI 库/零 webview；0.10 含 Mica/自绘窗口钮/字号缩放/`List` 虚拟化/原生拖拽；本项目 131 共享 core API、
  13 设置分区、71×2 无头用例、32.7MB 便携包；无可交互首帧/p95、无签名安装更新/UIA/IME/DPI、仅 Windows。

### 4.5 最优适用场景判断

| 场景 | 首选 | 理由与边界 |
|---|---|---|
| 跨平台正式发行、签名自动更新、macOS/Linux 同步交付 | **Tauri（仅参考，不再维护）** | 三平台发布/更新链/插件生态最完整，是发版参考实现；代价是 20k 进程树 359–472MB、启动 1.3–2.5s。活跃壳要接此场景需先补真实签名升级与 mac/Linux 真机。 |
| Windows 单平台日常主壳、20k–100k 大库、低内存、高帧率、高保真交互 | **GPUI** | 20k 首帧 561–607ms、WS 106.8–107MB、render p95 0.49ms、100k 172–181.6MB、功能 P0=0；差在签名升级、mac/Linux、175%/读屏，空闲 CPU 中位 0.062 需优化。 |
| Windows 极速启动/极低空闲 CPU/更低磁盘与包体、大库、追新并行壳 | **Rune** | 窗口可见 86ms、20k WS 125.2MB（CPU 回退 96.4MB）、idle 0、100k 193MB、交互 p95 ≤8ms、NSIS 19.85MiB；总分 84.50 已略超 Tauri 参考基线；差在签名升级、非 Win 真机、IME/读屏、真实 175% 与 2 项上游硬编码。 |
| Windows 内测/小数据原型、纯 `nsh` 0.10 + TSX 薄 Rust 桥快速迭代 | **NSH** | 2.08 万行 TSX + 2,473 行 native、13 设置分区、全主视图、71×2 无头用例入 CI、Mica/窗口钮/列表虚拟化、可打包启动；缺可交互首帧/p95、签名安装更新、UIA/IME/DPI 真体验证、仅 Windows。 |
| 双壳并行/渐进替换 | **GPUI + Rune**（NSH 第四实验轨） | GPUI 做 Windows 日常高性能主壳，Rune 做极速/低占用/追新并行壳，共用 core/数据目录；NSH 不纳入正式交付矩阵直到 N-P0/N-P1 闭环；Tauri 仅参考归档。 |
| 唯一发行主壳（活跃三壳内） | **GPUI（Windows 日常）**，Rune 备选 | GPUI 总分 87.50 且功能 P0=0；Rune 84.50 功能核心对齐，仍差签名升级/平台/IME 与部分长尾；NSH 78.00 缺签名安装/更新与性能口径。 |
| 「轻量/低内存」单独作为卖点 | **Rune / GPUI / NSH 均有 20k–100k 证据** | Rune 20k 125.2MB（CPU 回退 96.4）/100k 193MB；GPUI 107MB/100k 181.6MB；NSH 123.5MB/195.3MB；NSH 缺 p95/安装器，Rune 默认 GPU/Mica（旧驱动可 CPU 回退）。 |

**两类框架的最优适用场景（框架类别层结论）**：

- **WebView 类（Tauri 2）**：最优场景是「**跨平台正式发行 + 生态/插件齐全 + 签名自动更新 + 团队前端栈复用**」。
  渲染/输入依赖系统 WebView，UI 迭代成本低、平台覆盖最完整；代价是启动、进程树内存与空闲 CPU 架构成本。
  本项目已将其转为只读参考基线。
- **原生渲染类（GPUI / Rune / NSH）**：最优场景是「**Windows 本地优先、大库常驻、低内存、高帧率、沉浸式原生交互**」。
  Windows 单平台内能明显超越 Tauri 运行时表现；跨平台真机、签名升级、无障碍/IME 高 DPI 与生态成熟度是共同短板。
  内部排序：**GPUI（Windows 日常主壳首选）> Rune（极速/低占用并行主壳，总分已略超 Tauri 参考）> NSH（追赶中）**。

### 4.6 未验证 / 不可比项（不宣称完成）

- **Tauri（参考归档）**：50k/100k 启动 9.9–16.6s 冷异常待干净复采；无同口径 render p95；无本机签名安装包读数；
  无 Tauri 侧 UIA/IME 实测探针；已转参考项目，T-P1/T-P2 归档不执行。
- **GPUI**：175% 全场景、NVDA/VoiceOver/Orca、mac/Linux 真机安装/IME/托盘、真实签名跨版本升级、
  `gpui-shell-unix` CI 未验；`baselines.json#gpui` 仍为 2026-12-16 旧轮基线（idleCpuPct 0.32 与第 39 轮不一致）。
- **Rune**：真实签名跨版本升级未跑；非 Windows 真机/keyring/IME/托盘未验；读屏/NVDA、真实 175% DPI 矩阵未闭环；
  `>100k` 硬上限 200k；2 项 rune-kit 硬编码（输入框 boxed 面、菜单 icon16/gap10）；无独立视觉回归；
  `perf_interact`/`present_probe` 真机路径未在 CI 实跑（定时 headless 交互探针已接）：
  RTX/AMD 旧驱动 `ORBIT_RUNE_CPU=1` 回退路径保留，GPU/Mica 默认基于 AMD 32.0.31007.5012 复验；系统文本缩放 200%+
  与字号组合未真机矩阵。
- **NSH**：`bootMs` 为窗口句柄可见而非可交互首帧；无 render/scroll p95；`snapshot` 仍 `page_size=100_000` 全量；
  仅便携 zip、`.iss` 未编译、`NSH_UPDATER_SECRET` 未配置；真实系统注册/UIA/IME/150%/175% DPI 未真机验证；
  mac/Linux 打包/签名未接线；`perf-probe` 未入 CI。
- **CI/自动化**：CI/Release 触发块已恢复（`eb0e12d`）；`nsh-shell` 含 `test.mjs`；GPUI/Rune/NSH 真机探针依赖 Windows
  交互桌面，不进 CI 实跑；Rune 新增 `rune-probes.yml` 定时跑 headless 交互探针。
- **范围外**：Flutter 移动端、`apps/mobile-cmp` 的并发 WIP 不在本次评估内。

### 4.7 R51 优化计划表（主攻 Rune：UI/功能全对齐并局部超出）

> 优先级：**P0** = 阻塞正式发行主壳的数据/安全/发布问题；**P1** = 主路径功能深度、性能证据、平台验证与关键闭环；
> **P2** = 打磨与自动化。工作量：S ≤0.5 天、M 1–2 天、L ≥3 天。
> 本轮执行原则：按 R51-1 → R51-5 顺序编码，每个独立大步骤完成即 commit 并推送 `origin/main`；每项均有无头/单测或门禁证据。
> 全部 Rune 项均在本轮执行；非 Rune 历史项（NSH/GPUI）保留在表末作跟踪，宿主边界项不伪造闭环。

| 编号 | 优先级 | 壳 | 当前缺口 / 证据（2026-12-21 R50 复评） | 优化动作 | 验收指标 | 工作量 | 状态 |
|---|---|---|---|---|---|---|---|
| R51-1 | P1 | Rune | 四象限标签仍为旧口径「紧急且重要/重要不紧急/紧急不重要/不紧急不重要」，且缺 Tauri/GPUI 的 Ⅰ-Ⅳ 罗马徽标、顶缘 3px 色带、象限色标题（`views/matrix.rs`） | 对齐展示名为「重要且紧急/重要不紧急/不重要但紧急/不重要不紧急」；格头罗马徽标 Ⅰ-Ⅳ + 语义色圆标；面板顶缘 3px 色带；标题用象限语义色；补无头用例断言标签/徽标/色带节点 | 矩阵渲染用例 + 零 Escape 七组不回归；截图目检；`cargo test --lib` 全绿 | S | 已完成 |
| R51-2 | P1 | Rune | 统计页 `total == 0` 仍渲染零值指标卡，Tauri 是页面级 EmptyState（`views/stats.rs`）；今日条缺「每日容量 + min」显式标签/默认占位/tooltip（`app.rs`） | 统计页无快照或 total=0 走页面级空态（与 Tauri 文案/图标语义对齐）；今日条补「每日容量」标签、`min` 单位、默认容量占位、容量提示 tooltip；补空态与 900×600 零 Escape 用例 | 空库统计页渲染 `stats-empty`；900×600/1280 零 Escape；截图目检 | S | 已完成 |
| R51-3 | P1 | Rune | 批量条缺 Tauri 的「移入进行中/移回待办」状态流转；「我的一天」批量只能加入不能移出且无撤销；批量移动项目未追加到目标项目尾序（Tauri `batchMoveToProject` 用 `midpoint` 推进）；批量项目菜单误用 `batch-priority-btn` 锚点且项目截断 200（`views/list.rs` / `state.rs` / `service.rs`） | 补 `batch-set-status` 动态按钮与撤销；`batch_my_day` 按选中集合动态「加入/移出」并记录 `BatchUndo::MyDay` 撤销；批量移动项目写目标项目尾序 position 并记录旧 project/position 撤销；修正菜单锚点为 `batch-project-btn`、移除 200 截断；补状态/撤销/尾序/锚点几何单测 | 新用例覆盖状态流转、MyDay 移出+撤销、项目尾序+撤销、锚点 rect 与 priority 按钮分离；全量测试与零 Escape | M | 已完成 |
| R51-4 | P2 | Rune | 全局搜索项目命中沿用灰色文件夹图标/中性标题，Tauri 用项目色点与标题着色；更新可用行只有「下载并安装」，缺 Tauri 的「复制下载链接」回退（`app.rs` / `views/settings.rs`） | 搜索结果项目图标/标题按 `hex_color` 着色；更新可用时增「复制下载链接」动作（复制 `update.url` + toast「下载链接已复制」），复刻 Tauri 失败手动下载口径；补单测/渲染用例 | 搜索项目行颜色与更新复制动作测试通过；`cargo test --lib` 全绿 | S | 已完成 |
| R51-5 | P1 | Rune | 需以最终代码复跑全部验证并分步提交 | `cargo fmt --all -- --check`、`cargo check --all-targets --features tooling`、`clippy --all-targets --features tooling -D warnings`、`cargo test --lib` ×2、八门禁（parity/入口/跨壳几何/样式/无界/OSS/版本/rune-gate）、零 Escape 与截图目检；每节点 commit + push | 全部 exit 0；`HEAD == origin/main`；工作区干净 | M | 已完成 |
| R51-6 | P2 | 文档/四壳 | 本报告为 R50 复评快照，实施后需回填 R51 结果；README/CHANGELOG/账本需同步 | 回填 `docs/35` R51 实施记录、CHANGELOG Unreleased、README、`.goal-loop-ledger.md`；保留 docs/30–34 历史原样 | 文档门禁/版本一致性通过；账本可追溯 | S | 已完成 |
| G-P1-1 | P1 | GPUI | 真实签名跨版本升级未跑、`gpui-shell-unix` CI 未验、mac/Linux 与 NVDA/VoiceOver/Orca/175% 未验；Apple 风格缺独立视觉回归 | 跑签名 vN-1→vN 升级；修绿 Unix CI；补 175% 亮暗截图/几何断言与读屏验收；补 Apple 风格截图/几何基线 | 签名升级成功；Unix CI 绿；读屏可读勾选/按钮名；175% 几何通过 | M/L | 跟踪（非本轮 Rune） |
| G-P1-2 | P1 | GPUI | 基线与最新读数漂移：`docs/29` 第 39 轮 idle 0.094/0.062/0s/5s，`baselines.json#gpui` 仍为旧值 0.32%（≈0.016s/5s） | 重采 20k/50k/100k/scroll/hidden/wake/exe/installer，更新 baseline/gate；排查 gpui 0.3.0 后空闲 CPU 上升根因 | baseline measuredAt 与当前 release 一致；idle ≤0.05 s/5s | S/M | 跟踪 |
| N-P0-1 | P0 | NSH | 签名安装/更新不可用：`.iss` 未编译、`NSH_UPDATER_SECRET` 未配置、仅便携 zip | 配置密钥、编译 Inno Setup 6 安装器、上传签名清单并实跑升级 | 签名安装器可安装；更新验签升级成功 | L | 跟踪（缺外部密钥/工具） |
| N-P1-1/2/4/5 | P1 | NSH | 性能口径、100k snapshot/虚拟化、系统集成真机、包体 | 补首帧/p95 探针、keyset 分页/虚拟化、UIA/IME/DPI、包体裁剪 | 同 docs/34 §4.7 | L | 跟踪 |
| N-P2-1/2、R-P2-1、X-P2-1 | P2 | 跨壳 | NSH 原语/探针/基线；Rune 视觉回归/非 Win；文档索引 | 后续批次分壳推进；Rune 本轮已关闭 R50 列出的主题/表格/present 趋势项 | 各壳门禁/文档同步 | S/M | 跟踪 |

> 说明：Tauri 专属项（原 T-P1-1 / T-P2-1）随 2026-12-19 转参考项目归档，不再执行；本轮执行范围 = R51-1…R51-6，
> 其余条目保持跟踪且不伪造闭环。

### 4.8 2026-12-21 复跑与验证记录（R50 基线 + R51 终验）

- **Rune 单测（R50 基线）**：`cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` → **214 passed / 0 failed**（5.74s）。- **Rune 单测（R51 终验）**：**228 passed / 0 failed ×2**；新增矩阵象限（2）、统计空态/今日条、批量状态/我的那一天/项目尾序/服务往返/900 批量条、搜索项目/更新复制、Kit 解析态/字号/输入 elevation、折叠减少动效、主题默认跟随系统、归档项目/日历滚轮跳日浮层/批量删除确认、损坏偏好隔离等用例。
- **Rune 检查（R51 终验）**：`cargo fmt --all -- --check`、`cargo check --all-targets --features tooling`、`cargo clippy --all-targets --features tooling -- -D warnings` 全部 exit 0（仅上游依赖及 core 既有非本壳 warning）。
- **门禁复跑**：`rune-parity` → 共 123 / Tauri 38 白名单 / Rune 12 白名单，流程 20 项 ok，`RUNE_PARITY_OK`；
  `ui-entry-parity` → `UI_ENTRY_PARITY_OK`（13 设置分区/5 路由/20 共享偏好键）；`cross-shell-geometry` →
  `CROSS_SHELL_GEOMETRY_OK`（10 几何 + 圆角/字阶/色板）；`rune-style-audit` → `RUNE_STYLE_AUDIT_OK（32/32）`；
  `audit-unbounded --gate` 0 命中；`oss-parity --gate` 通过；`bump-version --check` `VERSION_SYNC_OK 0.1.4`；
  `rune-gate --gate` → **`RUNE_GATE_OK（20 项）`**（新增 100k 启动/内存/空闲；`--record-*` 路径改 `process.cwd()` 修复定时工作流）。
- **R50 性能证据（沿用，2026-12-20）**：生产 release 78,930,432 B（75.27MiB，sha256 前 16 `0fa1aa6471f2de61`）、
  NSIS 20,809,649 B（19.85MiB，sha 前 16 `fe3954ac9b9f9169`）、tooling 84,754,944 B（80.83MiB，sha 前 16
  `4cfc3abcd17cf7cd`）、GPU/Mica 20k 86/84ms/125.2/124.9MB/private 92.9/92.8/idle 0、50k 65/62ms/158.9/157.3MB、
  100k 62ms/193.0MB/private 164.2MB、CPU 回退 96.4/96.3MB、100001 行 `VERIFY_SNAPSHOT_OK`、`perf_interact` 干净窗口
  两跑上界、`present_probe` 两跑、截图 `r50-*` 目检；R51 仅做壳层逻辑/UI 改动，未改快照/绘制热路径，未重跑发布包。
- **R51 截图目检（本机 gitignored `docs/screenshots/rune/`）**：`r51-matrix-1280.png`（四象限新标签/Ⅰ-Ⅳ 圆标/顶缘色带/
  着色标题/今日条「每日容量 480 min」）、`r51-stats-empty-1280.png`（空库统计页页面级空态）；无可见溢出/遮挡/错位。
- **GPUI 证据引用**：`docs/29` 第 39 轮、`docs/18aj` 第 35 轮、`perf-metrics/baselines.json#gpui`。
- **NSH 证据引用**：`docs/21 §22.3`（71/71 ×2、最终包、性能读数、冒烟）。
- **Tauri 证据引用**：`docs/33`/`docs/30`/`docs/18ab`（参考基线；187 命令、839 vitest+86 e2e、20k 1309–2464ms、
  WS 359–472MB、idle 0.18–0.43s/5s）。
- **评分复算**：19 项权重和 = 100；折算 = 原始×权重/10；总分 **Tauri 84.20 / GPUI 87.50 / Rune 84.50 / NSH 78.00**
  （维度折算：Tauri 26.60/38.70/18.90、GPUI 26.60/34.00/26.90、Rune 24.70/33.10/26.70、NSH 22.10/31.30/24.60）。

### 4.9 R51 实施结果（2026-12-21，Rune 对齐/超出审计补强）

| 步骤 | 提交 | 落地内容 | 验证 |
| --- | --- | --- | --- |
| R51-0 基线/计划 | `6091350` | 本报告四模块、19 项评分/权重/依据、分维度结论、适用场景与 R51 计划；docs/19 §63；docs/README 索引 | 报告落盘；基线条目全绿 |
| R51-1 矩阵对齐 | `fa96368` | 象限展示名对齐 Tauri；格头 Ⅰ-Ⅳ 罗马圆标、顶缘 3px 色带、象限色标题；`Palette::quadrant` 四色；测试含 900×600 零 Escape | 矩阵 2 用例；截图 `r51-matrix-1280.png` |
| R51-2 空态/今日条 | `36e230d` | 统计页 total=0 页面级空态；今日条「每日容量」标签 + 默认 480 占位 + `min` 单位 + 容量 tooltip | 空态/今日条用例；截图 `r51-stats-empty-1280.png` |
| R51-3 批量对齐/超出 | `db267be` | 批量「移入进行中/移回待办」+ 撤销；批量「我的一天」动态加入/移出 + 撤销；批量移动项目尾序 midpoint + 旧 project/position 撤销；修正项目菜单锚点 `batch-project-btn`、移除 200 截断；服务层 `restore_status`/`restore_my_day`/`move_to_project` | 状态/MyDay/尾序/服务往返/900 批量条 6 用例 |
| R51-4 搜索/更新 | `fe629a2` | 全局搜索项目图标/标题按项目色；更新可用时「复制下载链接」+ toast；设置搜索元数据同步 | 搜索/更新行渲染用例 |
| R51-5 审计补强（Kit/动效/无障碍/门禁） | `d9054b9` | 8 套 Kit（亮暗×高对比×Mica×字号）从已解析 Palette 构建；setup 先恢复字号再建 Kit；字号/字重切换即时重建；清空输入 elevation；`ui_compact` 等字阶缩放；减少动效 fold 即时落定 + spinner 相位冻结/停续帧；主题预设「默认」恢复跟随系统；附件预览 `modal_trap`+焦点；分段 `radiogroup/radio/focus_group`；导航 `Current::Page`；`rune-gate` 记录路径修复 + 100k 基线（20 项） | Kit/折叠/预设用例；clippy 0；`RUNE_GATE_OK（20 项）` |
| R51-6 功能对齐 | `851001b` | 归档项目取消归档/当前项目清除过滤/`project_of` 解析归档；同步提示去重前缀、跳过转 info、完成刷新设置/账本/云备份、后台失败 toast、云端备份错误透出、同步卡进度+取消；日历头部滚轮翻页（阈值+冷却）、「+N 条」展开当天任务浮层、年视图日期点击直达；日期选择器休/班+农历/节气/节日副标；新建/快速添加/右键提醒相对截止档；批量删除确认；规划今天保留弹层+start/my_day 撤销；Esc 退出多选；通知历史 100 条 | 归档/滚轮跳日浮层/批量删除确认等用例；228×2 全绿 |
| R51-7 收口 | 本提交 | 损坏 `rune_settings.json` 隔离 `.corrupt-*` + 回落默认；docs/35、docs/19 §63、CHANGELOG、README、账本回填 | 偏好隔离用例；文档/门禁复核 |

**R51 后仍登记为后续项（不伪造闭环）**：
- 上游 Rune Kit 两项硬编码（输入框 boxed 面/focus 形状、菜单行 icon16/gap10）需上游 API 或 fork patch；Rune 侧已通过
  elevation 清空与现有 lead 适配降低观感差异。
- 跨壳偏好镜像（`ui_preferences_api`）未接入 Rune（Rune 独立 `rune_settings.json` 已补损坏隔离）；无真实 175% DPI 矩阵、
  读屏/NVDA、非 Windows 真机、真实签名跨版本升级（宿主边界）。
- 审计 P2/P3 候选：云端孤儿附件逐项勾选、诊断环境/设备标识区、关于页 OSS 来源筛选/排序/详情、DEV-only 测试数据区、
  表格排序方向/分组折叠持久化、部分二次确认（附件移除/子任务删除等）、跨字号档控件几何全面自适应、持久化视觉/树回归基线；
  这些不影响 R51 主路径对齐结论，保留为下一批候选。
- 评分沿用 §4.1（Rune 84.50）：R51 的 UI/功能补强主要消除长尾交互差异，未新增跨档硬件指标，故不改原始分。

## 五、证据索引与复跑命令

| 证据 | 命令/位置 | 本轮结果（2026-12-21 基线） |
|---|---|---|
| Rune 命令差集 | `node perf-metrics/rune-parity.mjs` | 共享 123；Tauri 独有 38（白名单 38）；Rune 独有 12（白名单 12）；流程 20 项；`RUNE_PARITY_OK` |
| 三壳入口一致性 | `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK`（13 设置分区/5 路由/20 共享偏好键） |
| 跨壳几何与 token | `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK`（10 项几何 + 圆角 4 + 字阶 4 + 色板 6；NSH 9/10 几何 + 3/3/6） |
| Rune 门禁 | `node perf-metrics/rune-gate.mjs --gate` | `RUNE_GATE_OK（20 项）`（20k/50k/100k 启动/内存/空闲 + exe/installer + 交互 5 项 + 呈现 3 项） |
| Rune 样式审计 | `node perf-metrics/rune-style-audit.mjs` | `RUNE_STYLE_AUDIT_OK（32/32）` |
| GPUI 命令差集/门禁 | `node perf-metrics/gpui-parity.mjs`；`node perf-metrics/gpui-gate.mjs --gate` | 共享 131 / Tauri 独有 30 / GPUI 独有 13；`GPUI_GATE_OK` 12 项（docs/34 记录） |
| NSH 命令差集/入口 | `node perf-metrics/nsh-parity.mjs` | 共享 131 / Tauri 独有 30 / NSH 独有 8；流程 50+；`NSH_PARITY_OK`（docs/34 记录） |
| 无界容器/OSS/版本 | `audit-unbounded --gate`；`oss-parity --gate`；`bump-version --check` | 0 命中；清单一致；`VERSION_SYNC_OK 0.1.4`（docs/19 §62.3） |
| Rune 单测/性能 | `docs/19 §62.3`、`docs/19 §63`；`apps/desktop-rune` `cargo test --lib` | R51 **228×2**；R50 性能沿用：20k 86ms/125.2MB/idle 0；50k 65ms/158.9MB；100k 62ms/193.0MB；交互 0.06/7.981/6.349/4.582/5.058ms；present 10.453/26.692/59.4ms |
| R51 提交链 | `git log --oneline 6091350^..851001b` + 收口提交 | `6091350`（评估/计划）→ `fa96368`（矩阵）→ `36e230d`（空态/今日条）→ `db267be`（批量）→ `fe629a2`（搜索/更新）→ `d9054b9`（Kit/动效/无障碍/门禁）→ `851001b`（功能对齐）→ 收口文档 |
| 基线文件 | `perf-metrics/baselines.json` | `rune` measuredAt 2026-12-20（GPU/Mica 默认 + interaction + present）；`gpui` measuredAt 2026-12-16 待刷新 |

> 更新规则：任何数字变化必须同时写「日期 + 数据集 + 脚本 + 基线文件」；只改表格数字不写来源视为无效修改。
> 本报告是 2026-12-21 R50 复评基线；R51 实施结果在 §4.7 状态列与 `docs/19 §63` 回填，保留 `docs/22`/`docs/30`–`docs/34`
> 历史原样。
