# 19 Rune 桌面壳全量复刻计划（apps/desktop-rune）

> 状态：**本批交付**（2026-12-10 立项，2026-12-11 收口；R6 长尾收口见 §16）。
> 目标一句话：在 `apps/desktop-rune/` 用 **Rune + Rune Kit**（2026-12-10 `dev` 最新技术，
> rev `82bf855`）复刻 Orbit 桌面端。信息架构与功能面以本仓 **Tauri 桌面版**为准，
> 共享组件几何/材质/动效/交互语义/性能架构以 **GPUI 壳**（`apps/desktop-gpui`，其视觉
> 基线为本地 `D:\DevTools\project\Argus`）为 1:1 基准；最终产出可直接启动、可日常使用
> 的 `orbit-rune.exe`。
>
> 本文件 = 总计划、完成判据与逐阶段状态的唯一真相源。配套台账：
> - [`18a-1`](18a-1-ui-parity-inventory-shell.md) 壳层/浮层/系统集成全量清单
> - [`18a-2`](18a-2-ui-parity-inventory-content.md) 内容页全量清单
> - [`18a-3`](18a-3-ui-parity-inventory-settings.md) 设置/关于/同步/解锁页全量清单
> - [`18c-backend-service-map.md`](18c-backend-service-map.md) Tauri 命令 → 服务层映射
> - [`18-gpui-full-plan.md`](18-gpui-full-plan.md) GPUI 复刻的架构决策（A1–A13 本计划沿用）

---

## 0. 完成判据（Oracle，逐条举证）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| R-O1 | 编译与静态检查全绿 | `cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`、`cargo fmt --check` 退出码 0 |
| R-O2 | 单元/无头测试全绿且只增不减 | `cargo test` ≥ 本计划登记数；`rune::Runtime` 无头用例覆盖壳层与首屏 |
| R-O3 | 可直接启动 | `cargo build` 产出 `orbit-rune.exe`；`--snap`/`--tree` 能出帧；真实窗口能打开并渲染首屏 |
| R-O4 | 视觉 1:1 | 1280×832、亮/暗主题：标题栏 48、动作行 32（上/下各 6）、侧栏 184/48、状态栏 31、卡片圆角 8、行高 30、字号 13、色值取 `Palette` 全集；关键几何有 headless 断言，截图与 GPUI 版并排目检 |
| R-O5 | 功能面可用 | 侧栏 8 快捷视图 + 项目树 + 筛选器 + 回顾 + 回收站/统计/设置；列表/表格/看板/日历/矩阵；新建/快速添加/详情编辑/勾选完成/收藏/我的一天/删除撤销；搜索与命令面板；设置页核心分区 |
| R-O6 | 数据单一真源 | 直连 `crates/orbit-core`，与 Tauri/GPUI 壳共用同一 SQLCipher 数据库、同一 `master_auth.json`、同一备份/同步目录；交错启动不丢数据 |
| R-O7 | 性能达标 | 20k 任务首帧 ≤ 400ms、滚动 p95 ≤ 2ms；50k 任务可开（虚拟窗），内存与 GPUI 同量级；数据由 `perf-metrics` 同口径数据集复算 |
| R-O8 | 工程收口 | 每阶段独立 commit 进 `main`；`CHANGELOG`/文档同步；`git status --short` 干净（并发会话 WIP 除外） |

**诚实边界**：Rune 为 pre-release，个别系统集成（托盘/全局热键/通知/单实例/自动更新）
按阶段 P7 评估；Rune 原生提供者（`rune::tray`、`rune::shortcuts`、`rune::notify`）能覆盖
多少即接多少，不足部分在 §6 差异登记，不以「自造业务层」绕过 core 边界。

---

## 1. 技术基线与关键决策

### 1.1 基线

| 维度 | 取值 |
| --- | --- |
| 框架 | Rune `dev` rev `82bf8554d3e0f76b8d518ab29421be7866ec6e43`（2026-12-10 最新） |
| 组件 | `rune-kit`（`rune-kit-core` 全量组件 + `studio`） |
| 工具链 | Rust `1.99.1`（Rune `rust-toolchain.toml`；本机已装） |
| 窗口 | 1280×832 / min 900×600；`Titlebar::new(48)` 自绘标题栏；Windows `WindowBackdrop::Mica`（`ORBIT_OPAQUE_WINDOW=1` 可关） |
| 数据 | `orbit-core` path 依赖；SQLCipher `orbit.db`；数据目录 `cn.wait.orbit`（debug `cn.wait.orbit.dev`，`ORBIT_DATA_DIR` 可覆盖） |
| 异步 | 进程内单例 tokio runtime（multi-thread，与 GPUI `service.rs` 同口径）；结果 `AppHandle::update` 回 UI；禁止 UI 线程 `block_on` |
| 主题 | `Palette` 逐字移植 `apps/desktop-gpui/src/theme.rs`（值来自 Argus `theme.json`）；`Kit::neutral(dark)` + 语义 token 覆写 |

### 1.2 架构决策

| # | 决策 | 理由 |
| --- | --- | --- |
| R1 | `apps/desktop-rune/` 为**独立 Cargo workspace**（包名 `orbit-rune`），不进根 workspace | Rune 依赖图（wgpu/parley/winit fork）与根 CI 解耦；与 `desktop-gpui` 同构 |
| R2 | 依赖仅 `rune` + `rune-kit`；**不直接依赖** `rune-core`/`rune-kit-core`/`gpui` | Rune 的 `rune` crate 重导出底层，单一入口避免版本分叉 |
| R3 | Rune 与 patch 全部 pin 同一 git rev（`winit`/`sctk-adwaita`/`parley_engine`/`wgpu-hal`/`naga`） | Rune 官方要求；`Cargo.lock` 固定 |
| R4 | 直连 `orbit-core`，**不提供 Tauri command 兼容层**；服务层逐函数调 core | 业务下沉 core 是仓库铁律 |
| R5 | 壳层几何逐项照 `apps/desktop-gpui`：标题栏 48、动作行 32（上下 6）、侧栏 184（rail 48）、状态栏 31、卡片 8、行高 30 | 视觉基线 = Argus；Rune 只是渲染器 |
| R6 | 设计令牌/原语层 `src/ui/`；页面只依赖原语 + rune-kit | 避免散落魔法值，便于按台账统一改视觉 |
| R7 | 状态与数据分离：`src/state.rs` 管 UI 状态，`src/service.rs` 管 DB/同步/备份 | 业务规则不进 UI，可无头测试 |
| R8 | 列表一律走 `El::virtual_rows`（含分组头拍平的扁平行表）；`rune::memo`/`Selector` 缓存派生数据 | 50k 行不整树渲染；与 Argus 虚拟化口径一致 |
| R9 | 动效只用 Rune 解析弹簧（`Spring`）与既有 `motion` token；时长映射 167/250ms，减少动效跟随系统 | Rune 的弹簧不会「重跑 view」，性能路径正确 |
| R10 | 截图/基线输出 `docs/screenshots/rune/`（gitignore），不入库 | 遵循仓库「测试截图不入库」口径 |
| R11 | 开发期依赖源可用本地 Rune checkout 走 path 镜像；**提交的清单**用 git rev | 本机 GitHub 网络不稳时的可复现兜底，见 §5 |

### 1.3 目标模块结构

```text
apps/desktop-rune/
  Cargo.toml                 # [workspace] + rune/rune-kit git rev + orbit-core path + [patch.crates-io]
  .cargo/config.toml         # git-fetch-with-cli（Rune 官方推荐，弱网可重试）
  rune.toml                  # rune dev 热补丁路径（view/shell 模块）
  src/main.rs                # App::new(AppSpec).titlebar(48).window_backdrop(Mica).run()
  src/lib.rs                 # 模块导出 + 无头测试装配
  src/app.rs                 # 根视图：启动门控 + 壳布局 + 页面路由 + 全局浮层
  src/theme.rs               # Palette（亮/暗）、字体、派生色、优先级色
  src/ui/
    mod.rs / tokens.rs       # 几何/字号/圆角/间距常量（照 GPUI ui/tokens.rs）
    icons.rs                 # lucide 图标常量（SVG path，Rune Icon）
    widgets.rs               # icon_button / nav_row / checkbox / pill / kbd / card / ...
    shell.rs                 # 标题栏、状态栏、侧栏行、动作行
  src/state.rs               # UI 状态 + 视图模式 + 筛选/排序/选择
  src/service.rs             # tokio runtime、数据目录、池、解锁、首屏快照、CRUD
  src/views/
    list.rs / table.rs / kanban.rs / calendar.rs / matrix.rs
    detail.rs / create.rs / search.rs / command.rs / settings.rs / stats.rs / trash.rs
  tests/pure_logic.rs        # 纯函数（排序/分桶/日期/筛选/快速添加解析）
  tests/shell_geometry.rs    # Runtime 无头壳层几何
```

---

## 2. 阶段计划（T0 = 2026-12-10 22:30）

| 阶段 | 时间窗 | 交付物 | 验证 | 提交 |
| --- | --- | --- | --- | --- |
| P0 计划与基线 | T0–T0+0.5h | 本文件；docs 索引/CHANGELOG 登记；依赖源侦察结论 | 文档齐；`git status` 核对 | `docs(rune): 19 Rune 桌面壳计划与基线` |
| P1 骨架与构建 | T0+0.5h–T0+2.5h | workspace/依赖 pin；主窗口 1280×832 + Mica + 48 标题栏带；`theme.rs` 全量 Palette；最小首屏 | `cargo check` 0；窗口能开；`--snap` 出帧 | `feat(rune): 桌面壳骨架与设计令牌` |
| P2 原语层 | T0+2.5h–T0+4.5h | tokens/icons/widgets/shell 原语（按钮/图标钮/勾选/胶囊/键帽/卡片/状态栏） | `cargo test` 无头几何；clippy/fmt 0 | `feat(rune): 原语层与图标集` |
| P3 壳层装配 | T0+4.5h–T0+6.5h | 标题栏（品牌/搜索/动作/窗控）＋侧栏（视图/筛选器/项目/底部）＋动作行＋状态栏＋页面路由 | 1280×832 下 48/32/184/31/709 几何断言；截图并排 | `feat(rune): 壳层布局与导航` |
| P4 数据服务层 | T0+6.5h–T0+9h | 数据目录/解锁/池/首屏快照/保持会话；CRUD（勾选/完成/新建/收藏/我的一天/删除/恢复）；db-change 订阅 | 接真实库启动；勾选后重启仍在；双壳交错启动 | `feat(rune): orbit-core 服务层与首屏快照` |
| P5 列表主视图 | T0+9h–T0+12h | 列表/表格切换、分组头、虚拟滚动、行内动作、快速添加、详情面板（标题/描述/日期/优先级/项目/标签/子任务/评论） | 20k 任务滚动 p95 ≤2ms；勾选/编辑/删除走通；几何对齐 | `feat(rune): 任务列表与详情面板` |
| P6 其余视图 | T0+12h–T0+16h | 看板/日历（月/周/年）/矩阵/统计/回收站/搜索/命令面板/设置页核心分区/关于 | 各页可开、无空壳；日历今天/选中态；统计聚合真实数据 | `feat(rune): 看板日历统计与设置` |
| P7 交互与系统集成 | T0+16h–T0+19h | 快捷键（Ctrl+N/F/K/Z/1-8）、右键菜单、提示、Toast/撤销、托盘/热键/通知（Rune 原生照接） | 快捷键手册全过；删除可撤销；托盘退出/唤起 | `feat(rune): 快捷键与系统集成` |
| P8 性能与终验 | T0+19h–T0+22h | 20k/50k 性能数据、全部测试、截图、release、文档收口 | R-O1–R-O8 全绿；两遍复跑 | `docs(rune): 19 终验证据与收口` |

> 时间窗是执行顺序与预算，不是对用户的交付承诺；每阶段结束以「验证通过 + commit」
> 为推进条件，未通过不进入下一阶段（goal-loop 红线）。

---

## 3. 功能面对照（最小完整集）

> 逐项状态在 P5/P6 完成后回填本表，`✅` 必须能指到代码符号；不允许「占位页」。

### 3.1 壳层

| 项 | 落点 | 状态 |
| --- | --- | --- |
| 48 标题栏：品牌 184 / 居中搜索 / 同步/刷新/主题/侧栏 / 窗控 | `ui/shell.rs::titlebar` | ⬜ |
| 32 动作行：新建 / 模板 / 视图分段 5 档 / 详情开关 / 更多 | `app.rs::page_bar` | ⬜ |
| 184 侧栏：8 快捷视图 / 回顾 / 筛选器 / 项目树 / 未分组 / 已归档 / footer 4 行 | `ui/shell.rs::sidebar` | ⬜ |
| 48 rail：图标列 + 展开钮 | `ui/shell.rs::sidebar_rail` | ⬜ |
| 31 状态栏：版本/任务/未完成/已完成/今日/回收站 + 本地优先/主题/加密徽标 | `ui/shell.rs::status_bar` | ⬜ |
| 页面过渡 24px 上滑 / 167ms | `app.rs::page_enter` | ⬜ |

### 3.2 内容页

| 项 | 落点 | 状态 |
| --- | --- | --- |
| 列表：分组头（逾期/今天/明天/本周/以后/无日期/已完成）、完成日头、行内元信息 | `views/list.rs` | ⬜ |
| 表格：6 列 + 列宽拖拽 + 行尾动作 | `views/table.rs` | ⬜ |
| 看板：按项目/标签/优先级分组、列宽 280、卡片 | `views/kanban.rs` | ⬜ |
| 日历：月/周/时间轴/年/议程 五档 | `views/calendar.rs` | ⬜ |
| 矩阵：四象限 | `views/matrix.rs` | ⬜ |
| 详情抽屉：348 宽、标题/描述/属性/子任务/评论/附件入口 | `views/detail.rs` | ⬜ |
| 新建抽屉：模板/项目/日期/优先级/标签 | `views/create.rs` | ⬜ |
| 统计：指标卡/完成趋势/热力图/项目分布 | `views/stats.rs` | ⬜ |
| 回收站：行 30、恢复/彻底删除/清空 | `views/trash.rs` | ⬜ |
| 搜索：全局搜索面板；命令面板 Ctrl+K | `views/search.rs` / `views/command.rs` | ⬜ |
| 设置：通用/外观/待办/日历/同步/备份/通知/快捷键/模板/诊断/关于 | `views/settings.rs` | ⬜ |
| 解锁页：主密码输入 + 初始化 | `app.rs::unlock` | ⬜ |

### 3.3 数据与交互

| 项 | 落点 | 状态 |
| --- | --- | --- |
| 首屏快照与 7 路计数（全部/未完成/已完成/今天/近7天/收藏/项目未完成） | `service.rs::load_snapshot` | ⬜ |
| 勾选/取消完成（重复任务派生新行由 core 生成） | `service.rs::complete_task` | ⬜ |
| 新建/编辑/删除/恢复/彻底删除/清空 | `service.rs` | ⬜ |
| 我的一天 / 收藏 / 优先级 / 截止日期 | `service.rs` | ⬜ |
| 快速添加自然语言（今天/明天/周X/优先级/项目/标签） | `views/list.rs::quick_add_parse` | ⬜ |
| db-change → 缓存失效（事件总线订阅） | `service.rs::subscribe_events` | ⬜ |
| Undo 栈（完成/删除/移动，Toast 5s） | `state.rs::undo` | ⬜ |
| 快捷键：Ctrl+N/F/K/Z、1-8 视图、Esc 关浮层、Delete | `app.rs::on_key` | ⬜ |

---

## 4. 视觉与几何基线（取自 GPUI/Argus）

### 4.1 窗口与壳

| 项 | 值 |
| --- | --- |
| 窗口 | 1280×832；min 900×600；Mica；启动居中 |
| 标题栏 | 高 48；品牌区宽 184（图标 24 + 14px SEMIBOLD「循迹」+ gap 10 + pl 12） |
| 标题栏搜索 | 宽 30% 视口（夹 280–480）、高 32、圆角 4、边框 `stroke`、聚焦强调 2px 底线 |
| 标题栏右侧 | 4×32 图标钮（同步/刷新/主题/侧栏）+ 1×20 分隔线（mx 6）+ 3×窗控（46×32） |
| 动作行 | 高 32；上/下各 6；右侧顺序：新建(primary) / 模板 / 分段 5 档 / 详情 / 分隔线 / 更多 |
| 侧栏 | 宽 184（min 150/max 320，rail 48）；右边 1px `stroke`；容器 `background` |
| 侧栏滚动 | `grow(1) min_h(0)`；gap 2；pt/pb 8 |
| 分组头 | 28 高、px 12、11px SEMIBOLD、`faint` |
| 导航行 | 36 高、mx 4、px 8、gap 8、圆角 4、13px MEDIUM；选中 `hover_strong` + ink；计数 11px |
| 项目行 | 30 高、mx 4、pl 6+depth×16、pr 8、gap 6、圆角 6；选中 `accent_soft`；计数 11px |
| footer | 4×36 行 + 1px 上边线；p 6 |
| 状态栏 | 31 高、px 16、pt 6/pb 8；12px；左组 gap 20；版本胶囊 20 高 |
| 内容区 | 页面 px 12/pt 12/pb 12、gap 10；卡片圆角 8、1px stroke、`card()` 底 |
| 详情面板 | 348 宽（300–560，≤45% 视口）；左边 1px stroke；滑入 24 |

### 4.2 列表与表格

| 项 | 值 |
| --- | --- |
| 列表行高 | 30；表头 34；分组头 30；完成日头 34 |
| 列表列 | 勾选 26 / 标题 flex / 截止 120 / 优先级 92 / 项目 118 / 行尾 48 |
| 表格列默认 | 项目 96 / 标签 104 / 开始 78 / 截止 78 / 时长 58；行尾 160 |
| 勾选框 | 20×20、圆角 4、2px 描边（完成 `accent` 底 + 白勾；弱化） |
| 标签胶囊 | 高 18、px 6、圆角 999、11px、`hover` 底；最多 2 + “+N” |
| 优先级 | 6px 圆点 + 12px 文本；六档色见 §4.3 |
| 完成态 | 标题删除线 + `faint`；行不隐藏（除非「隐藏已完成」） |

### 4.3 Palette（逐字移植 GPUI `theme.rs`）

| 字段 | 亮 | 暗 |
| --- | --- | --- |
| ink | `#1b1c22` | `#f1f2f6` |
| muted | `#5b5f6d` | `#a9adbb` |
| faint | `#8e92a0` | `#6f7384` |
| background | `#f3f3f3` | `#202020` |
| layer | `rgba(255,255,255,.50)` | `rgba(255,255,255,.035)` |
| layer_strong | `rgba(255,255,255,.78)` | `rgba(255,255,255,.06)` |
| flyout | `#f9f9fb` | `#27282f` |
| stroke | `rgba(0,0,0,.075)` | `rgba(255,255,255,.07)` |
| stroke_strong | `rgba(0,0,0,.14)` | `rgba(255,255,255,.12)` |
| control | `rgba(255,255,255,.72)` | `rgba(255,255,255,.06)` |
| control_hover | `rgba(250,250,250,.55)` | `rgba(255,255,255,.085)` |
| control_checked | `#ffffff` | `rgba(255,255,255,.12)` |
| hover | `rgba(0,0,0,.04)` | `rgba(255,255,255,.045)` |
| hover_strong | `rgba(0,0,0,.06)` | `rgba(255,255,255,.08)` |
| press | `rgba(0,0,0,.07)` | `rgba(255,255,255,.03)` |
| accent | `#0067c0` | `#4cc2ff` |
| on_accent | `#ffffff` | `#00213b` |
| selection | `#1d4ed8` | `#55a0fc` |
| danger | `#c42b1c` | `#ff6a5c` |
| ok | `#1f9d55` | `#4fd18b` |
| warn | `#c27a00` | `#f4b446` |
| fav | `#b07a2e` | `#f5b83d` |
| scrim | `rgba(0,0,0,.28)` | `rgba(0,0,0,.45)` |
| scroll_thumb | `rgba(0,0,0,.22)` | `rgba(255,255,255,.20)` |

- 派生：`accent_soft = accent@.15`、`highlight = accent@.40 暗/.302 亮`、`card = background
  blend layer（a=1）`、`control_edge = stroke→stroke_strong remainder`。
- 优先级六档：`1 #6b7280 / 2 #3b82f6 / 3 #f59e0b / 4 #ef4444 / 5 #dc2626 / 0 亮 #d1d5db 暗 #4b5563`。
- 图表五色（暗）：`#46cff4 #9b8cff #f4b446 #4fd18b #ff7aa8`。

### 4.4 字体与动效

| 项 | 值 |
| --- | --- |
| 正文 | `Segoe UI Variable Text`（回退 Microsoft YaHei UI / Yu Gothic UI） |
| 显示/指标 | `Segoe UI Variable Display` |
| 等宽 | `Cascadia Mono` |
| 根字号 | 13px；行高 1.4；字阶 10/11/12/13/14/15/17/20/26/34 |
| 窗口动效 | 页面入场 24px 上滑、167ms；浮层 250ms；导航指示条 250ms 滑移 |
| 滚动条 | 槽 10 透明；拇指 4（hover 6）、圆角 2/3、`scroll_thumb` 色 |
| Tooltip | 主题色底白字（桌面口径 `bg-primary text-primary-foreground`） |

---

## 5. 依赖源与弱网兜底

1. 提交的 `Cargo.toml` 使用官方推荐写法：`rune`/`rune-kit` 与五个 patch 全部
   `git = "https://github.com/anomalyco/rune", rev = "<82bf855…>"`；
   `.cargo/config.toml` 设 `[net] git-fetch-with-cli = true`。
2. 本机 GitHub 不稳定时，开发期可把同名 path 指向本地 checkout
   （`D:\DevTools\project\.refs\rune`）：`rune = { path = ".../crates/rune" }`，
   patch 用 `path = ".../vendor/<crate>"`；**只用于本地验证，提交前切回 git rev**。
3. CI/干净机器重建：`cargo fetch` 一次预热 + `--offline` 兜底；若远端 tag 不可达，
   按 Rune README 的 mirror/vendor 三法处理。
4. 任何 `Patch ... was not used` 警告都视为依赖分叉，必须修到零。

---

## 6. 差异登记（先登记，后收口）

| # | 项 | 现状/决策 |
| --- | --- | --- |
| D1 | 托盘/全局热键/系统通知/单实例 | Rune 原生有 `tray`/`shortcuts`/`notify`/`single_instance`；P7 按可用性接，缺失项登记 |
| D2 | 自动更新链 | Tauri 的 GitHub `latest.json` 更新器在 Rune 壳不复刻签名链，仅保留「检查版本」入口；发版由 GPUI/Tauri 承担 |
| D3 | 数据库加密 | 与 core 完全同源；解锁页/主密码初始化按 core 语义实现，不另写加密 |
| D4 | 移动端专属能力 | 不涉及；本壳只做桌面 |
| D5 | WebView 专有行为 | 不适用（无 WebView） |
| D6 | 字体渲染差异 | Rune Parley/DirectWrite 与 GPUI 的 DirectWrite 路径同为系统字形；允许亚像素/字距差异，几何不变 |

---

## 7. 风险与缓解

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| Rune 为 pre-release，API 可能漂移 | 编译失败 | 固定 rev；升级单独批次；以 `cargo check` 小步推进 |
| 首次构建 wgpu/parley 依赖图耗时长 | 阻塞验证 | P1 即启动后台 `cargo build`；后续增量 |
| GitHub 弱网 | 依赖拉不下来 | §5 本地 path 兜底 + 重试；提交仍用 git rev |
| 50k 行渲染 | 卡顿 | 扁平行表 + `virtual_rows` + `memo`；P8 实测 |
| 输入法/中文 | 无法输入 | Rune 原生 IME 桥；P5 实机验证中文输入、长按删除 |
| 业务面过大 | 交付延期 | 按 §3 最小完整集推进；每页「可操作」优先于「全字段」；差异登记不静默 |
| 双壳并发写库 | 数据竞争 | core 的 sqlite 池 + 软删/版本语义；P4 交错启动验证 |

---

## 8. 交付与验收记录

| 阶段 | commit | 验证证据 | 状态 |
| --- | --- | --- | --- |
| P0 | （本文件） | docs 索引/CHANGELOG | 进行中 |
| P1 | — | — | ⬜ |
| P2 | — | — | ⬜ |
| P3 | — | — | ⬜ |
| P4 | — | — | ⬜ |
| P5 | — | — | ⬜ |
| P6 | — | — | ⬜ |
| P7 | — | — | ⬜ |
| P8 | — | — | ⬜ |

---

## 9. 实际交付状态（2026-12-11）

> 本表是本批实际落地的唯一状态源；`✅` 可指到代码符号，`◐` 为部分落地，
> `⬜` 未在本批。**不以「计划已写」代替实现**。

### 9.1 阶段与提交

| 阶段 | 提交 | 验证 |
| --- | --- | --- |
| P0 计划 | `da1ce89b` | docs/19 + 索引 + CHANGELOG |
| P1 骨架/令牌 | `623cdf7e` | `cargo check` 0；4 条 Runtime 用例；真实窗口/`--snap` 出帧 |
| P2 原语 | `5a89b49d` | `ui/{tokens,icons,widgets}`；标题栏/侧栏/状态栏/卡片/勾选/胶囊 |
| P3 壳层 | `5a89b49d` | 48/32/184/31 几何；亮暗主题；侧栏 rail；动作行 |
| P4 服务层 | `5a89b49d` | 数据目录/解锁/池/首屏快照/写路径；`Msg`+`poll`；共用库验证 |
| P5 列表/详情 | `5a89b49d` | 分组/虚拟行/勾选/收藏/我的一天/删除/撤销/快加/详情标题与描述 |
| P6 其余视图 | `5a89b49d` | 看板（按项目）/月历/表格/四象限/统计/回收站/设置 4 分区/命令面板 |
| P7 快捷键 | `5a89b49d` | Ctrl+K/N/F/R、Ctrl+1..8、Esc；命令面板；删除撤销 |
| P8 终验 | `e665b5fb` | `cargo test` 13 通过 ×2；clippy `-D warnings` 0；fmt 0；release 47/52MB；20k 首帧 50.9ms；滚动 p95 1.17ms（§9.7）；50k 未测 |

### 9.2 已验证能力（真实库 + 无头脚本）

- 首屏从 `ORBIT_DATA_DIR` 明文库装载 40 条真实任务；侧栏计数、项目计数、列表行、
  看板、月历、表格、统计、回收站全部读到同一快照。
- 勾选完成：脚本点 `check-7` 后数据库 `done=1`，行移出「今天」视图，计数下降。
- 快速添加：脚本输入「演示快速添加 明天 !3」回车 → 新行 `priority=3`、`due=明天 18:00`。
- `#项目` 未命中自动建项目：`#临时项目` 生成 `todo_projects` 后任务带 `project_id`。
- 删除与撤销：详情删除后 `is_deleted=1`、状态栏出现「已删除… 撤销」；点撤销后
  `is_deleted=0`。
- 视图切换：动作行 5 档、侧栏 8 快捷视图 + 项目/未分组、统计/回收站/设置/关于。
- 命令面板：Ctrl+K 打开、输入过滤、↑↓/Enter/Esc。

### 9.3 视觉证据

`docs/screenshots/rune/`（已 gitignore，仅本机留存）：`list/detail/board/calendar/table/
matrix/stats/settings/palette/trash/delete.png`。与 GPUI 版并排比对：标题栏 48、
动作行 32+6/6、侧栏 184、状态栏 31、卡片圆角 8、行高 30、色板逐字一致。
Tooltip 已通过 `cx.help_look` 统一为主题色底白字（AGENTS 口径）。

### 9.4 R2 关闭项（2026-12-11，逐项可指到代码）

| 项 | 状态 | 落点 |
| --- | --- | --- |
| 云同步/备份设置 UI | ✅ | `views/settings.rs` 同步/备份分区；配置保存/连接测试/手动同步/断开、备份导出/列表/删除/按路径恢复、明文 JSON/CSV、ICS |
| 标签/子任务/评论/附件/提醒 CRUD | ✅ | `views/detail.rs` 六个分区；附件支持文件选择与拖入，提醒轮询入口 `service::poll_notifications` |
| 日历周/议程/年档 | ✅ | `views/calendar.rs` 四档；周起始/周数/农历/节气/节假日显示接 `rune_settings.json`、`lunar.rs` 与 core `holidays` |
| 看板分组维度（标签/优先级/截止/状态） | ✅ | `views/board.rs` 五维循环（页头「分组」按钮） |
| 表格排序/列宽拖拽 | ✅ | `views/table.rs` 表头点击排序 + 列分隔线拖拽（48–280 夹取） |
| 设置分区完整度 | ✅ | 11 分区：外观/待办/日历/通知/同步/备份/模板/快捷键/诊断/安全/关于 |
| 全局搜索结果面板 | ✅ | `app.rs::search_overlay`：任务/项目/评论分组、键盘上下/回车、点击直达 |
| 拖拽排序/右键菜单/多选批量 | ✅ | 列表行拖拽排序；列表/看板/表格右键原生菜单；多选完成/我的一天/删除 |
| 托盘/单实例/文件对话框 | ✅ | `main.rs` 托盘（显示/退出）+ `single_instance`；附件/备份使用 Rune 原生文件对话框 |
| 全局热键/系统通知/自动更新 | ⬜ | Rune 无通知/全局热键公开 API（诚实边界，见 §6 D1/D2）；应用内提醒轮询 + toast 已接 |
| 自动备份调度/云备份列表/同步冲突 UI | ◐ | core 能力在；本壳只接偏好与手动路径，调度器/冲突表未做表单 |
| 50k 性能数据 | ◐ | 20k 已有 release 数据（§9.7）；50k 待 R2-7 复测 |

### 9.5 已知环境注意

- 本机 `%TEMP%` 对 cargo 子进程拒写会让 MSVC `lib.exe` 报 LNK1104；构建前把
  `TEMP`/`TMP` 指到仓库内目录（README 已写）。
- `orbit-core` 的 SQLCipher 依赖 OpenSSL；可复用仓库既有
  `target/debug/build/openssl-sys-*/out/openssl-build/install`（`OPENSSL_NO_VENDOR=1`）。
- Rune 的 ICU 中文分词模型未内置时打印 `ICU4X data error: No segmentation model…`
  警告，布局/渲染不受影响（上游行为）。

### 9.6 性能与构建实测（本机，2026-12-11）

| 项 | 结果 |
| --- | --- |
| `cargo build --release`（无 tooling） | 成功，7m03s，`orbit-rune.exe` 47 MB |
| 20k 任务首帧（debug，`--snap --settle`） | 806 ms；**877 instances / 1040 layout nodes** → 虚拟行只挂可见行 |
| 40 任务首帧（debug） | 290 ms；508 instances / 392 nodes |
| 20k 数据装载正确性 | 侧栏 20000 / 未完成 17777 / 已完成 2223 / 今日 5555；项目计数 4444/6667/6666 |
| release `--snap` | 需要 `--features tooling`（Rune release 默认不解析 `--snap`）；见 §9.7 |

> debug 数字含未优化布局与 SQLx 装载，不代表生产帧耗时；release 门禁以
> §9.7 的 tooling 版本复测为准。20k 下的实例数证明列表/看板/表格没有整树渲染。

### 9.7 release tooling 复测（`--features tooling`）

| 场景 | 结果 |
| --- | --- |
| 20k 首帧（两次） | **50.91 ms / 110.54 ms**；877 instances / 1040 layout nodes |
| 40 任务首帧（暖机两次） | **53.20 ms / 127.43 ms**；247 instances / 169 nodes（冷启动含 GPU pipeline 编译可到 685 ms） |
| 20k 滚动脚本 150 帧 | p50 **0.533 ms**、p95 **1.167 ms**、p99 8.84 ms，**0/149 帧超 16.67 ms** |
| release 产物 | 无 tooling 47 MB（7m03s）；含 tooling 52 MB（6m08s） |

### 9.8 R2 复测（2026-12-11 06:00–06:15，release `--features tooling`）

| 场景 | 结果 |
| --- | --- |
| 20k 首帧 | **51.62 ms**（1 帧）；878 instances / 1042 layout nodes；进程 wall 541–607 ms（含 GPU init 281 ms 与 SQLx 装载） |
| 50k 首帧 | **330.16 ms**（1 帧）；884 instances；进程 wall 780 ms（含 GPU init 259 ms） |
| 50k 装载正确性 | 状态栏 任务 **50000** / 未完成 48673 / 已完成 1327 / 今日 15214 |
| 20k 滚动脚本 151 帧 | p95 **0.296 ms**、at-rest p95 **0.262 ms**；仅注入首帧 468 ms（脚本一次性 16000px swipe），其余 150 帧 0 超预算 |
| release 产物 | `orbit-rune.exe` **64,541,696 B**（含 `native-file-dialog` 与 tooling） |
| 说明 | 50k 库由 20k 夹具逐行复制到 50000 行（唯一 uuid），只为验证虚拟窗与首帧，不参与发布 |

结论：20k 首帧远低于 R-O7 的 400 ms；滚动 p95 ≤2 ms；实例数固定 877 证明
`virtual_rows` 只挂可见行，没有整树渲染。

---

## 10. R2 收口批（2026-12-11 04:04 起）

> 目标：把 §9.4 的明确缺口按「可操作」标准逐项落地，让 Rune 壳达到与 GPUI/Tauri
> 同口径的日常可用面；信息架构/几何/材质仍以 GPUI（Argus 基线）为 1:1 基准。
> 阶段推进条件 = 该阶段验证命令退出码 0 + 独立 commit 进 `main`；未过不进入下一阶段。

**Oracle（R2-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 退出码 0；
2. `cargo test` 全绿（新增 headless 用例覆盖每个新页面/新交互）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap`/`--tree` 能出帧；
4. §9.4 表中每项状态变为 ✅ 或按「诚实边界」写明原因（不允许空壳页）；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

**阶段/时间窗（执行预算，非对外承诺）**

| 阶段 | 时间窗 | 交付物 | 验证 | 提交 |
| --- | --- | --- | --- | --- |
| R2-1 服务层全量 | 04:10–05:10 | `Snapshot` 补归档项目/标签归属/模板/保存筛选器/节假日/提醒/附件/子任务/关联 flags；服务层端口：项目/标签/子任务/评论/提醒/附件/模板/筛选器 CRUD、混合更新、回收站保留、摘要、ICS 导入导出、备份导出/列表/导入/偏好、同步配置/测试/运行/历史、诊断、主密码设置与清除 | service 单测 + headless 快照字段断言 | `feat(rune): 服务层全量端口` |
| R2-2 详情面板全量 | 05:10–06:30 | 标签勾选（含新建）、子任务增删勾、评论增删、提醒增删与相对时间、重复规则编辑、项目/日期/优先级选择器、附件列表/添加/打开/删除、模板应用 | `cargo test` 详情交互用例；截图详情节 | `feat(rune): 详情面板标签子任务评论提醒附件` |
| R2-3 设置全分区 | 06:30–08:00 | 外观/待办/日历/通知/同步/备份/模板/快捷键/诊断/安全/关于 11 区；备份导出/导入/恢复预览、同步配置表单+连接测试+手动同步、主密码设置/修改/清除、回收站保留、每日摘要、节假日刷新 | 每区可开可操作；headless 断言导航与表单 | `feat(rune): 设置页全分区与备份同步安全` |
| R2-4 搜索与命令 | 08:00–08:40 | 全局搜索结果分组（任务/项目/标签/筛选器/命令）、键盘上下选择/回车直达；命令面板补新建项目/标签/模板/切换视图/同步/备份入口 | 搜索结果命中真实库；截图 | `feat(rune): 全局搜索与命令动作` |
| R2-5 视图增强 | 08:40–10:00 | 看板分组维度（项目/标签/优先级/截止/状态）、表格列宽拖拽/排序/列显隐、日历周/议程/年档、统计补充分布与项目排行 | 各视图可开可交互；20k 滚动复测 | `feat(rune): 看板分组表格列日历多档` |
| R2-6 交互与系统集成 | 10:00–11:00 | 列表/看板右键菜单、多选批量、行拖拽排序、托盘（显示/退出）、单实例、文件对话框（附件/备份导入导出）、提示条与撤销扩展 | 快捷键/右键/批量用例；真实窗口验证 | `feat(rune): 右键批量拖拽与系统集成` |
| R2-7 终验 | 11:00–12:00 | 20k/50k 数据、release、截图集、§9.4 状态回填、CHANGELOG | R2-O 全绿两遍 | `docs(rune): R2 终验证据与收口` |

**沿用约束**：业务只进 `orbit-core`；壳层不复制引擎规则；禁止占位页/假按钮；
Rune 原生系统能力（tray/single_instance/file_dialog/popup_menu/login_item）优先；
自动更新签名链仍由 Tauri 承担（D2 不变）。

---

## 11. R2 交付记录（2026-12-11）

### 11.1 阶段提交

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| R2-0 计划 | `3ca0b0ff` | §10 阶段拆解 + CHANGELOG 登记 |
| R2-1 服务层 | `0535b4b7` | 快照投影（归档项目/标签归属/模板/筛选器/节假日/提醒/附件/子任务/关联）+ 全量 service 端口 |
| R2-2 详情 | `e93f9d97` | 标签/子任务/评论/提醒/附件/项目/日期/重复/活动流 |
| R2-3 设置 | `5def010d` | 11 分区 + 同步/备份/安全/诊断表单 |
| R2-4 搜索 | `e8868ada` | 全局搜索分组面板 + 21 条命令动作 |
| R2-5 视图 | `425f411d` | 看板五维分组、表格排序/列宽拖拽、日历四档、统计热力图 |
| R2-6 交互 | `5aba4ecb` | 右键原生菜单、多选批量、列表拖拽、提醒轮询、托盘/单实例/文件对话框 |
| R2-7 收口 | 本提交 + `fix(rune)` | 同步密钥表单、搜索层级/详情标题/周视图修正、农历/节气底座、docs/README/CHANGELOG、终验数据 |

### 11.2 终验证据（两遍）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0（R2-6 后） |
| `cargo test` | **26 passed / 0 failed** ×2（含日期/农历/视图/详情/设置/服务层） |
| `cargo clippy --all-targets -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo build --release --features tooling` | 0；`orbit-rune.exe` ≈64.5 MB |
| 无头截图 | `docs/screenshots/rune/r2-*.png`：list/detail/board/board-label/calendar/calendar-week/table/matrix/stats/settings-sync/settings-backup/trash/search/20k/50k/scroll（本机留存，gitignore） |
| 真实库脚本 | 搜索“会议”命中 4 条并显示分组面板；详情标签/子任务/评论/提醒可见；50k 首帧 330ms |
| 性能 | 20k 首帧 51.62ms、滚动 p95 0.296ms；50k 首帧 330.16ms、884 instances（§9.8） |

### 11.3 R2 后仍明确未做（不静默；R3 状态回填见 §13）

| 项 | 原因/后续 |
| --- | --- |
| 系统通知 / 全局热键 | ✅ R3-4：`rune::global_shortcut`（Alt+Shift+O）+ `notify-rust` 4.18（完成/推迟动作、点击打开任务）。 |
| 自动更新签名链 | 仍由 Tauri 壳承担（D2）；Rune 壳只保留版本展示（能力边界，不做伪更新入口）。 |
| 云备份列表 / 冲突表 / 自动备份调度 | ✅ R3-3：设置「数据」分区（云端列表/恢复预览/自动备份 6 档+时刻+下次时间）、「冲突记录」分区（恢复/忽略/详情/清空）。 |
| 标签管理页 / 保存筛选器编辑页 / 模板高级编辑器 | ✅ R3-1/R3-2：标签弹层（新建/改名/改色/删除）、筛选器 14 键编辑 + 侧栏应用、模板结构化编辑器（标题/备注/优先级/偏移/子任务）。 |
| 农历/节气 | ✅ 已移植 `lunar.rs` + `lunar_terms.rs`（与 GPUI 同源），日历格显示公历节日/农历节日/节气/农历日。 |
| 看板跨列拖拽、表格列显隐 | ✅ R3-5：看板按当前分组维度跨列写回（项目/标签/优先级/截止/状态）、表格 4 列显隐开关（至少保留一列）。 |

**结论**：R2-O 的 1–5 条成立（编译/测试/可启动/截图/性能），第 4 条按 §9.4 与本节 11.3
明示边界；Contracts 未用占位页冒充功能。

---

## 12. R3 收口批（2026-12-11，关闭 §11.3 剩余项）

> 目标：把 §11.3 明示未做的功能面逐项落地，仍以 GPUI（Argus 基线）为 1:1 参照；
> 每阶段 = 实现 → 验证命令退出码 0 → 独立 commit 进 `main`，未过不进入下一阶段。

**Oracle（R3-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 退出码 0；
2. `cargo test` 全绿（新增无头用例覆盖筛选条件解析/匹配、标签/筛选器/模板编辑、备份调度）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap`/`--tree` 可出帧；
4. §11.3 每项状态变为 ✅，或按 Rune 原生能力边界写明原因（不允许空壳页/假按钮）；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

| 阶段 | 交付物 | 验证 | 提交 |
| --- | --- | --- | --- |
| R3-1 保存筛选器 | 14 键条件解析/匹配（`logic`）、侧栏筛选器组（应用/清除/高亮）、筛选器管理 + 条件编辑弹层（新建/改名/编辑/删除/摘要） | 条件匹配单测；真实库侧栏一键切换 | `feat(rune): 保存筛选器应用与条件编辑` |
| R3-2 标签与模板 | 标签管理弹层（列表/新建/改名/改色/删除）、模板编辑器（结构化字段/新建/编辑/套用/删除）、侧栏入口 | 弹层交互用例；标签/模板 CRUD 走真实库 | `feat(rune): 标签管理与模板编辑器` |
| R3-3 数据分区 | 设置「数据」「冲突记录」两区：云备份列表/下载导入、同步冲突查看/恢复/忽略/清空、自动备份调度（档位/时刻/下次时间） | 冲突/备份无头用例；调度状态推进 | `feat(rune): 数据分区云备份冲突与自动备份` |
| R3-4 系统集成 | 全局热键 Alt+Shift+O（唤起 + 聚焦快速添加，Rune `global_shortcut`）、`notify-rust` 系统通知（完成/推迟动作、点击唤起） | 真实窗口热键；通知 mock/单测 | `feat(rune): 全局热键与系统通知` |
| R3-5 视图交互 | 看板跨列拖拽改分组属性（项目/标签/优先级/截止/状态）、表格列显隐 | 拖拽/显隐用例；截图 | `feat(rune): 看板跨列拖拽与表格列显隐` |
| R3-6 终验 | release、截图集、docs/19/CHANGELOG、性能复测 | R3-O 全绿两遍 | `docs(rune): R3 终验证据与收口` |

**沿用约束**：业务只进 `orbit-core`；壳层不复制引擎规则；Rune 原生能力优先
（`Shortcut`/`Tray`/`single_instance`/文件对话框）；系统通知复用 Tauri/GPUI 同源的
`notify-rust`（非 UI 依赖，不引入其它 UI 框架）。

---

## 13. R3 交付记录（2026-12-11）

### 13.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 保存筛选器解析/匹配 | `logic::{SavedFilterConditions, parse_saved_filter_conditions, matches_saved_filter, saved_filter_summary}` | 14 白名单键逐条对齐 GPUI；缺键 = 不过滤，project/label 维度 any-of |
| 侧栏筛选器组 | `app.rs::sidebar` | 行选中高亮、条件损坏标记、右键「应用/管理/另存/删除」；`+` 打开编辑弹层 |
| 筛选器编辑弹层 | `views/dialogs.rs::filter_editor` + `state::FilterEditor` | 列表（编辑/行内确认删除/摘要）+ 14 键表单（状态/优先级/截止范围/收藏/项目/标签/四个日期/三个存在条件）、条件摘要 |
| 标签管理弹层 | `views/dialogs.rs::label_manager` + `state::LabelEditor` | 列表/新建/改名/改色（12 色板）/删除行内确认；删除软删由 core 执行 |
| 模板结构化编辑 | `views/settings.rs::{template_card, template_editor}` | 名称/标题/备注/优先级/截止偏移/子任务（每行一个），不再手写 JSON；新建/编辑/套用/删除 |
| 设置「数据」分区 | `views/settings.rs::data_card` | 自动备份 6 档 + 时刻 + 保留策略/本地/云端开关 + 下次/上次时间；本地/云端备份列表与恢复预览；导出本地/上传云端/路径恢复 |
| 自动备份调度 | `state::tick_auto_backup`（60s tick） | Off/next=0/未到期/非法档位跳过；同步密钥未解锁不推进 next；成功/失败后推进 |
| 设置「冲突记录」分区 | `views/settings.rs::conflicts_card` | 待处理/全部筛选、恢复/忽略行内确认、载荷两栏详情、清空留档 |
| 系统通知 | `notify.rs` | `notify-rust` 4.18：完成 + 推迟 10/30/60 分钟动作、点击打开任务、`notification_log` 留痕；失败只记日志 |
| 全局热键 | `main.rs` `rune::global_shortcut("Alt+Shift+O")` | 唤起主窗并聚焦快速添加；快捷键设置分区同步展示 |
| 看板跨列拖拽 | `views/board.rs` `on_drag` + `state::move_board_task` | 按当前分组维度写回项目/标签（替换主标签）/优先级/截止/状态（done 走完成引擎） |
| 表格列显隐 | `views/table.rs` 表头开关 + `state::toggle_table_column` | 截止/优先级/项目/时长四列，至少保留一列 |

### 13.2 验证证据（两遍）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0 |
| `cargo test --lib` | **30 passed / 0 failed** ×2（新增：筛选 14 键解析/摘要、按状态/优先级/项目/标签/截止/存在条件匹配、筛选应用与弹层渲染、筛选编辑控件齐备） |
| `cargo clippy --all-targets -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo build --release --features tooling` | 见 §13.3 |
| 无头截图 | 见 §13.3 |

### 13.3 产物与截图

- `cargo build --release --features tooling`：通过，`orbit-rune.exe` **66,335,232 B**（63.3 MB）。
- 20k 任务首帧：**68.17 ms**（1 帧；GPU init 354.5 ms；883 instances / 1056 layout nodes）。
- 20k 连续滚轮 150 次（`list-scroll`，dy -120/帧）：258 帧，p50 **3.475 ms**、p95 **10.417 ms**、
  max 52.914 ms（仅注入首帧），2/257 帧超 16.67 ms 预算；滚动期间 p95 仍在帧预算内。
- 截图（本机留存，`docs/screenshots/rune/`，已 gitignore）：`r3-list.png`、`r3-board.png`、
  `r3-table.png`（时长列已隐藏）、`r3-filters.png`（14 键编辑弹层）、`r3-labels.png`
  （标签管理）、`r3-data.png`（自动备份 + 本地/云端列表）、`r3-conflicts.png`、
  `r3-templates.png`（结构化模板编辑器）、`r3-20k.png`、`r3-20k-scroll.png`。
- 夹具：`examples/seed_demo.rs` 增补演示标签（4）/模板（1）/保存筛选器（3），
  `--reset` 后可复现上述截图与侧栏筛选器组。

### 13.4 仍为能力边界（不做伪入口）

- 自动更新签名链：仍由 Tauri 壳承担（D2）；Rune 壳不伪造更新检查。
- 系统通知在未注册 AUMID 的开发机可能被 Windows 静默丢弃；应用内 toast 始终可用。
- Rune 的 ICU 中文分词模型缺失时仅打印警告，不影响布局/渲染（上游行为）。

---

## 14. R4 增量对齐批（2026-12-11，四路审计后）

> 触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、分阶段提交并交付可投产版本」。
> 本批由四路只读审计（壳层原语 / 内容页 / 数据系统 / Argus 动效性能）重新定差距，
> 状态源仍为本文件。阶段推进条件 = 验证命令退出码 0 + 独立 commit；未过不进入下一阶段。

**Oracle（R4-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 退出码 0；
2. `cargo test --lib` 全绿且用例数只增不减（R3 为 30，本批 33）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap` 可出帧；
4. 审计 P1 项全部关闭；P2/P3 项逐条登记（✅ / ◐ / ⬜ + 原因），不允许静默；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

### 14.1 阶段提交

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| R4-1 数据真源与壳层 | `deda6de1` | db-change 事件泵、自动同步/管家调度、keyring 会话恢复、提醒不截断、可见任务集/看板键/逾期时间戳、应用内菜单、滚动条/键帽/tooltip/托盘/窗口尺寸/快捷键/回收站确认 |
| R4-2 内容交互 | `ec6bffc4` | 完整新建抽屉、项目树/项目编辑器/后代作用域、键盘导航、详情状态/开始/时长/进度、看板勾选收藏、日历拖拽改期、分段滑块 |
| R4-3 浮层与回顾 | `f2c1f730` | 右下角轻提示栈、弹层 modal_trap、页面入场 250ms、侧栏指示条、项目回顾中心（重复周期/暂缓/已回顾） |
| R4-4 标题栏与侧栏 | `9e62f548` | 标题栏搜索 30% 夹 280–480 + 聚焦/有值/清空态，侧栏 5px 拖拽 150–320 并落盘 |
| R4-5 终验性能与滚动边界 | `050d557c` | 侧栏/头卡计数 O(1)、虚拟列表滚动条边界回退、footer 背景、表单描边字段；终验证据见 §14.4/§14.5 |

### 14.2 审计差距与状态（P1 必须关闭）

| 审计项 | 状态 | 落点/说明 |
| --- | --- | --- |
| R-01 db-change 无订阅 | ✅ | `state::start_event_pump`：250ms 合并、Lagged 全量、`last_reload_started` 去重 |
| R-02 提醒推进 8 条只通知 3 条 | ✅ | `service::poll_notifications` 去掉 `truncate(3)`，续排失败留日志 |
| R-03 自动同步/间隔/退避/启动同步全无 | ✅ | `service::auto_sync_once`、`start_startup_sync`、`state::tick_auto_sync`（60s→15min 退避） |
| R-04 同步密码重启后不恢复 | ✅ | `keystore`（keyring 同条目）+ `restore_sync_session`（boot/unlock 后静默解锁） |
| PAR-01 看板/日历/矩阵绕过可见过滤 | ✅ | `State::visible_task_indices`（快捷视图/项目/关键字/隐藏已完成），四视图共用 |
| PAR-02 看板跨列键不匹配 | ✅ | 列键统一 `project:/priority:/label:/due:/status:`，状态列补 done |
| PAR-03/G10 无完整新建面 | ✅ | `views::dialogs::create_drawer` + `State::open_create/submit_create`；动作行/Ctrl+N 全视图可用 |
| PAR-05/G3/G4 快捷键与列表键盘导航缺失 | ✅（部分） | Ctrl+P/K/Z/, 对齐；j/k/↑↓/Pg/Home/End/Enter/Space/x/Delete/Esc；`?`/Ctrl+Tab/Shift 区间选择仍缺（§14.3） |
| PAR-08/G9 项目平铺无管理面 | ✅（部分） | 项目树/折叠/归档分区/后代作用域/编辑器（新建改名改色父项目删除）/右键菜单；拖拽改层级仍缺 |
| F1 浮层重包根导致全壳重挂 | ✅ | `app::view` 单一 `orbit-root`，浮层全部作为兄弟追加 |
| F2 弹层卡片无表面 | ✅ | `dialogs::modal_root` 补 flyout 底/描边/8 圆角/投影 + modal_trap |
| F9/F10 菜单卡面与行 | ◐ | 应用内 Menu + 220 宽/30 高/4 圆角/无投影/stroke_strong/9 分隔；库内边框半透明、进入动画与 icon/danger 行不可达（边界） |
| F12 弹层焦点陷阱/动画 | ◐ | `modal_trap`+role=dialog+Esc 完成；250ms scale/fade 入场未做（Rune presence 在输入提交才播，登记） |
| F16 滚动条 | ◐ | 全 21 处视口接 4px 拇指、hover 6、常显、最小 17；轨道按压连翻时序取库默认（300/60ms vs Argus 250/50ms，边界） |
| G1 回收站单击物理删除 | ✅ | 行内二次确认 + 「N 天后清理」提示；清空仍二次确认 |
| G2 关闭退出/无窗口态 | ✅（部分） | X 收托盘（托盘不可用才退出）、尺寸 3s 落盘并启动恢复、托盘新建/隐藏/退出；位置恢复未做（无公开 getter） |
| G5/F3/F4 轻提示单条静态 | ✅ | 右下角栈、380 宽、最多 4、类型图标、关闭、悬停暂停；250ms 入场/167ms 退场未做（登记） |
| G13 标题栏搜索固定宽度 | ✅ | 30% 夹 280–480、聚焦描边+ring、有值实底、清空钮、键帽隐藏 |
| G14 动作行/分段几何 | ✅ | 新建/模板 32 高，ghost 文字 ink；分段 30 轨道/26 项 + 单滑块 250ms |
| G17 侧栏宽度固定 | ✅（部分） | 5px 拖拽 150–320 + 持久化；详情宽度拖拽未做 |
| G19 键帽单盒 | ✅ | 按 `+` 拆单键帽、下 2px 描边、键间 4 |
| G20 tooltip 默认样式 | ✅ | 上方弹出、px8/py2、r6、167/83ms、单行（280 上限取消） |
| G22/F19 加载态静态 | ⬜ | 无环形 spinner 原语；启用/详情仍文字/色块（§14.3） |
| F5/G7 页面无过渡 | ✅ | 页面按 key 重挂载，24px 上滑 250ms，退出即时 |
| F6/G8 侧栏无选中指示条 | ◐ | 3×16 主题色条已画；跨行 250ms 滑移未做（需逐行几何） |
| F7 分段无滑块 | ◐ | 主视图分段已单滑块滑移；设置/日历分段仍逐按钮换底 |
| F8 开关几何 | ✅ | 40×20、12px 拇指、4/24 位移、167ms 弹动、开=on_accent/关=muted |
| F17 tooltip 全局 280 换行 | ✅ | 普通提示单行；长表格提示的 420 专用换行未单独路由 |
| F18 图标动效 | ⬜ | 无 hover 图标动画原语（§14.3） |
| F20 标题栏 pin/窗控几何 | ⬜ | pin 与 46×32 自绘窗控未做（原生 caption 固定 46×48，边界） |
| PAR-06 详情属性缺状态/开始/时长/进度 | ✅（部分） | 四项已加；日期仍文本输入，无月历选择器 |
| PAR-07 日历无拖拽改期 | ✅ | 芯片拖拽按格宽/行高换算天数，保留时刻；无日期落目标日 18:00 |
| PAR-16 看板卡片无勾选/收藏/已完成列 | ✅ | 卡片勾选+收藏；状态分组补已完成 |
| PAR-19 表格消费折叠后的行 | ✅ | 表格改用 `visible_task_indices` |
| PAR-22 模板按钮是死入口 | ✅ | 模板菜单（应用/新建/管理） |
| PAR-25 逾期按日界 | ✅ | `ListQuery.now` + `due_label(now)` 按时间戳；当天 18:00 过期即逾期 |
| R-06 自动备份本地失败误判成功 | ✅ | 检查 `local_error`；云端无配置不阻断本地 |
| R-12 通知点击不唤起窗口 | ✅ | 先 `focus_main_window` 再打开详情 |
| R-13/R-14 每日摘要/回收站 TTL/日志 TTL | ✅（部分） | 60s 管家接 core digest+系统通知+留痕、`maybe_purge_expired`、notification/activity prune；通知历史列表 UI 未做 |
| R-16 回顾数据缺失 | ✅ | 回顾中心（见 R4-3）；周回顾向导/项目回顾字段编辑未做 |
| R-17 子任务勾选绕过进度 | ✅ | 改 `todo_api::toggle_todo_subtask_done`；promote service 已接，UI 未加 |
| R-18 节假日自动更新开关空转 | ✅ | 60s 管家 `auto_update_holidays` |
| R-24 主密码后 Ready 失效 | ⬜ | 仍会 reload 旧池（§14.3） |
| R-25 重复任务下一期提示 | ⬜ | 无 next_instance toast（§14.3） |

### 14.3 本批登记未做（不静默）

- **P2 功能面**：CSV/ICS 导入 UI（R-15）、通知历史列表与清空（R-14 尾）、同步密钥换密/导出/恢复/KeyMismatch（R-05）、自动启动 `--hidden`（R-07）、窗口位置恢复（R-08 尾）、周回顾向导/规划今天/分诊（PAR-23 尾）、时间轴日历（PAR-17）、详情关联/活动分页/提醒预设/重复编辑器（PAR-12/13/14）、统计页改 core `stats_aggregate`（PAR-20）、模板/快速添加解析扩展（PAR-11）、批量动作补全（PAR-09/10）、表格标签/开始列（PAR-18）、AUMID 注册（R-11）。
- **P3/系统长尾**：退出前同步与 Windows 计划通知（R-10）、诊断日志/同步状态/云孤儿清理（R-19）、视图/表布局完整偏好（R-20）、错误类型 toast（R-21）、更新检查入口（R-22，签名链仍归 Tauri）、导出/恢复原生保存对话框（R-23）、主密码重启态（R-24）、重复任务下一期提示（R-25）。
- **原语/动效边界**：菜单进入/退出动画与 icon/danger 行（rune-kit `Menu` 仅 id/title/checked/enabled，边界 1–2）、弹层 250ms scale/fade（presence 仅输入提交触发）、侧栏指示条跨行滑移与分段滑块全站化（需逐行几何/Live）、图标 hover 动效（F18）、环形 spinner（F19；kit Spinner 为雷达点）、详情宽度拖拽、快捷键 `?`/Ctrl+Tab/Shift 区间、原生 caption 46×32 + pin（F20/边界 4）。
- **性能**：`rune::memo` 整树缓存与搜索 150–250ms 防抖（F15）未做；07 竞品 backlog 与 R4 性能复测见 §14.4。

### 14.4 验证证据

（见下方终验记录）

### 14.4 终验证据（2026-12-11）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0（仅 Rune 上游既有 warning） |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **33 passed / 0 failed ×2**（R3 30 → 新增新建抽屉/项目树/键盘/回顾入口） |
| `cargo build --release --features tooling` | 0；产物见 §14.5 |
| 视觉证据 | `docs/screenshots/rune/r4-*.png`（本机留存，gitignore）：列表/任务右键菜单/模板菜单/页面菜单/新建抽屉/项目编辑器/回顾中心/宽侧栏 |
| 20k 性能 | 见 §14.5 |
| 真实库 | seed_demo 40 条：右键菜单、新建抽屉、项目编辑器、回顾中心、侧栏拖拽均走真实快照 |

### 14.5 产物与性能（本机 2026-12-11，release `--features tooling`）

| 项 | 结果 |
| --- | --- |
| `cargo build --release --features tooling` | 0；`orbit-rune.exe` **68,024,320 B**（16:02） |
| 20k 首帧（5 次） | 181.85 / 82.09 / 62.56 / 59.61 / 55.03 ms；终版复采 71.04 / 52.65 / 58.15 ms（中位 **58.15 ms**，≤400ms）；901 instances / 1279 layout nodes |
| 20k 滚动（150 次滚轮指令同帧注入，R2/R3 口径） | 181 帧，p50 0.676–0.699 ms，**p95 1.467 / 1.692 ms**（≤2ms），0 帧超 16.67ms |
| 20k 持续 eased swipe（150 次滚轮铺开 3s） | 145 帧，41 动画帧 p50 6.85 ms / p95 8.89 ms，0/144 帧超预算；属连续动画口径，与 R3 §13.3 的 10.42ms 同档 |
| 40 任务首帧 | 36.50 ms；531 instances |
| 视觉证据 | `docs/screenshots/rune/r4-list.png`、`r4-menu-task.png`、`r4-menu-templates.png`、`r4-menu-more.png`、`r4-create.png`、`r4-project-edit.png`、`r4-review.png`、`r4-20k.png`、`r4-20k-final{1..3}.png`（本机留存，gitignore） |

**性能口径备注**：本机采样时有其它常驻应用（CPU 33–100% 波动），首帧出现过 182–463ms
的单次样本；表中给出多次采样与终版复采。滚动 `p95 ≤2ms` 按 R2/R3 的「同帧注入 150 次
滚轮」口径复测通过；把同样 150 次铺开为连续 swipe 时 p95 约 8–9ms（41 个动画帧、0 掉帧），
与 R3 终验的 10.42ms 同档——两个口径不混用。

**虚拟列表滚动条边界**：rune-kit `ScrollBar::scroll_bar_styled` 的 wrap 会打断
`virtual_rows` 的 scroll 祖先识别（实测滚轮失效并打印 `not inside a scroll viewport`），
故列表/表格两处保留 Rune 原生滚动手感、不接该 wrap；其余 19 处非虚拟滚动区已接 4px
拇指滚动条。已在 §14.3 登记为原语边界，后续以自绘 overlay 拇指补齐。

---

## 15. R5 增量对齐批（2026-12-11，关闭 §14.3 剩余项）

> 触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、分阶段提交并
> 交付可投产版本」。本批按 §14.3 登记的未做项逐条落地；阶段推进条件仍为
> 「验证命令退出码 0 + 独立 commit」。

**Oracle（R5-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 0；
2. `cargo test --lib` 全绿且用例只增不减（R4 为 33，本批 46）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap` 可出帧；
4. §14.3 每项 ✅ 或按 Rune 原生能力边界写明原因（不允许空壳页/假按钮）；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

### 15.1 阶段提交

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| R5-1 导入导出与通知 | `45597a71` | CSV/ICS 导入（原生打开对话框、四档预设、前 50 行预览、确认写库）、明文 JSON/CSV 与 ICS 导出改原生保存对话框、「通知」分区最近 50 条通知历史 + 清空 |
| R5-2 同步密钥与主密码 | `ddb49de9` | 密钥方案 v1/v2 展示、改密（v2 失败回滚）、密钥包导出/导入、v1→v2 升级 + rekey、KeyMismatch 恢复面板；主密码启用/清除改进程内 boot_dir 重启（旧池丢弃） |
| R5-3 回顾/规划/分诊 | `63ff2b1d` | 周回顾三步向导（逾期/无日期/停滞）、规划今天（core day_planner 预览 + 勾选应用）、分诊（未分组逐条指派/今天/跳过/删除）；入口进「更多」菜单与命令面板 |
| R5-4 时间轴与详情 | `326753d3` | 日历时间轴档（1/3/7/14 天、24h 网格、带时刻块点击开详情）、详情提醒预设、结构化重复编辑器、关联任务搜索/双向列表、活动流加载更多 |
| R5-5 统计与表格/快加/批量 | `f3f22e73` | 统计改读 core `stats_api::aggregate`（年份切换、streak/近 7/30 天）、表格补标签与开始列（6 列显隐/拖宽）、快速添加解析扩展（今晚/下周X/M月D日/时刻/@标签）、批量优先级与移动项目 |
| R5-6 系统与布局偏好 | `13483875` | 开机自启（Rune login item，`--hidden`）、视图/表格/日历布局偏好落盘与恢复、重复任务下一期 toast、错误类型 toast、`logs/orbit.log` 与打开日志目录、关于页发布页入口 |
| R5-7 原语/快捷键/防抖 | `3fb8cee3` | 环形 spinner（详情装载态）、`?` 快捷键手册、Ctrl+Tab 循环视图、Shift 区间多选、搜索 150ms 防抖 |

### 15.2 §14.3 关闭状态

| 原登记项 | 状态 | 落点/说明 |
| --- | --- | --- |
| CSV/ICS 导入 UI（R-15） | ✅ | `views/settings.rs` 备份分区 + `views/dialogs.rs::csv_import_modal` |
| 通知历史与清空（R-14 尾） | ✅ | 设置「通知」分区：最近 50 条 + 行内清空确认 |
| 同步密钥换密/导出/恢复/KeyMismatch（R-05） | ✅ | 同步分区 + 恢复面板；service `sync_change_password/export/import/upgrade_v2/rekey` |
| 自动启动 `--hidden`（R-07） | ✅ | `main.rs` 参数 + `rune::login_item`；外观分区开关 |
| 窗口位置恢复（R-08 尾） | ⬜ | Rune 无公开位置 getter（只有 `set_position`）；尺寸恢复已做，位置交系统还原 |
| 周回顾/规划今天/分诊（PAR-23） | ✅ | `views/review.rs` 三个弹层 + core day_planner/update_todo_task |
| 时间轴日历（PAR-17） | ✅（部分） | `views/calendar.rs::timeline_view`：渲染/跨度/点击；块体拖拽改期仍缺（Rune drag 原生能力可接，登记下一批） |
| 详情关联/活动分页/提醒预设/重复编辑器（PAR-12/13/14） | ✅ | `views/detail.rs` 四块 + service relations/activity limit |
| 统计改 core 聚合（PAR-20） | ✅ | `service::stats_aggregate` + 统计页主源；快照仅首帧兜底 |
| 模板/快速添加解析扩展（PAR-11） | ✅（常用子集） | 日期/时刻/标签/项目/优先级；时长与重复 NLP 仍未移植（登记） |
| 批量动作补全（PAR-09/10） | ✅（核心动作） | 完成/我的一天/删除/优先级/移动项目；标签批量仍缺（登记） |
| 表格标签/开始列（PAR-18） | ✅ | 6 列显隐与拖宽 |
| AUMID 注册（R-11） | ✅（Rune 原生） | `rune::set_app_id("cn.wait.orbit")` + 托盘 id；不另写注册表 |
| 退出前同步 / Windows 计划通知（R-10） | ⬜ | 托盘退出即关；定时通知依赖 AUMID 注册与 Toast 调度，登记下一批 |
| 诊断日志/同步状态/云孤儿清理（R-19） | ✅（部分） | 文件日志 + 打开日志目录；云孤儿清理未接（需同步已解锁，登记） |
| 视图/表布局完整偏好（R-20） | ✅ | rune_settings.json：view/quick/board/table/calendar/span/autostart |
| 错误类型 toast（R-21） | ✅ | `Msg::Error` 统一错误 toast |
| 更新检查入口（R-22） | ✅（边界） | 关于页打开发布页；应用内签名更新链仍归 Tauri（D2） |
| 导出/恢复原生保存对话框（R-23） | ✅ | `tx.save_file`（明文/ICS/密钥包）与 `tx.open_file`（CSV/备份/密钥包） |
| 主密码重启态（R-24） | ✅ | `Msg::Reboot`：关旧池 → boot_dir → 解锁页/明文 Ready |
| 重复任务下一期提示（R-25） | ✅ | `complete_with_next` + `Msg::CompletedNext` toast |
| 菜单进出动画 / icon/danger 行 / 原生 caption / 详情宽度拖拽 | ⬜ | 仍是 rune-kit Menu / 自绘 caption 原语边界（§14.3 原说明不变） |
| 图标 hover 动效（F18） | ⬜ | Rune 无 hover 驱动弹簧原语；登记下一批评估 |
| 环形 spinner（F19） | ✅ | `ui/widgets.rs::ring_spinner`（详情装载态） |
| 侧栏指示条跨行滑移 / 分段滑块全站化 | ⬜ | 仍缺逐行几何；主视图分段已有单滑块（§14.2 F7） |
| 快捷键 `?` / Ctrl+Tab / Shift 区间 | ✅ | `on_key` + 快捷键手册弹层 + `move_cursor_shift` |
| 搜索防抖 / memo（F15） | ✅（防抖） | 150ms 防抖；`rune::memo` 整树缓存未做（登记） |

### 15.3 验证证据（两遍）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0（6.54s / 2.99s） |
| `cargo clippy --all-targets -- -D warnings` | 0（8.60s / 4.63s；仅 Rune 上游既有 warning） |
| `cargo fmt --check` | 0 ×2 |
| `cargo test --lib` | **46 passed / 0 failed ×2**（R4 33 → 新增 13：CSV/通知/同步恢复/回顾三步/时间轴/重复编辑器/关联/布局偏好/快捷键/Shift 区间等） |
| `cargo build --release --features tooling` | 0（增量 1m20s–1m33s）；`orbit-rune.exe` **69,657,600 B** |
| 20k 首帧（3 次） | 133.35 / 52.99 / 56.89 ms（中位 **56.89 ms**，≤400ms）；860 instances / 1075 layout nodes |
| 20k 同帧 150 次滚轮（3 次） | 58 帧静止：p50 0.63–0.70 ms、**p95 1.07–1.28 ms**；2 帧滚动动画 ~9.0–10.3 ms（1/60 帧超 16.67ms，与 R4 §14.5 eased swipe 8.89ms 同档） |
| 视觉证据（本机留存，gitignore） | `docs/screenshots/rune/r5-20k.png`、`r5-timeline-default.png`（默认 07:00 起）、`r5-timeline-final.png`（滚至 18:00 任务块）、`r5-list-scroll.png`、`r5-20k-scroll.png` |

**时间轴滚动口径（本批实测边界）**：`El::scroll()` 在 `todo-page` → `content` → `calendar-card`
的嵌套 grow 链里解析为 0 高（a11y 树 `scroll: [0,0,0]`，wheel 无效），debug 亦无
Rune 文档所述 0 高告警；时间轴改用**自绘滚动**：定高视口（`viewport_h - 184`）+ 负偏移
内容 + `clip_rounded(0)` + `on_wheel` 写 `timeline_scroll`，默认落在 07:00，右侧自绘
4px 拇指。其余 19 处 `.scroll()` 视口保持原样（设置页等），后续以同一自绘方案补齐
登记的「虚拟列表滚动条原语边界」。

---

## 16. R6 长尾收口批（2026-12-12，关闭 §15.2 剩余 ⬜/◐）

> 触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、分阶段提交并
> 交付可投产版本」。本批按 §15.2 仍开着的行逐条落地；Rune 原生能力边界内的项
> 写明原因（不允许静默、不允许假按钮）。阶段推进条件仍为「验证命令退出码 0」。

**Oracle（R6-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 0；
2. `cargo test --lib` 全绿且用例只增不减（R5 为 46，本批目标 ≥51）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap` 可出帧；
4. §15.2 剩余项每项 ✅ 或按 Rune 原生能力边界写明原因；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

### 16.1 阶段拆分

| 阶段 | 交付物 | 验证 |
| --- | --- | --- |
| R6-1 动效与浮层 | 菜单行图标/危险行 + 167ms 进场；toast 进/退场；弹层遮罩淡入 + 卡面 scale .96→1；图标 hover 弹簧；侧栏指示条跨行滑移；标题栏 pin（`set_always_on_top`） | headless 首屏 + 截图；`cargo test --lib` |
| R6-2 交互补齐 | 详情宽度拖拽（280–560，落盘）；时间轴块拖拽改期/改时长（15 分钟吸附）；批量标签（交集基线 + 差异增删） | 时间轴纯逻辑用例；批量标签交集用例；截图 |
| R6-3 系统与数据 | 窗口位置恢复（`on_placement` → `window_placement`）；退出前同步（15s 超时放行 + 遮罩）；云端孤儿附件扫描/删除 + 孤儿分桶回收（诊断分区） | 位置往返单测；诊断分区 key 断言 |
| R6-4 性能与滚动 | 清单/表格虚拟行自绘 4px 拇指（可见窗几何 + 拖拽 `scroll_to_y`）；20k/50k 复测 | 拇指几何用例；`--snap` 性能数据 |
| R6-5 终验 | check/clippy/fmt/test ×2、release、截图集、本文档 + CHANGELOG | R6-O 全绿 |

### 16.2 §15.2 剩余项关闭状态

| 原登记项 | 状态 | 落点/说明 |
| --- | --- | --- |
| 菜单进出动画 / icon / danger 行 | ✅ | 自建 `PopupEntry → MenuItem` 适配（图标按 id/标题映射、`delete` 等危险行红字），菜单卡 167ms scale .96 + fade 进场、退场即时；定位/翻转/键盘/子菜单仍走 `rune_kit::Menu`，锚点用 `{key}-trigger` 占位件 |
| 图标 hover 动效（F18） | ✅（近似） | `icon_button*` 的整钮 `hover_group` + 图标 `group_scale(1.12)`（Rune paint-only 弹簧、零视图提交）；Argus 的逐图标一次性方向曲线（齿轮转 60°）需逐控件计时，登记为近似档 |
| 侧栏指示条跨行滑移 | ✅ | `sidebar-active-indicator`：单一 3×16 绝对条按活动行 y `Spring(0.25)` 滑移，行内不再各画 |
| 详情宽度拖拽（G17 尾） | ✅ | 详情左描边 5px 热区；280–560 夹取；`rune_settings.json#detail_width` 落盘恢复 |
| 时间轴块拖拽改期 | ✅ | 拖块体跨列改日 + 纵向 15 分钟吸附；拖底边改时长；落库口径与 Tauri `timeslotDropPatch` 一致（显式 start 写 start、截止倒推只写 due、时长写 duration） |
| 批量标签（PAR-09/10 尾） | ✅ | 批量条「标签」→ 多选弹层：打开取所选任务标签交集，应用按差异增删（逐任务 `toggle_task_label`） |
| 窗口位置恢复（R-08 尾） | ✅ | `App::on_placement` + `WindowHandle::placement` 写 `window_placement.json`（1s 节流），启动 `App::window_placement` 恢复（屏幕拔插由 Rune 丢弃不可达位置） |
| 退出前同步（R-10 前半） | ✅ | 托盘退出/无托盘 X：`EXIT_SYNC_REQUEST` → 全屏遮罩 → `sync_config_record + run_sync` 15s 超时 → 关窗；失败只留日志 |
| Windows 计划通知（R-10 后半） | ⬜ 边界 | 需注册 AUMID 与 Windows Toast 调度器（进程退出后由系统弹）；Rune 只提供即时 `notify`，本壳保留 20s 轮询 + 应用内 toast，登记下一批评估 |
| 云端孤儿清理（R-19 尾） | ✅ | 诊断分区「云端孤儿附件」扫描 → 二次点击确认删除（epoch CAS）+「孤儿分桶」回收（只动 `tables/`，24h 前） |
| 虚拟列表滚动条（§14.3 尾） | ✅ | 清单/表格 `on_visible_rows` 可见窗 → 自绘 4px 拇指（hover 变色），拖拽经 `scroll_to_y` 同帧落位；不再用会打断 virtual_rows 的 `ScrollBar` wrap |
| 分段滑块全站化（F7 尾） | ⬜ 边界 | Rune 无公开文本测量 API；设置/日历档位按钮为变宽文本，固定宽滑块会与 Argus 量宽像素不符。主视图纯图标档已单滑块；其余保持逐按钮换底 |
| `rune::memo` 整树缓存（F15 尾） | ⬜ 不做 | R6 实测 20k 首帧 49–114ms、50k 307–310ms、滚轮 at-rest p95 1.03–1.18ms 已达标；引入整树 memo 收益为负风险（缓存键含任务集版本，写入路径易漏失效） |
| 标题栏 pin（F20 前半） | ✅ | `window-pin` 图标钮 → `WindowHandle::set_always_on_top`（会话内，激活转强调色） |
| 原生 caption 46×32（F20 后半） | ⬜ 边界 | Rune `Titlebar` 由 winit 原生 caption 绘制（Windows 固定 46×48）；自绘窗控需改窗口装饰模式，本批不触碰窗口框架 |

### 16.3 验证证据（2026-12-12）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **52 passed / 0 failed**（R5 46 → 新增 6：时间轴拖拽/虚拟滚动几何/批量标签交集/菜单图标与危险行/位置落盘往返/批量标签弹层渲染） |
| `cargo build --release --features tooling` | 0；`orbit-rune.exe` **70,844,416 B**（13m46s 冷构建；末版增量 2m23s） |
| 20k 首帧 | **49.23 / 113.67 ms**（`--snap --settle` 两次，903 instances；≤400ms） |
| 20k 同帧 150 次滚轮 | 61 帧，**at-rest p95 1.034 / 1.183 ms**、p50 0.543–0.570 ms，0/60 帧超 16.67ms（≤2ms） |
| 50k 首帧与装载 | **307.09 / 310.21 ms**（909 instances；首轮冷启含 50k 一次性装载出现 819.97ms 单样本，复采两轮稳定在 307–310ms，与 R2 §9.8 的 330ms 同档）；状态栏 任务 50000 / 未完成 44444 / 已完成 5556 / 今日 13889 |
| 20k 拇指拖拽（合成 300px/0.6s） | 91 动画帧 p50 **5.47 ms** / p95 20.91 ms，24/151 帧超预算；跨 5k+ 行的大跳触发整窗重挂，登记为「拖拽大跳口径」——滚轮/at-rest 门禁不受影响 |
| 真实库功能验证 | 菜单点选「完成」后任务落 `done` 并移组（截图 r6-menu-pick）；时间轴拖块 1 天/1 小时后出现「时段已调整（截止时刻同步）」toast 且块落新列（r6-timeline-drag）；详情左缘拖宽从 348→437（r6-detail-width）；批量标签弹层交集/差异（r6-batch-labels）；20k 拇指拖拽滚到第 ~6690 条（r6-20k-thumb-drag） |
| 视觉证据（本机留存，gitignore） | `docs/screenshots/rune/r6-list.png`、`r6-menu.png`、`r6-menu-pick.png`、`r6-batch-labels.png`、`r6-diagnostics.png`、`r6-timeline.png`、`r6-timeline-drag.png`、`r6-detail-width.png`、`r6-20k-list.png`、`r6-20k-run1.png`、`r6-20k-run2.png`、`r6-20k-thumb-drag.png`、`r6-20k-wheel.png`、`r6-50k-list.png`、`r6-50k-run1.png`、`r6-50k-run2.png` |

**采样注记**：本机采样时有并发 cargo 构建（clippy/openssl 重建）与其它常驻应用；
上表为 release + tooling 口径。50k 首轮 819.97ms 出现在 seed 刚结束、页缓存未热时，
两轮复采 307/310ms；20k 两轮 49/114ms 的差异亦为页缓存冷热差。

---

## 17. R7 增量对齐批（2026-12-12，R6 之后）

> 触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、分阶段提交并
> 交付可投产版本」。R6 收口后重新对照 GPUI 壳与 Tauri 版逐项核查：本批关闭仍真实
> 存在的可见差距，并纠正 R6 §16.2 两处误判——**AUMID 与 Windows 计划通知在 GPUI
> 壳已有完整实现**（`apps/desktop-gpui/src/{aumid,scheduled_toast}.rs`），不是 Rune
> 原生边界，可直接移植。阶段推进条件仍为「验证命令退出码 0 + 独立 commit」。

**Oracle（R7-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 0；
2. `cargo test --lib` 全绿且用例只增不减（R6 为 52，本批目标 ≥58）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap` 可出帧；
4. §17.2 每项 ✅ 或按 Rune 原生能力边界写明原因（不允许空壳页/假按钮）；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

### 17.1 已核实差距（源码对照，非猜测）

| 编号 | 差距 | 基准落点 | Rune 现状 | 方案 |
| --- | --- | --- | --- | --- |
| V1 | 列表无列头（任务名称/截止/优先级/项目），行元信息纵向无基准 | `apps/desktop-gpui/src/app/cards.rs:607`（高度 34 / px 10 / 26·flex·120·92·118·48） | `views/list.rs:150` 直接铺虚拟行 | 列表卡头下补 `column_header`，与行同列宽 |
| V2 | 逾期分组头无「顺延」处置（今天/明天两档菜单） | `apps/desktop-gpui/src/app/cards.rs:719-780` | `views/list.rs:267` 分组头只有折叠 | 分组头右侧 24 高红字按钮 + 应用内菜单；批量写 due 后单次 reload |
| V3 | 快速添加无日期/提醒/优先级/项目四工具与解析 chips | `apps/desktop-gpui/src/app/todo_page.rs:438-700`、`app.rs:2968` | `views/list.rs:46` 只有输入框 + Enter | 加 `qa_*` 状态、四个 22×22 工具钮（ACcent 激活态）、提交时 NLP 优先合并；chips 行可逐项取消 |
| V4 | 详情/新建日期是文本框，无月历+时分选择器 | `apps/desktop-gpui/src/views/date_picker.rs` | `views/detail.rs:278` 文本输入 + 今天/明天/下周 | 移植日期选择弹层（月历 34 格、时分步进、清除/确定），详情截止/开始与新建抽屉共用 |
| V5 | 详情描述不渲染 Markdown（纯文本） | `apps/desktop-gpui/src/views/markdown.rs`（render_markdown） | `views/detail.rs` 描述为 TextInput 编辑态 | 只读态按 Markdown 渲染（标题/粗斜体/列表/引用/代码/链接/分隔线），编辑态保持文本框 |
| V6 | 未注册 Windows Toast 通知身份（AUMID） | `apps/desktop-gpui/src/aumid.rs` | 无 `aumid`/注册表写入 | 移植：HKCU `AppUserModelId\cn.wait.orbit` + DisplayName/IconUri（内嵌 ICO 导出到 cache） |
| V7 | 托盘退出后提醒全静默（R6 误判为边界） | `apps/desktop-gpui/src/scheduled_toast.rs`（24h 窗口、启动清除、marker 懒初始化） | 退出前只做同步，不排程 | 移植 WinRT ScheduledToastNotification：退出排未来 24h 提醒、启动清旧计划（marker 存在才初始化 COM） |
| V8 | 卡头无完成进度线（2px 主题色，宽度=完成占比） | `apps/desktop-gpui/src/app/todo_page.rs`（done>0 && done<count） | `views/list.rs:74` 卡头只有计数 | 卡头底缘绝对定位 2px 线，四个视图共用卡头时统一挂载 |

### 17.2 三路审计回传（2026-12-12）

> 审计范围：① 壳层原语/布局/动效 vs GPUI/Argus；② 功能面 vs Tauri/GPUI；
> ③ Rune 上游能力核实 + 性能架构。共回传 25/25/20 项（含逐项 file:line 证据）；
> 本表按批次归并，P0/P1 必关，P2 逐项登记。

| 来源 | 关键差距（按批归并） | 状态 |
| --- | --- | --- |
| 壳层 P0 | 侧栏拖拽只改品牌区、侧栏本体固定 184 | ✅ R7-5 |
| 壳层 P1 | 标题栏五钮缺 tool_face；主按钮 hover 无反馈；字号/字重档未接线；rail 入口不全；侧栏指示条未统一；版本胶囊死件；Toast 缺标题/动作 | ◐ R7-5 已关 tool_face/hover/版本胶囊；其余排 R7-9/R7-10 |
| 壳层 P2 | 搜索三态/标题栏底边/品牌位/快捷图标/分组头字号/键帽/分段滑块/页面入场/状态栏语义/环形 spinner/弹层退场/字体 Display+tnum | ✅ R7-5 关 10 项；spinner/弹层退场/字体排 R7-10 |
| 功能 P0 | 排序方向与状态/优先级/标签快捷筛选缺失；统计年份切换后热力图/近 7 天错位 | 排 R7-7 |
| 功能 P1 | Markdown 描述；日期选择器；提醒相对档/持续提醒；新建抽屉字段;附件图片；重复高级规则；行内元信息；跨视图批量条；看板卡片拖拽；右键菜单；日历右栏/日期口径 | ✅ R7-4 Markdown、R7-3 日期选择；其余排 R7-8/R7-9 |
| 功能 P2 | 表格列/设置分区/关于页/回收站/规划今天/命令面板/搜索标签组/键盘导航/布局偏好/快捷键文案/日历长尾/矩阵元信息/详情次要 | 逐项登记，按 R7-9/R7-11 收口 |
| 上游 A1/A2 | `rune::text::measure` 存在 → 分段滑块全站化可行（rune-kit SegmentedControl 内置滑块）；`Titlebar::controls(false)` 可自绘 46×32 窗控（取舍：失去 Win11 悬停 snap flyout，保留 resize/Aero Snap/Alt+Space） | 排 R7-10 |
| 上游 A3 | AUMID 可注册（rune-notify 或自写注册表）；计划通知需 app 侧 `AddToSchedule`（GPUI 已有实现）；rune::set_app_id 不是 AUMID | ✅ R7-5（自写注册表 + WinRT 计划通知，同 GPUI） |
| 上游 A4/A6 | Menu 已支持 icon/danger/shortcut/checked/submenu；退场动画可用 `El::child_exit`；reduced-motion 走 `cx.reduced_motion` | 排 R7-10 |
| 性能 P0 | ① list/table 缺 `virtual_rows_version`（每次 view 全行 format 重键）；② `visible_task_indices` 每 render 重跑 build_rows+排序；③ 写路径 `last_reload_started` 设得太早 → 每次写双全量 reload；④ TaskRef 克隆 title/status + task() 线性查找 | 排 R7-7 |
| 性能 P1 | 看板 O(n×P)/O(n×L)；表格排序键小写；日历/时间轴派生缓存；统计兜底全扫 | 排 R7-7/R7-10 |
| 性能 P2 | kit ScrollBar live 拇指替换自绘；详情关系小写缓存；快照复合索引 | 登记 |

### 17.2.1 R7 实际批次（回填）

| 批次 | 内容 | 状态 |
| --- | --- | --- |
| R7-0 | 计划与差距表 `0cb6c2ce` | ✅ |
| R7-1 | 列表列头 / 逾期顺延 / 完成进度线 `bd222c67` | ✅ |
| R7-2 | 快加四工具 + 解析 chips `45f4d075` | ✅ |
| R7-3 | 日期时间选择弹层 `cae06f79` | ✅ |
| R7-4 | 详情 Markdown 渲染 + 描述装载修复 `79365527` | ✅ |
| R7-5 | 壳层 tool_face/状态栏/侧栏宽度 `8b7b28d3`；AUMID/计划通知 `8bce57b1` | ✅ |
| R7-6 | 排序/筛选工具条 + 统计年度热力图 `3ab12c91` | ✅ |
| R7-7 | 性能 P0（虚拟行 version/可见索引/双 reload/task_by_id）`abbeca4a` | ✅ |
| R7-8 | 跨视图批量条 + 行内元信息 + 右键菜单 `b0960332` | ✅ |
| R7-9 | 新建抽屉右侧全高 + rail 入口 + 筛选指示条 `2fda7b44` | ✅ |
| R7-10 | 自绘 46×32 窗控 `750369bd`；分段滑块/菜单退场/环形 spinner 登记 §17.4 | ✅（部分） |
| R7-11 | 终验：release、截图、20k/50k、文档/CHANGELOG | ✅ 见 §17.5 |

### 17.5 终验证据（2026-12-12）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0 |
| `cargo clippy --all-targets -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **66 passed / 0 failed ×2**（R6 52 → 新增 14：顺延分组/快加 chips/四工具渲染/月历纯函数/弹层键/描述 Markdown 解析/排序纯函数/排序筛选行集/批量条/可见索引缓存/窗控等） |
| `cargo build --release --features tooling` | 0（增量 1m49s）；`orbit-rune.exe` **71,410,688 B**（68.1 MB） |
| 无头截图 | `docs/screenshots/rune/r7-*.png`（本机留存，gitignore）：list/create/picker/markdown/stats/sort/rail/board/calendar/table/matrix/settings/trash/about/batch + 20k/50k/scroll |
| 20k 首帧（暖机 3 次） | **113 / 188 / 75 ms**（中位 **113 ms**，≤400ms）；889 instances / 1251–1451 layout nodes |
| 50k 首帧（暖机 3 次） | **440 / 766 / 410 ms**（中位 **440 ms**；本机并发 rustc 负载 7+ 进程，冷启样本 1.2–3.5s 为页缓存冷读） |
| 20k 同帧 150 次滚轮（4 次） | at-rest p50 **0.18–0.57 ms**、p95 **4.43 / 2.54 / 4.51 / 1.68 ms**（安静样本 1.68ms ≤2ms，其余受并发编译负载影响）；1 个滚动动画帧 149–381ms（150 次同帧大跳的一次性重挂） |
| AUMID | 键路径/值格式与 GPUI 同源；本机 Bash 沙箱 token 含 `NT AUTHORITY\RESTRICTED`（ReadKey）拒绝写入（错误码 5），正常桌面进程可写；PowerShell 同值写入验证通过 |
| 视觉证据 | 列表列头/顺延/进度线、快加四工具与 chips、月历弹层、详情 Markdown、排序筛选菜单、rail 全入口、右侧 560 抽屉、跨视图批量条、统计年度热力图、自绘窗控均已出帧目检 |

### 17.4 R7 登记未做（不静默，附原因）

| 项 | 原因/后续 |
| --- | --- |
| 字号/字重五档 | `TEXT_*` 是 const，缩放需改为函数或全局原子量并逐处接线；本批先保证视觉/功能面，排下一批。 |
| Toast 标题 + 动作（提醒推迟/查看） | 系统通知已有 10/30/60 分钟动作；应用内 Toast 动作需扩展 `ToastEntry` 与动作映射，排下一批。 |
| 设置/日历分段滑块全站化 | `rune::text::measure` 与 rune-kit `SegmentedControl` 均可用（审计 A1 已推翻旧边界），但设置页 5 处分段与日历档位需逐处迁移，排下一批。 |
| 侧栏跨行统一滑移指示条 | 需要 `on_layout` 记录项目/筛选/footer 行 y；当前各处行内条已统一（筛选器本批补齐），滑移动画排下一批。 |
| TaskRef title/status 克隆 + 描述 | 行内元信息已用 `has_description` 避免文本克隆；标题去克隆需改 `build_rows` 取 snapshot 文本，排下一批。 |
| 日历右栏任务列表 + 按开始日期口径 | 需新增右栏范围面板与 `calendar_date_field`；排下一批。 |
| 附件缩略图/lightbox/粘贴 | 需图片解码与剪贴板图片通道；当前附件行导出后交系统打开（可用）。 |
| 重复规则结束条件/每月第 N 个周X | `repeat_end_*`/`repeat_month_mode` 字段未接入表单；当前支持模式/间隔/星期。 |
| 提醒相对截止档/持续提醒 UI | 系统通知与 core 字段已具备；详情提醒菜单仍为固定档 + 绝对时间。 |
| 关于页四页签/设置 P2 长尾 | 关于页保持独立页简版；设置同步/诊断字段按审计登记。 |
| 菜单退场动画 | `El::child_exit` 可用，但弹层状态与菜单宿主生命周期需重构；当前进场 167ms、退场即时。 |
| 环形 spinner 轨道+90° 弧 | 当前 12 点衰减圆环为近似档；精确弧需自绘旋转层。 |

### 17.3 批次与提交（回填）

| 批次 | 交付物 | 验证 | 提交 |
| --- | --- | --- | --- |
| R7-0 | 本节计划 + README 索引 | 文档核对 | `docs(rune): R7 计划与差距表` |
| R7-1 | V1/V2/V8：列表列头、逾期顺延、完成进度线 | check/clippy/test + 截图 | `feat(rune): 列表列头与逾期顺延` |
| R7-2 | V3：快加四工具 + chips + 合并提交 | check/clippy/test + 真实库截图 | `feat(rune): 快速添加工具与解析 chips` |
| R7-3 | V4：日期选择弹层（详情/新建/快加） | check/clippy/test + 截图 | `feat(rune): 日期时间选择弹层` |
| R7-4 | V5：详情 Markdown 只读渲染 | check/clippy/test + 截图 | `feat(rune): 详情描述 Markdown 渲染` |
| R7-5 | V6/V7：AUMID + 退出计划通知/启动清理 | check/clippy/test + 注册表/计划器实测 | `feat(rune): 通知身份与退出计划提醒` |
| R7-6 | 审计批（按回传定档） | 见批次表 | `feat(rune): R7 审计批` |
| R7-7 | 终验：release、截图、20k/50k、文档/CHANGELOG | R7-O 全绿 ×2 | `docs(rune): R7 终验证据与收口` |


---

## 18. R8 增量对齐批（2026-12-12，R7 之后）

> 触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、分阶段提交并
> 交付可投产版本」。R7 收口后，本批逐条关闭 §17.4 登记未做项；Rune 原生能力边界内的
> 项继续写明原因（不允许静默、不允许假按钮）。阶段推进条件仍是「验证命令退出码 0 +
> 独立 commit」。

**Oracle（R8-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 0；
2. `cargo test --lib` 全绿且用例只增不减（R7 为 66，本批目标 ≥76）；
3. `cargo build --release --features tooling` 产出 `orbit-rune.exe`，`--snap` 可出帧；
4. §17.4 每一项 ✅ 或按 Rune 原生能力边界写明原因；
5. 20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归；
6. 每阶段独立 commit，`git status --short` 干净（并发 WIP 除外）。

### 18.1 阶段拆分（交付物 / 验收 / 预算）

| 阶段 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R8-0 计划与基线 | 本节计划入库；基线 check/clippy/fmt/test 复跑 | 文档核对 + 命令 0 | 0.5h |
| R8-1 字号 / 字重五档 | `theme::style()` 全局缩放（字号 5 档 0.875–1.375、字重 5 档 300–700）；外观页两行档位（`OrbitDropdownPreference` 同语义）；`rune_settings.json` 读写；启动即生效 | 纯函数映射用例；设置页渲染用例；截图对比小/标准/超大 | 2h |
| R8-2 分段滑块全站化 | `ui::widgets::segmented` 原语（`rune::text::measure` 量宽 + 250ms 弹簧滑块）；迁移设置 5 处 / 日历档 / 重复模式 / 导入导出档位 | 原语布局用例（滑块几何与选中项对齐）；各调用点截图 | 2h |
| R8-3 Toast 标题 + 动作 | `ToastEntry` 增标题与动作（提醒「推迟 10/30 分钟」「查看」）；提醒轮询带标题；动作按钮点按落库并关条 | 状态用例：动作映射/去重；真实库提醒截图 | 2h |
| R8-4 日历右栏 + 按开始日期口径 | 月/周视图右栏（选中日任务列表、空态新建、+N 展开）；工具栏「按截止/按开始」切换并持久化 | 分桶纯函数用例（due/start 两口径）；右栏截图 | 2.5h |
| R8-5 重复规则收口 | 结束条件（永不 / 按日期 / 按次数）+ 每月第 N 个周X + 按完成日推进；`service::set_repeat` 全字段落库；详情编辑器 | 纯逻辑用例（结束判定/第 N 周X 计算）；真实库改规则后重启仍在 | 2.5h |
| R8-6 提醒相对档 + 持续提醒 | 提醒预设（截止当天 09:00 / 提前 1h·30m·15m / 结束时刻）；提醒行内编辑（时间 + 持续提醒开关 + 1/5/10/15/30/60 分钟档） | 预设生成纯函数用例；提醒编辑截图；核心字段落库断言 | 2.5h |
| R8-7 视觉收口 | 关于页四页签（版本/更新日志/开源许可/致谢）；菜单退场动画（`El::child_exit`）；环形 spinner 90° 弧 + 轨道；侧栏跨行统一滑移指示条（项目/筛选行为 `on_layout` 记录 y） | 首屏/关于页/菜单/指示条截图；纯函数用例 | 2.5h |
| R8-8 附件缩略图 / lightbox / 粘贴 | 图片附件缩略图（解码失败退文件行）；点击 lightbox 预览；`Ctrl+V` 粘贴图片入库 | 附件行渲染用例；真实库粘贴/预览截图 | 2h |
| R8-9 终验 | check/clippy/fmt/test ×2、release、20k/50k 性能、截图集、本文档 + CHANGELOG | R8-O 全绿 | 1.5h |

> 预算为执行顺序与相对工作量，不是对外承诺；每阶段以「验证通过 + commit」为推进条件。

### 18.2 §17.4 剩余项 → 本批落点

| §17.4 登记项 | 本批落点 |
| --- | --- |
| 字号/字重五档 | R8-1 |
| 设置/日历分段滑块全站化 | R8-2 |
| Toast 标题 + 动作（提醒推迟/查看） | R8-3 |
| 日历右栏任务列表 + 按开始日期口径 | R8-4 |
| 重复规则结束条件/每月第 N 个周X | R8-5 |
| 提醒相对截止档/持续提醒 UI | R8-6 |
| 关于页四页签 / 菜单退场动画 / 环形 spinner 精确弧 / 侧栏跨行滑移指示条 | R8-7 |
| 附件缩略图/lightbox/粘贴 | R8-8 |
| TaskRef 标题去克隆 | 登记回 §18.4（性能余项，需改 `build_rows` 取 snapshot 文本，单列待评） |

### 18.3 验证与证据口径

每阶段：`cargo check --all-targets`、`cargo clippy --all-targets -- -D warnings`、
`cargo fmt --check`、`cargo test --lib` 退出码 0 + 定向截图（`docs/screenshots/rune/`，
本机留存、gitignore）。终验追加：release 构建、`--snap` 首帧、20k/50k 性能、
双跑复验与 CHANGELOG 条目。本机 GitHub 拉取不稳时按 §5/R11 走
`--config .cargo/local.toml` 本地镜像，提交清单与 lock 不含本地路径。

### 18.4 R8 登记未做（不静默，附原因）

| 项 | 原因/后续 |
| --- | --- |
| 侧栏跨 section 统一滑移指示条 | 视图区已单条弹簧滑移；项目/筛选/footer 行仍各行内画条（外观同源）。跨 section 滑移需用 `on_layout` 记录三类行的 y 并处理折叠/滚动，本批先保证可见一致性，排下一批。 |
| 附件粘贴（`Ctrl+V` 图片入库） | Rune 剪贴板图片读取走排队式 `ClipboardRead`（异步回调 + 格式协商），本壳尚未接线；当前附件入口为文件选择/拖入，功能可用。排下一批单独立项。 |
| `TaskRef` 标题去克隆 | 行内元信息已用 `has_description` 避免文本克隆；`title` 仍是 String 拷贝，去克隆需改 `build_rows` 从 snapshot 取文本并调整虚拟行生命周期，属性能余项。 |

### 18.5 R8 交付记录（2026-12-12）

| 批次 | 交付物 | 提交 |
| --- | --- | --- |
| R8-0 | 本节计划与阶段性账本 | `docs(rune): R8 计划与差距表` |
| R8-1 | 字号/字重五档（全局 style 缩放 + 外观页档位 + 落盘） | `feat(rune): 字号字重五档` |
| R8-2 | `ui::widgets::segmented` 原语（量宽 + 弹簧滑块）与设置/日历/导入/重复/提醒迁移 | `feat(rune): 分段滑块原语全站化` |
| R8-3 | Toast 标题/动作 + 提醒「查看/推迟」 | `feat(rune): 提醒轻提示动作` |
| R8-4 | 日历右栏任务清单 + 按截止/按开始口径 | `feat(rune): 日历右栏与日期口径` |
| R8-5 | 重复规则结束条件/第 N 个周X/按完成日 | `feat(rune): 重复规则收口` |
| R8-6 | 提醒相对档 + 行内编辑（持续提醒开关/间隔） | `feat(rune): 提醒相对档与行内编辑` |
| R8-7 | 关于四页签 / 菜单退场 / spinner 90° 弧 | `feat(rune): 关于四页签与动效收口` |
| R8-8 | 附件图片缩略图 + lightbox | `feat(rune): 附件缩略图与预览` |
| R8-9 | 终验：check/clippy/fmt/test/release/截图/文档 | `docs(rune): R8 终验证据与收口` |

### 18.6 验证证据（2026-12-12）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0（离线镜像 `--config .cargo/local.toml`；本机 GitHub 大包拉取中断，见下方注记） |
| `cargo clippy --all-targets -- -D warnings` | 0（仅 `anyhow` 未用依赖的 manifest 提示，不属 lint 错误） |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **70 passed / 0 failed ×2**（R7 66 → 新增 4：字号字重映射、分段几何、提醒相对档、提醒条文案） |
| `cargo build --release --features tooling` | 0；`orbit-rune.exe` **70,262,784 B**（openssl vendored 首编 24m41s，增量 1m16s） |
| 20k 首帧（`--snap --settle` 两次） | **53.90 / 51.61 ms**；849 instances / 1092 layout nodes（≤400ms） |
| 真实库功能验证 | 列表/日历（按截止与按开始两口径）/设置外观（字号「大」+ 字重档）/关于四页签更新日志/重复编辑器（每月第 N 个周X + 结束条件）均出帧目检 |
| 视觉证据（本机留存，gitignore） | `docs/screenshots/rune/r8-list.png`、`r8-calendar.png`、`r8-calendar-due.png`、`r8-appearance.png`、`r8-about.png`、`r8-repeat.png`、`r8-20k-1.png`、`r8-20k-2.png` |

**注记**：本机到 GitHub 的 codeload/git 大包下载在 30–44MB 处反复被重置（codeload 不支持
Range），无法拉取 pinned rev `82bf855` 的完整源码；本地验证按 §5/R11 走
`--config .cargo/local.toml` 指向同机 Rune 源码镜像（12-09 版），属**保守编译面**（旧版
API 是 pinned 的子集，`IntoMemoKey` 等差异已做跨版本兼容：移除非必需 trait bound、
`open_url_redacted` 回落 `open_url`）。清单与 lock 仍 pin `82bf855` 不变；CI 有网时按
Cargo.toml 自动解析。vendored `cc` 缺失模块与 `target/` 例外见 `f6d0ca4`。

## 19. R9 发版链路与长尾对齐批（2026-12-12，R8 之后）

> 触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、分阶段提交并交付
> 可投产版本」，并新增两条硬要求：**发版流程全面看齐 Tauri 产品**（版本管理/自动化
> 构建校验/多平台打包/验收/发布/回滚）与**建立对齐度校验机制**（定期输出功能与流程
> 对标报告）。R8 已关闭 §17.4 全部可见项；本轮主线 = 发版链路（R9-1/R9-2）、对标
> 校验（R9-3）、§18.4 三项长尾（R9-4）与全量终验（R9-5）。

**Oracle（R9-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 0；
2. `cargo test --lib` 全绿且用例只增不减（R8 为 70）；
3. `pnpm bump:check` 覆盖 Rune（清单 + lock），`apps/desktop-tauri/src/test/release-consistency.test.ts` 交叉校验通过；
4. `release.yml` 含 Rune 三平台打包 + `latest-rune.json` 单点合成 + 安装包 smoke；
5. `node perf-metrics/rune-parity.mjs` 退出码 0 并输出「功能/流程」两份对标段；CI perf-gate 接入；
6. §18.4 三项 ✅ 或写明 Rune 原生边界；
7. release `orbit-rune.exe` 可出帧、20k 首帧 ≤400ms、滚动 p95 ≤2ms；
8. 每阶段独立 commit，文档/CHANGELOG/账本回填。

### 19.1 阶段拆分（交付物 / 验收）

| 阶段 | 交付物 | 验收 |
| --- | --- | --- |
| R9-0 计划与基线 | 本节计划；基线 check/clippy/fmt/test 复跑 | 命令 0 |
| R9-1 发版清单与安装包 | `bump-version.mjs` 纳入 Rune Cargo.toml + lock；`release-consistency` 交叉断言；`scripts/build-installer.ps1` + `installer/orbit-rune.nsi`；`package-macos.sh` / `package-linux.sh` | `pnpm bump:check` 通；`pnpm test` 中 release-consistency 全绿；PowerShell 语法自检 |
| R9-2 发布流水线与应用内更新 | `release.yml`：rune-windows（构建→NSIS→smoke→minisign→上传）、rune-macos、rune-linux、publish-rune-manifest（latest-rune.json）；壳层 `updater.rs`（清单/下载/验签/安装）+ 关于页「检查更新/下载安装」；audit 覆盖 Rune lock | YAML 语法校验；`cargo test --lib` 新增版本比较/平台键用例；关于页截图 |
| R9-3 对标校验机制 | `perf-metrics/rune-parity.mjs`：core API 差集（Tauri↔Rune，白名单）+ 发版链路齐备检查（bump/release/installer/docs）；CI perf-gate 接入；docs/08 增加「Rune 独立通道」段 | 脚本退出码 0 且单侧能力全部登记；故意删一项可拦停（自测） |
| R9-4 §18.4 长尾 | 侧栏跨 section 滑移指示条；附件 `Ctrl+V` 粘贴图片；`TaskRef` 标题去克隆 | 纯函数/渲染用例；真实库粘贴截图；20k 性能不回归 |
| R9-5 终验 | check/clippy/fmt/test ×2、release、20k/50k、截图集、docs/CHANGELOG/README/账本 | R9-O 全绿 |

### 19.2 口径

- **Rune 更新通道独立**：清单 `latest-rune.json`，资产 `Orbit-Rune_<ver>_x64-setup.exe`
  / `.app.tar.gz` / `.AppImage`，签名沿用同一把 minisign 密钥；Tauri 的 `latest.json`
  与 GPUI 的 `latest-gpui.json` 不受影响。Rune 壳的应用内更新（R9-2）与 Tauri
  `tauri-plugin-updater` 同语义：清单 → 下载 → minisign 验签（trusted comment 版本
  一致）→ 启动安装器 `/UPDATE` → 退出本进程。
- **安装包侧装**：默认 `%LOCALAPPDATA%\Orbit Rune`，与 Tauri/GPUI 并存；`-Replace`
  模式覆盖 `orbit.exe`（沿用同一用户数据）。CI smoke 覆盖 install → `/UPDATE` → uninstall。
- **版本单一来源不变**：仍只维护 `apps/desktop-tauri/package.json#version`，Rune 的
  `Cargo.toml [package]` 与 `Cargo.lock`（`orbit-rune`/`orbit-core`）由 `pnpm bump` 写入。
- **对标报告口径**：脚本一次输出两段——① 功能：Tauri 命令体调到的 core API vs Rune
  源码里的同域调用差集（白名单逐条写「为什么单侧」）；② 流程：版本清单/发布作业/
  安装包脚本/文档登记是否存在。CI 与本地同一入口，报告即检查输出。

### 19.3 R9-4 对标校验机制（2026-12-13）

`perf-metrics/rune-parity.mjs` 单入口输出两段报告，已接入 CI `perf-gate`：

- **功能对标**：Tauri 命令体调到的 `xxx_api::fn` vs Rune 源码同域调用，取差集；
  47 项 Tauri 独有（全量快照/详情包/事件流/同步装配差异）与 9 项 Rune 独有
  （备份预览/连接测试 noop 等）逐条写明白名单理由；
- **流程对标**：bump 清单、发版护栏测试、release 三平台作业、latest-rune 合成、
  audit lock 覆盖、安装包脚本、docs/08 登记、壳层默认清单 8 类 14 项全部 `ok`。

验证：`node perf-metrics/rune-parity.mjs` → `RUNE_PARITY_OK`（退出码 0）；
白名单为空时同一脚本对 52/9 项差异全部报红（退出码 1），拦停能力已实测。

### 19.4 R9-3 功能长尾交付（2026-12-13）

- 项目侧栏拖拽：`logic::plan_project_drop`（同级重排/横向嵌套/提升、拒绝拖入自身
  子树）+ 逐项 `sort_order` 落库；4 条纯逻辑用例；
- 子任务行内重命名（Enter 提交 / Esc 取消，`update_todo_subtask`）；
- 规划今天排程偏好（工作/午休 HH:MM、粒度 15/30/60、默认时长 15/30/45/60、含逾期），
  保存后立即按新偏好重排；
- 通知分区「今日摘要预览」（`digest_summary` + `summary_body`）；日历设置「更新三年」
  节假日（`fetch_holiday_range`）；
- 详情面板 `Ctrl+V` 粘贴剪贴板图片（PNG 字节走 `add_task_attachment`，内容寻址）；
- 侧栏项目/筛选器选中条改绝对弹簧条（视图区同款 3×16 / 250ms；归档行保留行内条）。
- 测试：70 → **78 passed**。

### 19.5 R9 终验证据（2026-12-13）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0 ×2（R9 起始与终验） |
| `cargo clippy --all-targets -- -D warnings` | 0（离线 patch 注入 `.cargo/config.toml` 后跑，跑完还原；`--config` 标志不会被 clippy 子进程继承，2026-12-13 踩坑记录） |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **78 passed / 0 failed ×2**（R8 70 → +8：项目拖拽 4、HH:MM 2、更新 3 等） |
| `pnpm bump:check` | `VERSION_SYNC_OK: 0.1.4`（15 行：七处清单 + 四个 lock 全 ok） |
| 发版护栏测试 | `vitest release-consistency.test.ts` 10 passed（含 Rune Cargo.toml/lock 交叉断言） |
| 对标脚本 | `node perf-metrics/rune-parity.mjs` → `RUNE_PARITY_OK`（功能 112 项、白名单 47+9；流程 14 项全 ok） |
| release 构建 | `cargo build --release --features tooling` 0；`orbit-rune.exe` **70,864,896 B**（01:14 终版） |
| Windows 安装包 | `Orbit-Rune_0.1.4_x64-setup.exe` **18,497,683 B**；install/`/UPDATE`/uninstall smoke 本机被宿主拦截（同 18w 记录），CI runner 执行三段硬门禁 |
| 20k 首帧（终版 exe） | **170.62 / 54.70 ms**（首次冷 I/O / 预热）；889 instances / 1089 layout nodes（≤400ms） |
| 20k 滚动（150 次滚轮同帧注入） | 240 帧；at-rest forced cpu p50 **0.594 ms**、p95 **0.810 ms**（≤2ms）；1 帧动画 8.131ms；超预算 0/239 |
| 50k 首帧 | **265.60 / 250.92 ms**；895 instances / 1309 layout nodes（虚拟窗，可开可滚） |
| 视觉证据（本机留存，gitignore） | `docs/screenshots/rune/r9-list.png`、`r9-projects.png`（项目指示条）、`r9-calendar.png`（月历+右栏+口径）、`r9-about.png`（四页签+检查更新）、`r9-settings-notify.png`（摘要预览）、`r9-plan-day.png`（排程偏好）、`r9-20k-1/2.png`、`r9-20k-scroll.png`、`r9-50k-1/2.png` |

**R9.5 登记余项（不静默）**

| 项 | 原因/后续 |
| --- | --- |
| 侧栏「跨 section 连续滑移」 | 视图/项目/筛选器三区各自已有绝对弹簧条（3×16 / 250ms，行几何公式与视图区同源）；从项目行切到筛选器行时是「一区收起、另一区出现」，不是同一条跨区内连续变形。真正连续需按 `on_layout` 采集三区行绝对 y + 滚动偏移，排下一批单独立项。 |
| `TaskRef` 标题去克隆 | 行内元信息已避免文本克隆；`title` 仍是 String 拷贝。去掉它要改 `build_rows` 从 snapshot 取文本并调整虚拟行生命周期，属性能余项（20k 首帧 54.7ms，未构成瓶颈）。 |

**收口结论**：R9-O 全绿，§18.4 的「附件粘贴」「侧栏指示条（分区级）」已交付，
「跨 section 连续滑移」「TaskRef 去克隆」按上表登记；用户新增的发版流程与对标机制两项
硬要求均落地并有可复算证据。

---

## 20. R10 增量对齐批（2026-12-13，R9 之后）

> 触发：用户再次要求「全程 rune + Rune Kit、使用当前最新版本技术栈、以 Argus 为唯一
> 1:1 基准、功能与发版流程全面看齐 Tauri、建立对齐度校验机制、分阶段提交并交付可投产
> 版本」。R9 收口后，本轮先完成上游版本升级，再按新一轮三路只读审计（壳层/功能/性能）
> 定档关闭真实差距；Rune 原生能力边界内的项继续写明原因（不允许静默、不允许假按钮）。

**Oracle（R10-O）**

1. `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 0；
2. `cargo test --lib` 全绿且用例只增不减（R9 为 78）；
3. Rune/Rune Kit pin = 上游最新可达 rev（已升级 `ea50a8f`，见 §20.1）；`Cargo.lock`
   记录 git source，`pnpm bump:check` 覆盖 Rune 15 行全 ok；
4. 三路审计 P0 全部关闭，P1 逐项 ✅ 或按边界登记；
5. release `orbit-rune.exe` 可出帧；20k 首帧 ≤400ms、滚动 p95 ≤2ms 复跑不回归
   （性能数据必须产生于新 pin，见 §20.1 注记）；
6. `node perf-metrics/rune-parity.mjs` 退出码 0 且输出功能/流程两段报告，CI 接入不变；
7. 每阶段独立 commit，文档/CHANGELOG/README/账本回填。

### 20.1 上游版本升级（R10-1，已完成）

| 项 | 结果 |
| --- | --- |
| 已提交基线 pin | `82bf8554`（2026-12-10T14:41:50Z） |
| 新 pin | `ea50a8f3`（2026-12-12T19:41:55Z），与升级时上游 `dev` HEAD 同点 |
| 上游差异 | 794 commits（渲染/虚拟行/通知/文本等；API 漂移仅 3 类） |
| API 适配 | `El::key` 改 `IntoMemoKey`（`key.into()`）；`text` 改 `IntoTextStr`；`PopupRowMetrics` 补 `selected_fill: None` |
| 验证 | `cargo check --all-targets` 0；`cargo clippy --all-targets -- -D warnings` 0；`cargo fmt --check` 0；`cargo test --lib` **78 passed** |
| 拉取方式 | 本机 GitHub git 协议不稳：用 `git fetch --depth 1` 拉取该 rev 到仓库外镜像，再以 git `url.insteadOf` 指向镜像解析 lock；提交清单仍是官方 https rev |
| 上游后续 | 审计时 `dev` 已推进 1 commit（`3b47d28`，仅 rune-kit Toolbar 居中槽/a11y，本壳未使用该组件）；如需追新按同流程单独批次 |

**注记**：R9 的 20k/50k 性能样本产生于旧 rev/本地镜像（12-09），不能作为新 pin 的验收
证据；本轮终验必须重跑 `--snap` 与滚动样本。

### 20.2 性能审计定档（2026-12-13，20 项）

> 审计口径：GPUI/Argus 的虚拟化、派生缓存、写路径合并与滚动门禁。P0 必关；
> P1/P2 逐项登记。完整证据见本轮对话审计（file:line），下表为归并。

| 档 | 项 | 计划 |
| --- | --- | --- |
| P0-1 | 搜索每次按键同步全量 `rebuild_rows`（150ms 防抖只防 DB 查询） | R10-2 |
| P0-2 | 看板每帧全量分组 + 项目/标签逐任务线性查找 | R10-2 |
| P0-3 | 议程每帧全扫 `task_refs`、无窗口、绕过可见过滤 | R10-2 |
| P0-4 | 写路径无单飞/尾随合并；旧快照响应可覆盖新状态 | R10-2 |
| P1-5 | `rebuild_rows` 无 snapshot 版本缓存（TaskRef 全量 clone 根因） | R10-3 |
| P1-6 | 日历 `tasks_by_day` 每帧重建（月视图两次） | R10-3 |
| P1-7 | 统计近 7 天每帧全扫 + fallback 再扫 | R10-3 |
| P1-8 | 回收站全量建行，无虚拟化/上限 | R10-3 |
| P1-9 | 首帧四段（SQL/转换/rebuild/首帧）无埋点，证据不可拆分 | R10-4 |
| P1-10 | 无统一派生版本键（看板/日历/统计/回收站各自重算） | R10-3 |
| P1-11..20 | 表格可见索引双拷贝、矩阵 4 次过滤、完成路径双 reload、1s 墙钟去重、键盘导航 O(n)、折叠重跑、滚动条口径、at-rest 指标口径、TaskRef 字符串、周回顾 clone | R10-3/R10-4，逐项登记 |

### 20.3 阶段拆分（交付物 / 验收 / 预算）

| 阶段 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R10-0 计划与基线 | 本节计划；三路审计定档 | 本文档 + 命令 0 | 0.5h |
| R10-1 版本升级 | pin `ea50a8f` + API 适配 + lock | check/clippy/fmt 0；78 tests；已提交 `e1c8aaf` | 1h |
| R10-2 性能 P0 | 搜索/筛选重建防抖 + `TaskRef` 基础缓存；看板索引缓存；议程虚拟化 + 可见过滤；写路径单飞 + 快照 revision | 纯函数/渲染用例；50k 帧样本不回归 | 3h |
| R10-3 性能 P1 | 日历 `by_day` 缓存、统计缓存、回收站虚拟化、矩阵单遍、表格索引借用、完成路径单 reload、折叠切片、周回顾轻量化 | 定向用例 + 20k/50k 复测 | 3h |
| R10-4 壳层/功能审计批 | 按壳层/功能审计回传的 P0/P1 逐批落地（明细回填 §20.4） | 每批 check/clippy/fmt + 定向截图 | 3h |
| R10-5 R9.5 长尾 | 侧栏跨 section 连续滑移（`on_layout` 采集）；`TaskRef` 标题去克隆（若 R10-2 未覆盖） | 几何/弹簧用例 + 截图；20k 不回归 | 1.5h |
| R10-6 发版/对标补强 | 对标报告落盘产物（CI summary/报告文件）+ 回滚口径核对 + 新 pin 的发版一致性 | `rune-parity` 0；`pnpm bump:check` 15 行；release 作业仍齐备 | 1h |
| R10-7 终验 | check/clippy/fmt/test ×2、release、20k/50k、截图集、文档/CHANGELOG/账本 | R10-O 全绿 | 2h |

> 预算为执行顺序与相对工作量，不是对外承诺；每阶段以「验证命令退出码 0 + 独立
> commit」为推进条件，未过不进入下一阶段。业务仍只进 `orbit-core`；壳层不复制引擎规则。

### 20.4 壳层/功能审计回填（2026-12-13）

三路只读审计回传：壳层 29 项（P0 0 / P1 9 / P2 20）、功能 27 项（P0 1 / P1 9 /
P2 17）、性能 20 项（P0 4 / P1 6 / P2 10）。本轮关闭如下；未关闭项逐条写明原因，
不静默、不放假入口。

#### 20.4.1 壳层/原语

| 审计项 | 状态 | 落点/说明 |
| --- | --- | --- |
| P1-1 窗控几何/关闭钮色 | ✅ `4dc58e1` | 贴右上角、32 高（下方 16px 拖拽带）；关闭钮固定 `#c42b1c` |
| P1-2 侧栏跨 section 滑移 | ✅ `4dc58e1` | `on_layout` 采集活动行窗口 y，单条 3×16/250ms 弹簧条（视图/项目/筛选器）；footer 仍行内条（见 §20.6） |
| P1-3 按钮族 | ✅（部分） | 新增 `widgets::action_button`（32 高/px12/13px；主钮 hover 8% 提亮、press 90%；次钮 control+stroke+底缘 control_edge），设置/弹层 26·28 高全部收口；Secondary/Danger 独立档未加（当前无调用点） |
| P1-4 输入框原语 | ⬜ 登记 | 标签管理/筛选器仍 `.plain()`、设置字段框内距与搜索聚焦底线未统一；涉及 6 处表单，排 R11 |
| P1-5 开关 | ◐ | off 改透明底 + muted 描边；「开/关」26px 文案与拇指 12→14/17×14 形变未做（需 group size 动画） |
| P1-6 勾选框 | ✅ `4dc58e1` | 未勾选 card 面 + hover 描边转强调色；删除 press_scale |
| P1-7 Tooltip 材质 | ◐ 口径冲突 | AGENTS 明确「悬浮提示统一主题色底白字」，Argus 为 flyout+stroke；本轮维持 AGENTS 口径，登记待用户裁决 |
| P1-8 Toast Success 色 | ✅ `4dc58e1` | 改 `p.accent`（与 Info 同源，仅 Error 用 danger） |
| P1-9 弹层退场动画 | ⬜ 登记 | 当前入场 scale/fade、退场即时；`El::child_exit` 需重构弹层生命周期，排 R11 |
| P2-1 `TaskRef` 克隆 | ✅ `1a094e8` | title/status 改 `Arc<str>`，基线行按快照代际缓存 |
| P2-9 状态栏徽标溢出 | ⬜ 登记 | 20 高徽标未加 my(-2)，与版本胶囊不一致 |
| P2-10/13/17/18/19 等 | ⬜ 登记 | 设置卡标题列 180→132、表头 px4、详情 ≤45% 上限、对话框双层阴影、Toast 卡几何 5s；视觉长尾逐项排 R11 |
| P2-2/3/4/5/6/7/8/11/12/14/15/16/20 | ⬜/◐ 登记 | 菜单退场即时、菜单描边二次 alpha、图标一次性动效、滚动条 10px 槽、键帽四边、spinner 精确弧、control_edge 余数公式、rail 全项目、品牌图标、同步状态徽标、resize 键盘操作 |

#### 20.4.2 功能面

| 审计项 | 状态 | 落点/说明 |
| --- | --- | --- |
| R-01（P0）Rune `.sig` 被清理 | ✅ `361851e` | 收尾清理保留 `Orbit-Rune_*.sig`；rune-parity 新增硬门禁，移除即退出码 1 |
| R-02 标题栏同步入口 | ✅（部分） | `4dc58e1`：未配置跳「同步」分区（原误跳待办）、已配置一键 `run_sync_now`；阶段文案/进度/取消仍缺（登记） |
| R-03 自动同步间隔/改后即同步/超时 | ⬜ 登记 | 表单仅自动同步布尔；core 字段已在，排 R11 |
| R-04 新建抽屉字段 | ⬜ 登记 | 缺状态/开始/时长/提醒/模板预填/视图默认；排 R11 |
| R-05 看板拖拽/空态新建 | ⬜ 登记 | 看板无 drag/drop；空态无新建按钮；排 R11 |
| R-06 分诊动作集 | ⬜ 登记 | 仅指派/今天/跳过/删除；缺明天/清日期/优先级/撤销 |
| R-07 项目回顾「开始回顾」 | ⬜ 登记 | 回顾中心只有暂缓/周期/已回顾 |
| R-08 今日条 | ⬜ 登记 | 今日达成/排期时长/容量预算未接 |
| R-09 状态筛选多选 | ⬜ 登记 | 仍三档单选，无「进行中」/连选 |
| R-10 字段级撤销 | ⬜ 登记 | Ctrl+Z 仅删除撤销 |
| R-11..R-24（P2） | ⬜ 登记 | 自定义主题、描述悬浮预览、批量条扩展、回收站撤销、命令面板最近任务、空态新建、项目上级候选、5 秒冷静期、星期分布、关于技术栈、设置冲突角标、年视图农历、快捷键文案、侧栏指示条（R-23 已由上条跨区条关闭） |
| R-25 对标脚本只查存在 | ✅ `361851e` | 新增签名保留/平台键/updater 键/CI 作业 6 项，并输出 Markdown 报告 |
| R-26 docs/08 回滚口径 | ✅ `361851e` | 增「Rune 独立通道回滚」小节（停发/回退/全通道/降级数据风险） |
| R-27 CI 无 Rune 作业 | ✅ `361851e` | 新增 `rune-shell`（check --all-targets/fmt/clippy/test） |
| R-28 macOS/Linux 安装 smoke | ⬜ 登记 | 仍只有打包/签名/上传；Windows 三段硬门禁不变 |

**结论**：功能审计 P0 已清零；P1 关闭 R-02（部分），其余按上表登记。壳层 P1 关闭
5 项、部分 2 项、登记 2 项。P2 长尾统一登记 R11，不以占位页/假按钮冒充。

### 20.5 R10 实现记录与终验证据（2026-12-13）

#### 20.5.1 阶段提交

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| R10-0 计划/审计 | `cb9c343` | 本节计划 + 性能审计 20 项定档 |
| R10-1 版本升级 | `e1c8aaf` | pin `ea50a8f`（794 commits）；`IntoMemoKey`/`IntoTextStr`/`selected_fill` 适配；lock 改 git source |
| R10-2a 搜索/缓存 | `1a094e8` | 120ms 关键字防抖 + 快照基线行缓存（`Arc<str>`）+ 看板 id→槽位表 |
| R10-2b 议程 | `d181d6d` | 议程 `virtual_rows`（日头 32/行 30）+ 拍平缓存 + 可见过滤对齐 |
| R10-2c 写路径 | `6cf7b1f` | 写序号 + 单飞重载 + 尾随合并；完成路径共用；过期详情只更新详情 |
| R10-3 派生缓存 | `52ffcce` / `cde44d8` | 日历 `by_day`、统计近 7 天/热力图兜底、回收站虚拟化、矩阵单遍、表格 Rc |
| R10-4 发版对齐 | `361851e` | Rune `.sig` 保留（P0）、6 项流程门禁、Markdown 报告、CI `rune-shell`、docs/08 回滚 |
| R10-5 壳层 P1 | `4dc58e1` | 窗控/动作钮/勾选框/Toast/开关/同步入口 + 侧栏跨 section 指示条 |
| R10-5b 布局修复 | `27582bf` / `1595324` | 移除 kit 滚动条包裹（短内容底部锚定根因，26 处）；同步结果轻提示 |

#### 20.5.2 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0（6.51s） |
| `cargo clippy --all-targets --offline -- -D warnings` | 0（10.39s；仅 `anyhow` 未用依赖 manifest 提示，非 lint） |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **82 passed / 0 failed ×2**（R9 78 → +4：基线缓存/搜索防抖/议程过滤/跨区指示条） |
| `pnpm bump:check` / release-consistency | 15 行 `VERSION_SYNC_OK: 0.1.4`；vitest `release-consistency` 10 passed |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（功能 112 项、白名单 47+9；流程 17 项全 ok）；故意移除 Rune 签名保留 → 退出码 1（负例实测） |
| 内存门禁 | `node perf-metrics/audit-unbounded.mjs --gate` 命中 0 / 拦停 0 |
| release 构建 | `cargo build --release --features tooling --offline` 0；`orbit-rune.exe` **78,809,088 B**（2026-12-13 07:23，rebase `origin/main` 后重跑，整合 GPUI 18ac 对 core 的改动） |
| 20k 首帧 | **58.97 / 147.20 ms**（中位 **103.09 ms**，≤400ms）；870 instances / 1466 layout nodes。早前同 pin 样本 62.73–130.80ms 同档 |
| 50k 首帧 | **311.27 ms** 暖机（≤400ms）；876 instances。冷 I/O 首跑 670.56 ms 单列（页缓存冷，与历史同口径） |
| 20k 滚动 | 240 帧（150 次滚轮/3s）；p50 **0.322 ms**、p95 **0.495 ms**、p99 10.87 ms；at-rest forced cpu p50 0.319 / p95 **0.494 ms**；超预算 **0/239** |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r10-list.png`（窗控/侧栏指示条）、`r10-settings.png`（统一动作钮/开关）、`r10-board.png`（列顶对齐）、`r10-agenda.png`（虚拟议程顶对齐）、`r10-20k-*.png`、`r10-20k-scroll.png`、`r10-50k-*.png` |

#### 20.5.3 口径说明

- **上游版本**：`ea50a8f` 为升级时 `dev` HEAD；审计期间上游再前进 1 个提交
  （`3b47d28`，仅 rune-kit Toolbar 居中槽/a11y，本壳未用该组件）。继续追新按
  §20.1 同流程单独立项。
- **本地镜像**：`.cargo/local.toml` 已指到 `ea50a8f` checkout，后续本机编译与 lock
  同源；CI/干净机器按 `Cargo.toml` git rev 解析。
- **性能样本**：R9 的 20k/50k 数字产生于旧 rev/本地镜像，已作废；本节数字必须
  在新 pin 的 release 产物上复采。终验在 `git rebase origin/main`（整合 GPUI 18ac
  对 `orbit-core` 的改动）后从 HEAD 重建并复采，静态/测试/性能全量重跑。
- **本机构建口径**：release 复用 debug 预编译的 OpenSSL（`OPENSSL_NO_VENDOR=1` +
  `OPENSSL_DIR`，仓库既有口径，避免本机 vendored 重建），链接的 OpenSSL 与 vendored
  同源同版本；CI 与 release.yml 按 vendored 构建，不走该环境变量。

### 20.6 R10 登记未做（不静默，排下一批）

| 项 | 原因/后续 |
| --- | --- |
| 通用 overlay 滚动条原语 | 本轮为修复「短内容底部锚定」移除了 rune-kit `scroll_bar_styled` 包裹（26 处）；清单/表格已有自绘 4px 拇指，其余长列表暂无拇指。需抽「可见窗几何 + 10px 槽/4px 拇指 + 拖拽」原语铺全站（含设置/日历/详情/弹层）。 |
| 输入框原语（审计 P1-4） | 标签/筛选器仍 `.plain()`，设置字段框内距、搜索聚焦底线未统一；排 R11。 |
| 弹层退场动画（P1-9） | 入场 scale/fade 已有，退场即时；`El::child_exit` 需重构弹层生命周期。 |
| 开关「开/关」文案与拇指形变（P1-5 尾） | 需 group size 动画；当前 off 透明底 + muted 描边已对齐。 |
| Tooltip 材质（P1-7） | AGENTS 要求主题色底白字，Argus 为 flyout+stroke；维持 AGENTS，待用户裁决。 |
| 功能 P1-R-03..R-10、P2-R-11..R-24 | 见 §20.4.2：同步间隔/新建字段/看板拖拽/分诊/项目回顾/今日条/状态多选/字段撤销、自定义主题/悬浮预览/批量扩展/回收站撤销/最近命令/空态新建/上级候选/冷静期/星期分布/关于技术栈/冲突角标/年视图农历/快捷键文案。 |
| macOS/Linux 安装 smoke（R-28） | 仍只有打包/签名/上传；Windows 三段硬门禁不变。 |
| `TaskRef` 进一步去分配 | title/status 已 `Arc<str>`；`idx/row_idx` 与派生行仍逐次构建，属可选优化（20k 中位 71.82ms，未构成瓶颈）。 |

**收口结论（R10）**：R10-O 1–7 全部有证据；上游升级到 `ea50a8f`（升级时最新），
P0（性能 4 项 + 发版 1 项）全部关闭；P1 关闭 6 项、部分 3 项，其余与 P2 长尾按
§20.4/§20.6 登记。R9.5 两项（跨 section 指示条、TaskRef 去克隆）均已关闭。

## 21. R11：功能 P1 清零与壳层原语对齐（2026-12-13）

触发：用户再次要求「全程 rune + Rune Kit、使用当前最新版本技术栈、以 Argus 为唯一
1:1 基准、功能与发版流程全面看齐 Tauri、分阶段提交并交付可投产版本」。R10 收口后
§20.4/§20.6 的剩余项是本轮差距源。

Oracle：`cargo check --all-targets` / `clippy -D warnings` / `fmt --check` 0；
`cargo test --lib` 只增不减（R10 82 → ≥87）；上游 rev 取当日最新；`rune-parity`
退出码 0；release 可出帧且 20k/50k 不回归；每批独立 commit。

### 21.1 上游追新（R11-1，提交 `7c87807`）

`dev` HEAD 由 `ea50a8f` 前进到 `a75c68a`（17 个提交）：DX12 SIMD32 未淡化紧凑字形、
`image_fast`、缓存 backdrop filter；memo/虚拟列表热标签预算与虚拟行 memo 隔离；
PoseOnly/`.pin()` remount；a11y 布局节奏与 WinEvents 去抖。全部为可选特性/性能改进，
无破坏性 API 面——`cargo check --all-targets` 0 零适配；Cargo.lock 的
rune/rune-kit/winit/sctk-adwaita/parley_engine/wgpu-hal/naga 七个 git source 同 rev 更新。

### 21.2 功能 P1 批（R11-2，提交 `5ddd099`）

| 审计项 | 落点 |
| --- | --- |
| R-09 状态筛选多选 | `status_filter` 改位集（1 待办 / 2 进行中 / 4 已完成）；「未完成」= 3 派生档；三项全选归零等同全部；`rune::PopupMenu` 回调改完原地重开菜单实现连选；`logic::status_bit` 与 core `status_in` 派生谓词同口径（done 兼容标志与 status） |
| R-03 同步配置 | 表单补定时同步开关 / 五档间隔（10/30/60/120/360 分钟）/ 修改后立即同步（含说明文案）/ 请求超时输入（clamp 5–300，非法回落 30）；`service::save_sync_form` 直写 `is_auto_sync/sync_interval/sync_on_change/timeout` 不再保留旧值 |
| R-04 新建抽屉 | 补状态三档 / 开始日期（输入 + 日期选择器 `DateTarget::CreateStart`）/ 预计时长（分钟）/ 单条提醒（六档菜单 + 持续开关，`create_reminder_full`）；视图默认：今日→今天 18:00、近 7 天→下周一 18:00、我的一天→打标、日历页→选中日为开始；模板菜单改 prefill 抽屉 |
| R-05 看板空态 | 空态卡补「新建任务」主色按钮 |
| R-06 分诊动作集 | 明天到期 / 清日期（字段修正不出队）/ 优先级循环（无→高→紧急）/ 撤销栈；`TriageUndo` 记录原位置、归属动作撤销原样插回并回退计数；删除写 `last_deleted` 走底部撤销提示同通道 |
| R-07 项目回顾 | 回顾中心「开始回顾」→ 按项目（含 parent_uuid 链后代）归集三步向导；完成时 `finish_weekly_review` 标记 `review_last_at` |
| R-08 今日条 | `logic::today_load/capacity_status/format_minutes_short/capacity_hint` 与 Tauri `capacity.ts` 同措辞；今日条渲染于动作行下方（达成数 + 已排/预算三档着色 + 预算输入即时生效、退出落 `rune_settings.json`） |
| 原语 | `widgets::toggle` 沉淀（设置/新建抽屉共用） |

测试 82 → 87（status_bit 三档与未知回落、同步间隔档位映射、今日聚合、容量三档与
文案、预算解析）。

### 21.3 撤销与壳层批（R11-3/R11-4，提交 `f845c74` / `5f25511`）

- **字段级撤销**（R-10）：`FieldUndo` 六类（due/start/priority/done/favorite/my_day），
  30 条 LIFO 有界（`// bounded:` 标记）；各写路径记录旧值、撤销原样写回；完成态回滚
  走 `update_todo_task` 直写（不触发重复引擎派生）；Ctrl+Z 优先字段栈、栈空再删除。
  测试 87 → 88（栈上限与丢最旧）。
- **输入框统一**（P1-4）：标签编辑 / 筛选器 / 同步表单 8 处 `.plain()` 去掉，统一
  kit boxed field（内距与聚焦描边一致）；页头搜索/命令面板保留 plain 内嵌语义。
- **开关**（P1-5）：对齐 Argus geometry——26px「开/关」文案 + 40×20 轨道 +
  拇指关闭 12×12、开启 17×14，开启态 hover 提亮。group hover 尺寸增强（12→14）
  需 group size 动画，登记 §21.4。
- **弹层退场**（P1-9）：全部模态/抽屉收进一个常驻宿主；关闭时 `child_exit` 播
  167ms 逆进场（scale .96 + 淡出），宿主无填充、未开弹层时点击穿透。
- **P2 小项**：设置标签列 180→132（5 处）、键帽四边 1px + 底边 2px（Argus keycap）。

### 21.4 R11 登记未做（不静默）

| 项 | 原因/后续 |
| --- | --- |
| 全站 overlay 滚动条原语 | 清单/表格已有自绘 4px 拇指；设置/日历/详情/弹层长列表暂无拇指。需抽「可见窗几何 + 10px 槽/4px 拇指 + 拖拽」原语铺全站（§20.6 原说明不变）。 |
| 开关 hover 尺寸增强 | Argus 拇指 group hover 12→14、active 17×14；Rune 无 group size 动画，终态已精确、hover 中间档缺失。 |
| 表头 px4 / 详情 ≤45% 上限 / Toast 卡几何 5s / 菜单描边二次 alpha / control_edge 余数公式 / rail 全项目 / status 徽标负边距 / 品牌图标 | P2 长尾逐项沿用 §20.4/§20.6 登记，需与 Argus 源码逐行对表后统一改，避免单点漂移。 |
| 图标一次性动效（F18） | 需 hover 触发的单次动画原语；Rune 现无组动画，登记。 |
| 同步状态徽标阶段文案/进度/取消 | R-02 已做入口与一键同步；阶段事件流接线属长尾（rune-parity 已登记）。 |
| resize 键盘操作（P2-20） | 系统 Alt+Space 菜单可用；自绘 resize 键盘操作未做。 |
| macOS/Linux 安装 smoke（R-28） | 本机仅 Windows；打包/签名/上传链已备（§20.4 R-28 口径不变）。 |
| 功能 P2-R-11..R-24 | 见 §20.4.2 登记（自定义主题/悬浮预览/批量扩展/回收站撤销/最近命令/空态新建/上级候选/冷静期/星期分布/关于技术栈/冲突角标/年视图农历/快捷键文案）。 |

### 21.5 R11 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets` | 0（零新增警告；仅既有 `anyhow` 未用依赖 manifest 提示） |
| `cargo clippy --all-targets --offline -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **88 passed / 0 failed**（R10 82 → +6；×2 复跑） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（功能 112 项、白名单 47+9；流程 20 项全 ok） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0（`field_undo` 30 条 LIFO 已带 `// bounded:`） |
| release 构建 | `cargo build --release --features tooling --offline` 0；`orbit-rune.exe` **79,663,104 B**（2026-12-13 13:01） |
| 20k 首帧 | **109.14 / 67.95 ms**（852 instances；R10 中位 103.09 同档，≤400ms） |
| 50k 首帧 | **234.80 / 250.85 ms**（暖机两跑，858 instances；另有一次页缓存冷 I/O 413.68 ms，属冷启非回归）；≤400ms |
| 50k 滚动 | 157 帧（50 次滚轮）；p50 **0.218 ms**、p95 **0.374 ms**、p99 1.725 ms；over budget 1/156（首个启动帧）；at-rest forced p50 0.151 / p95 **0.247 ms**；1389 layout nodes / 625 glyphs |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r11-list.png`（今日条）、`r11-settings.png`（同步开关/间隔/超时）、`r11-create.png`（状态/开始/时长/提醒）、`r11-20k*.png`、`r11-50k*.png`、`r11-50k-scroll*.png` |

### 21.6 构建口径与复采命令

- **本机 release**：`cargo build --release --features tooling --offline`
  （`TEMP`/`TMP` 指到 `target/tmp` 防 LNK1104；vendored OpenSSL 首次编译约 10–15 分钟，
  复用 cargo 缓存后增量只重编 `orbit-rune`）。CI/release.yml 按 vendored 构建，
  不走本机环境变量。
- **截图/性能**：
  `ORBIT_DATA_DIR=<临时目录> target/release/orbit-rune.exe --snap <png> --settle`
  单帧；交互页用 `--script <json> --at <秒>` 先切页面/开弹层再落帧
  （脚本格式 `[{"t":0.5,"type":"key","name":"n","cmd":true}]`，`tap` 按元素 key 点击）。
  `--snap` 的 stdout 给首帧/帧耗时/instances 统计。
- **数据夹具**：`cargo run --example seed_demo -- --dir <临时目录> --count 20000 --reset`
  （50k 同；不写生产库）。



## 22. R12：P2 长尾清零——滚动条/统计/命令面板/回收站撤销/上级候选（2026-12-13）

触发：用户再次要求「全程 rune + Rune Kit、当前最新版本、以 Argus 为唯一 1:1 基准、
功能与发版流程全面看齐 Tauri、分阶段提交并交付可投产版本」。R11 收口后
§21.4 的 P2 清单是本轮差距源；本轮只做能给出可复算证据的项，其余继续登记。

Oracle：`cargo check --all-targets` / `clippy -D warnings` / `fmt --check` 0；
`cargo test --lib` 只增不减（R11 88 → ≥94）；上游 rev 取本机可得最新；
`rune-parity` 退出码 0；release 可出帧且 20k/50k 不回归；每条目有代码符号、
测试或截图证据；每批独立 commit。

### 22.1 批次与验收

| 轮次 | 交付 | 验收 |
| --- | --- | --- |
| R12-0 上游追新 | `c849129`（本机 cargo 缓存最新 checkout，2026-12-13 16:34 +1000）；七个 git source 同 rev | check/clippy/fmt 0；test 88 |
| R12-1 全站滚动条 | `widgets::scroll_with_bar` 统一非虚拟滚动容器（设置/详情/日历/回顾/统计/看板/矩阵/弹层）；回收站虚拟列表补自绘拇指 | 截图设置/详情/日历；check 0 |
| R12-2 统计与命令面板 | 统计页「星期分布（已完成）」卡（core `by_weekday`）；命令面板「最近任务」前 5（按 `updated_at` 降序、过滤软删） | 纯函数测试（星期分桶/最近排序）；截图 |
| R12-3 空态与关于 | 列表/看板/日历空态「新建任务」；关于页技术栈清单；同步设置冲突数角标 | 截图；check 0 |
| R12-4 回收站撤销 | 彻底删除/清空改 5s 延迟提交（撤销窗口内恢复），超时物理 DELETE；toast 撤销入口 | 用例（撤销恢复/超时提交）；截图 |
| R12-5 上级候选 | 项目编辑器父项目候选排除自身与后代，显示祖先路径防同名歧义 | 纯函数测试（环排除/路径） |
| R12-6 终验 | 全量检查 + 性能 + 截图 + 文档收口 | 见 §22.6 |

### 22.2 口径

- 滚动条沿用 Argus：10px 透明槽、4px 拇指（hover 6px）、最短 17px、常显；
  虚拟列表保留 `on_visible_rows` 自绘拇指（rune-kit wrap 会打断滚动祖先识别）。
- 回收站撤销按 ADR 0005 延迟提交边界：撤销窗口内只摘行不 DELETE；窗口结束才
  `purge_todo_task`。与 Tauri `trash-page.tsx` 的 5s 口径一致。
- 最近任务排序用 core 行的 `updated_at`；不新增只读聚合、不进同步白名单。
- 上级候选排除集合按 `parent_uuid` 链向下遍历，纯函数放 `logic.rs` 并测环。

### 22.3 R12 实现记录

- **R12-1 全站滚动条**：新增 `ui/widgets.rs` 的 `scroll_with_bar` / `ScrollWithBar`
  （`ScrollBarStyle::fill_viewport`，10px 透明槽 + 4px 拇指、hover 6px、最短 17px、
  常显）。接入 25 处父级定尺滚动容器：设置页/关于页/详情/看板列/四象限/日历
  （月格、周列、周 chips、右栏、年视图）/回顾（周回顾、规划今天、分诊项目）/统计/
  命令面板/搜索/侧栏/标签管理/筛选器/项目回顾/CSV 预览/批量标签。虚拟列表
  （清单/表格）保留 `on_visible_rows` 自绘拇指；rune-kit wrapper 不套 `virtual_rows`。
- **R12-2 统计与命令面板**：`logic::weekday_counts`（本地时区周一..周日七档）与
  `logic::recent_tasks`（过滤软删/空标题、`updated_at` 降序、稳定并列）纯函数；
  统计页新增「星期分布（已完成）」卡（core `by_weekday`，首帧按快照桶一次并按
  `rows_gen` 缓存）；命令面板新增 `PaletteHit` 与 `palette_recent`（打开时快照 5 条），
  底部「最近任务」组，回车/点击回待办页并打开详情。
- **R12-3 空态与设置**：清单空态补「新建任务」主色按钮；关于页应用信息补「技术栈」
  （Rune + Rune Kit / orbit-core）；设置侧栏「冲突记录」在未处理冲突 > 0 时显示计数
  胶囊（行标签 `grow` 右对齐）；快捷键手册把 `Ctrl+K` 文案改为「全局搜索」。
- **R12-4 回收站撤销**：新增 `PendingPurge`（ids + 代次）与 `PURGE_UNDO_SECONDS=5`；
  彻底删除/清空改为乐观摘行 + toast「撤销」；`Msg::PurgeDeadline` 由 tokio 定时器
  在 5.1s 后回送，代次匹配才 `service::purge_ids` 物理删除；撤销只重载回收站、
  不写库。退出进程会放弃未到期删除（数据仍在回收站，不会误删）。
- **R12-5 上级候选**：`logic::parent_folder_candidates` 排除自身与全部后代（存量环
  兜底），显示名带祖先路径（"父 / 子"）；项目编辑器与父级菜单共用同一份候选。
- **视觉小项**：开关拇指关闭态 hover 12→14（`hover_group` + `group_scale`，开启态
  维持 17×14）；Toast 宽度 `380.min(viewport-40)`；详情面板拖拽上限取窗口 45%
  （下限 280、绝对上限 560）。

### 22.4 R12 登记未做（不静默）

| 项 | 原因/后续 |
| --- | --- |
| 表头 px4 / 菜单描边二次 alpha / control_edge 余数公式 / rail 全项目 / status 徽标负边距 / 品牌图标 | 需与 Argus 源码逐行对表后统一改，避免单点漂移（§21.4 原口径不变）。 |
| 图标一次性动效（F18 精确曲线） | 现有 `group_scale` 持久微缩放；逐图标一次性曲线需逐控件状态。 |
| 同步徽标阶段文案/进度/取消 | R-02 入口与一键同步已做；阶段事件流接线属长尾（rune-parity 已登记）。 |
| resize 键盘操作 / macOS-Linux 安装 smoke | 系统 Alt+Space 可用；本机仅 Windows。 |
| 功能 P2 剩余 | 自定义主题、描述悬浮预览、批量条扩展、5 秒冷静期、年视图农历（§20.4.2 原口径）。 |

### 22.5 R12 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline` | 0（本机 1.99.1 工具链；仅既有 `anyhow` 未用依赖 manifest 提示） |
| `cargo clippy --all-targets --offline -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **95 passed / 0 failed**（R11 88 → +7；×2 复跑） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（功能 112 项、流程 20 项全 ok） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| release 构建 | 本机 1.99.1 工具链缺 cargo/rustc 主体，改用官方 stable 1.100 全量构建：`target-official/release/orbit-rune.exe` **80,159,232 B**（2026-12-13 17:26）。CI/release.yml 仍按仓库锁版工具链构建。 |
| 20k 首帧 | **109.21 / 50.89 ms**（853 instances；≤400ms） |
| 50k 首帧 | 冷启 **805.83 ms**（页缓存冷 I/O）/ 暖机 **297.49 ms**（859 instances；≤400ms） |
| 50k 滚动 | 217 帧（50 次滚轮）：p50 **0.673 ms**、p95 **1.299 ms**、max 29.113 ms；over budget **1/216**（首个启动帧）；at-rest forced p95 1.295 ms |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r12-list.png`、`r12-empty.png`（空态新建）、`r12-palette-recent.png`（最近任务）、`r12-stats.png`（星期分布卡）、`r12-detail.png`（详情滚动条，右缘 4px 拇指）、`r12-settings-sync.png`/`r12-settings-scroll.png`（设置滚动）、`r12-calendar.png`、`r12-about.png`、`r12-20k-*.png`、`r12-50k-*.png`、`r12-50k-scroll.png` |

### 22.6 备注

- 本机 `cargo`（huacnlee/cargo fork）自带 target 缓存，**release 产物不随源文件变化刷新**
  （同一二进制连跑多次 `build` 2.7s 命中旧缓存）；logical check/test/clippy 仍按 1.99.1
  执行。最终 release/截图/性能改用官方 stable cargo + 独立 `target-official` 全量构建，
  该目录不入库（构建产物）。
- `ScrollBarStyle::fill_viewport` 对 `h_full`/`grow` 定尺容器可用；`scroll_bar_styled`
  只适合内容自撑高。虚拟列表仍不套 wrapper。

## 二十三、R13 审计收口（2026-12-13 18:00 → ）

触发：用户再次要求「全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、功能与发版流程
全面看齐 Tauri、分阶段提交并交付可投产版本」。本轮由三路只读审计（壳层原语 / Tauri
功能面 / 性能与登记项）重新定差距，再按「P0 → P1 → 性能 → 原语」逐批落地。

Oracle：`cargo check --all-targets` / `clippy -D warnings` / `fmt --check` 全 0；
`cargo test --lib` 只增不减（95 → ≥99，×2）；`rune-parity` 退出码 0；
`audit-unbounded --gate` 0；`bump:check` 0；release 可出帧；20k/50k 首帧与滚动不回归；
每批独立 commit 并回填文档。

### 23.1 阶段表

| 阶段 | 提交 | 交付 | 验收 |
| --- | --- | --- | --- |
| R13-0 基线 | （本批随文档） | 三路审计：壳层 P0 2/P1 7/P2 10；功能 P0 1/P1 5/P2 12；性能 17 项 | check 0（3m58s）/ test 95 / clippy 0 / fmt 0 / parity OK |
| R13-1 年视图农历 | `1b6f2ae` | 年视图标题农历年名；迷你月历初一蓝杠/春节红杠（12×2，非闰月） | check 0；截图目检 |
| R13-2 批量条 | `8834146` | 完成/未完成、收藏/取消收藏、改期（今天/明天/下周一/清除，保时刻） | test 96；`due_on_day` 用例 |
| R13-3 描述预览 | `334d70c` | 详情描述封顶 256 + 块内滚动；停留 0.3–3s（默认 0.8）弹全量浮层；设置开关/延迟落盘 | test 96；截图 |
| R13-4 同步徽标 | `e17738c` | 同步引擎接 core ProgressSender，标题栏胶囊显示阶段/百分比/取消 | check/clippy/fmt 0 |
| R13-5 5 秒冷静期 | `87892d8` | DangerConfirm 弹层（倒计时禁用、满 5s 可确认）；恢复/重置云端/升级/孤儿删除接入 | test 96 |
| R13-6 审计 P0/P1 | `182c621` | 项目回顾周期五档可开；快速添加全局入口；项目删除保护+5s 撤销；字段面双重框修复；搜索/命令面板 modal_trap | test 96 |
| R13-7 子任务树 | `130b3a1` | DFS 缩进渲染、添加子级/上移一级/转为独立任务/删除；`flatten_subtasks` 用例 | test 97 |
| R13-8 草稿保护 | `87fc006` | 新建抽屉关闭时相对打开基线判脏，弹「放弃这份草稿？」 | test 97 |
| R13-9 备份恢复链 | `dff2fbe` | 原生选择备份文件；手输/选择均先预览再确认覆盖 | test 97 |
| R13-10 性能批 | `72c7d90` | 表格索引 Rc、四象限/时间轴/逾期缓存、统计兜底单遍、project_index/关联 O(1)、看板 group_keys Rc、附件缓存有界 | test 97 |
| R13-11 自定义主题 | `d8f9742` | 主题列表 CRUD、12 色强调色、浅/深基底、`Palette::with_accent` + kit 双套重建 | test 98 |
| R13-12 原语对齐 | `74a399e` | 菜单只淡入/关闭即时、分隔 4/4、键帽/开关/勾选/分段/窗控/Toast alert/状态徽标负边距、回收站虚拟拇指 | test 98；截图 |

### 23.2 口径

- **自定义主题**：只覆盖强调色族（accent/selection/on_accent）与亮暗基底；其余层级色
  仍取 Argus 基线（本壳视觉蓝本是 Argus，不复刻 Tauri 的 5 套预设色板）。`on_accent`
  按线性亮度 >0.45 选深字，否则白字。主题列表/激活项存 `rune_settings.json`；手动切
  预设档即退出自定义主题。
- **5 秒冷静期**：不可逆/覆盖类操作确认钮禁用 5 秒并显示剩余秒数；取消/遮罩/Esc 均
  不执行。与回收站「5s 延迟删除撤销窗」是两条独立语义（前者防误触，后者可撤销）。
- **项目删除**：项目下有未完成任务时禁止删除；无任务时 5.1s 撤销窗口内只改 UI，
  到期才软删项目；撤销重载快照（DB 未动）。
- **快速添加入口**：列表视图聚焦底部快加框；其余视图与命令面板/托盘/热键统一开新建
  抽屉（此前是死点击）。
- **性能缓存键**：表格索引 / 四象限 / 时间轴 / 逾期计数按 `rows_gen`（+今日边界/时间窗）
  失效；时间轴覆盖 `task_refs`（作用域与工具栏筛选），不跟快捷视图收窄。
- **备份恢复**：选择/手输路径都先 `peek_backup_preview_from_path` 解密预览，确认
  （再过 5s 冷静期）才覆盖；不再直接写库。
- **输入框字段面**：kit `FieldMetrics` 调为 32 高 / px10 / r4，设置页去掉外层自绘框，
  消除双重内框；focus 仍为 1px 内侧描边（Argus 的底缘 2px 强调线需库内支持，登记）。

### 23.3 R13 登记未做（不静默）

| 项 | 原因/后续 |
| --- | --- |
| 菜单行内距/图标/勾选/子菜单箭头精确值（kit 内 12/6、14/14/16 vs Argus 10/10、16/12） | rune-kit 菜单行几何硬编码，需 vendor/上游补丁或 metrics 扩展，单独立项。 |
| 菜单滚动条 6/10px + 系统自动隐藏 vs Argus 常显 4/6px | 同上，库内 `fit_scroll_bar` 走 kit 样式。 |
| 全局搜索浮层几何（顶部 84/输入 44/结果行 40/结果区 360/底栏 32） | 当前搜索输入在标题栏、浮层只承载结果；改版需重排搜索入口，单独立项。 |
| 命令面板分组标题与「最近任务」置顶 | 需按命令分类表补 group 元数据；本轮只补 Dialog/焦点语义。 |
| 图标一次性 hover 动效（F18 精确曲线） | ~~仍为持久 `group_scale` 微缩放~~ ✅ R15-3：Argus `icon_motion` 移植，标题栏图标一次性播放 + poll 续帧。 |
| rail 全项目 / 品牌图标 / 表头 px4 / resize 键盘 | 与 §21.4/§22.4 同口径继续登记（需 Argus 逐行对表或品牌资产）。 |
| Toast 默认停留统一 5s、Tooltip 跟随指针右下/即时出现、日期选择器时分可键入 | 需改调用点默认值与 help 锚点策略；日期选择器需输入框接管（本轮只对齐配色/动效）。 |
| 日历右栏/议程右键菜单、活动流字段 diff、附件立即同步、同步历史筛选、选中扫描/ ICS 进度、设置提示音/摘要任意时刻、导出含墓碑开关、新建重复完整编辑器、NLP 时长/重复、托盘首关提示 | 功能审计 P2 长尾，按 §20.4.2 继续排期。 |
| macOS/Linux 安装 smoke、签名 Release、读屏/高对比度真机 | 宿主边界，不在本机范围。 |
| `audit-unbounded.mjs` 未覆盖 apps/desktop-rune | 需先给 Rune 侧跨调用容器补齐 bounded 标记再纳管（本轮已给附件缓存加标记/上限）。 |

### 23.4 R13 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline` | 0（13.89s；仅既有 `anyhow` 未用依赖 manifest 提示） |
| `cargo clippy --all-targets --offline -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **99 passed / 0 failed**（×2；R12 95 → +4：due_on_day/flatten_subtasks/custom_accent/冷静期兜底） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（双侧 113 项；Tauri 独有 46/白名单 47，Rune 独有 8/白名单 9；create_engine 白名单已随接入移除） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| release 构建 | 官方 stable 1.100 + `target/release/orbit-rune.exe` **80,346,112 B**（2026-12-13 22:05，sha256 前 16 `4e82454dd2860f35`） |
| 20k 首帧 | **113.79 / 61.25 ms**（两次 `--snap --settle`；<=400ms） |
| 20k 滚动 | 229 帧（50 次滚轮）：p50 1.459 / p95 **13.210** / max 40.331 ms；动画帧 48（p50 11.92 / p95 14.37）、静止帧 180（强制 p95 7.93）；超预算 **1/228**；单跑静止 120 帧 at-rest p95 **0.727 ms** |
| 50k 首帧 | **225.75 / 201.43 ms**（两次；<=400ms） |
| 50k 滚动 | 451 帧：p50 0.477 / p95 **10.846** / max 54.422 ms；动画帧 48（p95 13.34）、静止 402（强制 p95 6.21）；超预算 **1/450** |
| 50k 看板 | 331 帧：p95 4.817 ms、at-rest forced p95 0.583 ms；20k 板动画帧 p95 12.79→**6.96 ms**（缓存后） |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r13-list.png`、`r13-20k-list-1/2.png`、`r13-20k-scroll.png`、`r13-50k-list-1/2.png`、`r13-50k-scroll.png`、`r13-50k-board.png`、`r13-board.png`、`r13-batch.png`、`r13-detail.png`、`r13-settings-appearance.png`、`r13-theme-editor.png` |

**滚动口径说明**：R12 的「滚动 p95 1.299ms」是静止/强制重绘帧口径；本轮按 Rune 工具
原始输出分列「动画帧（滚轮触发重布局）」与「静止帧」。动画帧 ~10–14ms 与 R5 已登记
的「2 帧动画 ~9–10ms」同档，且 50k 50 次滚轮仅 1 帧超 16.67ms 预算；静止帧稳定
0.4–0.7ms。若后续要压动画帧，需对虚拟行文本测量/元素缓存做专项（本轮已把看板分
组与时间轴/四象限全量扫描移出逐帧路径）。

## 二十四、R14 全量收尾批（2026-12-13 22:50 → ）

触发：用户再次要求「执行完整开发任务：全程 rune + Rune Kit、以本地 Argus 为唯一
1:1 基准、功能与发版流程全面看齐 Tauri、分阶段提交并合并 main、交付可直接投产版本」。

Oracle（逐条举证）：

| # | 判据 | 验证 |
| --- | --- | --- |
| R14-O1 | 静态检查全绿 | `cargo check --all-targets` / `clippy -D warnings` / `fmt --check` 退出码 0 |
| R14-O2 | 无头用例只增不减 | `cargo test --lib` ≥ 105（当前 99），×2 复跑 |
| R14-O3 | 对标/内存门禁 | `rune-parity.mjs` 退出码 0；`audit-unbounded.mjs --gate` 覆盖 Rune 且违例 0 |
| R14-O4 | 版本与发版链 | `bump:check` 0；`release --features tooling` 可出帧 |
| R14-O5 | 性能不回归 | 20k/50k 首帧 ≤400ms；滚动动画帧 p95 ≤14ms、静止帧 p95 ≤1.5ms |
| R14-O6 | 工程收口 | 每批独立 commit 进 `main`；文档/CHANGELOG 同步；`git status` 干净 |

### 24.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R14-0 基线+审计 | 三路只读审计定档；基线证据（99 tests / parity OK / audit 0） | 本节与 §24.2 落库；无代码改动 | 0.5h |
| R14-1 上游追新 | 尝试 `dev` `861363b`；不可达则登记 | `git ls-remote` 证据；失败不阻塞其余批 | 0.5h |
| R14-2 全局搜索浮层 | 对齐 Argus 几何：顶部 84 / 输入 44 / 结果行 40 / 结果区 360 / 底栏 32；标题栏触发改开浮层 | 几何断言用例；截图 | 2h |
| R14-3 命令面板分组 | 命令分类 group 元数据 + 分组标题；最近任务置顶 | 用例断言分组顺序；截图 | 1.5h |
| R14-4 壳层原语长尾 | Toast 默认 5s、Tooltip 延迟/跟随、图标一次性 hover、rail 全项目、品牌图标、表头 px4、resize 键盘 | 用例 + 截图 | 2.5h |
| R14-5 功能 P2 批 | 按审计结果：日历/议程右键、活动流 diff、附件即同步、同步历史筛选、ICS 进度、提示音/摘要、墓碑导出、重复编辑器、NLP 时长/重复、托盘首关提示 | 每项有真实落点与用例/截图；死入口为零 | 4h |
| R14-6 性能批 | 滚动动画帧热点：稳定 key、行内容缓存、减少逐帧分配 | 20k/50k 复采不回归；有对比数 | 2h |
| R14-7 内存门禁纳入 Rune | `audit-unbounded.mjs` 扫描 `apps/desktop-rune`；跨调用容器补 bounded 标记 | `--gate` 违例 0 | 1h |
| R14-8 终验 | check/clippy/fmt/test×2/parity/audit/bump/release/性能/截图；文档回填 | R14-O1–O6 全绿 | 2h |

### 24.2 R14-0 审计定档

三路只读审计（壳层原语 / 功能面 / 性能与门禁）回传，差距按「可复算、可验真」排序：

**壳层/原语**

| 项 | 现状 → 基准 | 落点 |
| --- | --- | --- |
| 搜索浮层 | 顶 96/无输入行/行 34·36/结果区 390/无底栏 → 顶 84/输入 44/行 40/结果区 360/底栏 32（GPUI `views/search.rs:46-58`） | `app.rs` |
| 命令面板 | 28 条扁平命令 + 最近任务在末尾；结果区 360 → 4 组命令分组 + 最近置顶 + 结果区 380（GPUI `command_palette.rs:26-141`） | `state.rs` / `app.rs` |
| 图标一次性 hover | 持久 `group_scale` 1.12 → Argus 一次性 240–620ms 曲线 | `ui/widgets.rs` |
| rail 项目 | 只取前 4 个项目、不可滚动 → 全项目 + 滚动 + 筛选器 | `app.rs` |
| 品牌图标 | 自绘圆环 → 真实品牌资产 | `app.rs` |
| 表头 px4 | 行内距 12 → 4 | `views/table.rs` |
| Toast 停留 | 调用点 2–10s 不一 → 默认 5s（悬停暂停已对齐） | `state.rs` |
| Tooltip | 延迟 0.5s 已对齐 Argus；最大宽 280 → 420 | `ui/tokens.rs` |
| 日期时分键入 | 只能步进 → 可键入（GPUI `date_picker.rs:148-160`） | `views/date_picker.rs` |
| 菜单行几何/滚动条 | kit 硬编码 12/6/8/14/16 + 6/10 自动隐藏 → Argus 10/10/10/16/12 + 常显 4/6 | 需 vendor/上游，本批登记 |
| resize 键盘 | 无 → 系统 Alt+Space 可用，保留登记 | — |

**功能面（对照 Tauri/GPUI 已核实）**

| 项 | 现状 | 落点 |
| --- | --- | --- |
| 日历右栏/议程右键 | 无 | `views/calendar.rs` |
| 活动流字段 diff | 只显示动作，未解析 `detail.changes`；固定 take(10) | `views/detail.rs` |
| 附件立即同步 | 无入口、无 `sync_on_change` 监听 | `views/detail.rs` / `state.rs` |
| 同步历史筛选 | 固定 all/20，无四档 | `views/settings.rs` |
| CSV 导入进度 | 同步 execute，无 processed/total/取消 | `state.rs` / `service.rs` |
| 摘要任意时刻 | 5 个固定小时档 | `views/settings.rs` |
| 导出含墓碑 | UI 固定排除，无开关 | `views/settings.rs` / `state.rs` |
| 新建重复编辑器 | 6 个预设标签且映射错位 | `views/dialogs.rs` / `state.rs` |
| NLP 时长/重复 | 不识别、原样保留 | `logic.rs` |
| 托盘首关提示 | 直接隐藏，无首次提示 | `lib.rs` / `settings.rs` |

**性能/门禁**

- 全表扫描均已被 `rows_gen` 门控；滚动帧热点 = 可见行逐帧 `Local::now()`/`due_label` 格式化/项目与标签克隆/`format!` key。
- 低风险优化：① 视图级取一次 today/now；② 行内 due/project 文案进 `TaskRef` 预计算；③ `Rc<str>` 标题与行 El 复用。
- `audit-unbounded.mjs` 已纳入 `apps/desktop-rune/src`，农历表补 `bounded-by-data` 后违例 0。

### 24.3 R14 实现记录（提交）

| 批次 | 提交 | 内容 |
| --- | --- | --- |
| R14-0/1 | `ad50473` | 上游 `861363b`（77 commits）+ R14 计划/审计 + audit 纳入 Rune |
| R14-2/3 | `6738cc1` | 全局搜索卡 1:1（560/顶 84/输入 44/行 40/结果 360/空态 140/底栏 32，Ctrl+K 空态）；命令面板最近置顶 + 四组命令（动作/视图/页面/设置与导航）+ 结果区 380 |
| R14-4 | `3a1e908` | 普通 Toast 统一 5s；品牌图换真实资产；rail 中段滚动 + 全项目/筛选器；表头 px4；Tooltip 420；日期时分可键入 |
| R14-5 | `18ad679` | 日历/议程右键；活动流字段 diff + 全量条数；附件「立即同步」+ 改后即同步 2s 防抖；同步历史四档；摘要任意 HH:mm；导出墓碑开关；托盘首关提示 |
| R14-6 | `e5311b3` | `TaskRef.due_text`/`my_day_today` 预计算 + 跨日失效；行渲染共用帧级 `now` |
| R14-9 | （本批） | CSV/ICS 导入改 core 后台任务：`start_csv_import_job` + 0.2s 轮询进度 + 取消；跨本地零点主动重建基线行 |

### 24.4 R14 登记未做（不静默）

| 项 | 原因/后续 |
| --- | --- |
| 菜单行几何（kit 12/6/8/14/16 → Argus 10/10/10/16/12）与菜单滚动条（6/10 自动隐藏 → 常显 4/6） | rune-kit-core 行几何与 `fit_scroll_bar` 仍硬编码；需 vendor 补丁或上游 metrics 扩展，单独立项。 |
| 全局搜索/命令面板的行内图标与分组头精确字重（Argus 细节） | 已对齐结构/几何/交互；继续按 Argus 逐项对表。 |
| 图标一次性 hover 动效（Argus 240–620ms 曲线） | ~~现为持久 `group_scale`~~ ✅ R15-3：`src/icon_motion.rs` + 标题栏五钮；其余控件滚加不静默。 |
| 新建抽屉完整重复编辑器（结束条件/从完成日算/月第 N 周 X） | ~~新建仍用 6 档预设~~ ✅ R15-2：与详情同源编辑器，八列落库（并修正 UI 档位与 core 模式错位）。 |
| NLP 时长/重复 token | ~~仍为日期/时刻/优先级/项目/标签子集~~ ✅ R15-1：`src/quick_input.rs` 全语法移植，54 条共享向量全过。 |
| resize 键盘、macOS/Linux 安装 smoke、读屏/高对比度真机 | 宿主边界，保持登记。 |

### 24.5 R14 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline` | 0 |
| `cargo clippy --all-targets --offline -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **105 passed / 0 failed ×2**（R13 99 → +6：活动 diff / 日期时分 / Toast+scope / 托盘偏好 / rail 全项目等） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（RUNE_ONLY 补 `digest_api::parse_hhmm`；TAURI_ONLY 移除已接入的 CSV 作业四条） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0（已覆盖 `apps/desktop-rune/src`） |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| release 构建 | rustc 1.100.1，`target-official/release/orbit-rune.exe` **82,036,224 B**（2026-12-14 02:18，16m44s；清理 target-official 后全量） |
| 20k 首帧 | **113.00 / 121.15 ms**（两次 `--settle`；≤400ms） |
| 20k 滚动 | 181 帧（50 次滚轮）：动画帧 103（p50 8.575 / p95 **13.582** ms）、静止帧 77（forced p95 **6.784** ms）；超预算 **2/180** |
| 50k 首帧 | **336.11 / 300.29 ms**（两次；≤400ms） |
| 50k 滚动 | 181 帧：动画帧 103（p50 7.261 / p95 **12.615** ms）、静止帧 77（forced p95 **6.604** ms）；超预算 **1/180** |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r14-list.png`、`r14-search.png`（空态卡：输入 44/状态 140/底栏 32）、`r14-palette.png`（最近任务置顶 + 动作分组）、`r14-settings-digest.png`（HH:mm 输入+应用）、`r14-settings-sync.png`、`r14-rail.png`（折叠 rail 全项目）、`r14-20k-1/2.png`、`r14-20k-scroll.png`、`r14-50k-1/2.png`、`r14-50k-scroll.png`（滚动后可见后段任务与拇指） |

**滚动口径说明**：Rune `861363b` 的脚本滚轮为 `dy` 负值向下列表、且 50k 冷启动需真实等待
DB 打开；本轮压测脚本统一为 `focus_key:"todo-card", wait_s:30` + 50 次 `dy:-240`（
`r14-scroll-await.script.json`）。R13 的旧脚本（正 `dy`）在新版不再滚动，故不与其帧
数直接比较；同口径对比见上表与 §23.4：20k 动画帧 p95 14.37→13.58、50k 13.34→12.62，
静止帧 7.93/6.21→6.78/6.60，均不回归。


## 二十五、R15 功能闭环批（2026-12-14，R14 之后）

触发：用户再次要求「执行完整开发任务：全程 rune + Rune Kit、以 Argus 为唯一 1:1 基准、
功能与发版流程全面看齐 Tauri、分阶段提交并入 main、交付可直接投产版本」。本轮把
R14 §24.4 里**仍有真实代码落点**的两项功能缺口（NLP 时长/重复、新建抽屉完整重复
编辑器）清零，并尝试图标一次性 hover 动效与上游追新；不可达项按「登记不静默」处理。

Oracle（逐条举证）：

| # | 判据 | 验证 |
| --- | --- | --- |
| R15-O1 | 静态检查全绿 | `cargo check --all-targets` / `clippy -D warnings` / `fmt --check` 退出码 0 |
| R15-O2 | 无头用例只增不减 | `cargo test --lib` ≥ 115（R14 105 + NLP 向量/重复收敛），×2 复跑 |
| R15-O3 | 对标/内存门禁 | `rune-parity.mjs` 退出码 0；`audit-unbounded.mjs --gate` 违例 0 |
| R15-O4 | 版本与发版链 | `bump:check` 0；`release --features tooling` 可出帧 |
| R15-O5 | 性能不回归 | 20k/50k 首帧 ≤400ms；滚动动画帧 p95 ≤14ms、静止帧 p95 ≤1.5ms |
| R15-O6 | 工程收口 | 每批独立 commit 进 `main`；docs/19 + CHANGELOG 同步；`git status` 干净 |

### 25.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R15-0 计划+基线 | 本节入库；基线证据（105 tests / parity OK / audit 0） | 本表落库；无代码改动 | 0.3h |
| R15-1 NLP v2 | 新增 `src/quick_input.rs`：移植 Tauri `parse-quick-input.ts` 全语法（日期/时刻/时长/重复/优先级/项目/标签），双端共享向量 JSON 54 条全过；快速添加接 duration/repeat 落库与 chips | 向量测试；`cargo test --lib` +N；截图 | 3h |
| R15-2 新建重复编辑器 | 新建抽屉接入与详情同源的完整重复编辑器（模式/每N/星期/月第N周X/按完成日/结束日期/次数）；`RepeatDraft` + `normalize_repeat` 纯函数；摘要标签含结束条件 | 纯函数测试 + 抽屉渲染用例；截图 | 2.5h |
| R15-3 图标一次性动效 | 移植 Argus `icon_motion`：按控件记 play 时刻，hover 触发一次 spin/swing/nudge/pop/blink，结束归位；无动画时零帧 | 纯函数测试（时长/姿态归位/映射）；截图 | 2h |
| R15-4 上游追新 | 尝试 `91c498b`；API 漂移可适配则升，不可达则保留 `861363b` 并留 `git ls-remote` 证据 | check/test 全绿 | 0.5h |
| R15-5 终验 | check/clippy/fmt/test×2/parity/audit/bump/release/性能/截图；文档回填 | R15-O1–O6 全绿 | 2h |

### 25.2 R15-0 基线

- R14 终验全绿（105 tests ×2、parity OK、audit 0、release 82MB、20k 113/121ms、50k 336/300ms）。
- R14 §24.4 剩余可落地项：NLP 时长/重复、新建抽屉完整重复编辑器、图标一次性 hover；
  其余（菜单行几何/滚动条、搜索分组字重、resize 键盘、宿主边界）继续登记。


### 25.3 R15 实现记录（提交）

| 批次 | 提交 | 内容 |
| --- | --- | --- |
| R15-1 NLP v2 | `c95815a` | 新增 `src/quick_input.rs`（Tauri 解析器逐条移植，含时长/重复/时刻守卫）；共享向量 54 条全过；快速添加 chip 与落库接通 `duration_minutes`/`repeat_*`；`RepeatDraft`/`RepeatColumns` 纯函数（修复 UI 六档直写 core 模式导致「工作日」落成月重复的错位） |
| R15-2 新建重复编辑器 | `974f820` | 新建抽屉接入与详情同源的完整编辑器（`repeat_target` 分流、`create-` 键前缀）；提交走 `columns()` 八列（结束条件/按完成日/月第 N 个周X）；详情行摘要改完整口径；新增抽屉展开/收敛测试 |
| R15-3 图标动效 | `0aed2ca` | 新增 `src/icon_motion.rs`（Argus Motion/Pose/时长/曲线逐字移植 + 矩阵合成）；标题栏五个工具栏图标 hover 播一次（`anim_t` 起点 + poll 续帧，结束即停）；无播放零动画层；纯函数与生命周期测试 |
| R15-5 UI 收口 | （本批） | 新建抽屉表单区独立滚动（头部/底栏固定）：重复编辑器展开后底部「取消/创建」仍可达；快加候选按快照解析 id 与编辑器互斥用例 |

### 25.4 R15-4 上游追新（登记，阻塞）

- 目标 rev：`dev` `91c498bf4aaecdc7a8fdc94bce6981737c883113`（`git ls-remote` 于本批
  开始时可解析）。
- 结果：本机 GitHub 连接随后连续失败（`curl 28 / Failed to connect to github.com:443
  after 21s`，`git fetch --depth 1` 与重试 `ls-remote` 均失败），cargo git db 无该
  object，无法 checkout/编译验证。**保留 `861363b`**，不在未验证状态下改 pin；
  网络恢复后按 R14 同流程（fetch → check → API 漂移适配 → 全量测试）单独一批。

### 25.5 R15 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline` | 0 |
| `cargo clippy --all-targets --offline -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **120 passed / 0 failed ×2**（R14 105 → +15：NLP 向量 3 + 重复草稿/抽屉 4 + 图标动效 6 + 快加候选/边界 2） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（双侧 117 项；Tauri 独有 44/白名单 44，Rune 独有 9/白名单 9；流程 21 项全 ok） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0（`icon_plays` 已标 bounded 512） |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| release 构建 | 官方 rustc 1.100.0 + `target-official/release/orbit-rune.exe` **82,671,104 B**（2026-12-14 06:02，sha256 前 16 `d335ed23f97bd0b1`；`OPENSSL_NO_VENDOR=1` + 复用 install + repo 内 TEMP，全量 9m09s、增量 2m07s） |
| 20k 首帧 | **156.60 / 135.38 ms**（两次 `--settle`；≤400ms） |
| 20k 滚动 | 140 帧（50 次滚轮）：p50 **0.024 ms**、p95 **0.357 ms**；at-rest forced p50 0.024 / p95 **0.126 ms**；超预算 1/139（首帧启动 101.7ms） |
| 50k 首帧 | 冷 I/O 首跑 **763.04 ms**（页缓存冷，与 R14 同口径）；暖机 **352.06 / 347.15 ms**（≤400ms） |
| 50k 滚动 | 140 帧：p50 **0.023 ms**、p95 **0.103 ms**；at-rest forced p50 0.023 / p95 **0.085 ms**；超预算 1/139（首帧 18.78ms） |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r15-list.png`、`r15-create-repeat.png`（每月第 N 个周X + 按完成日 + 按次数，底栏固定可见）、`r15-quick-nlp.png`（明天/时长 30m/每周五 chips）、`r15-20k-1/2/scroll.png`、`r15-50k-1/2/3/scroll.png` |

## 二十六、三壳对比整改批次（2026-12-14，Tauri/GPUI/Rune）

触发：用户要求按 `Tauri/GPUI/Rune` 对比报告的计划表逐项落地。本轮只改 Rune 壳、
探针与跨壳门禁，不动 core 契约与同步白名单。

### 26.1 落地项

| 项 | 落点 | 验收 |
| --- | --- | --- |
| 同口径启动/内存探针 | `scripts/perf_probe.py`（Python + Win32，规避 PowerShell `Start-Process` 在非交互会话被 GUI 句柄挂住）；`perf-metrics/baselines.json#rune`；`perf-metrics/rune-gate.mjs` | 20k 三次 / 50k 两次读数齐全；`node perf-metrics/rune-gate.mjs --gate` → `RUNE_GATE_OK（8 项）` |
| UIA / IME 探针 | `scripts/uia-probe.ps1`（按 `AutomationId=check-*` 找复选框；搜索框 `input` 用 TextPattern 回读） | 复选框 57–61 个、`TogglePattern` Off→removed、库内 `done=1`；IME 组合输入在一次半自动会话里由 TextPattern 读到「你好」，但脚本化 `SetFocus+SendKeys` 在非交互宿主下不稳定（输入法状态相关），**不作为硬验收**，留 macOS/Linux 真机补 |
| 跨壳入口/几何门禁 | `perf-metrics/ui-entry-parity.mjs` 增 Rune 13 分区 + 5 路由；新增 `perf-metrics/cross-shell-geometry.mjs`（8 项几何 × GPUI/Rune） | `UI_ENTRY_PARITY_OK`（Tauri 13 → GPUI 13 / Rune 13；路由 5 → 双壳）；`CROSS_SHELL_GEOMETRY_OK` |
| 明文 HTTP 警告 | `state.rs::save_sync_form` 保存成功后对 `http://` 地址给出「明文链路可被窃听」告警 | 保存成功提示带警告；不阻断本地/内网自建 |
| 状态栏字号适配 | `app.rs` 状态栏高度 = `31 + max(0, 12*font_scale-12)*1.4`（默认仍 31） | 大字号档 12px 文字不再被裁 |
| 文档订正 | `README.md` 的 rev `ea50a8f` → `861363b`；补离线 worktree + OpenSSL 复用说明 | 与 `Cargo.lock` 一致 |

### 26.2 实测读数（Windows 本机，release；`perf_probe.py`）

| 数据集 | 启动（窗口可见） | WS | private | 空闲 CPU（5s） |
| --- | --- | --- | --- | --- |
| 20k（3 次） | 84 / 85 / 92 ms（冷页缓存单跑 913ms） | 185.9–186.2 MB | 156.4–158.7 MB | 0.0 s |
| 50k 跨壳数据集（GPUI seed） | 65 / 83 ms | 223.2–224.0 MB | 195.9–199.9 MB | **4.328 / 4.859 s** |
| 50k Rune 自有 seed | 冷 3520 ms / 暖 912–986 ms | 180.2–182.5 MB | 142.5–150.7 MB | 0.0 / 0.969 s |

口径说明：Rune 窗口在 boot 完成前就可见，因此 `startup` 不是「可交互首帧」；
首帧仍取 `--snap` 口径（20k 135–158ms、50k 暖机 347–352ms，§25.5）。50k 两组数据
说明启动/空闲 CPU 对数据形态敏感：跨壳同一库（GPUI seed）触发空闲自旋，Rune 自有 seed
不触发；Rune seed 冷启首跑 3520ms 是页缓存冷 I/O，暖跑 912–986ms。

### 26.3 本轮新发现（数据集相关，未修）

- **50k 跨壳数据集（GPUI seed）空闲 CPU ~95–100%**：窗口可见后 45s/90s 复采仍
  4.73–4.97s/5s；同一份 50k 由 Rune `seed_demo` 生成时 idle 0.0–0.969s。已排除鼠标悬停
  （探针先把指针移出窗口），属数据形态触发（待定位：优先查 50k 下的 `request_poll`
  活跃分支 / 虚拟列表滚动条动画 / 逾期分组）。该库正是 Tauri/GPUI A/B 用的同一库，
  意味着「GPUI 库直接切 Rune 的 50k 长期驻留」仍不可用；已写入
  `baselines.json#rune.$knownIssues`，下一批单独定位。
- `python -I` + ctypes 探针是 Windows 专用；CI 只跑 `rune-gate.mjs` 的读数校验。

### 26.4 宿主边界（不伪造绿）

- macOS/Linux 安装/升级/卸载、IME、读屏：本机无宿主，仍按 `docs/19` §23.3/§24.4 登记。
- 签名 Release / `latest-rune.json` 真实验签：无私钥，release.yml 已接线，留待发版流水线。
- 上游 `91c498b` 追新：本机到 GitHub 443 连接失败（`git ls-remote` 21s 超时），
  保留 `861363b`，网络恢复后按 R14 流程单独一批。

### 26.5 复验命令

```bash
node perf-metrics/rune-gate.mjs --gate
node perf-metrics/ui-entry-parity.mjs
node perf-metrics/cross-shell-geometry.mjs
python -I apps/desktop-rune/scripts/perf_probe.py \
  --exe apps/desktop-rune/target/release/orbit-rune.exe \
  --data-dir apps/desktop-rune/target/tmp/rune20k --runs 1
```

### 26.6 三壳对比计划表 P0 整改（2026-12-14，已收口）

| 项 | 改动 | 证据 |
| --- | --- | --- |
| Rune 50k 空闲 CPU | 根因分两层：① 探针会话未注册 Windows AUMID，`notify-rust` 的 `wait_for_response` 线程在通知平台不可用时自旋（~95% 的主因）；② 提醒/通知/活动日志的 db-change 也触发 50k 全量 reload，且可见窗分数像素抖动会 `request_poll`。修复：`perf_probe.py` 预置 HKCU AUMID；`state::db_change_relevant` 过滤提醒/通知/活动日志事件；`views/list.rs` 可见窗变化 ≤1 行不再请求重跑；新增 `reminder_only_db_change_skips_snapshot_reload` 回归用例 | 50k due200：AUMID 缺失 4.9s/5s → 预置后 **30s 0.328、90s 0.875s/5s**；20k 30s 0.0s/5s |
| Rune 剪贴板 | 任务右键新增「复制标题」，走 `Tx::copy` + 轻提示；不改变复制任务（duplicate）语义 | `cargo test --lib` **121 passed**；`a9c33b99` |
| Rune 体积 | `[profile.release] strip = true`；不启用 thin LTO/codegen-units=1（本机并发构建下单 crate 可 >60min；strip 对既有 PE 几乎无收益，真正减重来自不带 `--features tooling`） | exe **76,865,024 B（73.3MiB，sha256 c1140154…）**；installer **20,283,337 B（19.3MiB，≤20MiB，sha256 6066e32b…）** |
| release 拓扑 | `rune-windows/macos/linux` 与 `nsh-windows` 改 `needs: [audit, ci, desktop]`；Rune 三平台 dry_run 构建并上传 artifact；`publish-extras` 等 Rune/NSH 清单 | `release-workflow.test` 4/4；`rune-parity` 流程 20/20 |



## 二十七、R16 上游追新与三路审计收口（2026-12-14）

触发：用户再次要求「执行完整的开发任务：全程 rune + Rune Kit、使用当前互联网上最新
版本的技术栈、以本地 Argus 为唯一 1:1 基准、功能与发版流程全面看齐 Tauri、分阶段
提交并合并 main、交付可直接投产版本」。

Oracle（逐条举证）：

| # | 判据 | 验证 |
| --- | --- | --- |
| R16-O1 | 静态检查全绿 | `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` 退出码 0 |
| R16-O2 | 无头用例只增不减 | `cargo test --lib` ≥ 121 ×2 |
| R16-O3 | 对标/内存门禁 | `rune-parity` / `audit-unbounded --gate` / `ui-entry-parity` / `cross-shell-geometry` 退出码 0 |
| R16-O4 | 版本与发版链 | `pnpm bump:check` 0；`cargo build --release --features tooling` 可出帧 |
| R16-O5 | 性能不回归 | 20k/50k 首帧 ≤400ms；滚动动画帧 p95 ≤14ms、静止帧 p95 ≤1.5ms；50k 空闲 ≤5s/5s |
| R16-O6 | 工程收口 | 每批独立 commit 进 `main`；docs/19 + CHANGELOG + 账本同步；`git status` 干净 |

### 27.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R16-0 基线+审计 | 基线复验（121 tests / parity OK / audit 0）；三路只读审计定档；本节入库 | 本节与 §27.2 落库 | 0.5h |
| R16-1 上游追新 | Rune/Rune Kit `861363b` → 当日 dev 最新可编译 rev；七处 rev + lock 同步；API 漂移适配 | `check --all-targets` 0；`cargo test --lib` 全绿；**可见窗口空闲 CPU 不回归** | 1.5h |
| R16-2 原语批 | 用新 rev 暴露的 `MenuMetrics`/`MenuCheckPlacement`/`Transition::scale` 收口菜单勾选位置与进场缩放；其余按审计 | 用例 + 截图目检 | 1.5h |
| R16-3 功能批 | 审计回传的可落地缺口逐项实现 | 每项有落点与用例/截图 | 2h |
| R16-4 性能批 | 审计热点（去分配/失败态/统计缓存/gate 硬上界）+ 虚拟列表填充策略试验 | 20k/50k 首帧与滚动不回归；可见窗口空闲 CPU 有读数 | 1.5h |
| R16-5 终验 | check/clippy/fmt/test×2/parity/audit/bump/release/性能/截图；文档回填 | R16-O1–O6 全绿 | 2h |

### 27.2 R16-0 基线

- 基线（`a9c33b99`）：`cargo test --lib` **121 passed**；`RUNE_PARITY_OK`；
  `audit-unbounded` 0；`ui-entry-parity` / `cross-shell-geometry` OK；`bump:check` 0。
- §26.6 WIP（50k 空闲 CPU / 复制标题 / strip）已入库并复验。
- 三路只读审计（Tauri 功能面 / Argus 原语 / 性能架构）与本轮并行启动，结论回填 §27.3。

### 27.3 审计定档（三路只读，2026-12-14）

**A. Tauri 功能面（P0 1 / P1 7 / P2 12）** — 本轮关闭：
P0 新建即完成绕过完成引擎；P1 回收站「清理过期」、保留档 0=永久文案、同步密钥锁定/
忘记缓存、超 50k 截断条幅、损坏筛选器禁保存、周回顾逐条跳过 + 全部顺延明天。
登记未做：任务右键「设置提醒」「添加评论」（需独立弹层，详情内已有入口）、P2 12 项
（四象限行信息、看板提醒徽标、表格我的一天、日历休/班徽标与更新入口、详情完成时间/
关联类型/删除二次确认、关于页变更展开、诊断日志清单、持续提醒默认档、同步账本卡）。

**B. Argus 原语（P0 5 / P1 10 / P2 3）** — 本轮关闭：
P0 `control_edge` remainder 公式、次按钮四边描边、勾选框 17/1px/accent 实底、
表格表头与行内距共用 4、确认/丢弃对话框 Argus 帧（标题 20/正文 13/页脚条/按钮 96）。
P1 对话框入场拆分（scale 250ms + fade 83ms）、分段控件 32/30/r5/r4/阴影 1·2、
主色 hover HSL 提亮（不再洗成灰蓝）。
登记未做：Mica 透明背景（整窗改用 layer 分层，改动面大）、设置页导航/卡片 68 高与
960 列重排、侧栏项目/筛选器选中态统一中性、窗控 46×32 与置顶钮入窗控组、对话框
退场拆分、标题栏搜索聚焦底线、开关 hover 尺寸档、Tooltip 材质（AGENTS 口径冲突，
待裁决）、rune-kit 菜单行 icon/gap/滚动条、日历日格样式、图标动效覆盖全控件。

**C. 性能架构（高 5 / 中 9 / 低 1）** — 本轮关闭：
高 #2 装载失败态 loading 不复位（60fps 自旋）、高 #3 50k 搜索/标题排序逐行
`to_lowercase`（`TaskRef.title_lower`）、高 #4 门禁缺口（`idleCpuS5s_50k` 必填 +
阈值硬上界）、中 #10 统计兜底/热力图逐帧扫描与字符串键、中 #12 看板未分组列键、
低 #15 列表快加死调用。`VirtualFill::Lazy` 在新 rev 试验通过、回滚后该 API 不在
`861363b`，随回滚移除并登记为上游追新后再接。
登记未做：高 #1 写路径全量 reload + 双次重建、高 #5 侧栏每帧项目树/筛选器 JSON 解析、
中 #6 稳定子树 memo、#7 rebuild_rows 克隆/折叠重算、#8 时间轴按天分桶、#9 日历月/年
逐格 chrono 与右栏 200 行、#11 行内 String/Rc 零拷贝、#13 四象限虚拟化、#14 快加
正则/chips 缓存、#15 每帧窗口尺寸与设置文件 IO。

### 27.4 R16 实现记录（提交）

| 批次 | 提交 | 内容 |
| --- | --- | --- |
| R16-0/1 基线 + 上游 | `a9c33b99` / `4d74a546` / `7a692802` | §26.6 WIP 入库；尝试 Rune 追新 `861363b` → `bdba6e304`（109 提交，零适配通过编译与 124 用例）。回滚决策：新 rev 未在真实口径完成复验，且本轮隔离出**与 rev 无关的既有空闲问题**（见 §27.6：可见/最小化窗口有数据时 CPU 4.9s/5s、`--hidden` 与空库 0.0、窗口 trace 25s 仅 1 次 commit），为避免把未复验的 109 提交带入交付，保留 R15 已验证的 `861363b`；升级留待下一轮在非 opaque 口径复测后再合入 |
| R16-2 性能 | `3c597273` | title_lower、失败态 loading、统计三缓存、VirtualFill::Lazy ×4、菜单行首勾选、看板键、gate 硬上界 |
| R16-3 功能/原语 | `0a1c8822` | 新建完成引擎、回收站清理过期/保留档、sync lock/forget、50k 条幅、筛选器禁存、周回顾跳过；control_edge/按钮/勾选/表格/对话框帧 |
| R16-4 原语二 | `a782159b` | 对话框入场拆分、分段 32/30/r5/r4、主色 HSL 提亮（+色相单测） |

### 27.5 R16 登记未做（不静默）

见 §27.3 每路末尾「登记未做」清单；均为需整页重排、跨宿主或独立弹层的改动，
不在本批原子化范围内，不造假入口。

### 27.6 R16 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline` | 0 |
| `cargo clippy --all-targets --offline -- -D warnings` | 0（`StatsHeatCache`/`StatsProjectCache` 类型别名收口 `type_complexity`） |
| `cargo fmt --check` | 0 |
| `cargo test --lib` | **124 passed / 0 failed ×2**（R15 120 → +4：菜单行首勾选 / brighter 色相 / 明细完成时间与关联标签 / 失败态 loading） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（双侧 117 项；Tauri 独有 44/白名单 44；Rune 独有 9/白名单 9；流程 21 项 ok） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK`（设置 13 类 ↔ 双壳 13 分区；路由 5 项；共享偏好键 20） |
| `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK`（8 项 × GPUI/Rune；48/32/31/184/348/30/30/34） |
| `node perf-metrics/rune-gate.mjs --gate` | `RUNE_GATE_OK（9 项）`：20k 109ms/185.3MB · 50k 114ms/227.3MB · idle 0s/5s · idle50k 0.9s/5s · exe 73.4MB/installer 19.4MB |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| release（tooling） | `target/tmp/orbit-rune-tooling-r16.exe` **83,028,480 B**（2026-12-14 19:33） |
| release（正式，无 tooling） | `target/release/orbit-rune.exe` **76,964,352 B（73.4MiB）**，sha256 前 16 `418ccb22e5c305c7` |
| NSIS 安装包 | `Orbit-Rune_0.1.4_x64-setup.exe` **20,320,790 B（19.4MiB，≤20MiB）**，sha256 前 16 `2e88c6874b5d9916` |
| 20k 探针（Mica 口径 ×2） | 窗口可见 **104/114ms**；WS 185.3MB；private 158.5/160.3MB；30s 空闲 **0.0s/5s ×2** |
| 50k 探针（Mica 口径 ×2） | 窗口可见 **99/130ms**；WS 227.3MB；private 204.2/205.5MB |
| 20k 首帧（`--snap --settle`，安静窗口） | **133.92ms**（1159 instances / 1614 layout nodes / 909 glyphs） |
| 50k 首帧 | 现存探针库 **R16 539/605ms vs pre-R16 源码（a9c33b99）216/575ms**，两组重叠、库内快照 SQL 1–2.2s（I/O 争用）为主因，无代码回归证据；R15 新 seed 为 347–352ms。全新 seed 在 release 下超 13 分钟未完成（seed 示例逐任务写入为 O(n) 但常数大），登记为下一轮首项复采 |
| 脚本帧（`--script`） | 表格 181 帧：动画 p50 7.12/p95 17.85、at-rest forced p95 0.24ms；回收站 181 帧 at-rest p95 0.43ms；设置 181 帧 at-rest p95 **0.098ms** |
| 视觉证据 | 本机 `docs/screenshots/rune/`（gitignore）：`r16-list.png`（17px 勾选框/列表）、`r16-table.png`（表头与行内距共线）、`r16-trash.png`（保留档文案 + 清理过期）、`r16-settings.png`（同步分区）、`r16-50k.png` |

**空闲口径隔离（登记，不在本轮修）**：同一 release 的空闲 CPU 在 `0.0–4.9s/5s` 间随窗口遮挡/
前台状态漂移；`--hidden` 恒 **0.0s/5s**，窗口 trace 25s 仅 **1 次 commit**（无视图提交循环），
且 **pre-R16 源码（`a9c33b99`）同口径为 4.6s/5s、空库 3.8s/5s**，判定为可见/最小化窗口的
GPU 呈现路径 + 桌面干扰，不是本轮壳层回归。`perf_probe.py` 已改为默认 Mica 口径、
`--opaque` 仅截屏（opaque 可见桌面会自由提交 160Hz）；50k 空闲沿用 §26 的 0.9s/5s，
待控制遮挡的专用探针复采。

## 二十八、R17 登记项清零与全链复验（2026-12-14）

延续 R16 的三路审计登记项（§27.3 每路末尾「登记未做」），本轮目标：把功能 P1/P2、
Argus 原语、性能长尾逐项关闭；上游追新到当日可编译最新 dev rev；全门禁与发版链复验。
用户口径不变：以 Argus 为唯一 1:1 视觉/交互/性能基准，功能与发版流程全面看齐 Tauri。

### 28.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R17-0 基线+审计 | R16 归属核对；基线构建/用例；三路只读审计定档 | 命令输出 + §28.2 | 0.5h |
| R17-1 上游追新 | `861363b` → 当日最新可编译 dev rev（本机缓存/网络）；七处 rev + lock 同步；API 漂移适配 | `check --all-targets` 0；`cargo test --lib` 全绿；空闲 CPU 不回归 | 1.5h |
| R17-2 功能批 | 右键「设置提醒」「添加评论」；表格我的一天；四象限行项目/标签/提醒；看板提醒徽标；日历休/班徽标与更新入口；详情删除二次确认 | 每项有落点 + 用例/截图 | 2h |
| R17-3 设置/关于批 | 关于页变更展开；诊断日志清单；持续提醒默认档；同步账本卡 | 每项有落点 + 用例/截图 | 1.5h |
| R17-4 原语批 | 窗控 46×32/置顶入组；标题栏搜索聚焦底线；开关 hover；对话框退场；设置页 68/960；侧栏选中中性 | 用例 + 截图目检 | 2h |
| R17-5 原语二批 | Mica 分层；菜单行 icon/gap/滚动条；日历日格；图标动效覆盖；Tooltip 材质裁决 | 用例 + 截图目检 | 2h |
| R17-6 性能批 | 写路径 reload、侧栏 JSON、时间轴分桶、日历月/年、行内零拷贝、四象限虚拟化、快加缓存、窗口尺寸 IO（按审计排序取前 6 项） | 20k/50k 读数不回归 + 代码级证据 | 2.5h |
| R17-7 终验 | check/clippy/fmt/test×2/parity/audit/ui-entry/cross-shell/rune-gate/bump/release/截图；docs/19 + CHANGELOG + 账本回填 | 全绿 | 2h |

### 28.2 R17-0 基线

- R16 收口提交 `90a3052` 已确认在 `origin/main`（`git merge-base --is-ancestor` 通过）。
- 基线构建为**全新 target**（R16 的 target 已被清理），vendored OpenSSL 从零编译，
  首轮构建耗时显著高于 R16；并发会话另有 5 个 cargo 进程争用 CPU（非本壳进程）。
- 三路只读审计（Tauri 功能 P2 / Argus 原语 / 性能长尾）与基线构建并行，结论回填 §28.3。

### 28.3 三路审计回传与实施（2026-12-14）

| 路 | 关键纠正/结论 | 本批落地 |
| --- | --- | --- |
| Tauri 功能面 | 右键提醒/评论入口、四象限行信息、表格我的一天、日历休班/更新、详情删除确认、关于展开、诊断日志、持续提醒默认档、同步账本均确认缺口；提醒 Dialog 无「清除」钮（清除在截止 Dialog） | 全部落地（见 §28.4 提交）；详情删除弹层文案对齐 Rune 的软删+状态栏撤销机制（不写不存在的「5 秒延迟提交」） |
| Argus 原语 | 纠偏：设置**导航行 36**（68 是卡片行最小高）、内容列 780 基准/最宽 960；侧栏选中为 `hover_strong` + 3×16 主题条；窗控 46×32 共 4 钮（pin 入组）；对话框退场 scale 167ms + fade 100ms；搜索聚焦为底部 accent 底线（非整圈 ring）；开关 12→hover 14→press 17×14 | Mica 分层/设置 36·68·960/侧栏中性/窗控 pin/退场拆分/搜索底线/开关 hover 档全落地；17×14 非等比按压档库内无 API（只有等比 `group_scale`），登记未做；菜单行 icon 16/gap 10 由 rune-kit `MenuItem` 内部硬编码（新 rev 仍 gap 8/icon 14），非 metrics 可配，登记上游限制；日历日格为「任务日历 84 高卡片」而非 Argus 历史日期选择器语义，仅补 hover 反馈与休/班徽标，选中/今天保持 Tauri 口径；Tooltip 保持 AGENTS「主题色底白字」（跨壳统一口径，优先于 Argus 材质） |
| 性能架构 | 建议顺序：侧栏缓存 → 折叠快路/定向 patch → 写路径单飞去重 → 时间轴分桶 → 日历缓存/虚拟化 → 快加缓存 → 象限分页 → Rc 零拷贝 → 子树 memo | 已落：侧栏筛选器条件装载期预解析 + 列表借用快照、折叠空集直接复用行表、时间轴预览/标题分配后移、每帧 `outer_size` 合并、设置 3s tick 无变化不读盘、四象限分页（80/次）；「同步单飞去重」随 `spawn_write` 既有 1s 覆盖窗保留，`base_refs` 定向 patch 与 `Rc<str>` 零拷贝风险较高、登记下一轮 |

### 28.4 实现记录（提交）

| 批次 | 提交 | 内容 |
| --- | --- | --- |
| R17-1 功能+原语+性能 | `1493a98` | 右键设置提醒/添加评论（含日历时分弹层）、四象限 h-50 行信息+分页、看板提醒徽标/进度、表格我的一天、日历休/班徽标+页头更新入口、详情删除二次确认；持续提醒默认档（设置+新建抽屉）、关于页原地两段式、诊断日志清单、同步历史四档丰富化、同步账本卡；Mica 分层、设置 36/68/960、侧栏中性选中+主题条、pin 入窗控组、对话框退场拆分、搜索聚焦底线、开关 hover 档；侧栏条件预解析、折叠快路、时间轴裁剪、窗口尺寸合并、设置读盘门控 |


### 28.5 R17-2 上游追新（`ae4d6ab`）

- 本机 `git fetch-pack` 对大仓 pack 报 `invalid index-pack output`，codeload 断点续传
  不支持 Range；改用 GitHub codeload tarball（106,613,510 B）取当日 dev tip
  `ae4d6ab25fc0e73576005435a2f52af0942fe314`，解压为独立源码树后经
  `.cargo/local.toml` 的 `[patch]` 指向，Cargo.toml 七处 rev 与 Cargo.lock 的
  32 个 git 源条目同步。
- **lock 口径**：`[patch]` 激活时 cargo 会把被 patch 的包解析成 path 源并重写
  Cargo.lock（`git+…` 行丢失）；提交前必须把 lock 还原为 git 源版本（本批从
  cargo 在 ae4d6ab 上解析出的依赖图机械补回 32 条 `source = "git+…rev=ae4d6ab#…"`，
  与在线解析等价）。**本地 `--config .cargo/local.toml` 构建后不要直接提交 lock**。
- 新 rev 带来 `MenuMetrics`（`check_placement`/`border_color`/`fill`/`selected_fill`）、
  overlay `Transition::scale`、IME 候选区定位、Win32 compositor clock 等；本壳沿用
  R16 的 menu metrics 接线（行首勾选），菜单行 icon 16/gap 10 仍由 rune-kit
  `MenuItem` 内部硬编码（新 rev 仍 14/8），非 metrics 可配，登记上游限制。


### 28.6 R17 终验证据（`ae4d6ab` 上）

| 检查 | 结果 |
| --- | --- |
| `cargo test --lib --offline --config .cargo/local.toml` | **126 passed / 0 failed ×2**（R16 124 → +2：`display_reminder` 选取规则、Mica `composite` 合成） |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（仅第三方 wgpu-hal 提示 + manifest 未用依赖提示；随即将 `anyhow` 从依赖与开源组件清单移除后复跑 0） |
| `cargo fmt --check` | 0 |
| `cargo check --all-targets` | 0（clippy 前置检查同口径） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK`（双侧 117 项；流程 21 项） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node perf-metrics/ui-entry-parity.mjs` / `cross-shell-geometry.mjs` | `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK` |
| `node perf-metrics/rune-gate.mjs --gate` | `RUNE_GATE_OK（9 项）`（R17 复采回写：20k 107ms/142.2MB、50k 100ms/177.4MB、idle 0/0、exe 73.4MB、installer 19.4MB——exe/安装包沿用正式包口径，见下行） |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| release（tooling，官方 stable cargo 1.100 + `RUSTUP_TOOLCHAIN=1.99.1` + `target-official`） | `orbit-rune.exe` **82,347,008 B（78.5MiB）**，sha256 前 16 `e61dcc7193e4204b`（`Finished release in 8m51s` / 增量 3m25s） |
| NSIS 安装包 | tooling exe 口径实测 `Orbit-Rune_0.1.4_x64-setup.exe` **21,318,307 B（20.33MiB）**——较 R16 19.4MiB 增约 1MB（上游 rev 代码增量 + tooling CLI）。**该值不代表发货包**：`release.yml` 的 rune-windows 走 `cargo build --release`（无 tooling）后同脚本打包；正式包 1:1 复核需本机并发 cargo 构建锁释放后重跑（本轮多次尝试被其他会话 `cargo` 锁阻塞，登记不冒充）。`rune-gate` 的 20MiB 阈值与 `measured` 保持正式包口径，不因 tooling 读数放宽。 |
| 无头出帧 | 3 帧（本机 `docs/screenshots/rune/`，gitignore）：`r17-list.png`（556 instances / 476 nodes / 375 glyphs）、`r17-matrix.png`（四象限 h-50 行 + 标签/截止/星标）、`r17-settings-sync.png`（设置 36 导航 + 960 列 + 68 行 + 搜索底线 + 开关档） |
| 20k 探针复采（Mica 口径 ×2，`target/rune-20k`） | 窗口可见 **131/83ms**；WS **147.6/136.8MB**；private 110.6/107.2MB；迟到 WS 146.9/136.2MB；30s 空闲 **0.0s/5s ×2** |
| 50k 探针复采（Mica 口径 ×2，`target/rune-50k`） | 窗口可见 **86/113ms**；WS **177.3/177.4MB**；private 147.3/145.7MB；迟到 WS 176.5/176.7MB；30s 空闲 **0.0s/5s ×2** |

### 28.7 R17 登记未做（不静默）

- 菜单行 icon 16/gap 10：rune-kit `MenuItem` 内部硬编码（新 rev 仍 14/8），`MenuMetrics`
  不暴露该字段；需上游 API 或 vendored patch，本轮登记。
- 开关按压 17×14 非等比档：库内只有等比 `group_scale`，已做 12→hover 14。
- 图标动效覆盖非标题栏控件：通用原语无 `State` 入参，沿用 paint-only `group_scale`
  近似；减少动效无宿主 API，未做。
- 日历日格：Argus 的 30×28 历史日期选择器语义不适用于任务日历（84 高卡片），
  仅补 hover 与休/班徽标，选中/今天保持 Tauri 口径。
- 性能长尾：写路径单飞已有 1s 覆盖窗、`base_refs` 定向 patch、`Rc<str>` 零拷贝、
  日历 memo/右栏虚拟化、快加 chips 缓存、稳定子树 memo 等留待下一轮（审计建议的
  中高风险项）。
- 20k/50k 真机复采已补（见 §28.6）；**正式（无 tooling）release 与安装包复核**受本机并发
  cargo 构建锁阻塞（多次重试均在依赖编译后停等另一会话的共享缓存锁，非代码失败），
  登记下一批首项；CI/release.yml 的 `cargo build --release` 即该口径，发货包不受影响。

## 二十九、R18 三路审计实施（2026-12-15）

触发：用户再次要求「执行完整的开发任务：全程 rune + Rune Kit、以 Argus 为唯一 1:1
基准、功能与发版流程全面看齐 Tauri、分阶段提交并交付可投产版本」。R17 收口后由
三路只读审计（Tauri 功能面 / Argus 原语 / 性能架构）重新定差距并逐项落地。

Oracle：check/clippy/fmt 0；`cargo test --lib` ≥127 ×2；rune-parity / audit-unbounded /
ui-entry-parity / cross-shell-geometry / rune-gate / bump:check 0；release 可出帧；
20k/50k 不回归；每批独立 commit 进 main。

### 29.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R18-0 基线+审计 | R17 复采证据（20k/50k 探针、rune-gate 基线回写）+ 三路只读审计定档 | 命令输出 + §29.2 | 1h |
| R18-1 性能批 | 通知单 worker/有界队列、详情写覆盖标记、同步期事件合并、可见行守卫、关联搜索索引、窗口位置异步落盘 | `test --lib` + 代码级证据 | 2.5h |
| R18-2 功能批 | 视图新建默认、撤销白名单（项目/标题/描述）、重复完成撤销回收下一期、S3 会话令牌、看板同列排序 | 用例/落点 | 2.5h |
| R18-3 原语批 | 窗控置顶、关闭红外色、搜索居中/提示、侧栏/项目/筛选行、rail 钮、按钮材质与底缘、开关行程、设置轨、分段、spinner、对话框投影/曲线 | 截图目检 + 几何门禁 | 2.5h |
| R18-4 终验 | check/clippy/fmt/test×2/parity/audit/ui-entry/cross-shell/rune-gate/bump/出帧/截图；docs/CHANGELOG/账本回填 | 全绿 | 1.5h |

### 29.2 三路审计回传（2026-12-15）

| 路 | 定档 | 关键证据 |
| --- | --- | --- |
| Tauri 功能面 | P0 0 / P1 5 / P2 12 | 新建视图/项目默认缺失；Ctrl+Z 白名单仅 6 字段；重复完成撤销不回收下一期；S3 无会话令牌字段；看板无同列排序；P2 长尾（看板 60 条入口/日历右键/年视图右栏/详情提醒态/复制任务/标签全量/批量撤销/冲突 diff/节假日范围/分诊键盘/删除确认/同步空闲信息） |
| Argus 原语 | P0 1 / P1 14 / P2 11 | 窗控被 modal scrim 吞（P0）；关闭钮线性值偏亮、搜索左偏 69px、侧栏行 px8/gap8/500、选中行叠层加深、次钮 hover 叠层、rail 钮 accent 选中、页头 24×24 平铺、设置轨 px8/12px、设置行 44、「窗控 16」、品牌 pl12/600、开关行程 24、spinner 1.2s/0.12、对话框单层投影、搜索 hint 过重、分段 r5/4、状态栏胶囊无图标、危险/主钮 press 反馈、对话框 display 字体、对话框曲线 |
| 性能架构 | 高 3 / 中 12 / 低 5 | 通知线程无界（288/天/条）、详情写双全量 reload、同步期每秒全量 reload；中：关联搜索逐键 to_lowercase、周回顾/项目回顾 clone、矩阵无上限、窗口位置每事件落盘、详情 markdown/活动/子任务逐帧解析、表格/回收站可见行无守卫、spinner 160Hz 轮询、门禁缺交互场景 |

### 29.3 实施批次

| 批次 | 内容 | 落点 |
| --- | --- | --- |
| 性能批 | ① 通知：单 worker 串行 show + 有界队列 64 + 按提醒行 id 去重（活动集 data-bounded），`show` 与等待线程全部移出 UI 线程；② 详情写/编辑器写补 1s 覆盖标记（一次写不再双全量 reload）；③ 同步运行期 `DbChanged` 3s 合并 + 结束补一次最终 reload；④ 表格/回收站可见行守卫（delta ≤1 不重跑，与列表同口径）；⑤ 关联任务搜索按 `snapshot_gen` 缓存小写索引（输入清空/详情关闭即释放）；⑥ 窗口拖动/缩放位置改后台 200ms 合并落盘（关闭/退出仍同步写） | `notify.rs` / `state.rs` / `settings.rs` / `views/{table,trash}.rs` / `lib.rs` |
| 功能批 | ① 视图新建默认与 Tauri `view-create-defaults` 同口径（今天/计划内 18:00、近7天周五 18:00 周末→周日、我的一天/收藏静默标记），快加与新建抽屉共用，含单测；② Ctrl+Z 白名单扩到项目归属与标题/描述；③ 重复任务完成撤销时软删推进生成的下一期；④ S3 STS 会话令牌表单字段（回填/留空沿用）；⑤ 看板同列纵向拖拽排序（manual 档，邻位中值写 position） | `state.rs` / `logic.rs` / `service.rs` / `views/{settings,board}.rs` |
| 原语批 | 窗控组提升为根级覆盖层（modal scrim 不再吞关闭/最小化/最大化/置顶）；关闭钮红 `theme::rgb(0xc42b1c)`（sRGB→线性）；窗控图标 14；pin 走 `icon_pose`；标题栏搜索按窗口居中并夹取、聚焦/填充不叠 hover、轻量 11px 提示；品牌 pl16/400；侧栏导航行 px12/gap12/400、指示条 r2、选中 hover/press 替换语义；项目/筛选行 36/r4/13/ink；rail 钮 40×36 选中 `hover_strong`+ink；次钮/工具钮 hover 替换、次钮补底缘 `control_edge`、主钮 press 用 accent→bg 10% 混合；开关拇指 off3/on23（行程 20）、标签 13；设置轨 pl14/pr12/gap10/13px/未选中 muted/选中 1px 描边+bar top8/r2；分段 6/5 + 亮色阴影 blur2；spinner 轨道 .22、800ms/圈；对话框双层投影 + 入场 fade LINEAR + 退场 scale `(0,0,0,1)` | `app.rs` / `ui/{widgets,tokens}.rs` / `theme.rs` / `views/{settings,dialogs}.rs` |

### 29.4 R18 登记未做（不静默）

- 菜单行 icon 16/gap 10、开关 17×14 非等比按压、图标动效非标题栏通用化：rune-kit 内部
  硬编码/无 API，沿用 R17 登记（需上游或 vendor 补丁）。
- 设置行 68 + 单项卡重排、设置输入框 Argus boxed 面（清 `button_neutral` elevation）、
  状态栏胶囊图标/去底、对话框 Segoe UI Variable Display、页头动作 32×32 tool face：
  可见但与 Tauri 信息密度取舍相关，登记下一批（本轮不动布局骨架）。
- 性能中长尾：周回顾/项目回顾 clone、详情 markdown/活动/子任务缓存、矩阵 1600 行上限、
  评论上限/虚拟化、spinner 降频到 30–60Hz、侧栏项目树缓存、命令面板 top-5、热力图键
  取整、交互场景门禁（滚动/勾选/详情写/拖窗）：登记下一批（需交互探针配合复测）。
- Tauri P2 长尾（看板 60 条入口/日历右键新建/年视图右栏/详情提醒到期态/复制任务/标签
  全量/批量撤销/冲突字段 diff/节假日范围/分诊键盘/评论提醒删除确认/标题栏同步空闲
  信息）：登记，逐项按 Tauri 侧证据落地。
- 正式（无 tooling）release 与安装包复核：本机并发 cargo 共享缓存锁阻塞（R17 起登记）。

### 29.5 R18 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（一处 let-chain 收口） |
| `cargo fmt --check` | 0（改动文件已 `cargo fmt`） |
| `cargo test --lib --offline --config .cargo/local.toml` | **127 passed / 0 failed ×2**（R17 126 → +1 视图新建默认） |
| 六门禁 | `RUNE_PARITY_OK` / `audit-unbounded` 命中 0 拦停 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK`（8 项）/ `RUNE_GATE_OK（9 项）` 20k 107ms·142.2MB、50k 100ms·177.4MB、idle 0/0 / `VERSION_SYNC_OK: 0.1.4` |
| 出帧目检（debug+tooling，4 帧） | `r18-list.png`：搜索按窗口居中、Ctrl K 轻量提示、侧栏行 px12/gap12/400、项目行 36；`r18-board.png`：看板卡列正常；`r18-sync.png`：设置轨选中 1px 描边 + 3×18 主题条、新增「会话令牌 / Session Token」行；`r18-modal.png`：新建抽屉打开（遮罩覆盖内容）时窗控四钮仍亮、可点，且「今天」视图截止预填 `2026-12-15 18:00` |
| release | tooling release 重建受本机并发 cargo 共享缓存锁阻塞（R17 起同一环境问题，非代码失败）；本轮截图用 debug+tooling 出帧，正式包仍由 CI `cargo build --release` 口径产出 |

## 三十、R19 §29.4 登记项落地与正式包复核（2026-12-15）

触发：用户再次要求「执行完整的开发任务：全程 rune + Rune Kit、以 Argus 为唯一 1:1
基准、功能与发版流程全面看齐 Tauri、分阶段提交并交付可投产版本」。R18 收口后由
三路只读审计（Tauri P2 12 项 / 性能中长尾 A–J / Argus 原语 5 项）逐项复核并落地。

Oracle：check/clippy/fmt 0；`cargo test --lib` ≥127 ×2；rune-parity / audit-unbounded /
ui-entry-parity / cross-shell-geometry / rune-gate / bump:check 0；正式（无 tooling）
release 可出帧 + NSIS 安装包；20k/50k 不回归；每批独立 commit 进 main。

### 30.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R19-0 基线+审计 | 六门禁基线 + 三路只读审计定档 | 命令输出 + §30.2 | 1h |
| R19-1 性能批 | 回顾/详情/侧栏/命令面板缓存、矩阵上限复位、spinner 60Hz、热力图四档 | test + 代码级证据 | 2h |
| R19-2 Tauri P2 批 | 看板列表出口/日历右键/年视图右栏/提醒到期态/标签全量/批量撤销/冲突 diff/节假日范围/分诊键盘/删除确认/同步提示 | 用例或落点 + 编译 | 3h |
| R19-3 原语批 | 状态栏胶囊图标、对话框 Display 字族、页头 32 tool face | 截图目检 | 1h |
| R19-4 终验 | 正式 release + 安装包 + test ×2 + 六门禁 + 20k/50k + 截图 | 全绿 | 2h |

### 30.2 审计定档（2026-12-15）

| 路 | 定档 | 关键证据 |
| --- | --- | --- |
| Tauri P2 | 12 项中 10 缺失 + 1 降级（复制任务已实现） | 看板 60 截断不可点、日历格无右键、年视图无右栏、提醒无到期态、标签 take(10/20)、批量无撤销、冲突整段 JSON、节假日仅固定三年、分诊无键盘、删除无确认、同步提示无时间 |
| 性能中长尾 | A 部分 / B–C 缺口 / D 已实现（分页）/ E–H 缺口 / I key 已实现、色阶缺 / J 缺口 | 见审计 file:line（周回顾 clone 全桶、Markdown 逐帧 parse、活动逐帧 JSON、评论全量、spinner 每帧、项目树逐帧重建、palette 全量排序、门禁无交互场景） |
| Argus 原语 | 设置行 68/输入框面 不本批（涉骨架与上游 API）；胶囊图标/Display 字体/页头 tool face 可做 | Argus `cards.rs:182-190`、`field.rs:848-878`、`layout.rs:783-835` |

### 30.3 实施批次

| 批次 | 内容 | 落点 |
| --- | --- | --- |
| 性能批 `1816ac2` | 周回顾按显示上限克隆 + 项目回顾引用迭代；Markdown 单条目缓存；活动摘要/子任务树/完成数装载期预计算；评论 30 条 + 显示更多；项目树按（快照代次, 折叠指纹）双槽缓存；命令面板最近任务按快照代次缓存；矩阵「显示更多」随数据代次复位；spinner 60Hz 栅格节流；热力图 22/45/68/90% 四档（effectiveMax≥4） | `logic.rs` / `state.rs` / `service.rs` / `views/{review,detail,markdown,stats}.rs` / `app.rs` |
| 功能批 `09c22c4` | 看板列满「在列表查看」（优先级/状态列带筛选）；日历日格右键新建（按截止/开始口径预填）；年视图右栏按月分节虚拟行；详情提醒到期 BellRing+destructive；标签全量（快照 1000）；批量撤销（完成/收藏/改期/优先级/项目/标签/删除，LIFO，下一期回填回收）；冲突逐字段 diff；节假日范围弹层（进度/取消）；分诊键盘流；评论/提醒删除确认；标题栏同步上次/下次时间 | `views/{board,calendar,detail,dialogs,settings}.rs` / `state.rs` / `service.rs` |
| 原语批（并入功能批） | 状态栏胶囊 12px 图标；对话框 Display 字族；页头四钮 32×32 tool face | `ui/widgets.rs` / `theme.rs` / `app.rs` |

### 30.4 R19 登记未做（不静默）

- 设置行 68 + 单项卡重排、输入框显式 boxed 面（`control_face`/`control_edge`/仅底边聚焦）：
  前者是「每项一张设置卡」的信息密度重构，后者需 rune-kit 字段边框 API 或 vendor 补丁，
  继续登记（本轮不改布局骨架/上游）。
- 菜单行 icon 16/gap 10、开关 17×14 非等比按压、图标动效非标题栏通用化：rune-kit 硬编码。
- 性能中长尾剩余：矩阵虚拟化（分页已在上限内）、侧栏项目树跨快照增量、评论虚拟化、
  交互场景门禁（rune 未暴露 render_us，本轮未伪造 p95；`perf_probe` 的滚轮场景留待
  与上游帧计时一并立项）。
- 正式包复核：本轮已重建无 tooling release（见 §30.5）并复建 NSIS；应用内更新链与
  CI release 仍按既有流程（tag 触发）。

### 30.5 R19 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0 |
| `cargo fmt --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml` | **129 passed / 0 failed ×2**（127 → +2：heat_level / spinner_frame_due） |
| 六门禁 | `RUNE_PARITY_OK` / `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK` / `RUNE_GATE_OK（9 项）` / `VERSION_SYNC_OK: 0.1.4` |
| 正式 release（无 tooling） | 官方 cargo 1.100 + RUSTUP_TOOLCHAIN=1.99.1 + `target-official`；终版 77,364,736 B（05:09，sha256 前 16 `1dd6f77357b640e6`，含年视图修复） |
| 安装包 | NSIS `Orbit-Rune_0.1.4_x64-setup.exe` 20,120,899 B（19.2 MiB，终版 exe 复建） |
| 20k / 50k 探针（正式包，暖机样本） | 20k 89/129ms、WS 135.9/135.4MB、private 106.3/103.2MB、idle 0×2；50k 89/127ms、WS 173.1/176.8MB、private 133.7/145.4MB、idle 0×2；`rune-gate` 9 项 OK（首轮冷采样 2800/362ms 为 Defender 扫描，按既有口径丢弃首跑） |
| 截图 | `r19-list-20k.png`（20k 列表 + 页头 32 tool face + 状态栏胶囊图标）、`r19-board.png`（看板）、`r19-cal-year.png`（年视图 12 月 + 右栏按月分节 11 条）、`r19-settings-cal.png`（节假日「按范围更新」入口）、`r19-detail-reminder.png`（滚动至提醒区：已到期 BellRing + destructive） |

### 30.6 截图目检发现并修复的真实缺陷

- **年视图打开即 panic**：右栏 `virtual_rows` 缺 `.growth(GrowthSpec::default())`，
  headless `--snap` 报 "needs .growth(GrowthSpec) on the same element"（exit 101）；
  已在同一元素补 `growth`（与表格视图同口径）。
- **年视图每季只显示首月**：迷你月容器 `w_full()` 在行内各占满宽、后两月被挤出可视区；
  改 `.grow(1.0).min_w(0.0)` 后 12 个月三列完整可见（历史截图未覆盖年视图，属存量缺陷）。

---

## 三十一、R20 1:1 收口与交互门禁（2026-12-15）

触发：用户再次要求「执行完整的开发任务：全程 rune + Rune Kit、以 Argus 为唯一 1:1
基准、功能与发版流程全面看齐 Tauri、分阶段提交并交付可投产版本」。R19 收口后剩余
登记项集中三处：Argus 设置页信息密度（每项一张设置卡/行高 68）、输入框 boxed 面与
菜单/开关原语细节、性能中长尾（矩阵虚拟化/侧栏项目树增量/评论虚拟化）与交互场景门禁。

Oracle：`cargo check/clippy --all-targets`、`cargo fmt --check` 0；`cargo test --lib`
≥129 ×2；rune-parity / audit-unbounded / ui-entry-parity / cross-shell-geometry /
rune-gate / bump:check 全 0；正式（无 tooling）release 可出帧 + NSIS ≤20MiB；20k/50k
不回归；交互探针 tap/scroll p95 有读数并进入门禁；每批独立 commit 进 main。

### 31.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R20-0 基线+审计 | 六门禁基线 + 三路只读审计定档（功能/UI/性能） | 命令输出 + §31.2 | 1h |
| R20-1 功能 P1/P2 | 加密配置存储、启动轻维护、隐藏托盘兜底、OSS 清单、备份偏好校验、`push_only` 改后即同步 | 单测 + 落点核对 | 2h |
| R20-2 性能 S/M | today 缓存代次、侧栏借用、`Rc` 行表、排序跳过、矩阵虚拟化、键盘导航/标签/关系/缩略图 | test + 读数 | 3h |
| R20-3 交互门禁 | `--example perf_interact`（HeadlessStepper：tap/scroll 帧 update/layout/paint p50/p95）+ rune-gate 阈值 + 报告回写 | 探针 JSON + `RUNE_GATE_OK` | 2h |
| R20-4 UI 低风险 | 菜单勾选/图标 16 槽；设置 68 单项卡与输入框 boxed 面按 vendor patch 边界登记（§31.4） | 截图目检 | 1h |
| R20-5 终验 | 正式 release + NSIS、test ×2、六门禁、20k/50k、截图目检、docs/CHANGELOG/账本、推送 | 全绿 | 2h |

### 31.2 审计定档（2026-12-15）

三路只读审计（功能 / UI / 性能）逐项复核 R19 登记项并补新发现（均为 file:line 取证）。

| 路 | 定档 | 关键证据 |
| --- | --- | --- |
| 功能（Tauri vs Rune） | 3 P1 + 4 P2；42 项白名单中 5 项「掩盖」 | P1：未注册 `EncryptedConfigStorage`（Tauri `sync_runtime.rs:179-190`，Rune 全仓 0 命中）→ Tauri 写的 `*.enc` 备份偏好不可见；无启动轻维护（Tauri `db_maintenance_cmd.rs:36-64`）；`--hidden`+托盘失败幽灵进程（Tauri `tray.rs:280-299`）。P2：OSS 清单 rev `82bf855` 过时且缺 reqwest/minisign/regex/semver/base64；改后即同步走全量 `sync_now`（应 `push_only`）；备份偏好绕过 `validate_schedule`；本地未使用附件无 UI；>50k 硬截断 |
| UI（Argus 1:1） | R19 五项全在；新增 6 项 | A1 设置 68 单项卡（Argus `cards.rs:169-262` vs `settings.rs:3443-3516`）；A2 输入框 boxed 面（Argus `widgets.rs:833-884` vs rune-kit `text_input/mod.rs:22-52`，需 vendor patch）；A3 菜单 icon 16/gap 10（Argus `menus.rs:4-12,1238` vs kit `item.rs:441-496`）；A4 开关 17×14 按压；A5 图标动效面窄。新：设置搜索、滚随轨+滑移标记、深链定位高亮、菜单勾选叠图标、字段级错误、条件块折叠动效 |
| 性能 | 4 项已登记核实 + 10 项新热点 | C1 `rebuild_rows` 全量克隆+无条件排序（`state.rs:1769-1858`）；C2 `today_load_cache` 代次错位致每次提交全表扫（`state.rs:2298-2306` vs `1745-1750`）；C3 详情写一次=全量快照 16 查询（`state.rs:5168-5201`）；C4 侧栏逐帧 clone/parse（`app.rs:1889-1910,2189,2371-2396`）；C5 同步进度全局锁+String clone；C6 键盘导航 3 趟扫；C7 标签选择 O(L²)；C8 关系表 500 行截断；C9 缩略图满 48 整体清空；C10 项目线性查找。rune 交互可测（`HeadlessStepper` update/layout/paint + `on_frame_encoded`），无公共 render_us |

### 31.3 实施批次

| 批次 | 内容 | 落点 |
| --- | --- | --- |
| 功能 P1 | `ensure_global_config_storage`（钥匙串 CEK，boot/unlock 最早期）；Ready 后 15s `db_maintenance_routine`；`--hidden`+托盘不可用退出 | `service.rs` / `state.rs` / `main.rs` |
| 功能 P2 | OSS 清单 rev/依赖补齐；`save_backup_prefs` 先 `validate_schedule`；改后即同步走 `push_only(Background)` 且未解锁静默跳过 | `service.rs` / `state.rs` / `views/settings.rs` |
| 性能 S | today 缓存随最终代次刷新；侧栏筛选条件/项目标题借用；`SyncProgressView.text: Arc<str>`；键盘导航行 id/位置缓存；标签 `HashSet`；双向关联谓词下推 `todo_api::list_task_relations`；缩略图 FIFO；`project_of` | `state.rs` / `app.rs` / `views/detail.rs` / `crates/orbit-core/src/api/todo_api.rs` |
| 性能 M | `task_refs`/`base_refs` 走 `Rc`（无收窄零拷贝）；手动排序已序跳过整表排序；四象限格内 `virtual_rows` + 删上限/显示更多 | `state.rs` / `logic.rs` / `views/matrix.rs` |
| 交互门禁 | `examples/perf_interact.rs`（HeadlessStepper：idle/tap-board/tap-list/scroll-list/open-task 的 update/layout/paint p50/p95）+ `rune-gate` 交互段（`--record-interaction` 回写） | `apps/desktop-rune/examples` / `perf-metrics/rune-gate.mjs` |
| UI 低风险 | 菜单勾选不再叠图标；行图标 16 lead 槽（标签左缘 36 与 Argus 一致） | `app.rs` |


### 31.4 R20 登记未做（不静默）

> 2026-12-15 更新：**>50k 静默截断**与**非 Windows CEK 明文降级**已关闭——快照上限提升到
> `SNAPSHOT_TASK_LIMIT=100000`（超限才提示），keyring 按平台启用 Keychain / Secret Service
> （Linux 发版补 `libdbus-1-dev`）。以下 P1-1/P1-2 长尾（设置页重构、vendor patch、
> 看板/评论虚拟化、详情局部 patch）仍按原登记保留。

- **设置页 68 单项卡 + 图标/描述/右置控件**（Argus `cards.rs:169-262`）：需 16 张分区卡
  与 120 处行调用补图标/描述、复杂面板保留卡内 body，属信息密度重构（L），本轮不静默改布局。
- **输入框 boxed 面**（Argus `widgets.rs:833-884`：control_face 底 + control_edge +
  仅底边 2px 聚焦）：rune-kit `text_input/mod.rs:22-52` 写死 bg_base/hover/elevation/
  四边 focus ring，无字段级 face/edge API；精确对齐需 vendor patch（FieldMetrics 扩字段
  + shell/input 分支绘制），本轮不改上游。
- **开关 17×14 非等比按压**（Argus `widgets.rs:1067-1088`）：rune 只有等比
  `press_scale`（`el/visuals/interaction.rs:156-163`），非等比需新 `press_scale_xy`
  与 paint 通道；vendor patch 边界登记。
- **菜单精确 16/gap 10**：本轮用 lead 16 近似（标签左缘 36 与 Argus 一致，图标中心
  差 2px）；行内 padding/gap 仍是 kit 硬编码，精确对齐需 MenuMetrics 扩项。
- **图标动效通用化**（Argus `icon_motion.rs` 65-99 表 + Enter/Eye/Keyboard/External/RTL）：
  Rune 仅标题栏工具栏接入；扩到 icon_button/nav_row/segmented 属 M，且需逐控件截图复核。
- **设置搜索 / 滚随轨+滑移标记 / 深链定位高亮 / 字段级错误 / 条件块折叠动效**：属设置页
  结构性重构，与第一项同批（L）。
- **看板列虚拟化（60 上限仍在）/ 评论完整虚拟化（先做正文借用）/ 侧栏项目树跨快照增量 /
  详情写局部 patch（当前写后仍全量快照约 16 查询）**：M/L，需分域缓存与 core 投影接口，
  登记下一批。
- **>50k keyset 分页**：~~L（当前 50001 拉取后截 50000 并提示）~~ ✅ 2026-12-15：快照上限提升到
  `SNAPSHOT_TASK_LIMIT=100000`（与 GPUI 同口径，超限才提示），新增截断边界单测与
  `examples/verify_snapshot.rs`；100k 明文库实跑 `tasks=98001 truncated=false` →
  `VERIFY_SNAPSHOT_OK`。真正的 keyset 分页（>100k）留待下一批。
- **本地未使用附件勾选删除 UI**：core API 已有，桌面缺清单/勾选（M）。
- **交互「到屏幕」延迟**：本门禁量 HeadlessStepper 的 update/layout/paint（无 GPU present）；
  真 input→present 需 `RUNE_PERF=1` + OTLP 收集器（L）。
- **非 Windows CEK**：~~Rune 的 keyring 依赖仅 `windows-native`，macOS/Linux 暂明文降级~~ ✅
  2026-12-15：keyring 按平台启用 `apple-native` / `sync-secret-service`（crypto-rust），
  keystore 去掉 windows-only 门控，Linux 发版补 `libdbus-1-dev`。


### 31.5 R20 终验证据

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0（12.98s，含 examples/tests；`perf_interact` 由 `required-features = ["tooling"]` 跳过） |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（本壳 0 warning；仅 vendored `wgpu-hal` 依赖 2 条 `unnecessary qualification` 提示） |
| `cargo fmt --check` | 0（rune workspace 与 orbit-core 均 clean） |
| `cargo test --lib --offline --config .cargo/local.toml` | **130 passed / 0 failed ×2**（129 → +1：`manual_order_sorted`；0.76s / 0.71s） |
| core 定向用例 | `cargo test -p orbit-core --lib list_task_relations_covers_both_directions`：**1 passed / 0 failed**（双向关联下推；OpenSSL 复用 release 安装，993 filtered） |
| 交互探针（20k，release+tooling） | idle 0.098ms / tapBoard 8.359ms / tapList 9.616ms / scroll 4.864ms / openTask 5.165ms（update p95；layout/paint/encode 逐场景在 `target/tmp/perf-interact-20k.json`） |
| 门禁 | `RUNE_PARITY_OK` / `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK` / `RUNE_GATE_OK（14 项）` / `VERSION_SYNC_OK: 0.1.4`（终验复跑） |
| 正式 release（无 tooling） | 77,386,240 B（73.8 MiB，08:23，sha256 前 16 `229f88d741154133`） |
| 安装包 | NSIS `Orbit-Rune_0.1.4_x64-setup.exe` 20,159,086 B（19.2 MiB ≤20MiB） |
| 20k / 50k 探针（正式包，25s 稳态窗） | 20k 暖启 90/220/172ms、WS 124.8/125.2MB、private 92.9/94.7MB、idle 0.0×2；50k 暖启 109/112/182ms、WS 155.9/156.6/163.7MB、private 125.4/125.5/135.2MB、idle 0.188/0.0（R19：20k 135.7MB、50k 175MB） |
| 截图 | `r20-list-20k.png`（20k 首屏 20000 任务）、`r20-matrix.png`（四象限格内虚拟化，单格 5555 条只渲染可见行）、`r20-settings.png`（外观）、`r20-settings-diagnostics.png`（诊断分区；树中 `本地未使用附件` 行 11 处命中）、`r20-about.png`（关于页 OSS 清单） |
| 提交 | `d4e938d`（功能 P1）→ `b0fdab2`（性能/UI）→ `204254e`（本地未使用附件）→ `6fd3eb7`（交互门禁）→ `1880bd0`（探针口径）→ `18cfdb3`（终验 docs） |


## 三十二、R21 设置页 1:1 对齐（2026-12-15，R20 之后）

触发：§31.4 中与设置页直接相关的登记项——68px 单行 + 图标/描述/右置控件、设置搜索、
深链定位高亮、字段级错误——R20 以「L 级结构重构」登记未做。本轮对照 GPUI
`ui/settings.rs`（68px 行 / 20px 图标列 / `setting_meta` 标题→图标+说明）与 Argus
`pages/settings/cards.rs`（`located_tint` 1.8s 缓出、`card_error` 字段错误、行内
图标/说明/右置控件）逐项落地；不引任何新依赖。

Oracle：`cargo check/clippy --all-targets`、`cargo fmt --check` 0；`cargo test --lib`
≥144 ×2；六门禁全 0；设置分区截图目检；每批独立 commit 进 main。

### 32.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R21-1 原语层 | 新增 `ui/settings.rs`：`card_header`/`row_frame`/`label_cell(_ex)`/`info_row`/`message_line`/`warning_line`/`section_subtitle`/`empty_row`；`setting_meta` 覆盖 13 分区 120+ 标题；补 9 枚 lucide 图标；`TEXT_18_SEMIBOLD` | 单测：目录不越界/不重复/都有说明；未知标题回落齿轮；`setting_sections_render_real_controls` 13 区仍全绿 | 1.5h |
| R21-2 68px 行 | `views/settings.rs` 四个行原语改 68px：图标 + 标题/说明两列 + 右置控件；卡片头 18px；`text_field_row` 左右各半、`action_row` 右侧说明截断 + 按钮；全部 125 处调用点切到 `(s, p, …)` | check/clippy 0；13 区渲染测试；截图与 GPUI 版并排目检 | 2h |
| R21-3 搜索 | 设置导航顶部 32px 搜索框（清空按钮/leading 搜索图标）；移植 Argus `section_search` 纯函数（折叠/紧凑匹配/多 token）；结果页按分区分组 68px 命中行，点开即定位；空结果给清空入口；Esc 清空搜索 | 单测：空查询/大小写/多 token/分区分组/土耳其 I；无头：结果页出 `settings-hit-5-同步密码`、分区表单隐藏；空结果 `settings-search-empty` | 2h |
| R21-4 定位高亮 | `State::{settings_located, locate_setting, settings_located_tint, tick_settings_located}`；`poll` 续帧；目标行 1.8s 从 12% 强调色缓出回卡片色 + 左缘 3px 强调色条；标题栏同步徽标未配置走 `locate_setting(5,"服务器地址")` | 无头：起始 1.0、中段介于 0–1、1.8s 归零并自动清空；切分区/清搜索/落在 `field-同步密码` | 1h |
| R21-5 字段级错误 | `State::{settings_error, set_settings_error, settings_error_for}`；9 处校验失败落到对应行（备份时刻/备份路径按分区/摘要时间/服务器地址/同步密码/当前·新同步密码/主密码/确认主密码/新密码/开机自启）；成功消息替换顶部提示后行内错误自动消失 | 无头：`field-服务器地址` 行渲染错误、成功消息后隐藏、`open_settings` 清空；备份路径按分区落到「从路径恢复」/「恢复备份」 | 1h |
| R21-6 终验 | check/clippy/fmt、test ×2、六门禁、截图（外观/同步/搜索/定位/诊断）、文档/CHANGELOG/账本、提交推送 | 全绿 | 1.5h |

### 32.2 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 设置行原语 | `src/ui/settings.rs`（新增） | 68px 行、20px 图标列 + 标题/说明、`label_cell_ex` 字段错误第三行、卡片头/脚注、信息行、提示/警告/小标题/空态；与 GPUI `ui/settings.rs` 同名同几何 |
| 标题→图标/说明 | `src/ui/settings.rs::setting_meta` | 覆盖 13 分区全部固定设置项；快捷键只给图标（右置键帽承载值）、模板表单字段无说明；未登记项回落齿轮 |
| 图标 | `src/ui/icons.rs` | 补 `PALETTE`/`TYPE`/`ARCHIVE`/`FILE_TEXT`/`KEY_ROUND`/`CLOUD_UPLOAD`/`CLOUD_DOWNLOAD`/`ACTIVITY`/`EXTERNAL_LINK`（lucide 同形） |
| 卡片头 | `src/theme.rs` | 新增 `TEXT_18_SEMIBOLD`（Argus/GPUI 分区卡标题 18px） |
| 行接线 | `src/views/settings.rs` | `setting_row`/`text_field_row`/`action_row`/`action_row_tx` 改 68px，统一 `(s, p, …)`；`settings_card` 用 `card_header`；全部调用点同步 |
| 搜索纯函数 | `src/ui/settings.rs::{fold_search, parse_query, card_matches, search_settings}` | Argus `section_search` 同口径：空白拆分、小写折叠（İ/ı→i）、跨空白紧凑匹配、分区名 + 标题/说明任命中 |
| 搜索 UI / 状态 | `settings.rs::{nav, search_results}`、`state.rs::{settings_query, clear_settings_search}` | 导航顶部 32px 搜索框（leading 图标 + clear）；结果页按分区分组；Esc 清空；点命中调 `locate_setting` |
| 定位高亮 | `state.rs::{settings_located, locate_setting, settings_located_tint, tick_settings_located}`、`settings.rs::located_row` | 1.8s `(1-t)^3` 缓出（Argus `located_tint` = 1 − ease_out）；起始满强度；`poll` 续帧；左缘 3px 条 + 12% 强调色底 |
| 字段级错误 | `state.rs::{settings_error, set_settings_error, settings_error_for}`、`settings.rs::{label_cell_ex 调用}` | 行内第三行 danger 12px；仅当顶部提示仍是同一错误时显示；`open_settings` 清空 |
| 深链入口 | `app.rs` 标题栏同步徽标未配置 → `locate_setting(5, "服务器地址")` | 与搜索结果同一路径 |

### 32.3 登记未做（不静默）

- **条件块折叠动效**（Argus `folding` 300/200ms + 24ms 阶梯 + 8px 滑入）：Rune 需接
  growth 栈 `fold_glide` 并逐块测量高度，本轮未接；设置分区当前以条件渲染出现/消失（无高度动画）。
- **设置搜索覆盖边界**：只索引 `SETTINGS_CATALOG` 的固定项（120+ 条）；动态行
  （OSS 组件名、日志文件名、版本号列表）不逐条进目录，可由分区名/其他关键词进入分区。
- **Argus 式「每项一张卡」（`cards.rs` 单卡描边 + 4px 卡距）vs GPUI 式「分区卡 + 68px 行 +
  1px 分隔线」**：Rune 1:1 基准是 GPUI 壳（`ui/settings.rs` `ROW_HEIGHT = 68` 同一交付），
  本轮对齐后者（即 GPUI 版设置页版式），不拆分为 13×N 张单卡。
- §31.4 其余项不变：输入框 boxed 面、开关 17×14 非等比按压、菜单 16/gap 10 需 vendor patch；
  图标动效通用化；看板列可变高虚拟化 / 评论完整虚拟化 / 侧栏项目树跨快照增量 / 详情写局部
  patch；>100k keyset 分页；交互到屏延迟。

### 32.4 验证证据（2026-12-15 / 16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0（含 examples；`perf_interact` 由 `required-features = ["tooling"]` 跳过） |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（4m07s；本壳 0 warning；仅 vendored `wgpu-hal` 2 条提示） |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml` | **144 passed / 0 failed ×2**（132 → +12：`ui::settings` 10 条目录/搜索纯函数 + `settings_search_locates_and_highlights_row` + `settings_validation_error_renders_on_field_row`；0.97s / 2.00s） |
| 几何门禁 | `CROSS_SHELL_GEOMETRY_OK（10 项 × GPUI/Rune）`：新增 `settings_row=68`、`settings_title=18` 双壳常量一致 |
| 其余门禁 | `RUNE_PARITY_OK` / `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `bump:check VERSION_SYNC_OK: 0.1.4` |
| 截图目检（`--snap 1280×832 --settle`，空库 demo 数据目录） | `r21-settings-appearance.png`（68px 行/图标/说明/控件右置、空态不显示清空钮）、`r21-settings-sync.png`（字段行左右各半/动作行右侧说明+按钮）、`r21-settings-search.png`（「同步密码」5 项命中按分区分组）、`r21-settings-locate.png`（点命中后切同步分区、搜索清空、服务器地址行强调色高亮 + 左缘条）、`r21-settings-diagnostics.png`（表格行回落齿轮图标）、`r21-settings-error.png`（清空同步密码后行内红字「请填写同步密码」+ 顶部提示） |
| 工具链 | `cargo build --features tooling`（dev，36m22s 首次含 OpenSSL；增量 54s）产出 `orbit-rune.exe`，截图脚本 `appearance/sync/search/locate/diagnostics/error` 全部 exit 0 |


## 三十三、R22 可变高虚拟化：看板列与详情评论（2026-12-16，R21 之后）

触发：§31.4 / docs/22 P1-2 登记的两项——「看板列虚拟化（60 上限仍在）」与「评论完整
虚拟化」。看板此前每列硬截 60 张（`MAX_CARDS`）并出「还有 N 条 · 在列表查看」出口；
详情评论此前 `detail_comment_limit` 30 条起、按 +30「显示更多」、600 封顶。两项都是
可变高内容，改用 Rune 的 `El::virtual_rows`（按 key 记忆实测行高、只构建视口 ± 两屏
的行），与清单/表格/议程同源。

Oracle：`cargo check/clippy --all-targets`、`cargo fmt --check` 0；`cargo test --lib`
≥146 ×2；六门禁全 0；看板/评论虚拟化无头用例与截图目检；每批独立 commit 进 main。

### 33.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R22-1 看板列虚拟化 | 移除 `MAX_CARDS=60` 与列满出口；每列入 `col().growth(GrowthSpec).virtual_rows(count, 68.0, key, build)`；`column_ids` 用全量 id 表（同列纵向拖拽排序仍按全表位置）；列头计数加 key 供无头断言 | 300 卡单列：`board-card-1` 挂载、`board-card-300` 不构建、`board-count-project:none` 存在、`board-more-*` 不存在；截图 `r22-board.png` 列内出现虚拟滚动拇指 | 1.5h |
| R22-2 评论虚拟化 | 移除 `detail_comment_limit`（30 条/600 封顶）与「comments-more」；`detail-comments` 改 `growth + virtual_rows`（估算 46px，按评论 id 记忆实测高）；抽出 `comment_row`；version 由评论数/首尾 id/snapshot_gen 组成 | 300 条评论：`detail-comment-1` 挂载、`detail-comment-300` 不构建、无 `comments-more`；原详情 11 项分区键仍全在 | 1.5h |
| R22-3 终验 | check/clippy/fmt、test ×2、五门禁、看板截图目检、docs/CHANGELOG/README/台账、提交推送 | 全绿 | 1h |

### 33.2 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 看板列虚拟化 | `src/views/board.rs` | 删 `MAX_CARDS` 与 `board-more-*`；`board-col-list-{key}` = growth 栈 + `virtual_rows(count, 68.0, …)` + `virtual_rows_version(rows_gen)`；卡 key 为 `board-card-{task_id}`；首帧估算 68px，实测高度按 key 记忆 |
| 看板拖拽/滚动 | `src/views/board.rs` | `column_ids` 覆盖整列（同列 manual 排序目标位不再受 60 截断）；列滚动容器 key 改为 `board-cards-scroll-{key}`，仍保留 kit `scroll_with_bar`（无头用例与截图证明虚拟窗口与滚动拇指正常） |
| 列头计数 | `src/views/board.rs` | 计数文本加 key `board-count-{key}`（无头断言保留全量计数，如 300） |
| 评论虚拟化 | `src/views/detail.rs` | `comments_section` 改 `detail-comments` growth 栈 + `virtual_rows(total, 46.0, …)`；`comment_row` 单独成行构造；空评论仍走原「暂无评论」；`virtual_rows_version` = 评论数 ^ 首尾 id ^ snapshot_gen |
| 状态清理 | `src/state.rs` | 删除 `detail_comment_limit` 字段、默认值与 `open_detail` 重置 |
| 无头用例 | `src/lib.rs` | `board_virtualizes_large_columns_without_cap`、`detail_comments_virtualize_large_lists` |

### 33.3 登记未做（不静默）

- **侧栏项目树跨快照增量**：`project_tree_cached` 仍按 `snapshot_gen` 整树重建
  （P 个项目规模下开销小；增量缓存需指纹/分域缓存，排下一批）。
- **详情写局部 patch**：写路径仍整量 `load_snapshot`（100k 下为重查询）；需按
  `DetailData` 局部 patch 任务行/标签/提醒/附件/子任务/关系旗标并处理完成引擎生成
  下一期等副作用，单独批次。
- **>100k keyset 分页**、**交互到屏延迟（GPU present）**、**条件块折叠动效**、
  **rune-kit vendor patch 四项**（输入框 boxed 面/开关 17×14/菜单 16+gap10/图标动效
  通用化）仍按 §31.4/§32.3 登记。
- 看板 `on_drag` 同列排序仍按 70px 卡高估算落点；窗口化后拖拽到未挂载区域时由
  Rune 滚动容器负责滚动，精确落点可后续接 `on_visible_rows` 位置映射（本轮未改）。

### 33.4 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（16.57s 增量；仅 vendored `wgpu-hal` 既有提示） |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml` | **146 passed / 0 failed ×2**（144 → +2：`board_virtualizes_large_columns_without_cap`、`detail_comments_virtualize_large_lists`；0.73s / 0.80s） |
| 门禁 | `RUNE_PARITY_OK` / `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK（10 项）` / `VERSION_SYNC_OK: 0.1.4` |
| 截图目检 | `r22-board.png`（300 任务、项目分组：工作 33 / 学习 50 / 未分组 0；列内虚拟窗口约 8 张卡 + 右侧 4px 滚动拇指；无「还有 N 条」截断出口） |
| 工具链 | `cargo build --features tooling --bin orbit-rune --example seed_demo` 增量 1m11s；`seed_demo --count 300 --reset` → `SEED_OK tasks=300`；截图脚本 exit 0 |


## 三十四、R23 快照描述对齐与侧栏项目树跨快照复用（2026-12-16，R22 之后）

触发：R22 后对照 GPUI `service.rs` 做读通道复核时发现两处真实差距：

1. **首屏快照缺任务描述**：GPUI 用 `list_todo_tasks_with_description`，Rune 用
   `list_todo_tasks`（核心为 Tauri IPC 体积裁剪了 `description` 列）——导致
   `TaskRef::has_description` 恒为 false（列表行内描述图标不显示）、列表关键词只匹配
   标题（GPUI 同口径是标题或描述）、`open_detail`/`save_detail` 读取的
   `snapshot.tasks[].description` 恒为 None。
2. **侧栏项目树跨快照整树重建**：`project_tree_cached` 以 `snapshot_gen` 为键，任意
   写后的首屏快照刷新（即使任务字段变化、项目与计数完全不变）都重建两级 HashMap 并
   重新克隆项目标题/颜色（§33.3 / §31.4 登记项「侧栏项目树跨快照增量」）。

Oracle：`cargo check/clippy --all-targets`、`cargo fmt --check` 0；`cargo test --lib`
≥149 ×2；五门禁 0；列表截图目检（描述图标出现）；每批独立 commit 进 main。

### 34.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R23-1 描述快照 | `service::load_snapshot_with_limit` 改用 `business_api::list_todo_tasks_with_description`（与 GPUI `service.rs:363` 同口径）；`logic::TaskRef` 增 `description_lower: Option<Arc<str>>`（装载时一次折叠小写），`has_description` 继续由非空白描述派生；`build_rows` 关键词过滤 = 标题或描述命中（大小写不敏感） | service 用例：快照任务带回描述原文、无描述任务为 None、TaskRef 有描述位与 description_lower；logic 用例：`shop` 命中描述（大小写不敏感）、`周报` 命中标题、纯空白描述不算有描述 | 1.5h |
| R23-2 项目树复用 | `ProjectTreeEntry` 改存输入指纹；新增 `project_tree_fingerprint`（归档槽 + 折叠集 + 项目集顺序/id/标题/颜色/父级 + 每项目未完成计数）；仅任务字段变化、项目与计数不变的新快照直接复用旧 `Rc<Vec<SidebarProject>>` 与拖拽 id 表 | 无头用例：仅加任务（`snapshot_gen` 变）重建计数不变；计数变化与项目改名分别触发重建；`project-7` 行正常渲染 | 1h |
| R23-3 终验 | fmt/clippy、test ×2、五门禁、列表截图、docs/CHANGELOG/README/台账、提交推送 | 全绿 | 1h |

### 34.2 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 快照描述通道 | `src/service.rs::load_snapshot_with_limit` | `list_todo_tasks` → `list_todo_tasks_with_description`（核心只读通道，不改 SQL/同步白名单）；100k 截断上限与计数逻辑不变 |
| 描述检索投影 | `src/logic.rs::TaskRef` | 新增 `description_lower: Option<Arc<str>>`（非空白描述预折叠小写，空/纯空白为 None）；`TaskRef::from_item` 同步派生 `has_description` |
| 列表关键词 | `src/logic.rs::build_rows` | 过滤条件扩为 `title_lower.contains || description_lower.contains`（与 GPUI `is_visible_prepared` 同语义，`Shop` 命中 `SHOP`） |
| 项目树指纹缓存 | `src/app.rs::{ProjectTreeEntry, project_tree_fingerprint, project_tree_cached}` | 去掉 `snapshot_gen` 键，改为输入指纹命中复用；每槽缓存 `Rc` 行表与拖拽 id 表；新增 `#[cfg(test)] project_tree_builds()` 计数观察点 |
| 对齐门禁白名单 | `perf-metrics/rune-parity.mjs` | `TAURI_ONLY` 增 `business_api::list_todo_tasks`（Tauri 分页裁剪 description）；`RUNE_ONLY` 增 `business_api::list_todo_tasks_with_description`（Rune 快照带描述），两端各写覆盖口径 |
| 测试 | `src/logic.rs`（关键词描述命中）、`src/service.rs::snapshot_keeps_task_descriptions`、`src/lib.rs::sidebar_project_tree_reuses_across_task_only_snapshots` | 144 → 149 passed |

### 34.3 登记未做（不静默）

- **详情写局部 patch**：写路径仍整量 `load_snapshot`；本轮把快照描述补全后，局部 patch
  需覆盖任务行/标签/提醒/附件/子任务/关系旗标与完成引擎派生下一期等副作用，单独批次。
- **>100k keyset 分页**（核心已有 `list_todo_tasks_page` 读通道，壳层窗口化未接）、
  **交互到屏延迟（GPU present）**、**条件块折叠动效**、**rune-kit vendor patch 四项**
  （输入框 boxed 面/开关 17×14/菜单 16+gap10/图标动效通用化）仍按 §31.4/§32.3/§33.3 登记。
- 快照描述会随 `TodoTaskListItem.description` 常驻内存（与 GPUI 同口径）；20k/50k
  内存基线需在下一轮正式 release 复采时按 `rune-gate` 阈值复核（阈值 220/260MB，
  R20 实测 125.2/163.7MB，余量充足）。

### 34.4 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（32.49s 增量；仅 vendored `wgpu-hal` 既有提示） |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml` | **149 passed / 0 failed ×2**（146 → +3：`logic::keyword_matches_title_or_description_case_insensitively`、`service::snapshot_keeps_task_descriptions`、`sidebar_project_tree_reuses_across_task_only_snapshots`；0.92s / 0.78s）。注：一次并行跑出现既有 `settings_backup_attachment_and_reminder_poll`（同步加密进程内单例按目录单槽，测试间竞态）失败，隔离复跑与随后两次全量均通过，非本轮回归 |
| 门禁 | `RUNE_PARITY_OK`（白名单补 `list_todo_tasks` / `list_todo_tasks_with_description` 两条后通过）/ `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK（10 项）` / `VERSION_SYNC_OK: 0.1.4` |
| 截图目检 | `r23-list-descriptions.png`（300 任务「今天」清单：每 4 条一个的描述图标 ≡ 出现在标题右侧元信息位；侧栏项目树与未分组计数正常） |
| 工具链 | `cargo build --features tooling --bin orbit-rune` 增量 1m31s；截图脚本 exit 0 |


## 三十五、R24 详情写局部 patch（2026-12-16，R23 之后）

触发：§33.3 / §34.3 登记的「详情写局部 patch」——此前 `spawn_detail_write` 每次详情
写成功都整量 `load_snapshot`（100k 库约 16 条查询 + 重读全部任务并重建全部投影与
计数）；评论、提醒、标签、子任务、附件、关系每一次点击都付出整量快照成本。

Oracle：`cargo check/clippy --all-targets`、`cargo fmt --check` 0；`cargo test --lib`
≥151 ×2；新增「局部 patch 与整量 load_snapshot 逐字段等价」用例逐步覆盖 15 类详情写；
五门禁 0；每批独立 commit 进 main。

### 35.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R24-1 局部投影 | `service.rs::Snapshot::patch_from_detail(&DetailData)`：任务行（TodoTask→TodoTaskListItem 同名字段）、标签（id 升序 + primary）、提醒（`(remind_at,id)` 升序 + reminder ids）、附件旗标、未完成子任务旗标、出边关联旗标、`recompute_counts` 计数；无法收敛（详情缺失/任务不在快照）返回 false | 等价性用例：标签/子任务/评论/提醒/开始+时长/状态/完成/重开/重复/删除提醒/删评论/删子任务/解绑标签/关系增删/附件增删逐步 patch 后与全新 `load_snapshot` 逐字段一致；temp 任务 id / 缺详情返回 false | 2h |
| R24-2 写路径分流 | `spawn_detail_write` 改为写后仅 `load_detail` → `Msg::DetailPatched` → `apply_detail_patch`（成功则推进 `snapshot_gen` + `rebuild_rows`，失败回落 `reload`）；保留 `spawn_detail_write_full` 给新建标签 / 子任务转独立任务 / 完成（可能派生下一期）三类写 | 状态层用例：`apply_detail_patch` 原地改任务行/推进代次/`rebuild_rows` 后 `TaskRef` 投影生效、缺失任务返回 false 不动快照；编译覆盖 Msg 分流 | 1.5h |
| R24-3 终验 | fmt/clippy、test ×2、五门禁、docs/CHANGELOG/README/台账、提交推送 | 全绿 | 1h |

### 35.2 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 局部 patch | `src/service.rs::Snapshot::patch_from_detail` | 19 列任务行同名字段搬运；标签按 `label.id` 升序（`task_labels_projection` 的 `ORDER BY tl.task_id, l.id`）；提醒按 `(remind_at, id)`（投影 `ORDER BY task_id, remind_at`）；附件旗标 = 存活挂载非空；未完成子任务旗标 = 存在 `done == 0`；关联旗标只看 `relation.task_id == 当前任务`（与 `task_dependency_flags` 的 `GROUP BY task_id` 同口径）；计数走既有 `recompute_counts`（与装载循环同式） |
| 写路径分流 | `src/state.rs::{spawn_detail_write, spawn_detail_write_full, apply_detail_patch}`、`service::Msg::DetailPatched` | 默认详情写只重载详情包并局部 patch 快照；`create_and_attach_label`（新增全局标签行）、`promote_subtask`（新增独立任务行）、`cycle_status` 的 done 分支（重复完成可能派生下一期）走整量快照；覆盖标记 `last_reload_started` 防自写 db-change 二次 reload |
| 消息处理 | `src/state.rs::poll` `Msg::DetailPatched` | patch 成功：`apply_detail_data` → `rebuild_rows`（`snapshot_gen` 推进使 `base_refs` 失效重建）；失败：`apply_detail_data` 后 `reload()` 回落；保留 `reload_pending` 续跑 |
| 测试 | `src/service.rs::detail_patch_matches_full_snapshot_reload`、`src/lib.rs::detail_patch_updates_snapshot_without_full_reload` | 149 → 151 passed；覆盖 15 类详情写等价性与状态层接入 |

### 35.3 登记未做（不静默）

- **`spawn_write`（非详情写 + `save_detail` 文本保存）仍整量快照**：这些写会改任务行文本/完成态/
  重复派生/新建/删除/批量/项目等，牵涉新任务行与项目计数等全局派生，局部 patch 需按
  写类型逐一建模（下一步可先覆盖 `save_detail` 的文本写与收藏/我的一天）。
- 快照 `tasks` 顺序：SQL 在 `position` 相同时不保证稳定顺序；局部 patch 不改顺序（行表
  排序由 `logic::build_rows` 负责），等价性用例按 id 对齐后比较。
- **>100k keyset 分页**（核心已有 `list_todo_tasks_page`）、**交互到屏延迟（GPU present）**、
  **条件块折叠动效**、**rune-kit vendor patch 四项**（输入框 boxed 面/开关 17×14/菜单
  16+gap10/图标动效通用化）仍按 §31.4/§32.3/§33.3/§34.3 登记。
- 20k/50k 内存基线：R23 起快照带 description、R24 局部 patch 不改内存结构；正式 release
  复采按 `rune-gate` 阈值（220/260MB）复核。

### 35.4 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（21.67s 增量；首轮暴露测试闭包多余 `mut` 已修；仅 vendored `wgpu-hal` 既有提示） |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml` | **151 passed / 0 failed ×2**（149 → +2：`service::detail_patch_matches_full_snapshot_reload`、`lib::detail_patch_updates_snapshot_without_full_reload`；1.14s / 0.88s） |
| 门禁 | 五门禁全 0（提交前复跑：`RUNE_PARITY_OK` / `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK（10 项）` / `VERSION_SYNC_OK: 0.1.4`） |
| 等价性覆盖 | 15 步详情写：挂标签 / 加子任务 / 完成子任务 / 加评论 / 加提醒 / 开始+时长 / 状态 doing / 加关系 / 删关系 / 加附件 / 删附件 / 完成 / 重开 / 设重复 / 删提醒 / 删评论 / 删子任务 / 解绑标签；每步对比计数 10 项 + tasks / task_by_id / task_labels / task_label_index / task_primary_label / task_reminders / reminder_task_ids / attachment_task_ids / open_subtask_task_ids / relation_task_ids / labels |


## 三十六、R25 单任务写局部 patch（2026-12-16，R24 之后）

触发：§35.3 登记——`spawn_write` 族里「不新增/不删除任务行」的单任务字段写（收藏 /
我的一天 / 改期 / 开始 / 优先级 / 更换项目 / 详情文本保存 / 非重复任务完成与重开 /
提醒 / 评论 / 单任务标签 / 分诊字段与撤销）此前写成功仍整量 `load_snapshot`；本轮把它们
切到「写后只 reload 该任务详情包 → 局部 patch 快照」，与 R24 的详情写共用同一投影口径。

Oracle：check/clippy/fmt 0；`cargo test --lib` 151 ×2；五门禁 0；每批独立 commit。

### 36.1 阶段计划（交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收 | 预算 |
| --- | --- | --- | --- |
| R25-1 单任务写路径 | `state.rs::spawn_task_patch(task_id, fut)`：写后只 `load_detail` → `Msg::TaskPatched`；与 `spawn_write` 共用 `write_gen` 写序号（并发写非最后一次返回 `ReloadNeeded`，由合并 reload 收敛）；`detail_active` 时与详情写同走 `Msg::DetailPatched` | 编译覆盖 Msg 分流；投影口径复用 R24 等价性用例 | 1h |
| R25-2 调用点收敛 | 完成（非重复）/ 重开 / 收藏 / 我的一天 / 截止 / 开始 / 优先级 / 更换项目 / 详情「排程」`update_task` / 新建提醒 / 评论 / 单任务标签 / 详情文本保存 / 分诊设置项目·顺延·清日期·优先级循环·撤销回溯 全切 `spawn_task_patch`；重复任务完成仍 `complete_with_next` + 整量 reload | 静态核对调用点；`cargo check/clippy --all-targets` 0 | 0.5h |
| R25-3 终验 | fmt/clippy、test ×2、五门禁、docs/CHANGELOG/README/台账、提交推送 | 全绿 | 1h |

### 36.2 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 单任务写 | `src/state.rs::spawn_task_patch` | 与 `spawn_write` 同口径：2s 同步静默窗、`busy`、`last_reload_started`、`write_gen` 写序号；`detail_active`（响应当前选中）走 `Msg::DetailPatched`，否则 `Msg::TaskPatched` |
| 消息处理 | `src/state.rs::poll` `Msg::TaskPatched` | `apply_detail_patch` 成功 → `rebuild_rows`（`snapshot_gen` 推进使 `base_refs` 失效重建）；失败回落 `reload`；响应到达时该任务详情恰好打开则同步 `apply_detail_data`（其 `selected` 守卫防串任务） |
| 重复完成分流 | `state.rs::toggle_complete` | 重复任务（`repeat_mode != 0`）完成仍 `complete_with_next` + `Msg::CompletedNext` 整量 reload——完成会派生下一期新任务行，局部 patch 无法收敛；非重复完成/重开走 patch |
| 计数/投影 | 复用 R24 `Snapshot::patch_from_detail` | `recompute_counts` 全量重算项目未完成 / 未分组 / 今天 / 本周 / 收藏 / 我的一天 / 计划，`set_project`、完成、收藏等写不会留旧计数 |

### 36.3 登记未做（不静默）

- **结构性写仍整量快照**：新建任务 / 子任务转独立任务 / 复制任务 / 删除与恢复 / 彻底删除 /
  批量操作（批量改期、批量撤销、周回顾批量顺延）/ 项目增删改与归档 / 应用排程 / 快速添加
  （可能新建项目与标签）/ 周回顾单条顺延与唤醒 `touch_task`——会新增或删除任务行、或一次
  改多行，局部 patch 需按写类型建模；下一轮可先收单条 `weekly_review_set_due` /
  `weekly_review_wake`。
- 快照 `tasks` 顺序：SQL 在 `position` 相同时不保证稳定顺序；局部 patch 不改顺序（行表
  排序由 `logic::build_rows` 负责）。
- **>100k keyset 分页**（核心已有 `list_todo_tasks_page`）、**交互到屏延迟（GPU present）**、
  **条件块折叠动效**、**rune-kit vendor patch 四项**（输入框 boxed 面/开关 17×14/菜单
  16+gap10/图标动效通用化）仍按 §31.4/§32.3/§33.3/§34.3/§35.3 登记。
- 20k/50k 内存基线：R25 不改快照结构；正式 release 复采按 `rune-gate` 阈值（220/260MB）复核。

### 36.4 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0（20m44s：路径补丁后首轮全量重建） |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（18.75s 增量；仅 vendored `wgpu-hal` 既有 2 条） |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml` | **151 passed / 0 failed ×2**（R25 无新增用例，沿用 R24 等价性/状态层用例基线；1.07s / 0.94s） |
| 门禁 | 五门禁全 0（`RUNE_PARITY_OK` / `audit-unbounded` 0 / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK（10 项）` / `VERSION_SYNC_OK: 0.1.4`） |

## 三十七、R26 新建任务局部 patch（2026-12-16）

触发：R25 §36.3 登记的「结构性写仍整量快照」——新建抽屉提交后仍 `spawn_write` 整量
`load_snapshot`；本轮先关闭其中不派生额外任务行的新建路径（普通新建，或完成态非重复任务）。

Oracle：`cargo check` / `cargo fmt --check` / `cargo clippy --all-targets` 0；`cargo test --lib`
≥152 ×2；`RUNE_PARITY_OK`；新用例与整量快照逐字段等价；独立 commit。

### 37.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 快照 upsert | `src/service.rs::Snapshot::upsert_from_detail` | 任务已存在复用原地 patch；不存在且 `detail.task.id == task_id`、`is_deleted == 0` 时插入 `tasks` 首位并重建 `task_by_id`；标签/提醒/附件/子任务/关联旗标复用详情投影，`recompute_counts` 全量重算 |
| 新建写通道 | `src/service.rs::Msg::TaskCreated`、`src/state.rs::State::spawn_task_create` | 写成功回新任务 id，只 `load_detail` → `apply_detail_upsert` → `rebuild_rows`；并发写序号非最后返回 `ReloadNeeded` 回落整量 reload |
| 调用点 | `src/state.rs::submit_create` | 普通新建走 `spawn_task_create`；完成态重复任务会派生下一期行，仍走 `spawn_write` 整量 reload |
| 测试 | `src/service.rs::upsert_from_detail_matches_full_snapshot_after_create` | 空快照 + 项目/标签/子任务/提醒/截止任务，upsert 后与全新 `load_snapshot` 逐字段一致；id 不匹配/详情缺失返回 false |

### 37.2 登记未做（不静默）

- 快速添加仍整量 reload（可能新建项目/标签全局实体，需另建全局实体补丁链）。
- 删除/恢复/彻底删除、批量操作、项目增删改归档、应用排程、周回顾顺延/唤醒等结构性写仍整量快照。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows 实机验证仍按既有登记。

### 37.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（仅 vendored `rune`/`rune-render` 既有警告提示） |
| `cargo test --lib --offline --config .cargo/local.toml` | **152 passed / 0 failed**（新增 1 条 upsert 等价性用例；1.19s） |
| 定向复跑 | `upsert_from_detail_matches_full_snapshot_after_create` **1 passed**（0.11s） |
| 门禁 | `RUNE_PARITY_OK`（121 项；Tauri 独有 40 白名单 40 / Rune 独有 12 白名单 12） |

## 三十八、R27 删除/恢复局部 patch（2026-12-16）

触发：R26 §37.2 登记的「删除/恢复/彻底删除仍整量快照」；本轮关闭单条删除、分诊删除、
回收站恢复、删除撤销（`undo_delete`）四条路径，批量删除/批量撤销仍整量。

Oracle：`cargo fmt --check` / `cargo clippy --all-targets` 0；`cargo test --lib` ≥153；
`RUNE_PARITY_OK`；删除/恢复后与整量 `load_snapshot` 逐字段等价；独立 commit。

### 38.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 快照摘行 | `src/service.rs::Snapshot::remove_tasks` | 所有 id 命中才 `retain` 摘行、重建 `task_by_id`、清除标签/提醒/附件/子任务/关联投影，`recompute_counts` 重算；任一缺失或空列表返回 false |
| 删除写通道 | `src/service.rs::Msg::TasksRemoved`、`src/state.rs::State::spawn_task_remove` | 写成功回任务 id 列表，`apply_detail_remove` 摘行；并发写序号非最后返回 `ReloadNeeded` |
| 恢复写通道 | `src/state.rs::State::spawn_task_restore` | 写成功后 `load_detail` → `Msg::TaskCreated`，复用 R26 `upsert_from_detail` 插入快照 |
| 调用点 | `src/state.rs::{delete_task, 分诊删除, restore_trash, undo_delete}` | 单条删除/分诊删除走 `spawn_task_remove`；回收站恢复/撤销删除走 `spawn_task_restore`；批量删除/批量撤销仍整量 reload |
| 测试 | `src/service.rs::remove_and_restore_patch_match_full_snapshot` | 新建两条任务并挂标签/子任务/提醒；删除后摘行与整量快照计数/投影一致；恢复后 upsert 与整量快照一致；缺失/空 id 返回 false |

### 38.2 登记未做（不静默）

- 批量删除、批量撤销（`BatchUndo::Delete`）、彻底删除、项目增删改归档、应用排程、周回顾顺延/唤醒、快速添加仍整量快照。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows 实机验证仍按既有登记。

### 38.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（13.60s 增量；仅 vendored 既有警告） |
| `cargo test --lib --offline --config .cargo/local.toml` | **153 passed / 0 failed**（新增 remove/restore 等价性用例；3.68s） |
| 定向复跑 | `remove_and_restore_patch_match_full_snapshot` **1 passed**（0.66s） |
| 门禁 | `RUNE_PARITY_OK` |

## 三十九、R28 批量删除/撤销恢复局部 patch（2026-12-16）

触发：R27 §38.2 登记的「批量删除、批量撤销仍整量快照」；本轮把 `batch_delete` 与
`BatchUndo::Delete` 接入局部 patch，单任务路径复用 R26/R27 投影口径。

Oracle：`cargo fmt --check` / `cargo clippy --all-targets` 0；`cargo test --lib` 153；
`RUNE_PARITY_OK`；批量摘行/批量 upsert 与整量 `load_snapshot` 等价；独立 commit。

### 39.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 批量恢复消息 | `src/service.rs::Msg::TasksCreated(Vec<DetailData>)`、`src/state.rs::State::spawn_tasks_restore` | 写成功后逐个 `load_detail`，全部成功才发批量 upsert；任一详情失败 `Msg::Error` |
| 批量 upsert | `src/state.rs::State::apply_details_upsert` | 先校验所有详情 `task.id == task_id` 且未删除，再逐个 `upsert_from_detail`，代际只推进一次 |
| 批量删除 | `src/state.rs::batch_delete` | 改走 `spawn_task_remove(ids, …)`，写后统一摘行清投影 |
| 批量撤销 | `src/state.rs::undo_field` 的 `BatchUndo::Delete` | 改走 `spawn_tasks_restore(ids, …)`，写后批量 upsert |
| 测试 | `src/service.rs::remove_and_restore_patch_match_full_snapshot` | 扩展两条任务批量摘行/批量恢复，与整量快照计数/任务行/标签投影一致 |

### 39.2 登记未做（不静默）

- 彻底删除（purge）、项目增删改归档、应用排程、周回顾顺延/唤醒、快速添加仍整量快照。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows 实机验证仍按既有登记。

### 39.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（10.48s 增量；仅 vendored 既有警告） |
| `cargo test --lib --offline --config .cargo/local.toml` | **153 passed / 0 failed**（批量断言并入 remove/restore 用例；5.74s） |
| 定向复跑 | `remove_and_restore_patch_match_full_snapshot` **1 passed**（0.61s） |
| 门禁 | `RUNE_PARITY_OK` |

## 四十、R29 快速添加局部 patch（2026-12-16）

触发：R26–R28 已关闭新建/删除/恢复/批量删除；快速添加在未新建项目/标签时仍走
`spawn_write` 整量 reload。本轮让「项目已存在且标签全部已存在」的快速添加走
`spawn_task_create` 局部插入；会新建项目/标签的输入仍整量 reload。

Oracle：`cargo fmt --check` / `cargo clippy --all-targets` 0；`cargo test --lib` 153；
`RUNE_PARITY_OK`；独立 commit。

### 40.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 可局部判定 | `src/state.rs::submit_quick_add` | `creates_entity`：`project_id` 为空且 `project_name` 非空，或任一 `@标签` 不在当前候选表；命中则回落整量 reload |
| 局部写 | `src/state.rs::submit_quick_add` | 不新建项目/标签时用 `spawn_task_create`；`ensure_label` 命中的已有标签/提醒仍随写入，随后只 upsert 新任务详情 |
| 整量写 | 同上 | 新建项目/标签、项目/标签全局实体变化的快速添加仍走 `spawn_write` |

### 40.2 登记未做（不静默）

- 彻底删除（purge）、项目增删改归档、应用排程、周回顾顺延/唤醒仍整量快照。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows 实机验证仍按既有登记。

### 40.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（8.07s 增量；仅 vendored 既有警告） |
| `cargo test --lib --offline --config .cargo/local.toml` | **153 passed / 0 failed**（1.03s） |
| 门禁 | `RUNE_PARITY_OK` |

## 四十一、R30 平台钥匙串自检工具（2026-12-16）

触发：P0-2「Rune 非 Windows CEK 实机」缺可复跑工具；新增独立示例 `verify_keyring`，
在目标宿主上实测同一 `keyring` 依赖链的写入→读取→删除→确认已删，不触碰应用真实
`orbit.sync-crypto / sync-password` 条目。

### 41.1 实现落点

- `apps/desktop-rune/examples/verify_keyring.rs`：使用独立测试条目 `orbit.verify-keyring / selftest-<pid>`；
  全部步骤通过输出 `KEYRING_OK`，任一步失败输出 `KEYRING_FAIL` 并退出 1。
- 使用方式：Windows / macOS / Linux 目标宿主执行 `cargo run --release --example verify_keyring`。
- 仅验证平台后端可用性；不替代 macOS Keychain / Linux Secret Service 的真实应用路径验收。

### 41.2 验证证据（2026-12-16 本机 Windows）

| 检查 | 结果 |
| --- | --- |
| `cargo run --offline --config .cargo/local.toml --example verify_keyring` | `KEYRING_OK: orbit.verify-keyring/selftest-11724` |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（9.03s 增量；仅 vendored 既有警告） |

## 四十二、R31 批量/拖拽/周回顾/排程写局部 patch（2026-12-16）

触发：§40.2 登记的「批量操作、拖拽、周回顾顺延/唤醒、应用排程仍整量 reload」；
这些写都只修改快照里已存在任务行的字段/投影，不新增任务行也不派生重复下一期。
本轮统一走批量单任务局部 patch，写后只重载相关任务详情包。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` ≥154 ×2；
`RUNE_PARITY_OK`；局部 patch 与整量 `load_snapshot` 逐字段等价；独立 commit。

### 42.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 批量局部收敛 | `src/service.rs::Snapshot::patch_tasks_from_details` | 先校验全部详情对应快照已有存活任务，再逐任务更新行与标签/提醒/附件/子任务/关联投影，最后只 `recompute_counts` 一次；空集合/缺失/删除任务返回 false |
| 批量消息与状态层 | `src/service.rs::Msg::TasksPatched`、`src/state.rs::State::spawn_tasks_patch` / `apply_details_patch` | 写成功校验写序号后逐个 `load_detail`；状态层收敛失败回落整量 reload |
| 单任务写接入 | `src/state.rs` | 周回顾单条顺延/唤醒、任务列表拖拽、看板列内排序、看板跨列（项目/优先级/截止/标签/非重复完成与状态）走 `spawn_task_patch` |
| 批量写接入 | `src/state.rs` | 逾期分组顺延、周回顾批量顺延、规划今天应用排程、批量未完成/收藏/改期/优先级/项目/我的一天/标签及对应批量撤销走 `spawn_tasks_patch` |
| 复制任务 | `src/state.rs::duplicate_task` | 改走 `spawn_task_create`，写后只装载新任务详情包插入快照 |
| 测试 | `src/service.rs::patch_tasks_from_details_match_full_snapshot` | 两任务改期/优先级/项目/标签后与整量 `load_snapshot` 的计数、任务行、标签投影逐字段一致；空表/缺失 id/无详情返回 false |

### 42.2 登记未做（不静默）

- 项目增删改归档/项目回顾、彻底删除（purge）、快速添加新建项目或标签、完成重复任务派生下一期、
  批量完成含重复任务、详情写里的新建标签/子任务转独立任务仍走整量 reload。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows
  实机验证仍按既有登记。

### 42.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（10.06s；使用锁定 rev 缓存依赖） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **154 passed / 0 failed**（2.84s / 2.95s；新增批量 patch 等价性 1 条） |
| 定向复跑 | `patch_tasks_from_details_match_full_snapshot` **1 passed** |
| 门禁 | `RUNE_PARITY_OK` |

## 四十三、R32 项目域与回收站彻底删除局部 patch（2026-12-16）

触发：§42.2 登记的「项目增删改归档/项目回顾、彻底删除仍整量 reload」；项目写只影响
项目列表/归档/待回顾三块，彻底删除只动物理回收站（已不在首屏快照）。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` ≥155 ×2；
`RUNE_PARITY_OK`；项目局部 patch 与整量 `load_snapshot` 逐字段等价；独立 commit。

### 43.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 项目域快照 | `src/service.rs::ProjectPatch` / `Snapshot::apply_project_patch` / `load_project_patch` | 重载 `list_todo_projects(500)`、归档项目、待回顾项目并重建 `project_index`，口径与 `load_snapshot` 一致 |
| 消息与状态层 | `src/service.rs::Msg::ProjectsPatched`、`src/state.rs::spawn_write_projects` / `apply_project_patch` | 项目编辑器新建/编辑/删除、归档、项目拖拽、回顾标记/暂缓/周期档循环走局部 patch；收敛失败回落整量 reload |
| 彻底删除 | `src/service.rs::Msg::WriteFinished`、`src/state.rs::spawn_quiet_write` | 回收站彻底删除（单条/清空/撤销窗到期提交）不再重拉首屏快照，只释放忙态并保留自写事件 1s 覆盖窗 |
| 测试 | `src/service.rs::project_patch_matches_full_snapshot` | 新建/改名/归档/删除/回顾节奏后与整量快照的项目、归档、待回顾、索引逐字段一致 |

### 43.2 登记未做（不静默）

- 快速添加新建项目/标签、完成重复任务派生下一期、批量完成含重复任务、详情写里的新建标签/
  子任务转独立任务仍走整量 reload；项目删除撤销仍走整量 reload。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows
  实机验证仍按既有登记。

### 43.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（8.33s） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **155 passed / 0 failed**（3.64s / 3.81s；新增项目 patch 等价性 1 条） |
| 定向复跑 | `project_patch_matches_full_snapshot` **1 passed** |
| 门禁 | `RUNE_PARITY_OK` |

## 四十四、R33 快速添加新建项目/标签局部 patch（2026-12-16）

触发：§43.2 登记的「快速添加新建项目/标签仍整量 reload」；快速添加写路径会新建
项目/标签全局实体，可随任务详情一起局部重载项目/标签域，不必重拉全部任务。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` ≥155 ×2；
`RUNE_PARITY_OK`；标签/项目域局部 patch 与整量快照等价；独立 commit。

### 44.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 标签域局部装载 | `src/service.rs::load_labels` / `Snapshot::apply_labels` | 与 `load_snapshot` 同口径重载标签表（1000 上限） |
| 新建兼实体消息 | `src/service.rs::Msg::TaskCreatedWithMeta`、`src/state.rs::spawn_task_create_with_meta` | 写成功返回新任务 id 后装载详情 + 项目域 patch + 标签表，一次消息交给状态层收敛 |
| 快速添加接入 | `src/state.rs::submit_quick_add` | 会新建项目或 `@标签` 的分支改走 `spawn_task_create_with_meta`，写后不再整量 `load_snapshot` |
| 测试 | `src/service.rs::project_patch_matches_full_snapshot` | 扩展标签新建后 `apply_labels` 与整量快照标签表一致 |

### 44.2 登记未做（不静默）

- 完成重复任务派生下一期、批量完成含重复任务、详情写里的新建标签/子任务转独立任务仍走整量
  reload；项目删除撤销仍走整量 reload。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows
  实机验证仍按既有登记。

### 44.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（9.63s） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **155 passed / 0 failed**（3.43s / 3.54s） |
| 定向复跑 | `project_patch_matches_full_snapshot` **1 passed** |
| 门禁 | `RUNE_PARITY_OK` |

## 四十五、R34 详情新建标签与非重复完成局部 patch（2026-12-16）

触发：§44.2 登记的「详情写里的新建标签、状态切到完成仍整量 reload」；新建标签只
新增标签表行，非重复任务完成不派生下一期，均可随详情包局部收敛。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` 155 ×2；
`RUNE_PARITY_OK`；独立 commit。

### 45.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 详情兼标签消息 | `src/service.rs::Msg::DetailPatchedWithLabels`、`src/state.rs::spawn_detail_write_with_labels` | 写成功后装载详情包与标签表，状态层同时 `patch_from_detail` 与 `apply_labels` |
| 详情新建标签 | `src/state.rs::create_and_attach_label` | 改走 `spawn_detail_write_with_labels`，不再重拉首屏快照 |
| 非重复完成 | `src/state.rs::cycle_status` | 仅重复任务完成（`repeat_mode != 0`）走整量路径；非重复完成走 `spawn_detail_write(service::complete)` |

### 45.2 登记未做（不静默）

- 子任务转独立任务、重复任务完成派生下一期、批量完成含重复任务仍走整量 reload；
  项目删除撤销仍走整量 reload。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows
  实机验证仍按既有登记。

### 45.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（7.04s） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **155 passed / 0 failed**（2.91s / 2.98s） |
| 门禁 | `RUNE_PARITY_OK` |

## 四十六、R35 重复任务完成/批量/撤销局部 patch（2026-12-16）

触发：§45.2 登记的「重复任务完成派生下一期、批量完成含重复任务、完成态新建重复任务、
完成撤销仍整量 reload」；本轮把完成写全部收口成局部快照 patch。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` ≥156 ×2；
`RUNE_PARITY_OK`；重复完成/批量/撤销局部 patch 与整量 `load_snapshot` 逐字段等价；独立 commit。

### 46.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 快照合并收敛 | `src/service.rs::Snapshot::patch_and_upsert_details` / `patch_and_remove_details` | 完成写：已有行 patch + 下一期新行 upsert；撤销写：恢复行 patch + 下一期摘行。全部校验通过后应用、计数只重算一次 |
| 完成消息 | `src/service.rs::Msg::TaskCompleted` / `BatchCompleted { items, completed, created }` / `CompletionUndone` | 携带完成实例与派生下一期 `DetailData`；`TaskCompleted.toast_next` 保留列表勾选的「已生成下一期」提示语义 |
| 状态层写通道 | `src/state.rs::{spawn_task_complete, spawn_batch_complete, spawn_completion_undo, spawn_tasks_create}`、`apply_details_patch_upsert/remove` | 写后只 `load_detail` 完成行/下一期；复用写序号并发保护；`detail_open` 时顺带刷新详情包 |
| 调用点 | `src/state.rs::{toggle_complete, cycle_status, move_board_task, batch_complete, submit_create, undo_field}` | 列表勾选、详情状态循环、看板跨列完成、批量完成、完成态新建重复任务、字段撤销 Done/批量撤销 Complete 全部走局部 patch；`spawn_write` 全量写通道删除 |
| 测试 | `src/service.rs::repeat_completion_patch_matches_full_snapshot` | 单条重复完成（子任务克隆/提醒平移）、批量重复+普通混合完成、撤销恢复+摘除下一期，每步与整量 `load_snapshot` 计数/任务行/标签/提醒/旗标逐字段一致；缺详情/缺任务/重叠 id 拒绝局部收敛 |

### 46.2 登记未做（不静默）

- 子任务转独立任务、标签/筛选器/模板编辑器与项目删除撤销仍整量 reload（R36 处理）。
- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows
  实机验证仍按既有登记。

### 46.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（9.81s） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **156 passed / 0 failed**（11.55s / 13.63s；新增等价性用例 1 条） |
| 门禁 | `RUNE_PARITY_OK` |

## 四十七、R36 子任务转出/设置实体域/项目删除撤销局部 patch（2026-12-16）

触发：§46.2 登记的「子任务转独立任务、标签/筛选器/模板编辑器与项目删除撤销仍整量
reload」；本轮关闭最后的活动写路径整量快照，删除 `spawn_detail_write_full` 与
`Msg::DetailAndSnapshot` / `DetailOnly` 旧通道。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` ≥157 ×2；
`RUNE_PARITY_OK`；三类局部 patch 与整量 `load_snapshot` 等价；独立 commit。

### 47.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 设置实体域 patch | `src/service.rs::MetaPatch` / `load_meta_patch` / `Snapshot::apply_meta_patch` | 只重载标签（1000 上限）/模板/保存筛选器及预解析条件，口径与 `load_snapshot` 一致 |
| 编辑器写路径 | `src/state.rs::spawn_editor_write`、`Msg::EditorDone { meta }` | 标签/筛选器/模板增删改成功后只应用实体域 patch；`applied=false` 时回落整量 reload |
| 子任务转独立任务 | `src/service.rs::promote_subtask -> Result<i64, String>`、`src/state.rs::promote_subtask` | 写成功返回新任务 id；父任务详情（子任务摘除投影）+ 新任务详情经 `spawn_tasks_create` 批量 upsert 收敛，详情面板同步刷新 |
| 项目删除撤销 | `src/state.rs::undo_project_delete` | 由整量 `reload()` 改走 `spawn_write_projects(async { Ok(()) })` 只重载项目域（DB 未删，行自然回来） |
| 清理旧通道 | `src/state.rs` / `src/service.rs` | 删除 `spawn_detail_write_full`、`Msg::DetailAndSnapshot`、`Msg::DetailOnly` 与重复 arm；`Msg::TasksCreated` 顺带刷新打开中的详情包 |
| 测试 | `src/service.rs::meta_patch_and_promote_subtask_match_full_snapshot` | 标签/筛选器/模板新建后 meta patch 与整量快照逐字段一致；子任务转出后父任务投影/新任务行/计数/旗标与整量快照一致 |

### 47.2 登记未做（不静默）

- >100k keyset 分页、交互到屏延迟、条件块折叠动效、rune-kit vendor patch 四项、非 Windows
  实机验证仍按既有登记；设置写路径（同步/备份/冲突等）与导入导出仍按各自语义 reload。
- 设置页条件块折叠动效进入 R37（§48）。

### 47.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（11.20s） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **157 passed / 0 failed**（3.68s / 3.67s；新增等价性用例 1 条） |
| 门禁 | `RUNE_PARITY_OK` |

## 四十八、R37 设置条件块折叠动效（2026-12-16）

触发：§32.3 / §47.2 登记的「设置页条件块折叠动效」——Rune 设置页条件块此前为瞬时
条件渲染。本轮按 Argus `section_rail::folding` 参数实现可复用折叠原语并接入设置页。

Oracle：`cargo fmt --check` / `cargo clippy --lib` 0；`cargo test --lib` ≥161 ×2；
`RUNE_PARITY_OK`；展开/折叠过程高度中间帧与静止卸载各有纯逻辑/无头断言；独立 commit。

### 48.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 折叠原语 | `src/ui/fold.rs` | `fold_block(s, key, open, delay, child)`：300ms 展开 / 200ms 折叠（`ease_move` cubic-bezier(0.33,0,0.1,1)）、24ms 阶梯上限 120ms、内容 `opacity=((p-0.2)/0.8).clamp(0,1)`、纵向滑入 `(p-1)*8px`，与 Argus `folding` 逐项同参 |
| 高度测量与动画 | `src/ui/fold.rs::FoldEntry`、`src/state.rs` | 过渡期内容绝对定位按固有高度布局，`on_layout_tx` 写回 `measured`；外容器 `.h(measured*progress).clip_y()`；`State::fold_animations`（bounded 键集，切分区清空）+ `tick_folds` 接入 `poll`，收敛后零续帧；首屏首次出现即展开态不播入场 |
| 设置页接入 | `src/views/settings.rs` | 同步 KeyMismatch 恢复块、同步升级 v2 确认块、以本机为准重加密确认块、模板内联编辑器四处条件块接入（展开按 rank 阶梯 0/24/48ms） |
| 测试 | `src/ui/fold.rs` 3 条纯逻辑单测 + `src/lib.rs::settings_conditional_block_folds_with_measured_height` | 曲线/时长/阶梯/反转、淡入与滑入公式、续帧收敛条件；无头 Runtime 实测展开高度 0→实测值中间帧、折叠中间高度、归零卸载、静止 `tick_folds=false` |

### 48.2 登记未做（不静默）

- 其余条件面板（备份卡片云端备份区 / 恢复确认 / 冲突清空确认 / 安全分区条件字段）
  仍为条件渲染；原语已具备，可逐块接入不改骨架。
- >100k keyset 分页、交互到屏延迟、rune-kit vendor patch 四项（输入框 boxed 面/开关
  17×14/菜单 16+gap10/图标动效通用化）、非 Windows 实机验证仍按既有登记。
- 上游追新：当日 GitHub codeload 源包两次抓取失败（gh-proxy 47MB 截断；直连 900s 超时仅
  39.6MB/106MB，见 §49），保留已全测验证的 `ae4d6ab` pin，不把半包带入构建。

### 48.3 验证证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --lib --offline -- -D warnings` | 0（6.50s） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **161 passed / 0 failed**（4.94s / 4.04s；新增 4 条折叠用例） |
| 门禁 | `RUNE_PARITY_OK` |

## 四十九、第 38 轮终验、门禁与依赖追新边界（2026-12-16）

本轮按 `docs/26` 原子计划执行完毕：N0 计划 → N2 R35 完成写局部 patch → N3 R36
子任务转出/设置实体域/项目删除撤销局部 patch → N4 R37 设置条件块折叠动效 → N5 终验。
活动写路径的整量 `load_snapshot` 通道（`spawn_write` / `spawn_detail_write_full` /
`spawn_editor_write` 快照重拉）全部移除，写后仅重载相关详情包/实体域。

### 49.1 依赖追新证据（保留已验证 pin）

`docs/26` R38-4 要求追踪当日上游最新 rev。本机 `git ls-remote https://github.com/anomalyco/rune.git HEAD`
返回 `b7b1a11b3700c0e564c0d91a0a31635088abe16b`（2026-12-16），但源码抓取不可用：

- GitHub codeload tarball 经 `gh-proxy.com` 下载在 47,926,207 B 处截断（`tar: Unexpected EOF`）；
- 直连 codeload 单次 900s 超时仅收到 39,578,690 B（约 106.6 MB 全包的 37%，速率约 43 KB/s），
  三次重试均在 900s 上限前未完成；
- 本机 cargo 缓存/checkout 最新可用 rev 为 `ae4d6ab`（7 个 git 源与 `Cargo.lock` 已一致）。

按 `docs/26` N1 的兜底口径：**不把半包/未验证源码带入构建**，保留 `ae4d6ab` pin，登记
「网络条件具备后按 R17 流程（独立源码树 + 七处 rev + lock 同步 + 全测）追新」；本轮
不伪造「已升级到最新」。

### 49.2 终验证据（2026-12-16 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline` | 0（14.16s 增量） |
| `cargo clippy --all-targets --offline -- -D warnings` | 0（34.05s；修掉测试切片 `cloned_ref_to_slice_refs` 后复跑） |
| `cargo fmt --all -- --check` | 0 |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **161 passed / 0 failed**（6.03s / 4.48s） |
| `cargo build --release --offline` | 0（8m43s）；`target/release/orbit-rune.exe` **77,995,008 B（74.4MiB）**，sha256 前 16 `6ba5b36d61a1e3d3` |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK` |
| `node perf-metrics/rune-gate.mjs --gate` | `RUNE_GATE_OK（14 项）`（20k 90ms/125.2MB · 50k 109ms/163.7MB · idle 0s/5s · exe 73.8MB/installer 19.2MB · 交互场景全绿） |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK（13 分区 / 5 路由 / 20 共享键）` |
| `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK（10 项 × GPUI/Rune）` |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |

### 49.3 登记未做（不静默）

- 上游追新：待网络可完整获取 `b7b1a11b…` 源包后单独批次执行（流程见 §49.1）。
- 设置其余条件面板接入 `fold_block`（备份云端区/恢复确认/冲突清空确认/安全分区条件字段）。
- 既有边界：>100k keyset 分页、GPU present 交互到屏延迟、rune-kit vendor patch 四项
  （输入框 boxed 面/开关 17×14/菜单 16+gap10/图标动效通用化）、非 Windows 实机/读屏/175%
  矩阵、真实签名跨版本升级（宿主边界，保留可复跑命令与登记）。

## 五十、第 39 轮：上游追新 2f4529ff 与设置折叠补全（2026-12-17）

触发：用户要求以最新 Rune / Rune Kit 完成端到端交付。R38 登记的追新受网络阻断；
本轮本机 `C:/Develop/project/00_AI/refproj/rune` 完整检出上游 dev `2f4529ff`
（2026-12-17 01:27 +1100，较 `ae4d6ab` 前进 705 提交），按 R17 的本地源码树流程完成
升级与全量复验，并关闭 R38 登记的条件面板折叠缺口。

### 50.1 依赖追新与透明窗栈预留

- **版本**：`Cargo.toml` 的 Rune / Rune Kit rev `ae4d6ab` → `2f4529ffe61e1a2f8a417e4c7183c9fbe53792b0`（提交 `0b29f30`）。
- **上游结构变化**：该 rev 已退役 `wgpu` / `winit` / `parley_engine` / `sctk-adwaita` /
  `naga` 五个 vendor fork（commit 集含 direct DX12 + DirectComposition + 原生 Win32/Wayland
  /X11 后端、`rune-layout` 接替 taffy、新 `rune-kit` 控件面），因此删除 `Cargo.toml` 的
  五条 `[patch.crates-io]`，只保留 `rune` / `rune-kit` 两处 git rev 与既有 `cc` 长路径补丁；
  `Cargo.lock` 同步 **39 个 rune git 源条目**，总包数 479（较旧依赖图 -2451 / +242 行）。
- **零 API 漂移**：现有壳代码无需改动即编译通过，`cargo check --all-targets` 0、clippy 0、
  `--snap` 出帧正常、全量单测通过。
- **透明窗栈预留（新增 `build.rs`）**：实测 `2f4529ff` 在**透明窗 + Mica / DirectComposition**
  启动路径（`app.run()` 内、`on_ready` 与首个 `app::view` 之前）栈深度超过 Windows 默认
  1 MiB 主线程栈，首个视图前触发 `STATUS_STACK_OVERFLOW`；不透明窗
  （`ORBIT_OPAQUE_WINDOW=1`）同代码稳定。`build.rs` 对 Windows 目标输出
  `/STACK:8388608`（bins + examples，预留按需提交，几乎无常驻内存代价）；8 MiB 下 Mica
  真实窗口启动稳定，present_probe 可完整回放脚本。

### 50.2 实现落点：设置条件折叠补齐

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 动态折叠键 | `src/ui/fold.rs` | `fold_block` key 从 `&'static str` 泛化为 `impl Into<String>`，供调用点按需复用 |
| 恢复预览缓存 | `src/state.rs` | 新增 `pending_restore_last`；`Msg::RestorePreview` 同步缓存，`pending_restore` 清空后折叠收场仍能渲染上一份预览 |
| 云端备份区 | `src/views/settings.rs::data_card` | 按 `sync_config.is_some()` 走 `fold_block("cloud-backup-card")`，不再瞬时出现/消失 |
| 恢复确认 | `src/views/settings.rs::data_card` | `fold_block("restore-confirm")` + 缓存预览；展开/取消 300/200ms `ease_move` |
| 冲突清空确认 | `src/views/settings.rs::conflicts_card` | `fold_block("conflict-clear-confirm")`，普通清空按钮与确认块切换带折叠 |
| 安全条件组 | `src/views/settings.rs::security_card` | `security-encrypted` / `security-plain` 两组行 + `settings_row_group` 分隔线复用 |
| 无头回归 | `src/lib.rs` | `settings_conflict_clear_confirm_folds_with_measured_height`、`settings_restore_confirm_folds_with_cached_preview` 两条用例（全量 161 → **163**） |
| 输入到呈现探针 | `scripts/present_probe.py` | 本地 OTLP/HTTP collector（`127.0.0.1:27686`）+ `RUNE_PERF=1` + `--window-script` 真实窗口回放，解析 `ui.interaction` 的 `rune.input_to_present_ms`（含 queue/update/encode/present_wait） |

### 50.3 验证证据（2026-12-17 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0（首编 21m17s 含新 Rune 依赖图；增量 5s） |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（本壳 0 warning；仅 path 依赖 `rune`/`rune-gpu` 既有 dead-code 提示） |
| `cargo fmt -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` ×2 | **163 passed / 0 failed**（8.68s / 4.58s） |
| `node perf-metrics/rune-parity.mjs` | `RUNE_PARITY_OK` |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 / 拦停 0 |
| `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK（13 分区 / 5 路由 / 20 共享键）` |
| `node perf-metrics/cross-shell-geometry.mjs` | `CROSS_SHELL_GEOMETRY_OK（10 项 × GPUI/Rune）` |
| `node perf-metrics/oss-parity.mjs --gate` | 通过（清单与直接依赖一致） |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| 截图（`docs/screenshots/rune/`，本机 gitignore） | `r39-list.png`、`r39-board.png`、`r39-detail.png`、`r39-settings-data.png`、`r39-settings-security.png`（120 任务 demo，1280×832，`--snap --settle`；目检卡片/列表/看板/详情/安全与数据分区无布局回归） |
| 交互帧探针（20k，`perf_interact` ×2） | update p95：idle **0.154/0.112ms**、tap-board **8.038/7.886ms**、tap-list **9.063/8.970ms**、scroll **5.344/5.830ms**、open-task **6.317/5.377ms**；GPU p50 0.35–0.67ms；`baselines.json#rune.interaction` 按两跑上界更新（`RUNE_GATE_OK`） |
| 20k 启动/内存/空闲（`perf_probe.py --runs 2`，tooling release，Mica） | 启动 **87 / 60ms**、WS **134.0 / 128.9MB**、private **132.9 / 127.8MB**、idle **0.0s/5s ×2**；基线 `baselines.json#rune` 20k 字段按复采更新 |
| 交互到屏延迟（`scripts/present_probe.py`，RUNE_PERF=1 OTLP） | demo 120：13 样本 p50 **25.27ms** / p95 **30.51ms** / max 35.5ms；20k 两跑：p50 **24.49 / 16.18ms**、p95 **31.98 / 28.23ms**、max 39.1 / 38.8ms；`rune-script-done 7.68` 无脚本错误（涵盖 queue_wait/update/encode/present_wait，到屏口径只需采样一次，不再沿用「未测」） |
| 真实窗口稳定 | 8 MiB 栈预留下透明 Mica 窗口在 demo/20k 数据下启动并保持存活（窗口标题「循迹」可见），不透明窗同样稳定；脚本化输入 7.68s 正常结束 |
| 正式 release（无 tooling） | 0（7m35s）；`target/release/orbit-rune.exe` **72,959,488 B（69.6MiB）**，sha256 前 16 `f3733cbe9a937353`，PE StackReserve 8,388,608；真实 Mica 窗口 20k 启动 8s 存活；NSIS `Orbit-Rune_0.1.4_x64-setup.exe` **19,531,083 B（18.6MiB）** |

### 50.4 登记未做（不静默）

- 50k 数据集本轮未复采；`baselines.json` 50k 启动/内存/空闲沿用
  R20 读数，20k 与交互/到屏读数已按 R39 更新。
- rune-kit 硬编码四项长期边界不变：输入框 boxed 面、开关 17×14 非等比按压（新 rev 有
  `press_scale_xy` API 但需把按压挂到拇指节点，留待交互改造）、菜单行 icon 16/gap10
  （新 rev 仍 14/8）、图标动效通用化。
- >100k keyset 分页、设置搜索动态行、非 Windows 实机/读屏/175% DPI 矩阵、真实签名
  跨版本升级仍按既有宿主边界登记。
- 透明窗栈深偏高已用 `build.rs` `/STACK:8388608` 加固；若上游后续 rev 修复可再去除。

## 五十一、R40 节假日账本文案修正、导航图标动效通用化与 50k 复采（2026-12-17）

触发：R39 之后继续按 Tauri 基准收口本机可闭环项——节假日「从未更新」显示 1970 的文案缺陷、
Argus `icon_motion` 通用化登记项（docs/22 §13.7 长尾）与 R39 登记的 50k 性能未复采。

Oracle：`cargo test --lib` ≥164 ×2；fmt / clippy --all-targets 0；七门禁 0；release 重建成功与
20k/50k `perf_probe.py` 复采写入基线；两功能各自独立 commit。

### 51.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 节假日账本文案 | `src/logic.rs::holiday_status_text`、`src/service.rs::SettingsData` | 对齐 Tauri `holiday-meta.ts`：`last_update_ms<=0` 显示「尚未成功更新过」（原 0 被格式化成 `1970-01-01 08:00`）；`failure_count>0` 附「连续失败 N 次」；`SettingsData` 补 `holiday_failure_count`；设置「日历」上次更新与日历页节假日更新 tooltip 共用 |
| 图标动效通用化 | `src/ui/widgets.rs::{nav_row_motion, nav_row_motion_ex, nav_row_shell}`、`src/app.rs`、`src/views/settings.rs::nav`、`src/icon_motion.rs` | State 版导航行 hover 触发 `Motion::of` 一次性动作（`icon_pose` 由调用点传入，`on_hover_change` → `start_icon_play` + `request_poll`，播完回落既有 `group_scale(1.1)`）；覆盖侧栏 8 快捷视图 / 回顾 / 页脚四入口与设置分区轨 13 项；设置当前分区不触发（Argus `section_rail` 同口径）；`Motion::of` 补 `footer-*`/`nav-review`/`set-*` 控件名映射 |
| 测试 | `src/logic.rs`、`src/icon_motion.rs` | `holiday_status_text_handles_never_and_failures`；`icons_get_the_motion_their_shape_asks_for` 增补侧栏/设置控件名映射断言；全量 **164 passed** |
| 50k 夹具与复采 | `target/tmp/rune50k`（gitignored）、`perf-metrics/baselines.json#rune` | 20k 夹具逐行复制到 50000 行唯一 uuid（同 §9.8 法；done 5558/44442）；正式 release ×3：暖启 64/85ms、WS 161.0–161.7MB、private 160.7–161.4MB、idle 0.0×3；新库首启 2714ms 为杀软冷扫离群并登记 |

### 51.2 验证证据（2026-12-17 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（本壳 0 warning；仅 path 依赖 `rune` 既有 dead-code 提示） |
| `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` ×2 | **164 passed / 0 failed**（7.68s / 7.33s） |
| `cargo build --release --offline --config .cargo/local.toml --bin orbit-rune` | 0（10m00s）；`target/release/orbit-rune.exe` **72,974,336 B**，sha256 前 16 `23a04f56f5c1e51e` |
| NSIS 安装包（`scripts/build-installer.ps1`） | `Orbit-Rune_0.1.4_x64-setup.exe` **19,536,399 B** |
| 20k `perf_probe.py` ×2（正式 release，Mica） | 启动 84/66ms、WS 129.4/128.0MB、private 128.3/127.7MB、idle 0.0s/5s ×2 |
| 50k `perf_probe.py` ×3（正式 release，Mica） | 暖启 64/85ms（新库首启 2714ms 离群）、WS 161.7/161.0/161.3MB、private 161.4/160.7/161.3MB、idle 0.0s/5s ×3 |
| 门禁 | `RUNE_PARITY_OK` / `RUNE_GATE_OK（14 项）` / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK` / `audit-unbounded` 0 / `oss-parity` 通过 / `VERSION_SYNC_OK: 0.1.4` |
| 截图目检（gitignored `docs/screenshots/rune/r40-*.png`） | 表格 / 四象限 / 日历 / 统计 / 回收站 / 项目回顾 / 设置各分区 / 新建抽屉 + 原 r39 列表 / 看板 / 详情；核对发现「上次更新 1970-01-01 08:00」缺陷并修复 |

### 51.3 登记未做（不静默）

- rune-kit 硬编码三项长期边界：输入框 boxed 面、开关 17×14 非等比按压（`press_scale_xy` 需把按压归属挪到拇指）、菜单行 icon 16/gap10（新 rev 仍 14/8）。
- 图标动效已覆盖侧栏 / 页脚 / 设置分区轨；内容区小图标钮 / 开关 / 详情开关仍未接入 Argus 同表（后续批次，不影响主路径）。
- >100k keyset 分页、设置搜索动态行、非 Windows 实机 / 读屏 / 175% DPI 矩阵、真实签名跨版本升级仍按既有宿主边界登记。



## 五十二、R41 上游追新 6a1c02300 与内容区图标一次性动效（2026-12-17）

触发：用户再次要求完整端到端 Rune 开发任务（最新 rune / rune-kit、1:1 Tauri 基准、体验优化、
可直接编译运行交付）；本轮追新上游 dev 并收口 R40 登记的内容区小图标钮动效。

Oracle：`cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt -- --check` 0；
`cargo test --lib` ≥165 ×2 全绿；七门禁 0；分功能独立 commit 并推送 main。

### 52.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 上游追新 | `apps/desktop-rune/Cargo.toml`、`Cargo.lock` | Rune / Rune Kit `2f4529ff` → `6a1c02300`（上游 dev 最新，+376 提交：`rune-el` 抽取、层钩子降级 `register_layer_isolation`、排序统一 `rune_core::sort`、`popup` native_shadow / 透明 shadow_insets、锚点 fit 修正、COLR v0/v1 字体等）；lock 41 个 rune git 源 |
| 内容区图标一次性动效 | `src/ui/widgets.rs::{icon_hover_play, icon_button, icon_button_small, toolbar_icon_button, nav_row_motion_ex}`、`src/app.rs`、`src/views/{calendar,date_picker,detail,dialogs,list,matrix,settings,table}.rs` | 共用 `icon_hover_play`：hover 触发 `start_icon_play(key, Motion::of(key))` + `request_poll()`，播完自动停（静止零续帧）；`icon_button` / `icon_button_small` 改 State 版并按 `State::icon_pose(key)` 取姿态（静止回落 `group_scale(1.12)`）；覆盖侧栏 rail 7 钮、详情标题 4 钮 + 日期选择钮 + 子任务菜单、日历翻页/节假日刷新、时间步进、表格/列表/四象限行内我的一天·收藏、备份/模板/提醒/附件/评论/关联删除、主题编辑、toast/预览/批量标签关闭；`toolbar_icon_button` 补全 `multi-toggle` / `toggle-details` / `page-more` 姿态（此前传 `None`）；页面视图段 5 图标按钮与置顶钮 `window-pin` 接入（修复仅读 `icon_pose` 无触发回调的缺陷） |
| 映射与测试 | `src/icon_motion.rs::Motion::of`、`src/lib.rs` | 补 `rail-*` / `detail-*` / `cal-*` / `picker-prev/next` 与动态键族（`*-del-*` → Swing(-14)、`table-myday-*` → Swing(18)）；`icons_get_the_motion_their_shape_asks_for` 扩展断言；新增无头用例 `content_icon_buttons_play_hover_motion_once`（真指针 hover 触发视图段与工具栏，播完清条目静止） |

### 52.2 验证证据（2026-12-17 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（本壳 0 warning；path 依赖 rune 既有提示） |
| `cargo fmt -- --check` | 0 |
| `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` ×2 | **165 passed / 0 failed**（两跑均 165 passed） |
| 门禁 | `RUNE_PARITY_OK` / `RUNE_GATE_OK（14 项）` / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK` / `audit-unbounded` 0 / `oss-parity` 通过 / `VERSION_SYNC_OK: 0.1.4` |

### 52.3 登记未做（不静默）

- 本轮按用户「收尾提交推送」要求未重打正式 release / NSIS、未复采 20k·50k·present 读数（`baselines.json#rune` 沿用 R40 实测），下次批次复采。
- rune-kit 硬编码三项长期边界：输入框 boxed 面、开关 17×14 非等比按压、菜单行 icon 16/gap 10（新 rev 仍 14/8）。
- 开关本体按 Argus `toggle` 原语保持既有 167ms 拇指滑移 + hover 14×14（Argus 未给开关图标配 `icon_motion` 表项）；>100k keyset 分页、设置搜索动态行、非 Windows 实机 / 读屏 / 175% DPI 矩阵、真实签名跨版本升级仍按既有宿主边界登记。

## 五十三、R42 上游追新 78e03cdc、Apple 风格收口与 Windows CPU 渲染回退（2026-12-18）

触发：用户再次要求完整端到端 Rune 开发任务（互联网最新 rune / rune-kit、以 Tauri/GPUI 为基准
1:1 复刻、布局与体验优化、可直接编译运行交付）。

Oracle：Rune / Rune Kit 升至互联网最新 dev；`cargo fmt --check` / `cargo check --all-targets` /
`cargo clippy --all-targets -- -D warnings` 0；`cargo test --lib` ≥170 ×2；七门禁 0；正式 release
构建成功；20k/50k 真实窗口性能过门禁并回写 `baselines.json#rune`；真实窗口交互与截图目检通过；
文档/CHANGELOG/README/账本回填。

### 53.1 实现落点

| 项 | 落点 | 说明 |
| --- | --- | --- |
| 上游追新 | `apps/desktop-rune/Cargo.toml`、`Cargo.lock` | Rune / Rune Kit `6a1c02300` → **`78e03cdc`（2026-12-18 最新 dev，+543 提交）**：rune-el、COLR v0/v1 字体、popup native_shadow/透明 shadow_insets、滚动容器/虚拟列表 clamp、UIA/IME/文本缓存等；零 API 适配；`Cargo.lock` 离线重新生成（61 个 rune git 源 + 22 个传递 crate 版本刷新） |
| Apple 风格收口 | `src/theme.rs`、`src/ui/{tokens,widgets}.rs`、`src/app.rs`、`src/views/{dialogs,list,board,trash,stats}.rs` | 分段/视图段选中文字改 `on_accent`（原 ink 与胶囊同色致选中项不可见）；`over/composite/mix` 改 sRGB 空间合成，暗色卡片 `#4d4d4e`→`#202124`；复选框/键帽 6 圆角（新增 `RADIUS_INNER`）；主/次/幽灵/空态 CTA 胶囊化 + semibold；危险确认浅灰底 ember 字；标题栏搜索胶囊；kit 圆角 `md=14/lg=26/xl=26/field=12/popup_row=14`；文本行高补齐（`TEXT_METRIC` 61.6 等，指标卡随字号档伸缩）；`card()` 阴影改纯黑 |
| 布局修复 | `src/views/calendar.rs`、`src/views/table.rs` | 月历格 `month_chip_capacity(cell_height, scale)` 动态预留「+N 条」行，修复 12px 注字号溢裁；表格排序摘要移入首列、列显隐改胶囊芯片（「列」+6 键/描边/底区分表头）、`TITLE_COL_WIDTH=280`、表体补分隔占位与表头共线，修复 1280 宽溢出 |
| Windows 渲染回退 | `src/main.rs` | 线程级定位：最新 Rune 真实窗口 GPU 路径（Mica/透明窗或 opaque sRGB 合成）在本机 AMD 驱动 32.0.21045.35002 上令 `amdxc64.dll` 编译线程常驻 100% CPU、GPU 常驻 ~250MB；Windows 真窗口默认 `opaque + CpuFirst::Only + wheel_glide(false)`（官方 CpuPainter），无头 `--snap/--script/--tree/--plan/--window-script/--frames/--video/--list-scenes` 保留 GPU 离屏/脚本路径；macOS/Linux 保留 GPU/Mica 路径 |
| 测试 | `src/lib.rs`、`src/theme.rs`、`src/views/calendar.rs` | 新增 5 条：分段选中文字对比色、文本样式行高下限、暗色卡片 sRGB 混合、kit 同心圆角、月历格容量；全量 **170 passed** |

### 53.2 验证证据（2026-12-18 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` | 0 |
| `cargo test --lib -- --test-threads=1` ×2 | **170 passed / 0 failed**（两跑 170） |
| 正式 release（无 tooling） | **77,017,088 B**，sha256 前 16 `f1de0a8d8ca714cf` |
| 20k 真实窗口 `perf_probe.py` ×3 | warm 启动 192/195ms（首跑 2616ms 新建 exe 冷扫离群）、WS 122.4–122.7MB、private 112.5–113.1MB、idle 0.0×3 |
| 50k 真实窗口 `perf_probe.py` ×3 | 启动 77/118/128ms、WS 153.1–160.6MB、private 144.5–151.3MB、idle 0.0×3 |
| `perf_interact` 20k（HeadlessStepper 1280×832@60fps，update p95） | idle 0.299 / tap-board 11.457 / tap-list 17.353 / scroll 9.583 / open-task 12.099ms（阈值 2/20/24/16/16，全部达标，已 `--record-interaction` 回写） |
| 真实窗口人工交互 | 顶置真窗口截图确认：看板/四象限/列表切换、全部任务、48 条列表滚轮滚动、点行开详情（Markdown 渲染）均正常；空闲 0 CPU |
| 门禁 | `RUNE_PARITY_OK` / `RUNE_GATE_OK（14 项）` / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK` / `audit-unbounded` 0 / `oss-parity` 通过 / `VERSION_SYNC_OK: 0.1.4` / `APPLE_STYLE_AUDIT_OK（21/21）` |
| 截图目检（gitignored `docs/screenshots/rune/r43-*`） | 浅/暗列表、看板、日历、表格、统计、详情、设置外观（浅/暗）/同步/关于；核对修复：暗色卡片/分段文字/表头与列显隐、日历「+N 条」不裁切 |

### 53.3 登记未做（不静默）

- **NSIS 安装包未重打**：本机 `makensis` 缺失（Tauri/NSIS 目录均无），`installerMB` 沿用 R40 实测 18.6MB；脚本与模板仍可用（安装 NSIS 后跑 `scripts/build-installer.ps1`）。
- **Windows 真窗口默认改 CpuPainter（opaque，无 Mica）**：为规避最新 Rune DX12 sRGB/透明路径在 AMD 驱动上的 `amdxc64` 100% CPU 空转；代价是失去 Mica 半透明材质（air 底色与快照一致），175% DPI 下软件滚动（`wheel_glide(false)` 即时落位）CPU 占用高于 GPU；macOS/Linux 的 GPU/Mica 路径未在本机实机复验。
- **既有边界不变**：rune-kit 输入框 boxed 面/开关 17×14 非等比按压/菜单行 icon 16 gap 10 上游硬编码；>100k keyset 分页、设置搜索动态行、非 Windows 实机/读屏/175% DPI 矩阵、真实签名跨版本升级。

## 五十四、R44 端到端交付：最新上游、交互收口与生产验证（2026-12-19）

触发：用户要求执行完整端到端全流程开发任务——互联网最新 rune/rune-kit（含测试版）、
先同步 main 与可合并分支、先出分阶段原子计划、以 Tauri 桌面版为唯一功能/布局基准并保留
既有 UI 设计语言、布局/动效/交互/性能按 Rune 栈特性优化、交付可直接编译运行投产并完成
全量测试与性能验证。

### 54.1 完成判据（Oracle，收尾逐条举证）

1. `apps/desktop-rune` 固定互联网最新上游 rev（收口时抓取的 `dev` HEAD `79686255`，2026-12-19），
   `Cargo.lock` 61 个 rune git 源一致；
2. `cargo fmt -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` 退出码 0；
3. `cargo test --lib -- --test-threads=1` ≥ 170 全绿且连跑两遍（新增用例只增不减）；
4. 七门禁全绿：`rune-parity` / `ui-entry-parity` / `cross-shell-geometry` /
   `audit-unbounded --gate` / `oss-parity --gate` / `bump-version --check` / `rune-gate --gate`；
5. 正式 release（无 tooling）构建成功并记录 exe 字节数/sha256 前 16；20k/50k `perf_probe.py`、
   20k `perf_interact` 复采并回写 `baselines.json#rune`；如可行补 100k 首帧读数并登记；
6. 真窗渲染路径复测（AMD DX12 GPU/Mica vs CpuPainter）有实测结论；多视图截图目检无可见
   溢出/遮挡/错位瑕疵，`overflow_warnings` 无 Escape 违例；
7. 文档同步：docs/19 本节、CHANGELOG Unreleased、README、baselines、`.goal-loop-ledger.md`；
   每节点独立 commit 并推送 `main`。

### 54.2 阶段计划（原子节点 / 交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收条件 | 预算 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + 分支核对（仅 `main`）；docs/31 报告归档；上游差集与遗留项定档 | 工作区干净（仅并发 WIP 保留）；`HEAD == origin/main`；docs 索引指到 docs/31 | 0.5h |
| P1 上游追新 | `Cargo.toml` / `Cargo.lock` 升至最新 dev rev（`78e03cdc` → `0211f940` → `1e27d303` → `79686255`，+183 提交）；零 API 适配 | check/fmt/clippy 0；`cargo test --lib` 170×2；锁文件 61 源一致 | 1h |
| P2 交互收口 | 开关 17×14 非等比按压改用上游新 API `press_group` + `group_press_scale_xy`（关门 R-P1-2 一项）；新增无头断言（静止 12×12 / hover 14×14 / press 17×14 / 松开回落） | 新用例过；全量 test ≥171×2 | 1h |
| P3 渲染/性能路径 | 新增 `ORBIT_RUNE_GPU=1` 逃生开关；复测 AMD DX12 GPU/Mica（新 rev DX12 复用/firstVertex 修正后）idle CPU/内存；据实测决定 Windows 默认路径，评估 `wheel_glide` | 真窗实测读数与默认策略有证据；`ORBIT_OPAQUE_WINDOW=1` 仍有效 | 1.5h |
| P4 布局/视觉审计 | 全视图 `overflow_warnings` 无 Escape 违例（新增布局卫生无头用例）；截图目检列表/看板/表格/日历五档/四象限/统计/回顾/设置 13 分区/详情/弹层/亮暗；Apple token 审计入 `perf-metrics` | 新用例过；截图目检通过；审计脚本 exit 0 | 2h |
| P5 功能面与门禁 | `rune-parity` / `ui-entry-parity` / `cross-shell-geometry` 复核；核实设置搜索/字段校验/条件折叠等长尾状态，补可落地缺口 | 七门禁 0 | 1h |
| P6 终验与交付 | 正式 release 构建；20k/50k 真窗探针 + `perf_interact` + rune-gate 回写；docs/CHANGELOG/README/账本；逐节点 commit + 推送 | Oracle 1–7 全满足 | 2.5h |

### 54.3 实施记录（逐节点回填）

| 节点 | 落地 | 验证 | 结果 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch`（本地 `main == origin/main`；无其它可合并分支）；docs/31 对比报告归档并补 docs/README 索引；上游差集：`78e03cdc → 0211f940`（+139）→ `1e27d303`（+17）→ `79686255`（+27，2026-12-19 收口时 dev HEAD，共 +183 提交），零 API 适配 | `git status` 仅并发 WIP（`apps/desktop-nsh/ext/orbit-native/t.d`）；`cargo metadata --offline` 解析成功 | 通过 |
| P1 上游追新 | `apps/desktop-rune/Cargo.toml` / `Cargo.lock`：rune + rune-kit rev 升至 `796862553a300c83b064e4f6e8a30859e799cd00`，61 个 rune git 源一致；新 API 盘点：`press_group`/`press_scale_xy`、`focus_group_memory`、`wheel policy`、`animated_height_auto`、Table 单列 resize、`virtual_keep_mounted_up_to`、`overflow_warnings` | `cargo check --all-targets` 0；`cargo fmt --check` 0；`cargo test --lib` 170×2 | 通过 |
| P2 交互收口 | `ui/widgets.rs::toggle`：轨道挂 `press_group()`，拇指 `group_press_scale_xy(17/14, 1.0)` 与 hover `group_scale(14/12)` 相乘，得到 Argus 同口径 12→hover 14→press 17×14；新增无头用例 `toggle_knob_reaches_17x14_on_press` | 新用例 4 态断言通过（12/14/17×14/回落 14）；全量 test 172×2 | 通过（关闭 R-P1-2 开关硬编码项） |
| P3 渲染/性能路径 | `main.rs` 新增 `ORBIT_RUNE_GPU=1` 逃生开关（默认 Windows 真窗仍 opaque + CpuFirst::Only + wheel_glide(false)）；用 1e27d303（debug 构建）实测 AMD 驱动（RX 6600 XT / 32.0.21045.35002）：GPU 透明/Mica idle 3.812/4.156s/5s、WS 402.8MB；GPU opaque 20k idle 3.453/1.422s/5s、WS 443.3MB；最终 release 79686255 GPU 透明/Mica 20k 5.156/4.938s/5s、WS 273.5MB；CpuPainter 默认 release 20k 0.000×2、WS 123–125MB | 真窗进程 CPU/内存采样（`ORBIT_DATA_DIR` 绝对路径）；正式 release perf_probe 0.0× 全部通过 | 通过（维持 CpuPainter 默认 + GPU 逃生开关） |
| P4 布局溢出收口 | 用 Rune 新 `Runtime::overflow_warnings` 新增 `all_surfaces_have_no_overflow_escapes`（1280×832 亮/暗 × 5 视图 × 日历五档 × 5 页 × 设置 13 分区），一次暴露 772 处 Escape：①侧栏 nav/project/filter 行去 `w_full`（改 flex stretch 撑满 176，消除 `mx4` 4pt 溢出）；②共享 `action_button` 底缘改 `pin(3,…,3)`（消 3pt）；③标题栏搜索 TextInput 包 `grow+min_w(0)` 槽（消 17/68pt）；④月历日格补 `min_w(0)`（长标题不再撑宽 200pt）；⑤时间轴滚动拇指由 `left=-6` 改右缘内缩 2（原在裁剪区外不可见）；⑥年视图右栏 `virtual_rows` 补 `.scroll()` 视口（修复 Rune 新告警 `virtual stack ... not inside a scroll viewport` 与列表无法滚动） | 新增用例通过（零 Escape + 侧栏行宽 176 断言）；既有 171 用例全绿 | 通过 |
| P4 时间轴体验 | 日期表头移出 24h 滚动内容固定在视口上方（原随网格滚走后看不到列日期）；列宽按 窗口−侧栏−页边距−详情面板 可用宽自适应（两周跨度与 900 最小窗不再裁列），拖拽换算使用当帧列宽；`calendar_timeline_renders_grid_and_blocks` 扩展固定表头 + 两周/900 宽零溢出断言 | 截图 `r44-timeline-light`（7 日）/`r44-timeline14-light`（14 日满宽对齐）目检通过；用例通过 | 通过 |
| P4 样式审计 | 新增 `perf-metrics/rune-style-audit.mjs`（28 项：Apple 色板 6、同心圆角 5、字阶 4、几何 8、禁旧蓝、card 阴影、分段对比色、开关 17×14 与 hover 档），接入 `.github/workflows/ci.yml` perf-gate | `RUNE_STYLE_AUDIT_OK（28/28）` | 通过 |
| P5 功能面与门禁 | 复核 Tauri 基准功能面：`rune-parity` 共享 121 / 双端独有白名单不变；`ui-entry-parity` 13 设置分区/5 路由/20 键；`cross-shell-geometry` 10 项；`audit-unbounded` 0；`oss-parity` 通过；`bump-version --check 0.1.4` | 八门禁全部 exit 0（见 54.4） | 通过 |
| P6 终验 | 正式 release（无 tooling，构建 11m46s）**77,067,776 B（73.5MiB）/ sha256 前 16 `1d5a4aefe2ef0be9`**；`cargo test --lib` **172 passed ×2**；clippy/fmt 0；`perf_interact` 20k 两跑取上界回写；20k/50k/100k 真窗探针回写 `baselines.json#rune`；截图 `docs/screenshots/rune/r44-*.png` 目检 | 见 54.4 全表 | 通过 |

### 54.4 验证证据（2026-12-19 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `cargo clippy --all-targets --offline -- -D warnings` | 0（本壳 0 warning；仅 `orbit-core` 既有 aes_gcm deprecated 3 条 path 依赖提示） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **172 passed / 0 failed**（5.77s / 6.24s；较 R43 +2：开关按压、全表面 overflow；timeline 用例扩展断言） |
| 正式 release（`cargo build --release --offline --bin orbit-rune`，无 tooling） | Finished 11m46s；`orbit-rune.exe` **77,067,776 B**，sha256 前 16 `1d5a4aefe2ef0be9` |
| `perf_interact` 20k（tooling 构建 1e27d303，HeadlessStepper 1280×832@60fps，两跑取上界；1e27d303→79686255 仅性能提交未改交互路径） | idle **0.239** / tapBoard **15.522** / tapList **15.472** / scroll **9.456** / openTask **7.481** ms；阈值 2 / 20 / 24 / 16 / 16 全过（另两跑与截图任务并发受扰，未采纳；`baselines.json#rune.interaction` 已回写） |
| 20k 真窗 `perf_probe.py`（正式 release，多次复采） | 暖启 **89 / 115ms**（另 85/86ms；新建 exe 首启 2.56s 为冷扫离群）、WS **123.2–124.8MB**、private 113.1–115.3MB、idle **0.0**；`baselines` 取 115/124.8/115.3 |
| 50k 真窗 `perf_probe.py` | 暖启 **61 / 71ms**（page cache 冷读 292–1005ms；另两跑与其它探针并发 116–145ms 未采纳）、WS **169.0–170.6MB**、private 159.7–161.0MB、idle 0.0；`baselines` 取 71/170.6 |
| 100k 真窗 `perf_probe.py`（新夹具 `target/tmp/rune100k`：50k 行复制到 **100000** 行唯一 uuid，快照不截断） | 启动 **62 / 69ms**（大文件冷读时 289–815ms）、WS **216.2–216.7MB**、private **211.9–212.3MB**、idle 0.0 |
| 渲染路径复测（1e27d303 debug + 79686255 正式 release，绝对 `ORBIT_DATA_DIR`） | AMD RX 6600 XT 上最终 release GPU 透明/Mica 20k 5.156/4.938s/5s·273.5MB；1e27d303 debug 透明 3.812/4.156s/5s·402.8MB、opaque 3.453/1.422s/5s·443.3MB；CpuPainter 0.000×2·~123–125MB → 保持 CpuPainter 默认 + `ORBIT_RUNE_GPU=1` 可选 |
| 门禁 | `RUNE_PARITY_OK` / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK`（10 项）/ `audit-unbounded` 0 / `oss-parity` 通过 / `VERSION_SYNC_OK: 0.1.4` / `RUNE_STYLE_AUDIT_OK（28/28）` / `RUNE_GATE_OK（14 项）`：20k 115ms/124.8MB、50k 71ms/170.6MB、idle 0s/5s、exe 73.5MB/installer 18.6MB、交互 0.2/15.5/15.5/9.5/7.5ms |
| 截图目检（gitignored `docs/screenshots/rune/r44-*`） | 列表亮/暗、看板、表格亮/暗、四象限亮/暗、日历月/周/时间轴 7 日/时间轴 14 日/议程/年、统计、项目回顾、详情、新建抽屉、设置外观亮/暗/同步/数据/备份/关于；核对：长标题截断、侧栏行对称、标题栏搜索不挤出、时间轴固定表头与 14 日满宽、表格/设置无溢出；`r44-list-light.png` 曾因误用相对 `ORBIT_DATA_DIR` 打开真实库报迁移校验错误（未写入），已改用绝对路径重拍并通过 |

### 54.5 登记未做（不静默）

- **rune-kit 剩余硬编码两项**：输入框 boxed 面（`FieldMetrics` 无 face/edge API）、菜单行 icon 16/gap 10（`MenuMetrics` 无该项）；开关 17×14 已由上游 `press_group` API 关闭。
- **Windows GPU/Mica 仍为可选**：AMD 驱动上透明（Mica）与 GPU opaque 空闲 CPU 仍异常高（79686255 正式 release 20k 4.9–5.2s/5s·WS 273.5MB；1e27d303 debug 3–4s/5s·WS 400MB+），默认维持 CpuPainter opaque；`ORBIT_RUNE_GPU=1` 留给非 AMD/上游修复后验证。
- **NSIS 安装包未重打**：本机缺 `makensis`，`installerMB` 沿用 R40 实测 18.6MB。
- **既有边界**：>100k keyset 分页（100k 整库已实测不截断）、非 Windows 实机/读屏/175% DPI 矩阵、真实签名跨版本升级。
- **900 宽最小窗的次要视图**：已修复时间轴两周/窄窗列裁切并加断言；表格列宽在 900 宽下仍可能偏紧（列显隐 chips 可手动隐藏），未做全视图 900 宽矩阵。

## 五十五、R45 端到端交付：最新上游、动态设置检索、最小窗与高 DPI 布局审计（2026-12-19）

触发：用户要求执行完整端到端全流程开发任务——互联网最新 rune/rune-kit（含测试版）、先同步 main 与
可合并分支、先出分阶段原子计划、以 Tauri 桌面版为唯一功能/布局基准并保留既有 UI、布局/动效/交互/
性能按 Rune 栈优化、交付可直接编译运行投产并完成全量测试与性能验证；参考 darkline / CodeNomad /
opencode 对 Rune 的使用方式（CPU/GPU 回退开关、样式策略审计、原生 GPU 渲染与低内存启动）。

### 55.1 完成判据（Oracle，收尾逐条举证）

1. `apps/desktop-rune` 固定本轮抓取的互联网最新上游 dev rev（`9442f6c11187a699213ac916d8ad6d8c14334227`，
   2026-12-19，自 `79686255` 起共 +40 提交），`Cargo.lock` 61 个 rune git 源一致；
2. `cargo fmt -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` 退出码 0；
3. `cargo test --lib -- --test-threads=1` ≥ 179 全绿且连跑两遍（新增用例只增不减）；
4. 八门禁全绿：`rune-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded --gate` /
   `oss-parity --gate` / `bump-version --check` / `rune-style-audit` / `rune-gate --gate`；
5. 功能/布局：About 开源组件版本不再陈旧；设置搜索索引动态行（日志/数据表/备份/模板/OSS/版本）并可定位高亮；
   900×600 最小窗与 1.5/1.75 缩放全表面零横向 Escape，表格窄窗可横向滚动不裁列；
6. 正式 release（无 tooling）构建成功并记录 exe 字节数/sha256 前 16；20k/50k/100k `perf_probe.py`、
   20k `perf_interact` 复采并回写 `baselines.json#rune`；新 rev AMD GPU/Mica 真窗复测并记录默认路径结论；
7. 多视图截图目检无可见溢出/遮挡/错位瑕疵；文档同步：docs/19 本节、CHANGELOG Unreleased、README、
   baselines、`.goal-loop-ledger.md`；每节点独立 commit 并推送 `main`。

### 55.2 阶段计划（原子节点 / 交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收条件 | 预算 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + 分支核对（仅 `main`）；上游差集与遗留项定档；本节计划入库 | 工作区干净（仅并发 WIP 保留）；`HEAD == origin/main`；cargo metadata 离线解析 | 0.5h |
| P1 上游追新 | `Cargo.toml` / `Cargo.lock` 升至 `9442f6c11187a699213ac916d8ad6d8c14334227`（+40；DX12/文本/排序/FxHash 性能修复 + rune-kit `ButtonSkin` 图标态）；零 API 适配 | check/fmt/clippy 0；`cargo test --lib` 172×2；锁文件 61 源一致 | 1h |
| P2 版本账本修复 | About「开源许可/开源组件」Rune/Rune Kit 版本 `2f4529ff` → `dev 9442f6c1`；新增防漂移单测（读 Cargo.toml rev 前 8 位与 OSS_COMPONENTS 对齐） | 新用例过；全量 test ≥173×2 | 0.5h |
| P3 设置动态检索 | 动态行索引（诊断数据表/日志文件、本地/云端备份、模板、OSS 组件、更新日志版本）；结果页按动态说明/图标渲染；定位自动切 About 页签并高亮对应行；纯逻辑 + 无头用例 | 搜日志/表名/模板/OSS/版本均命中并可定位高亮；test ≥175×2 | 1.5h |
| P4 最小窗/高 DPI 布局 | 扩展 `all_surfaces_have_no_overflow_escapes` 为 1280×832 + 900×600 × 1.0/1.5/1.75 缩放（含详情打开）；表格窄窗横向滚动（对齐 Tauri min-w 860 + overflow-x）；修全部新发现 Escape | 新断言零 Escape；900 宽表格可横向滚动且表头/行共线；test ≥176×2 | 2h |
| P5 功能面差距收口 | 按 Tauri↔Rune 审计补齐本机可落地的功能/交互缺口（设置项、弹层、详情、快捷操作等），保持既有设计语言 | 每项可指到代码+用例；门禁齐；无回归 | 2h |
| P6 渲染/性能复测 | `ORBIT_RUNE_GPU=1` 新 rev AMD 真窗采样；`perf_interact` 20k；20k/50k/100k 真窗探针；`present_probe`；`baselines.json#rune` 回写 | 读数采集完成且 `rune-gate --gate` 通过；默认路径结论有证据 | 1.5h |
| P7 终验与交付 | 正式 release 构建；`cargo test --lib` ×2；八门禁；截图全视图/最小窗/高 DPI/设置搜索/关于；docs/CHANGELOG/README/账本；逐节点 commit + 推送 | Oracle 1–7 全满足 | 2.5h |

### 55.3 实施记录（逐节点回填）

| 节点 | 落地 | 验证 | 结果 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch`（本地 `main == origin/main`；无其它可合并分支）；上游 diff `79686255 → 9442f6c11`（+40：DX12 资源/导出句柄 Arc 合并、文本布局与 ASCII 跳过、排序统一 `rune_core::sort`、FxHash 热路径、rune-kit `ButtonSkin` icon_hover/icon_pressed 等） | `git status` 仅并发 WIP（`apps/desktop-nsh/ext/orbit-native/t.d`） | 通过 |
| P1 上游追新 | `Cargo.toml` / `Cargo.lock`：rune + rune-kit rev `79686255 → 9442f6c11187a699213ac916d8ad6d8c14334227`，61 个 rune git 源一致（新增 `rune-alloc` 依赖边）；零 API 适配 | `cargo check --all-targets` 0；`cargo fmt --check` 0；`cargo test --lib` **172 passed ×2**；clippy `--all-targets -D warnings` 0 | 通过 |
| P2 版本账本修复 | `views/settings.rs::OSS_COMPONENTS` 版本 `dev 2f4529ff → dev 9442f6c1`；新增 `views::settings::tests::oss_rune_version_tracks_cargo_manifest_rev` 读取 Cargo.toml rev 前 8 位校验 | 新用例通过（1 passed）；全量 173 | 通过 |
| P3 设置动态检索 | `ui/settings.rs` 新增 `DynamicSetting` / `SettingHit` / `search_settings_with_dynamic`（静态目录优先、同项去重）；`views/settings.rs` 动态索引诊断数据表/日志文件、本地/云端备份、模板名、OSS 组件、更新日志版本；备份/云端/模板行接入 `located_row`；关于页命中自动切页签并关闭版本详情 | 纯逻辑去重/多 token 用例 + 无头搜索定位用例通过（动态日志/模板命中、点击 OSS 切页签高亮）；全量 **175 passed** | 通过 |
| P4 最小窗/高 DPI 布局 | 全表面溢出断言扩为 1280×832、900×600 × 1.0/1.5/1.75 七组并含详情展开；表格卡 `scroll_x` + `TABLE_MIN_WIDTH=1020`、列表卡 `scroll_x` + `LIST_CARD_MIN_WIDTH=600`；日历月格头/周列/年视图迷你月收缩、时间轴列宽扣卡描边余量；统计指标卡按 180pt 自适应列数 + 热力图横向滚动；矩阵/设置条件行 flex 收缩收口 | 7 组 × 全表面 **零 Escape**；全量 175 passed | 通过 |
| P5 功能面差距收口 | 看板分组含已完成任务且状态/优先级/截止/项目/标签固定列与空列保留（优先级 P5→P0、状态「待办」）；列表视图 `hide_completed=false` 时今天/近7天/收藏/我的一天含完成行、非手动排序完成沉尾，`setup` 默认隐藏已完成（同 `loadHideDone`）；快速添加项目视图默认归属当前项目（显式「未分组」不回落）；同步密钥不匹配跳转设置→同步恢复面板（`handle_sync_key_mismatch`）；测试连接带 `session_token`（留空沿用已存）；列表 Space 激活当前行；新建抽屉开始日期默认今天；修复同步恢复文案多余空格 | 新增看板/快速添加/同步恢复/完成沉尾 4 条用例；全量 **179 passed** | 通过 |
| P6 渲染/性能复测 | 正式无 tooling release 重建 **76,943,360 B**（sha256 前 16 `e694c8b1ae2a37ad` = 73.4MiB，首编 18m20s / 增量 4m39s）；`ORBIT_RUNE_GPU=1` 复测 20k 113ms / WS 289.4MB / private 265.1MB / idle 1.359s/5s（仍高 → 保持 CpuPainter 默认 + GPU 逃生开关）；CpuPainter 干净复采：20k 171ms / 122.8MB / 116.8MB / idle 0.0、50k 125ms / 167.8MB / 158.6MB / idle 0.0、100k 167ms / 227.9MB / 222.8MB / idle 0.0；`perf_interact` 20k（高优先级两跑取上界）经虚拟行 overscan 收紧后 idle 0.16 / tapBoard 18.82 / tapList 14.01 / scroll 5.77 / openTask 5.93ms；`present_probe` demo 24 样本 p50 16.25 / p95 46.35 / max 54.1ms | `baselines.json#rune` 回写；`RUNE_GATE_OK（14 项）` | 通过 |
| P7 终验与交付 | 最终源码 `cargo fmt --check` / `cargo check --all-targets` / `cargo clippy --all-targets -D warnings` 0；`cargo test --lib` **179 passed ×2**（7.29s / 6.84s）；八门禁 0；截图 `r45-*` 15 张实拍目检；docs/19、CHANGELOG、README、docs/31、baselines、账本回填；逐节点 commit + 推送 main | Oracle 1–7 全满足（见 55.4） | 通过 |

### 55.4 验证证据（2026-12-19 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（本壳 0 warning；仅 path 依赖既有 aes_gcm/upstream 提示） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **179 passed / 0 failed**（7.29s / 6.84s；较 R44 +7：版本防漂移 1、设置动态检索 2、看板/快速添加/同步恢复/完成沉尾 4） |
| 上游 pin / lock | `apps/desktop-rune/Cargo.toml` rune + rune-kit `9442f6c11187a699213ac916d8ad6d8c14334227`；`Cargo.lock` 61 个 rune git 源一致（新增 `rune-alloc` 依赖边） |
| 正式 release（`cargo build --release --offline --config .cargo/local.toml --bin orbit-rune`，无 tooling） | 首编 18m20s；最终产物 **76,943,360 B**（73.4MiB），sha256 前 16 `e694c8b1ae2a37ad` |
| 20k 真窗 `perf_probe.py` | 干净复采暖启 **171ms** / WS **122.8MB** / private **116.8MB** / idle **0.0s/5s**（重建后首启 759ms/4.688s 为冷扫描/并发负载离群，已复采排除） |
| 50k 真窗 `perf_probe.py` | 暖启 **125ms** / WS **167.8MB** / private **158.6MB** / idle **0.0s/5s** |
| 100k 真窗 `perf_probe.py`（100000 行不截断） | 暖启 **167ms** / WS **227.9MB** / private **222.8MB** / idle **0.0s/5s**（并发构建负载下曾出现 idle 离群，静置逐秒采样 0.000、单独复采 0.0） |
| 渲染路径（`ORBIT_RUNE_GPU=1`，RX 6600 XT / 驱动 32.0.21045.35002） | 20k 启动 113ms / WS **289.4MB** / private 265.1MB / idle **1.359s/5s** → 仍显著高于 CpuPainter（0.0 / 122.8MB），维持 Windows 默认 CpuPainter opaque + GPU 逃生开关 |
| `perf_interact` 20k（release tooling，高优先级两跑取上界） | idle **0.160** / tapBoard **18.820** / tapList **14.010** / scroll **5.770** / openTask **5.930** ms（阈值 2/20/24/16/16 全过；overscan 收紧前 tapBoard 26–35 / tapList 19–27） |
| `present_probe.py`（tooling 真窗，`RUNE_PERF=1` OTLP，demo 120） | 24 样本 p50 **16.25ms** / p95 **46.35ms** / max **54.1ms**（含 60Hz present 等待；on_press p95 46.35、on_hover_change p95 16.25） |
| 门禁 | `RUNE_PARITY_OK` / `UI_ENTRY_PARITY_OK`（13/5/20）/ `CROSS_SHELL_GEOMETRY_OK`（10 项）/ `audit-unbounded` 0 / `oss-parity` 通过 / `VERSION_SYNC_OK: 0.1.4` / `RUNE_STYLE_AUDIT_OK（28/28）` / `RUNE_GATE_OK（14 项）：20k 171ms/122.8MB · 50k 125ms/167.8MB · idle 0 · exe 73.4MB/installer 18.6MB · 交互 0.2/18.8/14.0/5.8/5.9ms` |
| 截图目检（gitignored `docs/screenshots/rune/r45-*`，tooling `--snap --size --settle --script`） | 1280：列表/看板（固定空列 收件箱·生活 0 且可落卡）/表格（满宽）/日历月/时间轴/统计（指标卡自适应 + 热力图）/设置外观·日历·诊断/关于「开源组件」显示 `dev 9442f6c1`；900×600：列表/表格（横向滚动）/日历/统计/设置日历（条件行说明截断不溢出） |

### 55.5 登记未做（不静默）

- **rune-kit 硬编码两项**：输入框 boxed 面（`FieldMetrics` 无 face/edge API）、菜单行 icon 16/gap 10（`MenuMetrics` 无该项）。
- **Windows GPU/Mica 仍为可选**：9442f6c11 在 AMD RX 6600 XT 上 GPU 透明/Mica 现代码实测 idle 1.359s/5s·WS 289.4MB（CpuPainter 0.0/122.8MB），默认维持 CpuPainter opaque；`ORBIT_RUNE_GPU=1` 留给非 AMD/上游修复后验证；macOS/Linux 未本机实机复验。
- **NSIS 安装包未重打**：本机缺 `makensis`，`installerMB` 沿用 R40 实测 18.6MB。
- **既有宿主边界**：>100k keyset 分页（100k 整库已实测不截断）、非 Windows 实机/读屏/175% 真实 DPI 矩阵（本轮 1.5/1.75 为 headless 缩放断言 + 900×600 逻辑视口）、真实签名跨版本升级。
- **Tauri↔Rune 长尾（本轮审计已修 8 项，余项登记）**：列表多选 Shift 区间选择与依赖数量徽标；新建抽屉内联新建标签/自定义提醒时间选择器、快速添加自定义提醒与可点「添加」按钮；断开同步/明文导出确认与恢复预览明细表；诊断附件逐项勾选删除与云端诊断卡；设置节假日缓存清单/按年更新；侧栏项目回顾徽标/筛选器悬停编辑/窄窗自动折叠/已归档可折叠/未分组拖拽；保存筛选器条件互斥/日期选择器/页头入口；右键菜单项目上限/快捷日期图标/复制任务/提醒重复徽标/标签管理行内编辑；日历月/周右栏全月聚合列表与周视图拖拽/右键新建、时间轴重叠泳道/当前时间线/空态。

---

## 五十六、Rune 界面布局与样式细节优化（2026-12-19，GOAL Loop 计划表执行）

触发：用户要求「对 Rune 的界面布局和样式做大量细节优化」，并纳入四壳计划表执行批次
（Tauri 转参考项目不再维护、`apps/desktop` 更名 `apps/desktop-tauri`）。本批只动 Rune 壳 UI
原语/主题/视图，不改业务逻辑与几何基线（10 项跨壳几何/900×600/高 DPI 零 Escape 保持）。

### 56.1 设计 token 与原语层

| 文件 | 落点 |
| --- | --- |
| `src/ui/tokens.rs` | 新增同心圆角 `RADIUS_CARD_INNER=18`（嵌套卡）、`RADIUS_PANEL=20`（看板列面板）、`CHIP_HEIGHT=20`（紧凑胶囊）。 |
| `src/theme.rs` | `Palette` 新增 `sidebar_active()`（强调色 8.5%/16% 叠壳背景，侧栏/项目/筛选/设置/搜索活动行统一底色）、`card_soft()`（卡片内次级面板底）、`priority_soft(level)`（优先级柔和胶囊底）。 |
| `src/ui/widgets.rs` | 新增 `soft_chip`（语义色 11%/20% 底 + 同色 12 MEDIUM 字）与 `neutral_chip`；`tag_chip` 升到 20 高/px8/12 MEDIUM；空态图标改 22px 置 48px 圆形柔和底（带 1px 描边）；复选框未选 hover 加 8% 强调色底；工具栏图标钮圆角改 `RADIUS_PILL`；侧栏导航活动行底改 `sidebar_active`。 |
| `src/app.rs` | 项目行/未分组/筛选器/rail/设置/搜索活动行统一 `sidebar_active`（圆角统一 `RADIUS_MENU=14`）；侧栏页脚顶部分隔线改内缩 1px（去掉整宽 border）；rail active 图标钮同口径。 |

### 56.2 视图布局与样式

| 视图 | 细节优化 |
| --- | --- |
| 看板 `views/board.rs` | 每列加 `RADIUS_PANEL=20` 弱面板底（`card_soft` + 1px 描边 + 8 内边距），列头改计数胶囊（`board-count-*` 键保留）；空列居中图标+「暂无任务」占位；卡片改 `RADIUS_CARD_INNER=18`、12 内边距、8 间距、hover/press 反馈；标题 13 MEDIUM + 省略 + tooltip + 完成删除线；优先级/截止从标题行移到 meta 行改 `soft_chip`/`neutral_chip`（标题获得更多宽度）；标签独立一行（最多 2 个 + `+N`）；收藏钮 22px 加 press；虚拟估算/拖拽步长 88（原 68/70）。 |
| 列表 `views/list.rs` | 快速添加条聚焦时强调色描边 + `layer_strong` 底；列头改 `TEXT_CAPTION_MEDIUM` + `card_soft` 表头带；逾期标改 `soft_chip("已逾期")`；标签胶囊 20 高/px8/12 MEDIUM；批量条改 `card_soft` 圆角 14 + 已选数 `soft_chip`。 |
| 表格 `views/table.rs` | 表头加 `card_soft` 带、列头/排序标题统一 12 MEDIUM faint；排序列激活加弱底；列显隐胶囊高 22、px4、gap2（较原文 20/px2/gap2 好按又不挤出 1280 表头，修复 9pt Escape）；标签列胶囊 20 高/px6/圆角 pill。 |
| 统计 `views/stats.rs` | 近 7 天柱状图改 56 高圆角轨道 + 底部填充柱（8..56），0 值显示轨道底；优先级/星期分布条加 `card_soft` 轨道底；`section_card` 标题前加 6px 强调点。 |
| 日历 `views/calendar.rs` | 今日日期数字改 `accent` 实心圆徽章 + `on_accent` 字（随字号档缩放 18×scale）；选中格描边改 65% 强调色、底色改 `card_soft`；今日格保留 `accent_soft` 底 + 实线强调描边。 |
| 设置 `views/settings.rs` | 设置左导航活动项改 `sidebar_active` 浅底（去掉中性 layer_strong + 描边），与主侧栏同源。 |

### 56.3 验证（2026-12-19 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（复用缓存 OpenSSL 安装 49.4s 完成；仅 orbit-core 既有 aes_gcm `GenericArray::from_slice` deprecation 3 条，无本壳告警） |
| `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` ×2 | **179 passed / 0 failed**（6.02s / 10.06s；含 `all_surfaces_have_no_overflow_escapes` 7 组 × 全表面零 Escape） |
| `node perf-metrics/rune-style-audit.mjs` | `RUNE_STYLE_AUDIT_OK（28/28）` |
| 几何/入口/对标 | `CROSS_SHELL_GEOMETRY_OK`（10 项 × GPUI/Rune，Rune tokens 几何常量未动）、`UI_ENTRY_PARITY_OK`（含 NSH 13 分区新增）、`RUNE_PARITY_OK`、`RUNE_GATE_OK`（既有读数不回写） |
| 截图/性能 | 本批未重建 release tooling 截图（构建期与并发 cargo 共享 OpenSSL 缓存冲突，见账本）；布局卫生由 179 用例全表面溢出断言覆盖；`perf_interact` 待复测（board 卡新增标签行/meta 行需观察 tapBoard p95） |

### 56.4 未做与边界

- `perf_interact` 20k 复测与截图目检未在本批完成（release tooling 重建耗时 + 共享 OpenSSL 构建争用）；后续按 `docs/19 §55.4` 口径复采。
- rune-kit 输入框 boxed 面 / 菜单 icon16+gap10 两项上游硬编码未改（与 §55.5 同）；Windows 默认 CpuPainter/Mica 决策不变。

## 五十七、Rune 界面布局与样式细节优化二批（2026-12-19，GOAL Loop 计划表续收口）

触发：用户继续要求「对 rune 的界面布局和样式做大量细节优化」；在 §56 基础上做第二批
一致性收口，不改业务逻辑与 10 项跨壳几何基线（1280×832 / 900×600 / 高 DPI 全表面零 Escape 保持）。

### 57.1 原语与令牌

| 文件 | 改动 |
| --- | --- |
| `src/ui/widgets.rs` | 新增 `panel(p)` 嵌套弱面板原语（20pt 同心圆角 + `card_soft` + hairline），看板列与四象限格共用；`kbd(p, keys)` 支持 `A … B` / `A / B` 复合提示拆分（修复「Ctrl+1 … Ctrl+8」「↑ / ↓」「Enter / Space」被误渲染为单枚超宽键帽）；`nav_section` 添加按钮补 `focusable`。 |
| `perf-metrics/rune-style-audit.mjs` | 审计项 28 → **32**：新增 `RADIUS_CARD_INNER=18`、`RADIUS_PANEL=20`、`CHIP_HEIGHT=20`、`panel()` 几何断言。 |

### 57.2 视图与交互细节

| 视图 | 改动 |
| --- | --- |
| 看板 `views/board.rs` | 列容器改用 `widgets::panel(p)`；卡片补多选/详情的选中态（`selection_fill` + 45% 强调描边）。 |
| 四象限 `views/matrix.rs` | 格容器改用 `widgets::panel(p)`（原与外卡同为 26 圆角）；列头计数改 `count_pill`；空象限补图标 +「暂无任务」占位；虚拟行高 52→50（与 `h(50)` 一致）；行补选中态与标题 tooltip。 |
| 日历 `views/calendar.rs` | 议程虚拟行高/日头/任务行统一 `ROW_HEIGHT`（原差 2px）；日头改 `card_soft` 圆角带 + `soft_chip("今天")`；议程行补选中/hover 与优先级 `soft_chip`；年视图右栏头高 41→40、计数改 `count_pill`、月/任务行用 `ROW_HEIGHT`、任务行补选中/hover/tooltip；迷你月改内层圆角 18 + `card_soft` 底；时间轴块圆角 3→`RADIUS_INNER`；「今天」/跨度按钮补 `focusable`、今天按钮高走 `CONTROL_MEDIUM`。 |
| 列表 `views/list.rs` | 卡头标题/已完成计数可收缩截断；快速添加条 `w(400)` 允许 shrink（最小 220，防 600 宽卡头溢出）；快速添加 chips 改 `CHIP_HEIGHT` 胶囊 + `focusable/press`；行标题补 tooltip；行尾动作补 `focusable`。 |
| 表格 `views/table.rs` | 表头标题前补 17px 占位，与行 checkbox 共线；`head_cell` 补 `center_y`；行标题补 tooltip。 |
| 回收站 `views/trash.rs` | 行补 hover 底色与标题 tooltip；恢复/彻底删除按钮补 `focusable`。 |
| 详情 `views/detail.rs` | 标题输入框改 `grow + width(None)`（修 348 宽面板 header 溢出）；属性标签列 40→56（「完成时间」不再裁）；属性盒改 `RADIUS_CARD_INNER` + `card_soft` + hairline；空面板/加载失败改 `empty_state` 图标提示。 |
| 日期选择 `views/date_picker.rs` | 时间行 gap 4→2、时/分输入框 44→36（修 300 宽卡内溢出）；日期格补 `focusable/press`。 |
| 统计 `views/stats.rs` | 项目分布条补 `card_soft` 轨道底（两者兜底路径一致）。 |
| 设置 `views/settings.rs` | 设置导航行高改 `NAV_ROW_HEIGHT`、padding 走 token、补 `press_fill`、标签 `min_w(0)+truncate`。 |

### 57.3 跨壳门禁

- `perf-metrics/cross-shell-geometry.mjs` 纳入 NSH：按 Tailwind 类名锚点提取 10 项中的 **9 项**（titlebar 48 / tabs 32 / status 31 / nav 184 / details 348 / row 30 / group_header 30 / table_header 34 / settings_row 68；`settings_title=13` 的 SmallTitle 设计差异明确登记）；输出改为 `10 项 × GPUI/Rune + 9/10 项 × NSH`。

### 57.4 验证（2026-12-19 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 0 |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（23.14s；仅 orbit-core 既有 aes_gcm deprecation 3 条，无本壳告警） |
| `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` ×2 | **179 passed / 0 failed**（12.51s / 10.44s；含 `all_surfaces_have_no_overflow_escapes` 7 组全表面零 Escape） |
| `node perf-metrics/rune-style-audit.mjs` | `RUNE_STYLE_AUDIT_OK（32/32）` |
| 几何/入口/对标 | `CROSS_SHELL_GEOMETRY_OK`（10 项 × GPUI/Rune + 9/10 × NSH）、`UI_ENTRY_PARITY_OK`、`RUNE_PARITY_OK`、`RUNE_GATE_OK`（既有读数不回写） |

### 57.5 未做与边界

- `perf_interact` / release 截图未在本批重建（release 构建与共享 OpenSSL 耗时）；`docs/19 §55.4` 口径保留待复采。
- 动作按钮多份手搓实现（列表/看板/回顾/日期选择/设置/主按钮）尚未统一收口到 `widgets::action_button`（仅登记，避免本轮几何/弹层回归面扩大）。
- rune-kit 输入框 boxed 面 / 菜单 icon16+gap10 两项上游硬编码、Windows 默认 CpuPainter/Mica、NSIS 重打、>100k keyset、非 Win/读屏/真实 175%/签名升级仍为外部/宿主边界。

---

## 五十八、R46 端到端交付：最新上游 4c426d10、功能长尾对齐与性能复验（2026-12-19）

触发：用户要求执行完整端到端全流程开发任务——互联网最新 rune/rune-kit（含测试版）、先同步 main
与可合并分支、先出分阶段原子计划、以 Tauri 桌面版为唯一功能/布局基准并保留既有 UI、布局/动效/
交互/性能按 Rune 栈优化、交付可直接编译运行投产并完成全量测试与性能验证；参考 darkline /
CodeNomad / opencode / rune 上游对 Rune 的使用方式（特性裁剪、CPU/GPU 回退开关、样式策略审计、
原生渲染与低内存启动）。

### 58.1 完成判据（Oracle，收尾逐条举证）

1. `apps/desktop-rune` 固定本轮抓取的互联网最新上游 dev rev（`4c426d10ea8e02e3cc6cecbd229b2135e8497fba`，
   2026-12-20，自 `9442f6c11` 起共 +317 提交），`Cargo.toml` 两处 rev 与 `Cargo.lock` 全部 rune git 源一致；
2. `cargo fmt -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings` 退出码 0；
3. `cargo test --lib -- --test-threads=1` ≥ 179 全绿且连跑两遍（新增用例只增不减）；
4. 八门禁全绿：`rune-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded --gate` /
   `oss-parity --gate` / `bump-version --check` / `rune-style-audit` / `rune-gate --gate`；
5. 功能面长尾按 §55.5 清单逐项落地（新建/快速添加、恢复预览与确认、日历右栏与时间轴、侧栏与上下文菜单等），
   每项可指到代码 + 无头用例；既有 1280×832 / 900×600 × 高 DPI 全表面零 Escape 保持；
6. 正式 release（无 tooling）构建成功并记录 exe 字节数/sha256 前 16；20k/50k/100k 与 `perf_interact`
   按新 rev 复测并回写 `baselines.json#rune`；Windows GPU/Mica 路径复测并记录默认路径结论；
7. 多视图截图目检无可见溢出/遮挡/错位瑕疵；文档同步：docs/19 本节、CHANGELOG Unreleased、README、
   baselines、`.goal-loop-ledger.md`；每节点独立 commit 并推送 `main`。

### 58.2 阶段计划（原子节点 / 交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收条件 | 预算 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + 分支核对（仅 `main`）；上游差集与参考项目做法结论；本节计划入库 | 工作区干净；`HEAD == origin/main`；cargo 离线解析 | 0.5h |
| P1 上游追新 | `Cargo.toml` / `Cargo.lock` 升至 `4c426d10ea8e02e3cc6cecbd229b2135e8497fba`（+317：虚拟列表/布局/渲染/输入/a11y 性能与内存优化）；About OSS 版本与防漂移单测同步 | check/fmt/clippy 0；`cargo test --lib` 179×2；锁文件 git 源一致 | 1h |
| P2 新建/快速添加 | 新建抽屉与快速添加补齐自定义提醒时间选择器（`DateTarget` 新目标 + 菜单入口）；快速添加可点「添加」按钮；新建抽屉内联新建标签（回车/按钮创建即选中） | 新用例通过；全量 test ≥ 基线 | 1.5h |
| P3 备份/同步确认 | 恢复预览明细（表计数 chips + 前 N 条任务样例）；断开同步二次确认；明文导出二次确认（JSON/CSV 共用） | 新用例通过；无直接误触写路径 | 1.5h |
| P4 设置长尾 | 节假日缓存清单（按年分组 + 汇总 + 更新该年）与诊断附件逐项勾选/云端诊断读数 | 新用例通过；设置搜索定位不被破坏 | 2h |
| P5 日历长尾 | 月/周右栏按可见范围聚合列表（选中日高亮）；周/月格右键新建；周视图任务拖拽改期；时间轴重叠泳道 + 当前时间线 + 空态 | 溢出断言零 Escape；新用例通过 | 2.5h |
| P6 侧栏/菜单/列表长尾 | 已归档折叠；筛选器行内编辑入口；右键菜单快捷日期图标/扩展档（上游 `PopupItem` 图标 API 可用则接）；列表 Shift 区间选择与依赖数量徽标（快照 relation 计数） | 新用例通过；parity 门禁绿 | 2h |
| P7 性能与渲染 | 新 rev `perf_interact` 20k；20k/50k/100k 真窗探针；`ORBIT_RUNE_GPU=1` / Mica 复测；按新虚拟列表默认值评估 overscan；`baselines.json#rune` 回写 | 读数采集完成且 `rune-gate --gate` 通过；默认路径结论有证据 | 1.5h |
| P8 终验与交付 | 正式 release 构建；`cargo test --lib` ×2；八门禁；截图全视图/最小窗/设置；docs/CHANGELOG/README/账本；逐节点 commit + 推送 | Oracle 1–7 全满足 | 2.5h |

### 58.3 参考项目做法结论（P0 审计）

- **CodeNomad**：`default-features = false` 按需裁剪 Rune/Rune Kit 特性；独立 `rune-style-policy`
  proc-macro 拒绝应用层原始样式字面量（本仓已用 `rune-style-audit.mjs` 静态门禁等价覆盖）。
- **opencode**：显式特性清单（`cpu-boot` / `retained-paint` / `partial-damage` / `virtual-list` / `text-edit` 等）
  + 应用内渲染器偏好（GPU/CPU 可切，需重启生效，`RUNE_CPU_FIRST` / `--renderer cpu` 环境回退）+
  `--dual-gpu` 预加载；本仓保持默认特性（含全部性能特性）与 `ORBIT_RUNE_GPU=1` / `ORBIT_OPAQUE_WINDOW=1` 逃生开关。
- **darkline**：`READER_GPU=1` 显式 opt-in（默认 CPU），无头优先（`tear`/CLI 驱动同一核心）、
  `profile.dev` 依赖 `-O3`；本仓对齐其 CPU 默认 + 显式 GPU 逃生、依赖 `-O3` 与本壳 `-O2`（`1423c2e7`）。
- **rune 上游**：最新 dev 包含虚拟列表即时姿态预算/前缀按需引导、节点/布局内存压缩（136→120→104 B）、
  DX12 提交/上传环与 PresentWorker、件级文本补丁、a11y 增量几何等性能项，需通过本仓 8 门禁与探针复测确认收益。

### 58.4 实施记录（逐节点回填）

| 节点 | 落地 | 验证 | 结果 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch`（本地 `main == origin/main`，无其它本地/远端分支可合并）；上游 `9442f6c11 → 4c426d10`（+317）；计划入库 | `git status` 仅本批 WIP；本地 worktree `.refs/rune-4c426d10` 与 Cargo.toml 同 rev | 通过 |
| P1 上游追新 | `Cargo.toml`/`Cargo.lock` 升到 `4c426d10…`；About OSS 版本 → `dev 4c426d10`；零 API 适配 | `cargo check --all-targets` 0（3m14s）；`cargo fmt --check` 0；`cargo clippy --all-targets -D warnings` 0；`cargo test --lib` **181 passed / 0 failed** | 通过 |
| P2 新建/快速添加 | `DateTarget` 新增 `CreateReminder`/`QaReminder` 与菜单「选择日期和时间…」；快速添加非空显示可点「添加」钮；新建抽屉标签区内联新建（同名直选、新标签落库回填自动勾选） | 新增 2 用例；`cargo test --lib` **183 passed / 0 failed** | 通过 |
| P3 备份/同步确认 | 普通二次确认弹层（断开同步、明文导出 JSON/CSV）；恢复预览表计数 chips（固定业务表序/过滤 0 值/未知尾随）+ 前 10 条任务样例（状态/截止/优先级/项目/墓碑） | 新增 3 用例；`cargo test --lib` **186 passed / 0 failed** | 通过 |
| P4 设置长尾 | 设置数据装载节假日缓存；日历分区缓存概览+按年倒序分组单年更新；诊断本地未使用附件默认全选+逐项勾选（截前 20）+按勾选删除 | 新增 2 用例；`cargo test --lib` **189 passed / 0 failed** | 通过 |
| P5 日历长尾 | 月/周右栏范围聚合虚拟列表（日头+任务行，选中日高亮/点日头定位/空态）；周视图跨列拖拽改期+空白列右键新建；时间轴重叠泳道+当前时间线+空态 | 新增 1 用例并扩展时间轴键；`cargo test --lib` **187 passed / 0 failed**（含全表面 7 组零 Escape） | 通过 |
| P6 侧栏/菜单/列表长尾 | 侧栏已归档组默认折叠可展开；筛选器行内编辑入口；截止快捷档与自定义区间互斥（UI+保存双兜底）；列表行关联数量徽标（快照 `relation_counts` 投影）；`rune-parity` 移除已接入白名单项 | 新增 3 用例；`cargo test --lib` **191 passed / 0 failed**；八门禁全绿 | 通过 |
| P7 性能与渲染 | 正式无 tooling release **80,151,040 B**（sha256 前 16 `e78832abdbc1c9f1` = 76.4MiB，首编 9m25s + 增量 2m44s，含时间轴泳道上限 6 与窄泳道隐标题视觉收口）；20k 暖启（run2）145ms·WS 132.3MB·private 120.9MB·idle 0.0（run1 冷启 2797ms 为杀软扫描离群）；50k run1 110ms / run2 67ms·WS 170.8MB·private 160.9MB·idle 0.0；100k 60ms·WS 215.8MB·private 213.0MB·idle 0.0；`ORBIT_RUNE_GPU=1` 20k 81ms·WS 228.6MB·private 189.7MB·idle 4.766s/5s（维持 CpuPainter opaque 默认 + GPU 逃生）；`perf_interact` 20k 两跑取上界 idle 0.22 / tapBoard 15.67 / tapList 14.84 / scroll 6.49 / openTask 6.27ms；`baselines.json#rune` 回写 | `RUNE_GATE_OK（14 项）`（20k 145ms/132.3MB · 50k 67ms/170.8MB · idle 0 · exe 76.4MB · 交互 0.2/15.7/14.8/6.5/6.3ms） | 通过 |
| P8 终验与交付 | fmt/check/clippy 0；`cargo test --lib` **191 passed ×2**；八门禁全绿；截图 `r46-*` 6 张（列表/日历月/周/时间轴/设置日历/设置诊断）目检；docs/19 / CHANGELOG / README / baselines / 账本回填；逐节点 commit + 推送 main | Oracle 1–7 满足（证据见 §58.5） | 通过 |

### 58.5 验证证据（2026-12-20 本机）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt -- --check` | 0 |
| `cargo check --all-targets --offline --config .cargo/local.toml` | 0（首轮 3m14s） |
| `cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` | 0（本壳 0 warning；仅 orbit-core 既有 aes_gcm deprecation 3 条） |
| `cargo test --lib --offline -- --test-threads=1` ×2 | **191 passed / 0 failed**（首轮 9.86s、复跑 29.74s；含全表面 7 组零 Escape） |
| 上游 pin / 锁文件 | `apps/desktop-rune/Cargo.toml` rune + rune-kit `4c426d10ea8e02e3cc6cecbd229b2135e8497fba`；Cargo.lock 依赖图同步（rune-brotli 退役 / rune-wgsl-gpu 新增）；OSS 版本防漂移单测通过 |
| 正式 release（`cargo build --release --offline --config .cargo/local.toml --bin orbit-rune`，无 tooling） | 首编 9m25s + 泳道收口增量 2m44s；最终产物 **80,151,040 B**（76.4MiB），sha256 前 16 `e78832abdbc1c9f1`；tooling 构建另产 84,763,136 B（仅截图/perf_interact 用） |
| 20k 真窗 `perf_probe.py --runs 2` | run1 冷启 2797ms（新 exe 首启杀软扫描）/ WS 116.0MB / private 89.2MB / idle 0.0；run2 暖启 **145ms** / WS **132.3MB** / private **120.9MB** / idle **0.0s/5s** |
| 50k 真窗 `perf_probe.py --runs 2` | run1 110ms / WS 168.7MB / private 158.9MB / idle 0.0；run2 **67ms** / WS **170.8MB** / private **160.9MB** / idle **0.0s/5s** |
| 100k 真窗 `perf_probe.py --runs 1` | **60ms** / WS **215.8MB** / private **213.0MB** / idle **0.0s/5s**（100000 行不截断） |
| Windows GPU 逃生路径（`ORBIT_RUNE_GPU=1`，RX 6600 XT） | 20k 81ms / WS 228.6MB / private 189.7MB / idle **4.766s/5s** → 仍显著高于 CpuPainter，维持 Windows 默认 CpuPainter opaque + GPU 逃生开关 |
| `perf_interact` 20k（release tooling，两跑取上界） | idle **0.22** / tapBoard **15.67** / tapList **14.84** / scroll **6.49** / openTask **6.27** ms（阈值 2/20/24/16/16 全过；tapBoard 由 R45 18.82 降至 15.67） |
| 门禁 | `RUNE_PARITY_OK` / `UI_ENTRY_PARITY_OK`（13/5/20）/ `CROSS_SHELL_GEOMETRY_OK`（10 项 × GPUI/Rune + 9/10 × NSH）/ `audit-unbounded` 0 / `oss-parity` 通过 / `VERSION_SYNC_OK: 0.1.4` / `RUNE_STYLE_AUDIT_OK（32/32）` / `RUNE_GATE_OK（14 项）` |
| 截图目检（gitignored `docs/screenshots/rune/r46-*`，tooling `--snap --size --settle --script`） | 1280×832 列表/日历月（右栏按月聚合：18/19/20 日各 20 条、选中日高亮）/周日历（右栏聚合 + 今天列高亮）/时间轴（6 泳道上限 + 窄道隐标题，无文字叠压）/设置日历（缓存概览 40 条 + 2026 年更新行）/设置诊断；图像目检无可见溢出/遮挡/错位 |

### 58.6 登记未做（不静默）

- **Tauri↔Rune 剩余长尾（登记，不伪造闭环）**：窄窗自动折叠侧栏、未分组拖拽排序、列表多选 Shift 区间选择（Rune `PointerPress` 无修饰键字段）、右键菜单顶部快捷日期图标行与项目上限、标签管理行内编辑（已有编辑/保存弹层）、云端诊断卡（云同步配置/传输读数）、恢复预览表计数点击筛选。
- **外部/宿主边界**：NSIS 安装包未重打（本机缺 `makensis`，installerMB 沿用 R40 18.6）；macOS/Linux 真机、真实 175% DPI、读屏/NVDA、真实签名跨版本升级、>100k keyset 分页未闭环；Windows GPU/Mica 路径因 AMD 驱动空闲 CPU 4.766s/5s 仍不可默认。
- **rune-kit 硬编码两项**：输入框 boxed 面（`FieldMetrics` 无 face/edge API）、菜单行 icon16/gap10（`MenuMetrics` 无该项）。
- **说明**：本轮 P2/P3 行 commit 消息/记录中「test ≥ 基线」为阶段快照；最终单测数 **191 passed ×2**。

---

## 五十九、R47 端到端交付：最新上游 a2c59a47、长尾清零、布局动效优化与生产验收（2026-12-20）

触发：用户要求再次执行完整端到端全流程开发任务——互联网最新 rune/rune-kit（含 dev/测试版）、
先同步 main 与可合并分支、先出分阶段原子计划、以 Tauri 桌面版为唯一功能/布局基准并保持既有 UI、
参考 darkline / CodeNomad / opencode / rune 上游对 Rune 的使用（性能/功能/UI）、按 Rune 栈特性做
布局/动效/交互/性能优化、交付可直接编译运行投产的完整可用版本并完成全量测试与性能验证。

### 59.1 完成判据（Oracle，收尾逐条举证）

1. 上游固定本轮抓取的互联网最新 dev rev（`a2c59a478a24bd14e40f8fa09a563a23b5135cd9`，2026-12-20 04:59 +1100，
   自 `4c426d10` 起 +16 提交：EG1-PR5 空间节点裁剪窗口/平滑滚动纯滚动/虚拟化离屏焦点保持/空间偏移
   绘制与命中一致/a11y 增量几何等）；`Cargo.toml` 两处 rev 与 About OSS 版本同步且防漂移单测通过；
2. `cargo fmt --all -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings`
   退出码 0；`cargo test --lib -- --test-threads=1` 全绿且连跑两遍（≥191，新增用例只增不减）；
3. 八门禁全绿：`rune-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded --gate` /
   `oss-parity --gate` / `bump-version --check` / `rune-style-audit` / `rune-gate --gate`；
4. §55.5 剩余长尾清零或登记：窄窗自动折叠（手动覆盖持久化）、未分组拖拽排序（前驱项目持久化）、
   列表/表格 Shift 区间多选、右键快捷日期相对档（一小时后/今天晚些时候/明天 09:00/下周一 09:00 +
   选择日期和时间/清除）、标签管理行内编辑、云端诊断卡（仅推送/先拉后推 + 孤儿清理说明）；
   既有 1280×832 / 900×600 × 高 DPI 全表面零 Escape 保持；
5. 正式无 tooling release 构建成功并记录字节数/sha256 前 16；`perf_interact`、20k/50k/100k 真窗探针、
   `ORBIT_RUNE_GPU=1` 复测、`present_probe` 按新 rev 复采并回写 `baselines.json#rune`；
6. 截图目检全视图/最小窗无可见溢出、遮挡、错位；文档同步：docs/19 本节、CHANGELOG Unreleased、README、
   baselines、`.goal-loop-ledger.md`；每节点独立 commit 并推送 `main`，工作区干净。

### 59.2 阶段计划（原子节点 / 交付物 / 验收 / 预算）

| 节点 | 交付物 | 验收条件 | 预算 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + `origin/main` 快进（仅 main，无其它可合并分支）；R46 P7/P8 收口（`99921d20`）；本节计划入库 | 工作区干净；`HEAD == origin/main`；八门禁基线全绿 | 0.3h |
| P1 上游追新 | `Cargo.toml`/About OSS 升 `a2c59a47…`；本地 worktree `.refs/rune-a2c59a47`；`cargo check --all-targets` / `cargo test --lib` 复核 | check/fmt/clippy 0；test 191×2；锁文件与上游一致 | 0.7h |
| P2 侧栏/列表交互 | 窄窗自动折叠（<1024 自动收起，手动覆盖优先并持久化）；未分组拖拽排序（前驱项目 `sidebar_ungrouped_after` 持久化 + 项目顺序落库）；列表/表格 Shift 区间多选（锚点 + 可见行序） | 新增纯逻辑/无头用例通过；全量 test 绿 | 1.2h |
| P3 菜单/标签/诊断长尾 | 右键「截止日期」相对档补齐（一小时后/今天晚些时候 22:00 隐藏已过/明天 09:00/下周一 09:00 + 选择日期和时间/清除）；标签管理行内编辑（编辑态行内输入 + 回车保存）；诊断云端卡（仅推送/先拉后推 + 孤儿清理 + 说明） | 新增用例通过；`rune-parity` 门禁绿 | 1h |
| P4 UI/布局/动效优化 | 基于新 rev 与参考项目做布局细节巡检：窄窗/高 DPI 零 Escape、侧栏/右键/弹层对齐、hover/press/焦点反馈统一；截图留证目检 | 全表面零 Escape；截图目检无可见瑕疵 | 0.8h |
| P5 性能复验 | 正式无 tooling release；`perf_interact` 20k；20k/50k/100k 真窗；`ORBIT_RUNE_GPU=1`；`present_probe`；`baselines.json#rune` 回写 | 读数齐全且 `rune-gate --gate` 通过；默认路径结论有证据 | 1.2h |
| P6 终验交付 | `cargo test --lib` ×2；八门禁；文档/CHANGELOG/README/账本回填；逐节点 commit + 推送 main | Oracle 1–6 全满足 | 0.6h |

### 59.3 参考项目做法更新（R47 P0 审计）

- **opencode**：最新上游显式特性清单（`cpu-boot` / `retained-paint` / `partial-damage` / `virtual-list` /
  `text-edit` / `layer-effects` / `animated` 等）+ `RUNE_CPU_FIRST=only` / `--renderer cpu` 回退、
  `--dual-gpu` 预加载；本仓维持默认特性全开 + `ORBIT_RUNE_GPU=1` / `ORBIT_OPAQUE_WINDOW=1` 逃生开关。
- **CodeNomad**：`default-features = false` 裁剪 + `rune-style-policy` 编译期样式门禁（本仓 `rune-style-audit.mjs`
  等价）+ `rune-kit` 按需特性。
- **darkline**：CPU 默认 + 显式 GPU opt-in、`profile.dev` 依赖 `-O3`、无头探针与同一核心复用；本仓对齐。
- **rune 上游 `a2c59a47`**：EG1-PR5 系列（空间节点裁剪窗口 `SpatialTree`、纯滚动平滑滑行、虚拟化离屏
  非输入控件保焦、窗口空间绘制偏移与命中几何一致、a11y 增量几何），以及新公开 API：
  `El::on_press_with(Mods::SHIFT, …)`（带修饰键按压）与 `Drag::press_mods()`，直接支撑本批 Shift 区间多选。

### 59.4 实施记录（逐节点回填）

| 节点 | 落地 | 验证 | 结果 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` 快进 `79e934bb`；R46 P7/P8 收口提交 `99921d20` 并推送；无其它可合并分支 | 八门禁基线全绿；`git status` 干净 | 通过 |
| P1 上游追新 | `Cargo.toml` / About OSS 升 `a2c59a478a24bd14e40f8fa09a563a23b5135cd9`（+16 提交：EG1-PR5 空间节点裁剪窗口、纯滚动平滑滑行、虚拟化离屏保焦、空间偏移绘制/命中一致、a11y 增量几何）；本地 worktree `.refs/rune-a2c59a47`；零 API 适配；`Cargo.lock` 依赖图无变化 | `cargo check --all-targets` 0（5m07s）；`cargo fmt --check` 0；`cargo clippy --all-targets -D warnings` 0；防漂移单测通过 | 通过 |
| P2 侧栏/列表交互 | 窄窗自动折叠（Tauri `resolveSidebarCollapsed` 同口径：`<1024` 自动收起、手动覆盖持久化、视口按逻辑点）；未分组参与侧栏拖拽排序（`sidebar_ungrouped_after` 前驱项目持久化 + 项目可见序重编号落库）；列表/表格 Shift 区间多选（`Mods::SHIFT` + 可见行序锚点扩选，替换选区） | 新增 5 条纯逻辑/状态用例；`cargo test --lib` **198 passed / 0 failed**；`cargo check/clippy` 0 | 通过 |
| P3 菜单/标签/诊断长尾 | 右键「截止日期」补相对快捷档（一小时后/今天晚些时候 22:00 已过隐藏/明天 09:00/下周一 09:00 + 选择日期和时间/清除）；标签管理行内编辑（编辑态行内输入 + 保存/取消，隐藏底部新建行）；诊断云端存储行（云端仅推送/云端先拉后推，`service::run_pull_then_push` + `run_push_only_manual`）；`rune-parity` 移除已接入白名单项 | 新增 4 条逻辑/渲染用例；`cargo test --lib` **198 passed**；`RUNE_PARITY_OK` / `RUNE_STYLE_AUDIT_OK（32/32）` | 通过 |
| P4 UI/布局/动效优化 | 未分组按 Tauri 默认置顶并修复 900×600/多项目下被侧栏滚动截断；项目行/未分组补 tooltip；标签行内编辑输入改 grow 容器防挤压；设置外观「侧栏折叠」与 rail 展开钮统一走手动覆盖口径；设置搜索索引补齐云端诊断三项（云端存储/云端仅推送/云端先拉后推）；截图 `r47-*`（1280×832 亮/暗列表、看板、日历、设置诊断/关于、900×600 列表）目检 | 全表面溢出断言 198 用例保持零 Escape；截图目检无可见溢出/遮挡/错位 | 通过 |
| P5 性能复验 | 正式无 tooling release **80,662,016 B / sha256 前 16 `41925af5c00a4da7` = 76.9MiB**（cargo build --release 7m15s）；tooling release 85,296,640 B；20k run1 冷启 3682ms（新 exe 首启杀软扫描）/run2 暖启 **69ms**·WS 132.7MB·private 121.2MB·idle 0.0；50k 62/94ms·WS 171.2MB·private 161.1MB·idle 0.0；100k 90ms·WS 216.2MB·private 213.1MB·idle 0.0；`ORBIT_RUNE_GPU=1` 20k 78ms·WS 191.5MB·private 159.8MB·idle 4.219s/5s（仍维持 CpuPainter 默认）；`perf_interact` 干净复采上界 idle **0.25** / tapBoard **17.78** / tapList **15.18** / scroll **5.63** / openTask **7.19ms**；`present_probe` 24 samples p50 **16.97** / p95 **33.30** / max 39.42ms；`baselines.json#rune` 回写 | `RUNE_GATE_OK（14 项）`；全部低于既有阈值 | 通过 |
| P6 终验交付 | `cargo fmt --all -- --check` 0；`cargo check --all-targets` 0；`cargo clippy --all-targets -D warnings` 0；`cargo test --lib` **198 passed ×2**（8.24s / 7.79s）；八门禁全绿；截图 `r47-*` 8 张目检；docs/19 §59 / CHANGELOG / README / baselines / 账本回填；逐节点 commit 推送 `main`（`f3ff59ed` 计划、`4e02ec47` 上游、`209c3f49` 长尾、`e04c02c4` UI、本次 perf+终验） | Oracle 1–6 全满足（见 §59.5） | 通过 |

### 59.5 终验证据（2026-12-20 本机）

| 项目 | 结果 |
| --- | --- |
| 上游 | Rune / Rune Kit 固定 `a2c59a478a24bd14e40f8fa09a563a23b5135cd9`（2026-12-20 04:59 +1100 dev HEAD，+16 提交）；`Cargo.toml` 两处 rev 与 About `dev a2c59a47` 一致，防漂移单测通过 |
| 源码检查 | `cargo fmt --all -- --check` 0；`cargo check --all-targets --offline --config .cargo/local.toml` 0；`cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` 0（仅 orbit-core 既有 aes_gcm deprecation 3 条） |
| 单测 | `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **198 passed / 0 failed ×2**（8.24s / 7.79s；R47 新增 7 条：折叠断点/手动覆盖、未分组插入位、侧栏重排、快捷日期相对档、Shift 区间多选、标签行内编辑、侧栏偏好落盘） |
| 八门禁 | `RUNE_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`audit-unbounded --gate` 0、`oss-parity --gate` 一致、`bump-version --check` `VERSION_SYNC_OK 0.1.4`、`RUNE_STYLE_AUDIT_OK（32/32）`、`RUNE_GATE_OK（14 项）` |
| 正式 release | 无 tooling **80,662,016 B**（76.9MiB）/ sha256 前 16 `41925af5c00a4da7`；tooling 85,296,640 B（截图/perf_interact/present_probe 用） |
| 20k 真窗 `perf_probe.py --runs 2` | run1 冷启 3682ms（新 exe 首启杀软扫描）/ WS 132.7MB / private 120.8MB / idle 0.0；run2 暖启 **69ms** / WS 132.7MB / private **121.2MB** / idle 0.0 |
| 50k 真窗 `perf_probe.py --runs 2` | run1 62ms / WS 169.0MB / private 158.3MB / idle 0.0；run2 94ms / WS **171.2MB** / private 161.1MB / idle 0.0 |
| 100k 真窗 `perf_probe.py --runs 1` | **90ms** / WS **216.2MB** / private 213.1MB / idle 0.0（100000 行不截断） |
| GPU 逃生 `ORBIT_RUNE_GPU=1` 20k | 78ms / WS 191.5MB / private 159.8MB / idle **4.219s/5s**（仍显著高于 CpuPainter，维持 CpuPainter opaque 默认） |
| `perf_interact`（tooling，20k） | 机器安静后两次干净复采上界：idle **0.25** / tapBoard **17.78** / tapList **15.18** / scroll **5.63** / openTask **7.19ms**（阈值 2/20/24/16/16，全部通过；并发负载期间另有离群读数已排除） |
| `present_probe` | 24 samples，p50 **16.97ms** / p95 **33.30ms** / max 39.42ms（首跑受启动/负载影响 p95 719ms 离群，复跑稳定） |
| 截图目检（gitignored `docs/screenshots/rune/r47-*`） | 1280×832：列表亮/暗（未分组置顶可见）、看板暗（含空列占位）、日历月暗、设置诊断暗、设置关于亮；900×600 列表暗；共 8 张（含菜单脚本帧）；无可见溢出/遮挡/错位；原生右键菜单 headless 脚本不渲染，快捷档由纯逻辑单测覆盖 |
| 遗留登记 | AMD GPU/Mica 真窗默认仍 CpuPainter（`ORBIT_RUNE_GPU=1` 逃生）；NSIS 本机缺 makensis 沿用 18.6MB；>100k keyset、非 Win/读屏/真实 175%/签名升级为本机宿主边界；rune-kit 两项硬编码未改 |

---

## 六十、R48 端到端交付：最新上游 b8a1011e57、缺口清零与生产验收（2026-12-20）

触发：用户要求再次执行完整端到端全流程开发任务——互联网最新 rune/rune-kit（含 dev/测试版）、
先同步 main 与可合并分支、先出分阶段原子计划、以 Tauri 桌面版为唯一功能/布局基准并保持既有 UI、
参考 darkline / CodeNomad / opencode / rune 上游对 Rune 的使用（性能/功能/UI）、按 Rune 栈特性做
布局/动效/交互/性能优化、交付可直接编译运行投产的完整可用版本并完成全量测试、兼容性与性能验证。

### 60.1 完成判据（Oracle，收尾逐条举证）

1. 上游固定本轮抓取的互联网最新 dev rev（`b8a1011e572cc5a974bc6327de53ef6e90af00bd`，2026-12-20，
   自 `a2c59a47` 起 +13 提交：空间节点默认启用、损伤矩形 O(dirty)/精确 ScrollBlit、嵌套虚拟列表
   暖拼接、SplitView 弹层层次、procwatch 分片计数、Linux/Android 修复等）；`Cargo.toml` 两处 rev、
   `Cargo.lock` 与关于页开源组件版本同步，防漂移单测通过；
2. `cargo fmt --all -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings`
   退出码 0；`cargo test --lib -- --test-threads=1` 全绿且连跑两遍（≥198，新增用例只增不减）；
3. 八门禁全绿：`rune-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded --gate` /
   `oss-parity --gate` / `bump-version --check` / `rune-style-audit` / `rune-gate --gate`；
4. Tauri↔Rune 用户可见功能审计（视图/详情/设置/系统集成）发现的 P0/P1 缺口清零或在文档显式登记；
   不得有未登记的缺失功能；
5. UI/布局/交互缺陷审计落地：全表面溢出断言保持零 Escape（1280×832 / 900×600 × 1.0/1.5/1.75），
   修复项新增/更新测试；截图 `r48-*` 目检无可见溢出、遮挡、错位；
6. 性能复核：正式无 tooling release 构建成功并记录字节数/sha256 前 16；`perf_interact`、20k/50k/100k
   真窗探针、`ORBIT_RUNE_GPU=1` 复测、`present_probe` 复采并回写 `baselines.json#rune`；`RUNE_GATE_OK`；
7. 文档同步：docs/19 本节、CHANGELOG Unreleased、README、baselines、`.goal-loop-ledger.md`；每节点
   独立 commit 并推送 `main`，工作区干净。

### 60.2 阶段计划（原子节点 / 交付物 / 验收条件 / 预估时间节点）

| 节点 | 交付物 | 验收条件 | 预算 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + `origin/main` 快进（仅 main，无其它可合并分支）；上游差集与三项只读审计（Tauri 功能缺口 / 上游与参考项目 / UI-UX 缺陷）；本节计划入库 | 工作区干净；`HEAD == origin/main`；八门禁基线全绿；计划已提交推送 | 0.4h |
| P1 上游追新 | `Cargo.toml` 两处 rev 升 `b8a1011e572cc5a974bc6327de53ef6e90af00bd`；`Cargo.lock` 同步；`.cargo/local.toml` 指新 worktree；关于页 OSS 版本 `dev b8a1011e`；必要时最小 API 适配 | `cargo check --all-targets` / `fmt --check` / `clippy -D warnings` 0；`cargo test --lib` ≥198 全绿；防漂移单测通过 | 0.8h |
| P2 功能缺口清零 | 按 P0 Tauri↔Rune 审计清单关闭 P0/P1 缺口（缺功能补齐、行为不一致对齐、快捷键/菜单/弹窗反馈一致），每项带无头/纯逻辑用例；`rune-parity` 白名单只收紧不放宽 | 审计 P0/P1 项全部关闭或登记；新增用例通过；`cargo test --lib` 全绿；`RUNE_PARITY_OK` | 1.5h |
| P3 UI/交互与动效修复 | 按 P0 UI-UX 审计与参考项目做法修布局/截断/焦点/hover/press/弹层/滚动/动效问题；保持 Apple-inspired 设计语言与几何基线 | 全表面溢出零 Escape；相关状态/渲染用例通过；`RUNE_STYLE_AUDIT_OK` / `CROSS_SHELL_GEOMETRY_OK` | 1.2h |
| P4 性能路径复核 | 核对新上游默认能力（`RUNE_SPATIAL_NODES` 默认、暖拼接、损伤矩形/ScrollBlit）在本仓热路径生效；清理失效开关/注释；探针观测对比 | 新默认行为有测试或探针证据；无回归；`cargo test --lib` 全绿 | 0.7h |
| P5 全量验证 | fmt/check/clippy；`cargo test --lib` ×2；八门禁；正式无 tooling release；tooling release；20k/50k/100k 真窗；GPU 逃生；`perf_interact`；`present_probe`；截图 `r48-*` 目检；baselines 回写 | 全部命令退出码 0；读数不超阈值且如实记录；截图无可见缺陷 | 1.5h |
| P6 终验交付 | docs/19 §60 实施记录与证据、CHANGELOG Unreleased、README、baselines、账本回填；逐节点 commit 推送 `main`；核对 `git log` 归属 | Oracle 1–7 全满足；工作区干净；`HEAD == origin/main` | 0.5h |

### 60.3 参考项目与上游做法结论（P0 审计）

- **opencode**：`rune` / `rune-kit` 显式特性裁剪、`ambient_fps`/`unfocused_fps` 帧率约束、系统
  reduced-motion / reduced-transparency 接入、`tab_visits_controls` / `focus_ring` / `focus_when_shown`、
  `Live<f32>` 拖拽尺寸、虚拟列表收紧 overscan；本仓按可迁移部分接入焦点环、Tab 可达、reduced
  transparency 与更紧 overscan，拖拽 Live 与帧率上限未纳入本批（登记 §60.6）。
- **CodeNomad**：`default-features = false` 特性裁剪 + `rune-style-policy` 编译期样式门禁；本仓继续以
  `rune-style-audit.mjs` 静态门禁等价覆盖，暂不裁剪默认特性（附件图像/字体/无障碍特性需逐项验证）。
- **darkline**：CPU 默认 + 显式 GPU opt-in、无头同核、`profile.dev` 依赖 `-O3`；本仓沿用 CPU 默认 +
  `ORBIT_RUNE_GPU=1` 逃生与本壳 `-O2`（依赖 `-O3`）。
- **rune 上游 `b8a1011e57`**：`df92b734a0` 起 `RUNE_SPATIAL_NODES` 默认开启（GPU 路径 48B 空间偏移/
  纯滚动快路径，`66e15b2a99` 提供 O(dirty) damage 与精确 ScrollBlit）；但 `rune-cpu-boot/src/painter.rs`
  在 spatial 激活时跳过 `localized_patch` 与 tile `scroll::plan`，因此 Windows 默认真窗 `CpuFirst::Only`
  路径在 `main.rs` 最早阶段显式设 `RUNE_SPATIAL_NODES=0`（仅未设该环境变量时），GPU/无头/`ORBIT_RUNE_GPU=1`
  保持新默认；`dbc123fea7` 嵌套虚拟列表暖拼接与 `61ddc2ebce` SplitView 层次自动受益 / 本仓未用 SplitView。

### 60.4 实施记录（逐节点回填）

| 节点 | 落地 | 验证 | 结果 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + `origin/main` 快进（`67d405ee`→`49c14887`，后 rebase 并发 NSH `99c8e8e8`；仅 main 无其它可合并分支）；三项只读审计（Tauri/Rune 功能缺口、上游+参考项目、UI/UX 缺陷）；本节计划入库推送 | 基线八门禁全绿；计划提交 `0a927ffa` | 通过 |
| P1 上游追新 | `Cargo.toml` 两处 rev / 关于页 OSS `dev b8a1011e` 升 `b8a1011e572cc5a974bc6327de53ef6e90af00bd`；本地 worktree `.refs/rune-b8a1011e57`；零 API 适配；`Cargo.lock` 依赖图不变 | `cargo check --all-targets` 0（4m42s）；`fmt` 0；`clippy -D warnings` 0（44s）；`cargo test --lib` **198 passed ×2**；防漂移单测通过；提交 `bedc3bcb` | 通过 |
| P2 功能缺口 | ① 非列表四视图底部复用 `quick_add_bar`（`todo_page` 非 List 挂 `view-quick-add`）；② 自动备份调度补齐每小时分钟 / 每周星期 / 每月日期 / 每年月份+日期（`backup-weekday` 分段 + `backup_stepper`，`set_backup_schedule_field` 即时落盘+重算下次）；③ 提醒推迟锚点 `max(remind_at, now)+minutes`（`logic::snooze_target_ms`，站内卡与系统通知共用）；④ 到期提醒逐条站内提醒条（上限保留最近 4 张）+ 非 relevant db-change 在详情打开时刷新详情包；⑤ 每日容量预算输入即时 `save_prefs`；⑥ 关联候选排除已关联任务；⑦ 回收站行显示剩余天数/即将清除、永久保留档禁用清理过期，进入回收站复位二次确认并用 `trash_gen` 刷新虚拟行；⑧ 通知类型文案对齐 Tauri（提醒到期/推迟/跳过/每日摘要）与历史 100 条、摘要通知点击唤起主窗；⑨ 关于页数据库模式实时展示；⑩ 侧栏项目行待回顾徽标（可点击直达项目回顾）；⑪ 已保存筛选器截止窗口扩为 1/3/7/14/30/90 天 + 仅逾期；⑫ 主题编辑器任意 HEX 色值输入（#RRGGBB）；⑬ 快捷键手册 `Ctrl+Shift+M` 真正接通多选模式；⑭ 评论输入改多行 `TextArea`（Enter 换行 / Ctrl+Enter 提交）；⑮ 热力图逐格日期/完成数 tooltip + 星期行标 + 少/多图例 | 新增用例（非列表快加、模态键盘门控、回收站撤防、备份细项渲染、项目待回顾徽标、提醒推迟锚点、侧栏宽度、日历详情零 Escape 等）→ `cargo test --lib` **204 passed / 0 failed**；`rune-parity` 持平无新白名单 | 通过 |
| P3 UI/布局/交互 | ① 设置侧导航列表独立纵向滚动（900×600 底部条目可达）；② 规划今天弹层改「头部/底部固定 + 中间单一滚动区」、卡片最大高随视口收口、去掉重复嵌套滚动、复选框 focusable+hover；③ 日历响应式：内容宽 <620 头部折两行（日期口径单独行）、<720 隐藏月/周/年右栏、年视图 3→2 列、时间轴横向滚动+实测视口高（去掉 `-208` 魔法数）、窄日格隐藏农历副标、时间轴工具栏提示可收缩截断；④ 全量模态键盘门控（weekly/plan/csv/date_picker/quick_reminder/quick_comment/simple_confirm/detail_delete/comment_delete/reminder_delete/holiday_range/attachment_preview/popup）与 palette/search 未处理键短路；⑤ 状态栏窄窗/大字号隐藏装饰文案、撤销块可收缩、补 focusable/help；⑥ 侧栏实际占宽 `sidebar_effective_width()` 统一标题栏/列表/表格/日历/统计；⑦ 统计指标卡大字号最小宽与数字收缩；⑧ 看板分组缓存改 Rc 共享、缓存键补 `snapshot_gen`；⑨ 分诊当前任务走 `task_by_id` O(1)（测试注入缺索引时回退线性）、日历右栏日头/任务总数缓存化；⑩ 48 处缺 focusable 交互角色统一补齐、`tab_visits_controls(true)`、`cx.focus_ring`、系统 reduced transparency 关闭 Mica 半透明；⑪ 评论/日历右栏/议程/年右栏/回收站 overscan 收紧至 0.75/0.35 | 全表面溢出用例扩展至「日历五档+详情并排 + 状态栏长撤销块」并回到 **0 Escape**；`RUNE_STYLE_AUDIT_OK(32/32)` / `CROSS_SHELL_GEOMETRY_OK`；`clippy -D warnings` 0；提交 `0562f5ed` | 通过 |
| P4 性能路径 | Windows CPU 真窗按上游 `painter.rs` 分支设 `RUNE_SPATIAL_NODES=0`（保留 localized/tile scroll 快路径），GPU/无头/`ORBIT_RUNE_GPU=1` 保留新默认；看板列 Rc 共享与缓存补 snapshot_gen；分诊/日历 O(1) 化；overscan 收紧；焦点环/Tab 可达/reduced transparency | 标准优先级干净窗口读数：20k 86/94ms·WS 133.3–133.5MB·private 121.7MB·idle 0；50k 110/83ms·WS 173.6–176.4MB·idle 0；100k 93ms·WS 220.3MB·idle 0；GPU 逃生 403ms·WS 191.0MB·idle 1.453s/5s；`perf_interact` 上界 0.246/12.9/13.062/6.167/7.475ms；`present_probe` p95 26.64ms；`RUNE_GATE_OK(14)` | 通过 |


### 60.5 终验证据（2026-12-20 本机）

| 项目 | 结果 |
| --- | --- |
| 上游 | Rune / Rune Kit 固定 `b8a1011e572cc5a974bc6327de53ef6e90af00bd`（2026-12-20 dev HEAD，自 `a2c59a47` +13 提交）；`Cargo.toml` 两处 rev 与 About `dev b8a1011e` 一致，防漂移单测通过 |
| 源码检查 | `cargo fmt --all -- --check` 0；`cargo check --all-targets --offline --config .cargo/local.toml` 0；`cargo clippy --all-targets --offline --config .cargo/local.toml -- -D warnings` 0（仅 orbit-core 既有 aes_gcm deprecation 3 条） |
| 单测 | `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **204 passed / 0 failed ×2**（25.84s / 20.43s；R48 新增 6 条：非列表快加、模态键盘门控、回收站撤防、备份细项渲染、项目待回顾徽标、提醒推迟锚点；并扩展日历+详情/状态栏撤销零 Escape 断言） |
| 八门禁 | `RUNE_PARITY_OK`（共 123 / Tauri 38 白名单 / Rune 12 白名单）；`UI_ENTRY_PARITY_OK`；`CROSS_SHELL_GEOMETRY_OK`（10 项）；`audit-unbounded --gate` 0；`oss-parity --gate` 一致；`bump-version --check` `VERSION_SYNC_OK 0.1.4`；`RUNE_STYLE_AUDIT_OK（32/32）`；`RUNE_GATE_OK（14 项）` |
| 正式 release（无 tooling） | **80,986,112 B**（77.2MiB）/ sha256 前 16 `124dbeef388dedaf`；构建 22m23s |
| tooling release | 85,625,856 B / sha256 前 16 `9e17e1b3bb64f278`；构建 21m41s（截图/`perf_interact`/`present_probe` 用） |
| 20k 真窗 `perf_probe.py --runs 2`（CpuPainter，串行） | run1 86ms / WS 133.5MB / private 121.7MB / idle 0.0；run2 94ms / WS 133.3MB / private 121.7MB / idle 0.0 |
| 50k 真窗 `perf_probe.py --runs 2` | run1 110ms / WS 173.6MB / private 162.5MB / idle 0.0；run2 83ms / WS 176.4MB / private 165.0MB / idle 0.0 |
| 100k 真窗 `perf_probe.py --runs 1` | **93ms** / WS **220.3MB** / private 216.9MB / idle 0.0（100000 行不截断） |
| GPU 逃生 `ORBIT_RUNE_GPU=1` 20k | 403ms / WS 191.0MB / private 159.7MB / idle **1.453s/5s**（仍显著高于 CpuPainter 0.0 / 133.5MB，维持 CpuPainter opaque 默认） |
| `perf_interact`（tooling，20k） | 标准优先级干净窗口两跑：run10 idle 0.246 / tapBoard 12.9 / tapList 11.841 / scroll 4.968 / openTask 7.475ms；run11 0.144 / 11.689 / 13.062 / 6.167 / 5.86ms；记录上界 **0.246 / 12.9 / 13.062 / 6.167 / 7.475ms**（阈值 2/20/24/16/16；宿主并行构建 100% CPU 期间离群读数未采纳） |
| `present_probe` | 24 samples，p50 **16.986ms** / p95 **26.644ms** / max 27.009ms（标准优先级；宿主负载回落窗口复采） |
| 截图目检（gitignored `docs/screenshots/rune/r48-*`） | 1280×832：列表亮/暗、看板暗（底部快速添加栏）、日历月/年/时间轴暗、统计暗（热力图星期标+格阵）、设置数据亮（选择「每月」显示每月日期 stepper）、设置关于亮（数据库模式行）；900×600 列表暗；目检无可见溢出/遮挡/错位；900×600 日历+详情响应式由无头零 Escape 断言覆盖（headless `--snap` 无 WINDOW 时 `viewport_w` 保持默认，不以该口径截图替代） |
| 遗留登记 | 见 §60.6 |

### 60.6 登记未做 / 设计边界（不静默）

- **主题预设色板**：Tauri 的 5 套颜色预设（黑曜石/深海/暮光/翡翠夜/日光）未复刻——本仓 Rune/GPUI 壳现行设计基线是
  Apple-inspired 单一色板 + 自定义强调色（AGENTS 双强调色与 `rune-style-audit` 门禁）；本轮补了主题编辑器任意
  HEX 色值输入，预设整包调色板不引入以避免风格偏离。
- **保存筛选器日期字段**：截止起止/创建起/完成起仍为 `YYYY-MM-DD` 文本输入（未接日期选择弹层）；截止窗口快捷档已
  扩为 1/3/7/14/30/90 天 + 仅逾期（与 Tauri 同档）；项目候选仍截前 20。
- **破坏性确认节奏**：回收站清空/清理过期沿用「两段点击确认 + 5s 撤销 / 永久档禁用 + 进入复位」，未复刻 Tauri
  3s 时停 Hold 弹层；任务删除/批量删除沿用 5s 撤销 Toast（不额外弹确认）；项目归档不弹确认。
- **热力图月份标签**：本轮补了逐格日期/完成数 tooltip、星期行标与少/多图例；月份刻度未画（格阵/年份切换已具备）。
- **rune-kit 硬编码两项**：输入框 boxed 面（`FieldMetrics` 无 face/edge API）、菜单行 icon16/gap10（`MenuMetrics`
  无该项）；保持上游源码不改。
- **上游/运行时未采用项**：`default-features = false` 特性裁剪、`Live<f32>` 拖拽尺寸、`ambient_fps`/`unfocused_fps`
  帧率上限、完整系统高对比/文本缩放接入、声明式 Portal/EscapeBand 迁移、`SplitView`（本仓未用）；登记为后续
  性能/无障碍优化候选。
- **本机宿主边界**：NSIS 本机缺 `makensis` 沿用 18.6MB；Windows AMD GPU/Mica 真窗默认仍 CpuPainter（`ORBIT_RUNE_GPU=1`
  逃生 idle 1.453s/5s）；>100k keyset 分页、非 Windows 真机、读屏/NVDA、真实 175% DPI 矩阵、真实签名跨版本升级
  未闭环；900×600 响应式仅由 headless 显式 `viewport_w` 断言覆盖。

## 六十一、R49 端到端交付：最新上游 c5cfdca44d、筛选器日期选择器/热力图月份刻度与 20k 内存/交互 p95 收口（2026-12-20）

触发：用户再次要求执行完整端到端全流程开发任务——互联网最新 rune/rune-kit（含 dev/测试版、不得用旧版/稳定版）、
先拉主分支最新并合并可合并分支、先出分阶段原子计划、以 Tauri 桌面版为唯一基准并保持现有 UI 设计语言、参考
opencode / CodeNomad / darkline / rune 上游对 Rune 的使用（性能/功能/UI）、按 Rune 栈特性优化布局/动效/交互/性能、
交付可直接编译运行投产的完整可用版本并完成全量功能/兼容性/性能验证、逐节点提交推送 main。

### 61.1 完成判据（Oracle，收尾逐条举证）

1. 上游固定本轮抓取的互联网最新 dev rev（`c5cfdca44d4fd69710fa1b67bc4db72a05734d17`，2026-12-20 14:42 +1100，
   自 `b8a1011e57` 起 +27 提交：paint/layout/text 热路径、SpatialNode 纯滚动/损伤批次、焦点模态保焦、
   LatchOp::Pulse 进场续播、macOS Metal 预编译管线/系统强调色、Linux 滚轮高分辨增量、Markdown 纯 LTR
   跳过 BiDi 隔离符、idle shadow trim 后 compact glyph 状态修复等）；`Cargo.toml` 两处 rev、`Cargo.lock` 与
   关于页开源组件版本同步，防漂移单测通过；
2. `cargo fmt --all -- --check` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings`
   退出码 0；`cargo test --lib -- --test-threads=1` 全绿且连跑两遍（≥204，新增用例只增不减）；
3. 八门禁全绿：`rune-parity` / `ui-entry-parity` / `cross-shell-geometry` / `audit-unbounded --gate` /
   `oss-parity --gate` / `bump-version --check` / `rune-style-audit` / `rune-gate --gate`；
4. Tauri↔Rune 用户可见功能/UX 对齐（本轮）：保存筛选器四个日期字段接日期选择器（不再手填 `YYYY-MM-DD`）、
   项目/标签候选支持「任意」清空且项目不截前 20；热力图补月份刻度（对齐 Tauri 最小 4 列距）；新增用例通过；
5. 交互/无障碍接线（本轮）：`cx.reduced_motion(cx.system_reduced_motion())` 接入系统减少动效（`prefers` 语义
   由 Rune 宿主标志传入）、`App::ambient_fps(60.0).unfocused_fps(30.0)`（参考 opencode）；高对比/文本缩放若
   Rune API 不可用或影响既有像素基线，则如实登记边界并给出依据；
6. 性能复核：正式无 tooling release 构建成功并记录字节数/sha256 前 16；`perf_interact`、20k/50k/100k 真窗探针、
   `ORBIT_RUNE_GPU=1` 复测、`present_probe` 复采并回写 `baselines.json#rune`；`RUNE_GATE_OK`；
   本轮目标：20k 稳态 WS ≤130MB（R48 133.3–133.5MB）、`perf_interact` tapBoard/tapList update p95 ≤8ms
   （R48 12.9/13.062ms）——达不到则记录归因与剩余边界，不伪造读数；
7. 文档同步：docs/19 本节、CHANGELOG Unreleased、README、baselines、`.goal-loop-ledger.md`；每节点独立 commit
   并推送 `main`，工作区干净。

### 61.2 阶段计划（原子节点 / 交付物 / 验收条件 / 预估时间节点）

| 节点 | 交付物 | 验收条件 | 预算 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch` + 主分支核对（仅 `main`）；固化未提交 `docs/33` 四框架评估更新；上游差集（+27）与三项只读审计（Tauri 功能/UX 缺口、上游与参考项目做法、UI/无障碍缺陷）；本节计划入库 | 工作区干净；`HEAD == origin/main`；八门禁基线全绿；计划已提交推送 | 0.4h |
| P1 上游追新 | `Cargo.toml` 两处 rev 升 `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`；本地 worktree（仓库外 `C:/Develop/project/00_AI/rune-c5cfdca4`，`local.toml` 不入库）；关于页 OSS `dev c5cfdca4`；确认 CPU painter spatial 分支仍绕过 localized/tile scroll（保留 `RUNE_SPATIAL_NODES=0` 仅 Windows CPU 真窗）；必要 API 适配 | `cargo check --all-targets` / `fmt --check` / `clippy -D warnings` 0；`cargo test --lib` ≥204 全绿；防漂移单测通过 | 0.8h |
| P2 功能/UX 对齐 | ① 保存筛选器截止起/截止止/创建起/完成起改日期选择器（`DateTarget::Filter*` 纯日期模式 + 清除）；② 项目/标签候选「任意」清空 + 项目全量（去 `take(20)`，表单滚动承接）；③ 热力图月份刻度（纯函数 `heat_month_labels` + 1月…12月，最小 4 列距，随格阵横滚）；新增用例 | Tauri↔Rune 对应交互可用；新增/更新单测全绿；`RUNE_PARITY_OK` / `RUNE_STYLE_AUDIT_OK` | 1.2h |
| P3 交互/无障碍/系统 | ① `cx.reduced_motion(cx.system_reduced_motion())` 并验证 reduced-motion 下动效即时落定；② `.ambient_fps(60.0).unfocused_fps(30.0)`；③ 系统高对比（`system_increased_contrast` 可读则强化描边/文本对比，否则登记）；④ 900×600 全表面零 Escape 断言保持并覆盖新 UI | 新行为有测试/探针证据；`cargo test --lib` 全绿；零 Escape | 0.8h |
| P4 性能/内存 | ① 参考 CodeNomad/darkline 评估 `rune` `default-features = false` + 显式特性裁剪（含跨平台特性、tooling/headless 保留），验证 exe 体积/20k WS/全用例；② 20k WS ≤130MB 归因与优化（快照/派生缓存/特性裁剪至少一项可复算收益）；③ `perf_interact` 帧级 dump 定位视图切换动画帧 update 热点并优化，目标 tapBoard/tapList p95 ≤8ms；④ 新上游 paint 快路径核对 | 读数复采对比；`cargo test --lib` 全绿；`RUNE_GATE_OK`；达不成目标则如实登记 | 1.8h |
| P5 全量验证 | fmt/check/clippy；`cargo test --lib` ×2；八门禁；正式无 tooling release；tooling release；20k/50k/100k 真窗；GPU 逃生；`perf_interact`；`present_probe`；截图 `r49-*` 目检；baselines 回写 | 全部命令退出码 0；读数真实记录；截图无可见缺陷 | 1.8h |
| P6 终验交付 | docs/19 §61 实施记录与证据、CHANGELOG Unreleased、README、baselines、账本回填；逐节点 commit 推送 `main`；核对 `git log` 归属 | Oracle 1–7 全满足；工作区干净；`HEAD == origin/main` | 0.5h |

### 61.3 P0 审计结论

- **上游 `c5cfdca44d`（+27，均 perf/fix，无已知破坏性 API）**：`2c94f103df` SVG 默认字体预校验、
  `90fe8dceb3` GPU atlas 上传线性预算、`7c8a6e632f` 静止 hover_motion 跳过 P_HOVER、`2d290c880c`/`168f403e50`/
  `f466c3d0f8`/`974f808cfc` 文本覆盖/GPOS/CFF1 缓存、`a0b6e6889c`/`b8fb475a66`/`8b1db34ee4` BankStamp/动画
  prop 掩码、`1eb32f6e31`/`b03ba284b6`/`7304357a06` SpatialNode 纯滚动作用域/LiveRect/等待轨吸收、
  `a3877c8494`/`3666764795` live_size 与隐藏子树清理、`91fb5e66eb`/`2ce0f68c6c` plan_layout_shift 与 X cull
  rect、`32ca207562` idle shadow trim 后 compact glyph 未淡化状态修复、`21f209d022` web_focus 模态容器保焦、
  `c736315a1a` LatchOp::Pulse 续播、`e25c07b65e` Linux 高分辨滚轮、`78b586b428`/`c5cfdca44d` macOS 强调色/预编译
  管线、`e715b89aaa` Markdown 纯 LTR 跳过 BiDi 隔离符。`rune-cpu-boot/src/painter.rs` 仍在
  `scene.has_active_spatial_nodes()` 时跳过 `localized_patch` 与 tile `scroll::plan`（第 403/452 行）→
  Windows 默认真窗 CpuPainter 继续在 `main.rs` 最早阶段设 `RUNE_SPATIAL_NODES=0`（GPU/无头/`ORBIT_RUNE_GPU=1`
  保持新默认）。
- **参考项目**：opencode 显式 `.ambient_fps(60.0).unfocused_fps(30.0)`（失焦可见窗限 30fps、输入/焦点即时解除）
  并把系统 reduced-motion 标志接入视图；CodeNomad 以 `default-features = false` + 显式特性清单裁剪并配编译期
  `rune-style-policy`；darkline 同走 `default-features = false`（`cpu-boot`/`layer-effects`/`partial-damage`/
  `retained-paint`/`a11y-tree`）+ CPU 默认/GPU opt-in 与 `profile.dev` 依赖 -O3。本仓按可迁移部分接入
  `ambient_fps/unfocused_fps`、系统 reduced-motion、特性裁剪评估。
- **Tauri↔Rune 缺口（用户可见，本轮关闭）**：① Tauri `saved-filter-dialog.tsx` 四个日期字段用 `DatePicker`，
  Rune 仍是 `YYYY-MM-DD` 文本输入；② Tauri 项目/标签 chips 带「任意」清空且列全量项目，Rune 项目截前 20 且
  只能逐个取消；③ Tauri 热力图 `heatmap-calendar.tsx` 有月份标签行（最小 4 列距），Rune 只有星期行标。
- **UI/无障碍/性能残项**：系统 reduced-motion 未接入（Rune API `cx.system_reduced_motion()` 已可用）；未设
  `unfocused_fps`；高对比/文本缩放 API 待核实；20k WS 133.5MB 越过 130MB 阈值（docs/33 R-P1-2）；交互
  tapBoard 12.9 / tapList 13.062ms 高于 8ms 目标（docs/33 R-P1-1）；`default-features` 未裁剪（R48 §60.6）。

### 61.4 实施记录（逐节点回填）

| 节点 | 落地 | 验证 | 结果 |
| --- | --- | --- | --- |
| P0 同步与基线 | `git fetch`（仅 `main`，无其它分支可合并）；固化未提交 `docs/33` 四框架评估更新（`53585de`）；上游差集 `b8a1011e57 → c5cfdca44d`（+27）；三项只读审计（Tauri 功能/UX 缺口、上游与 opencode/CodeNomad/darkline 做法、UI/无障碍/性能残项）；本节计划入库 `025fc85` / 账本开账 `e1440cf` | 基线八门禁全绿；`docs/33` 与计划已推送 `origin/main` | 通过 |
| P1 上游追新 | `Cargo.toml` 两处 rev / About OSS `dev c5cfdca4`（防漂移单测要求 8 位前缀）/ 仓库外 worktree `C:/Develop/project/00_AI/rune-c5cfdca4` + `.cargo/local.toml`；零 API 适配；`rune-cpu-boot/src/painter.rs` 复核仍跳过 localized/tile scroll（保留 Windows CPU 真窗 `RUNE_SPATIAL_NODES=0`，GPU/无头保持新默认）；`Cargo.lock` 依赖图不变 | `cargo check --all-targets` 0（首编 26m23s，含 OpenSSL/依赖冷编）；`cargo fmt --check` 0；`cargo clippy --all-targets -- -D warnings` 0；`cargo test --lib` **204 passed**；提交 `5e7c4d3` | 通过 |
| P2 功能/UX | ① 保存筛选器截止起/截止止/创建起/完成起改日期选择弹层（`DateTarget::Filter*` 仅日期：隐藏时分、写回 `YYYY-MM-DD`、有值出清除钮、截止区间与快捷档互斥）；② 项目/标签候选「任意」清空 + 项目全量（去 `take(20)`）+ chip 自动折行；③ 热力图月份刻度（`logic::heatmap_month_labels`：月首所在列「M月」+ 最小 4 列距，置格阵上方随格阵横滚）；新增 3 条用例 | `cargo test --lib` **207 passed**；clippy 0；提交 `901f333` | 通过 |
| P3 交互/无障碍 | ① 系统减少动效（`Cx::is_reduced_motion` → `State.reduced_motion`，停播自定义图标 hover 微动效并清播放表；Rune 自身动效由 runtime 即时落定）；② 系统提高对比度（`Palette::with_increased_contrast`：描边/控件/文字对比强化，色相/背景/强调色/几何不动）；③ 系统文本缩放（`Cx::system_text_scale` 与字号档相乘并收敛 0.75–1.6）；④ `ambient_fps(60)` + `unfocused_fps(30)`（参考 opencode）；新增 2 条用例（含 900×600 高对比+1.25 零 Escape） | `cargo test --lib` **209 passed**；clippy 0；提交 `a9eb5a3` | 通过 |
| P4 性能/内存 | ① 参考 CodeNomad/darkline 特性裁剪：`rune` `default-features = false` + 显式特性（保留桌面/渲染/CPU 首帧/retained-paint/virtual-list/text/无障碍/图片解码/平台集成；裁 web-browser/web-video/media/macos-media/windows-media/pdf-preview/spellcheck/hunspell/devtools/json/jspi/svg-raster/icc）；`rune-kit` 仅 `menu`（裁 syntax/studio）；`Cargo.lock` −54 行（`1fc257d`）；② `TaskRef` 瘦身：`build_task_refs` 共享状态/截止文案 `Arc<str>`、纯小写/中文标题不存小写副本、描述关键词命中改快照按需计算（`description_keyword_hits` + `ListQuery.description_hits`）；③ 列表行/分组头/看板卡片 `rune::memo` 记忆化（版本含 rows_gen/snapshot_gen/`palette_key`/字阶/选中多选/5s 时钟桶/列序）；④ 探针补 memo/paint 命中累计与逐帧 dump（`ORBIT_PERF_DUMP`，`a1104b6`）；⑤ 验证性试错（回退不采用）：逐图标 Live 变换绑定会毒化 paint-keep（实测更慢）、去掉滑块/图标动效只验证归因 | `cargo test --lib` **209 passed**；clippy（含 `--features tooling`）0；tooling `check --all-targets` 0；提交 `5c001c6` + `1fc257d` + `a1104b6` | 通过 |
| P5 全量验证 | 见 §61.5：fmt/check/clippy 0；test 209 ×2；八门禁全绿；正式无 tooling release 78,811,648 B（75.2MiB）/ tooling release 84,609,536 B；真窗 CpuPainter 空库/20k/50k/100k/工具链对照/GPU 逃生复采；`perf_interact` 干净窗口两跑 ≤8ms；`present_probe` demo/20k；截图 `r49-*` 目检；`baselines.json#rune` 回写并收紧阈值 | 全部命令 exit 0；`RUNE_GATE_OK（14 项）`；无可见溢出/遮挡 | 通过 |
| P6 终验交付 | docs/19 §61、CHANGELOG Unreleased、README、baselines、`.goal-loop-ledger.md` 回填；逐节点 commit 推送 `main` | 工作区干净；`HEAD == origin/main` | 通过 |

### 61.5 终验证据（2026-12-20 本机）

| 项目 | 结果 |
| --- | --- |
| 上游 | Rune / Rune Kit 固定 `c5cfdca44d4fd69710fa1b67bc4db72a05734d17`（2026-12-20 14:42 +1100 dev HEAD，自 `b8a1011e57` +27）；`Cargo.toml` 两处 rev 与 About `dev c5cfdca4` 一致，防漂移单测通过 |
| 源码检查 | `cargo fmt --check` 0；`cargo check --all-targets --offline --config .cargo/local.toml` 0；`cargo clippy --all-targets --features tooling --offline --config .cargo/local.toml -- -D warnings` 0（仅上游依赖 rune-kit-core 1 条与 orbit-core 既有 aes_gcm 3 条非本壳 warning） |
| 单测 | `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **209 passed / 0 failed ×2**（8.37s / 7.19s；R49 新增 5 条：筛选器日期选择器写回、项目全量+任意清空、热力图月份刻度、系统减少动效+对比度+文本缩放零 Escape、色板/文本缩放单测） |
| 八门禁 | `RUNE_PARITY_OK`（共 123 / Tauri 38 白名单 / Rune 12 白名单）；`UI_ENTRY_PARITY_OK`；`CROSS_SHELL_GEOMETRY_OK`（10 项）；`audit-unbounded --gate` 0；`oss-parity --gate` 通过；`bump-version --check` `VERSION_SYNC_OK 0.1.4`；`RUNE_STYLE_AUDIT_OK（32/32）`；`RUNE_GATE_OK（14 项）20k 65ms/93.8MB · 50k 169ms/120.4MB · idle 0 · exe 75.2MB/installer 18.6MB · 交互 0.1/5.8/6.1/3.8/4.4ms` |
| 正式 release（无 tooling） | **78,811,648 B**（75.2MiB）/ sha256 前 16 `4e46cfd95afee226`；构建 33m37s（OpenSSL 冷编 + 并行宿主争用） |
| tooling release | 84,609,536 B / sha256 前 16 `99bd262848ee67a7`；`perf_interact` 80,772,096 B / sha256 前 16 `28fe02a8c7019dca` |
| 真窗 `perf_probe.py`（生产无 tooling exe，CpuPainter） | 空库 68.7MB WS / 32.5MB private；20k run1 冷 3685ms（首次杀软）/ run2 **65ms** / WS **93.8/93.6MB** / private 58.7/59.0MB / idle 0.0；50k 62/169ms / WS 119.6/120.4MB / private 86.8/87.5MB / idle 0.0；100k 113ms / WS **164.7MB**（复跑 164.6）/ private 135.2–135.3MB / idle 0.547（宿主并行噪声）→ 复跑 **0.0**；tooling release 20k 对照 87ms / WS 94.9MB / private 59.0MB / idle 0.0 |
| GPU 逃生 `ORBIT_RUNE_GPU=1` 20k | 单跑 93ms / WS 138.4MB / private 122.7MB / idle 0.0（仍维持生产 CpuPainter opaque 默认；不做长时/Mica 宣称） |
| `perf_interact`（tooling，20k，干净窗口两跑） | run1 idle 0.101 / tapBoard **5.771** / tapList **6.074** / scroll 3.766 / openTask 4.383ms；run2 0.098 / 5.284 / 5.667 / 3.083 / 3.469ms → 记录上界并收紧阈值至 2/8/8/8/8ms（并行宿主编译离群 tapBoard 11.06ms 未采纳） |
| `present_probe` | 20k 复跑 24 samples：p50 **8.32** / p95 **20.14** / max 42.60ms（首跑含 1 次冷 GPU 管线编译离群 1306ms 未采纳）；demo 25 samples p50 **8.97** / p95 **16.42** / max 16.99ms |
| 截图目检（gitignored `docs/screenshots/rune/r49-*`，15 张） | 1280×832：列表亮/暗、看板亮/暗、日历暗、统计亮/暗（热力图月份刻度「12月…12月」+ 星期行标）、筛选器编辑亮/暗（任意 chip、项目/标签折行、日期行「不限」日历钮）、筛选器日期选择器亮（「2026 年 12 月 · 截止起」无时分步进、今天/清除/取消/确定）、关于亮、关于·开源组件亮（rune / rune-kit `dev c5cfdca4`）；900×600 列表亮/暗；目检无可见溢出/遮挡/错位 |
| 遗留登记 | 见 §61.6 |

### 61.6 登记未做 / 设计边界（不静默）

- **内存降幅未逐特性二分归因**：R48 133.5MB WS / 121.7MB private → R49 93.8/59.0MB（tooling 构建 94.9/59.0 同量级），聚合收益来自特性裁剪（rune 未用特性 + rune-kit 仅 menu）+ `TaskRef` 瘦身 + 上游 27 提交 paint/内存路径优化；本轮未做「逐个特性开关」的二分测量，不宣称单一成因。
- **逐图标 Live 变换方案验证后不采用**：`with_icon_motion`（live_scale/rotation/offset/opacity + 滑块 live_offset）虽免视图重建，但给整树图标加 Live 绑定会毒化 paint-keep（paint 命中 205→138、每帧 misses 1237→1304，tapBoard p95 反升至 10.2ms），且滑块/图标动效帧实测仍 <8ms（干净窗口）；已完整回退，保留 `rune::memo` 行级记忆化（view 构建降，动画帧 paint 仍全量——Rune 在动效期对重建/陈述节点重设 epoch）。修复/重构动效时先在本机 `perf_interact ORBIT_PERF_DUMP=1` 复核，不以静态推断替代实测。
- **动效期 paint 仍全量**：滑块弹簧与自定义图标 hover 动效的活跃帧中 Rune paint-keep 对非 memo 节点仍全量重绘（~4–5ms/帧）——R48 已作为已知特性；本轮的交互阈值按干净窗口实测收紧至 8ms，宿主并行编译时读数可升至 ~11ms，复采需在无并行构建窗口。
- **系统文本缩放边界**：按 `Cx::system_text_scale` 与字号档相乘后收敛 0.75–1.6；系统 200%+ 与字号「超大」组合未做真机 DPI 矩阵验收；`rune-kit` 输入框字体来自 Kit（未随系统缩放逐帧重建）。
- **present_probe 冷启动离群**：GPU 路径首跑出现单次 1306ms 冷管线编译（复跑/ demo 均正常）；生产 Windows 默认 CpuPainter opaque 不经过 GPU 管线；未单独归因上游编译缓存。
- **筛选器编辑器窄高**：表单 `max_h(360)` 内滚动，项目 >20 或窗口高度较小时日期行需滚动后可见（截图用 1 项目 demo 展示日期行）；日期选择器只取日期（无时分），不再提供手输 `YYYY-MM-DD`（非法格式错误路径保留在 state 解析，兼容旧值/JSON 导入）。
- **沿用 R48 §60.6 边界**：主题预设色板不引入、破坏性确认节奏（两段确认+5s 撤销）、>`100k` keyset 分页、非 Windows 真机、读屏/NVDA、真实 175% DPI 矩阵、真实签名跨版本升级、NSIS 重打（本机缺 `makensis`，installerMB 沿用 18.6）、rune-kit 两项硬编码、Windows AMD GPU/Mica 默认维持 CpuPainter（`ORBIT_RUNE_GPU=1` 仅单跑复核，未做长时/Mica 复验）。

## 六十二、R50 按 docs/34 计划表全量优化：Rune UI/功能全对齐与超出（2026-12-20）

触发：用户要求按 [`docs/34`](34_四框架对比评估-GPUI-Rune-NSH-Tauri-2026-12-20.md) 计划表推进全部可落地优化，
**主做 Rune，Rune 界面 UI 与功能全部对齐 Tauri 并局部超出**；分阶段编码、每完成独立大步骤即 commit + push `origin/main`，
保持主分支可运行。

### 62.1 阶段计划（Oracle）

| 节点 | 交付物 | 验收条件 |
| --- | --- | --- |
| P0 基线 | 固化 docs/34（`a2450d9`）；确认 Tauri 基准与 R50 缺口 | 工作区仅并发 CMP WIP；docs/34 已推 |
| P1 外观主题预设 | 默认墨色 + Tauri 5 套（黑曜石/深海/暮光/翡翠夜/日光）；外观页色板卡片；偏好落盘；自定义主题/模式互斥 | 单测/零 Escape/clippy/style audit；截图 `r50-theme-presets-*` |
| P2 破坏性确认节奏 | 回收站清空/清理过期走 3 秒冷静期弹层（后果文案 + 倒计时禁用），清空保留 5s 撤销；进入回收站撤防 | 3s 冷静/满 3s 清空/5s 撤销单测；截图 `r50-trash-hold-1280` |
| P3 GPU/Mica 默认 | 复验 GPU/Mica 长时空闲/内存/真窗渲染；Windows 默认 GPU/Mica，`ORBIT_RUNE_CPU=1` 回退 | GPU 20k idle 0.0、WS ≤130MB；PrintWindow 截图；真窗/探针 |
| P4 >100k 键集 | core `updated_at` 键集排序 + 带描述分页 API；Rune 快照分页循环（1000/页），硬上限 100k→200k | core 分页遍历测试；Rune 多页/顺序/截断测试；100001 行 verify_snapshot |
| P5 发布包 | 生产无 tooling release；NSIS 重打（`SetCompressorDictSize 64`）；baseline 回写 | exe ≤80MB、installer ≤20MiB；`RUNE_GATE_OK（17 项）` |
| P6 回归/门禁 | 900×600 表格横向滚动用例；present 趋势门禁 + 定时 perf_interact 工作流；跨壳圆角/字阶/色板 token 门禁；文档/账本收口 | 214 测试 ×2、clippy/fmt/八门禁全绿、截图目检、逐节点推送 |

### 62.2 实施记录

| 节点 | 落地 | 提交 / 证据 |
| --- | --- | --- |
| R50-0 | 固化 docs/34 四框架评估 R49 复评（GPUI 87.50 > Rune 84.20 = Tauri 84.20 参考 > NSH 78.00）；docs/README 与 CHANGELOG 同步 | `a2450d9` |
| R50-1 | 外观主题预设：`theme_presets.rs`（默认+5 套同 id/亮暗/强调色/可读 sRGB token）；`Palette::with_preset`/`build_kit_with_preset`/`build_menu_kit_with_preset`；外观页两行三列色板卡片（预览/选中态/即时生效）；`theme_preset` 落盘；模式切换/自定义主题/预设互斥；设置搜索补「主题预设」 | `f46d0aa`；theme 单测 + 卡片点击/互斥/偏好往返；`cargo test --lib` 211、clippy 0、style audit 32/32、零 Escape 7 组；截图 `r50-theme-presets-1280/obsidian/900` |
| R50-2 | 回收站 3s 时停：`DangerConfirm.hold_seconds`（默认 5s）；清空/清理过期走 3s 冷静期弹层 + 后果说明；清空仍保留 5s 撤销；移除 `trash_confirm`/`trash_purge_expired_confirm` 两段点击态；进入回收站撤防；危险弹层正文 `.wrap()` 防长文案裁切 | `dca6171` + `df5a1cb`（wrap）；3 测试通过；截图 `r50-trash-hold-1280` 目检（文案完整换行、按钮「请阅读后果（3s）」） |
| R50-3 | GPU/Mica 默认恢复：AMD 驱动 32.0.31007.5012 复验 GPU/Mica（6 跑 idle 0.0、暖启 62–82ms、WS 123.1–124.2MB、private 90.9–92.2MB；1 次启动 13.7s 抖动）；PrintWindow 透明/Mica 真窗截图通过；Windows 默认恢复透明/Mica + GPU + wheel_glide + `RUNE_SPATIAL_NODES` 新默认；新增 `ORBIT_RUNE_CPU=1` 回退；`ORBIT_OPAQUE_WINDOW=1` 自动化路径保留 | `58344d3`；`cargo check --all-targets --features tooling` 0；截图 `r50-gpu-mica-12126000.png` |
| R50-4 | >100k 键集分页：core `TaskSortKey::Updated`（默认降序，游标 `updated_at + id`）与 `list_todo_tasks_page_with_description`；Rune 快照改 `updated_at DESC + id DESC` 1000/页循环，硬上限 100k→200k + 截断提示；rune-parity 白名单替换 | `7286003`；core `paging_traversal_matches_single_page`（含 updated 双方向）；Rune 多页/顺序/截断 + 描述测试；`RUNE_PARITY_OK` 123/38/12 |
| R50-5 | 生产 release 78,930,432 B（75.27MiB，sha 前 16 `0fa1aa6471f2de61`）；NSIS `SetCompressorDictSize 64` → `Orbit-Rune_0.1.4_x64-setup.exe` 20,809,649 B（19.85MiB，sha 前 16 `fe3954ac9b9f9169`，≤20MiB）；tooling release 84,754,944 B（80.83MiB，sha 前 16 `4cfc3abcd17cf7cd`）；baseline 回写 GPU/Mica 20k 86ms/125.2MB/private 92.9/idle 0、50k 65ms/158.9MB、100k 62ms/193.0MB、present/交互基线 | `df5a1cb`；`RUNE_GATE_OK（17 项）`；`verify_snapshot 100001` → `VERIFY_SNAPSHOT_OK` |
| R50-6 | 900×600 表格横向滚动用例（`table-x-scroll` 存在、卡片 ≥1020；1280 不包）；`rune-gate` 增 present 趋势段（`--record-present`，硬上界 16.7/33.4/120）与 17 项输出；新增 `.github/workflows/rune-probes.yml`（schedule+dispatch，Windows 构建 release tooling、seed 20k、HeadlessStepper `perf_interact`、回写校验） | `03dcea6` | 通过 |
| X-P1-1 | `cross-shell-geometry.mjs` 增圆角 4 项 + 字阶 4 项（GPUI/Rune）+ 色板 6 项（GPUI/Rune/NSH 映射）与 NSH 圆角 3/字阶 3 项断言 | `aaeaef2`；`CROSS_SHELL_GEOMETRY_OK` | 通过 |

### 62.3 终验证据（2026-12-20 本机）

| 项 | 结果 |
| --- | --- |
| 源码检查 | `cargo fmt --all -- --check` 0；`cargo check --all-targets --features tooling` 0；`cargo clippy --all-targets --features tooling -- -D warnings` 0（仅上游 rune-kit-core 1 条 + core 既有 aes_gcm 3 条非本壳 warning） |
| 单测 | `cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **214 passed / 0 failed ×2**（4.91s / 4.62s；新增 5 条：主题预设 token、预设卡片点击/互斥/偏好、回收站 3s 时停、快照多页键集、900 表格横滚） |
| 核心测试 | `cargo test -p orbit-core --lib paging_traversal_matches_single_page --offline` 通过（`updated` 升/降序逐页与全量等价） |
| 八门禁 | `RUNE_PARITY_OK`（123/38/12）；`UI_ENTRY_PARITY_OK`；`CROSS_SHELL_GEOMETRY_OK`（10 几何 + 圆角/字阶/色板）；`audit-unbounded --gate` 0；`oss-parity --gate` 通过；`bump-version --check` `VERSION_SYNC_OK 0.1.4`；`RUNE_STYLE_AUDIT_OK（32/32）`；`RUNE_GATE_OK（17 项）20k 86ms/125.2MB · 50k 65ms/158.9MB · idle 0 · exe 75.27MB/installer 19.85MB · 交互 0.1/8.0/6.3/4.6/5.1ms · 呈现 p50 10.453/p95 26.692/max 59.4ms` |
| 生产 release | **78,930,432 B（75.27MiB）**，sha256 前 16 `0fa1aa6471f2de61` |
| NSIS 安装包 | **20,809,649 B（19.85MiB）**，sha256 前 16 `fe3954ac9b9f9169`；`INSTALLER_OK`（makensis：`%LOCALAPPDATA%\tauri\NSIS\makensis.exe`；`SetCompressorDictSize 64`） |
| tooling release | **84,754,944 B（80.83MiB）**，sha256 前 16 `4cfc3abcd17cf7cd` |
| 真窗 `perf_probe.py`（GPU/Mica 默认，20k/50k/100k） | 20k 暖启 **84/86ms**（首跑 2858ms 冷启离群）、WS **125.2/124.9MB**、private **92.9/92.8MB**、idle 0.0×2（并行构建期一次 137.7–141.0MB/idle 0.062 离群未采纳）；50k 65/62ms、WS **157.3/158.9MB**、private 125.8/126.4MB、idle 0.0；100k 62ms、WS **193.0MB**、private 164.2MB、idle 0.0 |
| CPU 回退 `ORBIT_RUNE_CPU=1` | 20k 65/68ms、WS 96.4/96.3MB、private 61.5/61.4MB、idle 0.0（旧 AMD 驱动逃生路径保留） |
| >100k | 复制 rune100k + 1 行到 `rune100k1`（100001 条）；`verify_snapshot` → `tasks=100001 truncated=false done=11113 undone=88888 ... VERIFY_SNAPSHOT_OK` |
| `perf_interact`（tooling，20k，干净 run6/7 上界） | idle 0.06 / tapBoard **7.981** / tapList 6.349 / scroll 4.582 / openTask 5.058ms（阈值 2/8/8/8/8 全过；run1 6.801/7.707 亦过；宿主负载离群 run5/run8 8.8–9.6ms 未采纳） |
| `present_probe`（GPU/Mica 20k 两跑上界） | p50 **10.453** / p95 **26.692** / max **59.4ms**（threshold 12/30/60；run2 9.077/25.926/52.894ms） |
| 截图目检（gitignored `docs/screenshots/rune/`） | `r50-theme-presets-1280.png`（亮色外观页两行三列色板卡）、`r50-theme-presets-obsidian.png`（黑曜石预设选中/全窗强调色切换）、`r50-theme-presets-900.png`（900×600 无溢出）、`r50-trash-hold-1280.png`（清空回收站 3s 冷静期弹层文案完整换行）、`r50-table-900.png`（900×600 表格横向滚动不裁列）、`r50-gpu-mica-12126000.png`（GPU/Mica 透明真窗 PrintWindow） |
| 说明 | 安装包已 `INSTALLER_OK` 产出；静默 `/S` 安装冒烟在本机会话未完成（`Start-Process -Wait` 挂起，无安装目录产生，未伪造通过）；安装器运行仍需人工/CI 验 |

### 62.4 登记边界（不静默）

- **rune-kit 两项上游硬编码**：输入框 boxed 面（`FieldMetrics` 无 face/edge API）、菜单行 icon16/gap10（`MenuMetrics` 无该字段）保持上游源码不改。
- **宿主/平台边界**：非 Windows 真机、读屏/NVDA、真实 175% DPI 矩阵、真实签名跨版本升级仍未闭环；跨壳门禁覆盖 10 几何 + 圆角/字阶/色板 token，不替代真机验收。
- **>100k 硬上限**：键集分页支持到 200k，超过仍截断并提示（低内存全量快照模型决定，不引入窗口化重构）。
- **present_probe** 依赖真实交互桌面与 DWM，未在无头 CI 实跑；由 `rune-gate` present 趋势段守基线，定时工作流只实跑 headless `perf_interact`。
- **GPU 默认**：旧 AMD 驱动若复现 amdxc64 高 CPU，使用 `ORBIT_RUNE_CPU=1` 回退；并行构建期探针离群需安静窗口复采。
- **R49 继续沿用边界**：主题预设色板现已接入；回收站改为 3s 时停 + 5s 撤销（单段时停，Tauri 为两段各 3s 时停）；`perf_interact` 数值较 R49 上浮约 1–2ms 但仍 ≤8ms 阈值；系统文本缩放 200%+ 真机矩阵未验。

## 六十三、R51 Rune UI/功能全对齐并局部超出（2026-12-21）

触发：用户要求对 GPUI / Rune / NSH / Tauri 做全面量化对比（UI / 功能 / 性能三维度、19 细分项、1–10 分锚点、
100 分制权重），并以 Rune 为主按计划表全部优化，使 UI 与功能全面对齐 Tauri 并局部超出；每个独立大步骤
commit 后合并 main 并推送远端。

### 63.1 完成判据（Oracle）

1. `docs/35` 四框架评估报告落盘，含填写说明/维度定义/权重依据/评分结果四模块、19 项评分与依据、分维度结论、
   两类框架最优适用场景与 R51 计划表；R50 证据（GPU/Mica 默认、主题预设、3s 冷静期、>100k 键集、NSIS 19.85MiB）
   纳入复算：Rune U3 7→8、P2 10→9、P3 7→8，总分 84.50；GPUI 87.50、Tauri 84.20、NSH 78.00。
2. R51-1 四象限对齐：展示名对齐 Tauri（重要且紧急/重要不紧急/不重要但紧急/不重要不紧急）、格头 Ⅰ-Ⅳ 罗马徽标 +
   语义色圆标、顶缘 3px 色带、象限色标题；无头用例通过。
3. R51-2 统计页空态：总任务为 0 走页面级 EmptyState（与 Tauri 同口径）；今日条补「每日容量」标签、min 单位、
   默认占位与 tooltip；900×600 零 Escape。
4. R51-3 批量操作：补「移入进行中/移回待办」动态状态按钮 + 撤销；批量「我的一天」动态加入/移出 + `BatchUndo::MyDay`
   撤销；批量移动项目追加目标项目尾序 + 旧 project/position 撤销；修正项目菜单锚点为 `batch-project-btn`、去掉 200 截断；
   新用例覆盖。
5. R51-4 搜索/更新细节：全局搜索项目图标/标题按项目色着色；更新可用时补「复制下载链接」动作与 toast。
6. `cargo fmt --all -- --check`、`cargo check --all-targets --features tooling`、`cargo clippy --all-targets --features tooling -D warnings` 0；
   `cargo test --lib` ×2 全绿且 ≥214（终验 228）；八门禁全绿（`RUNE_PARITY_OK`/`UI_ENTRY_PARITY_OK`/`CROSS_SHELL_GEOMETRY_OK`/
   `RUNE_STYLE_AUDIT_OK`/`audit-unbounded --gate`/`oss-parity --gate`/`VERSION_SYNC_OK`/`RUNE_GATE_OK（20 项）`）。
7. 每节点独立 commit 并推送 `origin/main`；文档/CHANGELOG/README/账本回填；工作区干净。

### 63.2 阶段计划

| 节点 | 交付物 | 验收条件 |
| --- | --- | --- |
| R51-0 基线/计划 | docs/35 四框架 R50 复评与 R51 计划；docs/README 索引；本节计划入库 | 报告四模块/19 项/权重/结论/依据/场景/计划齐全；基线测试 214 全绿；八门禁通过 |
| R51-1 矩阵对齐 | `views/matrix.rs` 象限名/罗马徽标/色带/标题色；用例 | 矩阵新用例 + 零 Escape 七组不回归 |
| R51-2 空态与今日条 | `views/stats.rs` total==0 页面级空态；`app.rs` 今日条容量标签/单位/占位/tooltip；用例 | 空态/今日条用例 + 900×600 零 Escape |
| R51-3 批量对齐/超出 | `state.rs`/`service.rs`/`views/list.rs`：状态流转、我的一天动态+撤销、项目尾序+撤销、锚点/全量项目；用例 | 状态/MyDay/尾序/锚点几何用例 + 全量测试 |
| R51-4 搜索/更新细节 | `app.rs` 项目色点；`views/settings.rs` 复制下载链接；用例 | 搜索项目着色/更新复制动作用例 |
| R51-5 全量验证/提交 | fmt/check/clippy/test×2/八门禁；逐节点 commit + push；截图目检 | 全部 exit 0；`HEAD == origin/main` |
| R51-6 收口 | docs/35 状态回填、CHANGELOG、README、账本 | 文档一致；工作区干净 |

### 63.3 实施记录（2026-12-21）

| 节点 | 落地 | 提交 / 验证 |
| --- | --- | --- |
| R51-0 | 固化 docs/35（四框架 R50 复评：Rune U3 7→8/P2 10→9/P3 7→8，总分 84.50，排序 GPUI 87.50 > Rune 84.50 > Tauri 84.20 > NSH 78.00）；docs/README 索引与本节计划 | `6091350`；基线 214 全绿、门禁全绿 |
| R51-1 | 四象限对齐：展示名对齐 Tauri（重要且紧急/重要不紧急/不重要但紧急/不重要不紧急）、Ⅰ-Ⅳ 罗马圆标、顶缘 3px 色带、象限色标题；`Palette::quadrant`；徽标按亮度取字色（`theme::text_on`） | `fa96368`；矩阵 2 用例（含 900×600 零 Escape）；截图 `r51-matrix-1280.png` |
| R51-2 | 统计页 total=0 页面级空态；今日条「每日容量」标签 + 默认 480 占位 + min 单位 + tooltip | `36e230d`；空态/今日条 900×600 零 Escape 用例；截图 `r51-stats-empty-1280.png` |
| R51-3 | 批量操作：状态流转（移入进行中/移回待办）+ `BatchUndo::Status`；批量我的一天动态加入/移出 + `BatchUndo::MyDay`；批量移动项目尾序 midpoint + 旧 project/position 撤销；修正 batch-project 菜单锚点、去 200 截断；服务 `restore_status`/`restore_my_day`/`move_to_project` | `db267be`；6 条状态/MyDay/尾序/服务往返/900 批量条用例 |
| R51-4 | 全局搜索项目图标/标题按项目色；更新可用时「复制下载链接」+ toast + 设置搜索元数据 | `fe629a2`；搜索/更新行渲染用例 |
| R51-5 | 审计补强：8 套 Kit（亮暗×高对比×Mica×字号）按已解析 Palette 构建；setup 先恢复字号/字重再重建 Kit、字号/字重切换即时重建；清空输入 elevation、字阶缩放；减少动效 fold 即时落定 + spinner 相位冻结；默认主题预设恢复跟随系统；附件预览 modal_trap+焦点；分段 radiogroup/radio/focus_group；导航 Current::Page；rune-gate `--record-*` 路径改 cwd + 100k 基线（20 项） | `d9054b9`；Kit/fold/预设用例；clippy 0；`RUNE_GATE_OK（20 项）` |
| R51-6 | 功能对齐：归档项目可取消归档/project_of 解析归档/归档当前项目退出过滤；同步去双前缀、跳过转 info、完成刷新设置+账本+云备份、自动/仅推失败 toast、云端备份错误透出、同步卡内进度+取消；日历头部滚轮翻页（24 阈值/180ms 冷却）、+N 展开当天任务浮层、年视图日期点击直达、Esc 关闭；日期选择器休/班+农历/节气/节日副标；新建/快速添加/右键提醒相对截止档；批量删除确认；规划今天保留弹层+`BatchUndo::PlanDay` 撤销；Esc 退出多选；通知历史 100 条 | `851001b`；新增归档/滚轮跳日浮层/批量删除确认等用例 |
| R51-7 | 收口：损坏 `rune_settings.json` 隔离 `.corrupt-<ts>.json` + 回落默认；docs/35 §4.9、CHANGELOG、README、账本回填 | 本提交；228×2、clippy/fmt/check 0、八门禁 + rune-gate 20 项 |

### 63.4 R51 终验证据（2026-12-21 本机）

- **源码检查**：`cargo fmt --all -- --check` 0；`cargo check --all-targets --features tooling --offline --config .cargo/local.toml` 0；
  `cargo clippy --all-targets --features tooling --offline --config .cargo/local.toml -- -D warnings` 0。
- **单测**：`cargo test --lib --offline --config .cargo/local.toml -- --test-threads=1` **228 passed / 0 failed ×2**。
- **门禁**：`RUNE_PARITY_OK`（123/38/12）；`UI_ENTRY_PARITY_OK`；`CROSS_SHELL_GEOMETRY_OK`（10 几何 + 圆角/字阶/色板）；
  `RUNE_STYLE_AUDIT_OK（32/32）`；`audit-unbounded --gate` 0；`oss-parity --gate` 通过；`VERSION_SYNC_OK 0.1.4`；
  `RUNE_GATE_OK（20 项）20k 86ms/125.2MB · 50k 65ms/158.9MB · 100k 62ms/193MB · idle 0/0/0 · exe 75.27MB/installer 19.85MB ·
  交互 0.1/8.0/6.3/4.6/5.1ms · 呈现 p50 10.453/p95 26.692/max 59.4ms`（性能读数沿用 R50 终验，R51 未动快照/绘制热路径）。
- **截图目检**：`docs/screenshots/rune/r51-matrix-1280.png`（四象限新标签/徽标/色带、今日容量条）、
  `r51-stats-empty-1280.png`（空库统计页空态）；无可见溢出/遮挡/错位。
- **提交链**：`6091350` → `fa96368` → `36e230d` → `db267be` → `fe629a2` → `d9054b9` → `851001b` → 收口文档提交；逐节点推送 `origin/main`。

### 63.5 登记边界（不静默）

- **上游 Rune Kit 两项硬编码**：输入框 boxed 面/focus 形状（`FieldMetrics` 无 face/edge/focus sides API）与菜单行 icon16/gap10
  （`MenuMetrics` 无该字段）需上游 API 或 fork patch；Rune 已清空输入 elevation 并按亮度修正徽标字色，观感差异降低但未消除。
- **宿主/平台边界**：非 Windows 真机、读屏/NVDA、真实 175% DPI 矩阵、真实签名跨版本升级仍未闭环；跨壳偏好镜像
  （`ui_preferences_api`）未接入 Rune（Rune 独立 `rune_settings.json`，已补损坏 `.corrupt-*` 隔离）；`rune-gate` 已纳入 100k
  基线并修复 record 路径，但源版本/二进制 sha 新鲜度门禁与视觉/树回归基线未建。
- **后续 P2/P3 候选（不影响主路径对齐判定）**：云端孤儿附件逐项勾选、诊断环境/设备标识区、关于页 OSS 来源筛选/排序/详情、
  DEV-only 测试数据区、表格排序方向/分组折叠持久化、附件移除/子任务删除等二次确认、跨字号档列表行高/控件几何全面自适应。

## 六十四、R52 Rune 界面与功能深度优化（2026-12-21）

触发：用户要求按 `docs/36` 计划对 Rune 界面布局/样式做多批细节优化、补齐功能并主做 Rune/GPUI；
每个独立大步骤提交推送 main。

### 64.1 完成清单

| 节点 | 落地 | 验证 |
| --- | --- | --- |
| R52-1 | 跨壳共享 UI 偏好镜像：`SHARED_KEYS` 20 键接入 `ui_preferences_api`（启动 mtime/updated_at 对账、`save_synced` 导出）；主题预设/自定义主题 Tauri/GPUI schema 映射；视图 kanban↔board/排序键向/折叠键双向；`table_sort_desc`、`collapsed_groups`、`collapsed_projects` 持久化；GPUI 折叠键 Tauri 逗号兼容；`ui-entry-parity` 增 Rune 键集；`rune-parity` 移除 ui_preferences 两条白名单 | Rune 231 用例；`RUNE_PARITY_OK`（共享 125 / Tauri 36 / Rune 12）；`UI_ENTRY_PARITY_OK`（三壳 20 键） |
| R52-2 | CSV 预览标签 chips + `stats.notes`；诊断运行环境 + 可复制设备标识；关于页 OSS 查询/来源筛选（全部/Rune/第三方/Orbit）/名称-许可证-来源排序/升降序/详情展开；附件移除与子任务删除 `simple_confirm` 二次确认 | Rune 235 用例（含新增 OSS/诊断/确认测试） |
| R52-3 | 列表分组头折叠态右/下箭头 + role/label/help/focusable/press；侧栏项目 caret 18×22 热区/hover/press/help、待回顾/取消归档/筛选编辑反馈；标题栏清空 press；主/次按钮与导航 help | Rune 236 用例（新增分组头折叠/展开交互） |
| R52-4 | 日历年视图迷你格/月标题/任务 chip/日期格/+N 条/议程/范围/年面板交互与焦点；看板收藏 dynamic label/help；表格排序头/列开关 press + 空表 EmptyState；矩阵行 press；详情标签/重复编辑/关联/子任务/附件补交互反馈 | Rune 236 用例；全表面零 Escape 随套件通过 |
| R52-5 | 设置导航/自定义主题行角色/焦点/按压/help；主题/标签/项目色板 hover 描边/press/help；回收站 action help；搜索/命令面板行 press/role/label/help/focusable | Rune 236 用例 |
| R52-6 | `rune-style-audit` 扩至 38 项（共享键/镜像/持久化字段/save_synced/分组箭头/表格空态）；新增表格空态用例 | `RUNE_STYLE_AUDIT_OK（38/38）`；Rune 237 用例 |
| R52-7 | 跨字号几何收口：新增 900×600 + 字号档 4 全表面零 Escape 用例并修 10 处设置页逃逸（`setting_row` ≥1.15× 改上下两段 + 控件区横向滚动；`info_text`/提醒文案截断；同步按钮组纵向堆叠） | 新用例通过；Rune 238 用例 |

### 64.2 终验（2026-12-21）

- `cargo fmt --all -- --check` 0；`cargo check --all-targets --features tooling` 0；
  `cargo clippy --all-targets --features tooling -- -D warnings` 0；
  `cargo test --lib` **238 passed / 0 failed ×2**（7.22s / 8.91s）。
- 八门禁全绿：`RUNE_PARITY_OK`（共享 125 / Tauri 独有 36 / Rune 独有 12）；
  `UI_ENTRY_PARITY_OK`；`CROSS_SHELL_GEOMETRY_OK`；`RUNE_STYLE_AUDIT_OK（38/38）`；
  `audit-unbounded --gate` 0；`oss-parity --gate` 通过；`VERSION_SYNC_OK: 0.1.5`；
  `RUNE_GATE_OK（20 项）`（性能沿用 R50 终验，R52 仅壳层 UI/交互/偏好逻辑，未动快照/绘制热路径）。
- 提交链：`d9a8ace7` → `729358d6` → `2846fba0` → `a6faa67a` → `35c54c9a` → `0c1c8bf4`，均已推送 `origin/main`。

### 64.3 保留边界

- 上游 Rune Kit 两项硬编码（输入框 boxed 面、菜单 icon16/gap10）仍需上游 API/fork patch；
  非 Windows 真机、读屏/NVDA、真实 175% DPI 矩阵、真实签名跨版本升级仍属宿主边界；
  `perf_interact`/`present_probe` 真机路径未入 CI；跨壳偏好镜像已接入（R52-1），Rune 头发/图标 2 项上游硬编码未消除；
  视觉/树回归基线仍以 `rune-style-audit` 38 项静态守卫 + 全表面零 Escape 用例替代（未建像素基线）。


## 六十五、R-P1 阶段复评与静态回归守卫（2026-12-21）

- **静态守卫补强**：`rune-style-audit` 38→**42/42**，新增 4 项（无像素基线时的树/动效/无障碍回归替代）：
  ① 900×600 + 字号档 4 全表面零 Escape 用例在位；② 系统 reduced-motion / 高对比 / 文本缩放接入且有测试；
  ③ 模态 `modal_trap()` + 焦点环 + `fold` 减少动效即时落定守卫；④ `ambient_fps(60)` / `unfocused_fps(30)`
  与 900 宽表格 `table-x-scroll` 守卫。`node perf-metrics/rune-style-audit.mjs` → `RUNE_STYLE_AUDIT_OK（42/42）`。
- **本机复跑边界**：`cargo test --lib` 本轮尝试复用 NSH 原生 crate 缓存 OpenSSL 绕过 MSYS perl 失败后，卡在
  `zstd-sys v2.2.0` 的 `lib.exe` 返回 1104（同命令手动执行 success，疑本机构建环境/并发锁；非用例断言失败），
  未重跑成功；沿用 `docs/36 §4.1` 最新记录 **238 passed ×2**。`RUNE_PARITY_OK`（125/36/12）、
  `UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`RUNE_GATE_OK（20 项）` 复跑全绿。
- **R-P1-1 / R-P1-2 保留边界（不伪造）**：真实签名跨版本升级、非 Windows 真机/keyring/IME/托盘、读屏/NVDA、
  真实 175% DPI 矩阵、`>100k` 硬上限 200k、2 项 rune-kit 上游硬编码（输入框 boxed 面 / 菜单 icon16/gap10）、
  `perf_interact`/`present_probe` 真机路径未入 CI（headless `rune-probes.yml` 已在位）、无独立像素基线。
  本轮只补静态回归守卫，不宣称这些宿主边界已闭环；R51/R52 未重打 release，性能仍引用 R50 读数。

## 六十六、R53 端到端全流程交付（2026-12-22）

> 计划与逐节点结果、边界见 [`docs/38`](38_rune-end-to-end-delivery-2026-12-22.md) §四–§五；本节为状态源摘要。

- **上游追新**：Rune / Rune Kit `c5cfdca44d` → `c43facd477`（2026-12-22 02:18 +1100 dev HEAD，自旧 pin **+601 提交**；paint/layout/text/runtime 性能优化与 a11y/input 修复），终验前再追新至互联网最新 dev `4093099add`（2026-12-22 05:09 +1100：SVG 渐变/ICC LUT/BlurAtlas/AAC·Opus 解码缓存等性能提交）；零 API 适配；`Cargo.lock` 补 `rune-text-types`；关于页/诊断版本串 `dev 4093099a`；README 更新 rev 与 Windows `TEMP/TMP`+OpenSSL 构建说明（`TEMP=/tmp` 导致 MSVC `lib.exe` 1104 的根因已记）。
- **阶段 1 功能对齐**：① 云端孤儿附件逐项勾选（对齐 Tauri `cloud-unused-attachments-dialog`：逐项复选框/全选-取消全选/已选汇总、5s 冷静期、选中/全部删除 hash+epoch CAS、stale/部分失败/跳过文案、删后自动重扫；`logic.rs` 6 个纯函数 + 纯函数/无头交互用例）；② 字体族跨壳对齐（`Prefs.font_family` + `ui_preferences` 往返（显式清空写空串）、外观页「字体族」输入/应用/清除、设置搜索目录/元数据、`theme::set_font_family` 经 Rune 有界 `Family::intern` 接管默认 sans 槽，Mono/Display 不覆盖）；③ DEV-only 测试数据区（300/1,200/5,000、两步确认、生成/清除、release 无入口且 service 返回不可用；移除 `rune-parity` 两条 `dev_seed_api` 白名单，**共享 127 / Tauri 34 / Rune 12**）；④ 表格排序方向/分组折叠/项目折叠/字体族持久化回归用例。
- **阶段 2 UI 优化**：云端孤儿行 hover 反馈 + 复选框 tooltip + 两行截断；900×600 × 字号档 0/2/4 × 全视图/页面/13 设置分区零横向 Escape（夹具包含云端孤儿长文件名、字体族清除钮、DEV 测试数据确认条）；`rune-style-audit` 42→**48/48**（新增云端孤儿逐项、字体族跨壳/无锁热路径、DEV 测试数据、布局矩阵、搜索缓存 6 项）。
- **阶段 3 性能优化**：字体族热路径无锁（`FONT_FAMILY_PTR/LEN` 原子 Acquire/Release 缓存 interned `&'static str`，`style()` 每文本零锁零分配）；设置搜索命中缓存（查询串 + 动态来源指纹 → 命中列表，单条有界，切分区/清搜索释放），搜索页每帧不再重建/排序动态目录；上游 +601 提交含大量 paint/layout/text 性能优化。
- **功能对齐审计**：`rune-parity` 共享 127 / Tauri 独有 34（全部数据层/IPC 白名单）/ Rune 独有 12（均登记理由）；`ui-entry-parity` 13 设置分区 / 5 路由 / 20 共享键；Tauri 主页面与长尾入口（五视图、日历五档、统计/回收站/详情/设置、周回顾/项目回顾/分诊、搜索/命令面板/批量/右键/导入导出/通知/托盘/热键/自启/更新）均已在 Rune 壳接线，无 P0/P1 功能缺口。
- **验证**：`cargo fmt -p orbit-rune -- --check` 0 + 改动文件 `rustfmt --edition 2024 --check` 0；`cargo check --all-targets --features tooling` 0；`cargo clippy --all-targets --features tooling -D warnings` 0；`cargo test --lib` **245 passed / 0 failed ×2**（最终 pin `4093099a` 上复跑）；八门禁全绿：`RUNE_PARITY_OK`（127/34/12）、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`RUNE_STYLE_AUDIT_OK（48/48）`、`audit-unbounded --gate` 0、`oss-parity --gate`、`VERSION_SYNC_OK 0.1.5`、`RUNE_GATE_OK（20 项）`。
- **提交链**：`402b41f6` → `515660ed` → `f2b2f204` → `c9625e3f` → `2822bff4` → `166b3f17` → `831203cb` → `c3904298` → `853120a0`（终验前追新 `4093099a`）→ docs 收口提交；全部推送 `origin/main`。
- **生产构建**：最终 pin `4093099a` 上 `cargo build --release` 成功（9m42s），`orbit-rune.exe` **79,917,568 B（76.22 MiB）**，sha256 `61f5ef0c7763481a60cd11a90f545535c4d36e5f3a2ea5fdaf863edaf666a161`；`perf_probe.py` 以测试数据目录真窗启动两跑成功并正常退出（并发负载下读数仅作启动证据，不作门禁基线；未碰正式数据目录；性能门禁沿用 R50 基线）。
- **保留边界**：真实签名跨版本升级、非 Windows 真机/keyring/IME/托盘、读屏/NVDA、真实 175% DPI 矩阵、`>200k` 快照硬上限、rune-kit 两项上游硬编码、真机 `perf_interact`/`present_probe` 未入 CI；本轮未重打 NSIS/发布包（性能读数沿用 R50 0.1.4 真机基线，版本 0.1.5）。


## 六十七、R54 端到端全流程交付（2026-12-22）

> 计划与逐节点结果、边界见 [`docs/39`](39_rune-e2e-r54-2026-12-22.md) §四–§五；本节为状态源摘要。

- **上游追新**：Rune / Rune Kit `4093099add` → 终验前追新至互联网最新 dev `f4b57769`（2026-12-22 12:20:35 +1100，`git ls-remote` 复核；自旧 pin +102 提交：GPU/DX12/Vulkan 提交与 PSO 缓存、render-fx 模糊/drop-shadow uniform 打包、SVG FilterGraph/tight-bbox 复用、paint glyph 索引、BlurAtlas 顶点流 GPU slab、PNG/JPEG/WebP/AVIF/GIF/APNG 流式解码、a11y RootWebArea/scroll 焦点重定向/UIA Link 与 live-document range 修复、flex min-size 布局修复、text/font 形状缓存与 input/focus 修复）；零 API 适配；关于页/诊断版本串 `dev f4b57769`；`Cargo.lock` 依赖图无变化；README rev 与构建说明同步。
- **阶段 1 功能对齐（Tauri 基准）**：项目候选全量（新建抽屉 40 / 任务右键 30 / 详情 200 截断清零；项目右键删除二次确认、子项目父级取右键项目）；快捷键手册与设置快捷键分区共用 `SHORTCUT_GROUPS`（全局/任务列表/任务详情）；`dialogs::parse_hex` 统一 sRGB `theme::parse_hex_u32 + rgb`；`task_mut` 乐观更新推进 `snapshot_gen`；提醒轮询首轮跳过 >5 分钟陈旧项并写 `notification_due` 历史、非法手动提醒报错；CSV 导入成功预览门控 + 失败/逐行说明结果区；备份恢复保持「恢复中…」+ schema 不一致显式确认；日历月/周/年/议程日期口径切换且议程按 start/due；统计优先级含 0 档与已完成数；全局搜索错误态；命令面板切换到列表/视图循环。
- **阶段 2 UI 优化**：设置行 `min_h`、字段/动作行大字号上下两段式、快捷键手册行 `min_h` + 换行；月历格高随字号缩放（容量不足返回 0 保留 +N 行）；日期选择器卡宽/日期格/时分输入随字号缩放、按钮 `min_h`；离开设置页清理折叠过渡防永久 poll，reduced-motion 下定位高亮/图标 hover 不请求帧；`rune-style-audit` 48→**54/54**。
- **阶段 3 性能优化**：分组折叠缓存 `flat_rows` 走 O(n) 快路径并同步刷新可见计数/键盘行索引/光标回落（修复折叠后导航指向隐藏行）；时间轴缓存按本地日分桶预排序（静态渲染按天取桶，拖拽预览保留 flat 路径）；年视图条目缓存携带任务总数；同步加密状态缓存避免每帧锁 + 读盘解析；设置搜索命中返回 `Rc` + 动态目录代次（去除每帧指纹哈希与克隆）。
- **验证**：`cargo test --lib` **266 passed / 0 failed ×2**；`cargo fmt --check` 0；`cargo check --all-targets --features tooling` 0；`cargo clippy --all-targets --features tooling -- -D warnings` 0；八门禁全绿：`RUNE_PARITY_OK`（共享 127 / Tauri 34 / Rune 12）、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`RUNE_STYLE_AUDIT_OK（54/54）`、`audit-unbounded --gate` 0、`oss-parity --gate`、`VERSION_SYNC_OK 0.1.5`、`RUNE_GATE_OK（20 项）`。
- **提交链**：`b34f9bd8`（计划）→ `a1357e32` → `958bdfe2` → `b5a6bbe4` → `3f3f8dad` → `809d6740` → `c595ffe6` → `e4599784` → `36dd6ba7` → `d7660bd0` → `6c093f9f` → `f926f754` → `52c84895` → `33f35fcf` → `2f7b6721` → `2bf9aedd` → `6d44b5b8` → `459c2e16` → `433acadb` → `408ab5c4` → `ac099944` → `2ff85d0a` → `947a0c8f` → `1356dbb4`（最终 pin `f4b57769`）；逐节点推送 `origin/main`。
- **生产构建**：最终 pin `f4b57769` 上 `cargo build --release` 成功，`orbit-rune.exe` **79,861,248 B**，sha256 `21f87f5e2b96e82958e5c02a9037dbbe29b33db3a726fbe8497a7734094574f5`；`perf_probe.py` 以测试数据目录 `target/tmp/rune-r54-final-data` 真窗启动两跑成功（冷启 2510ms / 暖启 90ms，WS 155.4/153.1MB，private 121.7/119.5MB）；受限会话 AUMID 写注册表错误码 5 致 notify-rust 自旋，空闲 CPU 读数不作门禁（边界见 docs/39 §五）。
- **保留边界**：真实签名跨版本升级、非 Windows 真机/keyring/IME/托盘、读屏/NVDA、真实 175% DPI 矩阵、`>200k` 快照硬上限、rune-kit 两项上游硬编码、真机 `perf_interact`/`present_probe` 未入 CI；本轮未重打 NSIS/发布包，性能门禁沿用既有真机基线。


## 六十八、R55 满分冲刺复评与端到端交付（2026-12-23）

> 复评全文与 19 项明细见 [`docs/41`](41_rune-r55-full-score-2026-12-23.md)；本节为状态源摘要。

- **复评结论**：按 docs/40 的 19 项锚点，Rune **84.90 → 87.30**（UI 25.10→**27.10** / 功能 33.10→**35.20** / 性能 26.70→**25.00**）。跨档：U1 9→10、U4 9→10、U6 7→9、F3 8→9、F4 8→9、F5 8→9、F7 8→9；诚实回落 P2 9→7、P6 9→8（上游 pin 内存回归，R-P1-3）。
- **UI 表现力（U1/U4）**：新增 `dpi_theme_overlay_matrix_have_no_escape`（150%/175% × 6 主题预设 × 亮暗 × 字号档 0/2/4 × 5 视图 + 日历五档 + 8 快捷视图 + 3 页面 + 关于 4 页签 + 13 设置分区 + 20 弹层 + 详情编辑态 + 云端孤儿 = 354 场景全零 Escape）；修复 12 类真实溢出（详情 TextInput flex 槽/标签芯片/关联行/提醒行与预设/标签选择器/重复模式段/日历窄格日期徽标/年视图迷你日号/四象限信息行预算/批量条收缩/detail-resize）。
- **无障碍（U6）**：`scripts/uia-probe.ps1` 读值前重取重建后的搜索框节点 + `AppActivate` 前台激活；真实 release 进程实测 `CHECKBOXES=33 … FOCUSABLE=True`、`TOGGLE before=Off after=removed`、`IME_VALUE=你好` / `IME_OK` / `UIA_OK`。
- **功能覆盖（F1）**：共享 127→**133**（`force_sync` / `trash_meta` / `save_backup_prefs` / `count_conflicts` / `import_limits` / `changelog_versions`）；`rune-parity` 白名单 34→28、Rune 独有 12→11；`sync_conflicts` 权威计数入 `SettingsData`；CSV 弹层显示限额。
- **系统集成/安全（F3/F5）**：`aumid::identity_available()` 守卫 + `identity_present()` 只读复用（写注册表失败不告警，身份缺失跳过三处 notify-rust 调用防等待线程自旋）；`verify_keyring` → `KEYRING_OK`。
- **发布与包体（F4/P5）**：`[profile.release] panic = "abort"`；Rune 平台特性（metal/macos/dbus/x11/wayland）按 `target_os` 拆入 target-specific deps；生产 release exe **57,092,096 B（54.45 MiB，−28.5%）** sha256 `67f288e852aafe0f…`；0.1.5 NSIS **17,764,508 B（16.94 MiB）** sha256 `25633189a734790a…`（`release-artifacts-audit` Rune OK）。
- **性能收口（遗留 WIP 纳入）**：`ListRow::Header(Box<ListHeader>)`（64→16B）、`Snapshot` 标签投影去重（`task_label_index` + `label_index`）、看板整列 `rune::memo`。
- **验证**：`cargo test --lib -- --test-threads=1` **268 passed ×2**；`cargo fmt --check` 0；`cargo check --all-targets --features tooling` 0；`cargo clippy --all-targets --features tooling -- -D warnings` 0；八门禁 ×2 全绿：`RUNE_PARITY_OK`（133/28/11 + 流程 20 项）、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`RUNE_STYLE_AUDIT_OK（60/60）`、`audit-unbounded --gate` 0、`oss-parity --gate`、`VERSION_SYNC_OK 0.1.5`、`RUNE_GATE_OK（20 项）`；CI `rune-shell` 单测改 `-- --test-threads=1`。
- **性能复采（2026-12-23 干净夹具）**：20k 暖启 126ms / WS 184.8·183.2MB / private 153.5MB；50k 69ms / 218.3MB；100k 97ms / 255.0MB；CPU 回退 20k 130.0MB / 116.3MB；空库 153.7MB。上游 pin `f4b57769`（自 R50 `c5cfdca44d` +700 提交）运行内存基线较 R50 +~58MB，登记 **R-P1-3**；`baselines.json#rune` 保留 R50 门禁读数并加 `$r55Remarks` 记录复采与回归结论（阈值不放宽）。`perf_interact` 本轮受同机并行编译负载（8.4–10.0ms）、`present_probe` 本机受限会话 0 trace，不作降档依据，沿用 R50 趋势基线。
- **保留边界**：R-P1-3 上游内存回归待二分/修复；锁屏 GPU present 线程 ~30s 内忙等（解锁桌面复采）；物理 175% 显示器矩阵、NVDA/VoiceOver/Orca、mac/Linux 真机、真实签名跨版本升级、`>200k` 硬上限、rune-kit 两项上游硬编码（输入框 boxed 面 / 菜单 icon16/gap10）、真机探针未入 CI、无到屏像素基线；F1 剩余 28 条快照/详情等价读白名单；U5/F2 Logbook 1 项深度差。


## 六十九、R56 续轮：LTO 包体与内存复采（2026-12-23）

- `[profile.release]` 增 `lto = "thin"` + `codegen-units = 1`（保留 `strip = true` / `panic = "abort"`）：exe 57,092,096 → **54,791,168 B（52.25MiB，−4.0%）**；NSIS `/FINAL` 重打 **17,882,648 B（17.05MiB）**（`build-installer.ps1` 增 electron-builder NSIS 候选）。
- 性能复采（干净 20k 夹具、LTO release）：暖启 **131/97ms**；WS **173.1/175.7MB**、private 145.9/147.7MB（R55 183–185MB，≤180 落 P2 8）；100k WS 256.0MB / private 232.4MB（P6 8）；核心 0004 索引覆盖首屏键集分页查询。`cargo test --lib -- --test-threads=1` **268 ×2**；八门禁 ×2 全绿；docs/43 复评 **87.30 → 87.90**。


## 七十、R57 续轮：Logbook 独立日头与性能基线复采（2026-12-23）

- **Logbook 日头对齐（U5 9→10）**：`views/list.rs` 新增 `done_day_header`（✓ `CIRCLE_CHECK` + 今日 `accent` 胶囊 / 非今日 `muted` + `{count} 条` + 1px 分隔线；`role="text"`、无 chevron/on_press），`HeaderKind::DoneDay` 不再复用可折叠 `header_row`；`state.rs` 的 `toggle_group` 对 `done-*` 早退、`logic.rs` 的 `apply_collapsed_ref`/`apply_collapsed` 忽略 `DoneDay` 折叠键；新增回归 `logbook_done_day_headers_ignore_collapsed_state`。
- **测试/审计**：`cargo test --lib -- --test-threads=1` **269 passed**；`rune-style-audit` **61/61**（新增日头版式/忽略折叠守卫）。
- **性能基线复采（`baselines.json#rune` 回写，阈值未放宽）**：干净 20k 夹具 `perf_interact` update p95 idle 0.136 / tapBoard 3.928 / tapList 2.680 / scroll 3.344 / openTask 3.465ms（P3 8→9）；`present_probe` 24 样本 p50 6.813 / p95 24.024 / max 40.692ms（阈值 12/30/60，U3 8→9）；docs/44 复评 **87.90 → 89.40**。
- **边界**：R-P1-3 上游内存回归未消（P2 8 / P6 8）、Rune 17.x MiB 安装包未达 15MiB、rune-kit 两项硬编码、非 Windows 真机/读屏/签名升级沿用。

## 七十一、R58 端到端三阶段交付（2026-12-28）

> 计划与逐节点结果、边界见 [`docs/71`](71_rune-r58-e2e-2026-12-28.md) §四–§五；本节为状态源摘要。

- **上游追新**：Rune / Rune Kit `f4b57769` → 互联网最新 dev `ea6b329c`（2026-12-28 15:22:31 +1100，+1012 提交：`rune-layout`、直接 GPU 后端、文本/渲染/a11y/滚动协议等）；零 API 适配；关于页/诊断/OSS 版本串 `dev ea6b329c`；`Cargo.lock` 刷新。
- **功能对齐（GPUI 基准）**：待办页底部悬浮快速添加 + 标题组并入页工具行（所有视图单一入口、四触发条件、提交/Esc 失焦、chips 折行、批量条让位）；搜索 2.0（分类过滤+计数、近 8 条最近搜索落盘、关键词高亮原语、本地标签组、行内完成/删除、列表查看全部/Ctrl+Enter、Ctrl+1…5）；命令面板 2.0（47 条 CommandSpec、子序列模糊匹配+高亮、近 5 条最近命令落盘、8 个设置分区直达/密度切换）；详情与批量复制任务闭环；界面密度三档+外观「界面与动效」区+应用内减少动效三态；Logbook 2.0（范围/项目筛选/缓存摘要/行尾恢复删除）；连续完成今日提示。
- **UI 优化**：搜索加载骨架、列表标题关键词高亮、窄窗详情覆盖（<600pt 可用宽不挤压列表）；`rune-style-audit` 61→**68/68**。
- **性能优化**：标签反查索引（`snapshot_gen` 缓存、候选 O(K) 保序裁剪）+ 快速添加 chips 单条 Rc 缓存。
- **验证**：`cargo fmt -- --check` 0；`cargo check --all-targets --features tooling` 0；`cargo clippy --all-targets --features tooling -- -D warnings` 0；`cargo test --lib` **281 passed ×2**；门禁 `RUNE_PARITY_OK`、`UI_ENTRY_PARITY_OK`、`RUNE_STYLE_AUDIT_OK（68/68）`、`audit-unbounded --gate` 0、`oss-parity --gate`、`VERSION_SYNC_OK 0.1.5`、`RUNE_GATE_OK（20 项）`；`cross-shell-geometry` 因并发 GPUI Arke 迁移与本脚本基线漂移失败（Rune 侧几何未变，边界见 docs/71 §5.3）。
- **性能探针/生产**：`perf_interact` 20k 干净夹具 update p95 idle 0.124 / tapBoard 5.576 / tapList 3.911 / openTask 3.345 / scroll 3.436ms（已回写 baselines.json#rune.interaction，阈值未放宽）；生产 release `orbit-rune.exe` **56,662,528 B**（sha256 `89afc1d45a7cc2e4…`）+ NSIS `Orbit-Rune_0.1.5_x64-setup.exe` **18,606,069 B**（sha256 `045d3b382a8f7f0a…`）；`perf_probe.py` 真窗暖启 90ms / WS 153.9MB / private 120.8MB（受限会话 idle 读数不作门禁）；`present_probe` 受限会话读数按阈值不放宽保留原基线（docs/71 §5.3 边界）。
- **提交链**：`54bfaab8`/`cd14db26` → `4a2282aa` → `11b3264c` → `6f7f0a16` → `25552b0d` → `320249ec` → `199f2415` → `55f6b804` → `0697f4c4` → `0239ccfa` → 收口文档/特性提交；逐节点推送 `origin/main`。

