# 循迹（Orbit）规划文档

> **循迹（Orbit）** —— 从 wait-home 待办模块独立出来的跨平台待办应用。桌面优先、本地优先、端到端加密。
> Orbit 意为「轨道」：数据以本地为主轴运转，云端仅存端到端加密镜像；循迹，即数据始终循此轨迹而行，不出轨、不旁落。

## 一、项目定位

| 维度 | 决策 |
|---|---|
| 产品 | 独立待办应用（任务 / 子任务 / 项目 / 标签 / 提醒 / 评论 / 关联 / 看板） |
| 平台 | Windows / macOS / Linux 桌面三端 **+** Android / iOS 移动双端 |
| 重心 | **桌面端**（验收主体），移动端完全复刻现有观感但 MVP 验收标准放宽 |
| 差异化 | 本地优先 + SQLCipher 本地加密 + 云端仅存端到端加密同步包 + 免注册免订阅 |
| UI 策略 | **完全复刻** wait-home 现有两端 UI（桌面 React 版照搬规格；移动端以 wait-home Flutter 版为视觉/交互蓝本，实现形态见 §二 状态说明 — ADR 0003） |
| 许可证 | **MIT**（2026-09-03 拍板，仓库根 `LICENSE`；开源待办均以代码形式公开为前提，若转向闭源商业发行需先回改本行并替换 LICENSE 文件） |

## 二、选型决策记录（ADR）

> **状态说明（2026-11-25 补）**：本节记录的是 2026-08 立项时的原始决策，**已被
> [ADR 0003](adr/0003-mobile-split-flutter.md) 取代**——移动端最终拆为 Flutter 应用
> （`apps/mobile-flutter`，经 `crates/orbit-flutter` 的 FRB 桥复用核心），本节「全五端单前端（React）」
> 的表决结论不再是现状。保留原文仅为决策沿革，落地口径以 ADR 与 `AGENTS.md` 为准。

**决策（历史）：采用 B 方案 —— Tauri 2 全五端单前端（React）+ 共享 Rust 核心。**

### 背景
wait-home 现状是 Flutter（移动）+ Tauri/React（桌面）双前端共享 `wait_core`。独立成产品后若维持双框架，单人维护两套 UI 的成本不可持续。

### 备选方案对比结论

| 方案 | 结论 |
|---|---|
| A. Flutter 五端单代码库 | 否决——重心在桌面时优势消失，且放弃现有高完成度 shadcn 桌面 UI |
| **B. Tauri 2 全五端** | **采纳**——桌面 UI 几乎整体平移；Rust 核心（todo_api / 加密 / 同步）零结构性改动复用；单一 React 前端 |
| C. 维持双框架抽仓 | 否决——正是本次要摆脱的负担 |
| D. Compose Multiplatform | 否决——无 Kotlin 存量技能，Rust 核心作废重写 |

### 已知代价（接受）
1. 移动端为 WebView 渲染：手势手感低于 Flutter 原生。缓解：移动端 MVP 不做看板拖拽（现有移动端本就未接线看板），列表滚动接受原生物理。
2. Tauri 2 移动侧插件生态较年轻：通知/后台任务需在 M4 初做技术验证（见 06 文档风险表）。
3. 安装包比纯原生大，但桌面优先场景下可接受。

### 后续决策记录约定

后续重大决策（含 M4 的 R1/R2 spike 产出）以一页纸 ADR 记入 `docs/adr/NNN-标题.md`，四段式：**背景 / 备选 / 决策 / 后果**，只增不改；格式与本文 §二 同构。首批 ADR 即 R1（Android SQLCipher 策略）与 R2（移动通知方案）。

## 三、文档导航

| 文档 | 内容 |
|---|---|
| [01_产品需求-MVP范围.md](01_产品需求-MVP范围.md) | 目标 / 非目标、功能范围清单、MVP 验收标准 |
| [02_技术架构.md](02_技术架构.md) | 技术栈、monorepo 结构、Rust 资产裁剪清单（平移/小改/重写）、构建矩阵 |
| [03_数据模型与同步.md](03_数据模型与同步.md) | 表结构、迁移重组策略、双层密钥加密体系、云同步管线、白名单裁剪 |
| [04_UI复刻规格-桌面端.md](04_UI复刻规格-桌面端.md) | 桌面端像素级复刻规格：布局层级 / 设计 token / 组件映射 / 不一致点规范化 |
| [05_UI复刻规格-移动端.md](05_UI复刻规格-移动端.md) | 移动端复刻规格：信息架构、逐屏规格、Flutter→CSS 换算、常量速查卡 |
| [06_MVP里程碑与任务分解.md](06_MVP里程碑与任务分解.md) | M0–M5 里程碑、任务清单、验收门禁、风险登记 |
| [07_竞品对比与改进机会分析.md](07_竞品对比与改进机会分析.md) | 竞品矩阵、改进机会 backlog（唯一状态源）、量化基线 |
| [08_发布与更新流程.md](08_发布与更新流程.md) | 版本单一来源、发布触发条件、Release 作业图、更新通知、密钥轮换与异常处置 |
| [09_内存与性能治理专项-2026-09-18.md](09_内存与性能治理专项-2026-09-18.md) | 内存门禁三件套口径（增长曲线 / 无界审计 / exe 差分）、基线实测与归因、A 编号进度 |
| [10_移动端对标差距分析.md](10_移动端对标差距分析.md) | TickTick 对标差距盘点（仅移动端）：能力现状去重名单、A/B/C 三类差距矩阵、UI/UX 差距、优先级候选（待圈选）——只读分析，不含代码改动 |
| [11_TickTick对标差距分析-2026-09-29.md](11_TickTick对标差距分析-2026-09-29.md) | TickTick 全功能双端对标（桌面+移动）：功能对照总表、差距归类、挂接 docs/10 的 M 编号——只读分析，不新增 backlog 编号 |
| [12_双端功能对齐清单与差距.md](12_双端功能对齐清单与差距.md) | 桌面/移动九模块逐项比对（含文件:行）、G1–G16 差距与三批完成记录——只读盘点，状态以 docs/07 为准 |
| [13_全面评估与优化方案-2026-10-18.md](13_全面评估与优化方案-2026-10-18.md) | 十二款产品对标后的全面评估：功能缺口、性能/UI/UX 方案，重点为整包内存风险与移动端门禁；候选池待圈选，不含代码改动 |
| [14_大表读路径清单.md](14_大表读路径清单.md) | `sql-fetch-all` 审计提示的逐项分类（合法全表 / 可加 LIMIT / 天然有界 / 只读聚合）；新增 `fetch_all` 必须在此登记数据上界 |
| [15_云端附件孤儿清理-2026-10-23.md](15_云端附件孤儿清理-2026-10-23.md) | 云端孤儿附件/分片清理的扫描与删除口径（诊断页手动触发，安全边界） |
| [16_移动端flutter_miuix组件接入-2026-10-31.md](16_移动端flutter_miuix组件接入-2026-10-31.md) | flutter_miuix 组件映射与取舍全表、OS4 玻璃接线约束、Material 保留面清单 |
| [17_同步端到端测试手册.md](17_同步端到端测试手册.md) | 真 WebDAV / S3 / OSS 端到端测试的操作手册与夹具配置 |
| [18_GPUI全量复刻总计划.md](18-gpui-full-plan.md) | 桌面端 GPUI + GPUI Kit 全量复刻：判定标准、架构决策、M0–M9 里程碑、差异登记、验收证据与进度台账 |
| [18a-1_UI功能面台账-应用壳.md](18a-1-ui-parity-inventory-shell.md) | 复刻功能面台账（应用壳 / 标题栏 / 全局浮层 / 系统集成），逐文件逐行为 |
| [18a-2_UI功能面台账-待办内容.md](18a-2-ui-parity-inventory-content.md) | 复刻功能面台账（侧栏 / 列表 / 看板 / 日历 / 表格 / 矩阵 / 详情 / 快加 / 回收站 / 统计 / 回顾） |
| [18a-3_UI功能面台账-设置与页面.md](18a-3-ui-parity-inventory-settings.md) | 复刻功能面台账（设置页 30 个 section / 关于 / 同步恢复 / 解锁） |
| [18b_GPUI-Kit-API映射手册.md](18b-gpui-kit-api-map.md) | React/Tailwind → GPUI Kit 施工图：入口/标题栏/布局/组件/主题/状态/动画/测试/已知坑（版本口径以 18p 为准：gpui-kit 0.12.0 / gpui-pre 0.3.15 / Rust 1.100） |
| [18c_后端命令与服务层映射.md](18c-backend-service-map.md) | Tauri 命令 / 应用状态 / 事件 / 持久化路径 → GPUI 服务层映射手册 |
| [18d_Argus视觉基线复刻方案.md](18d-argus-ui-plan.md) | Argus 设计令牌 / 壳层几何 / 组件规格 / 页面映射 / A0–A9 里程碑与进度 |
| [18e_Argus视觉对照报告.md](18e-argus-parity-report.md) | 与 Argus 官方截图逐块几何对照、差异清单与测试构建修复 |
| [18f_功能覆盖缺口审计.md](18f-coverage-gap.md) | 2026-12-03 只读审计（含后续复核修正段，引用前先看顶部） |
| [18g_A8系统集成.md](18g-a8-system-integration.md) | 托盘 / 单实例 / 窗口状态 / 关闭到托盘 + A9 自启/热键/提醒/调度器 |
| [18h_最终交付计划.md](18h-delivery-plan.md) | 2026-12-04 剩余缺口核对与 P0–P8 交付阶段：农历/附件/模板/筛选器/拖拽/回收站/冲突记录/日期选择器/性能验收 |
| [18i_生产级终局对齐.md](18i-production-parity-plan.md) | 2026-12-05 终局审计与 H1–H4 阶段：Logbook/已归档/关于四分类/筛选/项目编辑/同步字段/Argus 组件收口；G1–G19 全关（§5.6/§5.7 含验收证据与第五轮提醒编辑收口） |
| [18j_Argus字面对齐.md](18j-argus-literal-parity-plan.md) | 2026-12-06 终局 1:1：滚动条/菜单/输入/开关/tooltip 原语、动效接线、壳层几何重定、可拖详情、Tauri 功能面终审、性能探针与 Argus 对照 |
| [18k_复刻终验与生产就绪.md](18k-gpui-final-parity-plan.md) | 2026-12-06 18j 之后：分段控件/状态栏徽标、全局焦点环与 Tab、Toast 栈、底部批量条与逾期顺延、项目拖拽、性能复测与终验 |
| [18l_GPUI全量复刻收口.md](18l-gpui-full-parity-plan.md) | 2026-12-07 R1–R15 全量收口：项目拖拽/右键多选/日历口径、详情开合与分隔条、重复规则、快加 chips、字号五档、同步状态、性能五项 |
| [18m_GPUI生产就绪收口.md](18m-gpui-production-parity-plan.md) | 2026-12-07 M1–M5：Argus 图标动效/FLIP、写后 reload 去重、Tauri P1/P2 功能面、20k 终验；§2 长尾由 18n 收口 |
| [18n_GPUI长尾全清.md](18n-gpui-longtail-close.md) | 2026-12-07 晚：F21/F22/F25/F27/F28/F29/F30/K12 + A3/A4/A8/A9 全清（同步账本/主题 CRUD/CSV 进度/快捷图标行/列布局/侧栏调宽/select 原语） |
| [18o_GPUI最终交付对齐.md](18o-gpui-final-parity-plan.md) | 2026-12-08：页面入场 24px 纵向/Toast 5s、标题栏同步徽标、任务卡头进度线、50k 压测（P7 关闭）、Tauri 布局 × Argus 组件口径裁决表 |
| [18p_GPUI最终交付.md](18p-gpui-final-delivery-plan.md) | 2026-12-08：对齐 Argus 工具链（gpui-kit 0.12 / Rust 1.100）+ 三路审计 C1–C17/F1–F15 收口；§6.4 登记 11 项后置由 18q 清零 |
| [18q_GPUI后置项清零.md](18q-gpui-retained-parity-plan.md) | 2026-12-08：18p §6.4 的 11 项全清（共享指示条/右键描边/列 wash/FLIP place/开关 disabled/系统强调色/listbox/文本缓存/滚动条连翻/右键提醒相对档/节假日范围）+ vendor gpui-pre 同版补丁集 |
| [18r_GPUI终局补全.md](18r-gpui-final-gaps.md) | 2026-12-08：表头整列拖拽重排（邻列 220ms 滑行/抬起条）、表格截断单元格 420px 提示、五档字重全局生效、详情栏 300–560/45% 视口、表头与表体列对齐 |
| [18s_GPUI收官对齐.md](18s-gpui-parity-close.md) | 2026-12-09：三路审计 58 项（功能 A1–A25 / 原语 B1–B18 / 性能 P1–P15）；日历分组右栏、看板卡片与落点、今日条跨视图、项目删除撤销、乐观 patch 与导航索引；延后项见 §7 |
| [18t_GPUI增量清零.md](18t-gpui-zero-residual.md) | 2026-12-09：18s 尾项全关（时间轴窗口化 + 首屏定位、ListRow 索引化单一来源、菜单 detail、18r 遗留）；三路审计 90 项首批关闭（日历详情、多选语义、看板/矩阵/详情/表格性能、托盘收起）；余项逐条登记 §2.2 |
| [18u_GPUI_P2清零.md](18u-gpui-p2-zero.md) | 2026-12-10：18t §2.2 剩余 P2 长尾清零——原语 16 项（tooltip/按钮/菜单/表格/select/分段）、功能 18 项（拼音排序/表格导航/空态/快捷添加/归档与删除确认/退出排程/截断提示）、性能 15 项（单遍过滤/后台索引/派生缓存/切页释放/写盘防抖）；设置虚拟化与弹层懒创建登记独立批次 |
| [18v_GPUI生产化.md](18v-gpui-productionization.md) | 2026-12-10：GPUI 进 CI（Windows check/fmt/clippy/pure_logic）、六处版本清单 + 三个 lock、NSIS 安装包（侧装/替换、`/UPDATE`）、独立 `latest-gpui.json` 更新通道；macOS/Linux 与运行时 smoke 边界登记 |
| [18w_GPUI残余清零.md](18w-gpui-residual-close.md) | 2026-12-10：18t 最后两项 P2——弹层实体按需创建/关闭释放、设置数据行去逐帧克隆（200 行上限 + Argus 同构证据）；可访问性数据行补口；release/63 截图/20k·50k 同数据集 A/B/安装包终验 |
| [18x_GPUI终局审计收口.md](18x-gpui-final-audit-close.md) | 2026-12-10：新一轮三路审计（Tauri 功能面 / Argus 原语 / 性能架构）差距清零、`18t §2.2` 状态回填、全量终验与投产收口 |
| [18y_GPUI全面终态.md](18y-gpui-complete-parity.md) | 2026-12-11：第 20 轮三路审计与 18x §2.3 的 12 项性能长尾清零；Y0–Y6 阶段、全量终验与投产复验 |
| [18z_GPUI内存归因与终态收口.md](18z-gpui-memory-and-final-close.md) | 2026-12-11：第 21 轮三路审计；20k +13MB / 50k 重复运行上浮归因专项；Z0–Z5 阶段与全量终验 |
| [18aa_GPUI残余清零与终验复采.md](18aa-gpui-residual-close.md) | 2026-12-12：第 22 轮——18z §7 代码残余 R1（状态筛选多选连选）/R2（同步全量比对提示）/R3（菜单 opening_size 落位）清零；双路审计与全量终验 |
| [18ab_GPUI全面替代判据审计.md](18ab-gpui-total-replacement-audit.md) | 2026-12-12：用户 8 条「真正对齐」判据逐条盘点——100k 硬截断解除与描述搜索修复、隐藏 5 分钟/唤醒/心跳实测、Windows UIA 与 IME 实测、Tauri A/B、安装器宿主边界与 CI 现状 |
| [18ac_GPUI对标检查报告与第28轮收口.md](18ac-gpui-parity-cycle-report.md) | 2026-12-13：第 28 轮——三路审计定档、P0/P1 清零、对齐度自动化校验机制与全量终验 |
| [18ad_GPUI第29轮对标收口.md](18ad-gpui-parity-round29.md) | 2026-12-13/14：第 29 轮——标题栏窗口置顶钮（Win32 + 持久化 + 探针）、分段图标 tooltip/换页 epoch、Argus 原语几何 11 项修复与 Tauri 功能面 12 项复核登记 |
| [18ae_GPUI第30轮收口.md](18ae-gpui-round30.md) | 2026-12-14：第 30 轮——日历滚轮 24px/150ms 口径、项目回顾「每天」档、明文 HTTP 警告、状态栏字号自适应、节假日逐日清单与范围进度；热力图提示/托盘提示复核关闭 |
| [18af_GPUI第31轮收口.md](18af-gpui-round31.md) | 2026-12-14：第 31 轮——云端孤儿附件逐项多选、选择浮层关闭从当前入场姿态收场、表格表级单一 Tab 停靠、退出前同步遮罩、托盘快加聚焦、DEV 播种两段确认、侧栏自绘滚动条与让位 |
| [18ag_GPUI第32轮收口.md](18ag-gpui-round32.md) | 2026-12-15：第 32 轮——对话框共享遮罩 167ms 双向/合成层、子菜单滚动跟随、选择浮层焦点留在触发钮、控件焦点 0.7 透明度、标题栏搜索视口居中与整条拖动、折叠栏/版本徽标/侧栏握把、提醒 chip 时刻与红态、快捷日期日期级/时间级语义、Tauri 功能长尾 8 项 |
| [18ah_GPUI第33轮收口.md](18ah-gpui-round33.md) | 2026-12-15：第 33 轮——对话框出入场姿态从当前进度续播（96%↔100%）、锁定态清除同步密码缓存、页签动作组间距对齐 Argus；列表 j/k 导航、Input Esc 传播、设置卡分组三项复核关闭 |
| [18ai_GPUI第34轮收口.md](18ai-gpui-round34.md) | 2026-12-15：第 34 轮——确认弹层 Enter 焦点安全（P1）、回收站过期清理走 core 守卫、批量完成派生跟踪/移动重排/改期保时刻/逐条容错、页面入场首帧重锚、时间轴块对比度、下拉卡高/子菜单侧别/弹层滚动条；月历叠字复核为非差距 |
| [18aj_GPUI第35轮收口.md](18aj-gpui-round35.md) | 2026-12-15：第 35 轮——gpui-kit 1.0.0 + 官方 gpui 0.3.0 升级收口：应用层恢复滚轮平滑滑行/整页滚轮/滚动条翻页缓动、页面入场首帧 paint 重锚、Mica 遮罩淡变、对话框阴影与描边；cargo audit serde_json 升级、发版文档/对齐门禁补强与全量终验 |
| [19_Rune桌面壳计划.md](19_rune-desktop-plan.md) | 2026-12-11：`apps/desktop-rune` 用 Rune + Rune Kit 复刻桌面端——完成判据 R-O1–R-O8、架构决策 R1–R11、P0–P8 阶段计划、R2 全量端口与 R3 收口批（保存筛选器/标签/模板/数据/冲突/热键/通知/看板拖拽/表格列显隐）、R4 四路审计增量批（事件泵/调度器/keyring/应用内菜单/滚动条/新建抽屉/项目树/键盘/回顾中心/轻提示栈）、功能面/几何/色板基线、依赖源兜底与差异登记 |
| [20_GPUI上游维护与升级策略.md](20_gpui上游维护与升级策略.md) | 2026-12-12 起：GPUI 锁版与升级十步；2026-12-15 更新为 gpui-kit 1.0.0 + 官方 gpui 0.3.0（vendor 补丁集退出构建链、行为差异与 API 边界、安全响应与回滚取证） |
| [21_NSH桌面壳计划.md](21_nsh-desktop-plan.md) | 2026-12-12：`apps/desktop-nsh` 用 Native Shell 0.9 + `nsh/base` 原语层复刻桌面端（2026-12-15 第 13 轮已全量移除 `nsh-miuix`）——完成判据 N-O1–N-O8、数据桥 JSON 路由、布局映射、功能对照与差异登记 |
| [22_三壳对比评估-GPUI-Rune-Tauri-2026-12-15.md](22_三壳对比评估-GPUI-Rune-Tauri-2026-12-15.md) | 2026-12-15/16：GPUI / Rune / Tauri 三维量化对比（UI 表现力 / 功能覆盖 / 运行时性能），19 个细分项、1–10 整数评分与逐项锚点、实测/官方文档依据、分维度对齐判定、P0–P2 计划与 Rune R31–R32 优化执行记录 |
| [23_桌面三壳性能统一基准表-2026-12-15.md](23_桌面三壳性能统一基准表-2026-12-15.md) | 2026-12-15：三壳同一页性能基准（20k/50k/100k 启动、WS/private、空闲 CPU、滚动 p95、包体），含数据集、复跑命令、基线/门禁位置与 N/A 边界 |
| [24_GPUI第36轮缺口收口.md](24_gpui-round36-gap-closure.md) | 2026-12-16：第 36 轮——自绘滚动条补齐 Argus 贴框轨道/轨道内缩/RTL 几何纯函数与单测；设置页对齐 Argus `section_search` 设置项级搜索、结果页、点击定位与 1.8s 缓出高亮；对齐度门禁增原语/搜索锚点 |
| [25_GPUI第37轮工作流与性能长尾.md](25_gpui-round37-workflow-and-residuals.md) | 2026-12-16：第 37 轮——GPUI 主路径工作流回归（任务全生命周期 + 同步配置 + 备份导出/导入）接入 CI 与对齐门禁；周回顾桶就地摘除、详情标签/提醒菜单懒建、保存筛选条件 Rc 共享三处 P2 性能长尾收口 |
| [26_Rune第38轮端到端收口计划.md](26_rune-round38-completion-plan.md) | 2026-12-16：Rune 桌面壳第 38 轮——重复任务完成/批量/完成态新建、子任务转独立任务、设置实体域编辑器与项目删除撤销局部快照 patch；Rune/Rune Kit 最新 rev 追新；设置条件块折叠动效；全门禁与发版链复验 |
| [27_GPUI第38轮日历五档对齐.md](27_gpui-round38-calendar-parity.md) | 2026-12-17：GPUI 第 38 轮——日历五档对齐 Tauri：外层工具栏/开始截止二档/时间轴跨度内嵌、月周头部四动作、月历填满高度与休班/圆点行、右栏 50:50 + 日头/月节/空态、CalendarTaskRow 行版式、年视图 YearOverviewPanel、议程自动定位今天；`weekday_cn` 纯函数与单测、release 20k 性能与几何复验 |
| [28_GPUI第38轮交互缺陷审计修复.md](28_gpui-round38-interaction-defect-fixes.md) | 2026-12-17：GPUI 第 38 轮交互与数据一致性审计修复——命令面板焦点/键盘拦截、模态卡片点击不冒泡、快速添加创建后容错清理与相对提醒/按钮/Esc/独立标签 chip、贪睡锚点与删失败容错、三态弹层焦点/Esc/滚动、Logbook 行高与矩阵/日历缓存、多选收敛与 Shift 替换、工具栏筛选门控、详情进度钳制、逾期顺延容错、新建抽屉持续间隔档、容量阈值/时长格式/Space 行为 |
| [29_GPUI第39轮端到端审计修复.md](29_gpui-round39-audit-fixes.md) | 2026-12-17：GPUI 第 39 轮端到端审计修复——设置页全窗模态/焦点归还/Esc 拦截/快捷键隔离、同步表单回填、异步结果重绘、备份导出错误如实提示、CSV/模板/主密码下限与破坏性确认 5s 冷静期；详情写后刷新、日历开始日期拖拽、矩阵点击开详情、已完成沉尾/近7天边界/计划内排序/状态筛选/草稿脏判定；表格跨时刷新、任务派生缓存释放、滑行表与侧栏测量有界、统计切年清旧数据、项目编辑浮层 O(P)；146 纯逻辑、release 构建/几何/20k 探针与模态 Esc 截图证据 |
| [30_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-17.md](30_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-17.md) | 2026-12-17：GPUI / Rune / NSH / Tauri 四框架系统性对比评估——在 docs/22 的 19 项 1–10 锚点上加入 NSH 第四壳；完整评分表、逐项证据/证据等级、分维度对齐判定、四壳适用场景、P0–P2 优化计划与未验证边界（NSH 性能按旧包/缺失指标如实标注） |
| [31_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-18.md](31_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-18.md) | 2026-12-18：四框架对比评估更新版——19 项逐项权重（总和 100%）与 100 分制折算、填写说明/维度定义/权重依据/评分结果四模块、总评表（GPUI 88.0 > Tauri 84.2 > Rune 82.0 > NSH 69.0）、2026-12-18 证据刷新（Rune R42 CpuPainter 回退、NSH 0.10 Mica/虚拟化/33 用例/32.3MB 包）、逐项依据、两类框架最优场景与 P0–P2 优化计划 |
| [32_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-19.md](32_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-19.md) | 2026-12-19：四框架对比评估更新版——沿用 19 项权重与 100 分制四模块；刷新 Rune R44/R45（100k 167ms/227.9MB、900×600/高 DPI 零 Escape、179 用例）、NSH 第 16–18 轮（五档日历/时间轴/分诊/周回顾/Logbook/命令面板、67×2 用例、32.7MB zip）、GPUI Apple 风格提交与 Tauri 基线；总评表（GPUI 88.0 > Tauri 84.2 > Rune 83.1 > NSH 71.8）+ §4.8 执行回填（Tauri 转参考归档、desktop 更名 desktop-tauri、CI 恢复、NSH 20k/50k 探针与视图窗口化、Rune UI 细节优化、OSS 口径修正）、逐项依据、最优场景与计划表 |
| [33_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md](33_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md) | 2026-12-20：四框架对比评估最新版——沿用 19 项权重与 100 分制四模块，刷新 Rune R48（204×2、parity 123、20k 86–94ms/WS 133.5MB、100k 93ms/220.3MB、交互 tapBoard 12.9ms）、NSH 第 21 轮续（语义缺口闭环、探针修正后 20k/50k/100k 读数、71/71×2、zip 32.7MB、几何 9/10 纳入）、GPUI d333daa 与 Tauri 参考基线；按严格阈值复算总评（GPUI 88.00 > Tauri 84.20 参考 > Rune 83.00 > NSH 78.00）、逐项依据、分维度结论、两类框架适用场景与剩余 P0–P2 优化计划表 |
| [34_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md](34_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md) | 2026-12-20 R49 复评：Rune R49（209×2、20k 65ms/WS 93.8MB、50k 120.4MB、100k 164.7MB、交互 p95 ≤6.1ms、release 75.2MiB）与 GPUI 第 39 轮读数刷新；校正 GPUI P4 为 9（第 39 轮 idle 0.062 中位，baseline 仍为旧值）、Rune P2 为 10（20k WS 93.8MB ≤100MB）；按 19 项权重重算总评 **GPUI 87.50 > Rune 84.20 = Tauri 84.20（参考）> NSH 78.00**，含四模块、逐项依据、分维度结论、两类框架适用场景与更新计划表；并登记 GPUI baseline 漂移待修项 |
| [35_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md](35_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md) | 2026-12-21 R50 复评与 R51 落地：纳入 Rune R50（214×2、GPU/Mica 默认 20k 86ms/125.2MB、CPU 回退 96.4MB、交互 p95 ≤7.981ms、present p95 26.692ms、100k 193MB/100001 行、NSIS 19.85MiB、主题预设/3s 冷静期/键集分页/跨壳 token）证据；Rune U3 7→8、P2 10→9、P3 7→8，总评 **GPUI 87.50 > Rune 84.50 > Tauri 84.20（参考）> NSH 78.00**；R51 逐节点落地矩阵对齐、统计空态/今日条、批量状态与撤销/尾序、搜索/更新、Kit 解析态/减少动效/无障碍、归档/同步/日历/提醒/安全确认，终验 228×2、`RUNE_GATE_OK（20 项）` 与截图目检 |
| [36_rune-gpui-optimization-2026-12-21.md](36_rune-gpui-optimization-2026-12-21.md) | 2026-12-21 R52 / G52 连续优化计划与第七十三轮执行汇总：Rune UI/功能补齐与样式审计 42/42、跨壳偏好镜像；GPUI 托盘事件驱动 + release 20k 复采（idle 0.47%，阈值回 1.0%）、`--record-probe`；NSH 0.1.5 重打包与产物清单、首屏快照键集分页 200k、样式审计 22/22；跨壳窗口基线/产物审计脚本及宿主边界登记（GPUI P4 新证据 10 档注记） |
| [37_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md](37_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-21.md) | 2026-12-21 第七十四轮最新产物/代码复评：核验 HEAD `3b0ffcff` + 0.1.5/build 11（GPUI release 59.8MiB、NSH exe 54,386,176B/zip 32,760,506B、Rune 0.1.5 未重打）；复跑 12 门禁；GPUI P4 9→10（idle 0.47%）、NSH P6 8→9（键集分页 200k），总评 **GPUI 88.00 > Rune 84.50 > Tauri 84.20（参考）> NSH 78.50**；四模块、19 项依据、两类框架适用场景与剩余优化计划表 |
| [38_rune-end-to-end-delivery-2026-12-22.md](38_rune-end-to-end-delivery-2026-12-22.md) | 2026-12-22 R53 端到端全流程交付：Rune/Rune Kit 追新至互联网最新 dev `4093099a`（含 SVG/ICC/BlurAtlas 等性能提交）；三阶段 12 节点全部落地——云端孤儿附件逐项勾选、字体族跨壳对齐（`Family::intern` 无锁热路径）、DEV 测试数据区、900×600 × 字号档 0/2/4 零 Escape 矩阵、设置搜索缓存、`rune-style-audit` 48/48；`cargo test --lib` **245 passed ×2**、八门禁全绿、提交链逐节点推送 |
| [38b_gpui-nsh-e2e-2026-12-22.md](38b_gpui-nsh-e2e-2026-12-22.md) | 2026-12-22 第七十五轮 GPUI / NSH 端到端全流程开发：最新 gpui-kit 1.1.0（gpui 0.3.0）与 nsh nightly `31e5a00` 追新；功能对齐（NSH 快照计数/右键菜单/全局快加/撤销栈/键盘分诊/系统集成，GPUI 按审计补齐）→ UI 优化（GPUI 5 套主题预设与共享偏好、两壳视觉打磨）→ 性能优化（NSH 虚拟化/可交互首帧与滚动 p95 探针、GPUI 50k/100k/hidden/wake 复采）|
| [39_rune-e2e-r54-2026-12-22.md](39_rune-e2e-r54-2026-12-22.md) | 2026-12-22 R54 Rune 端到端全流程交付：Rune/Rune Kit 终验前追新至互联网最新 dev `f4b57769`（自旧 pin +96 性能/修复提交）；功能对齐（项目候选全量/项目菜单确认、快捷键同源分组、sRGB 色值/乐观缓存、提醒/CSV/备份/日历/统计/搜索/命令面板长尾）→ UI 优化（大字号月历/日期卡/设置行/手册行响应式、折叠/reduced-motion 生命周期）→ 性能优化（分组折叠快路径、时间轴按日分桶、年视图计数缓存、同步卡状态缓存、搜索命中 Rc）；`cargo test --lib` **266 passed ×2**、`rune-style-audit` 54/54、八门禁全绿、生产 release 与真窗探针留证；逐节点提交推送 main |
| [40_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-22.md](40_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-22.md) | 2026-12-22 第七十六轮最新产物/代码复评：核验 HEAD `67358477` + 0.1.5/build 11；纳入 GPUI gpui-kit 1.1.0 / 5 主题预设 / 12-22 复采（20k 441ms/89.1MB/0.515ms、100k 149.6MB）、Rune R53/R54（字体族/云端孤儿/项目候选全量/快捷键同源/性能缓存，266×2、style audit 54/54、parity 127/34/12）、NSH 第 26 节（nsh 31e5a00、QuickAdd/撤销栈/虚拟化/perf 探针，76/76、style 27/27、parity 133/28/8）；按可交互首帧 980ms/稳态 131.2MB 校正 NSH P1/P2；复跑门禁并披露 GPUI/NSH 现存产物陈旧边界；总评 **GPUI 90.10 > Rune 84.90 > Tauri 84.20（参考）> NSH 76.70**；四模块、19 项依据、两类框架适用场景与优化计划表 |
| [41_rune-r55-full-score-2026-12-23.md](41_rune-r55-full-score-2026-12-23.md) | 2026-12-23 Rune R55 满分冲刺复评：新增 354 场景高 DPI/主题/弹层零 Escape 矩阵并修 12 类真实布局溢出；UIA+中文 IME 实测（`你好`/`IME_OK`）；跨壳 6 能力接入（共享 127→133，白名单 34→28 / 12→11）；AUMID 守卫；0.1.5 NSIS 重打（16.94MiB）+ `panic=abort` 使 exe 76.16→54.45MiB；诚实披露上游 pin 内存回归（P2 7 / P6 8）→ 总分 **84.90 → 87.30** |
| [42_gpui-full-score-2026-12-23.md](42_gpui-full-score-2026-12-23.md) | 2026-12-23 GPUI 满分冲刺复评：高 DPI/主题/字号矩阵（29,400 纯逻辑组合 + 真实 175% 62 场景）、字体家族接线、亮度对比度择优、ORBIT_THEME 覆写修复；风格审计 99/99、到屏 E2E 21 步×2、视觉基线 6 场景 dHash×2、UIA/IME 实测；修复事件泵 Tokio panic/弹层焦点/Esc 归还；F1 接入 5 能力（共享 137/24/12）；0.1.5 release 36.15MiB + NSIS 9.83MiB；性能复采 20k 487ms/97.2MB/0.404ms；总评 **90.10 → 93.00** |
| [43_three-shell-r56-full-score-2026-12-23.md](43_three-shell-r56-full-score-2026-12-23.md) | 2026-12-23 R56 三壳满分冲刺续轮复评：core 新增 0004 `updated_at` 键集索引（20k 快照查询 601→108ms）；NSH 76.70→**83.60**（跨壳几何 10/10 + 98 场景矩阵 + 时间轴跨零点 + 共享偏好 20 键 + Windows 凭据库 + 集成探针 + Inno Setup 安装器 23.4MB + 首屏 628ms/WS 129.3MB）；Rune 87.30→**87.90**（thin LTO exe 54.79MB、20k WS 173–176MB 落 P2 8）；GPUI 93.00→**93.60**（独立测试数据分区 14 个、13 类全映射） |
| [44_three-shell-r57-full-score-2026-12-23.md](44_three-shell-r57-full-score-2026-12-23.md) | 2026-12-23 R57 三壳满分冲刺续轮复评：NSH 83.60→**85.50**（首屏紧凑列式快照 + 首屏静默换值：interactiveMs 中位 ~580ms/最优 537ms 落 P1 8；滚动更新成本 p95 **0.02ms** → P3 9；Dialog/菜单动效守卫 → U3 8；ISCC 默认路径修复 + lzma2/ultra64 安装器 22.05MiB）；Rune 87.90→**89.40**（Logbook 独立非交互日头对齐 Tauri/GPUI、269 单测、style audit 61/61；present_probe p95 **24.024ms** → U3 9；perf_interact update p95 **0.136–3.928ms** → P3 9）；GPUI 93.60→**94.10**（列表投影零克隆，100k WS 152–187→**133–141MB** 落 P6 10，20k 92–96MB） |
| [45_gpui-r58-e2e-delivery-2026-12-24.md](45_gpui-r58-e2e-delivery-2026-12-24.md) | 2026-12-24 R58 GPUI 端到端交付：main/最新 gpui 0.3.0 + gpui-kit 1.1.0 核查；阶段一功能对齐（版本真值/排序 API 138·23·12/首屏索引/Ctrl+0/日期步进/Ctrl+Z 让位/新建清理/筛选器 6 窗口/描述 5000/标签管理改色取消）；阶段二 UI（Enter/Space 止冒泡/表格空态/矩阵暗色语义色/拖拽收尾/侧栏宽度/日期弹层）；阶段三 `present-probe` 特性 + `present_p95_ms`/`frame_p95_ms`（0.57/6.27ms）门禁 14 项、style audit 100/100、启动/帧/投影/undo 优化；156/6/3 ×2、e2e 21×2、几何/视觉/门禁全绿；exe 36.19MiB + NSIS 9.84MiB |
| [46_gpui-r59-e2e-delivery-2026-12-24.md](46_gpui-r59-e2e-delivery-2026-12-24.md) | 2026-12-24 R59 GPUI 端到端交付：三路审计（功能 8 / UI 10 / 性能 8）；阶段一功能对齐（两步测试数据确认+3s 冷静、提醒默认间隔、开始日期零点、活动历史全集、提醒快捷档）；阶段二 UI（勾选止冒泡/搜索点击/命令面板归还焦点/根 Esc 优先/详情选择器根 overlay/rail switch_page/弹层焦点闭环/无障碍名）；阶段三性能（quick_counts 单遍、stats 单遍、contains_ci 零分配、设置路径/env 缓存、字体缓存、due 标签偏移复用）；162/3/6 ×2、e2e 21/21、几何/视觉/全部门禁绿；20k 首帧 553/585ms、WS 91–92.2MB、render max 23.9–26.9ms；exe 36.21MiB + NSIS 9.85MiB；F6 长尾如实登记 |
| [47_nsh-r77-e2e-2026-12-24.md](47_nsh-r77-e2e-2026-12-24.md) | 2026-12-24 NSH 第 77 轮端到端交付：最新 nsh nightly `a6ab419`（0.11.0）+ `nsh-core = "=0.11.0"`；三阶段——功能对齐（活动历史详情格式化、快捷日期/时间与提醒相对档、开始日期纯日期语义+新建默认今天、测试数据两步确认、筛选器健壮性）→ UI 优化（可换行历史行、菜单提示行、短窗守卫、交互动效）→ 性能优化（筛选/排序热路径、20k 探针复采）与全量打包/冒烟/门禁 |
| [62_nsh-r78-e2e-2026-12-25.md](62_nsh-r78-e2e-2026-12-25.md) | 2026-12-25 NSH 第 78 轮端到端交付：最新 nsh nightly `b57d470`（0.11.0）+ `nsh-core = "=0.11.0"`；三阶段——功能对齐（列表状态/优先级筛选与开始日期排序、看板标签/截止分组与列内完成/提醒、同步冲突 diff/切换/确认、同步生命周期与标题栏状态钮、KeyMismatch 恢复、新建任务提醒选择器/描述 Markdown 双态、QuickAdd 内联控件、附件立即同步/Ctrl+V/缩略图/删除确认）→ UI 优化（统一组件语言、焦点键盘与短窗守卫、细节清理）→ 性能优化（列表/看板/筛选热路径、缩略图有界缓存、20k 探针复采）与全量打包/冒烟/门禁 |
| [48_gpui-r60-e2e-2026-12-24.md](48_gpui-r60-e2e-2026-12-24.md) | 2026-12-24 R60 GPUI 端到端交付：F6 功能长尾收口（DatePicker 年月/滚轮/纯日期、提醒日历选择器、重复结束日+下次预览、新建描述 Markdown 双态+5000、筛选器日期选择器、新建提醒结束时预设）→ UI 细节与无障碍 → 性能（Markdown 解析缓存、月历 42 格预计算）；166/3/6 ×2、e2e 21/21 ×2、几何/视觉/全门禁绿；20k 首帧 526–532ms、WS 92.1–92.4MB、render p95 0.35–0.44ms；exe 36.30MiB + NSIS 9.86MiB |
| [49_gpui-r61-performance-ui-2026-12-24.md](49_gpui-r61-performance-ui-2026-12-24.md) | 2026-12-24 R61 GPUI 综合冲刺（UI 表现力/功能覆盖/运行时性能）：详情描述悬浮预览（同 Tauri `DescriptionPreviewHover`）+ 拖拽落点外残留清理 + 详情头部/复选框/标题无障碍键盘焦点；7 日分桶本地日界预计算消除首帧长帧（release `render max` 22.4/24.0→2.7/9.3ms，约 3.9×）、`contains_ci` 零分配快路径（debug 搜索投影约 2.2×）、`load_snapshot` 查询并发、帧级时钟与描述去每帧克隆；171/3/6 ×2、e2e 21/21 ×2、geometry/visual/全门禁绿色；exe 36.32MiB + NSIS 9.87MiB |
| [50_gpui-r62-snapshot-fast-path.md](50_gpui-r62-snapshot-fast-path.md) | 2026-12-24 R62（切片 1）GPUI 首屏快照高速只读通道：`lock_handle()` 借池连接原始 `sqlite3*` 句柄 + 固定列序下标解码（任务 19 列 + 标签投影），失败回落通用 sqlx 通道；`boot_dir` 413.8→88.9ms（4.65×）、`load_snapshot` 259.9–287.8→61.7–65.3ms（4.2×）、release 启动 trace 查询 308→52–65ms；999/171/3/6 测试与全门禁绿 |
| [51_gpui-r62-date-display-parity.md](51_gpui-r62-date-display-parity.md) | 2026-12-24 R62（切片 2）GPUI 日期/时间展示口径对齐 Tauri 规格：表格开始/截止 ±15 天相对文案 + 截断悬浮完整日期、详情/新建 `yyyy-MM-dd` / `yyyy-MM-dd HH:mm`、评论相对时间 <7 天、历史绝对时间、看板截止 tooltip；172 测试与 geometry/visual/e2e/静态门禁全绿 |
| [52_gpui-r62-search-highlight.md](52_gpui-r62-search-highlight.md) | 2026-12-24 R62（切片 3）GPUI 全局搜索关键词高亮与选中指示条：`logic::highlight_ranges` 大小写不敏感/Unicode 安全区间、标题与副标题强调色高亮、选中行 2px 左缘指示条；pure_logic 173 与 debug 实机/geometry/visual/e2e/静态门禁全绿 |
| [53_gpui-r62-a11y-sidebar-rows.md](53_gpui-r62-a11y-sidebar-rows.md) | 2026-12-24 R62（切片 4）GPUI 侧栏项目行与任务行动作无障碍/悬浮提示对齐：项目行 role/aria/键盘选中、折叠箭头 aria_expanded、待回顾徽标、标题全名 tooltip、列表/表格行尾动作 aria+提示；KimiCU UIA 树核对通过 |
| [54_gpui-r62-list-filter-highlight.md](54_gpui-r62-list-filter-highlight.md) | 2026-12-24 R62（切片 5）GPUI 页头列表过滤关键词高亮：高亮文本上收 `widgets::highlighted_text` 原语（搜索浮层与列表行共用），命中强调色+浅底+半粗、未命中零 styled runs；KimiCU 实机目检「读书」过滤高亮通过 |
| [55_gpui-r62-command-palette-highlight.md](55_gpui-r62-command-palette-highlight.md) | 2026-12-24 R62（切片 6）GPUI 命令面板关键词高亮与选中指示条：复用 `widgets::highlighted_text` 原语、选中行 2px 左缘强调条；KimiCU 实机 Ctrl+P「视图」目检与 geometry/visual/e2e/静态门禁全绿 |
| [56_gpui-r62-release-closeout.md](56_gpui-r62-release-closeout.md) | 2026-12-24 R62 收口：六切片提交链、release exe 38,177,280B + NSIS 10,360,899B 重打、20k perf-probe（first_frame 558/591ms、ws 96.8/97.0MB、render max 2.16/4.15ms、idle 0.016/0s）与 release 启动 trace / e2e / geometry / visual 复验 |
| [57_gpui-r63-hover-affordance.md](57_gpui-r63-hover-affordance.md) | 2026-12-24 R63（切片 1）GPUI 看板卡片 `shadow-sm/hover:shadow-md` 阴影层次与日历翻页/翻年按钮 aria_label + 悬浮提示；geometry/visual/e2e/静态门禁验证 |
| [58_gpui-r63-detail-a11y.md](58_gpui-r63-detail-a11y.md) | 2026-12-24 R63（切片 2）GPUI 详情抽屉图标动作无障碍名补齐：行内删除/复制描述/附件添加删除/子任务三枚图标钮 aria_label；e2e/geometry/静态门禁全绿 |
| [59_gpui-r63-snapshot-decode-micro.md](59_gpui-r63-snapshot-decode-micro.md) | 2026-12-24 R63（切片 3）快照快通道非空列直读微优化：免去 NOT NULL 列逐列 column_type 调用、可空列保留 NULL 判定、删除未用辅助；3 单测等价通过，release 采样受宿主抖动不宣称收益 |
| [60_gpui-r64-three-line-upgrade.md](60_gpui-r64-three-line-upgrade.md) | 2026-12-25 R64 GPUI 三线跃升：性能记分板 → 本地增量补丁/启动预取（写刷新 16,620×/52,167×，80B）→ 减弱动效设置与动效/骨架原语 → Logbook 2.0 与无障碍残项；release 100k 稳态 157.9→143.8MB，e2e/visual/geometry 全绿 |
| [61_gpui-r65-e2e-three-phase.md](61_gpui-r65-e2e-three-phase.md) | 2026-12-25 R65 GPUI 端到端三阶段：功能对齐（回收站/统计语义 + 审计十项缺口收口）→ UI 优化（空态/时间轴空态/焦点环补齐）→ 性能优化（重复完成/复制/归档/拖拽本地补丁 + 统计聚合单遍化+原始句柄直读+结果缓存）；pure_logic 182 / workflow 4 / e2e 21 / visual 6 全绿 |
| [63_gpui-r66-1000x-upgrade.md](63_gpui-r66-1000x-upgrade.md) | 2026-12-25 R66 GPUI 三线升级：O(1) 本地写路径（100k 本地删除 69,178×）→ 写后统计增量聚合/摘要/缓存（1,524–292,052×、分配 0B）→ 三档界面密度 + 自动 FLIP + 视图切换揭示 → 批量标签/批量复制/搜索行内完成删除；每步独立分支提交合并 main |
| [64_gpui-r67-1000x-upgrade-2.md](64_gpui-r67-1000x-upgrade-2.md) | 2026-12-25 R67 GPUI 三线再升级：视图零拷贝派生（绑定 29,662×/212,345×）→ 内存关键词倒排索引（查询 4,165×/22,168×）→ 弹簧/方向转场与完成反馈（style audit 108/108、pure_logic 190）→ 命令面板 2.0（模糊匹配、跨会话记忆、35 命令与设置分区直达）；每步独立分支提交合并 main |
| [65_gpui-r68-e2e-delivery.md](65_gpui-r68-e2e-delivery.md) | 2026-12-26 R68 GPUI 端到端三阶段：功能对齐（今日条提示/容量语义 + Tauri↔GPUI 88 条文案差集逐条归因）→ UI 优化（月历溢出自适应/侧栏分诊悬浮/进度线提示/窄窗详情覆盖抽屉，视觉基线脚本重录）→ 性能优化（搜索索引 u32 槽位压缩：100k 内存 19.39→10.48MB、构建 196→101ms、查询 19,345×）；pure_logic 193 / workflow 4 / geometry OK / visual 6/6 / e2e 21/21 |
| [66_nsh-r79-e2e-2026-12-26.md](66_nsh-r79-e2e-2026-12-26.md) | 2026-12-26 NSH 第 79 轮端到端交付：最新 nsh nightly `d5c9c3c`（0.11.0，需 Rust 1.99.1 + 应用目录执行）；三阶段——功能对齐（回收站安全/撤销、任意本地备份导入与云端 schema 强制恢复、同步/导出安全、批量条补齐、详情子行为、提醒队列、写入可靠性与一致性、规划今天）→ UI 优化（看板/矩阵收口、月历可达性、列表/表格信息密度与日期、对比度与键盘焦点、标题栏/侧栏细节）→ 性能优化（刷新合并、附件缩略图、渲染热路径、20k 探针复采）与全量打包/冒烟/门禁 |
| [67_nsh-r80-e2e-2026-12-26.md](67_nsh-r80-e2e-2026-12-26.md) | 2026-12-26 NSH 第 80 轮端到端交付：最新 nsh nightly `0.11.1 (64ccb79)` + `nsh-core = "=0.11.1"`；三阶段——功能对齐（保存筛选器完整工作流、描述悬停预览延迟档、诊断/关于运行时信息）→ UI 优化（表格/四象限批量入口与页头、筛选行微交互、关于/诊断层级与响应式）→ 性能优化（节假日 O(1) 索引、搜索小写索引复用、启动偏好并行、20k 探针复采）与全量打包/冒烟/门禁 |
| [68_nsh-r81-e2e-2026-12-27.md](68_nsh-r81-e2e-2026-12-27.md) | 2026-12-27 NSH 第 81 轮端到端交付：最新 nsh nightly `0.11.1 (64ccb79)` + `nsh-core = "=0.11.1"`；三阶段——功能对齐（日历设置缓存与年检闭环、更新失败兜底下载链接、自定义主题编辑）→ UI 优化（日历右键/可达性/DST、窄窗 Ctrl+F 与导航角色、标题 tooltip 与附件竞态）→ 性能优化（批量单请求、日历渲染热路径、关系搜索/侧栏/选中 O(n) 收敛、20k 探针复采）与全量打包/冒烟/门禁 |
| [69_gpui-r69-e2e-2026-12-27.md](69_gpui-r69-e2e-2026-12-27.md) | 2026-12-27 GPUI R69 端到端三阶段：基线接管 Arke 双色板/布局重构（浅色飞书 / 深色 Linear）→ 功能对齐（视图选项 10 槽位键盘闭环、详情栏 22% 默认宽、门禁/探针新规格、Tauri 功能复核）→ UI 优化（120ms 退场、2px 内描边焦点环、窄窗视图切换收起、26px 安静动作钮、空态 32/15/12、visual 重录 6/6）→ 性能优化（ListRow 装箱 100k 投影分配 −55.2%、GramHasher 索引查询 −34.8%、后台请求泵、20k 探针 674ms/96.7MB/idle 0.62%/render p95 0.437ms）；pure_logic 199 / workflow 4 / ui_behavior 6 / geometry OK ×2 / visual 6/6 / e2e 21/21 |
| [70_gpui-r70-three-line-upgrade-2026-12-27.md](70_gpui-r70-three-line-upgrade-2026-12-27.md) | 2026-12-27 GPUI R70 三线再升级：功能覆盖（全局搜索 2.0 分类过滤/跨会话最近搜索/列表查看全部）→ UI 表现力（搜索/命令面板浮起投影、加载骨架、规范空态、分类滑块动效）→ 运行时性能（标签反查索引 + 候选集投影，`labelFilterSpeedup` 20k 47,190× / 100k 309,966×、100k 投影 3,232×，全部既有 ≥1000× 门禁保持）；pure_logic 203 / style 122/122 / geometry OK ×2 / e2e 21/21 / visual 基线宿主 DPI 不匹配如实登记 |
| [71_rune-r58-e2e-2026-12-28.md](71_rune-r58-e2e-2026-12-28.md) | 2026-12-28 Rune R58 端到端三阶段：最新 rune/rune-kit dev `ea6b329c`（+1012 提交）；功能对齐 GPUI（底部悬浮快速添加 + 标题并入工具行、搜索 2.0 分类/最近/高亮/查看全部/行内动作、命令面板 2.0 模糊/最近/设置直达、详情与批量复制、界面密度三档/减少动效三态、Logbook 2.0）→ UI 优化（搜索骨架、列表关键词高亮、窄窗详情覆盖、样式审计 68/68）→ 性能优化（标签反查索引、快加解析单条缓存、最新上游探针复采与生产 release）；`cargo test --lib` 281 passed ×2 |
| [72_rune-nsh-gpui-parity-2026-12-29.md](72_rune-nsh-gpui-parity-2026-12-29.md) | 2026-12-29 Rune / NSH 对齐 GPUI 视觉真值 + 两壳追新：令牌/色板 Arke（Feishu 浅色 / Linear 深色）→ Rune 壳层（标题栏 48/搜索 30%·280–480/caption 32×32、平面侧栏 248·52、纸面 gap4 r8、撤状态栏页签）与 NSH 壳层（纸面卡片、撤 StatusBar/BottomNav、侧栏常驻、设置导航 208）→ 设置 14 分区（新增「测试数据」）与 Rune 设置页 GPUI 外壳 → 表格 5 列 + 尾部 160 重写 → 门禁重写（cross-shell-geometry 38+48、rune-style-audit 129、nsh-style-audit 76、ui-entry-parity 14/14/14）→ Rune dev `3a1c368d` / NSH nightly `5bed94a`；Rune 281 passed ×2、NSH 164/164、门禁全绿 |
| [73_gpui-r71-three-line-upgrade-2026-12-29.md](73_gpui-r71-three-line-upgrade-2026-12-29.md) | 2026-12-29 GPUI R71 端到端：`gpui-kit 1.2.0` 追新（`gpui 0.3.0` 最新）→ 功能对齐审计 + 缓存标题栏丢 `WindowControlArea` 命中修复 + 列表隐藏快捷钮 Tab 焦点 → UI 优化（列表元信息收缩/表格列宽/详情标题三行/Logbook 标签自适应/行焦点环，10 场景截图目检）→ 渲染热路径 `SharedString` 共享映射与只取前 2 标签 → `pure_logic` 221 / `workflow` 4 / `ui_behavior` 11 / style 126/126 / parity-report 14/14 / scorecard+gpui-gate 全绿 |
| [74_rune-1000x-upgrade.md](74_rune-1000x-upgrade.md) | 2026-12-29 Rune 三线 1000× 升级：步骤一本地写路径 O(1)/增量计数/基线行刷新（100k localPatch 1,840× / localDelete 7,216× / summary 298,127× / taskRef 12.8M×）→ 步骤二槽位化关键词倒排索引 + 统计写后增量（search 4,224×/37,958×、stats 1,544×/22,204×、stats alloc 7.99M×）→ 步骤三弹簧/方向转场与完成反馈（style-audit 137/137）→ 步骤四视图选项浮层键盘闭环（141/141）；`cargo test --lib` 293 passed ×2；`rune-scorecard --gate/--self-test` 全绿 |
| [75_gpui-r72-three-line-upgrade-2026-12-30.md](75_gpui-r72-three-line-upgrade-2026-12-30.md) | 2026-12-30 GPUI R72 三线 1000× 升级：步骤一运行时性能（项目/未分组反查索引 + 投影热路径去 chrono：projectFilter 20k 16,320× / 100k 87,308×、100k 投影 6,284×、标签投影 8,870×）→ 步骤二功能覆盖（列表关键词拼音全拼/首字母 + 勾选框 Shift 区间多选）→ 步骤三 UI 表现力（跨视图完成反馈 + 详情/设置切换轻过渡）；每步独立分支提交 `--no-ff` 合入 main 推送；pure_logic 235 / workflow 4 / ui_behavior 29 / style 128/128 / scorecard+gpui-gate 全绿 |
| [76_three-shell-gpui-parity-plan.md](76_three-shell-gpui-parity-plan.md) | 2026-12-30 起 Rune / NSH 全量 1:1 复刻 GPUI 的唯一施工计划与对照台账：W0 锁 GPUI `127a20cf`、Rune dev `6346b81f`、NSH nightly `152dd30`，校准设置 13 分区 + 独立关于 4 标签，新增 `three-shell-parity` 基线门禁（25/25 + 自检 6/6）与三壳 8 场景截图/布局树基线（`three-shell-visual-parity` 21 项 + 自检 4/4）；W1 完成（NSH 默认全部任务、置顶钮/真实品牌图/标题栏图标、侧栏顺序/回顾/筛选器/项目图标、外观字体系/密度/减弱动效、关于 208 左导航+4 标签、Ctrl+F，165/165）；W2 起（NSH 表格密度行高 24/32/40；逐项登记壳层/视图/弹层/设置/关于/动效/性能差距与 W1–W7 切片 |
| [77_gpui-r73-e2e-2026-12-31.md](77_gpui-r73-e2e-2026-12-31.md) | 2026-12-31 GPUI R73 端到端全流程：主线同步与最新技术栈核验（gpui 0.3.0 / gpui-kit 1.2.0 线上最新）→ 功能对齐（每日摘要时刻双下拉/附件提示/托盘菜单/placeholder）→ UI 优化（表格最小宽 860 横向滚动修叠字、页头标题溢出保护、分隔条/归档行/link_button 键盘可达、motion::BASE 180ms）→ 性能优化（高亮 ASCII 快路径 + 非 ASCII 去逐字符 Vec、标签两槽零分配、多选按选中数收敛、now_ms SystemTime 快路径、行缓存单趟；scorecard 新门禁 14.7–23.5× / 43.9×）；pure_logic 237 / workflow 4 / ui_behavior 29 ×2、style 129/129 ×2、release exe 39,233,536 B、geometry OK ×2 |
| [78_gpui-r74-motion-audit-2026-12-31.md](78_gpui-r74-motion-audit-2026-12-31.md) | 2026-12-31 GPUI R74 核心交互走查与动效体系修正：真实鼠标注入 + debug 构建走查点击/悬停/滚动/切换/表单/加载/弹窗/响应式/过渡（1280×832 与 900×600 最小窗）；修正弹簧二次套用（9 处 280ms 压成 ~150ms 空转）、错峰揭示二次缓动（~40% 时长播完）、菜单/提示/对话框/Toast 入场姿态与日历密度档硬切；pure_logic 237（新增 R74 姿态/单次弹簧/错峰线性时钟断言，1 条主密码用例为本机 SQLite 新建库环境项）、ui_behavior 29、style 129→133/133、gpui-gate/parity/entry/parity-report 全绿；debug exe 89,188,352 B |
| [79_gpui-r75-motion-exit-audit-2026-12-31.md](79_gpui-r75-motion-exit-audit-2026-12-31.md) | 2026-12-31 GPUI R75 浮层非阻塞退场与 Toast 平滑重排深化：命令面板/全局搜索/新建抽屉 120ms 纯静态残影退场（`overlay_exit_pose` + 零 hitbox `render_exit_ghost`）与交互立即释放、`leave_seq` 防重开定时器竞态；Toast 精确 120ms 移除 + 实测高度负下边距连续槽位收起（去 167ms/空盒延迟跳位/退场卡交互与双动画）；减少动效零残影与 `cx.set_reduce_motion` 同步；修正 R74「SQLite 必败 / SendInput 键盘不可达」环境结论（CREATE_NO_WINDOW/TOPMOST/内部焦点/低频 UIA、PrintWindow 抓帧）；pure_logic 240 / workflow 4 / ui_behavior 31 全绿、style 137/137、onset 退场 4–5 步收敛 0.0、900×600 与字号 4 溢出 0 |
| [80_gpui-r76-secondary-modal-motion-2026-12-31.md](80_gpui-r76-secondary-modal-motion-2026-12-31.md) | 2026-12-31 GPUI R76 二级模态弹层统一进出场与切换轻过渡：日期选择器/标签管理/保存筛选器/规划今天/项目回顾/周回顾/分诊七个全窗模态与设置页同步恢复/CSV 导入两浮层原先开/关单帧硬切、遮罩满格瞬切 → 新增 `ui::modal`（`ModalMotion` 代次状态机 + `ModalClose`/`after_leave` 100ms 退场窗延迟收口 + `animated_card` 250ms settle 淡入与 8px 上浮 + `scrim_alpha`/`scrim_bg` 167ms 入/100ms 出遮罩淡变，减少动效当帧收口）；六个列表型模态延迟收口、日期选择器逻辑立即关+视觉退场窗；关于页 4 标签与日期面板 160ms `switch_reveal`（滚轮扫月保持即时）；pure_logic 241 / ui_behavior 33 / workflow 4 全绿、style 137→142/142、R75 基线对照：日期选择器开/关 1 步→4 步/3 步、标签管理关 1 步→3 步、关于标签 1 步→5 步，收敛残余差 0.0 |
| [81_gpui-r77-interaction-responsive-polish-2026-12-31.md](81_gpui-r77-interaction-responsive-polish-2026-12-31.md) | 2026-12-31 GPUI R77 交互走查与响应式/在途态/悬停/退场收口：900×600 月视图农历行被裁/年视图 12 月块日号叠压 → 月视图紧凑档（逐级收起农历/圆点）+ 年视图 132px 最小月块纵向滚动（滚轮滚年网格不切年、翻年复位），1280×832 逐像素不变；设置页同步/备份按钮 `button_busy` 在途态与重入守卫（`sync_testing` / `backup_exporting`）；快速添加/抽屉/筛选器 chip、年份下拉、时间轴块、折叠行补悬停反馈；撤销条 120ms 右滑淡出退场窗（`UndoExit` 代次 + `toast_exit_pose` 静态残影）+ Toast 栈 180ms 连续让位；pure_logic 242 / workflow 4 / ui_behavior 33、style 146/146、gpui-gate 14 项 / parity / entry / parity-report / audit-unbounded 全绿 |
| [82_gpui-r78-interaction-polish-2026-12-31.md](82_gpui-r78-interaction-polish-2026-12-31.md) | 2026-12-31 GPUI R78 剩余异步操作在途态与悬停反馈补齐：设置数据区明文 JSON/CSV 导出、ICS 导出、未引用附件扫描/清理接入 `button_busy` 在途态与重入守卫（`plaintext_exporting` / `ics_exporting` / `unused_scanning` / `unused_cleaning`）；看板多选/表格/四象限勾选框、详情标题、父任务清除 chip 补悬停反馈（不改静态布局与默认像素）；`pure_logic` 242 / `workflow` 4 / `ui_behavior` 33（PowerShell + Windows TEMP 直跑）、`gpui-style-audit` 148/148、`gpui-gate` 14 项 / parity / entry / parity-report / audit-unbounded 全绿，debug 真窗冒烟通过 |
| [83_gpui-r79-three-line-upgrade-2027-01-01.md](83_gpui-r79-three-line-upgrade-2027-01-01.md) | 2027-01-01 GPUI R79 三线升级：运行时侧栏「我的一天 / 计划内」计数 O(1) 化（Snapshot `my_day`/`my_day_zero`/`planned` 增量字段 + `quick_view_special_counts`，记分板 20k 38,857× / 100k 150,433×，≥1000× 门禁）；功能覆盖命令面板新增「切换减弱动态效果」命令（35 条，写 settings 并同步 `cx.set_reduce_motion`）；UI 表现力命令面板选中行底色与强调条 120ms 淡入（减弱动效直落终位）；`pure_logic` 243 / `gpui-style-audit` 150/150 / `gpui-scorecard --gate` 全绿；CMP 第五十轮同批见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round50.md` |
| [84_gpui-r80-three-line-upgrade-2027-01-01.md](84_gpui-r80-three-line-upgrade-2027-01-01.md) | 2027-01-01 GPUI R80 三线升级：运行时任务按 id 查找 O(1) 化（`Snapshot::task` 下标表 + `GramHasher` 轻量哈希替换 7 处全表 `tasks.iter().find`，记分板 20k 536.5×（≥400× dev 校准）/ 100k 4,332.5×（≥1000× 门禁））；功能覆盖命令面板新增「清除列表筛选」命令（36 条，重置筛选器/工具栏/Logbook 过滤）；UI 表现力全局搜索选中行强调底色 + 左侧强调条 120ms 淡入；`pure_logic` 244 / `workflow` 4 / `clippy --lib -D warnings` 0 / `gpui-style-audit` 152/152 / `gpui-scorecard --gate` 全绿；CMP 第五十一轮同批见 `apps/mobile-cmp/docs/PLAN-2027-01-01-round51.md` |
| [85_gpui-r81-three-line-upgrade-2027-01-01.md](85_gpui-r81-three-line-upgrade-2027-01-01.md) | 2027-01-01 GPUI R81 三线升级：运行时逾期边界推进走 `due_counts` 有序索引 O(log N)（记分板 20k 1,493.6× / 100k 8,633.1×，≥1000× 门禁）；功能覆盖命令面板新增「完成历史」命令（37 条）；UI 表现力侧栏选中行底色 120ms 淡入（终帧静态像素不变）；`pure_logic` 245 / `workflow` 4 / `clippy --lib -D warnings` 0 / `gpui-style-audit` 154/154 / `gpui-scorecard --gate` 全绿 |
| [86_gpui-r82-three-line-upgrade-2027-01-01.md](86_gpui-r82-three-line-upgrade-2027-01-01.md) | 2027-01-01 GPUI R82 三线升级：运行时项目按 id 查找 O(1) 化（`Snapshot::project` / `project_by_id` 下标表替换 9 处应用层线性项目/标签 id 查找，记分板 20k 540.3×（≥400× dev 校准）/ 100k 3,082.7×（≥1000× 门禁））；功能覆盖命令面板新增「打开回顾中心」命令（38 条）；UI 表现力日历月/周视图选中日柔光底 120ms 淡入；`pure_logic` 246 / `workflow` 4 / `clippy --lib -D warnings` 0 / `gpui-style-audit` 156/156 / `gpui-scorecard --gate` 全绿 |
| [87_gpui-r83-cmp-r53-interaction-audit-2027-01-01.md](87_gpui-r83-cmp-r53-interaction-audit-2027-01-01.md) | 2027-01-01 GPUI R83 / CMP 第五十三轮交互全量验证与修复：GPUI 命令面板/全局搜索 IME 组合态回车守卫（新增命令面板键盘全链路 `ui_behavior`，34 passed；`gpui-style-audit` 157/157；debug 真窗 1280×832 几何 + 900×600 三场景首帧探针通过）；CMP 快速添加桌面 Ctrl/Cmd+Enter 提交与空白标题保护（新增 `Round53InteractionUiTest` 2 例；16 套 Compose UI 交互测试 40 passed；`ktlint` 基线重建）；覆盖点击/悬停/滚动/切换/表单/弹窗/响应式/过渡矩阵 |
| [88_gpui-r84-cmp-r54-interaction-polish-2027-01-01.md](88_gpui-r84-cmp-r54-interaction-polish-2027-01-01.md) | 2027-01-01 GPUI R84 / CMP 第五十四轮交互复测与收口：GPUI 全输入面 IME 组合态 Esc/↑↓ 守卫（命令面板/搜索/新建/设置/详情/标签/筛选器/规划今天/根级输入）+ 2 例真实 marked text 组合回归（`ui_behavior` 36 passed、`gpui-style-audit` 159/159）+ 新建抽屉错误红条输入即清除；CMP 共享控件悬停/焦点环覆盖 + 像素回归（`Round54HoverFocusUiTest`）、命令面板键盘导航/滚动跟随回归（`Round54PaletteKeyboardUiTest` 2 例）、宽屏/「更多」模块切换 160ms 轻过渡（`orbitSwitchReveal`）；CMP 20 套 48 例 UI 测试全绿、静态门禁全绿；对照 stringers.io/motion 的动效取舍登记 |
| [89_gpui-r85-cmp-r55-interaction-audit-2027-01-01.md](89_gpui-r85-cmp-r55-interaction-audit-2027-01-01.md) | 2027-01-01 GPUI R85 / CMP 第五十五轮交互复测与表单 / 键盘 / 可访问性收口：CMP 云同步超时输入草稿、文本编辑时撤销重做让位、快速添加防重复提交与焦点基线、月历日格可点击可聚焦、日期选择器年代同步；GPUI 侧栏新建项目在途守卫、项目编辑校验清除与保存在途态、评论弹层内联校验与保存在途态、设置 / 关于页文本焦点让位全局快捷键；GPUI `ui_behavior` 37 / `pure_logic` 246 / `workflow` 4 / `gpui-style-audit` 163/163；CMP 36 套 78 例 UI/交互测试全绿、新增 6 套 7 例回归与 3 项 `parity-check` 锚点 |
| [90_gpui-r86-cmp-r56-interaction-audit-2027-01-01.md](90_gpui-r86-cmp-r56-interaction-audit-2027-01-01.md) | 2027-01-01 GPUI R86 / CMP 第五十六轮交互缺陷审计与状态机收口：CMP Esc 单一归属（窗口冒泡兜底）、保存筛选器绝对日期正确落库、快速添加设置层级连关两层、通用表单弹层提交闸、自定义时刻不覆盖预设、主密码错误输入即清；GPUI 标签管理回车/色板键盘/在途态、日期选择器切月切年重锚选中日、模态退场窗动作守卫（确认/评论/项目/规划今天/周回顾/回顾中心）、全局搜索滚动复位、保存筛选器表单闭环；GPUI `ui_behavior` 40 ×2 / `pure_logic` 246 ×2 / `workflow` 4 ×2 / `gpui-style-audit` 169/169；CMP 41 套 82 例 UI 交互测试全绿 + 定向二遍 10 套 11 例；11 个独立修复分支提交 `--no-ff` 合入 main |
| [91_gpui-r87-three-line-upgrade-2027-01-02.md](91_gpui-r87-three-line-upgrade-2027-01-02.md) | 2027-01-02 GPUI R87 三线升级：运行时单字符关键词走一元组倒排索引（`UNIGRAM_TAG | char` posting，替代全表 + 逐任务拼音转换；记分板 `searchUnigramSpeedup` 20k 95,966× / 100k 416,701×，≥1000× 门禁；`searchIndexBytes` 100k 35.84MB 仍低于 64MB 阈值）；功能覆盖命令面板新增快捷键面板/任务模板设置/同步冲突记录命令（38→41 条）；UI 表现力侧栏项目行选中底色 120ms 淡入；`pure_logic` 247 / `workflow` 4 / `clippy --lib -D warnings` 0 / `gpui-style-audit` 171/171 / `gpui-scorecard --gate` 全绿 |
| [92_gpui-r88-cmp-r59-interaction-audit-2027-01-02.md](92_gpui-r88-cmp-r59-interaction-audit-2027-01-02.md) | 2027-01-02 GPUI R88 / CMP 第五十九轮表单与键盘交互闭环：GPUI 详情新建标签同名复用 + 在途守卫 + 失败保留草稿、提醒编辑改选时刻清过期提示、重复规则数字框回车应用 + 输入清错误（`ui_behavior` 41）；CMP 关联筛选改词清旧候选 + Ctrl/Cmd+Enter 提交 + 点行单次提交、通用单行输入弹层 Ctrl/Cmd+Enter、标签就地去重复用 + 回车创建、规划今天应用锁存防连点；`gpui-style-audit` 174/174，CMP 定向 desktopTest（Round59 ×2 + PlanDaySheetTest）与静态门禁复核 |
| [93_gpui-r89-cmp-r60-three-line-upgrade-2027-01-02.md](93_gpui-r89-cmp-r60-three-line-upgrade-2027-01-02.md) | 2027-01-02 GPUI R89 / CMP 第六十轮三线升级：GPUI Logbook 过滤单槽缓存（`logbookFilterSpeedup` 20k 141,846× / 100k 992,521×，≥1000× 门禁）+ 到期回顾缓存键前置 + 快捷视图 8 档命令（41→49）+ 侧栏计数徽标 160ms 淡入（`pure_logic` 248 / `workflow` 4 / style 176/176）；CMP 规划今天预览单槽 memo（`planDaySpeedup` 20k 57,702× / 100k 36,524×，≥1000× 门禁）+ 9 档快捷视图/隐藏已完成命令（36→46）+ TaskRow 颜色过渡与卡片 `drawWithCache` 路径缓存；CMP 定向 desktopTest ×2 + UI 回归子集 + 静态门禁全绿 |
| [94_gpui-r90-cmp-r61-interaction-audit-2027-01-02.md](94_gpui-r90-cmp-r61-interaction-audit-2027-01-02.md) | 2027-01-02 GPUI R90 / CMP 第六十一轮交互全量复测与缺陷修复：GPUI 详情写失败 error 不被 reload 清空、关联选择器 ↑↓/Enter/Esc 键盘闭环与滚动跟随（`keep_index_visible`）、内联评论/子任务在途锁与失败保留草稿、列表查询签名切换滚回顶部、日历/统计/表格列头键盘可达（`ui_behavior` 41 / `pure_logic` 249 / `workflow` 4 ×2、`gpui-style-audit` 181/181、`gpui-scorecard --gate` OK）；CMP 隐藏已完成命令与列表折叠卡同源、弹层打开时全局快捷键/列表键让位、`orbitHoverFocusRing` Shape 重载 + 屏幕级行悬停焦点环/按压高光（全量 UI/交互 **53 套 104 passed** + 定向回归 ×2 + 静态/发版门禁全绿）；8 个独立分支提交 `--no-ff` 合入 main |
| [95_gpui-r91-cmp-r62-interaction-audit-2027-01-02.md](95_gpui-r91-cmp-r62-interaction-audit-2027-01-02.md) | 2027-01-02 GPUI R91 / CMP 第六十二轮交互复测与收口：GPUI 设置/关于页可点行补键盘焦点/读屏语义、保存筛选器改名不再覆盖原条件、项目回顾周期档位独立换行、同步配置保存/解锁/改密在途守卫与按钮忙态、规划今天/分诊成功/错误提示分流、表格/看板/四象限查询切换滚动复位、布局选项/窄窗视图键盘可达（`ui_behavior` 41 ×2 / `pure_logic` 249 ×2 / `workflow` 4 ×2、`gpui-style-audit` 189/189、`gpui-scorecard --gate` OK、`audit-unbounded --gate` 0）；CMP 详情内联表单 Ctrl+Enter + 5000 字上限、共用弹层退场窗提交闸、图片预览返回链、更多菜单快捷键守卫、大任务集统计/列表异步投影在途态、节假日缓存空态、Toast 动作防抖（定向 **15 套 20 passed ×2**、全量 `desktopTest` 与静态/发版门禁全绿）；7 个 GPUI + 7 个 CMP 独立修复提交合入 main |
| [96_gpui-r92-cmp-r63-interaction-audit-2027-01-02.md](96_gpui-r92-cmp-r63-interaction-audit-2027-01-02.md) | 2027-01-02 GPUI R92 / CMP 第六十三轮可访问性 / 悬停反馈 / 窄屏布局收口：GPUI 保存筛选器条件档位行/项目标签 chips 补键盘焦点与语义、搜索浮层清空历史/查看全部/分类标签接入 Tab 链与焦点环（`ui_behavior` 41 ×2 / `pure_logic` 249 ×2 / `workflow` 4 ×2、`gpui-style-audit` 191/191 ×2、`gpui-scorecard --gate` OK ×2、`audit-unbounded --gate` 0 ×2）；CMP 编辑操作预览行 320dp 全档位横向滚动不溢出、快速添加工具栏/关于列表/表格排序加载更多/统计年份/四象限星标/搜索最近历史/回收站/保存筛选器/设置色板补悬停焦点环（定向 **24 套 32 passed ×2**、全量 `desktopTest` **190 suites / 591 passed**、`cmp-scorecard --gate` `SCORECARD_OK`、静态/发版门禁 ×2 全绿）；2 个 GPUI + 4 个 CMP 独立修复提交合入 main |
| [CMP 第五十七轮计划](../apps/mobile-cmp/docs/PLAN-2027-01-02-round57.md) | 2027-01-02 CMP 端到端可发布交付：Miuix 七模块 `0.9.5-rc08` 最新线（`deps-check --check` 13/13）；对齐 Flutter `43f2441` 云同步一致性与容错（冲突清空总数、间隔 0 回退、会话即时刷新、全局串行闸、改密云端备份回滚）；只读审计修复 6 项（增量日志默认值差分、远端项目父级重映射、今天筛选半开窗口、复制子任务层级、确认弹层提交闸、桌面启动到期提醒送达）；14 项静态/发版门禁 ×2、`desktopTest` 569/569、Debug/Release APK + AAB + 桌面 app + MSI 构建、`cmp-scorecard --run --gate` 与 `parity-report` 全绿 |
| [CMP 第六十轮计划](../apps/mobile-cmp/docs/PLAN-2027-01-02-round60.md) | 2027-01-02 CMP 第六十轮三线升级：规划今天预览单槽 memo（20k 57,702× / 100k 36,524× ≥1000× 门禁）+ 命令面板 9 档快捷视图/隐藏已完成（36→46）+ TaskRow 截止/提醒颜色过渡与卡片 `drawWithCache` 路径缓存；`Round60RuntimeTest` / `Round60FeatureTest` / 定向套件 ×2 与静态门禁全绿 |
| [CMP 第六十一轮计划](../apps/mobile-cmp/docs/PLAN-2027-01-02-round61.md) | 2027-01-02 CMP 第六十一轮交互复测与修复：隐藏已完成命令与列表折叠卡同源即时生效、弹层打开时全局快捷键与列表键盘让位不穿透、`orbitHoverFocusRing` Shape 重载 + `OrbitCardSegment.segmentShape` 供侧栏/卡片/表格/搜索结果/命令面板行统一悬停焦点环与按压高光；`Round61FeatureUiTest` / `Round61OverlayShortcutUiTest` / `Round61HoverFocusUiTest`，全量 UI/交互 53 套 104 passed + 静态门禁全绿 |
| [CMP 第六十二轮计划](../apps/mobile-cmp/docs/PLAN-2027-01-02-round62.md) | 2027-01-02 CMP 第六十二轮交互复测与修复：详情内联子任务/评论 Ctrl/Cmd+Enter 与 5000 字上限、日期/颜色/时长/排程作息/标签/备份恢复确认退场窗提交闸、图片附件预览接入根 Overlay 返回链、更多菜单快捷键让位、统计/列表大任务集异步投影在途态、节假日缓存空态保留更新入口、Toast 动作防抖；新增 Round62 6 套 8 例 + 定向回归 ×2 + 全量 desktopTest 与静态/发版门禁全绿 |
| [CMP 第六十三轮计划](../apps/mobile-cmp/docs/PLAN-2027-01-02-round63.md) | 2027-01-02 CMP 第六十三轮可访问性/悬停/窄屏修复：编辑操作预览行 320dp 全档位横向滚动不越出卡片、快速添加工具栏工具档/更多/创建按钮悬停焦点环、关于页列表/表格排序与加载更多/统计年份/四象限星标/搜索最近历史/回收站恢复删除/保存筛选器命中行/设置色板统一 `orbitPressHighlight` + `orbitHoverFocusRing`；新增 Round63 4 套 4 例 + 定向回归 24 套 32 例 ×2 + 全量 desktopTest 190 套 591 passed 与静态/发版门禁全绿 |

历史专题报告（同步功能第五/六轮、性能与 UX、桌面自启动等）平铺在 `docs/` 根目录，按文件名日期归档，不再逐份进本表。

## 三之二、架构决策记录（ADR）

`docs/adr/NNNN-标题.md`，四段式（背景 / 备选 / 决策 / 后果），只增不改：

| 编号 | 主题 |
|---|---|
| [0001](adr/0001-android-sqlcipher-strategy.md) | Android SQLCipher 策略 |
| [0002](adr/0002-mobile-notification.md) | 移动端通知方案 |
| [0003](adr/0003-mobile-split-flutter.md) | 移动端拆分为 Flutter 应用（**取代本节 §二**） |
| [0004](adr/0004-release-engineering.md) | 发布工程（签名矩阵 / 流水线） |
| [0005](adr/0005-trash-purge-tombstone-boundary.md) | 回收站 purge 与墓碑边界（延迟提交） |
| [0006](adr/0006-desktop-resident-memory.md) | 桌面常驻内存口径 |
| [0007](adr/0007-memory-measurement-gate.md) | 内存度量口径与门禁 |
| [0010](adr/0010-sync-payload-aad-binding.md) | 同步载荷 AAD 绑定 |
| [0011](adr/0011-backup-streaming-format.md) | 备份 v2 流式容器格式 |
| [0012](adr/0012-asset-chunked-container.md) | 附件分片容器 |
| [0013](adr/0013-local-day-planner.md) | 本地日排程 |
| [0014](adr/0014-cmp-kotlin-repository-boundary.md) | CMP 壳数据层的 Rust 核心边界 |
| [0015](adr/0015-cmp-opaque-surface.md) | CMP 壳暂不接 OS4 实时玻璃 |
| [0016](adr/0016-cmp-miuix-native-overlay.md) | CMP 弹层迁 Miuix 原生 OverlayBottomSheet |
| [0017](adr/0017-cmp-ffi-json-jni.md) | CMP 端 FFI 层选型与命名（orbit-cmp-ffi，JSON-over-JNI + C ABI） |
| [0018](adr/0018-cmp-miuix-only-glass.md) | CMP 端纯 Miuix 技术栈与 miuix-blur 原生玻璃（移除 SaltUI） |
| [0019](adr/0019-cmp-saltui-fusion.md) | CMP 端恢复 SaltUI（历史；第三十二轮移除，见 ADR 0020） |
| [0020](adr/0020-cmp-miuix-os4-pure-stack.md) | CMP 端 Miuix OS4 纯栈收口与去 SaltUI（现行口径） |

> 0008 / 0009 为历史预留号，实际缺号（见 ADR 0010 编号说明），补建会造成二次混淆，故从 0011 顺延。

## 四、与 wait-home 的资产关系

```
wait-home                          Orbit
├─ rust_core/src/api/todo_api.rs      ──► orbit_core（平移）
├─ rust_core/src/db/migrations        ──► 重组为新 0001（仅保留所需段）
├─ rust_core/src/{crypto,sync_*}      ──► orbit_core（平移，白名单裁剪）
├─ desktop/src/modules/todo/*         ──► UI 复刻蓝本（重写到新仓 src/features/todo）
├─ desktop/src/components/ui|business ──► 直接平移（ui 基元全套）
├─ desktop/src-tauri/commands/*       ──► 平移精简（todo_cmd + business_cmd todo 段）
├─ mobile/lib/modules/todo/*          ──► 仅作视觉/交互规格来源，代码不迁移
└─ mobile/rust_frbbindings            ──► 丢弃（全 Tauri command 单通道）
```

## 五、命名约定

| 项 | 值 |
|---|---|
| 项目名 / 仓库名 | Orbit / orbit |
| 中文名 / 应用名 | 循迹（用户可见的应用显示名：标题栏、关于页、安装包等处使用） |
| 命名语言约定 | 代码、文档、标识符用 Orbit；面向用户的界面文案用「循迹」 |
| Rust 核心包名 | `orbit_core` |
| 历史 crate 名 | 存量文档中的 `flutter-plugin-orbit` 为历史名（现 `crates/orbit-flutter`），不回改 |
| 数据库文件 | `orbit.db` |
| 全量备份包后缀 | `.orfullsync`（格式同 `.waitfullsync`，容器 magic 改为 `"OFS1"`；读侧兼容 `.waitfullsync` / `.orsync`） |
| 日常同步载荷后缀 | `.orsync`（默认格式，沿用 wait-home 骨架，载荷 magic 为 `"OSYN"`；读侧兼容 `.waitsync`） |
| 钥匙串 service | `orbit.sync-crypto` |
| 云端路径根 | `{base_path}/orbit/` |

## 六、外部框架文档

- Tauri 2：<https://tauri.app/llms-full.txt>
- React 19：<https://react.dev/reference/react>
- Tailwind CSS v4：<https://tailwindcss.com/docs>
- flutter_rust_bridge：<https://fzyzcjy.github.io/flutter_rust_bridge/>
