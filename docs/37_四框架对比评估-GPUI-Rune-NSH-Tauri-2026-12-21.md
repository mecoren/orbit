# 37 GPUI / Rune / NSH / Tauri 四框架系统性对比评估（2026-12-21，第七十四轮最新产物与代码复评）

> **范围**：本仓桌面四壳 `apps/desktop-tauri`（Tauri 2 + React 19，2026-12-19 起为**只读参考项目**，不再维护）、
> `apps/desktop-gpui`（GPUI 0.3.0 + gpui-kit 1.0.0）、`apps/desktop-rune`（Rune + Rune Kit，Rune R52 终验，上游
> `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`）、`apps/desktop-nsh`（Native Shell 0.10 nightly 2026-12-19 `f82061a`
> + 纯 `nsh` / `nsh/base`，第 25 节终验）。移动端 Flutter 与 `apps/mobile-cmp` 不在评分范围内。
>
> **目的**：以仓库当前 HEAD `3b0ffcff`、版本 **0.1.5 / build 11** 的最新代码与构建产物为准，在 [`docs/35`](35_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md)
> （R50 复评）基础上纳入 R51/R52、G52、N52、第七十三轮收口（GPUI 空闲 CPU 复采、NSH 首屏键集分页与样式审计 22、
> Rune 样式审计 42、窗口几何基线与发布产物新鲜度审计），重新逐项核验、复跑门禁并复算总分；`docs/22`、`docs/30`–`docs/36`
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

**2026-12-21 第七十四轮快照要点（相对 `docs/35` 的新证据）**：

- **GPUI**（`docs/36 §4–§6`、`docs/09 §8.8`）：`tray.rs` 100ms 轮询已改后台线程阻塞 `tray-icon` channel +
  事件驱动 `WakeSignal`；重打 release `orbit-gpui.exe` **62,718,464 B（59.8MiB）**，20k 三批 9 跑中干净窗口 6 跑：
  首帧 **652/653/670/673/683/696ms（中位 672）**、12s WS **99.7–115.0MB（中位 103.5）**、
  idle **0/0/0.016/0.031/0.062/0.094 s/5s（中位 0.0235 s/5s = 0.47%）**、render p95 **0.455–0.535ms（中位 0.48）**；
  `gpui-gate.mjs` 增 `--record-probe`，`baselines.json#gpui` 回写 `measuredAt=2026-12-21`，拦停阈值
  `idleCpuPct` 1.5→**1.0%**，`targetGaps` 清空；`pure_logic` **147 passed**；UIA 探针增 Button/Edit 与「新建」断言；
  release `check-geometry` OK（1280×832，titlebar=48/tabs=32/status=31/nav=184/details=348/row=30/group_header=30/table_header=34）。
- **Rune**（`docs/19 §64–§65`、`docs/36 §4`）：R52 落地跨壳共享 UI 偏好镜像（`SHARED_KEYS` 20 键接入
  `ui_preferences_api`，启动对账/保存镜像）、CSV 标签与 notes 预览、诊断环境/设备标识、About OSS 筛选/排序/详情、
  附件移除/子任务删除确认、表格排序方向/分组折叠/项目折叠持久化、多批 UI 交互细节与跨字号几何收口；
  `rune-parity` 共享 **125**（Tauri 独有 36 白名单 / Rune 独有 12 白名单）；`rune-style-audit` **42/42**；
  最新记录 `cargo test --lib` **238 passed ×2**、`RUNE_GATE_OK（20 项）`、`UI_ENTRY_PARITY_OK`、
  `CROSS_SHELL_GEOMETRY_OK`、`VERSION_SYNC_OK 0.1.5`；Rune 0.1.5 本机 release/安装器未重打
  （本地产物审计为 MISSING，R50 读数沿用 2026-12-20：20k 86ms/125.2MB、50k 65ms/158.9MB、100k 62ms/193.0MB）。
- **NSH**（`docs/21 §23–§25`、`docs/36 §6`）：0.1.5 build 11 重打并产出 `.nsh/out/artifact-manifest.json`
  （版本/字节/sha256），首屏快照改 `updated_at DESC, id DESC` 键集分页（1000/页、200k 上限、显式
  `tasksTruncated`，移除单页 100k 全量读取）；`nsh-style-audit` **22/22** 接入 CI perf-gate；
  `nsh-parity` 共享 **131**（Tauri 独有 30 白名单 / NSH 独有 **9** 白名单）；最终包
  `Orbit.exe` **54,386,176 B**、`Orbit-0.1.5-windows-x86_64.zip` **32,760,506 B**，
  `smoke-packaged` 输出 `ORBIT_NSH_SMOKE_OK version=0.1.5 booted=true`；安装器/更新签名仍为宿主边界。
- **Tauri**：只读参考基线，版本同步到 0.1.5，无新一轮壳层变更；187 命令/839 vitest/86 e2e 等历史基线沿用。
- **本机复跑（2026-12-21 本轮）**：`gpui-parity`、`rune-parity`、`nsh-parity`、`ui-entry-parity`、
  `cross-shell-geometry`、`rune-style-audit`、`nsh-style-audit`、`rune-gate --gate`、`gpui-gate --gate`、
  `audit-unbounded --gate`、`oss-parity --gate`、`bump-version --check` 全绿；
  `release-artifacts-audit` 输出 `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=2`
  （GPUI 缺 v0.1.5 安装器、Rune 无 release 产物）。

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
     `present_probe` p95 26.692ms 含 60Hz 等待，不与 GPUI render p95（0.48ms）等值。
   - P5 包体：Tauri 无本机签名安装包读数，以 exe 16.3MB（C 级代理）记；NSH 只有便携 zip（非安装器）。
10. **2026-12-21 第七十四轮评分变化（只在新证据跨档或纠正旧口径时改分）**：

    | 壳 | 分项 | docs/35（R50，12-21 早） | 本轮 | 依据 |
    |---|---|---:|---:|---|
    | Tauri | 全部 19 项 | 84.20 | 84.20（不变） | 只读参考，无新壳层变更/新读数 |
    | GPUI | P4 空闲 CPU | 9（0.062 s/5s） | **10** | G52 事件驱动托盘后 release 复采 6 个干净窗口样本中位 **0.0235 s/5s = 0.47%**（≤0.05 s/5s 落 10）；`gpui-gate` 阈值回 1.0% 且 `targetGaps` 清空 |
    | GPUI | 其余 18 项 | 原样 | 原样 | 无跨档新证据；P1 672ms/8、P2 103.5MB/9、P3 0.48ms/10、P5 13.8MB/9、P6 180MB/9 均维持 |
    | Rune | 全部 19 项 | 84.50 | 84.50（不变） | R52 样式审计 42/42、共享偏好镜像、238×2 属证据加强，未跨锚点档位；2 项上游硬编码/175%/读屏/非 Win 仍保留 |
    | NSH | P6 大数据扩展 | 8（snapshot 100k 全量） | **9** | 首屏快照改键集分页（1000/页、200k 上限、显式 `tasksTruncated`），100k 43ms/195.3MB 无截断（≤240MB 落 9；≤150MB 的 10 档未达）；P1/P3 的口径缺口仍单独在 P1/P3 计分 |
    | NSH | 其余 18 项 | 原样 | 原样 | 样式审计 22/22 与产物清单属证据加强；U2 仍 7（无原语覆盖率量化）、F4 仍 6（无签名安装器）、P5 仍 6（zip 32.76MB） |

    > **与 `docs/35` 的差异**：GPUI P4 9→10（+0.50）、NSH P6 8→9（+0.50），其余不变；
    > 总分 **Tauri 84.20 / GPUI 88.00 / Rune 84.50 / NSH 78.50**；排序保持
    > **GPUI > Rune > Tauri（参考基线）> NSH**。算术核验见 §4.8。

### 1.3 四段结构对照

本报告严格包含四段：§一 **填写说明** → §二 **评分维度定义与量化标准** → §三 **权重分配依据** → §四 **评分结果汇总**
（逐项折算明细、总评表、分维度结论、逐项依据、官方特性交叉印证、最优适用场景、未验证边界）；§五为**修改优化计划表**，
§六为**证据索引与复跑命令**。

### 1.4 最新构建产物与代码基线核验（2026-12-21 本轮）

| 壳 | 版本/产物 | 本机实测 | 结论 |
|---|---|---|---|
| Tauri | 0.1.5（只读参考，不构建） | `package.json` 0.1.5；历史基线 187 命令 / 839 vitest / 86 e2e | 参考基线，无新产物 |
| GPUI | `orbit-gpui.exe` **62,718,464 B（59.8MiB）**，sha256 前 16 `31e9aba553af3a81`，mtime 2026-12-21 16:34 | `gpui-gate --gate` → `GPUI_GATE_OK（12 项）`：20k 672ms/103.5MB、50k 312.5ms/119.2MB、100k 180MB/0.4ms、p95 0.48ms、hidden 91.8MB/46ms、exe 59.8MB/installer 13.8MB | exe 新鲜；**缺 v0.1.5 安装器**（`release-artifacts-audit` PARTIAL） |
| Rune | **无 0.1.5 release 产物**；性能/包体沿用 R50 0.1.4 记录（release 78,930,432 B / 75.27MiB；NSIS 20,809,649 B / 19.85MiB） | `rune-gate --gate` → `RUNE_GATE_OK（20 项）`：20k 86ms/125.2MB、50k 65ms/158.9MB、100k 62ms/193MB、idle 0、exe 75.27MB/installer 19.85MB、交互 0.1/8/6.3/4.6/5.1ms、呈现 p50 10.453/p95 26.692/max 59.4ms | 代码/门禁绿；**本机无 0.1.5 release/安装器**（MISSING，需重打，F4 仍按既有发行链计 8） |
| NSH | `Orbit.exe` **54,386,176 B**（sha256 前 16 `cb1350d950d532a0`）；`Orbit-0.1.5-windows-x86_64.zip` **32,760,506 B**（sha256 前 16 `ccbcbdcd6fb52510`）；`artifact-manifest.json` version=0.1.5 build=11，`updaterSecretConfigured=false` | `NSH_PACKAGE_OK version=0.1.5 build=11`；`smoke-packaged` 通过（`ORBIT_NSH_SMOKE_OK version=0.1.5 booted=true`）；`NSH_STYLE_AUDIT_OK（22/22）`；`NSH_PARITY_OK`（共享 131 / Tauri 30 / NSH 9） | 产物最新且可冒烟；无编译安装器/签名清单 |

**代码与门禁复跑结果（本轮，2026-12-21）**：

- 源码规模：GPUI 88 个 `.rs` / 74,354 行 / 19 个 view；Rune 38 个 `.rs` / 57,778 行 / 14 个 view 模块；
  NSH 34 个 `.ts/.tsx` / 20,779 行；Tauri 134 个 feature 文件。
- 跨壳：`ui-entry-parity` → `UI_ENTRY_PARITY_OK`（13 设置分区 / 5 路由 / 20 共享偏好键）；
  `cross-shell-geometry` → `CROSS_SHELL_GEOMETRY_OK`（10 项几何 + 窗口基线 1280×832 / 900×600 +
  圆角 4 + 字阶 4 + 色板 6；NSH 9/10 几何 + 3/3/6）。
- 命令面：`gpui-parity` 131/30/13；`rune-parity` 125/36/12 + 流程 20 项 ok；`nsh-parity` 131/30/9 + 流程全 ok。
- 样式：`rune-style-audit` **42/42**；`nsh-style-audit` **22/22**。
- 公共：`audit-unbounded --gate` 0 命中；`oss-parity --gate` 清单 129 / 依赖 130 一致；
  `bump-version --check` → `VERSION_SYNC_OK 0.1.5`。
- 产物：`release-artifacts-audit` → `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=2`
  （GPUI 缺 v0.1.5 安装器、Rune 无 release 产物；非 `--require` 不拦停）。
- Rune 单测：本机因 `zstd-sys lib.exe 1104`/MSYS 环境阻塞未在本轮重跑，沿用 `docs/36 §4.1` 最新记录 **238 passed ×2**；
  其余 Rune 门禁均已复跑。GPUI `pure_logic` 最新记录 147 passed（`docs/36 §4`）。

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
| UI 表现力（30%） | U1 | 几何/像素一致性 | 1280×832 主窗口、最小 900×600、标题栏 48、动作行 32、状态栏 31、侧栏 184/折叠 48、详情 348、行高 30、表头 34、设置行 68 等几何；高 DPI 与响应式 | 跨壳几何门禁、几何断言、场景/DPI 截图 |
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

> 权重是「本项目用户优先级」参数，不是框架固有属性。本轮保持与 `docs/35` 相同权重以确保跨轮可比。

## 四、评分结果汇总（模块 4）

### 4.1 逐项原始得分、权重与折算明细

> 单元格格式：**原始分 / 折算分**（折算分满分 = 该细项权重×10，如 U1 6% → 满分 6.0）。四列顺序：Tauri / GPUI / Rune / NSH。

| 编号 | 细分项 | 权重 | Tauri | GPUI | Rune | NSH | 依据摘要（详见 §4.4） |
|---|---|---:|---:|---:|---:|---:|---|
| U1 | 几何/像素一致性 | 6% | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | 8 / 4.80 | Tauri 规格源；GPUI 10 项几何+64 场景 150%；Rune 10 项跨壳 + 1280/900×600×1.0/1.5/1.75 零 Escape + 字号档 4；NSH 9/10 且无 DPI 矩阵 |
| U2 | 原语/组件完整度 | 5% | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | 7 / 3.50 | Tauri shadcn/Radix；GPUI gpui-kit 1.0.0；Rune 样式审计 42/42，余 2 项上游硬编码；NSH 自建 kit，页面仍有一次样式，无覆盖率量化 |
| U3 | 动效/交互反馈 | 4% | 8 / 3.20 | 9 / 3.60 | 8 / 3.20 | 7 / 2.80 | GPUI 167ms 双向遮罩/焦点；Rune R50 默认 GPU/Mica + wheel_glide、reduced-motion/对比度/文本缩放，present p95 26.692ms、交互 update p95 ≤7.981ms；NSH 菜单/拖拽过渡但缺全量对话框/页面续播探针 |
| U4 | 主题/DPI/字体 | 4% | 9 / 3.60 | 8 / 3.20 | 8 / 3.20 | 8 / 3.20 | Tauri 主题/自定义/字体三轴；GPUI 20 共享键/自定义/Mica/无 5 预设/无真实 175%；Rune R52 20 共享键镜像 + 默认+5 预设/Mica/字号字重，无字体家族 UI/无真实 175%/读屏；NSH Mica+预设/自定义/字号字重但无共享键/DPI 矩阵 |
| U5 | 复杂视图表现力 | 6% | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | 8 / 4.80 | Tauri 28 视图；GPUI 19 视图；Rune 14 视图覆盖列表/五档日历/看板/表格/矩阵/统计/回顾/分诊/规划/搜索/命令面板 + R52 CSV/诊断/OSS/确认；NSH 全主视图，时间轴跨零点/面板深度差 |
| U6 | 文本/IME/无障碍 | 5% | 9 / 4.50 | 9 / 4.50 | 7 / 3.50 | 6 / 3.00 | Tauri WebView2（C）；GPUI Windows UIA 20 复选框 + IME「你好」；Rune AccessKit/UIA 探针、IME 不稳；NSH 原生输入+角色/键盘导航，无 OS 级探针 |
| F1 | 业务命令覆盖 | 9% | 10 / 9.00 | 9 / 8.10 | 9 / 8.10 | 9 / 8.10 | Tauri 187 命令参考；GPUI 131/30/13、Rune 125/36/12、NSH 131/30/9 全白名单；Rune R52 共享偏好接入、NSH 增键集分页命令 |
| F2 | 页面/入口覆盖 | 6% | 10 / 6.00 | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | `ui-entry-parity` 13 设置分区/5 路由/20 共享偏好键；三壳入口全过；NSH 余 1 项深度差 |
| F3 | 系统集成 | 6% | 10 / 6.00 | 9 / 5.40 | 8 / 4.80 | 7 / 4.20 | Tauri 插件全；GPUI 六项 Windows 验证；Rune 托盘/热键/通知/单实例/自启/文件对话框有，非 Win 真机未验；NSH 代码齐全但真实注册未验、仅 Windows |
| F4 | 发布/更新/安装 | 6% | 10 / 6.00 | 7 / 4.20 | 8 / 4.80 | 6 / 3.60 | Tauri 三平台签名更新参考；GPUI/Rune 真实签名升级未跑（Rune R50 NSIS 19.85MiB + latest-rune + 三平台作业；GPUI 本机缺 0.1.5 安装器）；NSH 便携 zip 32.76MB、无编译安装器/签名清单 |
| F5 | 数据安全/配置 | 5% | 9 / 4.50 | 9 / 4.50 | 8 / 4.00 | 8 / 4.00 | 共用 core 加密；Tauri/GPUI 系统凭据库；Rune keyring 三平台目标已接线但仅 Windows 实测，R52 接共享偏好镜像/损坏隔离；NSH 凭据/session_token 存 SyncConfigRepo |
| F6 | 平台覆盖 | 4% | 9 / 3.60 | 7 / 2.80 | 7 / 2.80 | 7 / 2.80 | Tauri 三平台发布；GPUI/Rune Windows 验证 + 跨平台接线；NSH 仅 Windows |
| F7 | 测试/自动化 | 4% | 9 / 3.60 | 9 / 3.60 | 8 / 3.20 | 8 / 3.20 | Tauri 839 vitest+86 e2e；GPUI 147 pure_logic+workflow+门禁；Rune 238×2+workflow+20 项 gate+样式审计 42+定时交互探针，无 e2e/视觉/DPI CI；NSH 71×2 入 CI+样式审计 22+门禁，缺视觉/DPI/e2e/性能 CI |
| P1 | 20k 启动/首帧 | 6% | 5 / 3.00 | 8 / 4.80 | 9 / 5.40 | 9 / 5.40 | Tauri 1309–2464ms；GPUI 672ms（中位，≤700 落 8）；Rune 86ms（窗口可见；50k 65ms、100k 62ms）；NSH 窗口可见 91ms（代理口径；50k 22、100k 43） |
| P2 | 20k 稳态内存 | 6% | 5 / 3.00 | 9 / 5.40 | 9 / 5.40 | 9 / 5.40 | Tauri 359–472MB 进程树；GPUI 103.5MB（≤130 落 9）；Rune GPU/Mica 默认 125.2/124.9MB（CPU 回退 96.4/96.3MB）；NSH 123.5–125.8MB |
| P3 | 滚动/渲染 p95 | 5% | 6 / 3.00 | 10 / 5.00 | 8 / 4.00 | 6 / 3.00 | GPUI render p95 0.48ms；Rune update p95 tapBoard 7.981/tapList 6.349/scroll 4.582/openTask 5.058ms，present p95 26.692ms（GPU 默认）；Tauri/NSH 无同口径 p95 |
| P4 | 空闲 CPU | 5% | 8 / 4.00 | 10 / 5.00 | 10 / 5.00 | 10 / 5.00 | Tauri 0.18–0.43s/5s；GPUI 中位 0.0235s/5s=0.47%（事件驱动托盘修复）；Rune 0.0×3（20k/50k/100k）；NSH 0–0.047/0–0.016/0s/5s |
| P5 | 安装包体积 | 3% | 8 / 2.40 | 9 / 2.70 | 8 / 2.40 | 6 / 1.80 | Tauri exe 16.3MB 无签名安装器（C）；GPUI NSIS 13.8MB（exe 59.8MiB）；Rune NSIS 19.85MiB（exe 75.27MiB）；NSH zip 32.76MB（exe 54.39MB） |
| P6 | 大数据扩展 | 5% | 7 / 3.50 | 9 / 4.50 | 9 / 4.50 | 9 / 4.50 | Tauri 50k/100k 探针待干净复采；GPUI 100k 180MB；Rune 100k 62ms/193.0MB、100001 行不截断、分页上限 200k；NSH 100k 43ms/195.3MB、键集分页 1000/页/200k 上限/`tasksTruncated` |
| **合计** | | **100%** | **84.20** | **88.00** | **84.50** | **78.50** | 分项折算分求和（19 项权重×10） |

### 4.2 总评表（按要求的维度汇总格式）

| 维度（权重） | 指标 | Tauri | GPUI | Rune | NSH | 相对 Tauri 判定 |
| --- | --- | --- | --- | --- | --- | --- |
| UI 表现力（30%） | 6 项原始均分 / 折算 | 8.83 / 26.60 | 8.83 / 26.60 | 8.17 / 24.70 | 7.33 / 22.10 | GPUI 全面对齐+局部超越（U3 9>8；U4 8<9、175%/读屏边界）；Rune 主体对齐未全面（U2/U3/U4/U6 有边界）；NSH 未对齐、差距明显 |
| 功能覆盖（40%） | 7 项原始均分 / 折算 | 9.57 / 38.70 | 8.43 / 34.00 | 8.14 / 33.10 | 7.71 / 31.30 | GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距 |
| 运行时性能（30%） | 6 项原始均分 / 折算 | 6.50 / 18.90 | 9.17 / 27.40 | 8.83 / 26.70 | 8.17 / 25.10 | GPUI / Rune 全面超越；NSH 已测项部分超越，但缺可交互首帧与同口径 p95、包体落后，未全面对齐 |
| 100 分制总分 | 加权求和 | **84.20** | **88.00** | **84.50** | **78.50** | 按本项目日常使用优先级排序：**GPUI > Rune > Tauri（参考基线，不再维护）> NSH** |

> 读表提醒：GPUI P4 由 9→10（新 idle 0.47%）使总分 87.50→**88.00**；NSH P6 由 8→9（键集分页 200k）
> 使总分 78.00→**78.50**；Rune 总分 84.50 不变（R52 证据加强未跨档）。Tauri 84.20 为只读参考基线。

### 4.3 分维度结论（对齐 / 超越 / 差距判定）

#### 4.3.1 UI 表现力：GPUI 全面对齐并局部超越；Rune 主体对齐未全面；NSH 未对齐、差距明显

- **GPUI（26.60 / 30，原始均分 8.83，与 Tauri 持平）**：10 项几何门禁 + 64 场景 150% DPI、13 设置分区/5 路由/
  20 共享偏好键全过；19 个 view 文件覆盖日历五档/看板/矩阵/统计/周回顾/规划今天/分诊/命令面板；release
  `check-geometry` 输出 1280×832 全项几何通过；U3 9 > Tauri 8（167ms 共享遮罩双向、对话框续播、焦点安全、原生 GPU，
  render p95 0.48ms）；U4 8 < 9（无 5 套主题预设、175% 全场景/NVDA/VoiceOver/Orca/mac/Linux 真机仍是宿主边界）。
- **Rune（24.70 / 30，原始均分 8.17）**：
  - **主体对齐**：10 项跨壳几何与 GPUI 同值；R45/R48/R49 全表面零 Escape（1280×832、900×600 × 1.0/1.5/1.75 七组，
    含日历五档 + 详情并排 + 状态栏长撤销块）；R52 补 900×600 + 字号档 4 全表面零 Escape（修设置页 10 处横向逃逸）、
    跨字号几何、共享偏好镜像（20 键）、表格排序/分组折叠持久化；14 个 view 模块覆盖五档日历、看板、表格、矩阵、
    统计热力图、回顾/项目回顾、分诊、规划今天、全局搜索、命令面板、CSV/诊断/OSS/确认；样式审计 **42/42**。
  - **改善但未全面**：U3 8（Mica/滚轮滑行/减少动效/高对比/文本缩放已接，但 `present_probe` p95 26.692ms
    仍高于 16.7ms 帧预算，CPU 回退保留）；U4 8（默认+5 预设/Mica/字号/字重/共享偏好成立，但无字体家族 UI、
    无真实 175% 矩阵、读屏实机、非 Win 未闭环）；U6 7（IME 探针不稳、无读屏实机）；U2 8（输入框 boxed 面、
    菜单 icon16/gap10 两项上游硬编码）。
- **NSH（22.10 / 30，原始均分 7.33）**：几何门禁 9/10（`settings_title=13` 设计差异登记）、Mica/自绘窗口钮/
  五档字号（`setFontScale` 只缩文字不缩几何）、5 套主题预设 + 自定义、Apple-inspired token、`nsh-style-audit` 22/22
  （页面层零裸原生控件、Dialog 语义、List 虚拟化、快照分页）；但无 DPI 矩阵、页面仍有一次性工具类与无原语覆盖率量化
  （U2 7）、无全量对话框/页面入退场续播与焦点归还探针（U3 7）、无字体家族/共享键/DPI 矩阵（U4 8）、
  时间轴跨零点截断与面板深度差（U5 8）、无 OS 级 UIA/IME/读屏验证（U6 6）。

#### 4.3.2 功能覆盖：GPUI 基本全面对齐、发行闭环未完成；Rune 核心对齐、长尾有差距；NSH 部分对齐、明显差距

- **GPUI（34.00 / 40，原始均分 8.43）**：`gpui-parity` 共享 131 项、Tauri 独有 30 / GPUI 独有 13 全白名单、P0=0；
  `ui-entry-parity` 全过；F1/F2/F3/F5/F7 均 9；Windows 托盘/通知/热键/单实例/自启/文件对话框已验证；
  147 `pure_logic` + workflow 3 + ui_behavior 5 + parity-report 12/12 + gpui-gate 12 项。F4=7（真实签名升级未跑、
  `gpui-shell-unix` CI 未验、本机缺 v0.1.5 安装器）、F6=7（mac/Linux 真机未验）。
- **Rune（33.10 / 40，原始均分 8.14）**：
  - **核心对齐**：`rune-parity` 共享 125 项，Tauri 独有 36 / Rune 独有 12 全白名单（R52 移除 `ui_preferences` 白名单并
    接入共享偏好镜像）；238×2 单测记录、workflow、`rune-gate` 20 项、present probe、perf_interact（阈值 2/8/8/8/8ms）、
    `rune-probes.yml` 定时 headless 交互探针；13 设置分区/5 路由/20 偏好键全过；R52 补 CSV 标签/notes、诊断环境/
    设备标识、About OSS 筛选/排序/详情、附件/子任务确认、分组折叠持久化；R50 已有 NSIS 19.85MiB、>100k 键集分页
    至 200k、回收站 3s 冷静期、主题预设、跨壳 token 门禁。
  - **长尾差距**：F3=8（非 Windows 真机凭据/注册未验）；F4=8（真实签名跨版本升级未跑；本机 0.1.5 release 未重打）；
    F5=8（keyring 三平台目标已接线但仅 Windows 实测）；F6=7（mac/Linux 真机未验）；F7=8（无 e2e/视觉/DPI CI）；
    U6=7（IME/读屏）。**功能面并无主路径缺失**，剩余为验证/平台/发行闭环与少量 UI 细节（见 §五）。
- **NSH（31.30 / 40，原始均分 7.71）**：`nsh-parity` 共享 131 项、Tauri 独有 30 / NSH 独有 9 全白名单、流程 50+ 项、
  零 `nsh-miuix`；13 设置分区/主入口全部接入；第 16–25 节落地 NLP v2、日历五档、分诊、周回顾、项目回顾、
  Logbook、命令面板、全局搜索、规划今天、Markdown、拖拽、批量、提醒、键盘导航、筛选器、主题预设、云备份、
  后台备份、`sync_on_change`、STS `session_token`、首屏键集分页（1000/页、200k 上限、`tasksTruncated`）；
  71/71 ×2 入 CI、样式审计 22/22 入 CI。F3=7（真实注册未验、仅 Windows）、F4=6（仅便携 zip、`.iss` 未编译、
  清单未签名）、F5=8（凭据存 SyncConfigRepo）、F6=7、F7=8。

#### 4.3.3 运行时性能：GPUI / Rune 全面超越 Tauri；NSH 已测项部分超越、未全面对齐

- **GPUI（27.40 / 30，原始均分 9.17）**：20k 首帧 **672ms**（6 个干净窗口样本中位，vs Tauri 1309–2464ms）；
  20k WS **103.5MB**（vs Tauri 359–472MB）；idle **0.0235 s/5s = 0.47%**（事件驱动托盘修复后，≤0.05 落 10）；
  render p95 **0.48ms**；50k **312.5ms/119.2MB**；100k **180MB/0.4ms**；hidden 91.8MB/唤醒 46ms；
  exe 59.8MiB / installer 13.8MB；`gpui-gate --gate` 12 项全过且 `targetGaps` 清空。**全面超越**。
- **Rune（26.70 / 30，原始均分 8.83）**：R50 真窗 GPU/Mica 默认 20k 暖启 **84/86ms**、WS **125.2/124.9MB**、
  private 92.9/92.8MB、idle 0.0×2；50k 65/62ms、157.3/158.9MB；100k 62ms、**193.0MB**、idle 0.0；
  `perf_interact` 上界 idle 0.06 / tapBoard **7.981** / tapList 6.349 / scroll 4.582 / openTask 5.058ms；
  `present_probe` p50 10.453 / p95 26.692 / max 59.4ms（阈值 12/30/60）；`rune-gate` 20 项全过；
  >100k 键集分页到 200k、100001 行 `verify_snapshot` 全量。相对 Tauri 启动/内存/空闲/50k/100k 明显领先，
  **全面超越**（P2 因 GPU 默认 125MB 落 9，CPU 回退 96.4MB 保留；P5 与 Tauri 同档 8）。
- **NSH（25.10 / 30，原始均分 8.17）**：20k 窗口可见 91ms（非可交互首帧）、WS 123.5–125.8MB、
  idle 0–0.047s/5s；50k 22ms/155.9MB/0；100k 43ms/195.3MB/0；首屏快照键集分页至 200k（P6 9）；
  无同口径 render/scroll p95（P3 封顶 6）；看板/日历/四象限仍窗口化；包体 zip 32.76MB（P5=6）。
  已测项部分超越，**不能判定全面超越**。

### 4.4 逐项判定依据（实测 / 仓库证据 / 文档）

#### UI 表现力

- **U1 几何/像素一致性**：
  - Tauri（9，B）：`docs/04` 定义 1280×832、标题栏 48、动作行 32、状态栏 31、侧栏 184、详情 348、行高 30；
    扣分在 WebView 字体度量/滚动条/系统缩放可能 1–2px 差且无 175% 矩阵。
  - GPUI（9，A/B）：10 项几何门禁 + 64 场景 150% DPI；release `check-geometry` 本轮实测
    `window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`；
    175% 与全暗色矩阵未完成。
  - Rune（9，A/B）：`cross-shell-geometry` 10 项 × GPUI/Rune 同值 + R50 圆角 4/字阶 4/色板 6 token；
    R45/R48/R49 全表面零 Escape 七组（含日历五档+详情并排+状态栏长撤销块）；R52-7 增 900×600 + 字号档 4
    全表面零 Escape 并修 10 处设置页横向逃逸；R50 900×600 表格横向滚动用例；真实 175% 实机矩阵与非 Win 未验。
  - NSH（8，B）：`App.test.tsx` 几何断言 1280/960/600/1200/840/760 响应式；`cross-shell-geometry` 9/10
    （`settings_title=13` 登记）；窗口基线 1280×832 / 最小 900×600 本轮纳入；无 DPI 矩阵与全量截图。
- **U2 原语/组件完整度**：
  - Tauri（9，B）：shadcn/Radix 原语齐全，仍有少量页面级样式耦合。
  - GPUI（9，B）：gpui-kit 1.0.0 经 30+ 轮收口，88 文件 / 74,354 行，无 vendor 补丁。
  - Rune（8，B）：`ui/widgets.rs` + rune-kit；38 文件 / 57,778 行 / 14 view 模块；`rune-style-audit` **42/42**
    （R52 新增偏好键/镜像/持久化/表格空态/字号零 Escape/reduced-motion/模态焦点/帧率与横滚守卫）；
    仍余输入框 boxed 面、菜单 icon16/gap10 两项上游硬编码，无像素基线。
  - NSH（7，B）：`kit.tsx` 986 行/28 导出，34 个 app 文件 / 20,779 行；`nsh-style-audit` **22/22**
    （token/主题预设/零第三方 UI 库/零 nsh-miuix/零裸原生控件/List 虚拟化/Dialog 语义/快照分页/产物清单）；
    页面仍有大量一次性工具类与自绘控件，无原语覆盖率量化门禁。
- **U3 动效/交互反馈**：
  - Tauri（8，B）：CSS transition + Radix 弹层统一；Web 主线程长任务可打断，无系统级 reduced-motion 门禁。
  - GPUI（9，A/B）：167ms 共享遮罩双向、对话框续播、焦点安全、首帧 paint 重锚；render p95 0.48ms；
    原生 GPU 路径无 WebView 主线程阻塞。
  - Rune（8，A/B）：R49 接系统 reduced-motion/高对比/文本缩放与 60/30fps 上限；R50 恢复 Windows 真窗默认
    GPU/Mica + `wheel_glide`（`ORBIT_RUNE_CPU=1` 回退），`present_probe` GPU 20k p50 10.453/p95 26.692/max 59.4ms，
    `perf_interact` tapBoard 7.981/tapList 6.349/scroll 4.582/openTask 5.058ms（≤8ms）；R52 补多批 hover/press/
    focus/help/role 与模态焦点环/减少动效落定守卫；modal 退场 167ms、菜单进场 167ms、页面入场 250ms。
    未到 9 档：present p95 26.692ms 仍高于 16.7ms 帧预算，2 项上游硬编码，真机探针未入 CI。
  - NSH（7，B）：菜单入退场 `popupStartingClass`、按钮/图标钮/开关/色板/拖拽区 transition + `motion-reduce:`、
    toast；R52 样式审计新增 Dialog role/accessibilityLabel 与菜单/控件动效降级钩子；缺全量对话框/页面入退场续播
    与焦点归还探针。
- **U4 主题/DPI/字体**：
  - Tauri（9，B/C）：主题模式、自定义/预设、字体家族/字号/字重、20 共享偏好键；DPI 交 WebView2/OS，无 175% 专项。
  - GPUI（8，B）：20 共享键双向镜像、深色 Mica、字体家族/字号/字重档、自定义主题、150% 64 场景；175% 未验，
    无 Tauri 的 5 套主题预设，首次迁移防覆盖边界保留。
  - Rune（8，B）：13 分区/5 路由；R50 默认墨色 + 5 套 Tauri 同 id 预设（黑曜石/深海/暮光/翡翠夜/日光）与自定义
    强调色互斥、Mica 默认恢复、字号/字重/状态栏字号；R52-1 接入跨壳 20 共享偏好键镜像与 mtime/updated_at 对账，
    `rune_settings.json` 损坏隔离 `.corrupt-*`；无字体家族 UI 控件（仅共享键表），无真实 175% DPI 矩阵与读屏实机，
    非 Windows 未验。
  - NSH（8，B）：nsh 0.10 Mica + 5 套主题预设 + 自定义 + 五档字号/字重；无字体家族/共享键/DPI 矩阵。
- **U5 复杂视图表现力**：
  - Tauri（9，B）：28 个视图/面板文件，覆盖列表/表格/看板/日历五档/四象限/统计/时间轴/回顾/Logbook/年度/
    分诊/周回顾/规划今天/标签/筛选器/命令面板/Markdown。
  - GPUI（9，A/B）：19 个 view 文件覆盖命令面板/新建/日期/详情/看板/标签/Markdown/矩阵/规划/重复/回顾/筛选/
    搜索/设置/统计/表格/分诊/周回顾/五档日历。
  - Rune（9，A/B）：14 个 view 模块覆盖看板（五维分组）、日历五档（月/周/日时间轴/议程/年）、日期选择、详情
    （子任务/评论/提醒/附件/关联/活动）、弹层、列表（Logbook 由「已完成」按完成日分组等价承载）、Markdown、
    矩阵（格内虚拟化）、回顾（周回顾/规划今天/分诊/项目回顾）、设置（检索/定位高亮）、统计（热力图月份刻度/
    星期标/图例）、表格（列显隐/拖拽列宽/窄窗横滚/排序方向/分组折叠持久化）、回收站；R52 增 CSV 标签/notes、
    诊断环境/设备标识、OSS 筛选排序详情、附件/子任务确认。
  - NSH（8，B）：列表/表格/看板/日历五档/矩阵/统计/Logbook/分诊/周回顾/项目回顾/规划今天/全局搜索/命令面板/
    Markdown/标签/模板/筛选器/云备份；长尾：时间轴跨零点截断与部分面板深度差。
- **U6 文本/IME/无障碍**：
  - Tauri（9，C）：WebView2/Chromium 自带 IME 与可访问性树；本仓无 Tauri 侧 UIA/IME 实测探针。
  - GPUI（9，A/B）：实测 Windows UIA 20 个复选框（Off/On 名称正确）、IME 组合 `nihao` + 空格提交「你好」；
    UIA 探针 R52 增 Button/Edit 快照与「新建」按钮；NVDA/VoiceOver/Orca 与 mac/Linux 未验。
  - Rune（7，B）：AccessKit UIA 探针可读复选框/TogglePattern；脚本化 IME 非交互宿主不稳；无读屏实机验收；
    R48 补 48 处 focusable/Tab/focus ring，R49 补系统 reduced-motion/高对比/文本缩放，R52 补多视图 role/help/
    focus/press；但不等同 OS 级无障碍验收。
  - NSH（6，B/C）：原生 `Input`/TextField + `accessibilityLabel`/`role`/`keymap` + 列表 j/k/↑↓/Enter 导航 +
    无头可访问性查询；无 OS 级 UIA/IME/读屏/175% 验证。

#### 功能覆盖

- **F1 业务命令覆盖**：
  - Tauri（10，A）：`#[tauri::command]` 187 个，参考实现。
  - GPUI（9，A）：`gpui-parity` 共享 131；Tauri 独有 30（白名单 30）；GPUI 独有 13（白名单 13）。
  - Rune（9，A）：`rune-parity` 共享 **125**；Tauri 独有 36（白名单 36）；Rune 独有 12（白名单 12）；流程 20 项全 ok；
    R52 接入 `ui_preferences_api` 并移除白名单，R50 新增 `list_todo_tasks_page_with_description`（RUNE_ONLY 登记）；
    保持 `RUNE_PARITY_OK`。
  - NSH（9，A/B）：`nsh-parity` 共享 **131**；Tauri 独有 30（白名单 30）；NSH 独有 **9**（白名单 9；新增
    `list_todo_tasks_page_with_description` 支撑键集分页）；流程 50+ 项全 ok + 零 `nsh-miuix`；
    同步进度/项目删除 5s 撤销已闭环。
- **F2 页面/入口覆盖**：
  - Tauri（10，A/B）：13 设置分类、5 顶层路由与全部弹层/视图参考源。
  - GPUI（9，A）：`ui-entry-parity` 13 设置分区/5 路由/20 共享偏好键全过。
  - Rune（9，A）：同门禁 13 分区/5 路由/20 键全 OK；设置检索补主题预设/共享偏好；所有弹层（标签/筛选器/模板/
    项目/任务新建/周回顾/规划/分诊/CSV/日期/确认/主题编辑/删除确认/附件移除/子任务删除）接入。
  - NSH（9，A/B）：13 设置分区齐全；`ViewKey` 15 项纳入 `ui-entry-parity`；剩余深度差 1 项。
- **F3 系统集成**：
  - Tauri（10，B）：tray/notification/global-shortcut/single-instance/autostart/window-state + tray.rs/
    mica_cmd/AUMID/通知调度器，三平台成熟。
  - GPUI（9，B）：托盘/通知/热键/单实例/自启/文件对话框六项 Windows 验证；R52 托盘改事件驱动；mac/Linux 真机未验。
  - Rune（8，B）：托盘/全局热键 Alt+Shift+O/通知（含 AUMID/计划通知）/单实例/自启（`--hidden`）/文件对话框/
    keyring 三平台接线与 Windows 实测；非 Windows 真机未验。
  - NSH（7，B/C）：单实例/热键/托盘/自启/显式退出/Mica/46×32 窗口钮/保存对话框/附件拖放代码齐全；无头测试不触达
    真实注册表/热键/自启，仅 Windows。
- **F4 发布/更新/安装**：
  - Tauri（10，B/C）：三平台六键清单、GitHub Release、`latest.json` 单点合成与签名 updater 参考。
  - GPUI（7，B/C）：NSIS 13.8MB、`latest-gpui.json`、验签链与 release 作业接线；真实签名升级未跑，Unix CI 未验；
    本轮 `release-artifacts-audit` 确认 GPUI 有 0.1.5 exe 但**缺 v0.1.5 安装器**。
  - Rune（8，B/C）：R50 NSIS **20,809,649 B（19.85MiB）**、`latest-rune.json`、三平台 release 作业与平台键齐备、
    生产 release 78,930,432 B（75.27MiB）/ tooling 84,754,944 B；真实签名跨版本升级仍未跑；本轮审计确认 Rune
    本机无 0.1.5 release 产物（需重打，不改变既有发行链评分）。
  - NSH（6，B/C）：最终包 exe 54,386,176 B / zip 32,760,506 B、清单/冒烟通过；`.iss` 未编译、`NSH_UPDATER_SECRET`
    未配置导致清单未签名/应用内安装不可用。
- **F5 数据安全/配置**：
  - 四壳共用 `orbit-core`：SQLCipher、PBKDF2 600k 单调不降级、同步 E2E AES-256-GCM、全量备份加密容器；无账号、无遥测。
  - Tauri（9，B）：系统凭据库 + `EncryptedConfigStorage`。
  - GPUI（9，B）：共享 `ui_preferences.json`（20 键合并写/None 删除/未知保留/`updated_at` 防倒流/损坏隔离/原子写）+
    Windows CEK/凭据库。
  - Rune（8，B）：keyring 三平台 target 依赖已接线（Windows Credential Manager / macOS Keychain / Linux Secret
    Service 同服务名账号），但仅 Windows 实测；同步/主密码/备份加密链路共用 core；R52 接共享 20 键偏好镜像并补
    `rune_settings.json` 损坏隔离 `.corrupt-*` 与原子写。非 Win 凭据未真机验证 → 8。
  - NSH（8，B）：主密码/同步加密/备份恢复/冲突恢复已接；同步凭据/`session_token` 存 `SyncConfigRepo` 字段，
    未接系统凭据库/CEK。
- **F6 平台覆盖**：
  - Tauri（9，B/C）：三平台发布与更新作业齐全，唯一跨三平台交付壳（参考归档）。
  - GPUI（7，B/C）：Windows 本机实测 + CI Unix job 未验 + 三平台脚本接线；mac/Linux 真机未验。
  - Rune（7，B/C）：Windows 本机实测 + 三平台 release 作业/打包脚本；mac/Linux 真机与凭据未验。
  - NSH（7，B/C）：Windows 源码/检查/无头测试/打包/冒烟记录齐全；mac/Linux 打包签名未接线。
- **F7 测试/自动化**：
  - Tauri（9，A/B）：839 vitest + 86 Playwright 冒烟；无同口径性能门禁。
  - GPUI（9，A/B）：`pure_logic` **147** 通过、`ui_behavior` 5、`workflow` 3、`parity-report` 12/12、`gpui-parity`、
    `gpui-gate` 12 项、几何/对齐门禁与 Windows/Unix CI；无 WebDriver 等价到屏 e2e。
  - Rune（8，A/B）：`cargo test --lib` **238×2** 记录；`rune-gate` 20 项（含 present 趋势段）；`rune-probes.yml`
    定时 headless 交互探针；八门禁（parity/入口/跨壳几何含 token/样式审计 **42/42**/无界容器/OSS/版本/rune-gate）
    入 CI perf-gate；无 e2e/视觉回归/DPI CI，`perf_interact`/`present_probe` 真机路径不在 CI 实跑 → 8。
  - NSH（8，A/B）：`test.mjs` 71/71 ×2 入 CI `nsh-shell`、`nsh-parity` 131 + 流程 50+、`ui-entry-parity`、
    `cross-shell-geometry` 9/10、版本/无界/OSS 门禁、`nsh-style-audit` **22/22** 接入 CI perf-gate；
    无视觉/DPI/e2e/性能 CI。

#### 运行时性能

**统一读数表（2026-12-21 第七十四轮；`*` 为验收记录/历史基线）**

| 指标 | Tauri | GPUI | Rune | NSH |
|---|---|---|---|---|
| 20k 启动/首帧 | 1309–2464 ms*（18ab）；50k/100k 冷启动异常待复采 | 首帧 **672 ms**（6 个干净窗口样本中位；652–696） | GPU/Mica 暖启 **86 ms**（R50）；CPU 回退 65/68ms；50k 62–65ms；100k 62ms | 窗口可见 **91 ms**（非可交互首帧）；50k 22；100k 43 |
| 20k 稳态内存 | 359–472 MB WS（进程树）* | **103.5 MB**（12s WS 中位，99.7–115.0） | **125.2/124.9 MB** WS / private 92.9/92.8 MB（GPU/Mica 默认）；CPU 回退 96.4/96.3MB | **123.5–125.8 MB** WS |
| 空闲 CPU | 0.18–0.43 s/5s* | **0.0235 s/5s = 0.47%**（6 跑中位；0–0.094） | **0.0 s/5s** ×2/×3（20k/50k/100k） | 20k 0–0.047 / 50k 0–0.016 / 100k 0 s/5s |
| 滚动/渲染 p95 | 无同口径 p95* | render p95 **0.48 ms**（455–535μs）；100k 0.4ms | update p95 idle 0.06 / tapBoard **7.981** / tapList 6.349 / scroll 4.582 / openTask 5.058 ms；present p50 10.453/p95 26.692/max 59.4（GPU 20k） | 无 p95；列表/表格/回收站 `List` 虚拟化，看板/四象限/日历窗口化 |
| 安装包/体积 | exe 16.3 MB*；无本机签名安装包 | NSIS 13.8 MB；exe **59.8 MiB**（62,718,464 B）；缺 0.1.5 安装器 | NSIS **19.85 MiB**；exe 75.27 MiB（0.1.4 记录；0.1.5 未重打） | 便携 zip **32.76 MB**；exe 54.39 MB；无编译安装器 |
| 大数据 | 50k/100k cold anomaly 待复采* | 50k 312.5 ms/119.2 MB；100k 180 MB/0.4ms* | 50k 62–65ms/157.3–158.9MB；100k 62ms/**193.0MB**；100001 行不截断 | 50k 22ms/155.9MB；100k 43ms/195.3MB；键集分页 200k |

- **P1：Tauri 5、GPUI 8、Rune 9、NSH 9。** GPUI 672ms 落 8 档（≤700；≤550 的 9 档未达，中位较旧 569ms 上浮但门禁阈值 750ms 内）；
  Rune 86ms 满足 9 档（≤550；≤250 的 10 档因非 Win/真实 DPI/读屏边界不落）；NSH 91ms 为窗口可见代理，严格不承认则回落 7（沿用 docs/35 口径）。
- **P2：Tauri 5、GPUI 9、Rune 9、NSH 9。** GPUI 103.5MB、Rune 默认 GPU/Mica 125.2MB、NSH 123.5–125.8MB 均落 9
  （≤130；≤100 的 10 档未达）；Rune CPU 回退 96.4MB 仅作降级路径记录，不改默认口径。
- **P3：Tauri 6、GPUI 10、Rune 8、NSH 6。** GPUI 0.48ms 落 10（≤1ms）；Rune 默认 GPU present，
  tapBoard 7.981/tapList 6.349/scroll 4.582/openTask 5.058ms（≤8 落 8；≤4 的 9 档未达）；
  present p95 26.692ms 入趋势门禁（12/30/60）。Tauri/NSH 无同口径 p95 落 6。
- **P4：Tauri 8、GPUI 10、Rune 10、NSH 10。** GPUI 0.0235s/5s（0.47%）落 10（≤0.05）；
  Rune 0.0×3 落 10；NSH 0–0.047/0–0.016/0 落 10；Tauri 0.18–0.43 落 8（≤0.5）。
- **P5：Tauri 8、GPUI 9、Rune 8、NSH 6。** GPUI 13.8MB 落 9（≤15）；Rune NSIS 19.85MiB 落 8（≤20；≤15 的 9 档未达）；
  Tauri exe 16.3MB 落 8；NSH zip 32.76MB 落 6（≤40）。
- **P6：Tauri 7、GPUI 9、Rune 9、NSH 9。** GPUI 100k 180MB / Rune 100k 193.0MB / NSH 100k 195.3MB 均落 9
  （≤240；≤150 的 10 档未达）；Rune/NSH 均有 200k 键集分页与无截断验证（NSH 显式 `tasksTruncated`）。

#### 官方框架特性与本项目实测交叉印证

- **Tauri 2**（<https://v2.tauri.app/>）：系统 WebView + 插件生态 + NSIS/MSI/DMG/AppImage/签名 updater，
  本项目 F4/F6/F7 印证其跨平台交付/更新链最完整；同时 P1/P2/P4 印证 WebView2 进程树架构成本
  （20k 进程树 359–472MB、idle 0.18–0.43s/5s、启动 1.3–2.5s）。现为参考项目。
- **GPUI 0.3.0 + gpui-kit 1.0.0**（<https://gpui.rs/>）：Zed 的 GPU 原生 UI 框架，无 WebView、单进程；
  本项目 P1/P2/P3/P4/P6 与 U3/U6 印证其性能/交互细节优势；0.3.0 无全局 RTL/任意子树绘制期变换 API（docs/20）。
- **Rune + Rune Kit**（<https://github.com/anomalyco/rune>，R50 pin `c5cfdca44d`，dev）：原生 DX12/
  DirectComposition/Win32 + CpuPainter 回退。R50 实测印证 GPU/Mica 默认下窗口可见 86ms、20k WS 125.2MB、
  idle 0、100k 193MB、交互 update p95 ≤8ms、present p95 26.692ms、主题预设/3s 冷静期/键集分页/NSIS 19.85MiB；
  AMD 驱动 `amdxc64.dll` 高 CPU 问题以 `ORBIT_RUNE_CPU=1` 明确回退（96.4MB/65ms/idle 0）并文档化；
  R52 进一步补共享偏好镜像、CSV/诊断/OSS 与 42 项样式审计。
- **Native Shell 0.10 nightly**（docs/21，nightly `f82061a`）：纯 `nsh`/`nsh/base` 原生组件、TSX + Rust JSON
  路由、零第三方 UI 库/零 webview；0.10 含 Mica/自绘窗口钮/字号缩放/`List` 虚拟化/原生拖拽；本项目 131 共享 core API、
  13 设置分区、71×2 无头用例、22/22 样式审计、首屏键集分页、32.76MB 便携包；无可交互首帧/p95、
  无签名安装更新/UIA/IME/DPI、仅 Windows。

### 4.5 最优适用场景判断

| 场景 | 首选 | 理由与边界 |
|---|---|---|
| 跨平台正式发行、签名自动更新、macOS/Linux 同步交付 | **Tauri（仅参考，不再维护）** | 三平台发布/更新链/插件生态最完整，是发版参考实现；代价是 20k 进程树 359–472MB、启动 1.3–2.5s。活跃壳要接此场景需先补真实签名升级与 mac/Linux 真机。 |
| Windows 单平台日常主壳、20k–100k 大库、低内存、高帧率、高保真交互 | **GPUI** | 20k 首帧 672ms、WS 103.5MB、idle 0.47%、render p95 0.48ms、100k 180MB、功能 P0=0；差在签名升级、mac/Linux、175%/读屏与主题预设，需补 0.1.5 安装器。 |
| Windows 极速启动/极低空闲 CPU/更低磁盘与包体、大库、追新并行壳 | **Rune** | 窗口可见 86ms、20k WS 125.2MB（CPU 回退 96.4MB）、idle 0、100k 193MB、交互 p95 ≤8ms、NSIS 19.85MiB、样式审计 42/42、共享偏好镜像；差在签名升级、非 Win 真机、IME/读屏、真实 175%、字体家族与 2 项上游硬编码；需重打 0.1.5 release。 |
| Windows 内测/小数据原型、纯 `nsh` 0.10 + TSX 薄 Rust 桥快速迭代 | **NSH** | 2.08 万行 TS/TSX、13 设置分区、全主视图、71×2 无头用例入 CI、22/22 样式审计、Mica/窗口钮/List 虚拟化/键集分页、0.1.5 可打包冒烟；缺可交互首帧/p95、签名安装更新、UIA/IME/DPI 真体验证、仅 Windows。 |
| 双壳并行/渐进替换 | **GPUI + Rune**（NSH 第四实验轨） | GPUI 做 Windows 日常高性能主壳，Rune 做极速/低占用/追新并行壳，共用 core/数据目录与共享偏好；NSH 不纳入正式交付矩阵直到 N-P0/N-P1 闭环；Tauri 仅参考归档。 |
| 唯一发行主壳（活跃三壳内） | **GPUI（Windows 日常）**，Rune 备选 | GPUI 总分 88.00 且功能 P0=0；Rune 84.50 功能核心对齐，仍差签名升级/平台/IME 与部分长尾；NSH 78.50 缺签名安装/更新与性能口径。 |
| 「轻量/低内存」单独作为卖点 | **Rune / GPUI / NSH 均有 20k–100k 证据** | Rune 20k 125.2MB（CPU 回退 96.4）/100k 193MB；GPUI 103.5MB/100k 180MB；NSH 123.5MB/100k 195.3MB；NSH 缺 p95/安装器，Rune 默认 GPU/Mica（旧驱动可 CPU 回退）。 |

**两类框架的最优适用场景（框架类别层结论）**：

- **WebView 类（Tauri 2）**：最优场景是「**跨平台正式发行 + 生态/插件齐全 + 签名自动更新 + 团队前端栈复用**」。
  渲染/输入依赖系统 WebView，UI 迭代成本低、平台覆盖最完整；代价是启动、进程树内存与空闲 CPU 架构成本。
  本项目已将其转为只读参考基线。
- **原生渲染类（GPUI / Rune / NSH）**：最优场景是「**Windows 本地优先、大库常驻、低内存、高帧率、沉浸式原生交互**」。
  Windows 单平台内能明显超越 Tauri 运行时表现；跨平台真机、签名升级、无障碍/IME 高 DPI 与生态成熟度是共同短板。
  内部排序：**GPUI（Windows 日常主壳首选）> Rune（极速/低占用并行主壳，总分略超 Tauri 参考）> NSH（追赶中）**。

### 4.6 未验证 / 不可比项（不宣称完成）

- **Tauri（参考归档）**：50k/100k 启动 9.9–16.6s 冷异常待干净复采；无同口径 render p95；无本机签名安装包读数；
  无 Tauri 侧 UIA/IME 实测探针；已转参考项目，T-P1/T-P2 归档不执行。
- **GPUI**：175% 全场景、NVDA/VoiceOver/Orca、mac/Linux 真机安装/IME/托盘、真实签名跨版本升级、
  `gpui-shell-unix` CI 未验；本轮只复采 20k，50k/100k/hidden/wake/installer 沿用旧基线；缺 v0.1.5 安装器。
- **Rune**：真实签名跨版本升级未跑；本机无 0.1.5 release/安装器；非 Windows 真机/keyring/IME/托盘未验；
  读屏/NVDA、真实 175% DPI 矩阵未闭环；`>100k` 硬上限 200k；2 项 rune-kit 硬编码（输入框 boxed 面、菜单
  icon16/gap10）；无字体家族 UI；无独立视觉回归；`perf_interact`/`present_probe` 真机路径未在 CI 实跑
  （定时 headless 交互探针已接）；RTX/AMD 旧驱动 `ORBIT_RUNE_CPU=1` 回退路径保留；系统文本缩放 200%+ 与字号组合未真机矩阵。
- **NSH**：`bootMs` 为窗口句柄可见而非可交互首帧；无 render/scroll p95；看板/日历/四象限未虚拟化；
  仅便携 zip、`.iss` 未编译、`NSH_UPDATER_SECRET` 未配置；真实系统注册/UIA/IME/150%/175% DPI 未真机验证；
  mac/Linux 打包/签名未接线；`perf-probe` 未入 CI。
- **CI/自动化**：CI/Release 触发块已恢复（`eb0e12d`）；`nsh-shell` 含 `test.mjs`；GPUI/Rune/NSH 真机探针依赖 Windows
  交互桌面，不进 CI 实跑；Rune 新增 `rune-probes.yml` 定时跑 headless 交互探针；`release-artifacts-audit` 本地可跑，
  当前 `missing=2` 非拦停。
- **范围外**：Flutter 移动端、`apps/mobile-cmp` 的并发 WIP 不在本次评估内。

### 4.7 评分结果算术核验

- 权重和：`6+5+4+4+6+5 + 9+6+6+6+5+4+4 + 6+6+5+5+3+5 = 100`。
- 维度折算：
  - Tauri：`26.60 + 38.70 + 18.90 = 84.20`
  - GPUI：`26.60 + 34.00 + 27.40 = 88.00`
  - Rune：`24.70 + 33.10 + 26.70 = 84.50`
  - NSH：`22.10 + 31.30 + 25.10 = 78.50`
- 关键单项验算：
  - GPUI P4：`10 × 5% × 10 = 5.00`（原 9 分 4.50，+0.50）。
  - NSH P6：`9 × 5% × 10 = 4.50`（原 8 分 4.00，+0.50）。
- 排序：`GPUI 88.00 > Rune 84.50 > Tauri 84.20 > NSH 78.50`。

## 五、修改优化计划表

> 优先级：**P0** = 阻塞正式发行/数据安全/发布的问题；**P1** = 主路径深度、性能证据、平台验证与关键闭环；
> **P2** = 打磨与自动化。工作量：S ≤0.5 天、M 1–2 天、L ≥3 天。带「边界」的项依赖外部宿主/密钥/证书，不伪造闭环。

| 编号 | 优先级 | 壳 | 当前缺口 / 本轮证据 | 修改优化动作 | 验收指标 | 工作量 | 类别 |
|---|---|---|---|---|---|---|---|
| X-P0-1 | P0 | 发布链/三壳 | `release-artifacts-audit`：`version=0.1.5 stale=0 missing=2`；GPUI 缺 v0.1.5 安装器；Rune 无 0.1.5 release/安装器 | 重打 Rune 0.1.5 release + NSIS（`build-installer.ps1`）；重打 GPUI 0.1.5 NSIS（需 `makensis`）；把 `release-artifacts-audit --require` 纳入发版前置门禁并回写大小/sha256 | `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=0`；三壳产物版本/哈希一致；发布文档更新 | M/L | 可执行（本机工具/CI） |
| N-P0-1 | P0 | NSH | `.iss` 未编译；`NSH_UPDATER_SECRET` 未配置，`updaterSecretConfigured=false`；应用内更新不可用 | 配置签名密钥、编译 Inno Setup 6 安装器、生成签名 `latest-nsh.json` 并实跑安装/升级 | 签名安装器可安装；`latest-nsh` 验签通过；应用内更新成功 | L | 宿主边界（缺外部密钥/工具） |
| G-P1-1 | P1 | GPUI | 真实签名跨版本升级未跑；`gpui-shell-unix` CI 未实跑；mac/Linux 真机与 NVDA/VoiceOver/Orca 未验；UIA 探针需真机复核 | 跑签名 vN-1→vN 升级；修绿 Unix CI；补 175% 亮暗场景与读屏验收；在本机交互桌面实跑扩后 UIA 探针（含 Button/Edit/「新建」） | 签名升级成功；Unix CI 绿；UIA/IME 真机通过；175% 几何/截图通过 | L | 可执行 + 宿主边界 |
| G-P1-2 | P1 | GPUI | 本轮仅复采 20k；50k/100k/hidden/wake/installer 沿用旧基线；缺 v0.1.5 安装器 | 用 0.1.5 产物复采 50k/100k/hidden/wake 并生成安装器，`gpui-gate --record-probe` 回写；补齐 `baselines.json#gpui` 来源记录 | 基线 measuredAt 与 0.1.5 release 一致；`gpui-gate --gate` 12 项全过；`targetGaps` 为空 | S/M | 可执行 |
| G-P2-1 | P2 | GPUI | U4 仍 8：无 Tauri 的 5 套主题预设；无独立视觉回归基线 | 对齐 5 套主题预设（黑曜石/深海/暮光/翡翠夜/日光）与自定义主题互斥；补 Apple 风格截图/几何基线 | 5 预设切换/持久化用例；U4 可争 9；截图目检通过 | S/M | 可执行 |
| R-P1-1 | P1 | Rune | 上游 Rune Kit 两项硬编码：输入框 boxed 面/focus 形状、菜单行 icon16/gap10；无字体家族 UI 控件（仅共享键表） | 向上游提 API/fork patch 消除硬编码；补 `font_family` 设置行与跨壳映射；样式审计扩门禁 | 两项硬编码移除；`RUNE_STYLE_AUDIT_OK` 再扩仍全绿；字体家族往返用例 | M | 上游边界 + 可执行 |
| R-P1-2 | P1 | Rune | 真实签名升级、非 Win 真机/keyring/IME/托盘、NVDA/读屏、真实 175% DPI 矩阵未验；真机 `perf_interact`/`present_probe` 未入 CI；无像素基线 | 在签名/真机环境执行升级与三平台验收；`rune-probes.yml` 扩真机/headless 覆盖；建立最小像素/树回归基线；补 175% 与读屏实机验收 | 签名升级成功；三平台/读屏/175% 有记录；CI 或定时探针稳定；基线可复跑 | L | 宿主边界 + 可执行 |
| R-P2-1 | P2 | Rune | R52 共享偏好/CSV/诊断/OSS/确认已补，但下一批详情/表格长尾仍可打磨（云端孤儿附件逐项勾选、表格方向/折叠完整持久化回归、跨字号全控件矩阵） | 按 R52 审计 P2/P3 候选逐项补齐；扩大字号档几何用例到设置/弹层全量 | 新增用例全绿；零 Escape 全表面；`rune-style-audit` 继续扩项 | M | 可执行 |
| N-P1-1 | P1 | NSH | 无可交互首帧；无滚动/render p95；看板/日历/四象限仍窗口化 | 新增可交互首帧（首屏可操作）与滚动/交互 p95 探针；为看板/日历/四象限接 `List`/窗口化 | 20k/50k/100k 首帧+p95 读数落基线；`perf-probe` 可复跑；视图无整列表渲染 | L | 可执行 |
| N-P1-2 | P1 | NSH | 真实系统注册/热键/托盘/自启未验；无 UIA/IME/150%/175% 真机；zip 32.76MB 包体偏大 | 真机验收系统集成与 UIA/IME/DPI；裁剪包体（目标 zip ≤30MB 争 P5 7，≤20MB 争 8）；Inno Setup 安装器（与 N-P0-1 合并执行） | 真机注册记录；UIA/IME/DPI 通过；zip 达标；安装器可安装 | L | 可执行 + 宿主边界 |
| N-P2-1 | P2 | NSH | 缺弹层/页面动效续播与焦点归还探针；`perf-probe` 未入 CI | 补像素/快照回归与动效/焦点探针；`perf-probe` 接入 CI 或定时 Windows runner | 探针稳定；CI/定时任务绿；回归可追溯 | S/M | 可执行 |
| X-P1-1 | P1 | 跨壳 | 无像素截图基线；GPUI/Rune/NSH 性能门禁未全部进 CI；产物新鲜度仅本地 | 建最小跨壳像素/树回归基线（1280×832 + 900×600 + 字号档）；Windows runner 上跑 `gpui-gate`/`rune-gate`/`nsh-style-audit`/`release-artifacts-audit` | 基线可复跑；CI/定时门禁覆盖三壳；产物缺失去拦停 | M | 可执行 |
| T-ARCHIVE | — | Tauri | 只读参考项目，不再维护 | 保留参考基线与 `ui-entry-parity`/`gpui-parity` 基准；T-P1/T-P2 归档不执行 | 无新功能/修复；文档保持历史口径 | — | 已归档 |

> 执行顺序建议：**X-P0-1 → N-P0-1（并行推进外部密钥/工具）→ G-P1-1/G-P1-2 → R-P1-1/R-P1-2 → N-P1-1/N-P1-2 → G-P2-1/R-P2-1/N-P2-1 → X-P1-1**。
> 每项完成后需回填对应 docs/19、docs/21、docs/36 或后续文档与 CHANGELOG，并复跑对应门禁；宿主边界项只登记不伪造。

## 六、证据索引与复跑命令

| 证据 | 命令/位置 | 本轮结果（2026-12-21 第七十四轮） |
|---|---|---|
| GPUI 命令差集/门禁 | `node perf-metrics/gpui-parity.mjs`；`node perf-metrics/gpui-gate.mjs --gate` | 共享 131 / Tauri 独有 30 / GPUI 独有 13；`GPUI_GATE_OK（12 项）`，20k 672ms/103.5MB/idle 0.47%/p95 0.48ms，`targetGaps` 清空 |
| Rune 命令差集/门禁 | `node perf-metrics/rune-parity.mjs`；`node perf-metrics/rune-gate.mjs --gate` | 共享 125 / Tauri 独有 36 / Rune 独有 12；流程 20 项 ok；`RUNE_GATE_OK（20 项）` |
| NSH 命令差集/门禁 | `node perf-metrics/nsh-parity.mjs`；`node perf-metrics/nsh-style-audit.mjs` | 共享 131 / Tauri 独有 30 / NSH 独有 9；流程 50+ 项 ok；`NSH_STYLE_AUDIT_OK（22/22）` |
| 入口/几何 | `node perf-metrics/ui-entry-parity.mjs`；`node perf-metrics/cross-shell-geometry.mjs` | `UI_ENTRY_PARITY_OK`（13/5/20）；`CROSS_SHELL_GEOMETRY_OK`（10 几何 + 窗口基线 + 圆角 4 + 字阶 4 + 色板 6；NSH 9/10） |
| Rune 样式/单测 | `node perf-metrics/rune-style-audit.mjs`；`apps/desktop-rune` `cargo test --lib` | `RUNE_STYLE_AUDIT_OK（42/42）`；单测沿用 **238×2** 记录（本轮本机受 `zstd-sys lib.exe 1104` 阻塞未重跑） |
| GPUI 测试/几何 | `apps/desktop-gpui` `cargo test --test pure_logic`；`check-geometry.mjs`（release） | `pure_logic` **147 passed**；`[geometry] OK window=1280x832 ...`；`PARITY_REPORT_OK（12/12）` |
| NSH 测试/产物 | `node apps/desktop-nsh/scripts/test.mjs`；`node apps/desktop-nsh/scripts/package-windows.mjs --verify`；`smoke-packaged.mjs` | 71/71 ×2 记录；`NSH_PACKAGE_OK version=0.1.5 build=11 exe=54386176 zip=32760506`；`ORBIT_NSH_SMOKE_OK version=0.1.5 booted=true` |
| 产物新鲜度 | `node perf-metrics/release-artifacts-audit.mjs` | `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=2`（GPUI 缺安装器、Rune 无 release） |
| 无界/OSS/版本 | `node perf-metrics/audit-unbounded.mjs --gate`；`node perf-metrics/oss-parity.mjs --gate`；`node scripts/bump-version.mjs --check` | 0 命中；清单 129/依赖 130 一致；`VERSION_SYNC_OK 0.1.5` |
| 基线文件 | `perf-metrics/baselines.json` | `gpui` measuredAt 2026-12-21（20k 672ms/103.5MB/0.47%/0.48ms/exe 59.8MiB）；`rune` measuredAt 2026-12-20（R50 读数） |
| 历史证据 | `docs/35`、`docs/36`、`docs/19 §62–§65`、`docs/21 §23–§25`、`docs/09 §8.8`、`docs/29` | R50/R51/R52/G52/N52 读数、提交链与边界登记 |

> 更新规则：任何数字变化必须同时写「日期 + 数据集 + 脚本 + 基线文件」；只改表格数字不写来源视为无效修改。
> 本报告是 2026-12-21 第七十四轮基线；`docs/22`/`docs/30`–`docs/36` 保留历史原样。
