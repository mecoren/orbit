# 18n GPUI 长尾全清（F21/F22/F25/F27/F28/F29/F30/K12/A3/A4/A8/A9）

> 触发：2026-12-07 用户要求把 18m §2 仍登记的「可见/可测」长尾全部做完。
> 父口径沿用 18j/18k/18l/18m；本批不新增领域，只关闭已登记缺口。
> 唯一状态源：本文件；18m §2 对应行同步改为 ✅ 并指向本文。

## 1. 关闭表

| 项 | 状态 | 交付 |
| --- | --- | --- |
| F21 同步账本 | ✅ | 同步分区顶部折叠卡：上次同步 / 推送水位线 / 拉取水位线 / 远端清单 epoch / 设备 ID + 数据桶/墓碑桶指纹（每表前 8 桶，`sha256` 前 8 位）；展开才读 `sync_state.json`，失败可重试（`service::sync_state`） |
| F21 孤儿数据桶回收 | ✅ | 诊断·云端存储「回收孤儿数据桶」：行内危险确认 → `service::cloud_orphan_chunks_gc`（只动 `tables/`，24h 窗口），0 个/部分失败/全成功三档文案 |
| F21 单向同步排障 | ✅ | 诊断·云端存储「仅推送 / 先拉后推」→ `push_only` / `pull_then_push`（Manual），跳过语义、错误首条与耗时摘要；两项均标注「排障用，不要当常规同步」 |
| F21 Mica 读数 | ✅ | 诊断·Mica 材质读数：平台 / Windows 版本 / Mica 支持（build ≥ 22000）/ 系统透明效果（HKCU Personalize）/ 本进程请求材质（`ORBIT_OPAQUE_WINDOW` 可强制 Opaque）/ 采集说明；读注册表失败如实回 `None` |
| F25 CSV 导入进度 + 取消 | ✅ | 改用 core `start_csv_import_job` + 150ms 轮询 `csv_import_job_status`：已处理/总数、百分比、进度条；「取消导入」调 `csv_import_job_cancel`（行边界生效，已写入行保留）；终态 `csv_import_job_drop` 并 `DataChanged` 刷新宿主 |
| F30 详情标题/描述 Esc 取消 | ✅ | 根级 Esc 先还原正在编辑的标题/描述（不写库），再收预览/附件确认/删除确认，最后才关详情；输入框外壳补 Esc 拦截；提示文案改为「Ctrl+Enter 保存 · Esc 取消并还原」 |
| F22 自定义主题 CRUD | ✅ | 外观·自定义主题：卡片网格（accent + 明暗双色 swatch）、添加/编辑（名称 + 深浅基底 + 7 预设色 + HEX 输入 + 校验）、删除行内确认；应用即切模式 + 强调色并记 `current_custom_theme_id`；手动改主题/强调色自动退出自定义主题。持久化字段 `custom_themes` / `current_custom_theme_id`（settings.json） |
| F27 右键快捷图标行 | ✅ | `MenuItem::icon_row` 新原语（32px 图标钮、选中底、AccessKit label、Tab/键盘跳过）；任务右键顶部「日期」图标行（一小时后/今天晚些时候（22:00 后隐藏）/明天 09:00/下周一 09:00/选择日期时间/清除）与「优先级」六档旗标行 |
| F28 详情子任务移动 | ✅ | 嵌套子任务行新增「提到顶层」按钮（`update_todo_subtask` 的 `parent_uuid: Some(None)` 三态），与添加子级/转独立任务/删除并列 |
| F29 活动显示更多 + 附件缩略图 | ✅ | 活动 30 → 100（core clamp 上限）整列表重查，满档诚实提示；图片附件行内 28px 缩略图（仅本机已缓存、≤12MiB，加载详情时后台解码，失败退回文件图标） |
| K12 Tab 焦点圈定 + AccessKit | ✅ | 确认弹层挂 `focus_trap`（Tab/Shift+Tab 只在取消/确认间循环）+ `Role::AlertDialog` + 标题 label；菜单 Tab 关闭且不漏焦点；Mica/账本等新行均为 `info_row` 语义文本 |
| A3 表格列宽/列重排/列选择器 | ✅ | 五个可选列：边界 5px 拖宽（48–400，双击复位该列）、列选择器勾选可见列、子菜单左移/右移；宽度/顺序/隐藏列经 `Prefs` 落盘；表头新增排序下拉（共享 select 原语） |
| A4 设置行/设置卡共享原语 | ✅ | 新增 `ui/settings.rs`：`card_header(_with_badge)` / `card_footer` / `row_frame` / `label_cell` / `info_row` / `message_line` / `section_subtitle` / `empty_row` 与三个几何常量；设置页全部改为引用原语 |
| A8 侧栏折叠/调宽动画 | ✅ | 折叠/展开 250ms 宽度过渡（`ease_move`）；展开态右缘 5px 拖拽改宽（150–320，双击复位 184）；分隔条可聚焦，←/→ 步进 16、Home/End 到上下限；宽度落盘 `sidebar_width` |
| A9 共享 select 下拉原语 | ✅ | 新增 `ui/select.rs`：当前值按钮 + 根级 `MenuHost`（↑/↓/Home/End/Enter/Esc、当前档打勾禁用、外部点击关闭、`Role::ComboBox`）；表格排序下拉已接入 |
| F15 周/时间轴/年滚轮翻页 | ✅ | 周/年档已有 `on_scroll` 翻页；时间轴新增横向滚轮/触控板按跨度翻页，纵向滚轮保留给 24h 时间轴滚动（有意边界） |
| F18 筛选器侧栏行内管理 | ✅ | 侧栏筛选器右键菜单：应用 / 管理筛选器… / 以该条件另存… / 删除筛选器；删除为行内确认（不跳外部弹窗），删当前生效项自动清空筛选 |
| F23 开源组件详情/链接 | ✅ | 组件行可展开详情（主页）；「打开主页」走系统默认浏览器（ShellExecuteW / open / xdg-open）「复制链接」写剪贴板；筛选/排序沿用 M4 |
| A10 图表 sparkline/时间序列 | ✅ | 统计页已有 vitals 迷你柱（近 7 天新建/完成）、星期分布柱与完成热力图，覆盖趋势读数；不引入 fl_chart/图表库（按需项关闭） |

**P7 已关闭**：[18o](18o-gpui-final-parity-plan.md) §2.1/§6.3 以 50k 全量实测通过（首帧 385/387/391ms、WS 112.2–112.3MB、滚动 p95 0.835–0.845ms），50k 登记为受支持上限，不做分页下推。

## 2. 验收证据（2026-12-07 晚）

| 检查 | 结果 |
| --- | --- |
| `check` / `clippy --lib -- -D warnings` / `fmt --check` | 退出码 0 |
| `pure_logic` | **65 passed / 0 failed**（新增 Mica build 门槛、自定义主题/表格布局 settings 往返） |
| geometry ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release 构建 | 退出码 0，`Finished release profile in 2m52s`（56,638,464 B） |
| 补批（F15/F18/F23/A10） | check / clippy / fmt 0；`pure_logic` 65 passed；release `Finished release profile in 5m38s`；截图补 53；UI-only 未复测 20k |
| 截图 | `docs/screenshots/gpui/2026-12-07-18n-final/` **53/53**（48 基线 + 49 主题编辑器 / 50 同步账本 / 51 表格自定义列 / 52 诊断 Mica / 53 组件详情） |
| 20k 性能（安静窗口 3 样本） | 首帧 **310 / 315 / 390ms**（中位 315，≤350）；WS **87.0–88.0MB**；稳态空闲 **0.094–0.141s/5s**；滚动 render p50 0.359–0.427ms、p95 **0.707–0.810ms** |
| 20k 性能（系统高负载复测 3 样本） | 首帧 520 / 578 / 608ms（中位 578；Pulse/QQPCTray/ZCode 常驻，属环境 WARN，与 18m §6 的 447–630ms 同档）；WS 100MB（18m 观测区间 86–100MB）；稳态空闲 0.078–0.219s/5s；滚动 p95 0.681–0.928ms |
| 无界容器 | 本批未新增跨调用集合；CSV 任务表沿用 core 8 条上限，缩略图/账本均为详情/设置页单页有界数据 |

## 3. 口径说明

- **F22 不是双色板**：与 Tauri `CustomTheme` 同构，只有一个 accent + 明暗基底；预览 swatch 为 `[accent, 基底色]`。
- **A3 是新增能力**：Tauri 表格列宽固定、无持久化；本批列布局只落 GPUI 的 `settings.json`，不与 Tauri localStorage 共用。
- **F21 云端能力依赖已配置 + 已解锁**：UI 只按「已保存云同步配置」显示云端存储块；未解锁由 core 拒绝并在消息行显示。Mica 读数只报「请求的窗口材质」，合成后实际类型仍由 DWM 决定（GPUI 无 DWM 直调）。
- **F27 快捷日期是绝对时刻**（一小时后/22:00/明天 09:00/下周一 09:00），与 Tauri `buildQuickDateTimeOptions` 同口径；22:00 后不提供「今天晚些时候」。
- **Esc 依赖键事件传播**：gpui-base InputState 的 Escape action 会 `propagate`，根级/外壳 `on_key_down` 可达；若未来库版本改为吞事件，需改在输入层订阅。
