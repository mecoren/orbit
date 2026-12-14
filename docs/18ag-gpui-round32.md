# 18ag GPUI 第 32 轮（2026-12-15）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与
> 发版流程看齐 Tauri、先出分阶段计划、每个大步骤提交主分支、交付可运行可投产版本」。
>
> 上游口径：Argus 仍锁 `gpui-kit =0.12.0` / vendor `gpui-pre 0.3.15` / Rust 1.100；
> 0.13.x 升级按 `docs/20` U1–U10 单独批次，不与功能混批。
>
> 与前序关系：18af 收口第 31 轮（云端孤儿附件多选、选择浮层离场、表级 Tab、退出
> 同步遮罩等），§2 仍登记 A29-15 / A29-9/10/11/20。本轮先逐项复核登记时效，再
> 从 Argus / Tauri 双向复审中挑出可本机闭环的差距，按「一个功能一个 commit」落地。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 113 |
| D-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O4 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `parity-report` 退出码 0 |
| D-O5 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；截图场景可出帧 |
| D-O6 | 文档/Git 收口 | 18ag/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-15，HEAD `b3d215d3`）

| 项 | 结果 |
| --- | --- |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `build_gpui.bat check` | 见 §4 S0 记录 |

## 2. 审计与本轮处置

### 2.1 复核：登记过时 / 非差距（只补文档）

| # | 登记项 | 复核证据 |
| --- | --- | --- |
| R32-1 | A29-9 菜单未在窗口失焦/改尺寸时关闭 | **已实现**：`ui/menu.rs:512-521` 在 `MenuHost::new` 里 `observe_window_activation`（失活即关）与 `observe_window_bounds`（有菜单即关），与 Argus `menus.rs:808-827` 同语义；`f46c0c64`（2026-12-11）已落地，前两轮登记未及时关闭。 |
| R32-2 | A-P2-10 Toggle 未吞事件冒泡 | **不构成差距**：Argus 所用 `gpui-base 0.12` 的 `Switch`/`Checkbox` 的 `on_click` 同样不 `stop_propagation`（`switch.rs:391-396`、`checkbox.rs:397-403`）；本仓现无「可点击父行 + Toggle」调用点。开/关文案在产品中文单语下与 Argus 本地化结果一致。 |
| R32-3 | A-P2-13 不定量进度条 / A-P2-14 表格列对话框 / A-P2-15 Select 变体 | **不新增死原语**：本仓无消费方；表格列对话框 Tauri 亦无（信息架构取 Tauri）。 |

### 2.2 本轮落地项

| # | 档 | 差距（Argus 取证 → 本壳） | 批次 |
| --- | --- | --- | --- |
| A29-15 | P3 | 对话框遮罩：Argus 为**共享 `ScrimState`**——167ms 线性双向、关闭时从当前不透明度反向续播、面板移除后淡出尾巴仍画完；Mica + 合成层窗口走 `paint_fading_overlay`，普通窗口画 div。本壳四个根级对话框（确认/评论/帮助/项目编辑）各自挂 100ms 线性退场，入场未播完即关闭会从满不透明重启。 | S1 |
| A29-10 | P3 | 子菜单不跟随父菜单滚动：Argus `menus.rs:1146-1161` 每帧用 `layout.tops[owner] + parent_scroll` 重算落位并钳视口；本壳 `open_submenu` 只按打开瞬间滚动偏移定一次位（`ui/menu.rs:806-829`），滚动后子菜单停在旧位置。 | S2 |
| A29-11 | P3 | 选择浮层焦点归属：Argus 触发钮 `track_focus` 且保持焦点（`widgets.rs:1379`），键盘键由触发钮处理；本壳 `SelectHost::open` 把焦点移到宿主（`ui/select.rs:343`），触发钮焦点环丢失。 | S3 |
| A29-20 | P3 | 焦点视觉：Argus 控件走 `gpui-base` 的 `focus_visible(opacity 0.7)`（`button.rs:627` / `switch.rs:648` / `checkbox.rs:582`），手绘字段才是 2px 强调环；本壳 `widgets::keyboard_focus` 给所有控件画 3px 外扩光晕（`ui/widgets.rs:54-65`）。 | S4 |

### 2.3 继续登记（本轮不做，理由）

| # | 登记项 | 理由 |
| --- | --- | --- |
| — | — | 本轮双向复审（Argus 组件面 / Tauri 功能面）结论见 §4 S0 记录；无新增 P2。 |

## 3. 阶段计划

| 批次 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 | 基线复验 + 双向审计 + 本文档 | §1/§2 入库，独立 commit | 0.5h |
| S1 | 共享遮罩 `ScrimState`（167ms 双向/反向续播/合成层）+ 四对话框接线 | 纯函数用例 ≥4（入场/退场/反向/减少动效/面板移除尾巴）；check 0 | 2h |
| S2 | 子菜单跟随父菜单滚动（每帧重算 + 视口钳制） | 纯函数用例 ≥2（滚动位移/钳制）；check 0 | 1h |
| S3 | 选择浮层焦点留在触发钮（键路由迁回触发钮） | 纯逻辑不变；键盘 ↑↓/Home/End/Enter/Esc/Tab 手工路径可证；check 0 | 1h |
| S4 | 焦点视觉对齐 `gpui-base`（3px 光晕 → opacity 0.7） | check 0；截图目检按钮/开关/选择钮键盘态 | 0.5h |
| S5 | 终验 | D-O1–D-O6 全绿 + 截图场景 + 20k 探针不回归 | 2h |
| S6 | 收口 | 18ag/CHANGELOG/AGENTS/README；每批独立 commit | 0.7h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | 本文档 | 基线 + 审计 + 计划 | parity 四脚本 0 |

## 5. 终验证据

（收口时填写）
