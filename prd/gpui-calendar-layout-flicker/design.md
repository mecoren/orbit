# 设计文档：GPUI 日历页布局、顶部控件犄角与切换闪动优化

## 一、需求理解

修掉日历页三处可见问题：右栏任务行没有铺满面板（行宽被虚拟列表按内容量成 320px）；顶部「开始/截止」+「月/周/时间/年/议程」分段控件在圆角处露出方形蓝角（犄角）且双重描边；滚轮翻页/切换视图时整页从 25% 不透明度淡入并横移，形成闪动。

## 二、关键技术决策

### 1. 右栏行铺满：补 `.w_full()`（不改虚拟列表行高）

- gpui-base `v_virtual_list` 明确约定：`item_sizes` 只用高度，行宽由测量行根推断，行根需 `.w_full()` 才铺满视口宽度。
- 在 `calendar_task_row`、`calendar_day_header`（议程分支 + 右栏分支）、`CalendarPanelRow::Month` 的行根 added `.w_full()`。这会让行内 `flex_1` 标题列吸收剩余宽度，行尾时刻/逾期徽标/「N 条」/「今天」/分隔线自然贴到面板右缘。
- 保留 `sizes` 的固定宽字段（文档说明只取高度，不做无谓改动）；月/周 50:50 分栏与行高常量保持 Tauri 对齐口径。

### 2. 顶部分段控件：统一为 Arke 风格内嵌胶囊轨道

- 当前问题本质：外层 `rounded + overflow_hidden` 裁不了子背景圆角，内层选中项是直角实心块，必然在圆角处露出蓝角；两个独立边框组相邻又强化了接缝。
- **选定方案**：把「日期口径」和「视图模式」合并到同一个分段轨道：
  - 轨道：`h(32) p(2) gap(2) rounded(radius_segment_track=8)`，底色沿用页面视图切换器口径：浅色 `p.on_card(p.ink.opacity(0.06))`、深色 `p.background`；不依赖 `overflow_hidden` 裁剪。
  - 选项：`h(28)`，带文字项 `px(10)`、图标 14 + 间距 6，纯文字项 `px(10)`；`rounded(radius_segment_pill=6)`；文字 12px。选中项 `bg(p.accent) + text_color(p.on_accent)`；未选中透明底 `p.muted`，hover `p.hover + p.ink`。胶囊天然内缩轨道 2px，任何位置都不会让背景碰到轨道外缘。
  - 分组：日期口径组与视图档组之间放 `w(1px) h(14px) bg(p.stroke)` 竖分隔；时间轴模式的跨度组（日/三日/周/两周）同样用内嵌胶囊，左右以同款竖线分隔。
  - 保留 `calendar_date_field_toggle` / `calendar_mode_bar` 的交互入口语义与 DOM 级 id（`cal-field-*`、`cal-mode-*`、`cal-span-*`）、`role`/`aria_label`/点击落盘逻辑；`calendar_toolbar` 中两者包在同一个轨道容器里，时间轴档隐藏日期口径组时轨道只剩视图档（无前导分隔线）。
- **放弃方案**：保留两个带边框圆角容器，仅给首尾选中项补内圆角。仍存在双边框视觉割裂、切到中间项/时间轴跨度组时需要维护多套首尾圆角，且与页面其它 Arke 分段控件不统一。

### 3. 去闪动：不透明度假象、缩小动画作用域、区分即时与方向翻页

根因是两处整页/整卡 `with_animation` 以 `opacity(0.25 + 0.75 * progress)` 起步且 key 随月份/子模式变化，每次操作都重播淡入。

- **纯函数口径**（放进 `ui/motion.rs`，供实现与单测共用）：
  - `slide_only_offset(dir: f32, progress: f32, distance: f32) -> f32`：`dir == 0.` 时恒 0（即时），否则 `dir.signum() * distance * (1. - progress.clamp(0, 1))`；
  - `slide_only_opacity() -> f32` 恒为 1（切换不再改不透明度），或直接在渲染里不调用 `.opacity(...)`，并补源码守卫防止 `0.25 + 0.75` 回流。
  - 先写失败测试（`tests/pure_logic.rs`）：`dir=0` 任意进度偏移 0；`dir=±1` 起点 ±12、终点 0；不透明度恒 1。
- **日历（`calendar_view.rs`）**：
  - `calendar_card` 中工具栏 + 今日条始终直接挂在 `container` 上，不再参与任何动画；
  - 仅内容 `card` 在 `dir != 0.` 时包一层 `with_animation`，动画只应用 `slide_only_offset`（相对定位 `left`），不加淡入；`dir == 0.` 直接返回无动画内容（即时落位）；
  - 语义调整：`calendar_reveal_dir == 0.` 从「淡入」改为「不播动画」。滚轮 `apply_calendar_wheel`、模式条切档、点击月份标题进年视图、年视图迷你月点击、议程跳转、回到今天、时间轴回到今天等全部置 0（即时）；仅月/周/年/议程的上一页/下一页、时间轴范围前后翻页保留 ±1 轻横移（180ms 弹簧，无淡入淡出）。
  - `set_view_mode` 切主视图时把 `calendar_reveal_dir` 归 0，避免切回日历时沿用上次翻页方向。
- **主视图切换（`todo_page.rs` / `navigation.rs`）**：
  - `todo_card` 的 `view-switch` 动画去掉 `.opacity(0.25 + 0.75 * progress)`，仅保留 `slide_only_offset` 控件的方向轻横移（277/280ms 弹簧，减弱动效直接落位）；
  - 保留 `view_switch_seq` / `view_switch_dir` 方向计算，避免无关改动。
- **门禁更新（`perf-metrics/gpui-style-audit.mjs`）**：
  - 既有「视图方向感知」「日历期间方向转场」锚点继续满足（字段、`CALENDAR_PERIOD_MS`、`spring_ease` 保留）；
  - 新增守卫：`calendar_view.rs` / `todo_page.rs` 不得出现 `0.25 + 0.75` 整页淡入；`calendar_task_row`、`calendar_day_header` 行根必须包含 `.w_full()`；顶部工具栏必须使用 `radius_segment_track()` / `radius_segment_pill()` 内嵌胶囊且不再对整条分段组依赖 `overflow_hidden` 裁剪选中块。

### 4. 测试与验证

- `tests/pure_logic.rs` 新增：`slide_only_switch_has_no_page_flash`（`dir=0` 即时、`±1` 位移端点、恒不透明）。
- 验证命令：`cargo fmt --check`、`build_gpui.bat check --bins --examples`、`build_gpui.bat clippy --lib -- -D warnings`、`pure_logic`、`workflow`、`ui_behavior`、`node perf-metrics/gpui-style-audit.mjs`。
- 实机（debug 测试数据目录）截图/目检：顶部控件无方形角、右栏行尾对齐、连续滚轮翻月无整页发白。

## 三、实现步骤

1. 落盘本目录 `requirements.md` / `design.md`，用户确认后开工。
2. `ui/motion.rs` 新增 `slide_only_offset`（+ 常量复用 `VIEW_SLIDE_PX` / `CALENDAR_PERIOD_MS`）；`tests/pure_logic.rs` 先写失败用例。
3. `calendar_view.rs`：
   - 行根补 `.w_full()`；
   - 重写工具栏分段控件为统一内嵌胶囊轨道 + 分隔线，删除旧的 `overflow_hidden` 方形选中块；
   - 重写 `calendar_card` 动画作用域与不透明度；把滚轮、模式切换、跳转置为即时，仅翻页按钮保留轻横移。
4. `todo_page.rs` 去掉 `view-switch` 的不透明度淡入；`navigation.rs::set_view_mode` 复位 `calendar_reveal_dir = 0.`。
5. 更新 `perf-metrics/gpui-style-audit.mjs` 守卫并跑全量检查 + 实机截图目检。

## 四、边界与风险

- **GPUI 圆角裁剪**：不依赖 `overflow_hidden` 的圆角裁剪，避免引擎能力差异再次露角；分段轨道不设 `overflow_hidden`。
- **滚轮节流**：`calendar_wheel_input` 的 24px 累积 + 150ms 节流逻辑不动，只把步进后的渲染改为即时，不改变滚轮翻页节奏。
- **时间轴首屏定位 / 跨度栏**：时间轴档隐藏日期口径组时，轨道只剩视图档与跨度组，仍保持分隔与 32 高对齐；时间轴定位与拖拽逻辑不改。
- **视觉基线/几何**：行高、50:50 分栏、工具栏 48 高不变；分段控件由双边框改为单轨道属于预期视觉变更，需实机截图确认。
- **减弱动效**：沿用 `motion::duration` / `theme::reduced_motion()` 闸门，减弱动效时直接落位。
