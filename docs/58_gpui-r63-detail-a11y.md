# 58 GPUI R63 切片 2：详情抽屉图标动作无障碍名补齐（2026-12-24）

> **范围**：`apps/desktop-gpui/src/views/detail.rs`。
> **目标**：无障碍/可发现性——详情抽屉剩余无文本图标的动作按钮补齐 UIA 可访问名
> （与 R62 切片 4 的侧栏/列表/表格行尾动作一致口径）。

## 一、实现

- `DetailDeleteKind::aria_label()`：子任务/评论/关联三类行内删除按钮按语义给出
  `删除子任务` / `删除评论` / `删除关联`，`delete_action` 图标钮统一挂 `aria_label`。
- 描述区复制按钮：`aria_label("复制描述")`。
- 附件区：添加按钮 `aria_label("添加附件")`、行尾删除按钮 `aria_label("删除附件")`。
- 子任务行：`提到顶层`（嵌套子任务上提为顶层）、`添加子任务`、`升级为独立任务`
  三枚图标钮补 `aria_label`。
- 提醒行删除按钮此前已有 `aria_label("删除提醒")`，保持。

## 二、验证

- **编译/静态**：`check --bins --examples` 0；`clippy --lib -- -D warnings` 0；`fmt --check` 0。
- **测试**：`pure_logic` **173**；`workflow` 3、`ui_behavior` 6 沿用。
- **到屏（debug exe）**：`e2e-smoke` **21/21** `E2E_SMOKE_OK`；`check-geometry` OK。
- **静态门禁**：`gpui-style-audit` 100/100；`gpui-parity` 138/23/14；`audit-unbounded` 0 命中。

## 三、边界

1. 仅补可访问名，不改按钮外观/布局/交互路径；UIA 角色复用 `widgets::icon_button` 的 `Role::Button`。
2. release exe / NSIS 未随本切片重打（仍为 R62 收口产物）。
3. 其他既有边界沿用（非 Windows 真机、读屏逐句播报、多屏、签名升级链等）。
