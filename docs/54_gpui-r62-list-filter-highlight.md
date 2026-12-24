# 54 GPUI R62 切片 5：页头列表过滤关键词高亮（共用原语层高亮文本）（2026-12-24）

> **范围**：`apps/desktop-gpui/src/ui/widgets.rs`（高亮文本原语）、`views/search.rs`（改走原语）、
> `app/task_row.rs`（列表行标题接入）。
> **目标**：UI 表现力——页头搜索框过滤列表时，任务标题中的命中关键词同样直接高亮；
> 同时把切 3 落在 `views/search.rs` 的私有高亮实现上收为 `widgets::highlighted_text` 单口径原语。

## 一、实现

- **原语层**（`ui/widgets.rs::highlighted_text`）：签名扩为
  `(text, keyword, color, accent, size, strikethrough)`；命中片段走 `StyledText`（强调色 + 16% 强调底 +
  半粗体），未命中返回普通 `SharedString`（零 styled runs）；`strikethrough` 供已完成任务保持划线语义
  （同时按 done 传 `p.faint` 颜色，避免高亮分支覆盖完成态弱化色）。
- **全局搜索**（`views/search.rs`）：删除私有 `highlighted_text` 与不再需要的 `HighlightStyle`/
  `StyledText`/`TextStyle` import，标题/副标题改调 `widgets::highlighted_text(..., false)`。
- **列表行**（`app/task_row.rs`）：任务标题改调 `widgets::highlighted_text(&task.title, self.keyword.trim(),
  if done { p.faint } else { p.ink }, p.accent, FONT_SM, done)`；无关键词/无命中时退回普通文本，
  虚拟窗 20k 列表零额外样式开销。

## 二、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **173**（沿用切片 3 的 `highlight_ranges_match_case_insensitively`）；
  `workflow` 3；`ui_behavior` 6。
- **实机目检（debug exe + KimiCU）**：页头搜索输入「读书」→ 列表过滤后「读书笔记 #xxxx」中的「读书」以
  强调色 + 浅强调底 + 半粗体高亮；长标题沿用省略号且无叠字/不撑高行；`已逾期` 徽标与行尾按钮不受影响。
  截图本机留存 `docs/screenshots/gpui/r62-search-highlight/list-filter.png`（gitignore）。
- **到屏/视觉（debug exe）**：`check-geometry` OK；`visual-baseline` **6/6**（`maxDistance=6`）；
  `e2e-smoke` **21/21** `E2E_SMOKE_OK`。
- **静态门禁**：`gpui-parity` 138/23/14；`gpui-style-audit` 100/100；`audit-unbounded` 0 命中。

## 三、边界

1. 列表行内高亮仅作用于标题（描述/项目/标签命中不逐段高亮，保持行渲染轻量）。
2. 已完成行命中片段的半粗体/强调色覆盖弱化色（与划线并存），无命中时保持完成态弱化色。
3. release exe / NSIS 未重打；本步验证使用 debug exe。
4. 其他既有边界沿用（非 Windows 真机、读屏/多屏、签名升级链等）。
