# 45 GPUI 端到端交付——present 探针门禁、交互缺陷修复与启动/渲染优化（R58，2026-12-24）

> **范围**：`apps/desktop-gpui`（GPUI 0.3.0 + GPUI Kit 1.1.0），以 `apps/desktop-tauri` 为**功能唯一基准**，
> 按「功能对齐 → UI 优化 → 性能优化」三阶段推进；系统/物理设备边界如实登记，不伪造读数。
>
> **上游/分支核查**：`main` 与 `origin/main` 同步（起点 `68d2beeb`），无其它分支可合并；crates.io 当前最新
> `gpui = 0.3.0` / `gpui-kit = 1.1.0`（GitHub `gpui-kit` 最新 release 亦为 `v1.1.0`，`gpui` 0.3.0 为最新发布），
> 精确锁版未变、无 vendor patch。

## 一、阶段一 · 功能对齐（Tauri 基准）

- **关于页版本真值**：`about_data.rs` 的 `orbit-core` 版本由硬编码 `0.1.4` 改为 `env!("CARGO_PKG_VERSION")`，
  `pure_logic` 断言与壳版本单一来源一致；关于页组件列表显示 `v0.1.5`。
- **排序 API 对齐**：`service::update_project_layout` 在「仅改 sort_order、不改父级」时改走
  `todo_api::update_todo_project_sort_order`；`gpui-parity` 共享 137→**138**、Tauri 独有 **24→23**、
  GPUI 独有 12，白名单移除该条。
- **首屏索引补全**：`apply_boot` 在 `Ready` 时拷贝 `snapshot.task_by_id` 与 `next_overdue_ms`（此前仅
  `reload` 拷贝，导致首次勾选/编辑的乐观 patch 失效并退化为全表 reload）。
- **交互/功能缺陷**：
  - Ctrl+0 不再触发 `u8` 下溢 panic（`logic::page_shortcut_index` 只接受 `1..=9`，补纯逻辑用例）；
  - 日期选择器 ± 步进同时回写 `hour_input`/`minute_input`（确认不再用旧文本覆盖）；步进钮 24px + aria；
  - `DatePicker`/`RepeatEditor`/新建/详情 `new_label` 纳入 Ctrl+Z 字段焦点让位；
  - 新建抽屉 `open`/`reset_draft` 清空 `new_label`/`subtask_input` 并补全全部草稿字段与脏判定；
  - 命令面板移除不可达的 `j/k` 导航分支（焦点在输入框，j/k 属查询文本）；
  - 标签管理补「取消编辑」、修正误导提示、单标签 12 色色板一键改色（Tauri `changeColor` 同口径）与
    色板 `aria_label`/hover；
  - 保存筛选器补齐 Tauri 6 档截止窗口（1/3/7/14/30/90 天）、清除区间、区间倒置校验、与「仅逾期/相对窗口」
    三互斥语义；
  - 任务描述 5000 字符上限（提交/保存按字符截断，CJK 安全）与详情/新建实时计数 `n/5000`；
  - 标签管理器新增单标签改色、色板可访问性；`pure_logic` 新增 5 项守卫（155→**156**）。

## 二、阶段二 · UI 优化（保持现有设计语言/几何基线）

- **按键冒泡双触发**：列表行 / 看板卡 / 矩阵行 / 表格行处理 Enter/Space 后 `stop_propagation()`，
  不再冒泡到根层列表导航二次触发（此前 Enter 打开详情后立即被根层关回）。
- **表格空态**：图标容器改 `bg(p.control)` + `border p.stroke` + `text_color(p.muted)`（修复 muted-on-muted
  不可见），并补主按钮「新建任务」调用宿主 `open_create`。
- **矩阵暗色可读**：四象限色改用 `Palette` 语义色（`danger/accent/warn/muted`），标题用 `p.ink`，
  罗马数字徽标用 18px 半透明底 + 12px 字号（原硬编码 `0x111114` 等暗色主题不可见）。
- **拖拽状态收尾**：修复侧栏拖拽松手取「起始宽度」导致弹回（改用实时 `sidebar_width`）；根级 `mouse_up`
  统一收尾详情宽度 / 侧栏宽度 / 表头列宽（`TableView::end_column_resize`），指针移出 8px/7px 热区松手
  不再残留拖拽态。
- **日期弹层**：宽度 300→368（对齐 Tauri picker 比例）、日格 34×42→44×48、农历/休班徽标改缩放字号、
  步进钮 24px + aria、月周日历行居中。
- **验证**：`docs/screenshots/gpui/r58-verify`（本机 gitignore：表格空态 / 矩阵 / 新建抽屉）目检通过；
  debug 到屏 E2E 21 步、release 到屏 E2E 21 步 ×2 通过；视觉基线 6 场景 `VISUAL_BASELINE_OK maxDistance=6`；
  `check-geometry` 1280×832 全项 OK。

## 三、阶段三 · 性能优化（动效/探针/运行时响应）

### 3.1 平台 present 探针（关闭 U3 缺失项）

- 新增默认关闭的 Cargo feature `present-probe = ["gpui-kit/profiler"]`（仅探针构建编译 gpui profiler，
  常规 release 不增依赖、不跑 profiler）；`OrbitApp` 在 `ORBIT_FRAME_TRACE=1` 时经
  `App::foreground_journal().collector()` 消费 `IntervalBoundary::Presented`，逐帧输出
  `present_us`（平台提交耗时）与 `frame_us`（dirty→present 端到端延迟）。
- `scripts/perf-probe.ps1` 新增解析与字段：`present_p50_ms` / `present_p95_ms` / `present_max_ms` /
  `present_samples` / `frame_p95_ms` / `frame_samples`；`perf-metrics/gpui-gate.mjs` 新增必填
  `presentP95Ms` / `frameP95Ms`（阈值均 16.7ms）并在 `--record-probe` 支持回写；`gpui-style-audit`
  新增探针锚点（**99→100/100**）。
- 实测（`--features present-probe` release，20k 夹具，真实窗口 80 步滚轮）两跑：
  `present p95 = 0.556 / 0.589 ms`（中位 **0.57ms**）；`dirty→present p95 = 6.103 / 6.441 ms`（中位 **6.27ms**），
  均 ≤16.7ms 帧预算；`render p95 = 0.731 / 0.818 ms`（profiler 特性开销略高于常规构建）。
  探针构建之后仅调整了后台轮询/心跳/窗口存档节流与 `phase_ready` 留痕（不位于渲染/present 路径）。

### 3.2 低风险热路径优化

- **帧/探针缓存**：`ORBIT_FRAME_TRACE` 并入 `OnceLock<ProbeEnv>`（去掉每帧 env 查询）；`startup_trace_once`
  先查 `OnceLock<bool>` 再抢全局 Mutex；表格 3 个截图环境变量并入 `OnceLock<TableProbeEnv>`；`quick_add_chips`
  空输入先判空再分配。
- **启动偏好**：`apply_shared_on_load` 在本地共享键与 `ui_preferences.json` 已一致时跳过 merge（去掉正常
  启动一次同步读+写+rename）；`initial_dark_for(&settings)` 复用已载入设置，去掉第二次 `settings::load()`。
- **快照装载单遍化**：`service::load_snapshot` 在计数单遍中同时产出 `task_by_id` 索引与 `next_overdue_ms`
  （去掉每次装载/重载的两次 100k 全表扫描）；`logic::QuickViewBounds` 预计算 Today/Week 日界并在
  `count_visible`/`build_list_projection` 复用（去掉逐任务 chrono 时区换算），Planned 桶 `today_day` 外提。
- **渲染期去重**：撤销 toast 改为借用 `self.undo_delete.as_ref()`（不再每帧深拷贝可能含数千 patch 的载荷，
  5s 展示期约 300 帧）；`apply_boot` 已补索引（同阶段一）。
- **后台节流**：单实例心跳落盘 2s→5s（卡死阈值 15s 保留 3 次余量）、窗口位置存档 3s→5s、后台轮询 1s→2s；
  `apply_boot` 增加 `phase_ready` 启动留痕便于后续归因。

### 3.3 常规 release 复采（2026-12-24，`target/release/orbit-gpui.exe`）

| 项目 | 结果 |
|---|---|
| 20k first_frame | 640 / 549 ms（两跑；阈值 750，历史干净基线 487ms 维持记录） |
| 20k 12s WS | 95.8 / 92.4 MB（阈值 128，P2 ≤100 档内） |
| 20k render p95 | 0.402 / 0.452 ms（阈值 2，P3 ≤1ms 档内） |
| 100k 12s WS | 126.5 MB（阈值 190，≤150 档内） |
| 100k render p95 | 0.465 ms |
| present / dirty→present p95 | 0.57 / 6.27 ms（present-probe 构建，阈值 16.7） |
| idle_cpu_s | 0.094–0.156 s/5s（见 §四 边界） |
| 产物 | exe **37,950,976 B（36.19MiB）** sha256 `45a95cb0e331c497…`；NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,314,475 B（9.84MiB）** sha256 `f8fbe71b7a8bc90b…` |
| 产物审计 | `RELEASE_ARTIFACTS_OK version=0.1.5 stale=0 missing=0` |

## 四、验证与边界

- **测试**：`pure_logic` **156 passed ×2**、`ui_behavior` **6 passed ×2**、`workflow` **3 passed ×2**；
  `cargo check --bins --examples`（常规 + `--features present-probe`）0；`clippy --lib -D warnings`（常规 +
  present-probe）0；`cargo fmt --check` 0。
- **到屏/门禁**：release `e2e-smoke` **21 步 ×2**；`check-geometry` OK；`visual-baseline` 6 场景 maxDistance=6；
  `gpui-parity` 138/23/12；`gpui-style-audit` **100/100**；`gpui-gate --gate` **14 项**；
  `parity-report` **14/14**；`ui-entry-parity`；`cross-shell-geometry`；`audit-unbounded` 0；
  `oss-parity`；`bump-version --check` 0.1.5；`release-artifacts-audit` OK。
- **如实边界**：
  - 当前宿主 `idle_cpu_s` 复采为 0.094–0.156s/5s（约 2%），与历史干净基线 0 不一致；探针日志确认空闲期
    无 `render_us`（无 UI 重绘），主因是官方 gpui 0.3.0 Windows `VSyncProvider` 每 vsync 唤醒的常驻线程
    与宿主调度；本轮未重写上游线程、未覆盖门禁 idle 基线；
  - 启动复采（549–640ms）高于历史干净 487ms，`startup_trace` 定位偏高在 `gpui_kit::init`（154→482ms）
    与窗口创建（483→647ms）平台段，阈值 750ms 内；`after_app_new` 仍 5ms；
  - DEV-only「测试数据」播种/清除仍为单次行内确认，未补 Tauri 的两段 3 秒冷静期（生产构建不出现）（**R59 已补齐两步确认 + 每步 3s 冷静期，见 `docs/46` §五**）；
  - 非 Windows 真机/签名升级/读屏与物理显示器阵列未在本机验证（沿用既有边界）。
