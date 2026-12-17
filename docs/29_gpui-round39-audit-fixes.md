# 29 GPUI 第 39 轮：端到端对齐审计修复与热路径收口（2026-12-17）

> 触发：用户要求执行完整端到端 GPUI 开发任务：使用互联网最新 GPUI / GPUI Kit，
> 以 Tauri 桌面实现为唯一基准 1:1 复刻布局/交互/业务能力，并做体验与性能优化，
> 交付可编译运行、无功能缺失、无明显缺陷的生产级版本。
>
> 口径继承 `docs/24`–`docs/28`、`docs/18o §2.3`、`docs/18ab §8`：信息架构与功能面取 Tauri，
> 共享原语/材质/动效取 Argus；有意差异与宿主边界不重复施工。本轮关闭 `docs/28 §5`
> 登记的两项真缺陷（设置页瞬态浮层非全窗模态、跨层交互遗漏），并对三路只读审计
> （设置/待办/性能热路径）确认的高置信问题进行修复与回归。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| G39-1 | 引擎锁版为互联网最新可达版本 | crates.io 稀疏索引查询 `gpui` 最新 `0.3.0`、`gpui-kit` 最新 `1.0.0`，与 `Cargo.toml` / `Cargo.lock` / `about_data` / `docs/20` 一致 |
| G39-2 | 静态检查全绿 | `cargo fmt --check`、`build_gpui.bat check --bins --examples`、`build_gpui.bat clippy --lib -- -D warnings` 退出码 0 |
| G39-3 | 测试只增不减且全绿 | `pure_logic` **146 passed** ×2、`workflow` 3 ×2、`ui_behavior` 5 ×2 |
| G39-4 | 本轮审计缺陷闭环 | 设置全窗模态 + Esc 拦截/焦点归还；设置数据面刷新/回填/备份提示/CSV/模板/冷静期；详情写后刷新；日历开始日期拖拽；矩阵点击开详情；列表已完成沉尾/近 7 天边界/计划内排序/状态筛选；新建草稿脏判定；表格跨时刷新/派生缓存释放/滑行表有界/统计切年/项目编辑 O(P) |
| G39-5 | 门禁全绿 | `parity-report` 12/12（补模态锚点）、`gpui-parity`、`ui-entry-parity`、`cross-shell-geometry`、`audit-unbounded --gate`、`gpui-gate --gate`、`oss-parity --gate`、`bump:check` |
| G39-6 | 生产产物与体验证据 | `build_gpui.bat build --release --locked` 成功；`check-geometry.mjs` ×2；20k 性能探针 3 轮；debug/release 截图目检（含全窗模态与 Esc 关闭）；文档/账本一致 |

## 1. 基线与上游追新（2026-12-17）

| 项 | 结果 |
| --- | --- |
| 上游版本 | crates.io 稀疏索引返回 `gpui` 最新 `0.3.0`、`gpui-kit` 最新 `1.0.0`；本仓 `Cargo.toml` 精确锁 `=0.3.0` / `=1.0.0`，`Cargo.lock` 同版，无需升级 |
| 基线静态检查 | `cargo fmt --check` 0；`check --bins --examples` 0；`clippy --lib -- -D warnings` 0 |
| 基线测试 | `pure_logic` 141 passed；`workflow` 3 passed；`ui_behavior` 5 passed |
| 基线门禁 | `PARITY_REPORT_OK（12/12）`、`GPUI_PARITY_OK`、`UI_ENTRY_PARITY_OK` |

## 2. 修复清单

### 2.1 设置页全窗模态与键盘/Esc（P1/P2）

- **全窗挂载**：CSV 导入预览与同步密钥恢复浮层原挂在 `SettingsPage` 子树内（遮罩只盖右侧内容区，标题栏/侧栏/状态栏仍可点）。新增 `SettingsPage::root_overlay`，由 `OrbitApp::render` 挂到根层 `root_children`，遮罩 `.occlude()` 覆盖全窗；`SettingsPage::render` 不再自画浮层。全窗模态打开期间根层只放行 Esc，阻断全局快捷键/列表导航，防止弹层上叠出新建抽屉或切页。
- **Esc 拦截**：恢复密码框自动聚焦后 Input 的 Esc 键绑定会先吞事件；模态打开期间安装 App 级 `intercept_keystrokes` 拦截器（与搜索/命令面板同口径），任意焦点下 Esc 都先关闭模态（忙碌态不关）；关闭后释放拦截器并归还打开前焦点。卡片补 `focus_trap` 与 `Role::Dialog`/`aria-label`。
- **遮罩点击**：恢复操作在途时点遮罩不再关闭浮动层（避免隐藏进行中的恢复上下文）。
- **验收钩子**：`ORBIT_START_SYNC_RECOVERY=1` 直接展开恢复浮层，`capture-screens.ps1` 新增 `67-settings-sync-recovery` 场景；`parity-report` 增模态/拦截器/截图锚点。

### 2.2 设置页数据正确性（P1/P2）

- **同步配置回填**：`refresh_sync` 读取激活配置后置 `sync_prefill_pending`，渲染帧回填 endpoint/bucket/region/username/base_path/interval/timeout（原只回填协议与开关，重开后表单全空且「测试连接」失败）；`base_path` 为空默认 `"orbit"`（Tauri 同口径）。
- **异步结果重绘**：`save_sync` / `unlock_sync` / `change_password` / 本地与云端备份预览 / 恢复完成 / 节假日自动更新开关等异步回调统一补 `cx.notify()`，消除「点恢复无反应」「保存后按钮停在旧态」。
- **备份结果如实提示**：`service::backup_export` 改为返回 core `ExportResult`（保留 `local_path` / `local_error` / `cloud_uploaded` / `cloud_error`）；本地写失败显示失败原因，云端上传失败显示「本地备份完成…但云端上传失败」，不再把失败显示成已上传云端。`tests/workflow.rs` 同步断言。
- **CSV 任务状态**：`pick_csv_file` / `repreview_csv` / `finish_csv_job` / 轮询错误统一清理 `csv_job`；导入失败关闭预览并把错误落到分区文案；避免下一次导入仍显示上次「导入已结束」与隐藏预设选择器。
- **模板联动**：保存/删除模板成功后 `cx.emit(SettingsEvent::DataChanged)`，主壳快照重载，任务面板模板菜单与创建抽屉即时同步。
- **主密码下限**：`service::setup_master_password` 与视图/Tauri 对齐为至少 4 位（原 service 私自要求 ≥8，UI 与 Tauri 为 ≥4，4–7 位通过校验后运行时莫名失败）。
- **恢复态与通知历史**：恢复成功后清空 `pending_restore`/冷静期/强制标记，防二次误触；`notification_kind_label` 补 `digest → 每日摘要`；通知历史加载上限 50 → 100（Tauri 同口径）。
- **破坏性操作 5 秒冷静期**：复用 `arm_confirm_hold`/`confirm_hold_remaining` 给修改同步密码、本地未引用附件删除、云端孤儿附件删除、孤儿分桶回收加 5 秒确认冷静期（按钮文案倒计时、期内不执行、取消/切区/执行清空），对齐 Tauri `DangerousConfirmDialog`。

### 2.3 待办交互与列表口径（P1/P2）

- **详情写后刷新**：`DetailDrawer::spawn_write` 成功回调改为 `reload_detail + reload_app + notify`（原默认回调空实现，仅失败才重拉）；补全完成/子任务/标签/提醒/评论/非纯字段更新后的即时反馈。
- **日历按开始日期拖拽**：`drop_task_on_day` 按 `calendar_date_field` 分支写 `start_date` 或 `due_date`；新增 `logic::reschedule_start_date`（无值→目标日零点、同日不变、否则保留原时分不升级 18:00），toast 使用对应口径全称。补纯逻辑单测。
- **矩阵点击开详情**：矩阵任务行左键点击改走 `select_task`（原只改 selected/details_open，不创建详情视图/不加载任务）。
- **已完成沉尾**：非手排排序档把完成行（`done != 0 || status == "done"`）统一排到未完成之后，逾期段与其余未完成保持原排序；手排档保持 position 原序不变。
- **近 7 天边界**：`week_end()` 由 `+8 天` 改为 `+7 天` 本地零点；`matches_quick_view` 使用注入的 `today_zero` 计算边界，列表与侧栏计数一致。补边界单测。
- **计划内排序**：先前/今天/明天/稍后四桶内固定按 `due_date` 升序、同刻 `position` 升序、再 `created_at` 降序（Tauri `groupPlannedByDay` 同口径），不再沿用全局排序档。
- **状态筛选**：新增 `logic::task_is_done` / `status_filter_matches`（完成标记与 `status=done` 兼容，Tauri `statusMatches` 同口径）；工具栏只勾「已完成」时豁免 `hide_done` 剔除（修复默认隐藏已完成下勾已完成得到空列表）。
- **新建草稿丢失**：`CreateDrawer::is_dirty` 纳入子任务与提醒（Tauri `isDraftDirty` 同字段集），关闭时先弹放弃确认。

### 2.4 性能与运行时热路径（P2）

- **表格跨时刷新**：`sync_views` 的刷新键加入 `(overdue_gen, today_zero)`；跨过逾期边界/本地日时重建 `TableRow`，修复表格逾期/提醒已触发/我的一天标记停在旧值。
- **Rc 派生缓存释放**：新增 `OrbitApp::release_task_view_caches` 统一清 timeline/agenda/calendar_index/calendar_panel/kanban/matrix/selection_pruned/table_data；`patch_rows_content` 与全量 `reload` 调用，避免 `Rc::make_mut` 因残留强引用整表深拷贝及旧快照被缓存钉住。
- **滑行表有界**：`smooth_scroll::GLIDES` 增 `MAX_GLIDES=64` 按起点淘汰最旧槽位；菜单/选择浮层关闭时主动 `cancel` 种子键，避免每次打开滚轮残留死条目。
- **统计切年**：`set_year` 立即清空 `data`/热力图布局/年计数缓存，避免请求在途或失败时新标题下展示旧年数据。
- **项目编辑浮层**：`project_edit_overlay` 改为借用快照项目表 + 一次构建 `uuid → 项目` 与子节点索引，路径名与排除后代替换为 O(P)/O(P·depth)，候选菜单包装 `Rc` 避免每帧克隆整表。
- **侧栏测量表有界**：`NAV_ROW_BOUNDS` 增 512 槽位上限（超限清空重建）。

## 3. 落地记录（分支 `gpui/r39-audit-fixes`）

| 批次 | 内容 | 验证 |
| --- | --- | --- |
| C1 | 设置页全窗模态 / 焦点归还 / Esc 拦截 / 快捷键隔离 + 设置数据面修复 + 冷静期（`views/settings.rs`、`app.rs`、`app/navigation.rs`、`views/command_palette.rs`、`service.rs`、`tests/workflow.rs`、截图与对齐脚本） | check/clippy/fmt 0；`pure_logic` 146 ×2、`workflow` 3 ×2；全窗模态截图与 Esc 后截图目检 |
| C2 | 详情写后刷新、日历开始日期拖拽、矩阵点击、列表口径（已完成沉尾/周边界/计划内排序/状态筛选）、新建草稿脏判定 | check/clippy/fmt 0；`pure_logic` 146 ×2（新增 5 条边界用例） |
| C3 | 表格跨时刷新、派生缓存释放、滑行表有界、统计切年、项目编辑浮层 O(P)、侧栏测量有界 | check/clippy/fmt 0；`audit-unbounded` 0；20k 探针改善 |

## 4. 终验证据（2026-12-17）

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --check` / `check --bins --examples` / `clippy --lib -- -D warnings` | 退出码 0 |
| `build_gpui.bat test --test pure_logic -- --test-threads=1` ×2 | **146 passed / 0 failed**（新增周边界/状态筛选/计划内排序/完成沉尾/开始日期改期 5 条） |
| `build_gpui.bat test --test workflow -- --test-threads=1` ×2 | **3 passed / 0 failed**（备份导出结果契约更新后） |
| `build_gpui.bat test --features ui-test --test ui_behavior` ×2 | **5 passed / 0 failed** |
| `parity-report.mjs` | `PARITY_REPORT_OK（12/12）`（argus-parity 增模态/拦截器/67 截图锚点） |
| `gpui-parity.mjs` / `ui-entry-parity.mjs` / `cross-shell-geometry.mjs` | `GPUI_PARITY_OK` / `UI_ENTRY_PARITY_OK` / `CROSS_SHELL_GEOMETRY_OK（10 项）` |
| `audit-unbounded.mjs --gate` / `gpui-gate.mjs --gate` / `oss-parity.mjs --gate` / `bump:check` | 0 命中 / `GPUI_GATE_OK（12 项）` / 通过 / `VERSION_SYNC_OK: 0.1.4` |
| release 构建 | `build_gpui.bat build --release --locked` 成功（6m18s）；`target/release/orbit-gpui.exe` **62,633,472 B** |
| 几何门禁（release） | `check-geometry.mjs` ×2 均 OK：`window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| 性能探针（release，`target/tmp/gpui20k` 19,601 条，`-Runs 3`） | `startup_ms=530/588/543`（中位 543）、`first_frame_ms=569/607/561`（中位 569）、`ws_mb=106.8/107/106.8`、`private_mb=101.8/101.9/101.7`、`idle_cpu_s=0.094/0.062/0`（中位 0.062）、`early_idle_cpu_s=0.078/0.109/0.078`、`scroll_cpu_s=1.641/1.688/1.688` |
| 截图目检（本机 gitignore） | `docs/screenshots/gpui/2026-12-17-r39/`：01 列表、06 月、18 设置待办、21 设置同步、64 项目编辑、65 设置搜索、67 全窗同步恢复模态、68 发送 Esc 后恢复页面；release 复采 01/67 同目录 `-release`；无裁切/错位/回归 |
| 模态 Esc 实测 | `68-after-esc.png` 目检：恢复浮层打开时焦点在密码框，发送 Esc 后浮层关闭并回到同步设置页（App 级拦截器生效） |

## 5. 边界与遗留

- 宿主边界沿用 `docs/18ab §8` / `docs/22 §6`：真实签名 Release 跨版本升级、mac/Linux 真机安装/IME/读屏/托盘、NVDA/VoiceOver/Orca、175% DPI 矩阵本机不可验证。
- 备份恢复保持 GPUI 既有「两段点击 + 5 秒冷静期」单阶段确认（未复刻 Tauri 两段独立 Dialog 各走一次冷却），行为更严格但交互形态沿用本壳既有实现。
- 侧栏导航测量表按 label / 项目 id 作键，同名保存筛选器仍可能共享测量槽（仅指示条位置，不影响选中）；本轮只加有界上限，不改键协议。
- 逾期顺延任务集仍取当前可见未完成逾期任务（`docs/28 §5` 登记），常规视图与 Tauri 等价。
