# 55 GPUI R62 切片 6：命令面板关键词高亮与选中指示条（2026-12-24）

> **范围**：`apps/desktop-gpui/src/views/command_palette.rs`（复用 `widgets::highlighted_text` 原语）。
> **目标**：UI 表现力——命令面板（`Ctrl+P`）输入过滤后，命令标题 / 最近任务标题内的命中关键词
> 直接高亮；当前键盘选中行补左缘强调色指示条，与全局搜索 / 侧栏选中态同一视觉语言。

## 一、实现

- `render()` 顶部读取当前输入关键词（`trim` 后传入高亮）；结果行标题改走
  `widgets::highlighted_text(&label, &keyword, 文本色, p.accent, FONT_SM, false)`：
  - 命中片段：强调色 + 16% 强调底 + 半粗体；
  - 无关键词 / 无命中：回落普通 `SharedString`，零 styled runs 开销；
  - 高亮行基础色仍按选中态取 `p.accent`，普通行 `p.ink`。
- 选中行改 `.relative()` 并补 2px 左缘强调色指示条（`SPACE_XXS` 宽、`SPACE_MD` 上下缩进、
  `RADIUS_PILL` 圆角），与 `accent_soft` 行底叠加。
- 关键词匹配口径仍由 `filter_commands` / `filter_recent_tasks` 决定（大小写不敏感、前缀优先排序），
  高亮与过滤同源输入值；aria_label 仍为未高亮纯文本。

## 二、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **173**；`workflow` 3；`ui_behavior` 6（沿用）。
- **实机目检（debug exe + KimiCU）**：UIA 聚焦搜索框后 `Ctrl+P` → 输入「视图」：
  结果「切换到列表视图 / 表格视图 / 看板视图 / 日历视图」中的「视图」以强调色 + 浅强调底 + 半粗体高亮；
  首行选中态带左缘强调色指示条；`Esc` 页脚提示与分组标题正常。
  截图本机留存 `docs/screenshots/gpui/r62-search-highlight/command-palette.png`（gitignore）。
- **到屏/视觉（debug exe）**：`check-geometry` OK；`visual-baseline` **6/6**（`maxDistance=6`）；
  `e2e-smoke` **21/21** `E2E_SMOKE_OK`。
- **静态门禁**：`gpui-style-audit` 100/100；`audit-unbounded` 0 命中（`gpui-parity` 138/23/14 沿用）。

## 三、边界

1. 命令面板的快捷键徽标（`kbd`）不参与高亮；最近任务只高亮标题。
2. 结果行仍以 `Role::MenuItem` + `aria_label(纯文本)` 暴露，无障碍名称不混入高亮标记。
3. release exe / NSIS 未重打；本步验证使用 debug exe。
4. 其他既有边界沿用（非 Windows 真机、读屏/多屏、签名升级链等）。
