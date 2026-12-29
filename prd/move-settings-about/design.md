# 设计文档：设置里的「关于」挪到独立关于页（GPUI + Rune + NSH）

## 一、需求理解

将三个桌面壳设置页里的「关于」分区/入口移除，把其能力（检查更新、立即重启、版本/运行时信息、更新日志、开源许可/组件）收敛到侧栏可直达的独立关于页；GPUI/Rune 并入「应用信息」页签，NSH 以独立关于视图承载原有关于内容（详见同目录 `requirements.md`）。

## 二、关键技术决策

1. **GPUI：更新状态与逻辑整体迁到 `OrbitApp`**
   - `SettingsPage` 的 `update_check` / `update_checking` / `update_checked_at` / `update_downloading` / `changelog_open` 与 `start_update_check` / `install_update` 只服务于设置「关于」，随分区一起删除；在 `OrbitApp` 新增同名更新状态（`update_check`、`update_checking`、`update_checked_at`、`update_downloading`、`update_message`），方法落到 `about_view.rs`。
   - `install_update` 需要 tokio runtime 执行下载任务：`OrbitApp.service` 是 `CoreService`，用 `self.service.handle()` 获取句柄（与壳内其它异步任务一致），不引入新依赖。
   - 更新检查仍保持「只手动触发、不轮询」，清单仍走 `crate::updater::check_available()`（`latest-gpui.json`）。
   - `relaunch_app` 从 `SettingsPage` 抽为 `crate::updater::relaunch_app()`，安全分区与关于页共用，避免跨模块调用设置页私有方法。

2. **GPUI：关于页「应用信息」页签的承接布局**
   - 复用现有 Arke 风格：在信息卡补「数据策略」行（全部本地存储 · 无账号 · 无遥测）；在信息卡后将「运行时」与「检查更新」放在独立分组卡（`group_box(p, "更新与运行时", ...)`，内部沿用 `row_frame` / `label_cell`），避免把操作行塞进只读信息卡。
   - 「运行时」行：右侧说明「GPUI + GPUI Kit + orbit-core」+「立即重启」按钮（`updater::relaunch_app()` 后 `cx.quit()`）。
   - 「检查更新」行与设置原卡同语义：检查中/下载中转圈文案、已是最新（`p.ok`）、发现新版本（强调色 + 「下载并安装」主按钮）、检查失败（危险色 +「复制下载链接」Ghost 按钮）、上次检查时间、`update_message` 下载/安装失败文案；按钮 id 保留 `about-check-update` / `about-install-update` / `about-update-copy-link` 便于验收。
   - 更新日志已由关于页「更新日志」页签完整展示（core 同源），不再迁移设置里的折叠日志与 `changelog_open`。

3. **GPUI：设置页 13 分区收口**
   - `SettingsSection` 删除 `About` 变体与 `ALL`/label/icon/id 对应分支；`ui/settings.rs` `SETTINGS_SECTIONS` 改为 13 项，`SETTINGS_CATALOG` 删除 `(13, ...)` 9 条，`setting_meta` 中仅被这些条目使用的说明可保留（通用回退，不影响行为）。
   - 导航渲染去掉「关于前分隔线」；`select_section`/分区渲染分支不再有 `About`；`ORBIT_START_SETTINGS_SECTION=about` 映射删除；`open_about_section` 无调用点，随删除。
   - 命令面板删除 `Command::SettingsAbout`（`ALL` 34 项），`PageAbout` 关键词补「更新 / 版本 / 检查更新」，保留「打开关于」。

4. **Rune：删除设置重复入口，独立关于页保持唯一承载**
   - `views/settings.rs`：导航删除 `set-about` 与分隔线；分区匹配删除 `13 => about_card`；`about_page()` 保持不变（已含四页签与检查更新/发布页）。
   - `ui/settings.rs`：`SETTINGS_SECTIONS` 13 项，删除目录 `(13, ...)` 16 条。
   - `views/settings.rs::dynamic_settings` 删除 OSS 组件与更新日志的动态条目（section 13），`search_results` 删除 `about_tab_for_title` 分页签跳转逻辑；`open_settings` 上限 `min(13)`→`min(12)`。
   - `state.rs`：命令表删除 `settings_about` 与其分发分支；「关于」命令关键词补「更新 / 版本 / 检查更新」。
   - 测试同步：`settings_sections_render_real_controls` 去掉 `(13, 版本)` 并改为 13 项；高 DPI/字号/关于页矩阵中设置循环 `0..=13`→`0..=12`；关于更新复制链接用例改从 `Page::About` + `about_tab = 0` 渲染；设置搜索动态目录用例删除「命中 OSS 组件切关于页签」断言，保留日志/模板动态命中。

5. **NSH：新增顶层关于视图 `about`**
   - 把 `settings.tsx` 中 `AboutSection` 及其专用 import（`checkForUpdate` / `promptForUpdate` / `resolveReleaseFallbackUrl` / `appInfo` 运行时格式化等）迁到新文件 `app/about_view.tsx`，导出 `AboutView`（内部保留 `effect` 懒加载更新日志/开源组件/运行时信息），外层用 `ScrollArea` + 内容列（与设置/统计同宽口径），内容沿用原 `SettingsTitle text="关于"` + 信息卡 + 检查更新 + 开源组件 + 更新日志。
   - `App.tsx`：`view() === "about"` 渲染 `<AboutView />`；顶部 `ViewHeader`/TodayStrip 与任务视图渲染条件均排除 `"about"`。
   - 入口：侧栏「关于」IconButton 与状态栏版本胶囊由 `openSettings("about")` 改为 `selectView("about")`；`store.ts::selectView` 对 `about` 同步收起详情面板；命令面板 routes 增加 `r:about`「关于」入口；`SettingsSectionKey` / `SETTINGS_SECTIONS` / `OPEN_SETTINGS_SECTIONS` 删除 `about`。

6. **门禁与测试同步**
   - `perf-metrics/ui-entry-parity.mjs`：GPUI 侧 `SETTINGS_MAP` 不再映射 `updater → 关于`，新增 GPUI 顶层页映射（`updater → Page::About`）并纳入「每个 Tauri 分类必须落到某入口」校验；Rune 仍映射到设置标签「关于」会失效——Rune 也移除了设置关于分区，故 `RUNE_SETTINGS_MAP`/NSH 映射同样改为把 `updater` 映射到各自顶层关于页（Rune `Page::About`、NSH `ViewKey.about`），`/about` 路由映射 NSH 从 `settings` 改为 `about`。
   - `perf-metrics/gpui-style-audit.mjs`：设置分区断言 14→13。
   - `perf-metrics/nsh-style-audit.mjs`：分区清单去掉 `"about"`（12 项）；关于运行时信息断言改读 `app/about_view.tsx`。
   - `apps/desktop-nsh/App.test.tsx`：关于相关用例改走独立视图（侧栏/命令面板「关于」）；分区列表与高缩放矩阵去掉 `about`。
   - `apps/desktop-gpui/scripts/capture-screens.ps1`：删除 `28-settings-about` 场景。

## 三、实现步骤

1. 落盘本 PRD 文档（`prd/move-settings-about/`）。
2. GPUI：迁移更新状态/方法到 `OrbitApp`、`relaunch_app` 移入 `updater.rs`；在 `about_view.rs` 的应用信息页签加入「更新与运行时」；移除设置 `About` 分区/目录/命令面板项；同步测试、样式门禁、入口门禁与截图脚本。
3. Rune：移除设置关于导航/分支/搜索目录/动态目录/命令面板项并收口索引上限；同步单测。
4. NSH：抽离 `AboutView` 与独立 `about` 视图路由，切换侧栏/状态栏/命令面板入口，移除设置关于分区；同步无头用例与 audit 门禁。
5. 分壳验证：GPUI `cargo check` + `cargo test --test pure_logic` + `cargo fmt --check` + 相关 node 门禁；Rune `cargo test --lib` + `cargo fmt --check` + 门禁；NSH `nsh check` + 无头用例 + audit 门禁。

## 四、边界与风险

- GPUI 工作区已有未提交改动（`views/settings.rs` 等），编辑必须基于当前内容做增删，不得回退他人 WIP。
- 更新检查依赖网络，单测/门禁只验证静态结构与状态字段，不做真实请求。
- Rune 设置搜索不再命中关于页条目属预期行为；如未来需要跨页搜索，另行设计，不在本次范围。
- NSH `about` ViewKey 原本已存在但未渲染，本次启用时需确认首屏默认视图、状态栏与窄窗布局条件均已排除 `about`，避免任务列表/页头叠加显示。
- 入口一致性门禁原把 Tauri `updater` 绑定到设置分区「关于」；三壳均改为顶层关于页后必须同步门禁语义，否则误报。

## 五、验证记录

- **GPUI**：`build_gpui.bat check --lib --offline` 通过（2m53s）；`build_gpui.bat test --test pure_logic --offline` **231 passed / 0 failed**；`cargo fmt --check` 0。
- **Rune**：`cargo test --lib --offline --config .cargo/local.toml` **289 passed / 1 failed**（失败项为既有 WIP 的 `service::tests::settings_backup_attachment_and_reminder_poll`：导出全量备份要求先解锁同步密码，与本次关于迁移无关）；本次涉及的 `settings_search_indexes_dynamic_rows`、`settings_sections_render_real_controls`、`search_project_row_and_update_copy_link_render` 定向复跑通过；改动文件 rustfmt 干净（`widgets.rs` 既有 WIP 格式差异未触碰）。
- **NSH**：`nsh check . --format json` **ok: true（0 errors / 0 warnings）**；无头用例首跑 **161 passed / 3 failed**，失败项为既有 WIP/数据相关的 `initializes sync encryption and exports a local backup`、`links tasks and records activity`、`quick add inline controls set priority, project, due and reminder`，本次关于相关用例（独立关于视图更新日志、命令面板关于、运行时信息）均已通过。
- **门禁**：`ui-entry-parity` 通过（设置 13 类 → 三壳各 13 分区）；`gpui-style-audit` 126/126；`nsh-style-audit` 76/76；`rune-style-audit` 129/129；`cross-shell-geometry`、`nsh-parity`、`audit-unbounded`、`oss-parity`、`gpui-gate`、`rune-gate` 通过。`gpui-parity` / `rune-parity` 报出的 `changelog_api::changelog_versions` / `stats_api::aggregate_with_index` 为既有 WIP 差异，与本次改动无关。
