# 52 GPUI R62 切片 3：全局搜索关键词高亮与选中指示条（2026-12-24）

> **范围**：`apps/desktop-gpui` 的 `logic.rs`（纯函数）与 `views/search.rs`（全局搜索浮层渲染）。
> **目标**：UI 表现力——搜索命中不再只靠列表位置，关键词在标题/副标题内直接高亮，
> 当前键盘选中行补左缘强调色指示条（与侧栏/导航选中态同语言）。

## 一、实现

- **`logic::highlight_ranges(text, query) -> Vec<Range<usize>>`**：
  - 大小写不敏感、非重叠、按原始文本字节边界返回命中区间；
  - 按字符逐个做 `to_lowercase()` 展开匹配（支持 `İ` 等多字符映射；中文/ASCII/混合关键词正确）；
  - 空文本或空关键词返回空集合，无命中返回空集合。
- **`views/search.rs`**：
  - 标题与副标题走 `highlighted_text`：命中片段用主题色强调 + 半透明强调底（16%）+ 半粗体，
    其余保持原色；未命中时直接走普通 `SharedString`（零 styled runs 开销）。
  - 选中行 `render_hit` 补 2px 左缘强调色指示条（`SPACE_XXS` 宽、`SPACE_MD` 上下缩进、`RADIUS_PILL` 圆角），
    与 `bg(hover_strong)` 叠加形成清晰的键盘焦点定位。
  - 搜索关键字取自输入框当前值（与 300ms 防抖后的结果集独立读取，结果刷新即同步高亮）。
- **回归**：`tests/pure_logic.rs` 新增 `highlight_ranges_match_case_insensitively`
  （大小写多次命中、中文命中、空输入、无命中、无重叠切分、字符边界断言）；`pure_logic` 172 → **173**。

## 二、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **173**；`workflow` 3；`ui_behavior` 6（沿用）。
- **实机目检（debug exe + KimiCU 真实输入）**：
  - 打开全局搜索（`Ctrl+K`）输入「示例」：任务组结果标题中「示例」以强调色 + 浅强调底 + 半粗体高亮；
    首行选中态带左缘强调色指示条与 `hover_strong` 背景；分组头与「30 个结果」页脚正常。
  - 截图本机留存 `docs/screenshots/gpui/r62-search-highlight/search-overlay.png`（gitignore）。
- **到屏/视觉（debug exe）**：`check-geometry` OK；`visual-baseline` **6/6**（`maxDistance=6`）；
  `e2e-smoke` **21/21** `E2E_SMOKE_OK`。
- **静态门禁**：`gpui-parity` 138/23/14；`gpui-style-audit` 100/100；`parity-report` 14/14；
  `gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 命中。

## 三、边界

1. 仅在全局搜索浮层做高亮；页头列表内过滤不合成 styled text（避免列表虚拟行渲染热路径变重）。
2. 高亮的强调底为 16% 透明度常量，未随主题/高对比度单独调档（沿用主题 `accent` 派生色）。
3. release exe / NSIS 未重打；本步验证使用 debug exe。
4. 其他既有边界沿用（非 Windows 真机、读屏/多屏、签名升级链等）。
