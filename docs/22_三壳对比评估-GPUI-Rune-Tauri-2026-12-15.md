# 22 GPUI / Rune / Tauri 三壳系统性对比评估（2026-12-15）

> 范围：本仓桌面三壳 `apps/desktop-tauri`（Tauri 2 + React 19）、`apps/desktop-gpui`（GPUI + gpui-kit）、
> `apps/desktop-rune`（Rune + Rune Kit）。移动端 Flutter 不在本次评分内。
>
> 口径：**信息架构与功能面以本仓 Tauri 桌面版为准；GPUI 的共享组件几何/材质/动效以本地 Argus
> 为 1:1 基准；Rune 以 GPUI 为 1:1 基准**。三者共用 `crates/orbit-core`、同一 SQLCipher 数据目录与
> 同一套同步/备份协议，因此「业务正确性」不是三壳差异的主要来源，差异集中在**壳层表达、系统集成、
> 交付链与运行时成本**。
>
> 证据等级：**A** = 本机同口径实测/可复跑脚本；**B** = 仓库审计文档/门禁输出（有命令或截图）；
> **C** = 官方文档/架构能力推断，本机没有同口径读数。表中分数按 2026-12-15 仓库状态计算，
> 不把「计划已写」当成「已经实现」。

## 0. 结论速览

| 维度 | Tauri | GPUI | Rune | 判定 |
|---|---:|---:|---:|---|
| UI 表现力（6 项均分） | **9.00** | **8.83** | **7.92** | GPUI 基本全面对齐、局部超越；Rune 主体对齐、未全面 |
| 功能覆盖（7 项均分） | **9.57** | **8.50** | **8.21** | GPUI 待办功能面已对齐，发行闭环未完成；Rune 核心业务对齐、长尾仍有差距 |
| 运行时性能（6 项均分） | **6.58** | **9.25** | **8.75** | GPUI / Rune 均全面超越 Tauri；GPUI 胜在大库与内存，Rune 胜在首帧与滚动 |
| 参考加权总分（UI 30% / 功能 40% / 性能 30%） | **8.50** | **8.82** | **8.29** | 总分只作参考；是否可替代要看对应维度的硬边界 |

一句话结论：

- **Tauri**：跨平台发行主壳与「功能/更新链参考实现」，成熟度最高，但 WebView2 的启动、内存与空闲 CPU 成本是架构性的。
- **GPUI**：Windows 单平台上**功能面基本全面对齐 Tauri**，UI 与交互局部超越，运行时有数量级优势；尚未闭环的是签名更新、macOS/Linux 真机与跨平台读屏/IME，不是待办业务本身。
- **Rune**：核心待办业务、13 个设置分区、5 条顶层路由已对齐，性能同样全面超越 Tauri；但设置页信息密度、输入框/开关/菜单等原语、>50k 分页、非 Windows 凭据库仍是明确长尾，当前更适合作为**技术预览/高性能并行壳**，不宜作为唯一发行壳。

## 1. 量化评分标准

### 1.1 统一分值锚（所有细分项共用）

| 分数 | 统一判定规则 |
|---:|---|
| 10 | 本机同口径实测**达到或优于参考基线一个档位**，且无已知功能/平台/交付缺口；有 A 级证据 |
| 9 | 主路径**全面对齐**，仅剩 1 项已登记的 P2 或宿主边界；有 A/B 级证据 |
| 8 | 主路径对齐，存在 2–3 项 P2，或 1 项 P1 但已有明确绕行；有 A/B 级证据 |
| 7 | 主路径可用，但存在 1 项关键缺口（如缺少签名更新、缺少 50k 以上数据能力）或关键指标缺失 |
| 6 | 只覆盖部分主路径，关键场景需要回退到其他壳 |
| 5 | 功能基线可用，但差距明显，不能作为主壳 |
| 4 | 大量主路径缺失，仅能演示 |
| 3 | 原型级，核心链路未闭环 |
| 2 | 零星能力 |
| 1 | 未实现/不可用 |

> 为避免「感觉差不多」：每个细分项在 §1.2 再给**可数的判定锚点**（几何项数、命令差集、P0/P1 数、
> 毫秒/ MB 阈值等）。评分只按锚点落档，不按主观印象加减。

### 1.2 分项判定锚

#### UI 表现力（6 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| U1 | 几何/像素一致性 | 9 项几何 + 64 场景 + 亮暗 + 175% + 跨壳 | 9 项几何 + 64 场景 + 150%，无 175% | 8 项几何 + 1280×832 主场景 | 主几何对齐但有可见布局残差 | 仅大块布局对齐 | 仅窗口尺寸对齐 | 未对齐 |
| U2 | 原语/组件完整度 | 所有页面只用共享原语，无一次性样式 | ≥95% 页面走原语，1–2 项 P2 | ≥90%，3–5 项 P2 | ≥80%，存在关键控件手搓 | 60–80% | <60% | 无原语层 |
| U3 | 动效/交互反馈 | 所有弹层/菜单/页面有入退场 + 减少动效 + 键盘 | 1–2 项 P2 | 3–5 项 P2 | 关键弹层/菜单缺动效 | 仅基础 hover/press | 无统一动效 | 无 |
| U4 | 主题/DPI/字体 | 亮暗 + 自定义主题 + 字体三轴 + 175% 验证 | 亮暗 + 自定义 + 字体三轴，无 175% | 亮暗 + 字体档位 | 仅亮暗 | 仅跟随系统 | 单主题 | 无 |
| U5 | 复杂视图表现力 | Tauri 全部视图（含 logbook/timeline/triage/weekly review/plan day）+ 交互 | 全部主视图 + 1 项长尾 | 全部主视图，2 项长尾 | 缺 1 个主视图 | 缺 2–3 个 | 仅列表/看板 | 仅列表 |
| U6 | 文本/IME/无障碍 | 三平台 IME + 三平台读屏 | Windows UIA + IME | 仅 UIA 探针 | 仅键盘可达 | 基础输入 | 输入可用但无验证 | 不可用 |

#### 功能覆盖（7 项）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| F1 | 业务命令覆盖 | Tauri 独有 0 项 | 仅白名单形态差异，P0=0 | 1–3 项 P1 | ≥4 项 P1 | 半数主路径 | 仅 CRUD | 只读 |
| F2 | 页面/入口覆盖 | 5 路由 + 13 设置分区 + 全部弹层 | 同左，深度差 1 项 | 缺 1 个入口/分区 | 缺 2 个 | 缺 3 个 | 仅主列表 | 仅单页 |
| F3 | 系统集成 | 托盘/通知/热键/单实例/自启/文件对话框，三平台 | 全部 Windows 验证 | 1 项缺失或部分 | 2 项缺失 | 仅托盘 | 仅通知 | 无 |
| F4 | 发布/更新/安装 | 三平台签名 + 真实跨版本升级 | 三平台接线 + Windows 真实 | Windows 真实，mac/Linux 接线 | 仅 Windows | 仅脚本 | 仅构建 | 无安装包 |
| F5 | 数据安全/配置 | 加密配置 + 三平台凭据库 | Windows CEK/凭据库 | Windows only，mac/Linux 降级 | 仅有 core 加密 | 部分配置明文 | 仅主密码 | 无 |
| F6 | 平台覆盖 | 三平台真机验收 | 三平台 CI 绿 | Win 验证 + 三平台接线 | 仅 Windows | 仅 Windows 构建 | 单平台实验 | 无 |
| F7 | 测试/自动化 | 单测 + e2e + 视觉 + 性能门禁 | 单测 + e2e + 性能 | 单测 + 无头交互 + 性能 | 单测 + 部分门禁 | 仅单测 | 仅手工 | 无 |

#### 运行时性能（6 项，数值为阈值锚）

| 编号 | 细分项 | 10 | 9 | 8 | 7 | 6 | 5 | 4 |
|---|---|---|---|---|---|---|---|---|
| P1 | 20k 启动/首帧 | ≤150ms | ≤350ms | ≤700ms | ≤1200ms | ≤1800ms | ≤2500ms | >2500ms |
| P2 | 20k 稳态内存（进程树/壳进程） | ≤100MB | ≤130MB | ≤180MB | ≤260MB | ≤390MB | ≤500MB | >500MB |
| P3 | 滚动/渲染 p95 | ≤0.5ms | ≤1ms | ≤2ms | ≤4ms | ≤8ms | ≤16.7ms | >16.7ms |
| P4 | 空闲 CPU | ≤0.05s/5s | ≤0.2s/5s | ≤0.5s/5s | ≤1.5s/5s | ≤3s/5s | ≤5s/5s | >5s/5s |
| P5 | 安装包体积 | ≤10MB | ≤15MB | ≤20MB | ≤30MB | ≤50MB | ≤80MB | >80MB |
| P6 | 大数据扩展 | 100k 验证 + ≤150MB + 无截断 | 100k 验证但 >150MB | 50k 验证 ≤400ms | 50k 可用但 >50k 截断 | 仅 20k | 仅 10k | <10k |

## 2. 逐项评分总表

> 维度内等权；Tauri 的「参考分」不是满分 10，而是按同一锚点对其真实表现评分。
> 证据等级见 §0；P5 的 Tauri 分为 C 级（本机无安装包读数，按 Tauri 复用系统 WebView2 的官方架构判定）。

| # | 维度 | 细分项 | Tauri | GPUI | Rune | 证据 | 关键依据（详见 §3） |
|---|---|---|---:|---:|---:|---|---|
| U1 | UI | 几何/像素一致性 | 9.5 | 9.0 | 8.0 | B | GPUI 10 项几何门禁 + 64 场景；Rune 8 项跨壳几何，但设置卡/输入框仍有残差 |
| U2 | UI | 原语/组件完整度 | 9.0 | 8.5 | 7.5 | B | Tauri shadcn/Radix 276 文件；GPUI 34 轮原语收口；Rune 仍有输入框/开关/菜单图标 P2 |
| U3 | UI | 动效/交互反馈 | 8.5 | 9.0 | 7.5 | A/B | GPUI 弹层 167ms 双向、页面首帧重锚、焦点安全；Rune 开关非等比/图标动效面窄 |
| U4 | UI | 主题/DPI/字体 | 9.0 | 8.5 | 8.0 | B/C | 三壳均亮暗 + 字体档位；GPUI 150% 64 场景；175% 三壳均未形成矩阵 |
| U5 | UI | 复杂视图表现力 | 9.5 | 9.5 | 9.0 | A/B | 三壳均有列表/表格/看板/四档日历/四象限/统计/时间轴/周回顾；Rune 设置深度与长尾页较弱 |
| U6 | UI | 文本/IME/无障碍 | 8.5 | 8.5 | 7.5 | A/B/C | GPUI Windows UIA 20 复选框 + IME「你好」；Rune UIA 探针有，IME 半自动不稳定；Tauri 依赖 WebView2 |
| F1 | 功能 | 业务命令覆盖 | 10.0 | 9.5 | 9.0 | A | Tauri 186 命令/32 模块；GPUI 131 项、Tauri 独有 30 全白名单；Rune 122 项、39+11 白名单 |
| F2 | 功能 | 页面/入口覆盖 | 9.5 | 9.5 | 9.0 | A | `ui-entry-parity`：Tauri 13 设置类/5 顶层路由 → GPUI/Rune 13/5/20 共享键全 OK |
| F3 | 功能 | 系统集成 | 9.5 | 9.0 | 8.5 | B | Tauri 插件全；GPUI 托盘/通知/热键/单实例/自启；Rune 托盘/热键/通知/单实例/文件对话框，非 Win 凭据库缺口 |
| F4 | 功能 | 发布/更新/安装 | 9.5 | 7.5 | 8.0 | B/C | Tauri 签名更新链已成立；GPUI/Rune 均已接线但真实签名升级未跑；GPUI CI unix 未绿 |
| F5 | 功能 | 数据安全/配置 | 9.5 | 9.0 | 8.0 | B | 三壳共用 core 加密；Rune 的 keyring 仅 `windows-native`，mac/Linux 明文降级 |
| F6 | 功能 | 平台覆盖 | 9.5 | 7.0 | 7.0 | B/C | Tauri 三平台发版；GPUI/Rune Win 实测，mac/Linux 真机未验 |
| F7 | 功能 | 测试/自动化 | 9.5 | 8.0 | 8.0 | A | Tauri 839 vitest + 86 Playwright；GPUI 128 pure_logic + 5 ui_behavior；Rune 130 lib + 交互探针；后两者无 e2e |
| P1 | 性能 | 20k 启动/首帧 | 5.0 | 9.0 | 9.5 | A | Tauri 1309–2464ms；GPUI 310–335ms；Rune 首帧 135–158ms（口径见 §3.3） |
| P2 | 性能 | 20k 稳态内存 | 4.5 | 9.0 | 9.0 | A | Tauri 465.5–472.5MB；GPUI 120.4MB；Rune 124.8–125.2MB |
| P3 | 性能 | 滚动/渲染 p95 | 6.5 | 10.0 | 9.5 | A | GPUI render p95 0.49–0.51ms；Rune 滚动 p95 0.126–0.357ms；Tauri 无同口径 p95 |
| P4 | 性能 | 空闲 CPU | 7.5 | 9.5 | 9.0 | A | Tauri 0.18–0.26s/5s；GPUI 0.016–0.047；Rune 0–0.188（有外部负载离群） |
| P5 | 性能 | 安装包体积 | 9.0 | 8.5 | 8.0 | A/C | GPUI 13.6–14.3MB；Rune 19.2MB；Tauri 本机无读数，按系统 WebView 架构给 9.0 |
| P6 | 性能 | 大数据扩展 | 7.0 | 9.5 | 7.5 | A/B | GPUI 100k 已验证 155MB；Rune 50k 已验证，>50k 截断；Tauri 仅 20k A/B、无 100k 同口径 |

## 3. 逐项判定依据

### 3.1 UI 表现力

**U1 几何/像素一致性**

- **Tauri（9.5，B）**：它是本仓信息架构与像素规格的参考源（`docs/04`）；1280×832、标题栏 48、
  动作行 32、状态栏 31、侧栏 184、详情 348、行高 30 等是设计输入。扣分点不是「不如参考」，
  而是 WebView 的字体度量/滚动条/系统缩放与 React 布局仍可能出现 1–3px 级差异，且本机没有
  175% DPI 专项矩阵。
- **GPUI（9.0，B/A）**：`docs/18ai §5` 几何门禁连续两遍输出
  `1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34`，64/64 场景截图（2264×1468，150% DPI）；
  `docs/18ac §5` 有 63 场景与几何门禁。扣分点是 175% DPI、暗色全场景与少数 P2（下拉卡高/子菜单侧别/弹层滚动条已在 18ai 修）。
- **Rune（8.0，B）**：`cross-shell-geometry.mjs` 输出 `CROSS_SHELL_GEOMETRY_OK（8 项 × GPUI/Rune）`：
  标题栏 48、动作行 32、状态栏 31、侧栏 184、详情 348、行 30、分组头 30、表头 34 与 GPUI 同值；
  但 `docs/19 §31.4` 明确登记设置页 68px 单项卡、输入框 boxed 面、开关 17×14 按压、菜单 16/gap 10
  仍未精确对齐；截图集以 1280×832 为主，没有 150%/175% 全场景矩阵。

**U2 原语/组件完整度**

- **Tauri（9.0，B）**：`apps/desktop-tauri/src` 约 276 个 TS/TSX 文件、5.28 万行，shadcn/Radix 原语齐全；
  扣分点是 Web 侧仍有少量页面级样式与业务组件耦合，原语边界不如两个 Rust 壳「强制」。
- **GPUI（8.5，B）**：`apps/desktop-gpui/src` 87 个 Rust 文件、6.58 万行；`ui/` 原语层 + gpui-kit，
  18ai 的 A34 批次继续修确认弹层 Enter 焦点、下拉卡高、子菜单侧别、弹层滚动条；仍有 P2 登记
  （如表格列对话框 Tauri 亦无，不算缺口）。
- **Rune（7.5，B）**：`rune-kit` 承载大部分组件，自有 `ui/widgets.rs` 723 行；但输入框、开关、菜单
  行内 padding/gap 受库内硬编码限制，精确对齐需要 vendor patch（`docs/19 §31.4`），这是原语层
  的真实差距，不是「不想做」。

**U3 动效/交互反馈**

- **Tauri（8.5，B）**：CSS transition + Radix 弹层，13 个设置分区与 5 条路由都有统一交互；扣分点
  是 Web 动画在低端机/大列表下更容易被主线程长任务打断，且没有系统级「减少动效」的统一门禁。
- **GPUI（9.0，A/B）**：18ai 修「确认弹层 Enter 焦点归属」（Tab 到取消按 Enter 不执行危险操作）、
  「页面入场首帧重锚」（layout-only 帧不吞快段）、「时间轴块对比度」；18ag/18ah 已有共享遮罩
  167ms 双向、对话框出入场续播、选择浮层焦点留在触发钮；`pure_logic` 128 条 + `ui_behavior` 5 条。
- **Rune（7.5，B）**：页面入场 250ms、侧栏指示条、弹层 modal_trap、轻提示栈已接；但开关非等比
  按压、图标动效只覆盖标题栏工具栏、设置页条件块折叠动效未做（`docs/19 §31.4`）。

**U4 主题/DPI/字体**

- **Tauri（9.0，B/C）**：`theme_mode`、自定义色板、字体家族/字号/字重、20 个共享偏好键
  （`ui-entry-parity` 校验 GPUI/Rune 同集）；DPI 主要由 WebView2/OS 处理，项目未做 175% 专项。
- **GPUI（8.5，B）**：双壳偏好镜像 20 键、主题含自定义主题、字体档位、深色 Mica 开关；18ai 截图
  为 150% DPI；175% 未验。`docs/18ac §7.5` 有「Tauri 首次导出不导入、GPUI 空主题不导出」的迁移边界。
- **Rune（8.0，B）**：13 个设置分区、主题/字号/状态栏字号自适应；但非 Windows 的 CEK/凭据库
  降级与 175% 未验，属于平台/视觉交叉项。

**U5 复杂视图表现力**

- **Tauri（9.5，B）**：`apps/desktop-tauri/src/features/todo/desktop` 有列表、表格、看板、日历、四象限、
  统计、时间轴、回顾中心、Logbook、年度概览、分诊、周回顾、规划今天、标签管理、保存筛选器、
  命令面板、Markdown 等 28 个视图/面板文件，是功能面最全的参考。
- **GPUI（9.5，B）**：`apps/desktop-gpui/src/views` 20 个视图文件，覆盖列表/表格/看板/日历/矩阵/
  统计/详情/新建/搜索/命令面板/分诊/周回顾/规划今天/标签管理/保存筛选器/重复规则/Markdown/
  回收站/设置；18ai 还修了时间轴块文字对比度与批量操作。与 Tauri 的差距主要在长尾交互深度，
  不是视图缺失。
- **Rune（9.0，B）**：14 个视图文件，日历含月/周/时间轴/议程/年五档，周回顾、看板五维分组、
  表格列宽/显隐、矩阵格内虚拟化、统计热力图均已接；设置页的搜索/深链定位/字段级错误/
  条件块折叠仍缺（`§31.4`），所以不给 9.5。

**U6 文本/IME/无障碍**

- **Tauri（8.5，C）**：WebView2/Chromium 自带 IME 与可访问性树，官方文档保证 Web 内容走系统
  输入法与读屏；扣分点是我仓没有 Tauri 侧的 UIA/IME 探针，不能把「平台能力」当成「本项目已验证」。
- **GPUI（8.5，A/B）**：18ab §6 实测 Windows UIA 读到 20 个复选框（10 Off / 10 On，名称正确），
  IME 组合输入 `nihao` + 空格提交为「你好」；NVDA/VoiceOver/Orca 未装、mac/Linux 未验。
- **Rune（7.5，B）**：Rune 有 AccessKit 依赖与 UIA 探针（复选框 57–61 个、TogglePattern Off→removed、
  库内 `done=1`），但脚本化 IME 在非交互宿主下不稳定，且没有读屏软件实机验收。

### 3.2 功能覆盖

**F1 业务命令覆盖**

- **Tauri（10.0，A）**：`invoke_handler` 186 条命令、32 个模块（`docs/18ac §2.3`），是命令面的
  唯一参考；所有业务最终落到 `orbit-core`。
- **GPUI（9.5，A）**：`node perf-metrics/gpui-parity.mjs` 当前输出「两侧共 131 项；Tauri 独有 30
  （白名单 30）；GPUI 独有 13（白名单 13）；`GPUI_PARITY_OK`」。30 项白名单均为「Tauri 前端分页/
  序列化/聚合形态」差异，不是缺失业务；`docs/18ac §2.3` 记 P0=0。
- **Rune（9.0，A）**：`node perf-metrics/rune-parity.mjs` 当前输出「两侧共 122 项；Tauri 独有 39
  （白名单 39）；Rune 独有 11（白名单 11）；`RUNE_PARITY_OK`」。R20 审计的 5 项「白名单掩盖」
  （加密配置存储、启动轻维护、隐藏+托盘幽灵进程、OSS 清单、备份偏好校验）已在 `docs/19 §31.3`
  关闭；剩余是 P2 形态差异与少数长尾 UI。

**F2 页面/入口覆盖**

- **Tauri（9.5，A）**：13 个设置分类、5 条顶层路由、全部桌面面板；这是 `ui-entry-parity` 的基准。
- **GPUI（9.5，A）**：`UI_ENTRY_PARITY_OK（设置 13 类 → GPUI 13 分区；顶层路由 5 项；共享偏好键 20）`。
- **Rune（9.0，A）**：同一脚本输出 Rune 13 分区 + 5 路由；但 Rune 设置页的**搜索、深链定位高亮、
  字段级错误、条件块折叠**未做，入口在、深度不足。

**F3 系统集成**

- **Tauri（9.5，B）**：`tauri-plugin-tray/notification/global-shortcut/single-instance/autostart/window-state`
  + 自写 `tray.rs`/`mica_cmd.rs`/AUMID/通知调度器；Windows 主路径完整。
- **GPUI（9.0，B）**：`tray-icon 0.19` + `notify-rust 4.18` + `global-hotkey 0.8` + 单实例/自启/
  托盘/关闭到托盘；18ac 有 NSIS 运行中进程检测；mac/Linux 托盘/前台归属未真机。
- **Rune（8.5，B）**：托盘（显示/退出）、`global_shortcut("Alt+Shift+O")`、`notify-rust`、单实例、
  Rune 原生文件对话框；非 Windows CEK 仅 `windows-native`，mac/Linux 凭据库降级（`§31.4`）。

**F4 发布/更新/安装**

- **Tauri（9.5，B）**：`latest.json` 单点合成、三平台六键、NSIS/MSI/DMG/AppImage/deb、签名更新；
  这是本仓发版链的参考（`docs/08`）。
- **GPUI（7.5，B/C）**：NSIS 13.6–14.3MB、`latest-gpui.json`、三平台 release job、`updater::check_available`；
  但真实签名 Release vN-1→vN 未跑（无私钥/无已发布清单），`gpui-shell-unix` CI 仍红（18ab §0/§8）。
- **Rune（8.0，B/C）**：NSIS 19.2MB、`latest-rune.json`、三平台释放 job、`updater.rs` 315 行；
  真实签名升级同样未跑；R20 已把 release 拓扑改为 `needs: [audit, ci, desktop]`，流程比 GPUI 更完整一档。

**F5 数据安全/配置**

- **Tauri（9.5，B）**：与 core 共用 SQLCipher、PBKDF2 600k、AES-256-GCM、`EncryptedConfigStorage`
  与系统凭据库；这是安全基线。
- **GPUI（9.0，B）**：共用 core 加密、数据目录、主密码与同步密钥；双壳偏好镜像有 `updated_at`
  防倒流、损坏 `.corrupt-*` 隔离、原子写（`docs/18ac §7.5`）。
- **Rune（8.0，B）**：R20 补了 `ensure_global_config_storage`（钥匙串 CEK）与启动 15s 轻维护；
  但 `keyring` 只开 `windows-native`，mac/Linux 暂明文降级，这是安全边界，不是性能问题。

**F6 平台覆盖**

- **Tauri（9.5，B/C）**：Windows/macOS/Linux 三平台 release 作业与安装包；Windows 本机验证最充分。
- **GPUI（7.0，B/C）**：Windows 真机、安装包、UIA/IME 均验；mac/Linux 只有编译/CI 接线，CI unix 未绿。
- **Rune（7.0，B/C）**：Windows 真机最充分；mac/Linux 有打包脚本与 release job，但安装/IME/读屏/托盘未验；
  非 Windows 凭据库另扣一档。

**F7 测试/自动化**

- **Tauri（9.5，A）**：839 vitest、86 Playwright e2e（18ac §7.5），加上 core 的 Rust 测试与 perf 门禁。
- **GPUI（8.0，A）**：128 `pure_logic`、5 `ui_behavior`、几何 ×2、64 截图、`gpui-gate`/`parity-report`；
  没有 Playwright 等价 e2e（GPUI 无 WebDriver）。
- **Rune（8.0，A）**：130 `cargo test --lib`、`perf_interact` 五场景、六门禁；交互门禁是
  HeadlessStepper 的 update/layout/paint，不含 GPU present，不能当「到屏幕」延迟。

### 3.3 运行时性能

| 指标 | Tauri | GPUI | Rune | 口径/来源 |
|---|---:|---:|---:|---|
| 20k 启动/首帧 | 1309–2464ms（18ab）；**9.9–10.4s（2026-12-15 补测）** | 310–335ms | 首帧 135–158ms；窗口可见 90–220ms | Tauri/GPUI 见 18ab §7；GPUI 18ai §5；Rune 19 §31.5 + §26.2 |
| 20k 稳态内存 | 465.5–472.5MB WS（18ab）；**359.4–369.0MB WS / 194.0–200.1MB private（2026-12-15）**；7 进程 | 120.4–120.5MB WS；115.6–115.8MB private；1 进程 | 124.8–125.2MB WS；92.9–94.7MB private；1 进程 | 同 20k 数据集；Tauri A/B 18ab §7 + 2026-12-15 补测；GPUI 18ai §5；Rune perf_probe 20k |
| 50k 稳态内存 | **366.0–367.2MB WS / 197.6–197.9MB private（2026-12-15）** | 119.2MB WS（18ac gate）；本轮阈值 128MB | 155.9–163.7MB WS；125.4–135.2MB private | Tauri 2026-12-15；GPUI 18ac；Rune 19 §31.5 |
| 渲染/滚动 p95 | 无同口径 p95（WebView 60fps 预算） | render p95 0.49–0.51ms | 滚动 at-rest p95 0.126–0.357ms；交互 update p95：tapBoard 8.4 / tapList 9.6 / scroll 4.9 / openTask 5.2ms | GPUI 18ai；Rune 19 §31.5 + baselines.rune.interaction |
| 空闲 CPU | 0.18–0.26s/5s（18ab）；**0.27–0.43s/5s（2026-12-15）** | 0.016–0.047s/5s | 0–0.188s/5s（离群 0.781/1.938） | 18ab §7；18ai §5；baselines.rune.$knownIssues |
| 安装包/ exe | **exe 16.3MB；安装包本机无签名读数** | installer 13.6–14.3MB；exe 61.4MB（当前） | installer 19.2MB；exe 77.4MB | Tauri 2026-12-15；GPUI 18ai；Rune 19 §31.5 |
| 大数据 | **50k 9030–9603ms/366–367MB；100k 16557ms/363.3–379.6MB** | 100k 验证：155MB / 242–372ms；50k 312.5ms/119.2MB | 50k：347–352ms 首帧、155.9–163.7MB；**100k 快照 98,001 条不截断** | Tauri 2026-12-15（启动读数见下条口径警告）；GPUI 18ab §3/18ac；Rune 19 §31.4/§31.5 |

关键口径说明（必须与数字一起读）：

1. **启动口径不完全等价**：Tauri 的 1309/2464ms 是「进程→主窗可见」；GPUI 的 310–335ms 是
   「首帧」；Rune 同时有「窗口可见 90–220ms」与「首帧 135–158ms」。因此不能把 2464 与 135
   直接相减后宣称 18 倍；但即使只拿 Tauri 的最快样本 1309ms 对 GPUI 的 335ms，仍是 3.9 倍；
   对 Rune 的 158ms，仍是 8.3 倍。方向性结论成立，精确倍数不可跨口径引用。
2. **内存口径**：Tauri 是进程树（主进程 + 6 个 WebView2 子进程），GPUI/Rune 是单进程；
   Tauri 的 465.5–472.5MB 与 `baselines.json#desktopExe` 的 385MB 是不同日期/窗口口径，
   本表取 A/B 同脚本的 465MB，避免拿旧值美化。
3. **GPUI 20k 内存基线漂移（2026-12-15 已归因）**：`gpui-gate` 当时仍读 18ac 的 92.8MB，而 18ai
   实测 120.4–120.5MB。回建 18ac 同提交二进制复采得到 104.2/119.1MB，与当代构建同档，确认旧值是
   采样偏差而非功能增长/泄漏；基线已改 12s 稳态 120MB、阈值 128MB，`gpui-gate --gate` 通过并能拦停
   128MB 以上回归（见 §6 P0-5）。这不影响「仍约为 Tauri 的 1/4」的结论。
4. **Tauri 的 465MB 不是「浪费」**：WebView2 多进程、V8 堆、GPU 进程是架构成本；Tauri 的优势
   在跨平台/生态/更新链，不在资源占用。
5. **Rune 50k 空闲 CPU**：`baselines.rune.$knownIssues` 记录过 0.781/1.938 的离群，R20 已把
   探针窗口改为 25s 并预置 AUMID，稳态 0.188/0；不要把离群样本当稳态。
6. **Tauri 2026-12-15 补测（新增，不改评分）**：本机用新构建 release exe（16.3MB）+
   `ab-probe.ps1 -UseDataDirOverride` 采集 20k/50k/100k。内存稳定（20k 359–369、50k 366–367、
   100k 363–380MB WS），且不随数据量显著增长——前端分页只驻留当前页，与 GPUI/Rune 全量快照口径不同。
   但启动 9.9–16.6s 与 18ab 的 1.3–2.5s 差异过大，疑与 WebView2 冷启动、常驻隐藏实例的单实例握手
   及并发构建有关；**启动读数暂不用于评分**，需干净宿主复采后再决定是否调整 P1/P6 分数。

## 4. 分维度结论

### 4.1 UI 表现力：GPUI 基本全面对齐并局部超越；Rune 主体对齐、尚未全面

- **GPUI：基本全面对齐，局部超越（8.83 vs 9.00）**。
  - 对齐：10 项几何门禁、64 场景截图、13 设置分区/5 路由、20 个视图、共享原语层、双壳偏好 20 键。
  - 超越：原生 GPU 渲染的 render p95 0.49ms；弹层/焦点/页面首帧重锚等交互细节在 18ai 继续收口；
    没有 WebView 的文本栈/布局随机性。
  - 未全面：175% DPI 矩阵、NVDA/VoiceOver/Orca、mac/Linux 截图与 IME；这些是「证据边界」，
    不是「UI 不会做」。
- **Rune：主体对齐，未全面（7.92）**。
  - 对齐：8 项几何与 GPUI 同值；五档日历/时间轴、看板/表格/矩阵/统计/周回顾/设置 13 分区齐全；
    色板逐字移植 GPUI。
  - 差距：设置页 68px 单项卡 + 图标/描述、输入框 boxed 面、开关 17×14 按压、菜单 16/gap 10、
    图标动效通用化、设置搜索/深链/字段级错误/条件块折叠；这些在 `docs/19 §31.4` 逐条登记，
    不是静默缺失。
  - 结论：**不能写「Rune 已全面对齐 Tauri 的 UI 表现力」**；写「主体对齐、长尾未清」才准确。

### 4.2 功能覆盖：GPUI 待办功能面已对齐、发行闭环未完成；Rune 核心对齐、长尾有差距

- **GPUI：待办功能面基本全面对齐（8.50 vs 9.57）**。
  - `gpui-parity` 131 项、Tauri 独有 30 全白名单、GPUI 独有 13 全白名单、P0=0；`ui-entry-parity`
    13/5/20 全 OK；186 条 Tauri 命令的主路径都有等价入口。
  - **未全面的是「发行闭环」而不是「待办功能」**：签名 Release 真实升级、`gpui-shell-unix` CI、
    macOS/Linux 安装/IME/读屏/托盘真机。按「能否作为唯一发行壳」判，GPUI 仍是 7.5 档；
    按「待办功能是否齐全」判，已接近 9.5 档。
- **Rune：核心待办业务全面对齐，工程/平台长尾未清（8.21）**。
  - 122 项功能对标、39+11 白名单、13 设置分区/5 路由、core 直连、同一数据目录；R20 已关闭
    加密配置、启动维护、隐藏托盘、OSS 清单、备份偏好校验 5 项 P1。
  - 仍缺：>50k keyset 分页（当前截断）、非 Windows CEK/凭据库、本地未使用附件 UI、设置页深链/
    搜索/字段错误、看板列虚拟化 60 上限、评论完整虚拟化、详情写后全量快照等。
  - 结论：**核心业务对齐，不能写「全面对齐」**；作为 Windows 日常待办壳可用，作为跨平台唯一发行壳不够。

### 4.3 运行时性能：GPUI / Rune 均全面超越 Tauri

- **GPUI：9.25 vs 6.58，全面超越**。
  - 20k 首帧 310–335ms vs Tauri 1309–2464ms；20k WS 120.4MB vs 465.5–472.5MB（约 1/4）；
    空闲 CPU 0.016–0.047s/5s vs 0.18–0.26s/5s；100k 可开（155MB / 242–372ms），Tauri 无同口径 100k。
  - 代价：exe 61.4MB、installer 13.6–14.3MB；对本地优先桌面应用可接受，但不是「零成本」。
  - **注意基线漂移**：20k WS 从 92.8MB 漂到 120.4MB，需先归因/更新门禁；不影响相对 Tauri 的结论。
- **Rune：8.75 vs 6.58，全面超越**。
  - 20k 首帧 135–158ms、50k 首帧 347–352ms；20k WS 124.8–125.2MB；滚动 p95 0.126–0.357ms；
    空闲 CPU 0–0.188s/5s。
  - 相对 GPUI：首帧更快、滚动更轻；但 50k 内存 155.9–163.7MB 高于 GPUI 的 119.2MB，且 >50k 截断。
  - 结论：**性能全面超越 Tauri 成立；「Rune 全面优于 GPUI」不成立**——两者各有胜负，按数据集与场景选。

## 5. 最优适用场景

| 场景 | 首选 | 理由 |
|---|---|---|
| 跨平台正式发行、签名自动更新、macOS/Linux 同步交付 | **Tauri** | 三平台发版/更新链/插件生态最完整；本仓发版参考实现 |
| Windows 单平台日常主壳、10 万级大库、低内存 | **GPUI** | 100k 已验证、WS 约 Tauri 1/4、render p95 0.5ms；功能面 P0=0 |
| Windows 极速首帧/滚动、愿意跟进 pre-release 上游 | **Rune** | 20k 首帧 135–158ms、滚动 p95 0.13–0.36ms；但长尾与跨平台凭据库未清 |
| 双壳并行/渐进替换 | **Tauri + GPUI** | Tauri 保跨平台与签名更新，GPUI 做 Windows 高性能并行壳；两者共用 core/数据目录 |
| 技术预研/极客版/内部试用 | **Rune** | 原生 GPU、Rune Kit、性能数据最好看；上游 API 未稳定，适合小步快跑 |
| 唯一发行壳 | **暂不建议 GPUI 或 Rune** | GPUI 缺签名更新与 mac/Linux 验收；Rune 缺非 Windows CEK/50k+ 分页/设置长尾 |

一句话定位：

> **Tauri = 跨平台发行与更新链的参考主壳；GPUI = Windows 高性能、低占用、功能面已对齐的并行壳；
> Rune = 性能更强但上游与长尾未闭环的技术预览壳。** 三者的关系是「主壳 + 高性能并行壳 + 预览壳」，
> 不是「谁全面替代谁」。

## 6. 需要修改/优化的计划表

> 优先级按「是否阻塞作为发行主壳」划分：P0 = 数据正确/安全/发布阻塞；P1 = 主要功能深度/平台验证；
> P2 = 表现力与长期维护。量级 S/M/L 为相对工作量，不是工时承诺。

| 优先级 | 对象 | 现状（证据） | 要改成什么 | 验收指标 | 量级 |
|---|---|---|---|---|---|
| P0-1 | GPUI | 签名 Release / vN-1→vN 应用内升级未实跑（18ab §8 R5） | 用真实私钥发布 `latest-gpui.json`，跑一次跨版本升级 | 验签成功、数据保留、失败可回滚 | M → ⛔ 宿主边界（2026-12-15 复核）：本机无 updater 私钥（`~/.tauri/wait-home.key` 公钥与本仓 `UPDATE_PUBKEY` 不匹配），GitHub `v0.1.4` Release 只有 Tauri/移动资产、无 GPUI exe/manifest；发布需 CI Secrets 与公开 Release，非本会话可执行 |
| P0-2 | GPUI | `gpui-shell-unix` CI 仍红；mac/Linux 安装/IME/读屏/托盘未验（18ab §0/§8） | 修 unix CI 依赖，补三平台安装/升级/卸载与 IME/读屏/托盘真机 | 双平台 CI 绿 + 三平台 smoke 全过 | L → 2026-12-15 复核：最新 `ci#256` 的 `gpui-shell-unix` **ubuntu-22.04 与 macos-latest 均 success**（原红已不复现）；Windows `gpui-shell` 纯逻辑本地 128/128 通过但远端仍红（无日志权限），web 单测已修；三平台真机 smoke 仍属宿主边界 |
| P0-3 | Rune | `keyring` 仅 `windows-native`，mac/Linux 明文降级（19 §31.4） | 接 macOS Keychain / Linux Secret Service，禁止明文回退 | 双平台 CEK 写入/读取/删除通过 | M → ✅ 代码 2026-12-15：keyring 按平台启用（windows-native / apple-native / sync-secret-service+crypto-rust），keystore 去 windows-only 门控，Linux 发版补 libdbus-1-dev；Windows `cargo check` 通过。双平台 CEK 实机需 mac/Linux 宿主 |
| P0-4 | Rune | >50k 拉 50001 后截 50000（19 §31.4） | keyset 分页/窗口化，取消硬截断 | 100k 可开、搜索/排序/统计正确、无静默截断 | L → ✅ 2026-12-15：快照上限改 `SNAPSHOT_TASK_LIMIT=100000`（与 GPUI 同口径，>100k 仍提示）；截断边界与主路径单测 passed；`examples/verify_snapshot.rs` 实跑 100k 库：`tasks=98001 truncated=false done=28001 undone=70000` → `VERIFY_SNAPSHOT_OK` |
| P0-5 | GPUI | 20k WS 18ai 实测 120.4MB，门禁仍读 92.8MB；超 110MB 目标未拦（§3.3） | 复采归因（数据集/功能增长/泄漏），修复或更新基线并收紧 gate | 20k WS ≤110MB 或书面修订阈值；gate 能拦回归 | M → ✅ 2026-12-15：同二进制 A/B 证明 92.8 是采样偏差（18ac 构建今日复采 104.2/119.1MB），非代码回归；基线改 12s 稳态 120MB、阈值 128MB（100k 180/190），gate 已能拦停 |
| P1-1 | Rune | 设置页 68px 单项卡、输入框 boxed、开关 17×14、菜单 16/gap10、图标动效、设置搜索/深链/字段错误/折叠（19 §31.4） | 按 Argus 基线逐项重构；能 vendor patch 的走 patch，不能的登记 | 设置页截图与 GPUI/Argus 并排无可见差异；6 项 P1 清零 | L → 🟡 2026-12-15 R21：68px 行（图标/说明/右置控件）、Argus 搜索、1.8s 定位高亮、字段级错误已落地并截图/无头验证（docs/19 §32，144 tests ×2，截图 `r21-settings-*`）；仍余 4 项 rune-kit 硬编码（input FieldMetrics / switch press_scale_xy / MenuMetrics / icon_motion 表，需 vendor patch）与条件块折叠动效（docs/19 §32.3） |
| P1-2 | Rune | 看板列 60 上限、评论半虚拟化、侧栏项目树跨快照增量、详情写后全量快照（19 §31.4） | 虚拟化/增量投影/局部 patch | 20k/50k 滚动 p95 ≤2ms；详情写后查询数下降 | L → ✅ 2026-12-16 R22–R24：R22 看板列 60 上限与评论 30/600 分页改可变高 `virtual_rows` 窗口化关闭（docs/19 §33）；R23 侧栏项目树改输入指纹跨快照复用 + 修复首屏快照缺 description（docs/19 §34）；R24 详情写局部 patch（`Snapshot::patch_from_detail` + `Msg::DetailPatched`，默认详情写不再整量 load_snapshot，15 类写逐步等价性用例 + 状态层用例，docs/19 §35，151 tests ×2）；R25 单任务写局部 patch（收藏/我的一天/改期/开始/优先级/更换项目/文本保存/提醒/评论/单任务标签/分诊字段与非重复完成重开走 `Msg::TaskPatched`，docs/19 §36，151 tests ×2）；余新建/删除/恢复/批量/项目/应用排程等结构性写仍整量快照（登记在 §36.3） |
| P1-3 | GPUI + Rune | 读屏只到 UIA 探针；NVDA/VoiceOver/Orca 未实机；175% DPI 未矩阵 | 装 NVDA/VoiceOver/Orca，补 175% 亮暗 × 关键页截图/几何断言 | 读屏能读勾选态/按钮名；175% 无溢出/错位 | M → 2026-12-15：GPUI 已有 175% 窗口夹取单测（1186×1243 → 1254×705）与 UIA 探针；读屏软件与 175% 截图矩阵需交互宿主（本机无 NVDA/显示缩放切换） |
| P1-4 | GPUI + Rune | 无 Playwright 等价 e2e；Rune 交互门禁不含 GPU present | GPUI 用 `ui_behavior` + 脚本化 snap 补关键流程；Rune 补 `RUNE_PERF=1` 到屏幕延迟 | 新建/勾选/删除/同步/备份五条主路径可回归 | M → 🟡 2026-12-16：Rune `workflow_create_complete_trash_restore_purge` 已入；GPUI 新增 `tests/workflow.rs` 三条主路径（创建/完成/取消完成/删除/恢复/彻底删除 + 同步配置凭据沿用 + 备份导出/改动/恢复），CI 双平台 + `parity-report` 锚点；UI 点击到屏仍无 WebDriver，到屏延迟需 GPU present 探针 |
| P1-5 | Tauri | 20k/50k/100k、175%、暗色、a11y 缺少与两壳同口径的基线 | 用同一数据集/脚本补 Tauri 50k/100k 与 175% 读数 | 三壳同表可比的 50k/100k 数据 | M → 🟡 2026-12-15：release exe 16.3MB 已建，20k/50k/100k 已采（WS 359–369/366–367/363–380MB）；startup 9.9–16.6s 与 18ab 1.3–2.5s 差异大（冷启动/环境），暂不评分，待干净宿主复采；175%/暗色/a11y 仍未做 |
| P2-1 | GPUI + Rune | exe 61.4MB/77.4MB；installer 13.6/19.2MB | GPUI 保持 thin LTO；Rune 已 strip，继续评估体积/帧时间取舍 | installer ≤15MB（GPUI）/≤18MB（Rune），性能不劣化 >10% | M → 2026-12-15 评估：GPUI 14.3MB 达标；Rune 已是 `strip=true` + NSIS `SOLID lzma`，19.2MB 距 18MB 差 1.2MB。`opt-level="s"`/`panic=abort` 会牵动帧时间或 unwind 语义，需单独 release A/B，本轮不静默改 |
| P2-2 | GPUI + Rune | 上游锁版：gpui-kit 0.12/vendor 0.3.15；Rune pin `ae4d6ab` | 按 docs/20 / R14 流程单独批次升级，补 API 适配与回归 | check/clippy/fmt/test/几何/性能全绿 | L → 🟡 2026-12-15：用户要求采用最新 GPUI/GPUI Kit，`965e3311` 已升级 `gpui-kit =1.0.0` + 官方 `gpui 0.3.0`（vendor 退出构建链）；18aj 第 35 轮已恢复滚轮滑行/页面入场重锚、补引擎锁版门禁并复验 release；对话框 96% 缩放与任意子树绘制期变换属官方 API 边界，文档登记（见 `docs/20`、`docs/18aj`）。 |
| P2-3 | 双壳 | 偏好镜像边界：GPUI 删光主题不回传、清空可空字段不同步（18ac §7.5） | 补冲突策略与文档；共享键新增走 `UI_PREFERENCE_KEYS`/`SHARED_KEYS` 同集 | `ui-entry-parity` 20 键同集 + 往返用例 | S → ✅ 2026-12-15：core 模块文档明确键级 LWW（后写覆盖、删除同权、不做三方合并），新增同键冲突单测；20 键同集由 `ui-entry-parity` 守 |
| P2-4 | 文档/门禁 | 三壳性能口径分散在 18ab/19/perf-metrics；Tauri 安装包无本机读数 | 建三壳统一基准表（启动/内存/滚动/包体/数据集/脚本） | 一页表可复跑，数字带来源与日期 | S → ✅ 2026-12-15：新增 `docs/23_桌面三壳性能统一基准表-2026-12-15.md`（口径、表格、复跑命令、基线/门禁、N/A 边界） |

## 7. 未验证 / 不可比项（不宣称完成）

- **Tauri 安装包体积**：本机未保留 `Orbit_<ver>_x64-setup.exe` 读数；P5 的 9.0 是 C 级（系统 WebView2
  架构 + 官方文档），不与 GPUI/Rune 实测同列。
- **Tauri 50k/100k 内存与首帧**：只有 20k A/B（465MB/1309–2464ms）与 10k 增长曲线；没有 50k/100k
  同口径，P6 的 7.0 是「无证据」而非「已测差」。
- **Tauri UIA/IME 探针**：没有像 GPUI 那样的 Windows UIA/IME 实测；U6 的 8.5 是平台能力 + WebView2
  官方行为，证据等级 C。
- **175% DPI / 暗色全场景**：三壳都没有 175% × 暗色 × 全部关键页的矩阵；GPUI 有 150% 64 场景，
  Rune/Tauri 主要是 1280×832。
- **macOS/Linux**：GPUI/Rune 的安装/升级/IME/读屏/托盘均为宿主边界；Tauri 的三平台发布有 CI，
  但本机也只验 Windows。
- **NVDA/VoiceOver/Orca**：三壳都没有读屏软件实机验收；GPUI 只有 UIA 探针，Rune 只有 UIA 探针。
- **Rune 交互「到屏幕」延迟**：`perf_interact` 是 HeadlessStepper 的 update/layout/paint，不含 GPU present；
  不能把它当成真实 input→present。
- **GPUI 20k 内存漂移（已归因）**：2026-12-15 用 18ac 同提交 `cb151969` 回建二进制、同数据集同脚本复采，
  20k 为 **104.2/119.1MB**、100k 为 **181.6MB**；当代构建为 20k 121.3/120.2MB（12s 稳态 116.4/115.4）、
  100k 172.2MB。两者同档，证明 92.8/155 是旧采样的偏低值而非代码回归；`baselines.json#gpui` 已改为
  12s 稳态 120/180MB、阈值 128/190MB，`gpui-gate --gate` 重新通过并能拦 128MB 以上回归。
- **GPUI unix CI（已复核）**：最新 `ci#256`（HEAD `0cc39cf0`）的 `gpui-shell-unix` 在 ubuntu-22.04 与
  macos-latest 均 success；报告 §3.2 F4 的「unix CI 仍红」按最新证据应改为「unix 已绿，Windows
  gpui-shell 纯逻辑仍偶发红（本地 128/128 通过，已改串行执行收敛环境竞争，待推送复核）」。
- **Rune 跨平台 keyring / 100k（代码已落地，实机待宿主）**：keyring 按平台启用 Keychain / Secret
  Service，快照上限 100k 且新增截断单测与 `verify_snapshot` 探针；mac/Linux CEK 与 100k release
  实测仍需对应宿主与 release 重建。

## 8. 证据索引

| 证据 | 位置 |
|---|---|
| GPUI 第 34 轮基线/终验（128 tests、64 场景、20k 120.4MB、几何） | `docs/18ai-gpui-round34.md` §1/§5 |
| GPUI 100k/隐藏/UIA/IME/Tauri A/B | `docs/18ab-gpui-total-replacement-audit.md` §3–§9 |
| GPUI 对齐度/发版/parity/gate | `docs/18ac-gpui-parity-cycle-report.md` §1–§7 |
| GPUI 内存归因（92.8MB 基线、50k 119MB） | `docs/18z-gpui-memory-and-final-close.md` §6.3/§6.5 |
| Rune R20 终验（130 tests、20k/50k、交互门禁、CEK/设置长尾） | `docs/19_rune-desktop-plan.md` §31.4/§31.5 |
| Rune 三壳对比实测（20k/50k WS、idle、AUMID 修复） | `docs/19_rune-desktop-plan.md` §26.2/§26.6 |
| Rune 性能基线 | `perf-metrics/baselines.json#rune` |
| GPUI/Rune 能力差集 | `node perf-metrics/gpui-parity.mjs` / `rune-parity.mjs` |
| 三壳设置/路由/共享键 | `node perf-metrics/ui-entry-parity.mjs` |
| 跨壳几何 | `node perf-metrics/cross-shell-geometry.mjs` |
| Tauri 命令面/功能参考 | `apps/desktop-tauri/src-tauri/src/commands/`、`docs/18ac §2.3` |
| Tauri 性能/内存 | `perf-metrics/baselines.json#desktopExe`、`docs/18ab §7` |
| 官方文档 | Tauri 2：<https://v2.tauri.app/>；GPUI：<https://gpui.rs/>、<https://github.com/zed-industries/gpui>；Rune：<https://github.com/anomalyco/rune> |

## 9. 2026-12-15 执行记录

| 项 | 结果 | 落地/证据 |
| --- | --- | --- |
| P0-5 | ✅ 关闭 | 18ac 同二进制复采 20k 104.2/119.1MB、100k 181.6MB，确认旧基线偏低；`baselines.json#gpui` 20k/100k 改 120/180MB、阈值 128/190MB，`gpui-gate --gate` 通过 |
| P0-3 | ✅ 代码 | keyring 按平台启用 Windows / macOS / Linux 凭据库；keystore 去 windows-only；Linux 发版补 `libdbus-1-dev`；`cargo check --lib` 通过 |
| P0-4 | ✅ 关闭 | 快照上限 50k→100k + 超限提示；截断边界/主路径单测 passed（Rune 全量 **132 passed**）；`verify_snapshot` 对 100k 库实测 `tasks=98001 truncated=false` → `VERIFY_SNAPSHOT_OK` |
| P0-2 | 🟡 复核 | `gpui-shell-unix` ubuntu/macos 已在 `ci#256` 转绿；Windows pure_logic 本地 128/128，CI 改 `--test-threads=1` 待推送复核；三平台安装/IME/读屏/托盘仍属宿主 |
| P0-1 | ⛔ 宿主边界 | 无私钥、GitHub Release 无 GPUI 资产；无法伪造真实签名升级 |
| P2-3 | ✅ 关闭 | core 文档 + 单测明确键级 LWW；20 键同集由 `ui-entry-parity` 守 |
| P2-4 | ✅ 关闭 | 新增 `docs/23_桌面三壳性能统一基准表-2026-12-15.md` |
| P1-1/P1-2 | 🟡 部分（R21–R25） | R21 关闭设置页版式缺口：68px 行（20px 图标列 + 标题/说明 + 右置控件）、Argus `section_search` 搜索、`located_tint` 1.8s 定位高亮、`card_error` 字段级错误，几何门禁补 `settings_row=68`/`settings_title=18`（docs/19 §32，144 tests ×2）；R22 关闭看板列 60 上限与评论 30/600 分页（可变高 `virtual_rows` 全量虚拟化，docs/19 §33，146 tests ×2）；R23 修复首屏快照缺 `description`（列表描述图标/描述关键词搜索/详情初值）并把侧栏项目树改成输入指纹跨快照复用（docs/19 §34，149 tests ×2）；R24 详情写局部 patch 落地（15 类详情写不再整量 load_snapshot，docs/19 §35，151 tests ×2）；R25 单任务写局部 patch 落地（收藏/我的一天/改期/优先级/项目/文本/提醒/评论/标签/分诊/非重复完成重开不再整量 load_snapshot，docs/19 §36，151 tests ×2）；剩余：条件块折叠动效、输入框 boxed 面/开关 17×14/菜单 16+gap10（rune-kit vendor patch）、新建/删除/批量/项目等结构性写局部 patch，单独批次 |
| P1-3 | 🟡 部分 | GPUI 175% 窗口夹取单测与 UIA 探针已有；NVDA/VoiceOver/Orca 与 175% 截图矩阵需交互宿主 |
| P1-4 | 🟡 部分 | 新增 Rune 新建/完成/删除/恢复/彻底删除主路径测试；GPUI 无 WebDriver，到屏延迟需 GPU present |
| P1-5 | 🟡 部分 | Tauri release exe 16.3MB 已建；20k/50k/100k WS 已采；启动 9.9–16.6s 待干净宿主复采，175%/暗色/a11y 未做 |
| P2-1/P2-2 | 🟡 评估 | GPUI 14.3MB 达标；Rune 19.2MB 已 strip + solid lzma，进一步压缩需 release A/B；上游锁版按 `docs/20` 等 Argus 先行 |
| CI 健康 | ✅ 部分修复 | web `release-consistency` 兼容 rustfmt 展开；GPUI pure_logic 串行；Rune/GPUI Linux 打包补 dbus 依赖 |

> 说明：本轮只把「本机可验证」的项标为关闭；宿主边界与 L 级原语重构不写成已完成。

---

**最终判定（一句话）**：

- **UI 表现力**：GPUI 基本全面对齐并局部超越；Rune 主体对齐，未全面。
- **功能覆盖**：GPUI 待办功能面基本全面对齐，发行闭环未完成；Rune 核心业务对齐，长尾有明确差距。
- **运行时性能**：GPUI、Rune 均全面超越 Tauri；GPUI 胜在大库/内存，Rune 胜在首帧/滚动。
- **最优场景**：Tauri 做跨平台发行主壳；GPUI 做 Windows 高性能并行壳；Rune 做技术预览/极速并行壳。

## 10. 2026-12-16 复核（GOAL Loop 收口）

> 本节按用户要求把评分口径改为 **1–10 整数**，并纳入 12-16 最新证据；旧表半档分保留作历史基线，
> 不可与新表逐位互读。执行中每项独立 commit 并 `--no-ff` 合并 `main`。

### 10.1 整数评分结果（口径见 §1，性能阈值见 §2.2）

| 维度 | Tauri | GPUI | Rune | 判定 |
|---|---:|---:|---:|---|
| UI 表现力（6 项） | 8.83 | 8.83 | 7.83 | GPUI 全面对齐、局部超越；Rune 主体对齐、未全面 |
| 功能覆盖（7 项） | 9.57 | 8.43 | 8.14 | GPUI 待办功能对齐、发行闭环未完成；Rune 核心对齐、长尾有差距 |
| 运行时性能（6 项） | 6.50 | 9.17 | 8.67 | GPUI/Rune 全面超越；GPUI 胜在大库内存，Rune 胜在首帧滚动 |
| 加权参考（30/40/30） | 8.43 | 8.77 | 8.21 | 仅参考，不替代发行边界 |

> 逐项整数分见 §13.1：严格按 §1.2 阈值落档，GPUI 的 P4=10（0.016–0.047s/5s ≤ 0.05s）
> 使性能均分由 9.00 修订为 9.17；其余均分不变。

12-16 关键证据变化：GPUI 官方 gpui 0.3.0 复采 20k 首帧 497–631ms（中位 595ms，P1 由高档降至 8）、
20k 12s WS 98.3–103.7MB、exe 59.2MiB/installer 13.8MiB；Rune R21–R27 关闭设置页版式/搜索/定位/字段错误、
看板与评论虚拟化、侧栏项目树复用、详情写/单任务写/新建/删除/恢复局部 patch（153 tests）。

### 10.2 计划表收口状态

| 项 | 状态 | 证据 / 残留 |
|---|---|---|
| P0-1 GPUI 签名升级 | ⛔ 宿主边界 | `latest-gpui.json`/验签链/发布作业均在；无私钥与公开 Release，不能伪造 vN-1→vN 实跑 |
| P0-2 Rune 非 Win CEK 实机 | ⛔ 宿主边界 | keyring 已按平台启用；新增 `examples/verify_keyring.rs`（Windows 实跑 `KEYRING_OK`），macOS Keychain/Linux Secret Service 需对应宿主执行 |
| P0-3 GPUI/Rune mac/Linux 真机 smoke | ⛔ 宿主边界 | 安装/IME/读屏/托盘/175% 矩阵需交互宿主；CI/打包脚本已接线 |
| P1-1 Rune >100k / 结构性写 | 🟡 部分 | R26–R32 关闭新建/删除/恢复/批量删除/批量撤销/快速添加、批量字段写/拖拽/周回顾/排程、项目域与彻底删除局部 patch（见 §13.4）；>100k keyset、快速添加新建项目/标签、完成重复任务派生下一期仍整量 |
| P1-2 Rune 原语 vendor patch / 折叠动效 | 🟡 部分 | 设置 68px 行/搜索/定位/字段错误已落地；4 项 rune-kit 硬编码需上游 patch，条件块折叠未做 |
| P1-3 Rune 重采/到屏延迟 | 🟡 部分 | 20k/50k/100k 正式 release 重采、GPU present 探针仍待跑；R26/R27 不改快照内存结构 |
| P1-4 GPUI 175%/读屏/API 边界 | 🟡 部分 | 175% 窗口夹取单测、UIA/IME 探针已有；NVDA/VoiceOver/Orca 与 175% 截图矩阵需宿主；官方 gpui 0.3.0 无任意子树绘制期变换已登记 |
| P1-5 Tauri 干净复采/探针 | 🟡 部分 | 20k/50k/100k 内存已补；启动 9.9–16.6s 待干净宿主复采；175%/a11y/安装包体积未做 |
| P1-6 三壳主路径 e2e | 🟡 部分 | Rune 新建/完成/删除/恢复/彻底删除 workflow 已入；GPUI 新增 `tests/workflow.rs` 覆盖任务全生命周期 + 同步配置 + 备份导出/恢复（3 passed ×2，CI 双平台，parity-report 12/12），UI 点击到屏仍无 WebDriver |
| P2-1 GPUI Windows Authenticode | ✅ 代码 | 安装器支持可选 PFX 签 exe/NSIS，缺证书跳过；release 工作流注入 `WINDOWS_CERTIFICATE` Secrets 并清理；真实证书需宿主 |
| P2-2 Rune 附件/动态搜索 | 🟡 部分 | 本地未使用附件清单/清除 UI 已在 R20 落地；设置搜索仅静态目录，动态行未逐条索引 |
| P2-3 文档/基线 | ✅ 关闭 | 本节整数评分与 12-16 基准回写；docs/23 数字带日期/脚本/基线来源 |

> 宿主边界不是代码缺陷：本轮只关闭「本机可验证」项，签名升级、非 Windows 真机与读屏软件验收
> 保留为可复跑阻断证据，不写成已完成。

## 11. 2026-12-16 GPUI 第 36 轮增量（Argus 原语与设置搜索收口）

> 详见 [`24_gpui-round36-gap-closure.md`](24_gpui-round36-gap-closure.md)。本轮不改变 §10 评分口径，
> 只关闭两项本机可验证的 Argus 1:1 缺口并补强常态化门禁：

| 缺口 | 处置 | 证据 |
|---|---|---|
| 自绘滚动条缺 Argus `frame_edge`/`track_margin`/`view` 与 RTL 几何 | 移植构造器与纯函数几何 `scrollbar_track`/`scrollbar_thumb`；官方 gpui 0.3.0 无全局 RTL 接口，方向开关默认 false 登记边界 | `ui/scrollbar.rs`；`pure_logic` 新增 2 条几何用例（Argus 宽列表贴框与 RTL 镜像）；`pure_logic` **138 passed ×2** |
| 设置搜索仅过滤左侧分区名，缺 Argus `section_search` 条目级检索与定位 | 新增 13 分区设置目录、`fold_search`/`parse_query`/`search_settings`；搜索非空展示按分区分组结果页，点选切分区/清空/回顶 + 1.8s 缓出高亮；Esc 清空；左侧导航保持全分区 | `ui/settings.rs` / `views/settings.rs`；`pure_logic` 新增 4 条搜索/目录/高亮用例；截图 `65-settings-search` / `66-settings-located` 目检；debug exe 几何门禁 9 项全等 |
| 对齐度门禁未覆盖新原语/搜索锚点 | `parity-report.mjs` 新增 `argus-parity` 校验（滚动条/设置目录/搜索/定位/纯逻辑/截图场景锚点），10 项 → **11 项** | `PARITY_REPORT_OK（11/11）`；`docs` 校验同步索引 `docs/24` |

P1-6 残留说明：GPUI 仍无 WebDriver 等价桌面 e2e；设置搜索点击链路已以截图钩子 + 视觉定位 + 纯逻辑
覆盖，同步/备份桌面交互主路径继续登记为宿主边界。`docs/18aj` 的 engine/release/平台键/公钥校验保持全绿。

## 12. 2026-12-16 GPUI 第 37 轮增量（主路径工作流回归与 P2 性能长尾）

> 详见 [`25_gpui-round37-workflow-and-residuals.md`](25_gpui-round37-workflow-and-residuals.md)。本轮不改变 §10 评分口径，
> 关闭 GPUI 主路径工作流回归缺口与三处已登记 P2 性能长尾：

| 缺口 | 处置 | 证据 |
|---|---|---|
| GPUI 无主路径工作流回归（P1-4/P1-6） | 新增 `tests/workflow.rs`：真实临时库驱动 `service.rs` 与 `load_snapshot`，覆盖任务创建/完成/取消完成/删除/恢复/彻底删除、同步配置保存/读取/空凭据沿用、备份导出→改动库→导入恢复 | `workflow` **3 passed ×2**；CI Windows/Unix 双平台接步骤；`parity-report` 增设 workflow 锚点（11→**12 项**） |
| 周回顾每次处置整桶 clone+filter（18x P12 / 18y N6） | 三组桶改 `Rc` 共享，处置时就地 `make_mut` + `retain` 摘除，剩余数 O(1) 求和；render 只克隆 Rc，结束即释放桶 | `logic::remove_review_task_ids` + 纯逻辑用例（`pure_logic` **139 passed**）；`views/weekly_review.rs` |
| 详情标签/添加提醒菜单每帧急切构建（18y N7） | 新增 `menu_button_lazy`，标签与提醒菜单点击时才拼装条目；提醒相对档/快捷档与 Tauri 同口径不变 | `views/detail.rs`；check/clippy/fmt 0 |
| 保存筛选条件每帧克隆（18x P14） | 解析缓存条目条件改 `Rc<SavedFilterConditions>`，侧栏/rail 逐行只克隆 Rc，应用时直接赋给 `active_filter` | `app.rs` / `app/queries.rs` / `app/menus.rs`；`pure_logic` 139 passed |

宿主边界（不宣称完成）：GPUI 仍无 WebDriver 等价 UI 点击到屏链路；签名 Release 跨版本升级、
非 Windows 真机、NVDA/VoiceOver/Orca 与 175% DPI 矩阵沿用 §6 / §10.2 登记。

## 12.1 2026-12-17 GPUI 第 38 轮增量（日历五档 1:1 对齐）

> 详见 [`27_gpui-round38-calendar-parity.md`](27_gpui-round38-calendar-parity.md)。本轮不改变 §10/§13 评分口径，
> 收口日历视图与 Tauri `calendar-view.tsx` / `month-calendar.tsx` / `year-overview.tsx` 的版式与交互差距：

| 缺口 | 处置 | 证据 |
|---|---|---|
| 日历工具栏在半宽卡头内被裁切、缺时间轴跨度内嵌与议程今天/节假日入口 | 新增全宽 `calendar_toolbar`（18px 标题 + 32 高分段）：开始/截止二档、五档图标密度、时间轴跨度嵌入「时间」与「年」之间、议程/时间档今天与议程节假日；`calendar_go_today(keep_mode)` 对齐 Tauri | `app/calendar_view.rs`；截图 `06/08/10` 目检；check/clippy/fmt 0 |
| 月/周卡头旧版、月历固定 80 高不填满、选中/休班/周末配色漂移 | 月/周头部改大标题 + 相对日 + 上下翻页 + 回到今天 + 更新节假日四 32px 图标钮（tooltip）；月历 6 行 flex 填满、选中主色描边、休/班/工作日/周末色对齐；日格改优先级圆点行（≤4 + N）；周头窄窗截断不挤动作 | 截图 `06/07` 目检；`calendar_day_dots` |
| 右栏固定 348、日头旧版、空态泛化、任务行信息不足 | 右栏 `flex_1` 50:50；头部标题/`N 条`/「点击日期定位」；`DayHeaderRow` 1:1（选中左主色竖条、日期/星期/相对日/今天徽标/N 条）；议程日头休/班徽标与分隔线；空态按档位文案 + 引导；`calendar_task_row` 对齐 `CalendarTaskRow`（44 高、标签 ≤2 +N、项目分隔点、提醒/描述/逾期 tooltip、行尾时刻/逾期红标） | 截图 `06/10` 目检；`pure_logic` 141 ×2 |
| 年视图为 42 格补位卡网格，缺 `YearOverviewPanel` 版式 | 重写：大年份点击回月 + 干支生肖 + 春节/初一图例 + 上下年钳制；12 迷你月 3×4 等分、仅本月日期、今天主色方块、周末蓝字、农历初一月底杠 | 截图 `09` 目检 |
| 议程不自动定位今天；时间轴跨度栏卡内重复；周标题窄宽挤压 | 议程 `scrollToToday` 一次性定位 + 进档复位；删时间轴卡内跨度栏；`ScrollStrategy::Top` 对齐选中日；周头 `flex_1+truncate` 与动作组 `flex_shrink_0` | 截图 `07/08/10` 目检；`pure_logic` 141 |

宿主边界沿用 §6 / §10.2 / §12 登记（无 WebDriver 点击到屏、签名 Release 跨版本升级、非 Windows 真机、
NVDA/VoiceOver/Orca、175% DPI 矩阵）。

## 12.2 2026-12-17 GPUI 第 38 轮增量（交互与数据一致性审计修复）

> 详见 [`28_gpui-round38-interaction-defect-fixes.md`](28_gpui-round38-interaction-defect-fixes.md)。本轮不改变 §10/§13 评分口径，
> 关闭两路只读审计（Tauri 功能面对照 / GPUI 布局·性能·UX 缺陷）确认的 P1/P2/P3 缺陷：

| 缺口 | 处置 | 证据 |
|---|---|---|
| 命令面板打开聚焦面板根而非输入框、Input 吞 ↑↓/Enter/Esc | `open()` 聚焦 `InputState` 句柄；注册 App 级拦截器处理导航/Esc 并在关闭/执行时释放 | `views/command_palette.rs`；check/clippy/fmt 0 |
| CSV/恢复弹层点正文冒泡遮罩误关；设置浮层无 Esc | 卡片 `on_mouse_down`/`on_click` 双 `stop_propagation`；`SettingsPage::dismiss_overlay` 接根层 Esc（忙碌态不关） | `views/settings.rs`、`app.rs` |
| 快加创建后标签/提醒 `?` 中断留草稿导致重复；缺添加钮/Esc/相对提醒；标签多合一 chip | 创建后标签/提醒容错且必清输入；尾部加「添加」钮、焦点 Esc 重置；提醒菜单前置相对截止档；标签独立 chip/关闭键 | `app.rs`、`app/todo_page.rs` |
| 贪睡锚点 `remind_at+minutes` 产生过去时间立即再响；删除失败阻断新建 | 纯函数 `logic::snooze_remind_at` 取 `max(原时刻, now)+minutes`（含测试），两条路径统一；删失败忽略 | `logic.rs`、`app.rs`、`reminder.rs`、`service.rs`；`pure_logic` 141 |
| 分诊/项目回顾不聚焦、无焦点陷阱/Esc、回顾每帧克隆行；规划今天低窗按钮裁切 | 分诊/回顾 render 聚焦 + `focus_trap` + Esc；回顾按引用遍历；根层 Esc 兜底；规划今天卡片可滚动 | `views/triage.rs`、`views/review.rs`、`views/plan_day.rs` |
| Logbook 日头虚拟行高 30 vs 渲染 34；矩阵每帧累加行高；右栏行高/总高/扫描 | 新增 `LOGBOOK_DAY_HEIGHT=34`；`MatrixCache` 预计算总高；右栏行高 44、总高入缓存、无行也记已处理 | `ui/tokens.rs`、`app/queries.rs`、`app/cards.rs`、`app/matrix_view.rs`、`app/calendar_view.rs` |
| 多选不随视图裁剪、Shift 区间并集、工具栏筛选越界、详情栏窄窗半透明 | 渲染期按可见任务 Rc 裁剪 + `selection_anchor` Shift 替换；筛选仅 `QuickView` 生效；进度分母取目标宽度 | `app.rs`、`app/navigation.rs`、`app/writes.rs`、`app/queries.rs`、`app/todo_page.rs` |
| 逾期顺延首错中止且撤销含未成功行 | 逐条容错并提示失败数；撤销仅含成功改期快照 | `app.rs` |
| 创建抽屉持续提醒固定全局默认间隔 | 新增 `reminder_interval_min` 与 1/5/10/15/30/60 分钟档菜单 | `views/create.rs` |
| 容量偏紧 85% vs 80%；行时长原始分钟；Space 切完成而非打开详情 | 阈值 80%（补边界断言）；时长走 `format_minutes_short`；Space/Enter 同为打开详情 | `logic.rs`、`app/task_row.rs`；`pure_logic` 141 |

继续登记：设置页浮层仍挂 `SettingsPage` 子树（非根级全窗模态）；逾期顺延取当前可见逾期集；
宿主边界沿用 §6/§10.2/§12。校验：`pure_logic` **141 ×2**、`workflow` 3 ×2、`ui_behavior` 5 ×2、
check/clippy/fmt 0、几何 ×2、五门禁与截图目检全绿。

## 12.3 2026-12-17 GPUI 第 39 轮增量（端到端审计修复与热路径收口）

> 详见 [`29_gpui-round39-audit-fixes.md`](29_gpui-round39-audit-fixes.md)。本轮在三路只读审计（设置/待办/性能热路径）基础上关闭设置页全窗模态遗留与多类静默数据/交互缺陷：

| 缺口 | 处置 | 证据 |
|---|---|---|
| 设置 CSV/恢复浮层只盖内容区、非全窗模态；Esc 在聚焦密码框时可能失效；全局快捷键可穿透 | 根层 `root_overlay` 全窗挂载 + `occlude` + 模态期间阻断快捷键 + App 级 Esc 拦截器 + `focus_trap`/焦点归还；恢复在途点遮罩不关 | `views/settings.rs`、`app.rs`、`app/navigation.rs`；67/68 截图目检 |
| 同步表单不回填已存配置、异步结果不重绘、备份失败伪装成功、CSV 任务残留、模板不改主壳、主密码下限不一致、破坏性操作无 5s 冷静期 | `sync_prefill_pending` 回填；补 `cx.notify()`；`backup_export` 返回 core `ExportResult` 并分别提示本地/云端失败；CSV job 清理；模板 emit `DataChanged`；主密码下限 4；4 项破坏性操作复用 5s `arm_confirm_hold`；通知 digest 标签/100 条；恢复成功清 pending | `views/settings.rs`、`service.rs`、`tests/workflow.rs`；check/clippy/fmt 0 |
| 详情写成功后不刷新；日历按开始日期拖拽误写 due；矩阵点击不加载详情；已完成不沉尾；近 7 天多算一天；计划内桶不按时间排；只勾已完成被 hide_done 清空；新建草稿漏子任务/提醒 | `spawn_write` 成功重拉详情 + 主壳；`reschedule_start_date` 与日期口径分支；矩阵走 `select_task`；非手排完成行沉尾（兼容 `status=done`）；`week_end` +7 天；计划内桶 due/position/created_at 排序；状态筛选纯函数与 done-only 豁免；草稿脏判定补齐 | `views/detail.rs`、`app/writes.rs`、`logic.rs`、`app/matrix_view.rs`、`app/queries.rs`、`views/create.rs`；`pure_logic` **146 ×2** |
| 表格跨时不刷新；派生缓存残留 Rc 致整表克隆；滑行表/侧栏测量无界；统计切年显示旧年；项目编辑每帧 O(P²) | 表格刷新键含 `(overdue_gen, today_zero)`；`release_task_view_caches`；`GLIDES` 64 槽 + 菜单/选择关闭 cancel；`set_year` 立即清旧数据；项目编辑改借用快照 + O(P) uuid/子树索引 + Rc 菜单项；`NAV_ROW_BOUNDS` 512 槽 | `app.rs`、`app/queries.rs`、`ui/smooth_scroll.rs`、`ui/menu.rs`、`ui/select.rs`、`views/stats.rs`、`app/overlays.rs`、`ui/shell.rs`；20k 探针启动中位 543ms/WS 106.8MB |

继续登记：宿主边界（签名升级/mac·Linux 真机/读屏/175% DPI）与备份恢复两段式交互形态沿用 `docs/29 §5`、`docs/22 §6`。

## 13. 2026-12-16 终版量化评分与逐项判定依据（1–10 整数）

> 本节是最终评分口径：三个核心维度 19 个细分项，统一按 §1.1 的 10–1 档规则与 §1.2 的可数锚点
> 逐项落整数档；维度内等权求均分。证据等级沿用 §0（**A** 本机同口径实测/可复跑脚本，
> **B** 仓库审计/门禁输出，**C** 官方文档/架构能力推断）。分数只按锚点落档，不做主观加减。

### 13.1 统一 1–10 分判定规则（全部 19 项共用）

| 分值 | 判定规则（必须同时满足证据等级） |
|---:|---|
| 10 | 本机同口径实测达到或优于参考基线一个档位，无已知功能/平台/交付缺口；A 级证据 |
| 9 | 主路径全面对齐，仅剩 1 项已登记 P2 或宿主边界；A/B 级证据 |
| 8 | 主路径对齐，存在 2–3 项 P2，或 1 项 P1 且有明确绕行；A/B 级证据 |
| 7 | 主路径可用，但存在 1 项关键缺口（如签名更新未实跑、>50k 截断）或关键指标缺失 |
| 6 | 只覆盖部分主路径，关键场景需要回退到其他壳/其他路径 |
| 5 | 功能基线可用，但差距明显，不能作为主壳 |
| 4 | 大量主路径缺失，仅能演示 |
| 3 | 原型级，核心链路未闭环 |
| 2 | 零星能力 |
| 1 | 未实现/不可用 |

### 13.2 逐项整数评分总表

| # | 维度 | 细分项 | Tauri | GPUI | Rune | 证据 | 判定依据（本仓实测/仓库证据） |
|---|---|---|---:|---:|---:|---|---|
| U1 | UI | 几何/像素一致性 | 9 | 9 | 8 | A/B | Tauri 是 1280×832 规格源；GPUI 10 项几何门禁 + 64 场景 150% DPI（`docs/18ai §5`、`docs/25 §5`）；Rune 10 项跨壳几何同值但设置卡/输入框残留（`docs/19 §31.4`） |
| U2 | UI | 原语/组件完整度 | 9 | 9 | 8 | B | Tauri shadcn/Radix 约 276 文件；GPUI `ui/` + gpui-kit 34 轮收口；Rune rune-kit 硬编码 4 项 P2（输入框/开关/菜单/图标动效） |
| U3 | UI | 动效/交互反馈 | 8 | 9 | 7 | A/B | Tauri CSS/Radix 统一但 Web 长任务可打断；GPUI 167ms 双向遮罩、首帧重锚、确认 Enter 焦点安全（`docs/18ai`）；Rune 开关非等比/图标动效窄/折叠动效缺 |
| U4 | UI | 主题/DPI/字体 | 9 | 8 | 8 | B/C | 三壳均亮暗 + 字体档位 + 20 个共享偏好键（`ui-entry-parity`）；GPUI 有 150% 64 场景，175% 未验；Rune 非 Win 主题/凭据边界未实机 |
| U5 | UI | 复杂视图表现力 | 9 | 9 | 9 | A/B | Tauri 28 个视图/面板；GPUI 20 个视图文件覆盖列表/看板/日历/矩阵/统计/详情/周回顾/规划今天；Rune 14 视图 + 月周日时间轴年五档日历/看板五维分组 |
| U6 | UI | 文本/IME/无障碍 | 9 | 9 | 7 | A/B/C | Tauri 依赖 WebView2 平台 IME/可访问性（无本仓探针，C 级）；GPUI Windows UIA 20 复选框 + IME「你好」（`docs/18ab §6`）；Rune UIA 探针有但脚本化 IME 不稳定、无读屏实机 |
| F1 | 功能 | 业务命令覆盖 | 10 | 9 | 9 | A | Tauri 186 命令/32 模块；`gpui-parity` 131 项、Tauri 独有 30 全白名单、P0=0；`rune-parity` 121 项、Tauri 独有 40 全白名单、Rune 独有 12 全白名单 |
| F2 | 功能 | 页面/入口覆盖 | 10 | 9 | 9 | A | `ui-entry-parity`：Tauri 13 设置类/5 顶层路由 → GPUI/Rune 13/5/20 键全 OK；Rune 设置搜索动态行/条件块折叠仍浅 |
| F3 | 功能 | 系统集成 | 10 | 9 | 8 | B | Tauri 插件全（tray/notification/global-shortcut/single-instance/autostart/window-state）；GPUI 同六项 Windows 已验证；Rune 托盘/热键/通知/单实例/文件对话框有，mac/Linux 未真机 |
| F4 | 功能 | 发布/更新/安装 | 10 | 7 | 8 | B/C | Tauri 三平台六键 + 签名更新参考实现；GPUI NSIS 14.5MB + `latest-gpui.json` + 验签链在，但真实签名 vN-1→vN 升级未跑；Rune 19.2MB + `latest-rune.json` + 三平台 release 作业，同样未跑真实签名升级 |
| F5 | 功能 | 数据安全/配置 | 9 | 9 | 8 | B | 三壳共用 core SQLCipher/PBKDF2 600k/AES-256-GCM；Tauri 系统凭据库为基线；GPUI 共享偏好原子写 + `updated_at` 防倒流；Rune keyring 已按平台开启但非 Windows 实机未验（`verify_keyring` 仅 Windows 实跑） |
| F6 | 功能 | 平台覆盖 | 9 | 7 | 7 | B/C | Tauri 三平台发版作业；GPUI 与 Rune Windows 本机实测 + 三平台脚本/CI 接线，mac/Linux 安装/IME/读屏/托盘未真机 |
| F7 | 功能 | 测试/自动化 | 9 | 9 | 8 | A | Tauri 839 vitest + 86 Playwright；GPUI `pure_logic` 139 + `workflow` 3 + `ui_behavior` 5 + 几何/对齐门禁；Rune `cargo test --lib` 155 + workflow + 五门禁，交互探针不含 GPU present |
| P1 | 性能 | 20k 启动/首帧 | 5 | 8 | 9 | A | 锚点 ≤2500/≤700/≤350ms：Tauri 1309–2464ms（5）；GPUI 497–631ms（8）；Rune 135–158ms（9） |
| P2 | 性能 | 20k 稳态内存 | 5 | 9 | 9 | A | 锚点 ≤500/≤130/≤100MB：Tauri 359–472MB（5）；GPUI 98–120MB（9）；Rune 124.8–125.2MB（9） |
| P3 | 性能 | 滚动/渲染 p95 | 6 | 10 | 9 | A/B | Tauri 无同口径 p95（按 60fps 预算及缺失读数落 6）；GPUI render p95 0.43–0.49ms clean 窗（10，全样本 0.43–0.51ms）；Rune at-rest 0.126–0.357ms（9，无 GPU present 到屏口径） |
| P4 | 性能 | 空闲 CPU | 8 | 10 | 9 | A | 锚点 ≤0.5/≤0.05/≤0.2s/5s：Tauri 0.27–0.43（8）；GPUI 0.016–0.047（10）；Rune 0–0.188（9，离群样本已排除） |
| P5 | 性能 | 安装包体积 | 8 | 9 | 8 | A/C | 锚点 ≤15/≤20MB：Tauri 本机无签名安装包读数（C 级按共享 WebView 架构落 8）；GPUI 14.5MB（9）；Rune 19.2MB（8） |
| P6 | 性能 | 大数据扩展 | 7 | 9 | 8 | A/B | Tauri 20k A/B + 12-15 补测 50k/100k，但启动 9.9–16.6s 口径待复采（7）；GPUI 100k 已验证 172–181MB >150MB（9）；Rune 100k 快照 98,001 条不截断但无 100k 首帧读数（8） |
| **均分** | **UI 表现力** | 6 项等权 | **8.83** | **8.83** | **7.83** | | 53/6、53/6、47/6 |
| **均分** | **功能覆盖** | 7 项等权 | **9.57** | **8.43** | **8.14** | | 67/7、59/7、57/7 |
| **均分** | **运行时性能** | 6 项等权 | **6.50** | **9.17** | **8.67** | | 39/6、55/6、52/6 |
| **参考总分** | **30/40/30 加权** | **仅参考** | **8.43** | **8.77** | **8.21** | | 不替代发行边界 |

### 13.3 官方文档特性与项目实测的交叉印证

- **Tauri 2（<https://v2.tauri.app/>）**：官方定位「用 Web 前端构建跨平台桌面/移动应用」，
  由系统 WebView（Windows WebView2 / macOS WKWebView / Linux WebKitGTK）渲染，生态提供
  tray/notification/global-shortcut/autostart 插件、NSIS/MSI/DMG/AppImage/deb 打包目标与
  签名 updater。本项目实测印证了其「跨平台交付与更新链最完整」的优势（F4/F6/F7），也印证
  其架构成本：20k 稳态进程树 359–472MB、空闲 CPU 0.27–0.43s/5s、启动 1309–2464ms（P1/P2/P4），
  以及无同口径 render p95 读数（P3）。
- **GPUI 0.3.0 + gpui-kit 1.0.0（<https://gpui.rs/>、<https://github.com/zed-industries/gpui>）**：
  官方定位为 Zed 的 GPU 加速 Rust UI 框架，无 WebView、单进程、原生布局与绘制。本项目实测
  20k 首帧 497–631ms、12s 稳态 98–120MB、render p95 0.43–0.49ms、100k 可开（P1/P2/P3/P6）；
  同时官方 API 边界也在本项目登记：0.3.0 无全局 RTL 布局方向接口、无任意子树绘制期变换
  （`docs/20`），对应 U1 的 175% 矩阵与部分动效近似实现留档。
- **Rune + Rune Kit（<https://github.com/anomalyco/rune>，本项目 pin `ae4d6ab`）**：
  官方定位为 Rust 原生 GPU UI 与组件套件，当前为 pre-release（`docs/19 §1.1`）。
  本项目实测首帧 135–158ms、20k 稳态 124.8–125.2MB、滚动 at-rest p95 0.126–0.357ms，
  性能方向全面超越 Tauri（P1/P2/P3）；但 rune-kit 对输入框/开关/菜单/图标动效存在硬编码
  度量（需 vendor patch），AccessKit/UIA 与 IME 仍处半自动探针阶段（U2/U3/U6），
  且非 Windows 凭据库/真机未验收（F5/F6）。

### 13.4 分维度结论与最优适用场景

| 维度 | GPUI 对 Tauri | Rune 对 Tauri | 结论 |
|---|---|---|---|
| UI 表现力 | **全面对齐 + 局部超越**（8.83 vs 8.83；U3 交互细节/原生渲染领先，差距在 175%/读屏宿主边界） | **主体对齐、未全面**（7.83；几何/视图/设置分区齐全，原语硬编码与折叠/搜索长尾未清） | GPUI 可作为 Windows 高保真并行壳；Rune 需继续清原语长尾 |
| 功能覆盖 | **待办功能面基本全面对齐、发行闭环未完成**（8.43 vs 9.57；F1/F2/F7 对齐，F4/F6 缺口为签名升级与 mac/Linux 真机） | **核心业务对齐、长尾有差距**（8.14；F1/F2/F5 核心对齐，F4/F6 平台/发布与 >100k 分页未闭环） | 唯一发行壳仍以 Tauri 为准；GPUI 适合 Windows 并行主壳；Rune 适合技术预览/极速并行壳 |
| 运行时性能 | **全面超越**（9.17 vs 6.50；20k 首帧/内存/空闲 CPU/100k 均显著优于 WebView 架构） | **全面超越**（8.67 vs 6.50；首帧与滚动更优，内存/100k 略逊 GPUI） | GPUI 胜在大库/内存，Rune 胜在首帧/滚动；两者均不适合以「包体最小」作为唯一卖点 |

**最优适用场景（结合本项目）**：

| 场景 | 首选 | 理由 |
|---|---|---|
| 跨平台正式发行、签名自动更新、macOS/Linux 同步交付 | **Tauri** | 三平台发布/更新链/插件生态完整，是本仓发版参考实现；本机 20k 内存 359–472MB 是可接受代价 |
| Windows 单平台日常主壳、10 万级大库、低内存 | **GPUI** | 100k 验证 172–181MB、20k 98–120MB、render p95 0.43–0.49ms；功能面 P0=0 |
| Windows 极速首帧/滚动、内部试用/技术预览 | **Rune** | 20k 首帧 135–158ms、滚动 p95 0.126–0.357ms；但 >100k、原语硬编码、非 Win 凭据/真机未闭环 |
| 双壳并行/渐进替换 | **Tauri + GPUI** | Tauri 保跨平台与签名更新，GPUI 做 Windows 高性能壳；共用 core/数据目录 |
| 唯一发行壳 | **暂不建议 GPUI 或 Rune** | 签名升级与 mac/Linux 真机未验收；Rune 另有 >100k/原语硬编码长尾 |

### 13.5 本轮优化计划执行（Rune R31–R32）

| 计划项 | 状态 | 落地/证据 |
|---|---|---|
| Rune 结构性写局部 patch（批量/拖拽/周回顾/排程/复制） | ✅ R31 | `Snapshot::patch_tasks_from_details`、`Msg::TasksPatched`、`spawn_tasks_patch`；`cargo test --lib` **154 passed ×2**（新增批量等价性用例），`fmt`/`clippy --lib` 0，`RUNE_PARITY_OK`；commit `52560a25` 合并 `1aac6cc7` |
| Rune 项目域/彻底删除局部 patch | ✅ R32 | `ProjectPatch`/`ProjectsPatched`/`spawn_write_projects`、`WriteFinished`/`spawn_quiet_write`；`cargo test --lib` **155 passed ×2**（新增项目域等价性用例），`fmt`/`clippy --lib` 0，`RUNE_PARITY_OK`；commit `58be2436` 合并 `dd458e24` |
| Rune >100k keyset 分页、快速添加新建实体、重复任务派生写 | 🟡 登记 | R33 已关闭快速添加新建项目/标签局部 patch（`TaskCreatedWithMeta`/`load_labels`），R34 关闭详情新建标签与非重复完成整量路径（`DetailPatchedWithLabels`/`spawn_detail_write`；`cargo test --lib` 155 passed ×2）；>100k/重复任务派生写仍整量 reload，保留 §10.2 边界 |
| 宿主边界（签名升级/非 Win 真机/读屏/175% DPI） | ⛔ 宿主边界 | 无私钥/无公开 Release/无 mac/Linux 交互宿主/NVDA；保留可复跑命令与文档登记，不伪造完成 |

> 最终判定一句话：**UI 表现力 GPUI 全面对齐并局部超越、Rune 主体对齐未全面；功能覆盖 GPUI 待办对齐但发行闭环未完成、Rune 核心对齐长尾有差距；运行时性能 GPUI/Rune 均全面超越 Tauri（GPUI 胜大库内存、Rune 胜首帧滚动）；Tauri 仍是跨平台发行主壳，GPUI 是 Windows 高性能并行壳，Rune 是预览/极速并行壳。**

### 13.6 2026-12-16 第 38 轮收口增量（Rune R35–R37）

> 详见 [`docs/19`](19_rune-desktop-plan.md) §46–§49 与 [`docs/26`](26_rune-round38-completion-plan.md)。评分口径不变；
> 本轮把 Rune 活动写路径剩余整量快照清零，并关闭设置页折叠动效登记项：

| 缺口 | 处置 | 证据 |
|---|---|---|
| Rune 重复任务完成/批量/完成撤销/完成态新建仍整量 `load_snapshot` | `Snapshot::patch_and_upsert_details` / `patch_and_remove_details`、`Msg::TaskCompleted` / `BatchCompleted` 携带详情包 / `CompletionUndone`、`spawn_task_complete` / `spawn_batch_complete` / `spawn_completion_undo` / `spawn_tasks_create`；删除 `spawn_write` 全量通道 | 重复任务含子任务克隆与提醒平移的单条/批量/撤销等价性用例；`cargo test --lib` **156 passed ×2**（R35） |
| Rune 子任务转独立任务、标签/筛选器/模板编辑器、项目删除撤销仍整量 reload | `MetaPatch`/`load_meta_patch`/`apply_meta_patch`；`promote_subtask -> i64` 走父任务详情 + 新任务详情批量 upsert；项目删除撤销走项目域 patch；删除 `spawn_detail_write_full`/`DetailAndSnapshot`/`DetailOnly` | meta + 子任务转出等价性用例；`cargo test --lib` **157 passed ×2**（R36） |
| 设置条件块仅有瞬时条件渲染（`docs/19 §32.3`） | 新增 `ui/fold.rs`：Argus `folding` 同参（300/200ms `ease_move`、24ms 阶梯上限 120ms、8px 滑入与淡入、`on_layout_tx` 实测高度、`tick_folds` 续帧、收敛零开销）；同步恢复/升级确认/重加密确认/模板编辑器四处接入 | 3 条纯逻辑 + 1 条无头 Runtime 展开/折叠中间高度与卸载用例；`cargo test --lib` **161 passed ×2**（R37） |
| Rune 上游 pin `ae4d6ab` vs 当日 HEAD `b7b1a11b` | codeload 直连 900s 超时仅收 39.6MB/106MB、gh-proxy 47MB 截断；保留已验证 `ae4d6ab` pin 并登记追新流程，不把半包带入构建 | `docs/19 §49.1`；`node perf-metrics/rune-parity.mjs` / `rune-gate.mjs --gate` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded` / `VERSION_SYNC_OK` 全绿 |
| 剩余长尾 | 设置其余条件面板接入折叠原语；>100k keyset 分页、GPU present 延迟、rune-kit vendor patch 四项、非 Windows/读屏/175%/签名升级仍登记 | 不宣称完成，保留可复跑阻断证据 |

### 13.7 2026-12-17 第 39 轮增量（Rune 追新 2f4529ff + 折叠补全 + 到屏读数）

> 详见 [`docs/19`](19_rune-desktop-plan.md) §50。评分口径不变；本轮完成 R38 未竟的上游追新，
> 关闭条件面板折叠余项、补真实窗口 input→present 读数，并修正新 rev 透明窗栈深回归：

| 缺口 | 处置 | 证据 |
|---|---|---|
| Rune pin `ae4d6ab` 落后上游（R38 抓取失败） | 本机完整上游源码树 `refproj/rune` 检出新 dev `2f4529ff`（+705 提交；退役 wgpu/winit/parley fork，原生 DX12/DirectComposition/Win32 后端）；`Cargo.toml` 保留 2 个 git rev、删除 5 条 vendor patch；`Cargo.lock` 39 个 rune git 源（479 包） | `cargo check/clippy --all-targets` 0、fmt 0、`cargo test --lib` **163 passed ×2**、`RUNE_PARITY_OK`、`RUNE_GATE_OK` |
| 透明窗（Mica/DComp）启动栈深 >1MiB（默认 1MiB 栈在首帧前 `STATUS_STACK_OVERFLOW`） | 新增 `build.rs` 对 Windows bins/examples 传 `/STACK:8388608`（按需提交）；不透明窗不受影响；8MiB 下 Mica 真实窗口稳定 | 真实窗口启动 + 脚本回放 `rune-script-done 7.68`；`present_probe` 13 样本采集成功 |
| 设置其余条件面板仍瞬时条件渲染 | `fold_block` key 泛化；云端备份区/恢复确认（`pending_restore_last` 缓存）/冲突清空确认/安全加密-明文条件组全部接入折叠原语；补 2 条无头用例 | `settings_conflict_clear_confirm_folds_with_measured_height`、`settings_restore_confirm_folds_with_cached_preview`；163 passed |
| GPU present 交互到屏延迟「未测」 | 新增 `scripts/present_probe.py`（`RUNE_PERF=1` + 本地 OTLP collector + `--window-script`），采集 `rune.input_to_present_ms`（queue_wait/update/encode/present_wait） | demo 120：13 样本 p50 25.27 / p95 30.51ms；20k 两跑：p50 24.49/16.18、p95 31.98/28.23、max 39.1/38.8ms（单样本含 60Hz present 等待） |
| 20k 读数需新 rev 复采 | `perf_interact` 20k ×2 + `perf_probe.py` 20k ×2（Mica，tooling release）；`baselines.json#rune` 20k 与交互字段回写；50k 沿用 R20 读数（未重播） | 20k 启动 87/60ms、WS 134.0/128.9MB、private 132.9/127.8MB、idle 0.0×2；交互 update p95 idle 0.154 / tapBoard 8.038 / tapList 9.063 / scroll 5.830 / openTask 6.317ms（两跑上界） |
| 长尾（保持登记） | 输入框 boxed 面、开关 17×14（新 rev `press_scale_xy` 可用但需改按压归属）、菜单 icon16/gap10、图标动效通用化、>100k keyset、设置搜索动态行、非 Windows/读屏/175%/签名升级 | 不宣称完成；`docs/19 §50.4` |

### 13.8 2026-12-17 第 40 轮增量（节假日文案 + 导航图标动效 + 50k 复采）

> 详见 [`docs/19`](19_rune-desktop-plan.md) §51 与 [`docs/23`](23_桌面三壳性能统一基准表-2026-12-15.md)。评分口径不变；
> 本轮关闭节假日账本 1970 文案缺陷与导航图标动效长尾，并补 R39 登记的 50k 性能复采：

| 缺口 | 处置 | 证据 |
|---|---|---|
| 节假日从未更新显示 `1970-01-01 08:00` | 新增 `logic::holiday_status_text`（`last_update_ms<=0` → 「尚未成功更新过」；`failure_count>0` 附「连续失败 N 次」）；`SettingsData` 补 `holiday_failure_count`；设置「日历」与日历页 tooltip 共用 | `holiday_status_text_handles_never_and_failures`；`cargo test --lib` **164 passed ×2**、fmt/clippy all-targets 0 |
| Argus `icon_motion` 只接标题栏工具栏 | 新增 State 版 `nav_row_motion` / `nav_row_motion_ex`（hover 播一次、播完零续帧、静止回落 `group_scale`）；侧栏 8 快捷视图 + 回顾 + 页脚四入口 + 设置分区轨 13 项接入；当前设置分区不触发（`section_rail` 同口径） | `icons_get_the_motion_their_shape_asks_for` 映射断言；全量 164 passed |
| 50k 启动/内存/空闲沿用 R20 旧读数（R39 未复采） | `rune50k` 20k 夹具行复制至 50000 行唯一 uuid（done 5558/44442）；正式 release ×3 复采；20k ×2 一并复验；`baselines.json#rune` 20k/50k 与体积字段更新 | 50k 暖启 64/85ms（新库首启 2714ms 离群）、WS 161.0–161.7MB、private 160.7–161.4MB、idle 0.0×3；20k 84/66ms、WS 129.4/128.0MB、private 128.3/127.7MB；`RUNE_GATE_OK（14 项）` |
| 交付产物刷新 | `cargo build --release` 重建 + NSIS 重打；截图 `r40-*` 补齐全视图/设置分区目检 | release **72,974,336 B**（sha256 前 16 `23a04f56f5c1e51e`）；NSIS **19,536,399 B**；七门禁 0 |
| 长尾（保持登记） | 输入框 boxed 面、开关 17×14、菜单 icon16/gap10、内容区图标钮动效、>100k keyset、设置搜索动态行、非 Windows/读屏/175%/签名升级 | 不宣称完成；`docs/19 §51.3` |



### 13.9 2026-12-17 第 41 轮增量（上游追新 6a1c02300 + 内容区图标动效）

> 详见 [`docs/19`](19_rune-desktop-plan.md) §52。评分口径不变；本轮追新上游 dev 并收口 R40 登记的
> 内容区小图标钮动效，未重采性能读数（baselines 沿用 R40）：

| 缺口 | 处置 | 证据 |
|---|---|---|
| Rune pin `2f4529ff` 落后上游 | 追到上游最新 dev `6a1c02300`（+376 提交：`rune-el` 抽取、层钩子降级、排序统一 `rune_core::sort`、popup native_shadow、锚点 fit 修正）；lock 41 个 rune git 源 | `cargo check/clippy --all-targets` 0、fmt 0、`cargo test --lib` **165 passed ×2** |
| 内容区小图标钮/工具钮未接 Argus `icon_motion` | 共用 `icon_hover_play`；`icon_button` / `icon_button_small` State 化并接姿态矩阵；覆盖侧栏 rail、详情/日历/时间步进/表格/列表/四象限/设置行内动作/关闭钮、视图段与 `window-pin`；补全工具栏三处 `pose=None` 与 `Motion::of` 键族映射 | 新增无头 `content_icon_buttons_play_hover_motion_once`；全量 165 passed ×2 |
| 长尾（保持登记） | 开关本体按 Argus 原语不配图标动效；输入框 boxed 面、开关 17×14、菜单 icon16/gap10、>100k keyset、设置搜索动态行、非 Windows/读屏/175%/签名升级 | 不宣称完成；`docs/19 §52.3` |
