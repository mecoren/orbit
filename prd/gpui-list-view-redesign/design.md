# 设计文档：GPUI 列表视图布局重设计（参考 Tauri 列表视图）

## 一、需求理解

普通列表视图（非 Logbook、非表格）从「表格式列头 + 固定列 + 32px 紧凑行」改为参考 Tauri `task-list-view.tsx` 的「双行留白式」任务行：左侧 20px 勾选框、中间标题 + 元信息两行、右侧悬停显现的行尾操作，行高提升至标准 56px，并跟随密度三档；表格视图与 Logbook 账本视图保持原样。

## 二、关键技术决策

### 1. 行高：新增独立 token 与密度档，不改既有 `row_height()`
- `ui/tokens.rs` 新增 `LIST_ROW_HEIGHT: f32 = 56.`；`theme.rs` 新增 `list_row_height()`：紧凑 44 / 标准 56 / 宽松 64。
- 既有 `row_height()`（24 / 32 / 40）继续供表格视图与 Logbook 账本使用；首帧几何探针 `row=32` 与 `scripts/check-geometry.mjs` 基线不受影响。
- `logic.rs` 新增列表行布局常量（供行渲染与测试共用，不写裸魔法值）：
  - `LIST_ROW_CHECKBOX: f32 = 20.`（勾选框边长）
  - `LIST_ROW_CHECK_SLOT: f32 = 32.`（勾选框槽宽：20 框 + 12 间距）
  - `LIST_ROW_TRAILING_WIDTH: f32 = 56.`（行尾两枚 24px 按钮 + 8px 间距）
  - `LIST_PRIORITY_BAR_WIDTH: f32 = 4.`（多选态优先级竖条宽）

### 2. 虚拟列表行高与缓存键
- `queries.rs` 的 `visible_rows()` 行高数组：`ListRow::Task(_)` 在「普通列表」条件（`prefs.view_mode == ViewMode::List && selection.quick_view() != Some(QuickView::Done)`）下取 `theme::list_row_height()`，其余（表格 / Logbook）仍取 `theme::row_height()`。
- 关键点：`navigation.rs::set_view_mode` 当前不清 `rows_cache`，且缓存比对键不含 `view_mode` —— 行高改为与视图模式相关后，必须把 `view_mode` 纳入 `RowsCache` 判定（`rows_cache_key` 或缓存比较条件补 `cached.view_mode == self.prefs.view_mode`），否则 表格→列表 切回时行高与虚拟滚动尺寸会沿用旧缓存。密度变化已由 `set_density` / `DensityChanged` 清缓存；Logbook 切换已由 `selection` 区分。
- FLIP 归位、滚动条内容高、导航索引均复用同一份 `sizes`，无需另改；Logbook 吸顶日头仍用 `row_height()`（Logbook 未变）。

### 3. 渲染分流：保留旧行，新增双行列表行
- `TableLayout` 保持 `List / Table` 两值；`cards.rs::render_list_row` 中 `ListRow::Task` 按 Logbook 分支：
  - Logbook（`quick_view == Done`）→ 现有 `task_row(TableLayout::List, …)`（账本列式行，零改动）；
  - 普通列表 → 新增 `task_row.rs::list_task_row(…)`（双行留白行）。
- `task_row` 的表格分支保持不变。
- 交互代码复用：把两类行共用的「勾选框单元」（20px/18px 尺寸参数化、读屏语义 `task-checkbox-{id}`、键盘 Space/Enter、点击切换完成/多选、完成弹跳动画）抽为私有辅助方法，两类行共享同一套行为与无障碍锚点，避免两处漂移。
- `cards.rs::list_card`：普通列表不再调用 `column_header(TableLayout::List)`；Logbook 仍保留账本列头。

### 4. 新列表行视觉规格（标准密度，全部走 `theme::font` / `p.*` 语义色）

```
┌ px=16 ─────────────────────────────────────────────────────────────── px=16 ┐
│ [□ 20px] 12  电费查询                                          [🌅] [★] 56px │
│              已逾期  家庭/工作   📁 生活   ⏰ 09:00   🕐 已逾期 9 天            │
└ 行高 56px（紧凑 44 / 标准 56 / 宽松 64）· 底部极浅分隔线 p.stroke.opacity(0.35) ┘
```

- 行容器：`h(list_row_height())`、`px(list_inset())`、`gap(12px)`、全宽悬停 `p.hover`、选中/光标 `p.accent_soft()`、底部 1px `p.stroke.opacity(0.35)`；无列头、无竖线。
- 勾选框：`widgets::checkbox_sized(&p, done, ring, LIST_ROW_CHECKBOX)`；未完成 `ring = theme::priority_color(task.priority)`（优先级由勾选框描边承载，不再设优先级列）；完成态沿用现有控件。
- 多选态：同一位置切为多选框（现有 `checked_state = marked` 逻辑）；行左缘绝对定位 4px 宽圆角竖条，颜色 `priority_color(task.priority)`，上下内缩 10px。
- 内容列：`flex_1 min_w_0 flex_col justify_center gap(2px)`：
  - 标题：`theme::font(FONT_MD)`（15px）、`FontWeight::MEDIUM`、单行截断；done 时 `p.faint` + 删除线；搜索高亮走新增 `widgets::highlighted_text_weight`（基础字重 medium，命中片段半粗体，搜索时字重不跳变）。
  - 元信息行：`theme::font(FONT_XS)`（12px）、`gap(6px)`、`items_center`、`p.muted`/`p.faint`；仅在有内容时渲染：
    1. 已逾期胶囊：`bg danger 10%`、`text danger`、11px medium、圆角 `radius_chip`、`px 5 py 1`（沿用现有胶囊样式）；
    2. 标签胶囊：沿用现有 h18–20px 药丸、`p.tag_bg` / `p.tag_fg`，最多 2 枚 + `+N`；
    3. 描述图标（`icons::WRAP` 12px，开启描述预览时保留延迟 tooltip）；
    4. 重复图标（`icons/repeat.svg` 12px）；
    5. 关联图标（`icons/link.svg` 12px）；
    6. 项目：`icons::FOLDER` 12px（项目色）+ 项目名 12px muted，`max_w(140px)` 截断；
    7. 提醒：铃铛/红铃 12px + `HH:mm`（已触发红色，沿用现有 `logic::display_reminder`）；
    8. 截止：`icons::CLOCK` 12px + `date_utils::format_due_label`，逾期整段红（图标 + 文字），done 弱化；
    9. 子任务进度：`icons/list-checks.svg` 11px + `NN%`；
    10. 预计时长：新增 `icons::TIMER = "icons/timer.svg"` 11px + `format_minutes_short`。
    - 逾期仅染红「已逾期胶囊 + 截止项」，标签保留自身色，避免整行泛红影响可读性。
- 行尾：固定宽 `LIST_ROW_TRAILING_WIDTH`（56px，2×24 按钮 + 8px gap），不随显隐变化，避免标题区域跳动。
  - 我的一天（`icons::SUNRISE`）：今日已加入 → `theme::my_day_hex()` 常显；收藏（`icons::STAR`）：已收藏 → `theme::favorite_hex()` 常显；
  - 非激活态默认 `opacity(0.)`，行注册 `.group(SharedString::from(format!("list-row-{id}")))`，按钮外层 `.group_hover(group, |s| s.opacity(1.))`（与 `matrix_view.rs` 星标同款）；当前行被选中/光标所在时同样常显（键盘导航与 a11y 可见）。
- 交互与动画：完整复用现有行的点击/键盘/右键/拖拽插入线/完成闪底/完成弹跳/FLIP 归位逻辑；元素 id 仍为 `("task-row", id)`、勾选单元仍为 `("check-cell", id)` 与 `task-checkbox-{id}`。

### 5. 分组头（`cards.rs::group_header`）
- 行高、折叠、计数、顺延菜单不变；左右内边距从 `10px` 改为 `theme::list_inset()`，与新行文字/勾选框对齐。
- 逾期分组头左侧使用新增 `icons::TRIANGLE_ALERT = "icons/triangle-alert.svg"`（13px、danger）替代圆点；非逾期分组（先前 / 今天 / 明天 / 稍后）仍用 7px 圆点。

## 三、实现步骤

1. 在 `prd/gpui-list-view-redesign/` 落盘需求与设计文档（本文件）。
2. `ui/tokens.rs` / `theme.rs` / `logic.rs` 新增列表行高、布局常量与 `theme::list_row_height()`；`tests/pure_logic.rs` 先补密度三档与常量断言。
3. `queries.rs` 行高数组按普通列表 / 其他模式分流，并把 `view_mode` 纳入 `RowsCache` 判定；`cards.rs::list_card` 普通列表去掉列头、`render_list_row` 分派新行。
4. `task_row.rs` 抽取共享勾选框单元并实现 `list_task_row`（两行布局 + 行尾 hover 显隐 + 多选竖条）；`widgets.rs` 增补 `icons::TIMER` / `icons::TRIANGLE_ALERT`。
5. `cards.rs::group_header` 对齐内边距并换逾期警示图标；运行 `pure_logic`、`cargo check` / clippy / fmt、`ui_behavior` 回归，并实机截亮/暗主题图目检（列表、分组、多选、搜索高亮、空态）。

## 四、边界条件与潜在风险

- **视图切换缓存残留**：`set_view_mode` 不清 `rows_cache`；行高与 `view_mode` 绑定后必须把 `view_mode` 放入缓存比对键，否则列表↔表格切换时虚拟列表尺寸错误（首要风险，步骤 3 必做）。
- **几何探针基线**：`check-geometry.mjs` 期望 `row=32 / group_header=30 / table_header=30`；`theme::row_height()` 与 `group_header_height()` 保持不变即可通过，不新增探针字段。
- **Logbook 吸顶日头**：`list_body` 中 `logbook_sticky_header` 传 `theme::row_height()`；Logbook 行高未变，无需调整。
- **元信息溢出**：项目名、标签过长时需截断，避免挤出行尾槽位或撑高行；元信息行固定单行不换行（`flex` 不换行 + 截断/Flex 收缩）。
- **无元信息任务**：行高固定不变，标题在行内垂直居中，避免行高跳动。
- **行尾按钮可见性**：`group_hover` 仅在悬停时显现；对已激活（我的一天 / 收藏）与当前选中/光标行强制常显，保证可发现性与键盘导航体验；按钮占位固定不造成布局抖动。
- **性能**：仍走 `v_virtual_list` 仅渲染可见行；元信息仅在存在字段时构建；不新增每帧分配或全量扫描。
- **测试常量守卫**：`pure_logic.rs` 中 `ROW_DUE_WIDTH` / `LOGBOOK_*` 等常量仍被表格与 Logbook 消费，保持不变；新增常量补充断言即可。
