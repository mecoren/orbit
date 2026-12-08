# 18r GPUI 终局补全（列拖拽 / 单元格提示 / 字重 / 详情宽度）

> 触发：2026-12-08 用户再次要求「全面采用 GPUI + GPUI Kit；布局以本仓 Tauri 桌面版为准，
> 组件/样式/交互/动效/运行时性能以本地 Argus 为唯一基准 1:1 复刻；先出完整分阶段计划，
> 再按计划施工，每个大步骤提交主分支；最终交付可直接运行、可直接投产」。
>
> 口径继承 18d/18j/18k/18l/18m/18n/18o/18p/18q，不重新解释：**信息架构与功能面取 Tauri；
> 共享组件几何、材质、动效、交互语义与性能架构取 Argus 源码逻辑值**。18o §2.3 的裁决表
> （标题栏 48 / 侧栏 184 可拖 / 内嵌详情 348 / 状态栏 31 / 行高 30 / Toast 右下等）继续有效。
>
> 本文件是本轮唯一状态源：§2 差距、§5 提交记录、§6 证据随施工更新。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且可复跑 | `test --test pure_logic` 两次，≥ 基线 67 且含本轮新增用例 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（57 基线 + 58/59/60 三新景）全过并逐张目检 |
| O6 | 四项缺口全关 | X1/X2/W1/G1 均有代码 + 纯函数用例 + 截图/手工证据，无 TODO/占位 |
| O7 | 性能不劣于 18q | 20k 首帧 ≤350ms / WS ≤110MB / 空闲 ≤0.2s/5s / 滚动 p95 ≤2ms；50k 首帧 ≤400ms / WS ≤120MB / p95 ≤2ms（各 3 样本） |
| O8 | 文档收口 | 本文 §2/§5/§6、CHANGELOG Unreleased、README 索引、账本；main 已推送 |

## 1. 本轮基线（2026-12-08，HEAD `427bf58`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（5.94s） |
| `pure_logic` | 基线 **67 passed / 0 failed**（1.66s，18q 终验同数） |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release exe | 58,528,768 B（18r 产物，2026-12-08 19:32，`Finished release profile in 6m 08s`） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor 路径）/ Rust 1.100 |
| 18q 性能 | 20k 首帧中位 237ms / WS 88.2–88.6MB / 滚动 p95 0.525–0.618ms；50k 242ms / 112.3–112.5MB / 0.583–0.917ms |

## 2. 差距与处置（唯一状态源）

| # | 缺口 | 证据 | 处置 | 状态 |
| --- | --- | --- | --- | --- |
| X1 | 表头整列拖拽重排 + 邻列滑行 | `apps/desktop-gpui/src/views/table.rs:831` 表头仅排序/列宽拖拽；18q §6.4 登记下轮 | R1：`on_drag` 载荷 + 表头/表体 `paint_transform` 列偏移 + `ui::flip::Flips` 220ms；中点越过即交换，释放落位并落盘；抬起条贯通表头到行底 | ✅ `a04b163` |
| X2 | 表格截断单元格 hover 提示 | `views/table.rs` 无标题/项目/标签 Tooltip；18q §6.4 漏记（§2.4 有 X2 条目） | R2：`ui::tooltip::trigger` styled 变体；标题弹性列全量、项目/标签按估算截断挂提示；单元格提示最大宽 420 换行 | ✅ R2 |
| W1 | 字重档位只写盘不生效，且 UI 仅 3 档 | `theme.rs:26-37` 只有字号缩放；`app.rs:1276-1279` 只刷新设置页；`views/settings.rs:88-89,9302-9309` 三档 | R3：五档 300/400/500/600/700（默认 1）；根 `Font` 取全局基字重；显式 MEDIUM/SEMIBOLD/BOLD 绝对、显式 NORMAL 跟随基字重（Tauri `<html>` 继承语义） | ✅ R3 |
| G1 | 详情栏宽度区间与 Argus 现行源码不一致 | GPUI `theme.rs:135-138` 248–520；Argus `pages/details.rs:120-133` 300–560 且视口 45% 上限 | R4：300–560 + `min(max, viewport*0.45)`；默认 348 不变 | ✅ R4 |
| G2 | 表头列与表体单元格整体错位约 120px | 表头尾部是排序 select + 列选择钮 + 28 留白；表体行尾只有收藏 28，`title flex_1` 吃掉差值，导致同一列在表头/表体 x 不同（2026-12-08 截图实测） | R1 一并修复：表头/表体统一 `TRAILING_WIDTH=160` 尾部区，收藏钮在尾部区右对齐 | ✅ `a04b163` |
| D1 | 账本/文档漂移 | 18q §6.4 漏 X2；18p §6.4 未标 18q 已关闭；18m P7 行未回填；18 §9 进度表过时；根 `AGENTS.md` 无 GPUI 段；README 索引止于 18q | R5 统一回填 | ✅ `6ab0529` |

## 3. 阶段计划（T0 = 计划批准时刻）

| 阶段 | 时间节点 | 交付 | 验证 | commit |
| --- | --- | --- | --- | --- |
| R0 计划与基线冻结 | T0 → T0+30min | 本文件入库；§1 基线实测回填 | `check` 0；`pure_logic` 67；geometry ×1；`git status` 仅本文件 | `docs(gpui): 18r 终局补全计划与基线冻结` |
| R1 X1 表头整列拖拽重排 | T0+30min → T0+3h30min | `views/table.rs` 整列拖拽 + 邻列 220ms 滑行 + 抬起条；顺序落盘；G2 表头/表体尾部宽度统一对齐 | check/clippy/fmt 0；重排/落点纯函数用例；截图 58 拖动中 + 真实鼠标拖拽落位 | `feat(gpui): 表头整列拖拽重排与邻列滑行` |
| R2 X2 截断单元格 Tooltip | T0+3h30min → T0+5h00min | `ui/tooltip.rs` styled 变体 + 420px 换行；标题/项目/标签接提示 | check/clippy/fmt 0；截断估算用例；截图 59；滚动 p95 复测 | `feat(gpui): 表格截断单元格悬停提示` |
| R3 W1 五档字重全局生效 | T0+5h00min → T0+6h30min | 设置页五档；`theme::set_font_weight_level/body_weight()`；启动与切换即时生效 | check/clippy/fmt 0；档位映射用例；默认档零视觉差；档 0/4 截图 | `feat(gpui): 五档字重全局生效` |
| R4 G1 详情栏宽度对齐 | T0+6h30min → T0+7h00min | `theme.rs` 300–560 + 45% 视口钳制；拖拽/键盘/落盘共用 | check/clippy/fmt 0；clamp 用例；几何 `details=348` 不漂移 | `fix(gpui): 详情栏宽度对齐 Argus 300–560` |
| R5 D1 文档与账本回填 | T0+7h00min → T0+8h00min | README/18q/18p/18m/18/CHANGELOG/AGENTS.md/账本 | 互链无死链；无旧状态残留 | `docs(gpui): 18r 文档、CHANGELOG 与账本回填` |
| R6 终验与交付 | T0+8h00min → T0+11h00min | release 重建；60 景截图；20k/50k 各 3 样本；推送 main | O1–O8 全证据；`git log origin/main..HEAD` 为空 | `docs(gpui): 18r 终验证据、CHANGELOG 与账本收口` + `git push origin main` |

## 4. 关键实现设计

### R1 表头拖拽（只改 `views/table.rs`）
- 新增 `ColumnDrag { column }` 载荷、`ColumnDragGhost` 空视图；`TableView` 增 `column_flip: Flips`、
  `column_flip_generation`、`column_drag: Option<HeaderDrag>`、`column_lifted: Option<Column>`。
- `on_drag` 记抓取 x / 起点 / 可见列 places（读现有 `header_bounds`），`on_drag_move` 更新指针并
  以「拖动列中心越过邻列中心」循环交换 `order`；对被打动的列 `flips.moved(key, new_x-old_x)`。
- 表头单元格与每行对应列单元格按 `column_shift` 包 `paint_transform(offset x)`；抬起条为表容器内
  绝对浮层（`layer_strong` 底 + accent 0.45 描边 + accent 0.07 叠加），覆盖表头到行底。
- `on_drop` 落位：`flips.moved(dragged, final-place - reach)`，`persist_layout`；减少动效时直接归零。
  标题列与行尾操作列固定不参与；隐藏列跳过。

### R2 Tooltip
- `ui/tooltip.rs` 增 `trigger_styled`（保留 500ms 延迟 / 300ms 宽限 / 全局 `TooltipHost`），并给
  `TooltipHost::show` 增可选最大宽；单元格提示取 Argus `tips.rs:28-29` 的 420px 换行，其余提示仍单行自然宽。
- `views/table.rs`：标题（弹性列）全量挂；项目/标签用纯函数按 CJK≈12px、ASCII≈6.2px 估算，仅截断时挂。
- 行虚拟化下只挂可见行；R6 复测滚动 p95，若回退改行级 tracker。

### R3 字重（Tauri 真值）
- Tauri：`FONT_WEIGHT_LEVELS` = 细 300 / 常规 400 / 中等 500 / 半粗 600 / 粗体 700，默认 1；
  `<html>` 内联 `font-weight` 全局继承；`font-medium/semibold/bold` 等显式类不随档位变化；
  `--app-font-weight` 是无消费方的死变量，不复制。
- GPUI：`theme::set_font_weight_level(level)` 存 0..=4（clamp），`theme::body_weight()` 返回映射
  `FontWeight`；`fonts::build` 与 `text_width` 测量字体同源；设置页五档按钮自身用绝对字重预览；
  `FontWeightChanged` 立即 `theme::apply` + notify；启动按 settings 应用。
- 显式 `FontWeight::NORMAL`（3 处命名 + 2 处条件）改 `body_weight()`；MEDIUM/SEMIBOLD/BOLD 保持绝对。

### R4 详情栏
- `clamp_details_width(width, viewport_width) = width.clamp(300, 560).min(viewport * 0.45)`；
  拖拽、键盘步进、settings 读取共用；`DETAILS_WIDTH = 348` 不变。

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| R0 | `14a7033` | 本文件入库 + §1 基线 |
| R1 | `a04b163` | 表头整列拖拽重排 + 邻列 220ms 滑行 + G2 列对齐 |
| R2 | `5385406` | 截断估算 + trigger_styled/420px 换行 + 表格标题/项目/标签提示 |
| R3 | `f91be0f` | 五档字重全局生效 + 外观页预览 + Markdown 正文 |
| R4 | `12af9ae` | 详情栏 300–560 + 视口 45% 上限 |
| R5 | `6ab0529` | 文档/CHANGELOG/账本回填（终验前） |
| R6 | `a75df78` | 终验证据回填 + `main` 推送（427bf58..a75df78） |

## 6. 验收证据

### 6.1 构建与静态检查

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（2.99s） |
| `clippy --lib -- -D warnings` | 退出码 0（2.03s） |
| `fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **71 passed / 0 failed**（1.37s / 1.34s） |
| `check-geometry.mjs` ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release | `Finished release profile in 6m 08s`，`orbit-gpui.exe` **58,528,768 B**（2026-12-08 19:32） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor）/ Rust 1.100 |

### 6.2 截图

- **60 / 60 场景全过**（`ok=60 failed=0`，1936×1040，Per-Monitor V2）；
  本机目录 `docs/screenshots/gpui/2026-12-08-18r-final/`（gitignore）。
- 本批新增：58 表头拖动中（抬起条贯通、表头/表体列对齐、邻居内容留空）、
  59 单元格提示（420px 两行换行）、60 粗字重列表；16 外观页五档字重逐档预览；
  04 表格正常态验证表头列与表体单元格逐列对齐。
- 58 发布构建截图里真实 hover 的项目单元格提示同时出现（`历史项目 1999-2018`），
  证明 `tooltip::trigger` 在 release 下正常；59 为合成锚点的换行档证据。
- **输入注入边界**：本机会话后期无法把合成鼠标按键投递给非前台窗口（`mouse_event`
  的侧栏点击不生效；`PostMessage` 点击侧栏可切换未分组，但拖拽需要物理按键/capture）。
  表头真实拖拽已在 debug 构建成功一次并落盘（`table_column_order` 由
  project→labels 变 labels→project），release 端以合成拖动截图 + 纯函数用例验收。

### 6.3 性能

安静窗口 3 样本（无 cargo/rustc；20k 用列表视图与 18q 基线同口径）：

| 规模 | 首帧 ms（中位） | WS MB | 稳态空闲 s/5s | 滚动 p50 ms | 滚动 p95 ms | 滚动 max ms |
| --- | --- | --- | --- | --- | --- | --- |
| 20k（列表） | **251 / 237 / 331（251）** | **88.2–88.5** | 0.000–0.016 | 0.401–0.438 | **0.600–0.676** | 6.3–7.5 |
| 50k（列表） | **223 / 247 / 206（223）** | **112.3–112.8** | 0.000 | 0.431–0.463 | **0.735–0.830** | 18.1–22.9 |

- 与 18q 基线对照：20k 首帧中位 237→251ms（+14ms，仍 ≤350）、WS 同档（88.2–88.5 vs 88.2–88.6）、
  p95 0.525–0.618→0.600–0.676ms；50k 首帧中位 242→223ms、WS 同档、p95 0.583–0.917→0.735–0.830ms。
  四项均在 O7 阈值内，无回退性差异。
- **补充口径**：20k 表格视图（列多 + 单元格提示）首帧 218/241/220（中位 220ms）、
  WS **93.8–95.5MB**、p95 0.501–0.681ms；仍 ≤110MB，说明 +5MB 来自表格视图而非公共路径。

## 7. 边界与不重复施工

- 18o §2.3 的壳层布局差异（标题栏 48 / 侧栏 184 / 详情 348 / 状态栏 31 / Toast 右下 / 设置 13 分区等）继续有效。
- 18q §6.4 的库滚动条、文本缓存、50k 全量装载、X4 SectionRail、X5 图表系统等登记边界不变。
- Argus 是进程监控器，跨域绝对性能数字不对拍；「性能 1:1」按共享组件参数 + 本仓 20k/50k 四项指标验收。
- **拖拽绘制层级**：Argus 抬起条/被拖列用 deferred priority 2/3；本仓虚拟列表行在重放层之后绘制，
  实测需 priority 10/20 才稳定压住邻居，参数已写在 `views/table.rs` 注释里，视觉与 Argus 同档。
- **列宽 45% 下限**：`clamp_details_width` 与 Argus 同式先 clamp(300,560) 再取 45% 视口；
  窗口窄于 667px 时会低于 300，但本仓窗口最小 900px，实际不可达。
- **单元格提示**：标题列全量挂（500ms 延迟），项目/标签按估算仅在可能截断时挂；
  行虚拟化下只对可见行注册 hover，不改变滚动 p95 预算。
- **字重**：只把显式 `FontWeight::NORMAL` 接到 `body_weight()`；`MEDIUM/SEMIBOLD/BOLD`
  保持绝对，与 Tauri「根 font-weight 继承、显示档 class 不随动」一致；`--app-font-weight`
  是 Tauri 侧死变量，未复制。
- **表头/表体列对齐**：统一 `TRAILING_WIDTH=160` 后，表头排序/列选择钮与表体收藏钮共用同一尾部区；
  该修复改变表格列起始 x（相对 18q 基线左移约 120px），属修正既有偏差，不是回归。
