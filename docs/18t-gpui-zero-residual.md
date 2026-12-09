# 18t GPUI 增量清零（18s 尾项 + 三路审计）

> 触发：2026-12-09 用户要求「全面采用 GPUI + GPUI Kit；布局以本仓 Tauri 桌面版为准；
> 组件/样式/交互/动效/运行时性能以本地 Argus 为唯一基准 1:1 复刻；先出完整分阶段计划，
> 再按计划施工，每个大步骤提交主分支；最终交付可直接运行、可直接投产」。
>
> 口径继承 18d–18s，不重新解释：**信息架构与功能面取 Tauri；共享组件几何、材质、动效、
> 交互语义与性能架构取 Argus 源码逻辑值**。18o §2.3 的裁决（标题栏 48 / 侧栏 184 可拖 /
> 内嵌详情 348 / 状态栏 31 / 行高 30 / Toast 右下等）与 18q §6.4 的登记边界继续有效。
>
> 设计规格：`docs/superpowers/specs/2026-12-09-gpui-zero-residual-parity-design.md`。
> 本文件是本轮唯一状态源：§2 差距、§5 提交记录、§6 证据随施工更新。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且只增不减 | `test --test pure_logic` 两次，≥ 本轮开工基线 77 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（60 基线 + 本轮新增景）全过并逐张目检 |
| O6 | 审计项清零 | 18s 尾项 + 三路审计 P0/P1/P2 均有 ✅ 或源码/实测证明的不适用结论 |
| O7 | 性能达标 | 20k 首帧中位 ≤350ms、WS ≤110MB、空闲 ≤0.2s/5s、滚动 p95 ≤2ms；50k 首帧中位 ≤400ms、WS ≤120MB、滚动 p95 ≤2ms（各 3 样本） |
| O8 | 长时资源稳定 | 空闲/滚动/切页无单调增长；关闭大页面可释放主要对象 |
| O9 | 文档和 Git 收口 | 18s 尾项、CHANGELOG、README/账本与 main 提交一致 |

## 1. 本轮基线（2026-12-09，HEAD `25d1f6c`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（6.61s） |
| `pure_logic` | **77 passed / 0 failed**（1.51s，本轮开工实测） |
| `check-geometry.mjs` | 退出码 0：`OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34`（开工时 `target/release` 不存在，用 debug exe 实测；终验重建 release 后复跑） |
| release | 开工时 `target/release` 缺席（上一轮产物已清理）；T6 重建并以终验数据回填。18s 终版记录为 59,163,136 B（HEAD `5764394`） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor 路径）/ Rust 1.100 |
| 18s 性能 | 20k 首帧中位 287ms / WS 88.1–88.4MB / p95 0.621–0.667ms；50k 297ms / 112.3–112.5MB / p95 0.623–0.784ms |

## 2. 差距与处置（唯一状态源）

> 18s §7 登记尾项 + 2026-12-09 三路只读审计（Tauri 功能面 / Argus 原语 / 性能数据链）。
> 审计回传后本节按 P0/P1/P2 定档并逐项关闭；不适用项给源码依据。

### 2.1 18s 尾项

| # | 缺口 | 证据 | 处置 | 状态 |
| --- | --- | --- | --- | --- |
| P3 | 时间轴块整列渲染（N 天 × 24h 网格 + 全部块） | `app.rs:11483` 起 timeline 卡片；18s §7 登记「ScrollHandle 变更不触发 render」 | 可视窗逻辑纯函数 + 滚动驱动窗口（迟滞扩窗）+ 刻度/网格/块按窗裁剪 | 待施工 |
| P5 | `ListRow` 自带整份任务拷贝，且行缓存再投影一份 `Rc<Vec<Task>>` | `logic.rs:276` `Task(TodoTaskListItem)`；`app.rs:5589` 懒投影 | 行改 `Task(usize)` 索引 + 行缓存持有唯一 `Rc<Vec<Task>>`（行与投影共用） | 待施工 |
| B16 | 菜单 `detail` 第二列缺 API | `ui/menu.rs` `MenuItem` 无 detail；18s §7 登记「暂无调用方」 | 按 Argus `menus.rs:342/1209` 补 detail（右对齐 faint 12px + 宽度测量）并接真实调用方 | 待施工 |
| T0 | 时间轴首屏滚动可能被布局前 `set_offset` 丢弃 | `app.rs:994` / `app.rs:11773` | 布局完成后下一帧补一次定位（`on_next_frame`），并加 `ORBIT_START_TIMELINE_SCROLL` 验收钩子 | 待施工 |

### 2.2 三路审计新发现

审计回传后回填（A/B/P 系列，file:line 证据）。

## 3. 阶段计划（T0 = 本文件入库时刻）

| 阶段 | 时间节点 | 交付 | 验证 | commit |
| --- | --- | --- | --- | --- |
| T0 计划与基线冻结 | T0 → T0+30min | 本文件入库；§1 基线实测回填 | check 0；pure_logic ≥77；geometry OK；`git status` 仅本文件 | `docs(gpui): 18t 增量清零计划与基线冻结` |
| T1 三路审计定档 | T0+30min → T0+1h | §2.2 审计表落定（P0/P1/P2 + file:line） | 每条可施工/可证伪；与 18s 已关闭项去重 | 并入 T2 首个 commit |
| T2 时间轴窗口化与首屏滚动（P3/T0） | T0+1h → T0+3h | `logic::timeline_visible_window` 等纯函数；`app.rs` 窗口裁剪；首屏定位补帧；截图 61 | check/clippy/fmt 0；窗口/覆盖/块相交用例；截图 61 滚动到 13:00 无空图；滚动 p95 复测 | `perf(gpui): 时间轴可视窗裁剪与首屏定位` |
| T3 ListRow 单一来源（P5） | T0+3h → T0+6h | `ListRow::Task(usize)`；行缓存唯一任务 Rc；投影零额外拷贝 | check/clippy/fmt 0；全部行序/分组用例迁移；20k WS 前后对比 | `perf(gpui): ListRow 索引化与任务单一来源` |
| T4 菜单 detail 与审计原语项（B16） | T0+6h → T0+8h | `MenuItem.detail` + 测量/渲染；真实调用方；审计原语 P0/P1 | check/clippy/fmt 0；宽度测量用例；截图 62 | `feat(gpui): 菜单 detail 第二列` |
| T5 审计功能面/性能项 | T0+8h → T0+11h | 三路审计 P0/P1 逐项关闭 | 每项：定向用例 + 截图/手工证据 | 单功能独立 commit |
| T6 终验与交付 | T0+11h → T0+13h | release 重建；全量截图；20k/50k 各 3 样本；文档/账本；推送 main | O1–O9 全证据；`git log origin/main..HEAD` 为空 | `docs(gpui): 18t 终验证据与收口` + `git push origin main` |

## 4. 关键实现设计

### T2 时间轴可视窗（只改 `logic.rs` + `app.rs`）

- 纯函数（`logic.rs`）：
  - `timeline_visible_window(offset_y, viewport_h, grid_h, buffer) -> (start, end)`：上下各留 1h
    缓冲后钳制到 `[0, grid_h]`。
  - `timeline_window_covers(window, offset_y, viewport_h) -> bool`：窗口未覆盖当前视口才扩窗，
    避免滚动每像素都重渲染。
  - `time_block_intersects(top, height, window) -> bool`：块体与窗口相交判定。
- `app.rs`：`timeline_window: Cell<(f32, f32)>`；滚动事件（纵向）读
  `timeline_scroll.offset()` 与 `bounds().size.height`，未覆盖则扩窗 + `cx.notify()`；
  刻度列、每小时网格线、块体都按窗口过滤；块体车道分配仍基于全日块集（车道稳定）。
- 首屏定位：启动记录 `timeline_pending_scroll: Cell<bool>`；时间轴卡片首次渲染后
  `window.on_next_frame` 里按 `max_offset` 重新 `set_offset` 并清标记。
  `ORBIT_START_TIMELINE_SCROLL=<hour>` 在同一次补帧里覆盖目标小时（验收截图/探针）。

### T3 ListRow 索引化（`logic.rs` + `app.rs`）

- `ListRow::Task(usize)`，索引目标 = 行缓存里的 `Rc<Vec<TodoTaskListItem>>`（过滤+排序后的
  可见任务，唯一副本）。
- `logic::build_list_projection(...) -> ListProjection { rows, tasks }`：过滤/排序只产出
  索引；分组（逾期段/计划内/Logbook）按索引分桶；`build_list_rows` 的测试调用改为
  读 projection。
- `RowsCache`：`tasks` 从懒 `RefCell<Option<Rc<Vec<Task>>>>` 改为随行缓存一起构建的
  `Rc<Vec<Task>>`；`visible_tasks_shared()` 直接返回它。渲染/导航/FLIP/键盘目标按索引解析。
- 收益：20k 任务下列表行缓存不再整份克隆任务，投影不再二次克隆；行模型只剩段头 + usize。

### T4 菜单 detail（`ui/menu.rs`）

- `MenuItem.detail: Option<SharedString>` + `.detail()`；`measure` 计入
  `GAP + width(detail, hint)`；渲染为 `ml_auto` 的 faint 12px 文本（与 Argus
  `menus.rs:1209-1218` 同款，位于子菜单 chevron 之前）。
- 真实调用方：任务右键「标签」子菜单行尾显示当前挂载数（如 `2/5`），证明 API 可用。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| T0 | 本文件 | 计划与基线冻结 |

## 6. 验收证据

施工中回填。
