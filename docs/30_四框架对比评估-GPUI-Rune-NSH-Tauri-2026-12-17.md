# 30 GPUI / Rune / NSH / Tauri 四框架系统性对比评估（2026-12-17）

> 范围：本仓桌面四壳 `apps/desktop-tauri`（Tauri 2 + React 19）、`apps/desktop-gpui`（GPUI 0.3.0 + gpui-kit 1.0.0）、
> `apps/desktop-rune`（Rune + Rune Kit）、`apps/desktop-nsh`（Native Shell 0.9 + 纯 `nsh` / `nsh/base`）。
> 移动端 Flutter 与 `apps/mobile-cmp` 不在本次评分内。
>
> 口径：本报告在 [`docs/22`](22_三壳对比评估-GPUI-Rune-Tauri-2026-12-15.md) 的 **19 项（UI 6 + 功能 7 + 性能 6）、
> 1–10 整数评分框架**上加入第四壳 NSH；`docs/22` 保持历史原样不改写。Tauri/GPUI/Rune 沿用 `docs/22 §13.2`
> 的 2026-12-16 终评整数分以保持纵向可比，2026-12-17 的新增证据只更新依据，不因未跨档的新读数改分；NSH 按同一锚点新评。
>
> 证据等级：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计文档/门禁输出/源码核查；**C** = 官方文档/架构能力推断。
> 关键指标缺失时按「缺失」处理（通常落 7 或 6），不编造读数、不把「计划已写」当成「已经实现」。
>
> NSH 性能专项说明：本机 `apps/desktop-nsh/.nsh/out/Orbit.exe` 经核查是 **2026-12-13 的旧产物**（资产中仍含
> `@nsh-miuix` 字体/依赖，与第 13 轮起移除 `nsh-miuix` 的当前源码不一致）；本轮 `perf-probe` 读数来自该旧产物，
> 且采样期间有并发 Rust 构建负载，因此只作为「空库代理读数/测量缺口」证据，不作为当前 NSH 源码的 20k 正式性能读数。
> `docs/21 §14.5` 记录的 2026-12-16 release runner 重建包 `Orbit-0.1.4-windows-x86_64.zip` 为 18,136,049 B，
> 与本地旧包 24,629,523 B 不同；P5 按文档记录取 18.1 MB 落 8，同时把「本机重建并复核」列入优化计划。

## 0. 结论速览

| 维度 | Tauri | GPUI | Rune | NSH | 判定（相对 Tauri） |
|---|---:|---:|---:|---:|---|
| UI 表现力（6 项均分） | **8.83** | **8.83** | **7.83** | **6.83** | GPUI 全面对齐并局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显 |
| 功能覆盖（7 项均分） | **9.57** | **8.43** | **8.14** | **7.14** | GPUI 待办功能面基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、发布/平台/功能缺口明显 |
| 运行时性能（6 项均分） | **6.50** | **9.17** | **8.67** | **6.83** | GPUI / Rune 均全面超越 Tauri；NSH 证据不足，**无法判定对齐或超越**（6.83 主要是缺指标上限分） |
| 参考加权总分（UI 30% / 功能 40% / 性能 30%） | **8.43** | **8.77** | **8.21** | **6.96** | 仅作参考，不替代「能否作为发行主壳」的硬边界 |

一句话结论：

- **Tauri**：跨平台发行主壳与「功能 + 更新链参考实现」，成熟度最高；WebView2 带来的大库启动、进程树内存与空闲 CPU 成本是架构性的。
- **GPUI**：Windows 单平台下功能面基本全面对齐 Tauri，UI/交互局部超越，性能维度全面超过 Tauri；未闭环的是签名升级、macOS/Linux 真机与读屏/175% 宿主边界，不是待办业务本身。
- **Rune**：核心待办业务、13 个设置分区与 5 条顶层路由已对齐，性能同样全面超过 Tauri；但设置原语硬编码、>100k 分页/首帧、非 Windows 凭据库、签名升级与读屏/175% 仍是长尾，适合技术预览/极速并行壳。
- **NSH**：在 Native Shell 0.9 的年轻框架上做出了覆盖面很广的桌面壳（117 项共享 core API、13 个设置分区、5 类顶层入口、29 条无头用例记录、可打包冒烟），但系统集成真机验证、签名安装/更新、macOS/Linux、OSS/后台备份/农历流式节假日、时间轴/周回顾/Logbook/分诊、列表虚拟化与同口径性能证据均未闭环；当前是**有潜力的 Windows 试验壳，不是发行主壳**。

## 1. 量化评分标准

### 1.1 统一 1–10 分判定规则（全部 19 项共用）

| 分值 | 判定规则（必须同时满足证据等级） |
|---:|---|
| 10 | 本机同口径实测达到或优于参考基线一个档位，无已知功能/平台/交付缺口；A 级证据 |
| 9 | 主路径全面对齐，仅剩 1 项已登记 P2 或宿主边界；A/B 级证据 |
| 8 | 主路径对齐，存在 2–3 项 P2，或 1–2 项 P1 但已有明确绕行；A/B 级证据 |
| 7 | 主路径可用，但存在 1 项关键缺口（如签名更新未实跑、>50k 截断、关键指标缺失） |
| 6 | 只覆盖部分主路径，关键场景需要回退到其他壳/其他路径，或缺失 2+ 项关键指标/主视图 |
| 5 | 功能基线可用，但差距明显，不能作为主壳 |
| 4 | 大量主路径缺失，仅能演示 |
| 3 | 原型级，核心链路未闭环 |
| 2 | 零星能力 |
| 1 | 未实现/不可用 |

> 评分只按 §1.2 的可数锚点落档，不按主观印象加减。维度内等权求均分；30/40/30 加权总分只作参考。

### 1.2 分项判定锚（19 项）

#### UI 表现力（6 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| U1 | 几何/像素一致性 | 9 项几何 + 64 场景 + 亮暗 + 175% + 跨壳 | 9 项几何 + 64 场景 + 150%，无 175% | 8 项几何 + 1280×832 主场景 | 主几何对齐但有可见布局残差 | 仅大块布局对齐 | 仅窗口尺寸对齐 | 未对齐 |
| U2 | 原语/组件完整度 | 所有页面只用共享原语，无一次性样式 | ≥95% 页面走原语，1–2 项 P2 | ≥90%，3–5 项 P2 | ≥80%，存在关键控件手搓 | 60–80% | <60% | 无原语层 |
| U3 | 动效/交互反馈 | 所有弹层/菜单/页面有入退场 + 减少动效 + 键盘 | 1–2 项 P2 | 3–5 项 P2 | 关键弹层/菜单缺动效 | 仅基础 hover/press | 无统一动效 | 无 |
| U4 | 主题/DPI/字体 | 亮暗 + 自定义主题 + 字体三轴 + 175% 验证 | 亮暗 + 自定义 + 字体三轴，无 175% | 亮暗 + 字体档位 | 仅亮暗 | 仅跟随系统 | 单主题 | 无 |
| U5 | 复杂视图表现力 | Tauri 全部视图（含 logbook/timeline/triage/weekly review/plan day）+ 交互 | 全部主视图 + 1 项长尾 | 全部主视图，2 项长尾 | 缺 1 个主视图 | 缺 2 个以上主视图 | 仅列表/看板 | 仅列表 |
| U6 | 文本/IME/无障碍 | 三平台 IME + 三平台读屏 | Windows UIA + IME | 有 UIA 探针 | 仅键盘可访 | 基础输入 | 输入可用但无验证 | 不可用 |

#### 功能覆盖（7 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| F1 | 业务命令覆盖 | Tauri 独有 0 项 | 仅白名单形态差异，P0=0 | 1–2 项 P1 | 3–5 项 P1 | 半数主路径 | 仅 CRUD | 只读 |
| F2 | 页面/入口覆盖 | 5 路由 + 13 设置分区 + 全部弹层 | 同左，深度差 1 项 | 缺 1 个入口/分区 | 缺 2 项 | 缺 3 项以上 | 仅主列表 | 仅单页 |
| F3 | 系统集成 | 托盘/通知/热键/单实例/自启/文件对话框，三平台 | 全部 Windows 验证 | 1 项缺失或部分 | 2 项缺失 | 仅托盘 | 仅通知 | 无 |
| F4 | 发布/更新/安装 | 三平台签名 + 真实跨版本升级 | 三平台接线 + Windows 真实 | Windows 真实，mac/Linux 接线 | 仅 Windows | 仅脚本/便携包 | 仅构建 | 无安装包 |
| F5 | 数据安全/配置 | 加密配置 + 三平台凭据库 | Windows CEK/凭据库 | Windows only，mac/Linux 降级 | 仅有 core 加密 | 部分配置明文 | 仅主密码 | 无 |
| F6 | 平台覆盖 | 三平台真机验证 | 三平台 CI + Win | Win 验证 + 三平台接线 | 仅 Windows | 仅 Windows 构建 | 单平台实测 | 无 |
| F7 | 测试/自动化 | 单测 + e2e + 视觉 + 性能门禁 | 单测 + e2e + 性能 | 单测 + 无头交互 + 性能 | 单测 + 部分门禁 | 仅单测 | 仅手动 | 无 |

#### 运行时性能（6 项，数值为阈值锚）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| P1 | 20k 启动/首帧 | ≤250 ms | ≤550 ms | ≤700 ms | ≤1200 ms | ≤1800 ms | ≤2500 ms | >2500 ms |
| P2 | 20k 稳态内存（进程树/壳进程） | ≤100 MB | ≤130 MB | ≤180 MB | ≤260 MB | ≤390 MB | ≤500 MB | >500 MB |
| P3 | 滚动/渲染 p95 | ≤0.5 ms | ≤2 ms | ≤4 ms | ≤8 ms | ≤12 ms | ≤16.7 ms | >16.7 ms |
| P4 | 空闲 CPU | ≤0.05 s/5s | ≤0.2 s/5s | ≤0.5 s/5s | ≤1.5 s/5s | ≤3 s/5s | ≤5 s/5s | >5 s/5s |
| P5 | 安装包体积 | ≤10 MB | ≤15 MB | ≤20 MB | ≤30 MB | ≤40 MB | ≤50 MB | >80 MB |
| P6 | 大数据扩展 | 100k 验证 + 无截断 + ≤150 MB | 100k 验证，>150 MB | 50k 验证 ≤100 ms | 50k 可用，>50k 截断 | ≤20k | ≤10k | <10k |

> P2 说明：Tauri 按进程树（含 WebView 子进程）合计口径；GPUI/Rune/NSH 为单进程口径。P3 说明：Tauri 没有同口径 p95，
> 按「无读数」落 6；NSH 同样没有 p95，且源码为全量快照 + 全量 `<Each>` 列表，按 6 落档。P1 的 10 档还要求「无已知缺口」，
> 所以 Rune 虽已达到 ≤250 ms 读数区间，仍因非 Windows/读屏/175%/签名升级边界落 9。

### 1.3 打分与可比性规则

- Tauri/GPUI/Rune 的 19 项整数分直接沿用 `docs/22 §13.2`；2026-12-17 的 GPUI 第 38/39 轮、Rune R40/R41 新证据只增补依据，不因未跨档的新读数改分。
- NSH 为新评对象，按同一 §1.1/§1.2 锚点落档；没有同口径读数的项不按猜测给高分，按「关键指标缺失」落 7 或「关键场景未覆盖」落 6。
- 证据等级按细分项取**最弱必要等级**：例如 NSH P1 的空库探针可复跑属 A，但 20k 首帧缺失，因此该项最终记作 A（代理）/N/A（正式口径）。

## 2. 四壳逐项评分总表

| # | 维度 | 细分项 | Tauri | GPUI | Rune | NSH | 证据 | 判定依据（本仓实测/仓库证据，详见 §3） |
|---|---|---|---:|---:|---:|---:|---|---|
| U1 | UI | 几何/像素一致性 | 9 | 9 | 8 | 8 | A/B | Tauri 是 1280×832 规格源；GPUI 10 项几何 + 64 场景 150%；Rune 10 项跨壳几何同值但设置卡/输入框残留；NSH 1280×832 布局断言、184/48 侧栏、设置 184+720、三档响应式，但未进跨壳几何门禁、无 150/175 矩阵 |
| U2 | UI | 原语/组件完整度 | 9 | 9 | 8 | 7 | B | Tauri 约 276 个 TS/TSX/shadcn 原语；GPUI `ui/` + gpui-kit 1.0.0 多轮收口；Rune rune-kit 剩余 3–4 项硬编码 P2；NSH 纯 `nsh/nsh-base` + 自建 `kit.tsx`（938 行/28 导出/46 条 Canvas 图标路径），页面仍有一次性工具类和自绘控件，无原语审计门禁 |
| U3 | UI | 动效/交互反馈 | 8 | 9 | 7 | 6 | A/B | Tauri CSS/Radix 统一但 Web 长任务可打断；GPUI 167 ms 双向遮罩、首帧重锚、Enter 焦点安全；Rune 折叠与导航/内容图标动效已补，但开关非等比、输入/菜单硬编码仍在；NSH 主题有 167 ms 时长与开关 transition，其余多为 hover/active，弹层/菜单无统一入退场、无减少动效 |
| U4 | UI | 主题/DPI/字体 | 9 | 8 | 8 | 8 | B/C | Tauri/GPUI/Rune 共享 20 个 UI 偏好键（`ui-entry-parity`）；GPUI 150% 64 场景、175% 未验；Rune 非 Win 边界未实机；NSH 亮/暗/跟随系统 + 强调色 + 字号/字重五档 + UI 缩放 80–110%，但为自管偏好、未进共享键门禁、无 DPI 矩阵 |
| U5 | UI | 复杂视图表现力 | 9 | 9 | 9 | 6 | A/B | Tauri 28 个视图/面板；GPUI 20 个视图文件 + 日历五档；Rune 14 视图 + 五档日历/看板五维分组；NSH 列表/表格/看板/月历/矩阵/统计/规划/项目回顾已接，但缺时间轴、周日历/年视图/议程、周回顾、Logbook、分诊、命令面板 |
| U6 | UI | 文本/IME/无障碍 | 9 | 9 | 7 | 6 | A/B/C | Tauri 依赖 WebView2（C 级，无本仓探针）；GPUI Windows UIA 20 复选框 + IME「你好」；Rune UIA 探针有、脚本化 IME 不稳定、无读屏实机；NSH 原生 `Input` + 无障碍标签/角色/快捷键，无 OS 级 UIA/IME/读屏验证 |
| F1 | 功能 | 业务命令覆盖 | 10 | 9 | 9 | 8 | A | Tauri 186 命令/32 模块；GPUI `gpui-parity` 131 项共享、Tauri 独有 30 全白名单、P0=0；Rune 121 项共享、Tauri 独有 40 全白名单、Rune 独有 12；NSH 117 项共享、Tauri 独有 44 全白名单、NSH 独有 8、P0=0，但独立核查发现缺 OSS、后台备份调度器、节假日流式/农历路径，按 1–2 项 P1 落 8 |
| F2 | 功能 | 页面/入口覆盖 | 10 | 9 | 9 | 7 | A/B | `ui-entry-parity`：Tauri 13 设置类/5 顶层路由 → GPUI/Rune 13/5/20 键全 OK；NSH 不在该门禁内，但独立达到 13 设置分区 + 5 顶层入口 + 19 项流程检查，缺时间轴/周回顾/Logbook/分诊等二级入口，落 7 |
| F3 | 功能 | 系统集成 | 10 | 9 | 8 | 7 | B | Tauri 插件全；GPUI 六项 Windows 已验证；Rune 托盘/热键/通知/单实例/文件对话框有，mac/Linux 未真机；NSH 代码已有单实例/第二实例/热键 Alt+Shift+O/托盘/自启/退出模式/通知路由，但真实注册未验证、无 Mica、缺拖放/系统保存对话框 |
| F4 | 功能 | 发布/更新/安装 | 10 | 7 | 8 | 6 | B/C | Tauri 三平台六键 + 签名更新参考实现；GPUI NSIS 13.8–14.5 MB + `latest-gpui.json` 但真实签名跨版本升级未跑、unix CI 未绿（docs/22 登记）；Rune NSIS 19.5 MB + `latest-rune.json` + 三平台 release 作业，真实签名升级未跑；NSH 仅便携 zip（文档 18,136,049 B）+ `.iss` 未编译（无 Inno Setup）+ `NSH_UPDATER_SECRET` 未配置导致清单未签名/应用内安装不可用 |
| F5 | 功能 | 数据安全/配置 | 9 | 9 | 8 | 8 | B | 四壳共享 core SQLCipher/PBKDF2 600k/AES-256-GCM；Tauri 系统凭据库为基线；GPUI 共享偏好原子写 + `updated_at` 防倒流；Rune keyring 已按平台开启但仅 Windows 实跑；NSH 有主密码/同步加密/重加密/备份，同步凭据存于 `SyncConfigRepo` 记录字段，未接 OS 凭据库 |
| F6 | 功能 | 平台覆盖 | 9 | 7 | 7 | 7 | B/C | Tauri 三平台发版；GPUI/Rune Windows 本机实测 + CI/脚本接线，mac/Linux 真机未验；NSH 仅 Windows（打包/冒烟/release 作业），macOS/Linux 未做 |
| F7 | 功能 | 测试/自动化 | 9 | 9 | 8 | 7 | A/B | Tauri 839 vitest + 86 Playwright；GPUI `pure_logic` 146×2 + workflow 3 + ui_behavior 5 + 几何/对齐门禁；Rune 165 测试×2 + 主路径 workflow + 五门禁 + present probe；NSH 记录 29 条无头用例×2 + 打包冒烟 + `nsh-parity` CI 门禁，但无几何/视觉/DPI/e2e 门禁，性能探针未入 CI，本轮在宿主高负载下 `test.mjs` 300s 超时未复跑 |
| P1 | 性能 | 20k 启动/首帧 | 5 | 8 | 9 | 7 | A/N/A | Tauri 1309–2464 ms；GPUI 497–631 ms（中位 595，门禁 600 ms）；Rune R40 20k 84/66 ms（旧首帧读数 135–158 ms）；NSH 无 20k/首帧读数，旧产物空库启动落盘本机 461–1122 ms（文档 797 ms），按关键指标缺失落 7 |
| P2 | 性能 | 20k 稳态内存 | 5 | 9 | 9 | 7 | A/N/A | Tauri 20k WS 359–472 MB（进程树）；GPUI 12s 98.3–120 MB；Rune 20k 128.0–129.4 MB（旧读数 124.8–125.2 MB）；NSH 无 20k 稳态读数，旧产物空库 RSS 75.7 MB（干净）/93.7–105.9 MB（并发负载），按缺失落 7 |
| P3 | 性能 | 滚动/渲染 p95 | 6 | 10 | 9 | 6 | A/B | Tauri 无同口径 p95（落 6）；GPUI render p95 0.43–0.51 ms（干净窗 0.49）；Rune at-rest 0.126–0.357 ms，真实 input→present p95 28.23–31.98 ms（含 60 Hz 等待）；NSH 无 p95，且 `snapshot` 一次取 100k + `TaskList` 全量 `<Each>` 无虚拟窗，落 6 |
| P4 | 性能 | 空闲 CPU | 8 | 10 | 9 | 7 | A/N/A | Tauri 0.18–0.43 s/5s；GPUI 0.016–0.047 s/5s；Rune 0.0 s/5s（含离群 0–0.188）；NSH 无 5s 空闲口径，探针只测启动后累计 4s：干净 0.47 s/4s、负载下 0.8–1.81 s/4s，且常驻 20s/60s/60s/1h 定时器，按缺失落 7 |
| P5 | 性能 | 安装包体积 | 8 | 9 | 8 | 8 | A/B/C | Tauri 无本机签名安装包读数（C，exe 16.3 MB，落 8）；GPUI NSIS 13.8–14.5 MB；Rune NSIS 19.5 MB（门禁 18.6 MiB）；NSH 文档 2026-12-16 重建 zip 18,136,049 B（≤20 MB，落 8）；本地 `.nsh/out` 24,629,523 B 为 2026-12-13 旧产物且含 `@nsh-miuix`，不计入当前评分 |
| P6 | 性能 | 大数据扩展 | 7 | 9 | 8 | 6 | A/B/C | Tauri 20k A/B + 12-15 50k/100k 探针（启动 9.9–16.6s 待干净复采，落 7）；GPUI 100k 已验证 172–181.6 MB；Rune 50k 已验证、100k 快照 98,001 不截断但无 100k 首帧；NSH 100k 全量快照 + 本地投影 + 全量列表渲染，无任何 20k/50k/100k 实测，关键场景未验证，落 6 |
| **均分** | **UI 表现力** | 6 项等权 | **8.83** | **8.83** | **7.83** | **6.83** | | 53/6、53/6、47/6、41/6 |
| **均分** | **功能覆盖** | 7 项等权 | **9.57** | **8.43** | **8.14** | **7.14** | | 67/7、59/7、57/7、50/7 |
| **均分** | **运行时性能** | 6 项等权 | **6.50** | **9.17** | **8.67** | **6.83** | | 39/6、55/6、52/6、41/6 |
| **参考总分** | **30/40/30 加权** | **仅参考** | **8.43** | **8.77** | **8.21** | **6.96** | | 不替代发行硬边界 |

## 3. 逐项判定依据

### 3.1 UI 表现力

**U1 几何/像素一致性**

- **Tauri（9，B）**：它是本仓信息架构与像素规格的参考源（`docs/04`）；1280×832、标题栏 48、动作行 32、状态栏 31、侧栏 184、详情 348、行高 30 等是设计输入。扣分点是 WebView 字体度量、滚动条与系统缩放仍可能产生 1–2 px 差异，且本机没有 175% DPI 专项矩阵。
- **GPUI（9，A/B）**：`docs/18ai §5` 与 `docs/25 §5` 记录 10 项几何门禁（`1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34`）及 64 场景 150% DPI 截图；175% 与全暗色场景矩阵未完成，官方 gpui 0.3.0 也缺少全局 RTL 布局方向接口。
- **Rune（8，A/B）**：`cross-shell-geometry.mjs` 输出 10 项几何与 GPUI 同值、`CROSS_SHELL_GEOMETRY_OK`；但 `docs/19 §31.4 / §52.3` 仍登记设置 68px 单项卡、输入框 boxed 面、开关 17×14、菜单 icon16/gap10 残差，截图以 1280×832 为主，没有 150%/175% 全场景矩阵。
- **NSH（8，B）**：源码与 `App.test.tsx` 有 1280×832 主场景布局断言：侧栏 184/折叠 48、标题栏 48、状态栏 31、详情 348、设置左导 184 + 内容最大 720、标题栏搜索居中 280–480（±2 px）、1200/840/760 三档响应式；但不在 `cross-shell-geometry` 门禁内，无 150/175% 场景矩阵，也无全量场景截图回归。

**U2 原语/组件完整度**

- **Tauri（9，B）**：`apps/desktop-tauri/src` 约 276 个 TS/TSX 文件、5.69 万行，shadcn/Radix 原语齐全；仍有少量页面级样式与业务组件耦合，原语边界不如 Rust 壳强制。
- **GPUI（9，B）**：`apps/desktop-gpui/src` 88 个文件/7.41 万行，`ui/` + gpui-kit 1.0.0 经 30+ 轮收口（`gpui-kit = "=1.0.0"`、`gpui = "=0.3.0"`，无 `gpui-pre` 补丁）；仍有少量已登记 P2。
- **Rune（8，B）**：37 个源文件/4.86 万行，`ui/widgets.rs` 723 行 + rune-kit；R37–R39 已补齐条件面板折叠，R40/R41 已补导航与内容图标动效，但输入框 boxed 面、开关 17×14、菜单 icon16/gap10 等 rune-kit 硬编码仍在外围，`docs/19 §52.3` 继续登记。
- **NSH（7，B）**：全量移除 `nsh-miuix` 后只用 `nsh` 原生 View/Text/Scroll/Canvas 与 `nsh/base`，`App.tsx` + `app/*.tsx` 约 5.7k 行，自建 `app/kit.tsx` 938 行、28 个导出原语、46 条 Canvas 图标路径；坚持「零第三方 UI 库」是优点，但页面里仍有大量 `h-[..]/px-[..]/rounded-[..]` 一次性和自绘控件，未形成跨壳原语审计门禁，也缺 Mica 等原生材质。

**U3 动效/交互反馈**

- **Tauri（8，B）**：CSS transition + Radix 弹层在 13 个设置分区与 5 条路由统一；扣分在 Web 动画易被主线程长任务打断，且没有系统级「减少动效」门禁。
- **GPUI（9，A/B）**：167 ms 共享遮罩双向、对话框出入场续播、选择浮层焦点留触发钮、首帧 paint 重锚、确认弹层 Enter 焦点安全；`pure_logic` 146×2、`ui_behavior` 5 条覆盖交互行为，仍余少量 P2。
- **Rune（7，B）**：页面入场 250 ms、侧栏指示条、弹层 modal_trap、轻提示栈、条件块折叠（R37/R39）、导航与内容图标动效（R40/R41）已接；但开关按压非等比、输入/菜单硬编码，整体动效矩阵与 Argus 仍有差距。
- **NSH（6，B）**：`themes/orbit.json` 定义 `duration=167`、`scale-active`、`duration-fast/slow`，开关有 `transition-colors/transform`；其余交互主要是 `hover:bg-*` / `active:bg-*`，源码未见弹层/菜单统一入退场动画与 reduced-motion 开关，按「仅基础 hover/press + 局部 transition」落 6。

**U4 主题/DPI/字体**

- **Tauri（9，B/C）**：`theme_mode`、自定义色板、字体家族/字号/字重三轴与 20 个共享偏好键；DPI 主要交 WebView2/OS，无 175% 专项。
- **GPUI（8，B）**：20 个共享键双向镜像、深色 Mica 开关、字体档位、150% 64 场景；175% 未验，`docs/18ac §7.5` 有 Tauri 首次导出不导入/GPUI 空主题不导出的迁移边界。
- **Rune（8，B）**：共享 13 设置分区/5 路由/20 偏好键，主题、字号、字重、状态栏字号自适应已接；非 Windows 与 175% 真机未验，属于平台视觉交叉边界。
- **NSH（8，B）**：亮/暗/跟随系统、强调色、字号五档、字重五档、UI 缩放 80–110% 落盘；设置 13 分区齐全；但偏好自管，未接入 Tauri↔GPUI/Rune 的 20 共享键镜像，`ui-entry-parity` 也不含 NSH，无 DPI 矩阵。

**U5 复杂视图表现力**

- **Tauri（9，B）**：28 个视图/面板文件，覆盖列表、表格、看板、日历五档、四象限、统计、时间轴、回顾中心、Logbook、年度概览、分诊、周回顾、规划今天、标签管理、保存筛选器、命令面板、Markdown 等。
- **GPUI（9，A/B）**：20 个视图文件，含列表/表格/看板/五档日历/矩阵/统计/详情/搜索/命令面板/分诊/周回顾/规划今天/标签管理/保存筛选器/重复规则/Markdown/回收站/设置；R38 补齐日历五档与年视图。
- **Rune（9，A/B）**：14 个视图文件，含月/周/日/时间轴/年五档日历、看板五维分组、表格列宽/显隐、矩阵格内虚拟化、统计热力图、周回顾；设置搜索/深链/字段错误已补，深度略浅。
- **NSH（6，B）**：`more_views.tsx` 有表格、看板、月历（只有月网格）、四象限，另有列表、统计、回收站、详情、规划今天预览、项目回顾；缺时间轴、周日历/年视图/议程、周回顾、Logbook、分诊、命令面板，按「缺 2 个以上主视图」落 6。

**U6 文本/IME/无障碍**

- **Tauri（9，C）**：WebView2/Chromium 自带 IME 与可访问性树，官方文档保证 Web 内容接入系统 IME/读屏；本仓没有 Tauri 侧 UIA/IME 实测探针，不能把平台能力当作已验证。
- **GPUI（9，A/B）**：`docs/18ab §6` 实测 Windows UIA 读到 20 个复选框（10 Off / 10 On，名称正确）、IME 组合输入 `nihao` + 空格提交为「你好」；NVDA/VoiceOver/Orca 与 mac/Linux 未验。
- **Rune（7，B）**：AccessKit UIA 探针可读复选框/TogglePattern；脚本化 IME 在非交互宿主下不稳定，无读屏实机验收。
- **NSH（6，B/C）**：原生 `Input`/TextField 承担输入/IME/密码语义，`kit.tsx` 与页面有 `accessibilityLabel`、`role`、`keymap`（mod+f / mod+n / shift+/）与无头可访问性查询；但没有 OS 级 UIA 探针、IME 组合测试、读屏实机或 175% 验证。

### 3.2 功能覆盖

**F1 业务命令覆盖**

- **Tauri（10，A）**：docs/22 记录 186 条 `invoke_handler` 命令、32 个模块，是命令面唯一参考实现；本轮源码 `rg` 统计到 187 个 `#[tauri::command]` 属性，差异来自统计口径/增量，不改变对齐结论。
- **GPUI（9，A）**：`node perf-metrics/gpui-parity.mjs` 当前输出共享 131 项、Tauri 独有 30（白名单 30）、GPUI 独有 13（白名单 13），`GPUI_PARITY_OK`；白名单均为分页/单行读取形态、事件序列化等非业务缺口。
- **Rune（9，A）**：`node perf-metrics/rune-parity.mjs` 输出共享 121 项、Tauri 独有 40（白名单 40）、Rune 独有 12（白名单 12）、20 项流程检查，`RUNE_PARITY_OK`。
- **NSH（8，A/B）**：`node perf-metrics/nsh-parity.mjs --report target/tmp/nsh-parity-report-4f.md` 输出两侧共享 117 项、Tauri 独有 44（白名单 44）、NSH 独有 8（白名单 8）、19 项流程检查 + 零 `nsh-miuix`，`NSH_PARITY_OK`。白名单中 20+ 项是「NSH 首屏一次取 100k 快照 + 本地投影」的读取形态替换，本身属于架构选择；但独立核查发现真实语义缺口：`save_sync_config` 只接受 `webdav`/`s3`（缺阿里云 OSS）、无后台备份调度器、节假日只接了 list/meta/auto.set/update/year 与日历标记，5 个流式 holiday_api 调用仍未接且未验农历显示，因此不落 9，落 8。
  - 白名单注释陈旧：`get_todo_task_relation` 仍写「详情关系区未接」、`db_maintenance_routine` 仍写「维护入口未接」、5 个 holiday API 仍写「NSH 日历未接农历/节假日」，而对应 `relation.*`、维护/诊断路由、`holiday.list/meta/auto.set/update/year` 与日历休/班标记已存在；需清理注释，不能把陈旧注释当能力现状。

**F2 页面/入口覆盖**

- **Tauri（10，A/B）**：13 个设置分类、5 条顶层路由与全部弹层/视图的参考源。
- **GPUI（9，A）**：`ui-entry-parity` 校验 Tauri 13 设置分类 / 5 路由 / 20 共享键 → GPUI 13/5/20 全 OK；深度差主要在少量长尾交互。
- **Rune（9，A）**：同门禁 13/5/20 全 OK；设置搜索动态行、条件块折叠等深度项持续收口。
- **NSH（7，A/B）**：不在 `ui-entry-parity` 门禁内，但源码独立达到 13 个设置分区（外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于）与列表/表格/看板/日历/四象限/统计/回收站/设置/关于等入口，`nsh-parity` 19 项流程检查全绿；缺时间轴、周回顾、Logbook、分诊、年视图/议程等二级入口，按缺 2+ 项落 7。

**F3 系统集成**

- **Tauri（10，B）**：tray、notification、global-shortcut、single-instance、autostart、window-state 等插件齐全，三平台方案成熟。
- **GPUI（9，B）**：托盘/通知/热键/单实例/自启/文件对话框等六项在 Windows 验证；mac/Linux 与真实宿主边界另记。
- **Rune（8，B）**：托盘/热键/通知/单实例/文件对话框与 keyring 已有；非 Windows 凭据/真机未验证。
- **NSH（7，B/C）**：代码覆盖 `singleInstance` + `secondInstance`/`reopen`、`GlobalShortcut("alt+shift+o")`、`Tray`、`Application.launchAtLogin`/`setLaunchAtLogin`、`setQuitMode("explicit")`、通知点击路由与关闭驻留；但 `docs/21 §14.4` 明确无头测试不触达真实系统注册表/热键，需打包版人工验证；Mica（`backdrop:"window"`）受 Win32 后端限制维持不做，拖放/系统保存对话框与系统角标/小组件未接。

**F4 发布/更新/安装**

- **Tauri（10，B/C）**：三平台六键清单、GitHub Release、`latest.json` 单点合成与签名 updater 参考实现；本机无签名安装包读数。
- **GPUI（7，B/C）**：NSIS 13.8–14.5 MB、`latest-gpui.json`、验签链与 release 作业已接线；真实签名 vN-1→vN 升级未跑，`gpui-shell-unix` CI 仍未绿，mac/Linux 安装未验。
- **Rune（8，B/C）**：NSIS 19.5 MB、`latest-rune.json`、三平台 release 作业；真实签名跨版本升级未跑，`rune-gate` 14 项全绿。
- **NSH（6，B/C）**：`package-windows.mjs` 可产 `.nsh/out/Orbit/` 与 zip，冒烟记录 `ORBIT_NSH_SMOKE_OK pid=29940 booted=true`；但本机 `.iss` 未编译（无 Inno Setup 6），仅便携 zip；`nsh.json` 虽已配 `updater.url` + `publicKey`，`NSH_UPDATER_SECRET` 未配置使 CI 清单未签名、应用内安装不可用；无 macOS/Linux 打包；真实签名升级为 0。按「仅脚本/便携包」落 6。
  - 产物不一致：本机 `.nsh/out` 是 2026-12-13 16:22 的旧构建，`Orbit.exe` 48,514,560 B、`Orbit-0.1.4-windows-x86_64.zip` 24,629,523 B，且 `Orbit/nsh/assets/@nsh-miuix/` 仍在；`docs/21 §14.5` 记录 2026-12-16 release runner 重建 zip 为 18,136,049 B（32m 3s）。需在干净宿主/CI 重建确认当前源产物。

**F5 数据安全/配置**

- 四壳共用 `orbit-core`：本地 SQLCipher、主密码 PBKDF2 600k 单调不降级、同步 E2E AES-256-GCM、全量备份加密容器；均无账号、无遥测。
- **Tauri（9，B）**：系统凭据库作为同步凭据基线；加密配置与主密码流完整。
- **GPUI（9，B）**：共享 `ui_preferences.json`（20 键合并写、`None` 删除、未知键保留、`updated_at` 防倒流、损坏 `.corrupt-*` 隔离、原子写）+ Windows CEK/凭据库。
- **Rune（8，B）**：keyring 已按平台开启（Windows `windows-native` 实跑），非 Windows 凭据库/真机未验，其余安全路径共用 core。
- **NSH（8，B）**：主密码 init/unlock/change/clear、`master_auth.json`、同步加密 init/unlock/change/rekey/bundle 导入导出、本地/云端备份与冲突恢复均已接；同步配置保存的 `credential`/`session_token` 落在 `SyncConfigRepo` 记录字段（`service.rs` `save_sync_config`/`sync_config_view`），未接系统凭据库或 CEK 隔离层。共享 core 加密达标，按 Windows-only/凭据边界落 8。

**F6 平台覆盖**

- **Tauri（9，B/C）**：三平台发布与更新作业齐全，是本仓唯一跨三平台交付壳。
- **GPUI（7，B/C）**：Windows 本机实测 + CI 含 Unix shell job（未绿）+ 三平台发版脚本接线；mac/Linux 安装/IME/读屏/托盘真机未验。
- **Rune（7，B/C）**：Windows 本机实测 + 三平台 release 作业；mac/Linux 真机未验，非 Win 凭据库只做平台开关未实跑。
- **NSH（7，B/C）**：Windows 源码/检查/无头测试/打包/冒烟记录齐全；`docs/21 §14.4` 明确 macOS/Linux 打包与签名依赖对应宿主/证书，尚未接线与实跑；无编译安装器与签名更新。

**F7 测试/自动化**

- **Tauri（9，A/B）**：839 条 vitest + 86 条 Playwright 冒烟（`docs/22 §13.2`），桌面前端与主路径自动化最强；无同口径性能门禁。
- **GPUI（9，A/B）**：`pure_logic` **146×2**、`ui_behavior` 5、`workflow` 3、`parity-report` **12/12**、`gpui-parity`、`gpui-gate` 12 项、geometry/parity 门禁与 CI Windows/Unix；无 WebDriver 等价桌面点击到屏 e2e。
- **Rune（8，A/B）**：`cargo test --lib` **165×2**（R41）、`workflow` 主路径、`rune-parity`、`rune-gate` 14 项、`ui-entry-parity`、`cross-shell-geometry`、`audit-unbounded`、`present_probe`；交互门禁默认不含 GPU present/100k 首帧。
- **NSH（7，A/B）**：`docs/21 §14.5` 记录 `node apps/desktop-nsh/scripts/test.mjs` **29 tests: 29 passed ×2**（43.3s / 34.6s）、`nsh check` 0、打包冒烟、`nsh-parity` 流程 19 项；本轮 `test.mjs` 在并发 Rust 构建负载下 300s 超时未复跑（不算回归，但需干净宿主复验）；无几何/场景/DPI/视觉/e2e 门禁，`perf-probe` 未入 CI。

### 3.3 运行时性能

#### 3.3.1 数据口径与读数

| 壳 | 测量口径 | 20k 启动/首帧 | 20k 稳态内存 | 空闲 CPU | 安装包/体积 | 大数据 | 同口径 p95 |
|---|---|---:|---:|---:|---:|---|---|
| Tauri | release exe，进程树 WS，20k/50k/100k 库 | 1309–2464 ms | 359–472 MB（WS 进程树） | 0.18–0.43 s/5s | exe 16.3 MB；无本机签名安装包 | 50k 启动 9030–9603 ms、100k 16557 ms；100k WS 363–380 MB | 无同口径 render p95 |
| GPUI | `gpui 0.3.0` + `gpui-kit 1.0.0`，单进程，门禁 | 497–631 ms（中位 595，门禁 600 ms） | 98.3–120 MB（12s） | 0.016–0.047 s/5s | NSIS 13.8–14.5 MB；exe 59.2–62.0 MB | 50k 312.5 ms；100k 172–181.6 MB（门禁 180 MB）；隐藏 91.8 MB | render p95 0.43–0.51 ms（干净 0.49） |
| Rune | R40/R41，release + Mica，直接 DX12/DirectComposition | 20k 84/66 ms；50k 64/85 ms（新库首启 2714 ms 离群）；旧首帧 135–158 ms | 20k 128.0–129.4 MB；50k 161.0–161.7 MB | 0.0 s/5s（含 0–0.188 离群） | NSIS 19.5 MB（门禁 18.6 MiB）；exe 73.0 MB | 100k 快照 98,001 条不截断，无 100k 首帧；>100k keyset 未做 | at-rest scroll 0.126–0.357 ms；input→present p95 28.23–31.98 ms（含 60 Hz 等待）；update p95 idle 0.154 / tapBoard 8.04 / tapList 9.06 / scroll 5.83 / openTask 6.32 ms |
| NSH | 旧包（2026-12-13 构建）空库启动落盘 + 1s/4s RSS + 4s 累计 CPU；无 20k/首帧 | **N/A（20k/首帧）**；旧包空库启动落盘：文档 797 ms；本轮负载下 461/1122/933 ms | **N/A（20k）**；旧包空库 RSS：文档 75.7/75.6 MB；本轮负载下 idle 93.7–94.8 MB、steady 93.7–105.9 MB | **N/A（5s 空闲）**；旧包累计 4s：文档 0.47 s；本轮 0.8–1.81 s | 文档重建 zip 18.1 MB；本地旧包 24.6 MB（含 `@nsh-miuix`）；旧 exe 48.5 MB | **无 20k/50k/100k 读数**；源码 `snapshot` page_size=100_000、全量 `<Each>` 列表无虚拟窗 | 无 p95 |

补充说明：

- Tauri 的 20k 启动 1309–2464 ms 与 12-15 补测 9.9–16.6 s 差异较大（冷启动/环境口径），评分只用 1309–2464 ms；50k/100k 启动读数只作扩展性证据、不作 P1 评分。
- GPUI 本轮 `gpui-gate --gate` 复验：`GPUI_GATE_OK` 12 项（20k 600 ms/120 MB、50k 312.5 ms/119.2 MB、100k 180 MB/0.4 ms、p95 0.49 ms、hidden 91.8 MB、exe 59.2 MB/installer 13.8 MB）；R40/R39 文档另有 20k 543 ms/106.8 MB 的 release 采样，均落在评分区间内。
- Rune 本轮 `rune-gate --gate` 复验：`RUNE_GATE_OK` 14 项（20k 84 ms/129.4 MB、50k 85 ms/161.7 MB、idle 0 s/5s、exe 69.6 MB/installer 18.6 MB、tapBoard 8 ms、tapList 9.1 ms、scroll 5.8 ms、openTask 6.3 ms）；R41 未重采性能，baseline 沿用 R40。
- NSH 探针边界：`perf-probe.mjs` 只测「启动到 `orbit.db`/`settings.json` 落盘」+ 1s/4s RSS + 启动后累计 CPU；不测首帧、不区分空闲窗口、不在 20k 数据集上运行。自定义可见性/进程树探针在并发 cargo/rustc 构建（33 个进程、CPU 100%）下出现 6.9–17.6 s 才可见与 40 MB 级 WS 的噪声读数，已排除、不用于评分。
- NSH 本地 `.nsh/out` 产物是 2026-12-13 旧构建，且包含 `@nsh-miuix` 资产；本轮探针不是当前源码构建。`docs/21 §14.5` 的 2026-12-16 release runner 新包未下载到本机，因此「当前源构建性能」与「新包体积」需要重建复核。

#### 3.3.2 官方框架特性与项目实测交叉印证

- **Tauri 2（<https://v2.tauri.app/>）**：官方定位为用 Web 前端构建跨平台桌面/移动应用，由系统 WebView（Windows WebView2 / macOS WKWebView / Linux WebKitGTK）渲染，提供 tray/notification/global-shortcut/autostart 插件、NSIS/MSI/DMG/AppImage/deb 打包与签名 updater。本项目实测印证了它「跨平台交付与更新链最完整」（F4/F6/F7），也印证了 WebView 架构成本：20k 进程树 359–472 MB、空闲 CPU 0.18–0.43 s/5s、启动 1.3–2.5 s（P1/P2/P4），以及缺少同口径 render p95（P3）。
- **GPUI 0.3.0 + gpui-kit 1.0.0（<https://gpui.rs/>、<https://github.com/zed-industries/gpui>）**：官方定位为 Zed 的 GPU 加速 Rust UI 框架，无 WebView、单进程、原生布局与绘制。本项目实测 20k 首帧 497–631 ms、12s 稳态 98–120 MB、render p95 0.43–0.51 ms、100k 可开（P1/P2/P3/P6）；同时其 API 边界也在 `docs/20` 登记：0.3.0 无全局 RTL 方向接口、无任意子树绘制期变换，对应 U1 的 175% 矩阵与部分动效近似实现留档。
- **Rune + Rune Kit（<https://github.com/anomalyco/rune>，R41 pin `6a1c02300`，pre-release）**：R39 起退役 wgpu/winit/parley 等 5 个 vendor fork，转向原生 DX12/DirectComposition/Win32 后端；R40 50k 复采与 R41 图标动效收口后，性能读数进一步稳定（20k 84/66 ms、50k 64/85 ms、20k WS 128–129 MB）。仍未闭环的是 >100k keyset、100k 首帧、rune-kit 硬编码 P2、非 Windows 凭据库/真机、签名升级与读屏/175%。
- **Native Shell 0.9（NSH，`docs/21`、`apps/desktop-nsh`）**：首年框架，`nsh` + `nsh/base` 纯原生组件、TSX 应用 + `ext/orbit-native` Rust JSON 路由桥，Windows 宿主体系统集成依赖 0.9 原生 API。项目已把大量 core 能力接进壳层（117 项共享 core API、13 设置分区、29 条无头用例、打包冒烟），说明「薄 TSX + 原生组件」路线的交付速度与功能密度可观；但本机只有旧构建产物、无 20k/首帧/p95 读数，且 `nsh` 0.9 缺 Mica、更新签名密钥未配置、无编译安装器与 mac/Linux 打包，属早期框架的真实生态/宿主边界。

#### 3.3.3 性能逐项落档

- **P1（20k 启动/首帧）：Tauri 5、GPUI 8、Rune 9、NSH 7。** Tauri 1309–2464 ms 落 5（≤2500 ms）；GPUI 497–631 ms 落 8（≤700 ms，631 ms 不满足 9 档 ≤550 ms 的最坏读数）；Rune 84/66 ms（旧 135–158 ms）满足 9 档，但非 Win/签名/读屏边界使其不能落 10；NSH 无 20k/首帧读数，旧包空库探测 461–1122 ms 只能证明壳能启动，按关键指标缺失落 7。
- **P2（20k 稳态内存）：Tauri 5、GPUI 9、Rune 9、NSH 7。** Tauri 359–472 MB 落 5（≤500 MB）；GPUI 98.3–120 MB 落 9（≤130 MB）；Rune 128.0–129.4 MB 落 9（≤130 MB，旧读数 124.8–125.2 同档）；NSH 只有旧包空库 75.7–105.9 MB，数据集与版本都不匹配，落 7。
- **P3（滚动/渲染 p95）：Tauri 6、GPUI 10、Rune 9、NSH 6。** Tauri 无同口径 p95 落 6；GPUI 干净窗 0.49 ms（全样本 0.43–0.51 ms）落 10；Rune at-rest 0.126–0.357 ms 落 9，真实到屏 p95 28–32 ms 包含 60 Hz present 等待，不能当作 0.3 ms 到屏；NSH 无 p95 且全量列表无虚拟窗，落 6。
- **P4（空闲 CPU）：Tauri 8、GPUI 10、Rune 9、NSH 7。** Tauri 0.18–0.43 s/5s 落 8；GPUI 0.016–0.047 落 10；Rune 0.0（含离群 0–0.188）落 9；NSH 探针是启动后累计 4s（含启动工作），无 5s 空闲读数，落 7。
- **P5（安装包体积）：Tauri 8、GPUI 9、Rune 8、NSH 8。** GPUI NSIS 13.8–14.5 MB 落 9；Rune NSIS 19.5 MB 落 8；NSH 文档重建 zip 18.1 MB 落 8（本地旧包 24.6 MB 已标为陈旧，不计）；Tauri 无本机签名安装包读数，按共享 WebView 架构落 8（C 级，exe 16.3 MB 可作旁证）。
- **P6（大数据扩展）：Tauri 7、GPUI 9、Rune 8、NSH 6。** Tauri 20k A/B + 12-15 50k/100k 探针已做，但 50k/100k 启动 9.9–16.6 s 待干净复采，落 7；GPUI 100k 已验证 172–181.6 MB 落 9（>150 MB、≤190 MB 阈值）；Rune 50k 已验证、100k 快照 98,001 条不截断但无 100k 首帧，落 8；NSH 没有任何 20k+ 实测，且 `snapshot` 100k 全量拉取 + 全量渲染列表，落 6。

## 4. 分维度结论（对齐/超越/差距判定）

| 维度 | Tauri | GPUI 对 Tauri | Rune 对 Tauri | NSH 对 Tauri | 结论 |
|---|---:|---|---|---|---|
| UI 表现力 | 8.83 | **全面对齐 + 局部超越**（8.83；U3 9>8，原生交互细节领先；差在 175%/读屏宿主边界） | **主体对齐、未全面**（7.83；几何/视图/设置齐全，原语硬编码与动效/IME 长尾仍在） | **未对齐、差距明显**（6.83；U1/U4 达 8，但 U2=7、U3/U5/U6=6） | GPUI 可作 Windows 高保真并行壳；Rune 继续清原语长尾；NSH 需先补原语/动效/复杂视图/无障碍 |
| 功能覆盖 | 9.57 | **待办功能面基本全面对齐、发行闭环未完成**（8.43；F1/F2/F7 对齐，F4/F6 为签名升级与 mac/Linux 真机） | **核心业务对齐、长尾有差距**（8.14；F1/F2/F5 对齐，F4/F6 与 >100k 分页未闭环） | **部分对齐、明显差距**（7.14；F1/F2/F5 达 7–8，F4=6、F3=7、F6/F7=7；缺 OSS/后台备份/农历流式/多个视图/签名安装更新） | 唯一发行主壳仍是 Tauri；GPUI 是 Windows 并行主壳；Rune 是预览/极速并行壳；NSH 是 Windows 试验壳 |
| 运行时性能 | 6.50 | **全面超越**（9.17；首帧、内存、空闲 CPU、100k 均明显优于 WebView 架构） | **全面超越**（8.67；首帧/滚动更快，内存/100k 略逊 GPUI） | **无法判定对齐或超越（证据不足）**（6.83 为缺失指标上限分，不代表实测追平；旧包空库代理读数与 Tauri 20k 不可比） | GPUI 胜在大库/内存，Rune 胜在首帧/滚动；NSH 必须先做同口径 20k 基准与虚拟化，才能下性能结论 |

**显式判定口径**：

- **GPUI**：UI「全面对齐 + 局部超越」；功能「部分超越/待办面基本对齐、发行未闭环」；性能「全面超越」。
- **Rune**：UI「主体对齐、未全面」；功能「核心对齐、长尾差距」；性能「全面超越」。
- **NSH**：UI「未对齐」；功能「部分对齐、未达全面对齐」；性能「证据不足，不能宣称对齐或超越」。

## 5. 最优适用场景

| 场景 | 首选 | 理由与边界 |
|---|---|---|
| 跨平台正式发行、签名自动更新、macOS/Linux 同步交付 | **Tauri** | 三平台发布/更新链/插件生态最完整，是发版参考实现；代价是 20k 进程树 359–472 MB、启动 1.3–2.5 s |
| Windows 单平台日常主壳、10 万级大库、低内存、高保真 UI | **GPUI** | 100k 验证 172–181.6 MB、20k 98–120 MB、render p95 0.43–0.51 ms、功能面 P0=0；差在签名升级与 mac/Linux/读屏边界 |
| Windows 极速首帧/滚动、内部试用、技术预览/追新 | **Rune** | 20k 84/66 ms、50k 64/85 ms、滚动 at-rest 0.126–0.357 ms；但 >100k、原语硬编码、非 Win/签名/读屏未闭环 |
| Windows 内测/小数据原型、纯 `nsh-base` 0.9 路线验证、想用 TSX + 薄 Rust 桥快速迭代 | **NSH** | 117 项共享 core API、13 设置分区、29 条无头用例记录、可打包启动；适合内部试验和技术评估，不适合作为正式发行/大库主壳 |
| 双壳并行/渐进替换 | **Tauri + GPUI**（Rune 作为预览/极速并行） | Tauri 保跨平台与签名更新，GPUI 做 Windows 高性能壳，共用 core/数据目录；NSH 只建议作为第四实验轨，不纳入正式交付矩阵 |
| 唯一发行壳 | **暂只建议 Tauri** | GPUI/Rune 真实签名升级与 mac/Linux 真机未验收；NSH 更是缺少签名安装/更新、20k 性能证据与多个功能/视图闭环 |
| 「轻量/低内存」单独作为卖点 | **暂不成立** | Tauri 的进程树内存高是事实，但 NSH 只有空库 RSS（且为旧包），GPUI/Rune 已有 20k/50k/100k 同口径证据；NSH 的低内存叙事需先补 20k 实测 |

## 6. 优化计划表

> 优先级定义：**P0** = 阻塞作为正式发行主壳的数据/安全/发布问题；**P1** = 主要功能深度、性能证据、平台验证与关键闭环；**P2** = 打磨与自动化。工作量：S ≤0.5 天、M 1–2 天、L ≥3 天。

| 编号 | 优先级 | 壳 | 缺口/证据 | 优化动作 | 验收指标 | 工作量 |
|---|---|---|---|---|---|---|
| N-P0-1 | P0 | NSH | 签名安装/更新不可用：`.iss` 未编译、`NSH_UPDATER_SECRET` 未配置、CI 清单未签名、无真实跨版本升级 | 用 CI/干净宿主重打当前源：配置 `NSH_UPDATER_SECRET`、编译 Inno Setup 安装器、上传签名清单并实跑 vN-1→vN 升级 | 干净 Windows 上签名安装器可安装；应用内更新校验签名并成功升级；release 工件与源码一致（无 `@nsh-miuix` 残留） | L |
| N-P1-1 | P1 | NSH | 性能口径缺失：本机仅有旧包空库启动/RSS/4s CPU，无 20k 首帧/稳态内存/5s 空闲/render p95；`test.mjs` 在本轮高负载下 300s 超时 | 建 20k/50k/100k 共用夹具和 NSH 专用探针：首帧、进程树 WS、5s 空闲 CPU、滚动/输入 p95；先重建当前源包再采；把测试与探针做成可复跑基线 | 产出与 `docs/23` 同表的 NSH 20k/50k 行；`nsh perf` 有 A 级读数；`test.mjs` 在干净宿主 2×全绿 | M/L |
| N-P1-2 | P1 | NSH | 全量 100k 快照 + 任务列表/视图全量 `<Each>`，无虚拟窗；20k+ 未验证 | 任务列表/看板/表格/日历/矩阵改虚拟窗或分页窗口化快照（keyset/受控 page），限制首屏载荷 | 20k/50k 列表可滚动，render p95 ≤8 ms（目标 50k ≤4 ms）；20k 稳态内存与首帧有基线；无整表全量挂载 | L |
| N-P1-3 | P1 | NSH | 功能语义缺口：同步仅 WebDAV/S3（无 OSS）、无后台备份调度器、`sync_on_change` 闭环未验证、节假日流式/农历未接 | 接 OSS 引擎与配置校验；实现或明确登记后台备份调度；验证 db-change→自动同步链；接入 holiday 流式 API 与农历显示 | WebDAV/S3/OSS 保存-测试-同步 3 引擎用例；自动同步/备份触发用例；节假日范围进度与农历展示用例 | M |
| N-P1-4 | P1 | NSH | 视图长尾：缺时间轴、周/年/议程日历、周回顾、Logbook、分诊、命令面板；F2=7、U5=6 | 按 Tauri 信息架构补入口/组件与 JSON 路由，优先时间轴/周日历/年视图/周回顾/Logbook/分诊 | 与 Tauri 页面入口差集清零或在 parity 白名单写明；NSH 无头用例覆盖每个新增入口 | L |
| N-P1-5 | P1 | NSH | 系统集成真机未验、无 Mica、拖放/保存对话框缺失；未进 `ui-entry-parity` / `cross-shell-geometry`；无 175%/IME/UIA 证据 | 实机验证托盘/热键/自启/单实例/通知路由并留证据；补 NSH 到 UI 入口/几何门禁（或独立等价门禁）；补 UIA/IME 探针与 175% 矩阵 | 真实系统注册清单通过；入口/几何门禁 NSH 列 OK；Windows UIA 复选框名称与 IME 组合用例通过；175% 无布局溢出 | M |
| G-P1-1 | P1 | GPUI | 真实签名跨版本升级未跑、`gpui-shell-unix` CI 未绿（docs/22 登记）；mac/Linux 与读屏/175% 宿主边界 | 跑签名 vN-1→vN 升级；修绿 Unix CI；补 NVDA 读屏与 175% 亮暗截图/几何断言 | 签名升级成功；Unix CI 绿；读屏能读勾选/按钮名；175% 几何通过 | M/L |
| R-P1-1 | P1 | Rune | 剩余 rune-kit 硬编码（输入框 boxed、开关 17×14、菜单 icon16/gap10）；>100k keyset、100k 首帧、设置动态搜索未闭环；非 Win/签名/读屏/175% 未验 | 对 rune-kit 能 vendor patch 的硬编码落地或上游 PR；补 >100k keyset 与 100k 首帧；跑签名升级、非 Win 凭据库/读屏/175% 验证 | 3 项硬编码清零或登记；100k 首帧与 >100k 列表可用；签名升级/非 Win/读屏/175% 验收记录 | L |
| T-P1-1 | P1 | Tauri | 50k/100k 启动 9.9–16.6 s 口径待干净复采；无同口径 render p95；175%/暗色/a11y 缺基线；无签名安装包体积读数 | 干净宿主复采 20k/50k/100k 启动与内存；加 render p95 探针；补 175%/暗色/a11y 矩阵与签名安装包读数 | 同表可复算；P3/P6 有 A 级数据；175% 无溢出；安装包体积记录入 `baselines.json` | M |
| N-P2-1 | P2 | NSH | 弹层/菜单无统一入退场、无 reduced-motion；页面一次性工具类与自绘控件未审计 | 给弹层/菜单补统一动效与「减少动效」开关；按 token 收口页面样式；原语使用率审计 | 主要弹层/菜单均有入退场与 reduced-motion 路径；原语覆盖率 ≥90%；视觉目检通过 | M |
| N-P2-2 | P2 | NSH | `perf-probe` 未入 CI；`nsh-parity` 白名单注释陈旧（关系区/维护/节假日）；本地 `.nsh/out` 与当前源码脱节 | 清理陈旧白名单注释并加防漂移检查；把当前源打包+无头+探针纳入 CI 或定时任务；重建本地产物 | 注释与实际路由一致；CI 产当前源包并跑冒烟/探针；文档/产物版本一致 | S/M |

## 7. 未验证 / 不可比项（不宣称完成）

- **NSH 当前源码性能**：无 20k/50k/100k 数据集、无首帧、无 5s 空闲、无 p95；本轮旧包探针受并发 Rust 构建负载污染，不能作为当前构建读数。`perf-probe` 只测启动落盘与 1s/4s RSS/4s 累计 CPU。
- **NSH 本机产物一致性**：`.nsh/out/Orbit.exe` 与 zip 为 2026-12-13 旧构建且含 `@nsh-miuix` 资产；`docs/21 §14.5` 的 2026-12-16 新包读数来自 release runner，本机未复现。
- **NSH 无头测试复跑**：本轮 `node apps/desktop-nsh/scripts/test.mjs` 在并发负载下 300s 超时无输出；`docs/21` 记录的 29/29 ×2 仍为 B 级历史证据，需在干净宿主复验。
- **外部宿主边界**：macOS/Linux 真机安装/IME/读屏/托盘/175% DPI、签名跨版本升级、NVDA/VoiceOver/Orca 对四壳均未完整覆盖；本报告不宣称完成。
- **Tauri**：无本机签名安装包体积、无同口径 render p95；50k/100k 启动 9.9–16.6 s 与 20k 1309–2464 ms 的冷/热口径差异待复采。
- **GPUI**：175% 全场景、NVDA 等读屏、mac/Linux 真机与真实签名升级未完成；gpui 0.3.0 无全局 RTL/任意子树绘制期变换的官方 API 边界仍在。
- **Rune**：100k 只有快照不截断、无首帧；input→present p95 包含 60 Hz present 等待；非 Windows keyring、读屏、175%、真实签名升级未验；rune-kit 硬编码与 >100k keyset 仍登记。
- **范围外**：Flutter 移动端、`apps/mobile-cmp` 的并发 WIP 不在本次评估内；`docs/22` 作为历史报告不修改。

## 8. 证据索引与复跑命令

| 证据 | 命令/位置 | 本轮结果 |
|---|---|---|
| NSH 功能/流程门禁 | `node perf-metrics/nsh-parity.mjs --report target/tmp/nsh-parity-report-4f.md` | 共享 117；Tauri 独有 44（白名单 44）；NSH 独有 8（白名单 8）；19 流程 + 零 `nsh-miuix`；`NSH_PARITY_OK` |
| GPUI 命令差集 | `node perf-metrics/gpui-parity.mjs` | 共享 131；Tauri 独有 30；GPUI 独有 13；`GPUI_PARITY_OK` |
| Rune 命令差集 | `node perf-metrics/rune-parity.mjs` | 共享 121；Tauri 独有 40；Rune 独有 12；20 流程；`RUNE_PARITY_OK` |
| 三壳入口一致性 | `node perf-metrics/ui-entry-parity.mjs` | Tauri/GPUI/Rune 13 设置类 / 5 路由 / 20 键全 OK；NSH 未纳入 |
| 跨壳几何 | `node perf-metrics/cross-shell-geometry.mjs` | 10 项 × GPUI/Rune 同值 OK；NSH 未纳入 |
| GPUI 门禁 | `node perf-metrics/gpui-gate.mjs --gate` | `GPUI_GATE_OK` 12 项：20k 600 ms/120 MB、50k 312.5 ms/119.2 MB、100k 180 MB/0.4 ms、p95 0.49 ms、hidden 91.8 MB、exe 59.2 MB/installer 13.8 MB |
| Rune 门禁 | `node perf-metrics/rune-gate.mjs --gate` | `RUNE_GATE_OK` 14 项：20k 84 ms/129.4 MB、50k 85 ms/161.7 MB、idle 0 s/5s、exe 69.6 MB/installer 18.6 MB、tapBoard 8 ms、tapList 9.1 ms、scroll 5.8 ms、openTask 6.3 ms |
| 无界容器审计 | `node perf-metrics/audit-unbounded.mjs --gate` | OK |
| GPUI 对齐报告 | `node apps/desktop-gpui/scripts/parity-report.mjs` | 12/12 OK |
| NSH 性能探针（旧包） | `node apps/desktop-nsh/scripts/perf-probe.mjs` ×3 | 负载下 `bootMs=933/1122/461`，`idleRssMB=94.8/94.3/93.7`，`steadyRssMB=94.8/105.9/93.7`，`cpuSecAfter4s=1/1.81/0.8`；文档干净样本 797 ms/75.7/75.6/0.47；均不作为当前源正式性能读数 |
| NSH 无头用例 | `node apps/desktop-nsh/scripts/test.mjs` | 本轮 300s 超时（宿主并发 cargo/rustc 负载）；文档记录 29/29 ×2 |
| NSH 产物核查 | `Get-ChildItem apps/desktop-nsh/.nsh/out -Recurse -File` | 本机旧包 2026-12-13 16:22：`Orbit.exe` 48,514,560 B、`Orbit-0.1.4-windows-x86_64.zip` 24,629,523 B，含 `@nsh-miuix` 资产；与 `docs/21 §14.5` 新包 18,136,049 B 不一致 |
| 历史/依据文档 | `docs/22 §13.2`、`docs/23`、`docs/21 §9/§14`、`docs/19 §50–§52`、`docs/29`、`docs/18ab §6`、`docs/18ai §5`、`docs/25 §5` | 评分锚点、历史读数、系统边界与各轮增量 |