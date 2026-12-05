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
| O1 | 编译绿 | `build_gpui.bat check --all-targets` 退出码 0 |
| O2 | 纯逻辑测试全绿且可复现 | `build_gpui.bat test --test pure_logic` ≥ 30 passed / 0 failed，连跑两遍 |
| O3 | Lint/格式绿 | `clippy --lib -- -D warnings` 与 `fmt --check` 退出码 0 |
| O4 | 功能面无死入口 | 18i §2 缺口表全关；`rg "TODO|unimplemented!"` 仅剩诚实降级文案 |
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

| # | 缺口（用户可见） | 证据 | 阶段 | 严重度 |
| --- | --- | --- | --- | --- |
| G1 | 「已完成」视图是普通任务列表：不按完成日分组、无「今天 / M月d日 星期」日头、无完成历史语义（Tauri Logbook） | Tauri `logbook-view.tsx`；GPUI `logic.rs:261` 对 Done 直接平铺 | H1 | P1 |
| G2 | 项目可归档但无「已归档」区、无恢复入口（归档后从侧栏消失） | Tauri `project-sidebar.tsx:805`；`business_api::list_archived_todo_projects` 在 GPUI 零调用；`app.rs:1509` 只有归档写路径 | H1 | P1 |
| G3 | 关于页缺「开源许可 / 开源组件 / 数据库模式」，且正文泄漏「双壳并存 / Tauri 版 / 视觉基线 Argus」内部口径 | Tauri `about-page.tsx` 四分类；GPUI `app.rs:6636-6748` | H1 | P1 |
| G4 | 表格视图表头只读：Tauri 支持点表头排序（标题/开始/截止/优先级）并显示 ↑↓ | Tauri `task-table-view.tsx:463`；GPUI `app.rs:4056` 静态 `cell()` | H1 | P1 |
| G5 | `?` 帮助面板承诺 `Ctrl+Z 撤销最近的删除`，根键盘处理无此分支（只有撤销条按钮） | `app.rs:6910` vs `app.rs:7160` 键盘分发 | H1 | P1 |
| G6 | 分段选择器偏离 Argus：选中档为 accent 实底；Argus 为 `control_checked` 浮起胶囊 + 1px 描边 + track `layer` 底 | Argus `widgets.rs:569-775`；GPUI `settings.rs:5853` | H2 | P1 |
| G7 | 状态栏右侧显示「GPUI · Argus 视觉基线」——参考项目名进入产品界面 | `app.rs:3329` | H2 | P2 |
| G8 | 设置/关于脚注含「GPUI 壳暂不提供…」「构建信息取自 Cargo.toml…Tauri / 移动端同源」等开发说明 | `settings.rs:4983`、`settings.rs:6026`、`app.rs:6660/6748` | H2 | P2 |
| G9 | 快捷键清单与 Tauri 不一致（Tauri 含 Ctrl+Z / Ctrl+P 等），且 `?` 面板多出未实现的 Ctrl+Z | Tauri `shortcut-help.ts`；GPUI `settings.rs:5997`、`app.rs:6900` | H1 | P2 |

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

## 5. 验收证据（施工中逐项追加）

（待 H1 起填写：命令输出、截图路径、性能数字。）
