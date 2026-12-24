# 57 GPUI R63 切片 1：看板卡片阴影层次与日历导航提示 / 无障碍（2026-12-24）

> **范围**：`apps/desktop-gpui/src/ui/motion.rs`、`app/kanban_view.rs`、`app/calendar_view.rs`。
> **目标**：UI 表现力与无障碍小步收口——看板卡片补 Tauri 同档 `shadow-sm / hover:shadow-md`
> 阴影层次；日历翻页按钮补可访问名与悬浮提示，年视图翻年按钮补可访问名。

## 一、实现

- **阴影原语**（`ui/motion.rs::card_shadow(dark, hover)`）：单点定义卡片两级阴影——
  休息态（深色 α0.24 / 亮色 α0.05，偏移 1px、模糊 4px）与悬停态（深色 α0.36 / 亮色 α0.12，
  偏移 4px、模糊 12px），与 Tauri 看板卡 `shadow-sm hover:shadow-md` 同档。
- **看板卡片**（`app/kanban_view.rs`）：卡片休息态挂 `card_shadow(dark, false)`，
  悬停态同时抬升边框色与 `card_shadow(dark, true)`（每列每卡按需构造，选中态仍走强调描边）。
- **日历导航**（`app/calendar_view.rs`）：
  - 月/周/时间轴/议程/年工具栏的上一页 / 下一页图标钮补 `aria_label("上一页"/"下一页")`
    并接入 500ms 悬浮提示（与「回到今天」「更新节假日数据」同组）；
  - 年视图上一年 / 下一年按钮补 `aria_label("上一年"/"下一年")`。

## 二、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **173**（沿用）；`workflow` 3、`ui_behavior` 6 沿用。
- **到屏/视觉（debug exe）**：`check-geometry` OK；`visual-baseline` **6/6**（`maxDistance=6`，含 kanban-light）；
  `e2e-smoke` **21/21**（首次运行受宿主焦点抖动失败 2 步，重跑全绿）。
- **静态门禁**：`gpui-style-audit` 100/100；`audit-unbounded` 0 命中。

## 三、边界

1. 看板卡片阴影仅影响视觉层次，不改变行高/列宽/虚拟化与点击热区；选中态强调描边保持优先。
2. 日历翻页按钮提示文案按通用「上一页/下一页」，未按日历密度细分月份/周/年份。
3. release exe / NSIS 未随本切片重打（仍为 R62 收口产物，下次发版统一重打）。
4. 其他既有边界沿用（非 Windows 真机、读屏/多屏、签名升级链等）。
