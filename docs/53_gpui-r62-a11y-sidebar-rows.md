# 53 GPUI R62 切片 4：侧栏项目行与任务行动作无障碍 / 悬浮提示对齐（2026-12-24）

> **范围**：`apps/desktop-gpui/src/app/sidebar.rs`、`app/task_row.rs`、`views/table.rs`。
> **目标**：UI 表现力与无障碍——侧栏项目行、折叠箭头、待回顾徽标与列表/表格行尾
> 快捷按钮补齐 UIA 角色、可访问名与键盘入口；截断的项目名悬停可看全名与未完成数。

## 一、差距审计

| 位置 | 改前 | Tauri / 规格参照 |
| --- | --- | --- |
| 侧栏项目行 | 可点击 div，无 `role`/`aria_label`/`aria_selected`/键盘焦点；截断标题无提示 | Tauri `project-sidebar.tsx` 项目行 `aria-label={p.title}`；截断名需可读全名 |
| 折叠子项目箭头 | 无角色/可访问名/键盘入口 | Tauri `aria-label={`${collapsed ? "展开" : "折叠"}子项目 ${project.title}`}` |
| 待回顾徽标 | 纯色点 div，无角色/可访问名 | Tauri `aria-label={`${project.title}待回顾`}` |
| 侧栏头部图标钮 | 无 `aria_label`（收起侧栏 / 保存筛选 / 新建项目） | 按钮应有可访问名 |
| 列表行尾「我的一天 / 收藏」 | 有 Role::Button 但无 `aria_label`、无悬浮提示 | Tauri 行尾按钮 `aria-label="加入/移出我的一天"`、`收藏` |
| 表格行尾「我的一天 / 收藏」 | 自绘 div 无 Role/aria_label/悬浮提示 | Tauri 表格行尾同双钮带 `aria-label` |

## 二、实现

- **侧栏项目行**（`app/sidebar.rs`）：
  - 新增 `activate_project` / `toggle_project_collapsed` 两个写路径（点击与键盘共用，行为不变）。
  - 项目行补 `Role::Button`、`aria_label("项目 {title}，{N} 项未完成")`、`aria_selected`、
    `tab_index(0)` + `focus_visible`；Enter/Space 选中项目并 `stop_propagation`。
  - 折叠箭头补 `Role::Button`、`aria_label("{折叠/展开}子项目 {title}")`、`aria_expanded`、
    `tab_index(0)` + `focus_visible`，Enter/Space 与点击同走折叠切换。
  - 待回顾徽标补 `Role::Button`、`aria_label("{title} 待回顾")`、`tab_index(0)` + Enter/Space 打开回顾中心。
  - 项目标题包 `tooltip::trigger_styled`（`flex_1/min_w_0` 保持省略布局），悬停显示
    「{title} · {N} 项未完成」。
  - 侧栏头部 `sidebar-collapse` / `new-saved-filter` / `new-project` 图标钮补 `aria_label`。
- **列表行尾动作**（`app/task_row.rs`）：我的日/收藏图标钮补动态 `aria_label`
  （加入/移出我的一天、收藏/取消收藏）与 500ms 悬浮提示（`trigger_styled` + `flex_shrink_0`）。
- **表格行尾动作**（`views/table.rs`）：自绘双钮补 `Role::Button` + 动态 `aria_label` + 悬浮提示。
- 纯逻辑无新增函数（本步为渲染/无障碍接线，不改变写语义）；既有 `pure_logic` 173 全绿。

## 三、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **173**；`workflow` 3；`ui_behavior` 6（沿用）。
- **实机 UIA 核对（debug exe + KimiCU，KimiCU 激活 Accessibility 后读取 UIA 树）**：
  - `项目 收件箱，0 项未完成`、`项目 【示例】工作，5454 项未完成`、`折叠子项目 【示例】工作`、
    `【示例】工作 待回顾` 等侧栏按钮全部出现在无障碍树并带名称；
  - 列表行按钮 `加入我的一天` / `收藏` 逐行出现（42×41 命中区），不再是无名称按钮。
- **到屏/视觉（debug exe）**：`check-geometry` OK；`visual-baseline` **6/6**（`maxDistance=6`）；
  `e2e-smoke` **21/21** `E2E_SMOKE_OK`。
- **静态门禁**：`gpui-style-audit` 100/100；`audit-unbounded --gate` 0 命中（`gpui-parity`/`parity-report`/`gpui-gate` 沿用全绿）。

## 四、边界

1. 侧栏项目行 Enter/Space 只做「选中项目」，不接管项目重命名/移动等右键菜单动作（与 Tauri 键盘口径一致）。
2. 项目标题 tooltip 总是挂载（未按宽度判断截断）；未截断时仍显示「标题 · N 项未完成」，属有意提供计数信息。
3. release exe / NSIS 未重打；本步验证使用 debug exe。
4. 其他既有边界沿用（非 Windows 真机、读屏实机逐句播报、多屏、签名升级链等）。
