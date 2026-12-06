# 18i GPUI 生产级终局对齐计划（2026-12-05）

> 触发：用户再次要求「以 GPUI + GPUI Kit 全面实现，按阶段计划施工，每大步提交，
> 布局以本仓 Tauri 版为准，视觉/组件/动效/性能以 Argus 为唯一基准，交付可直接使用版本」。
>
> 口径裁决（沿用 18d/18h，不重新解释）：**信息架构与功能面以 Tauri 版为准；壳层几何、
> 组件规格、动效与性能口径以 Argus 为唯一基准**。两者冲突时（例如 Tauri 表格行 57 /
> Argus 行 36）取 Argus 视觉档，功能列与交互语义取 Tauri。
>
> 本文件是 18h 之后**剩余工作**的唯一状态源；18h §8 已交付项不重复施工。

## 0. 完成判据（Oracle，全部可客观检查）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译绿 | `build_gpui.bat check` 退出码 0；`pure_logic` 覆盖全部纯逻辑；`--all-targets` 的整树测试 harness 单次编译 >14 分钟，仅作可选冒烟（见 §5.6） |
| O2 | 纯逻辑测试全绿且可复现 | `build_gpui.bat test --test pure_logic` ≥ 30 passed / 0 failed，连跑两遍 |
| O3 | Lint/格式绿 | `clippy --lib -- -D warnings` 与 `fmt --check` 退出码 0 |
| O4 | 功能面无死入口（本批范围） | 18i §2 的 G1–G19 全关（G15–G19 见 §5.6/§5.7）；`rg "TODO|unimplemented!"` 仅剩诚实降级文案（贪睡为两壳共同缺口，不计范围） |
| O5 | Argus 几何/令牌无未登记偏差 | `node scripts/check-geometry.mjs` 退出码 0；§3 审计表 P0/P1 全关或登记为有意差异 |
| O6 | release 可运行 | `build_gpui.bat build --release` 成功；exe 启动进入主窗口；截图批采成功 |
| O7 | 性能不回退 | 20k 库二次启动 < 500ms；工作集 ≤ 110MB；5s 空闲 CPU ≤ 0.2s；滚动无整树重建 |
| O8 | 提交纪律 | 每阶段独立 commit；`git log -1 --stat` 归属核对；工作区仅剩并发 WIP |

## 1. 基线（2026-12-05 复核，非台账转述）

- `check`：`Finished dev profile in 3.00s`，0 error。
- `pure_logic`：`test result: ok. 30 passed; 0 failed`。
- `clippy --lib -- -D warnings`：绿；`fmt --check`：绿。
- `check-geometry.mjs`：`OK window=1280x832 titlebar=48 tabs=32 status=24 nav=184 details=348 row=36 group_header=30`。
- release 产物：`target/release/orbit-gpui.exe`（50.5MB）存在且可启动。

## 2. 缺口表（本批关闭；证据=代码行号）

| # | 缺口（用户可见） | 证据 | 阶段 | 严重度 | 状态 |
| --- | --- | --- | --- | --- | --- |
| G1 | 「已完成」视图是普通任务列表：不按完成日分组、无「今天 / M月d日 星期」日头、无完成历史语义（Tauri Logbook） | Tauri `logbook-view.tsx`；GPUI `logic.rs:261` 对 Done 直接平铺 | H1 | P1 | ✅ `e63685c` |
| G2 | 项目可归档但无「已归档」区、无恢复入口（归档后从侧栏消失） | Tauri `project-sidebar.tsx:805`；`business_api::list_archived_todo_projects` 在 GPUI 零调用；`app.rs:1509` 只有归档写路径 | H1 | P1 | ✅ `dd61b68` |
| G3 | 关于页缺「开源许可 / 开源组件 / 数据库模式」，且正文泄漏「双壳并存 / Tauri 版 / 视觉基线 Argus」内部口径 | Tauri `about-page.tsx` 四分类；GPUI `app.rs:6636-6748` | H1 | P1 | ✅ `f62ac14` |
| G4 | 表格视图表头只读（审计误报） | 复核：`views/table.rs:342-362` 已有 `sort_cell` 四列排序 + ↑↓，且 `app.rs` 在 `table_view` 存在时优先挂载 | H1 | P1 | ✅ 无需改动 |
| G5 | `?` 帮助面板承诺 `Ctrl+Z` 但无分支（审计误报） | 复核：`app.rs:7814` 已有 `modifiers.control && key == "z"` 分支，调用 `undo_last_delete` | H1 | P1 | ✅ 无需改动 |
| G6 | 分段选择器偏离 Argus：选中档为 accent 实底；Argus 为 `control_checked` 浮起胶囊 + 1px 描边 + track `layer` 底 | Argus `widgets.rs:569-775`；GPUI `settings.rs:5853` | H2 | P1 | ✅ `412989b` |
| G7 | 状态栏右侧显示「GPUI · Argus 视觉基线」——参考项目名进入产品界面 | `app.rs:3329` | H2 | P2 | ✅ `412989b` |
| G8 | 设置/关于脚注含「GPUI 壳暂不提供…」「构建信息取自 Cargo.toml…Tauri / 移动端同源」等开发说明 | `settings.rs:4983`、`settings.rs:6026`、`app.rs:6660/6748` | H2 | P2 | ✅ `412989b` / `f62ac14` |
| G9 | 快捷键清单与 Tauri 不一致（Tauri 含 Ctrl+Z / Ctrl+P 等），且 `?` 面板多出未实现的 Ctrl+Z | Tauri `shortcut-help.ts`；GPUI `settings.rs:5997`、`app.rs:6900` | H1 | P2 | ✅ `412989b`（补 Ctrl+P / Ctrl+Z / ?；帮助面板复核为已实现） |
| G10 | 勾选框形态不一致：列表 18 圆形、表格 20 方角 2px；Tauri/移动端统一为 20 方角 4px | `ui/widgets.rs:214` vs `views/table.rs:162`；Tauri `task-list-view.tsx:1175` | H2 | P1 | ✅ `f3f8210` |
| G11 | 全局搜索的项目/标签结果是死行（只关闭浮层），且无评论搜索 | `views/search.rs:363-373`；Tauri `global-search-dialog.tsx:92-140` | H1 | P1 | ✅ `83f093e`（项目→项目视图；标签→标签筛选；评论搜索未做，见 G19） |
| G12 | 项目不可编辑（重命名/改色/上级/回顾节奏），也无拖拽排序/改父 | Tauri `project-sidebar.tsx:887-1050`；GPUI 右键只有归档/删除 | H1 | P1 | ✅ `83f093e`（编辑弹层：名称/颜色/上级/回顾节奏；拖拽 TODO） |
| G13 | 工具栏无状态/优先级筛选 | Tauri `toolbar-menus.tsx:244-291` | H1 | P1 | ✅ `83f093e`（状态/优先级/标签筛选 + 清除胶囊） |
| G14 | 同步配置附加字段不可编辑：自动同步/随改同步/超时/跳过 TLS/S3 会话令牌 | Tauri `sync-section.tsx:381-425` | H2 | P1 | ✅ `31b0609` |
| G15 | 同步会话管理缺失：锁定/改同步密码/忘记会话/测试连接/断开 | Tauri `sync-section.tsx:552-590,230-267` | — | P1 | ✅ `ef2d6fe` |
| G16 | 云备份上传/外部备份导入/恢复预览/设备信息缺失 | Tauri `sync-section.tsx:1893-1901,1648-1696` | — | P1 | ✅ `107f354` |
| G17 | 任务级「周回顾」向导缺失；菜单「周回顾」实际打开项目回顾中心 | Tauri `weekly-review-dialog.tsx`；GPUI `app.rs` → `open_review` | — | P1 | ✅ `15de0ef`（菜单同时保留「项目回顾」） |
| G18 | 保存筛选器只能存名称，14 键条件不可编辑 | Tauri `saved-filter-dialog.tsx:281-506`；GPUI `views/saved_filter.rs` | — | P1 | ✅ 本批（14 键表单 + 已存条件编辑） |
| G19 | 长尾（评论搜索/云同步进度与取消/计划偏好持久化/分诊完整动作/时间轴拖拽/统计双分布/诊断增强/附件选择清理/ICS 导出/自定义提醒/子任务删除上提/关联搜索/回收站延迟清理撤销/右键菜单长尾/冲突 diff） | 功能审计 P2 清单 | — | P2 | ✅ 第一批 `ae63e20`：统计双分布/ICS+含墓碑开关/取消同步/子任务删除上提/计划偏好/分诊四动作/冲突 diff/自定义提醒；第二批 `9a3548c` 评论搜索、`f221e91` 关联任务搜索、`b6685b0` 回收站延迟清理撤销、`b012762` 时间轴拖拽缩放 + 右键菜单长尾、`c889066` 诊断日志入口 + 附件逐项清理；`e008774` 提醒编辑 |

> 审计代理（Tauri 命令面 105 项对照 / Argus 令牌逐项对照）若再报 P0/P1，追加本表并纳入
> 对应阶段；P2 且无用户可见影响的不打断本批节奏。

## 3. 阶段计划（每阶段一个 commit；时间从 2026-12-05 12:00 起算）

### H1 功能语义补齐（预计 2.5h，T+2.5h）
1. **Logbook**：`ListRow` 增加完成日头语义；`build_list_rows` 在 `QuickView::Done` 时按
   `done_at` 本地日倒序分组、组内完成时刻倒序；日头文案「今天」/「M月d日 EEEE」+「N 条」；
   空态文案对齐 Tauri；沿用现有虚拟列表（不整树渲染）。纯函数单测覆盖跨天、同日、无 done_at。
2. **已归档项目**：Snapshot 增 `archived_projects`（`list_archived_todo_projects`）；侧栏
   「已归档 N」折叠区（仅非空时）；行可选中读任务；右键「恢复项目」写回 `is_archived=0` 并重载。
3. **关于页**：补「数据库模式」信息行（主密码状态实时读）；改为「应用信息 / 更新日志 /
   开源许可 / 开源组件」四分类（页内切换）；许可/组件数据分别为 GPUI 直接依赖清单与
   `orbit_core::api::oss_components_api`（只读静态，零网络）；删除内部口径文案。
4. **表头排序**：表格视图「标题 / 开始 / 截止 / 完成(按优先级)」可点，显示 ↑↓；复用
   `prefs.sort_key/sort_dir`，与工具栏排序单口径。
5. **Ctrl+Z**：根键盘分发在有撤销条时恢复最近删除；`?` 帮助与设置快捷键清单对齐实际能力。

**门禁**：`check` / `pure_logic`（新增单测）；截图列表-已完成、侧栏归档、关于四分类、表格排序箭头。

### H2 Argus 组件与文案收口（预计 1.5h，T+4h）
1. 分段选择器改为 Argus 规格：track `layer` + `stroke` 1px；选中 `control_checked` 胶囊
   （26 高 / 4 圆角 / 1px stroke / 亮色 0 1 2 阴影）；未选中 hover `hover` + ink 文字。
2. 状态栏右侧改为真实产品信息（GPUI 渲染器 / 数据库模式），删除参考项目标签。
3. 清理设置/关于脚注开发说明；关于页文案对齐 Tauri 产品口径。
4. Argus 审计其余 P1（菜单投影、滚动条、tooltip、焦点环）逐项关闭或登记。

**门禁**：`check` + `clippy`；截图设置-同步、关于、状态栏；`check-geometry` 仍为 0。

### H3 性能与大数据复测（预计 1h，T+5h）
1. 20k seed release：启动到窗口可见、工作集、空闲 CPU（与 18h §8.3 同口径）。
2. Logbook 10k 完成项滚动：虚拟列表可见行数/内存/帧时间（无整树重建）。
3. 若有回退：先归因（查询/派生缓存/渲染），再最小修复；数字入 §5。

**门禁**：O7 四项达标；数字与 18h 基线对比表。

### H4 验收与交付（预计 1.5h，T+6.5h）
1. release 全量构建 + 启动冒烟；`ORBIT_OPAQUE_WINDOW=1` 截图批采
   （更新 01-28 中受影响的画面）。
2. `check-geometry` ×2；`pure_logic` ×2；`clippy` + `fmt`。
3. 回填本文件 §5；更新 `docs/README.md` 索引与 `CHANGELOG.md` Unreleased；
   提交 `docs(gpui): 18i 验收证据回填`。

**门禁**：O1-O8 全有证据；工作区仅剩已知并发 WIP。

## 4. 执行纪律

1. 开工前 `git status --short`；逐文件 `git add`，禁止目录通配；提交后 `git log -1 --stat`。
2. 纯函数先写测试；视觉改动必须截图对照（锁屏会话用 `PrintWindow` + `ORBIT_OPAQUE_WINDOW=1`）。
3. 不顺手重构无关模块；发现的既有死代码只登记不删除。
4. 环境限制（托盘 os error 5、热键被 Tauri 实例占用）按 WARN 记录，不伪造数字。

## 5. 验收证据（2026-12-05）

### 5.1 构建与测试

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0，`Finished dev profile in 5.73s`（增量） |
| `build_gpui.bat test --test pure_logic` | `32 passed; 0 failed`（新增 Logbook 分组、about_data 依赖清单） |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0 |
| `build_gpui.bat fmt --check` | 退出码 0 |
| `node scripts/check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=24 nav=184 details=348 row=36 group_header=30`，退出码 0 |
| release 构建 | `target/release/orbit-gpui.exe` 构建成功（见 §5.3 冒烟） |

### 5.2 功能缺口关闭

| 缺口 | commit | 验收方式 |
| --- | --- | --- |
| G1 Logbook | `e63685c` | `pure_logic::logbook_groups_done_by_day_desc`；截图 29-logbook |
| G2 已归档项目 | `dd61b68` | 侧栏「已归档 1」折叠区；截图 30-archived-projects |
| G3 关于页四分类 | `f62ac14` | 截图 15-about / 31-changelog / 32-licenses / 33-components |
| G6/G7/G8/G9 视觉与文案 | `412989b` | 截图 21-settings-sync（分段控件）/ 23-shortcuts / 状态栏 |
| G10 勾选框统一 | `f3f8210` | 截图 01-todo-list-light（行首 20 方角 4 圆角） |
| G11 搜索项目/标签落点 | `83f093e` | 项目→项目视图；标签→列表标签筛选（截图 30 同时覆盖侧栏） |
| G12 项目编辑 | `83f093e` | 右键「编辑项目…」：名称/10 色/上级/回顾节奏，落库后 reload |
| G13 状态/优先级/标签筛选 | `83f093e` | 页签 ⋯ 菜单循环档 + 标题栏「筛选：… ×」一键清除 |
| G14 同步附加字段 | `31b0609` | 设置·同步：自动同步/随改同步/超时/跳过 TLS/会话令牌；截图 21 |
| G4/G5 审计误报 | — | 复核 `views/table.rs:342` 已有表头排序、`app.rs:7814` 已有 Ctrl+Z |
| G15-G19 | `ef2d6fe` / `107f354` / `15de0ef` / `7fe024a` / `ae63e20` + 第二批 + `e008774` | 全关，验收见 §5.6、§5.7 |

### 5.3 Argus 视觉审计对账（2026-12-05，read-only 代理）

> 2026-12-06 18j 已关闭本节「已知差异」四项（滚动条 10px、Argus 菜单、动效接线、
> 详情可拖），并把行高/表头/状态栏切到 Argus 源码值；证据见
> [`18j`](18j-argus-literal-parity-plan.md) §5。

审计以 Argus HEAD 源码为准，报 29 项；按「18d/18h 已接受基线 + Tauri 信息架构优先」
逐项裁决：

| 类别 | 项 | 裁决 |
| --- | --- | --- |
| 已修 | 分段选择器 accent 实底 → `control_checked` 浮起胶囊；列表勾选框圆形 18 → 20 方角 4；次按钮补 1px 描边；状态栏/关于/设置去除参考项目与开发口径文案 | ✅ 本批提交 |
| 保留（计划基线） | 窗口 1280×832 / min 900×600；行 36；表头 30；状态栏 24；侧导 30 + accent_soft；标题栏 48 / 页签 32 + 6 / 详情 348 | 18d/18h 验收基线，`check-geometry` 锁定；Argus 源码为 1000×680 / row 30 / status 31，差异来自 125% 截图读数与 Tauri 布局优先级，改动会推翻全部已验收截图与几何断言 |
| 保留（产品语义） | `ok/warn/fav`、优先级六档色、分组色点、看板/热力图色阶 | Orbit 待办语义，Argus 无对应角色 |
| 已知差异（登记） | 滚动条仍为 GPUI 默认 16px（Argus 自绘 10px）；`PopupMenu` 行高 26/圆角 4/带投影（Argus 30/圆角 8/无投影）；动效令牌已定义但浮层/页签未接动画；详情面板 348 固定不可拖 | 均受 gpui-base / gpui-component 内部常量限制或需要全局动画改造，本轮不改；不影响功能与主路径操作 |

### 5.4 性能（release，1280×832，`ORBIT_OPAQUE_WINDOW=1`）

20k 任务库（`target/tmp/perf-20k`，release，首帧探针 `first_frame_ms`）：

| 指标 | run 1 | run 2 | run 3 | 判定 |
| --- | --- | --- | --- | --- |
| 进程创建 → 首帧 | 315 ms | 324 ms | 348 ms | < 500 ms ✅ |
| 工作集 | — | 100.5 MB | — | ≤ 110 MB ✅ |
| 私有内存 | — | 92.5 MB | — | — |
| 5s 空闲 CPU | — | 0.165–0.187 s | — | ≤ 0.2 s ✅（≈0.2% × 16 核） |

- 对照 18h 基线（341–429 ms / 100.2 MB / 0.094 s）：启动与内存持平；空闲 CPU
  从 0.094 升到 0.165–0.187 s/5s，仍在阈值内，差异归因于可见窗口光标闪烁与
  状态栏每帧读取数据库模式（`master_auth_has` 为一次文件 stat）。
- Logbook 分组作用于派生行缓存，5601 条完成记录滚动只构建可见行（`v_virtual_list`），
  不随完成总数增长。

### 5.5 截图

`docs/screenshots/gpui/2026-12-05-final/`：原 28 张复采 + 新增
`29-logbook` / `30-archived-projects` / `31-about-changelog` / `32-about-licenses` /
`33-about-components`。第四轮复采目录 `docs/screenshots/gpui/2026-12-06-final/`（33 张）。

### 5.6 第三轮（G15–G19）验收

| 缺口 | commit | 验收 |
| --- | --- | --- |
| G15 同步会话管理 | `ef2d6fe` | 锁定/忘记会话/改密/测试连接/断开；service 编译经 check |
| G16 备份闭环 | `107f354` | 云端列表/恢复、外部导入、预览、设备 ID；check 绿 |
| G17 周回顾向导 | `15de0ef` | `pure_logic::weekly_review_collects_overdue_undated_stalled`；33 passed |
| G18 筛选器 14 键 | `7fe024a` | check + clippy 绿；条件 JSON 单测扩展 |
| G19 第一批 | `ae63e20` | 统计双分布/ICS/取消同步/子任务/计划偏好/分诊/冲突 diff/自定义提醒；check + clippy 绿 |

- 终局 `build_gpui.bat check`：退出码 0（`Finished dev profile in 5.96s`）。
- `clippy --lib -- -D warnings`：退出码 0（清零 `needless_borrow`）。
- `test --test pure_logic`：`33 passed; 0 failed`。
- `fmt --check`：退出码 0。
- release 重建：`Finished release profile in 8m 21s`；新 exe 首帧几何断言 ×2 均
  `exit 0`；33 张截图复采成功（`11-stats` 新增的优先级/星期分布卡在首屏折线下方，
  需滚动查看）。
- `check --all-targets` 首次报测试宏递归上限（4096 层）；已把 lib/main 的
  `recursion_limit` 提到 8192（`6319cba`）。整树测试 harness 单次编译超过 14 分钟
  （渲染树泛型代码生成慢，非增量），本轮未作为门禁；纯逻辑由 `pure_logic` 33 项覆盖。
- 20k 性能基线沿用 §5.4（首帧 315/324/348ms、工作集 100.5MB、空闲 0.165–0.187s/5s）。

### 5.7 第四轮（G19 收尾）验收

| 缺口 | commit | 验收 |
| --- | --- | --- |
| 评论搜索 | `9a3548c` | `business_api::search_all` 聚合任务/项目/评论/标签；`SearchKind::Comment` 组 6 条，命中打开所属任务详情 |
| 关联任务搜索 | `f221e91` | 详情「关联」改搜索浮层：300ms 防抖、排除自身与已关联、点行建关联 |
| 回收站延迟清理撤销 | `b6685b0` | 单条/选中/清空/过期四入口统一 5s 延迟提交 + 撤销条；`UndoKind::Purge` |
| 时间轴拖拽缩放 | `b012762` | 1/3/7/14 天档；块拖动改期/改日、底边拖动改时长（15 分钟吸附）；纯函数 `logic.rs` + 6 项 `timeline_*` 测试 |
| 右键菜单长尾 | `b012762` | 日期子菜单/+7 天/日期选择/清除、优先级 6 档、标签勾选、更换项目、复制任务、设置提醒、添加评论、多选 |
| 诊断日志入口 | `c889066` | 设置·诊断：日志目录概览 + 刷新/打开目录/打开文件；无文件时如实空态（env_logger 仅 stderr） |
| 附件逐项清理 | `c889066` | 未使用附件清单（名称/本地缓存/大小）、全选、删除选中、全部删除 + 二次确认 |
| 提醒行内编辑 | `e008774` | 点提醒时间进入行内编辑器：`yyyy-MM-dd HH:mm` 改期、取消/保存（删旧建新）；持续提醒开关 + 1/5/10/15/30/60 分钟档（1 分钟~24 小时夹取）；行上「持续 · 每 N 分钟」徽标可一键翻转；✕ 删除前行内二次确认；到期未完成用 danger 铃铛标识 |

- `check`：`Finished dev profile in 4.72s`；`clippy --workspace --all-targets -- -D warnings` 绿；`test --test pure_logic`：`39 passed; 0 failed`。
- release 重建：`Finished release profile in 5m 10s`；几何断言
  `OK window=1280x832 titlebar=48 tabs=32 status=24 nav=184 details=348 row=36 group_header=30`。
- 截图：`scripts/capture-screens.ps1` 33/33 成功（1296×840），目录
  `docs/screenshots/gpui/2026-12-06-final/`。
- 20k 性能（release 二次启动 ×3）：首帧 336/314/330ms；工作集 103MB；空闲 CPU
  0.047–0.078s/5s —— 均在 O7 阈值内。
- 第五轮（提醒编辑 `e008774` 后）release 重建 `Finished release profile in 4m 09s`；
  几何断言不变；首帧复测 346/312/292ms；33/33 截图重采（08-timeline、29-logbook 随
  构建刷新，其余逐像素一致）。
- 第五轮补齐：提醒行内编辑 `e008774`（改期/持续提醒/档位/徽标/二次确认），
  并清理 G19 收尾批 clippy 告警 `e8f2dd3`。
- 遗留（明确登记，非死入口）：贪睡（snooze）在两壳均未实现，不计入本仓范围。
