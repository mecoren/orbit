# 51 GPUI R62 切片 2：日期/时间展示口径对齐 Tauri 规格（2026-12-24）

> **范围**：`apps/desktop-gpui` 的表格视图、详情抽屉、新建抽屉、看板卡片与纯逻辑回归。
> **依据**：`docs/04_UI复刻规格-桌面端.md` §3.2（列表/表格截止文案）、§3.4（看板截止 tooltip）、
> §3.6（新建抽屉）/详情属性网格（开始日期 / 完成时间 / 提醒），以及 Tauri 参考壳
> `task-table-view.tsx::dateTextOf`、`task-detail-drawer.tsx`、`task-create-drawer.tsx`、`kanban-view.tsx`。
> 同时关闭 R61 遗留第 1 项（详情/新建日期紧凑格式 `MM-DD` vs Tauri `yyyy-MM-dd`）。

## 一、差距审计

| 位置 | 现状（改前） | Tauri 规格 / 证据 |
| --- | --- | --- |
| 表格「开始 / 截止」列 | 固定 `MM-DD`（`format_date`） | `dateTextOf`：±15 天内 `formatDistanceToNow(zhCN, addSuffix)`，否则 `MM-DD`（docs/04 §3.2） |
| 详情 / 新建「开始日期」 | `MM-DD` | `yyyy-MM-dd`（start_date 纯日期本地零点） |
| 详情 / 新建「截止」「提醒」 | `MM-DD HH:mm` | `yyyy-MM-dd HH:mm` |
| 详情评论时间 | `<30d` 相对（带空格），超出 `yyyy-MM-dd HH:mm` | `<7d` 相对（`N分钟前`），超出 `yyyy-MM-dd` |
| 详情活动历史时间 | 相对时间 | 绝对 `yyyy-MM-dd HH:mm`（`ActivitySection`） |
| 看板卡片截止胶囊 | 仅 `MM-dd`，无悬浮提示 | 逾期红底 `bg-destructive/10` + 悬浮「已逾期 · 截止 M月d日 HH:mm」/「截止 M月d日 HH:mm」 |

## 二、实现

- **表格视图**（`src/views/table.rs`）：
  - `TableRow` 改存原始时间戳 `due_ms` / `start_ms`（不再在构建期固化文案）；`render` 每帧取一次
    `frame_now` 传给 `render_row`，两列统一走 `date_utils::format_due_label(ms, now)`；
    `fit_width` 用当前时刻同口径测量。
  - `date_cell` 增加 `overflow_hidden` + 文本 `min_w_0 flex_1 truncate`（修复相对文案溢出邻列的叠字），
    并给两类日期单元格挂 500ms 悬浮提示（`截止 yyyy-MM-dd HH:mm` / `开始 yyyy-MM-dd`，窄列截断可核对完整时刻）。
  - 默认列宽 `Start` / `Due` 由 78 → 96（已存 `table_column_widths` 的用户设置不覆盖）。
- **详情抽屉**（`src/views/detail.rs`）：删除本地 `format_short` / `format_full` 复制品，统一用
  `date_utils::format_date_time` / `format_ymd`；评论相对时间改走 `date_utils::format_relative_time`
  （<7 天、无空格、超出回 `yyyy-MM-dd`）；活动历史时间改绝对 `yyyy-MM-dd HH:mm`。
- **新建抽屉**（`src/views/create.rs`）：截止/提醒改 `format_date_time`，开始日期改 `format_ymd`；
  更新对应单测为 16 字符完整格式断言。
- **看板卡片**（`src/app/kanban_view.rs`）：截止胶囊包 `ui::tooltip::trigger`，文案按 docs/04 §3.4
  生成「已逾期 · 截止 M月d日 HH:mm」/「截止 M月d日 HH:mm」。
- **回归**（`tests/pure_logic.rs`）：新增 `date_display_formats_match_tauri_spec`，覆盖
  `yyyy-MM-dd` / `yyyy-MM-dd HH:mm` / 评论相对时间四档与 7 天回落 / 截止相对文案与 ±15 天回落 `MM-DD`
  （`pure_logic` 171 → **172**）。

## 三、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **172**；`workflow` 3；`ui_behavior` 6。
- **到屏/视觉（debug exe）**：`check-geometry` OK（1280×832 全项）；`visual-baseline` **6/6**
  `VISUAL_BASELINE_OK maxDistance=6`（detail-dark dHash 0）；`e2e-smoke` **21/21** `E2E_SMOKE_OK`。
- **实机目检**（截图本机留存 `docs/screenshots/gpui/r62-date-parity/`，gitignore）：
  - 表格：开始/截止显示「6 天前 / 大约 9 小时前 / 5 天内 / 01-10」等相对/月日文案，列间无叠字，窄列省略号收口。
  - 详情：截止 `2026-12-21 16:49`、完成时间 `2026-12-21 16:49`、开始 `2026-12-24`。
  - 新建：开始日期 `2026-12-24`。
- **静态门禁**：`gpui-parity` 138/23/14；`gpui-style-audit` 100/100；`parity-report` 14/14；
  `gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 命中。

## 四、边界

1. 表格窄窗（详情栏展开时）相对文案仍会被列宽截断——已用省略号 + 悬浮完整日期兜底；未实现 Tauri 的横向滚动最小宽度（GPUI 表格当前无横向滚动容器）。
2. 相对文案在表格打开期间不随时间自动走字（与 Tauri React 同样只在重渲染刷新；数据/逾期边界变更会重建）。
3. release exe / NSIS 安装包未重打；本步验证使用 debug exe（构建 43.87s）。
4. 其他既有边界沿用（非 Windows 真机、读屏/多屏、签名升级链等）。
