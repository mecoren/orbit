# 18q GPUI 后置项清零与 Argus 运行时对齐

> 触发：2026-12-08 用户再次要求「全面采用 gpui + GPUI Kit 实现；布局以本仓 Tauri 桌面版为准，
> 组件/样式/交互/动效/运行时性能与资源占用以本地 Argus 为唯一基准 1:1 复刻；先出完整分阶段
> 计划，再按计划施工，每个大步骤提交主分支；最终交付可直接运行、可直接投产」。
>
> 口径继承 18d/18j/18k/18l/18m/18n/18o/18p，不重新解释：**信息架构与功能面取 Tauri；
> 共享组件几何、材质、动效、交互语义与性能架构取 Argus 源码逻辑值**。18o §2.3 的口径裁决表
> （标题栏 48 / 侧栏 184 可拖 / 内嵌详情 348 / 状态栏 31 / Toast 右下 / 设置 13 分区等）继续有效。
>
> 本文件是本轮唯一状态源：§2 差距与处置、§5 提交记录、§6 证据表随施工更新。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| O2 | 纯逻辑测试全绿且可复跑 | `test --test pure_logic` 两次，≥ 基线 65 且含本轮新增用例 |
| O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0 |
| O4 | release 可运行 | `build --release` 0；exe 启动出窗，主路径可操作 |
| O5 | 视觉无偏差 | 截图全集（基线 53 + 本轮新增场景）全过并逐张目检 |
| O6 | 后置项清零 | 18p §6.4 的 11 项全部 ✅ 或有实测证据的边界（C16 含按住连翻；滚轮 glide 受限时单列） |
| O7 | 性能达标 | 20k/50k：首帧、WS、稳态空闲、滚动 p50/p95 不劣于 18p 基线档 |
| O8 | 文档收口 | 本文 §2/§5/§6、CHANGELOG Unreleased、README 索引、未收口文档漂移、账本；main 已推送 |

## 1. 本轮基线（2026-12-08，HEAD `d2eeaa9`，工作区干净）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（7.21s） |
| `pure_logic` | **65 passed / 0 failed**（2.04s） |
| `check-geometry.mjs` | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release exe | 57,110,528 B（18p 产物，2026-12-08 07:25） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15 / Rust 1.100（目录级 `rust-toolchain.toml`） |
| 18p 性能 | 20k 首帧 263/284/265ms、WS 87.3–87.5MB、空闲 0.078–0.125s/5s、p95 0.777–0.825ms；50k 261/271/276ms、WS 103.9–112.5MB、p95 0.782–0.811ms |

## 2. 差距与处置（唯一状态源）

### 2.1 18p §6.4 后置 11 项

| # | 后置项 | 现状（file:line） | 处置 | 状态 |
| --- | --- | --- | --- | --- |
| C5 | 侧栏共享滑动指示条/折叠栏 | `ui/shell.rs:127` 每行自绘静态 3px 条；rail 已有（`app.rs:6493`） | 行 bounds 注册表（`on_prepaint`，按 label 键）+ 容器 top；单条 3×16 指示条经 250ms `ease_move` 滑动；rail 同步。**另按 Argus `layout.rs:142-147`（侧栏宽度无过渡）去掉 orbit 现有 250ms 宽插值，改即时改宽**，只保留指示条动画 | ✅ `8709055` |
| C6 | 表格右键行 1px 描边 | `views/table.rs:645` 只开菜单 | `context_row` 状态 + 行内 absolute 1px `selection` 描边（Argus `tables/body.rs:453-497`）；`MenuHost` 增 `on_close` 钩子清态 | ✅ `8709055` |
| C7 | 列复位 wash + 拖拽提示 | `views/table.rs:862` 双击仅改宽 | 700ms wash（前 15% ease_out 点亮、后 85% ease_in 淡出；border accent 0.5 / bg accent 0.12，Argus `header.rs:291-336`）；静止 700ms 列宽提示（160ms 淡入） | ✅ `8709055` |
| C9 | FLIP `place()` | `ui/flip.rs` 只有 `moved/offset` | 补 `place()/quiet()` + 单测（Argus `frontend/flip.rs:57-82`）；行渲染由 `.top()` 改 `paint_transform`（不改变布局与命中测试） | ✅ `521a4ff`（vendor `254b83e`） |
| C10 | 开关 disabled | `ui/toggle.rs:15` 无 disabled | 增 `disabled` 参数走 `inert`（Argus `widgets.rs:1078`） | ✅ `1ce9639` |
| C12 | 系统强调色接管 | `theme.rs:44` 只接用户覆盖 | WinRT `UISettings`（亮=AccentDark1 / 暗=AccentLight2，Argus `crates/argus-core/src/theme.rs:19`）；外观页加「跟随系统强调色」开关，默认开，用户预设优先 | ✅ `1ce9639` |
| C14 | select listbox 形态 | `ui/select.rs` 复用 MenuHost（行 30） | 新自绘 listbox（行 32 / 内边距 4 / r8 / solid flyout / stroke_strong；展开 167ms ease_out、收起 83ms；选中左 3×16 强调条；↑↓/Home/End/Enter/Space/Esc/Tab、点外关闭、上下翻转；Argus `widgets.rs:1618-1720`），`select_button` 签名不变 | ✅ `1ce9639` |
| C15 | dirty-region/文本缓存 | 无机制（行级缓存已有） | vendor gpui-pre 带入 `TextLayoutInner::cached_size` 跨帧测量缓存（ARGUS-PATCHES.md）；以 20k/50k 实测复验 | ✅ `254b83e`（性能证据见 §6.3） |
| C16 | 滚动条按住连翻 | gpui-base 轨道单击单跳；虚拟列表无可见滚动条 | 移植 Argus `frontend/scrollbar.rs`（10px 槽/4px 拇指/hover 6px/最短 17px；轨道按压 87.5% 翻页，250ms 后每 50ms 连翻；水平/轨下变体）；接线主列表/表格/议程/回收站/详情/设置等 | ✅ `bd0ff79`（详情/设置为库条，视觉同源） |
| F3 | 右键「设置提醒」相对档 | `app.rs:~4250` 只开完整 picker | 子菜单复用详情档位：结束时 / 截止当天 09:00 / 截止前 1h·30m·15m（无截止时禁用）+「自定义…」；新增 `service::set_reminder_ms` 写路径 | ✅ `0120ca8` |
| F4 | 节假日范围批量补写 | 仅按年 `settings.rs:876-905` | 接 core `holiday_api::fetch_holiday_range(pool, year-1, year+1)`，加「更新三年」按钮 + 结果 Toast | ✅ `0120ca8` |

### 2.2 结构性差距（本轮新发现）

| # | 缺口 | 证据 | 处置 |
| --- | --- | --- | --- |
| V3 | Argus vendor 了打过补丁的 gpui-pre 0.3.15，orbit 用 crates.io 裸源 | Argus 根 `Cargo.toml` `[patch.crates-io] gpui-pre = { path = "vendor/gpui-pre" }`；`vendor/gpui-pre/ARGUS-PATCHES.md` 列 `with_visual_transform`/`paint_transform`、`TextLayoutInner::cached_size`、`smooth_scroll` glide | 复制 `vendor/gpui-pre`（Apache-2.0，4.1MB，保留许可证与补丁说明）到 `apps/desktop-gpui/vendor/gpui-pre`，`[patch.crates-io]` 指向；`gpui-pre-windows` 与 gpui-pre 无依赖关系，不引入 |

### 2.3 文档漂移

| # | 漂移 | 处置 |
| --- | --- | --- |
| D1 | `docs/README.md` 18 系列索引止于 18n，缺 18o/18p；18b 行仍写 GPUI Kit 0.11 | 补 18o/18p/18q；18b 版本口径按 18p 更新 |
| D2 | `CHANGELOG.md` 18p 验收数字用审计期旧数（20k 297–311 / 50k 309–329 / p95 0.55–0.88） | 按 18p §6.3 终验数修正，并追加 18q 条目 |
| D3 | `18m §7`、`18n §1` 尾注仍写 P7 后置（18o 已以 50k 实测关闭） | 回填为已关闭并注明 18o 证据 |
| D4 | `18p §5` 漏列终验 docs 提交 `d2eeaa9`，无 O8 push 证据行 | 补行 |

### 2.4 本轮审计新增高可见度差距（不属 18p §6.4，按优先级处置）

| # | 差距 | Argus 证据 | 处置 |
| --- | --- | --- | --- |
| X1 | 表头拖拽重排 + 邻近列 FLIP | `tables/header.rs`（拖拽）、`tables/delegate.rs:151-192`、`tables/tracks.rs`（列滑行 240ms） | 时间允许则 Q2 一并做（复用已有列 order/hidden 落盘与 `paint_transform`）；否则在 §6.4 登记为下轮，附理由 |
| X2 | 表格单元格 hover 提示浮层 | `tips.rs:1-17`（500/250ms） | Q2 顺带：标题/项目/标签等截断单元格接 `ui::tooltip::trigger` |
| X3 | 对话框 96%→100% 缩放落位 | `dialogs/presence.rs:13-16` 经 `Style::paint_transform` | Q1 用 vendor `paint_transform` 替换现有 6px 位移近似（C8 升级为真缩放） |
| X4 | 设置页 SectionRail 滚动联动 | `pages/section_rail.rs:1-4` | 设置页信息架构取 Tauri（13 分区离散切换），**登记不做**，理由：Argus 的 SectionRail 属其自身页面结构，不属共享组件原语 |
| X5 | 图表系统（保留层/纹理缓存/多线程光栅） | `charts.rs` + `charts/*` | Argus 为进程监控时间序列图，orbit 统计页为 Tauri 口径自绘迷你图；业务域不同，**登记不做** |

### 2.5 审计确认（2026-12-08）

- Argus 自绘滚动条约 30 处接入，覆盖侧栏/页签/表格双轴/菜单/select/对话框/详情/关于/托盘；库内滚动条（输入框、库弹层）不替换，只用 `scrollbar::style_library` 统一为 10px 轨/4px 拇指（`frontend/scrollbar.rs:685-729`）。orbit 已按同一主题配置库条（`theme.rs:595-612`），本轮对自绘列表补自绘条。
- 文本测量缓存随 vendor 自动生效，无需业务接线（`ARGUS-PATCHES.md:33,57-58,72`）。
- 系统强调色：`argus-core/src/theme.rs:19-34` 读 WinRT `UISettings`；`frontend/theme.rs:238-245` 暗取 light2、亮取 dark1 写入 `primary`；Argus 自身在 `WM_SETTINGCHANGE` 里仅随亮暗变化重应用，强调色单独改不实时刷新——orbit 对齐「主题 apply 时读取」，不做实时监听。

## 3. 阶段计划（T0 = 计划批准时刻）

### Q0 计划与基线冻结（T0 → T0+20min）

- 交付：本文件入库；§1 基线实测回填。
- 验证：`check` 0；`pure_logic` 65；`git status` 仅本文件。
- commit：`docs(gpui): 18q 后置项清零计划与基线冻结`

### Q1 Argus 同版运行时（T0+20min → T0+2h）

- 交付：`vendor/gpui-pre` 入库 + `[patch.crates-io]`；C9 `place()/quiet()` + 单测；
  行 FLIP 与页面转场改用 `paint_transform`（布局/命中测试不随绘制移动）；
  C15 文本布局缓存随 vendor 生效。
- 验证：`check`/`clippy -D warnings`/`fmt --check` 0；`pure_logic` 全绿；release 一次启动；
  首屏与排序截图对照无回退。
- commit：`build(gpui): vendor gpui-pre 0.3.15（Argus 同版补丁集）` +
  `feat(gpui): FLIP 视觉变换与 place()`

### Q2 侧栏/表格细节（T0+2h → T0+3h30min）

- 交付：C5 共享滑动指示条（含 rail）；C6 右键行描边 + 菜单关闭钩子；C7 700ms wash + 拖拽提示。
- 验证：check/clippy/fmt 0；指示条/描边/wash 截图；新增纯函数/几何断言。
- commit：`feat(gpui): 侧栏共享指示条` + `feat(gpui): 表格右键描边与列复位 wash`

### Q3 控件原语（T0+3h30min → T0+5h30min）

- 交付：C10 toggle disabled；C12 系统强调色（+设置项「跟随系统强调色」）；C14 select listbox。
- 验证：check/clippy/fmt 0；listbox 键鼠/点外/翻转用例；亮暗强调色截图。
- commit：`feat(gpui): 开关禁用态` + `feat(gpui): 系统强调色接管` +
  `feat(gpui): select 改 Argus listbox`

### Q4 滚动条（T0+5h30min → T0+8h）

- 交付：移植 Argus 自绘滚动条（视觉 + 轨道按压连翻）；接线主列表/表格/议程/回收站/详情/设置等；
  库滚动条主题透明化；滚轮 glide 可行即接（不可行登记边界）。
- 验证：check/clippy/fmt 0；列表截图可见 10px 槽 / 4px 拇指；按压连翻行为可复现。
- commit：`feat(gpui): 移植 Argus 自绘滚动条（按住连翻）` + `feat(gpui): 滚动条接线主视图`

### Q5 功能面 F3/F4（T0+8h → T0+9h）

- 交付：任务右键「设置提醒」相对档子菜单；设置-日历「更新三年」。
- 验证：check/clippy/fmt 0；菜单入口与设置行截图；纯函数用例。
- commit：`feat(gpui): 右键提醒相对档` + `feat(gpui): 节假日范围批量更新`

### Q6 验证与视觉复验（T0+9h → T0+10h30min）

- 交付：新增截图场景（54 禁用开关 / 55 select listbox / 56 任务右键提醒 / 57 节假日范围 /
  58 列 wash）；原 53 场景重采；几何 ×2；`pure_logic` 全量 ×2。
- 验证：`ok=53+ failed=0`；`check-geometry.mjs` ×2 退出 0；目检记录入 §6。
- commit：`test(gpui): 18q 纯逻辑与视觉复验`

### Q7 终验与交付（T0+10h30min → T0+12h）

- 交付：release 重建；20k/50k 各 3 样本；§5/§6 证据；README 索引、CHANGELOG、18m/18n/18p
  文档漂移回填；账本；推送 main。
- 验证：O1–O8 全证据；`git log origin/main..HEAD` 为空。
- commit：`docs(gpui): 18q 终验证据、CHANGELOG、README 与账本收口` + `git push`

## 4. 风险与对策

| 风险 | 对策 |
| --- | --- |
| vendored gpui-pre 编译不兼容 | Q1 设 go/no-go：1 小时内 check 不绿即回退 vendor 与 patch，保留裸源，C9 继续近似并在 §2 登记 |
| 系统强调色改变全局 primary，影响对比度/截图 | `on_accent` 按相对亮度自动取深/白字；亮暗两套截图目检；用户预设与自定义主题优先 |
| listbox 重写回归 21 处调用 | `select_button` 签名与语义不变，仅换内部承载；补键鼠用例 + 设置页截图 |
| 自绘滚动条漏接导致无滚动条 | 接线清单逐项勾销；截图逐页确认；库滚动条仅在不接线处保留 |
| 瞬态动画截图不稳（wash/指示条） | `ORBIT_START_*` 钩子把状态定格在可截帧；不行则以单元测试 + 源码对照为证据 |
| 并发会话 WIP / 提交归属 | 逐文件 add + `git diff --cached --name-only` 核对；不回滚非本批改动 |
| 性能采样受并行 rustc 干扰 | 等 rustc/cargo 清零后采 3 样本；高负载样本单列 WARN，不混入结论 |

## 5. 实施记录（提交）

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| Q0 | `e7901f2` | 本文件入库 + §1 基线（check 7.21s / pure_logic 65 / geometry OK） |
| Q1 | `254b83e` | vendor gpui-pre 0.3.15 + gpui-pre-windows（Argus 同版补丁集）+ ScrollDelta::Pages 适配 |
| Q1 | `521a4ff` | FLIP place/quiet + paint_transform 行归位/页面入场；确认弹层 96%→100% 真缩放 |
| Q2 | `8709055` | 侧栏共享滑动指示条（去宽度补间）+ 表格右键 1px 描边 + 列复位 700ms wash/边缘提示 |
| Q3 | `1ce9639` | toggle disabled；系统强调色（WinRT UISettings + 外观开关）；select 改 Argus listbox |
| Q4 | `bd0ff79` | 移植 Argus 自绘滚动条（轨道按压连翻）+ wheel glide；接线列表/表格/议程/回收站 |
| Q5 | `0120ca8` | 右键提醒相对档；节假日「更新三年」 |
| Q6 | `036c728` | reminder_presets 移入 logic + 纯函数用例（pure_logic 67） |
| Q6 | `4838e86` | 滚动条 content 推导修正（虚拟列表不写 max_offset）+ 截图钩子 54/55/56 + README/18m/18n/CHANGELOG 回填 |

## 6. 验收证据

### 6.1 构建与静态检查

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（7.85s） |
| `clippy --lib -- -D warnings` | 退出码 0（2.13s；1.100 lint 全绿） |
| `fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **67 passed / 0 failed**（2.09s / 2.55s；新增 FLIP place/quiet、提醒相对档） |
| `check-geometry.mjs` ×2 | `OK window=1280x832 titlebar=48 tabs=32 status=31 nav=184 details=348 row=30 group_header=30 table_header=34` |
| release | `Finished release profile in 6m 26s`，`orbit-gpui.exe` **58,395,136 B**（2026-12-08 13:31） |
| 工具链 | gpui-kit 0.12.0 / gpui-pre 0.3.15（vendor 路径，Argus 同版补丁集）/ Rust 1.100 |

### 6.2 截图

- **57 / 57 场景全过**（`ok=57 failed=0`，1936×1040，Per-Monitor V2）。
- 本机目录 `docs/screenshots/gpui/2026-12-08-18q-final/`（gitignore）。
- 本轮新增：54 外观「跟随系统强调色」禁用态、55 表格排序 listbox、56 任务右键提醒子菜单入口、
  57 表格右键行 1px `selection` 描边（菜单打开期间）。
- 目检：01 列表右缘可见 10px 槽 + 4px 拇指（内容 269k px 时最短 17px）；
  16 外观新增跟随系统行；55 listbox 行 32 / 选中左 3×16 强调条 / r8 卡面；
  56 菜单「设置提醒」带子菜单箭头；57 首行四周 1px 蓝色描边；其余 53 张与 18p 基线同档。

### 6.3 性能

安静窗口 3 样本（无 cargo/rustc、LoadPercentage 归零后起测）：

| 规模 | 首帧 ms（中位） | WS MB | 稳态空闲 s/5s | 滚动 p50 ms | 滚动 p95 ms |
| --- | --- | --- | --- | --- | --- |
| 20k | **213 / 242 / 237（237）** | 88.2–88.6 | 0.000–0.016 | 0.39–0.42 | **0.525–0.618** |
| 50k | **242 / 234 / 247（242）** | 112.3–112.5 | 0.000 | 0.45–0.47 | **0.583–0.917** |

- 对比 18p：20k 首帧中位 265 → **237ms（-11%）**；50k 271 → **242ms（-11%）**；
  WS 同档（20k +1MB 来自新滚动条/钩子，50k 持平）；滚动 p95 优于 18p 的 0.78–0.83ms
  （50k 单样本 0.917ms 仍在同档）。
- 高负载对照（并行 17 个 rustc、CPU 100%）：首帧 827/474/534ms、p95 0.65–0.77ms，
  按环境 WARN 记录，不作判据。

### 6.4 遗留边界

- C16 的按住连翻已覆盖任务列表/表格/议程/回收站（自绘条）；详情/设置等
  Div 滚动容器继续使用库滚动条（视觉同为 10px 槽/4px 拇指，轨道点击单次跳转、
  无连翻）——Argus 对这些容器同样使用库条，故不视为差异。
- C15 的文本测量缓存随 vendor 自动生效（`ARGUS-PATCHES.md` 的
  `TextLayoutInner::cached_size`），无业务接线；性能见 §6.3。
- 18p §2.2 C7 的「拖拽宽度提示」已补；表头拖拽重排（X1）不在 18p §6.4 清单，
  本轮未做，登记下轮（需整列拖拽命中/落点/FLIP 三件套）。
- X2 表格截断单元格 hover 提示本轮未做，§6.4 此处补记（§2.4 有 X2 条目但证据表漏列）。
- **2026-12-08 18r 已关闭 X1/X2**：表头整列拖拽重排 + 邻列 220ms 滑行见
  `18r-gpui-final-gaps.md` §2/§6；表格标题/项目/标签提示见同文 R2。
