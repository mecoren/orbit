# 需求文档：设置里的「关于」挪到独立关于页（GPUI + Rune + NSH）

## 一、需求理解

当前桌面壳把「关于」同时放在两处：设置页左侧分区里的「关于」（含版本、渲染引擎、数据说明、立即重启、检查更新、更新日志），以及侧栏页脚的独立「关于」页。用户要求把设置里的「关于」功能挪到真正的关于页，并从设置导航中移除该分区。

已确认范围与承接方式（用户选择）：

- **范围**：`apps/desktop-gpui`、`apps/desktop-rune`、`apps/desktop-nsh` 三个壳同步处理。
- **承接方式**：检查更新、立即重启等能力并入关于页的「应用信息」页签；更新日志、开源许可、开源组件沿用关于页现有页签/区块。

## 二、现状盘点

### GPUI（截图所示壳）

- 设置页 14 分区，第 14 项为「关于」：`views/settings.rs` `SettingsSection::About` + `about_card()`（应用 / 版本 / 渲染引擎 / 数据 / 运行时「立即重启」 / 检查更新 / 更新日志）。
- 独立关于页 `app/about_view.rs`：左导航四页签（应用信息 / 更新日志 / 开源许可 / 开源组件）；应用信息已有版本、渲染引擎、数据库模式、技术栈、界面框架、产品能力，但**缺少**运行时「立即重启」与「检查更新」。
- 侧栏页脚有「关于」按钮（`app/sidebar.rs` → `Page::About`），命令面板同时有「打开关于」（`PageAbout`）与「关于与更新」（`SettingsAbout`，跳设置分区）。

### Rune

- 设置页 14 分区，第 14 项「关于」与独立 `about_page()` 复用同一 `about_card()`（`views/settings.rs`）；独立关于页已含应用信息（含检查更新、发布页）与其余页签，设置里的「关于」只是重复入口。
- 命令面板同时有「关于」（`Page::About`）与「关于与更新」（`settings_about` → `open_settings(13)`）；设置搜索目录/动态目录有 16 条 `section: 13` 条目并带 `about_tab_for_title` 跳转逻辑。

### NSH

- 设置页 14 分区（`SETTINGS_SECTIONS`），含「关于」→ `AboutSection()`（信息 + 检查更新 + 开源组件 + 更新日志）。
- `ViewKey` 已含 `"about"` 但 App.tsx 未渲染独立关于视图；侧栏「关于」按钮、底部状态栏版本胶囊都调用 `openSettings("about")` 借道设置页；命令面板「设置：关于」来自 `OPEN_SETTINGS_SECTIONS`。

## 三、功能需求

1. **移除三壳设置页的「关于」分区/入口**
   - GPUI：`SettingsSection` 由 14 项减为 13 项（去掉 `About`），导航分隔线、分区渲染分支、`about_card`/更新检查状态、`open_about_section`、设置搜索目录 `(13, ...)` 条目、`ORBIT_START_SETTINGS_SECTION=about` 映射一并移除；命令面板移除 `SettingsAbout`（保留 `PageAbout`「打开关于」）。
   - Rune：设置页 14 分区减为 13 项，移除 `set-about` 导航行与分隔线、`13 => about_card` 分支、设置搜索目录/动态目录中的 13 分区条目与 `about_tab_for_title`、`open_settings` 上限 13→12、命令面板 `settings_about`。
   - NSH：`SETTINGS_SECTIONS` 与 `SettingsSectionKey` 去掉 `about`；设置页不再渲染 `AboutSection`；`OPEN_SETTINGS_SECTIONS` 去掉关于项；侧栏「关于」按钮与状态栏版本胶囊改为打开独立关于视图。

2. **把设置「关于」的能力迁入独立关于页**
   - GPUI：在「关于 → 应用信息」页签补齐数据策略说明、运行时（立即重启）与检查更新区域：手动检查更新、检查中/下载中状态、已是最新/发现新版本/检查失败文案、上次检查时间、失败时「复制下载链接」、「下载并安装」、下载/安装失败文案；更新状态字段与异步逻辑从 `SettingsPage` 迁移到 `OrbitApp`；`relaunch_app` 抽到共用模块供安全分区与关于页复用。
   - Rune：独立关于页已具备上述更新检查/安装与发布页能力，保持不变；移除设置重复入口后，命令面板「关于」保留（补充更新/版本关键词）。
   - NSH：把原 `AboutSection` 内容抽成独立「关于」视图 `view() === "about"`（含应用信息、检查更新、开源组件、更新日志），侧栏/状态栏/命令面板均直达该视图。

3. **入口与搜索衔接**
   - 命令面板：三壳不再出现「设置 → 关于」项；「打开关于」直达独立关于页。
   - NSH 命令面板新增「关于」顶层跳转项（`selectView("about")`）。
   - 返回/切换视图时 NSH 关于视图与设置/统计/回收站同口径收起详情面板。

4. **同步测试与门禁**
   - GPUI：`tests/pure_logic.rs` 设置分区数 14→13；`perf-metrics/gpui-style-audit.mjs` 设置分区数断言更新；`perf-metrics/ui-entry-parity.mjs` 中 Tauri `updater` 分类对 GPUI 改为校验顶层 `Page::About`；截图脚本移除失效的 `settings-about` 场景。
   - Rune：相关单测（分区数、关于页更新行、设置搜索动态/静态目录）同步；`RUNE_SETTINGS_MAP` 仍映射 Tauri `updater` 到 Rune 设置标签时需按新结构处理。
   - NSH：`App.test.tsx` 关于相关用例改走独立关于视图；`perf-metrics/nsh-style-audit.mjs` 分区清单与关于断言同步。

## 四、验收标准

- 三壳设置页均不再出现「关于」分区/入口，设置分区数各减 1（GPUI 13 / Rune 13 / NSH 13）。
- 三壳独立关于页均可完成：查看版本/运行时信息与立即重启（GPUI）、检查更新（含失败复制下载链接、发现新版本下载并安装）、查看更新日志/开源许可/开源组件。
- 命令面板不再有「设置分区 → 关于与更新」，有直达独立关于页的「关于」入口。
- 相关单测、类型检查、样式/入口门禁通过（GPUI `cargo check`/`pure_logic`、Rune `cargo test --lib`、NSH 无头用例与 audit 脚本）。

## 五、边界与风险

- `perf-metrics/ui-entry-parity.mjs` 原先把 Tauri 的 `updater` 分类强制映射到三个壳的设置分区「关于」；本次 GPUI 改为顶层关于页后需同步调整门禁逻辑，避免误报。
- Rune 设置搜索原本能命中关于页条目并切关于页签，移除后这些条目不再出现在设置搜索中（属预期），相关单测需改为验证不再命中。
- 工作区存在未提交改动（多壳 WIP），编辑时不得回退无关改动。
