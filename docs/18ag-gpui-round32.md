# 18ag GPUI 第 32 轮（2026-12-15）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与
> 发版流程看齐 Tauri、先出分阶段计划、每个大步骤提交主分支、交付可运行可投产版本」。
>
> 上游口径：Argus 仍锁 `gpui-kit =0.12.0` / vendor `gpui-pre 0.3.15` / Rust 1.100；
> 0.13.x 升级按 `docs/20` U1–U10 单独批次，不与功能混批。
>
> 与前序关系：18af 收口第 31 轮，§2 仍登记 A29-15 / A29-9/10/11/20。本轮先逐项
> 复核登记时效，再完成两路全量复审（Argus 组件面 / Tauri 功能面），新增 X32/Y32
> 共 16 项；全部在本机闭环，按「一个功能一个 commit」落地。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 113 |
| D-O3 | 无头交互不退化 | `build_gpui.bat test --features ui-test --test ui_behavior` 全绿 |
| D-O4 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O5 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `parity-report` 退出码 0 |
| D-O6 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；截图场景可出帧 |
| D-O7 | 文档/Git 收口 | 18ag/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-15，HEAD `b3d215d3`）

| 项 | 结果 |
| --- | --- |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `build_gpui.bat check` | 退出码 0（6.14s，全量缓存命中） |

## 2. 审计与本轮处置

### 2.1 复核：登记过时 / 非差距（只补文档）

| # | 登记项 | 复核证据 |
| --- | --- | --- |
| R32-1 | A29-9 菜单未在窗口失焦/改尺寸时关闭 | **已实现**：`ui/menu.rs` 在 `MenuHost::new` 里 `observe_window_activation`（失活即关）与 `observe_window_bounds`（有菜单即关），与 Argus `menus.rs:808-827` 同语义；`f46c0c64`（2026-12-11）已落地，前两轮登记未及时关闭。 |
| R32-2 | A-P2-10 Toggle 未吞事件冒泡 | **不构成差距**：Argus 所用 `gpui-base 0.12` 的 `Switch`/`Checkbox` 的 `on_click` 同样不 `stop_propagation`（`switch.rs:391-396`、`checkbox.rs:397-403`）；本仓现无「可点击父行 + Toggle」调用点。开/关文案在产品中文单语下与 Argus 本地化结果一致。 |
| R32-3 | A-P2-13 不定量进度条 / A-P2-14 表格列对话框 / A-P2-15 Select 变体 | **不新增死原语**：本仓无消费方；表格列对话框 Tauri 亦无（信息架构取 Tauri）。 |

### 2.2 A29 原登记项（本轮关闭）

| # | 档 | 差距（Argus 取证 → 本壳） | 处置 |
| --- | --- | --- | --- |
| A29-15 | P3 | 对话框遮罩：Argus 为共享 `ScrimState`——167ms 线性双向、关闭时从当前不透明度反向续播、面板移除后淡出尾巴仍画完；Mica + 合成层窗口走 `paint_fading_overlay`。本壳四个根级对话框各自挂 100ms 线性退场，入场未播完即关闭会从满不透明重启。 | ✅ S1：共享 `ui/scrim.rs` + 根级单一遮罩层 |
| A29-10 | P3 | 子菜单不跟随父菜单滚动：Argus 每帧用 `layout.tops[owner] + parent_scroll` 重算落位并钳视口；本壳只在打开瞬间定位。 | ✅ S2：`submenu_placement` + 滚动时重落位 |
| A29-11 | P3 | 选择浮层焦点归属：Argus 触发钮持焦、键位在触发钮处理；本壳把焦点移到宿主，触发钮焦点环丢失。 | ✅ S3：焦点留在触发钮，键转宿主 `handle_key` |
| A29-20 | P3 | 焦点视觉：Argus 控件走 `gpui-base` 的 `focus_visible(opacity 0.7)`，手绘字段才是 2px 强调环；本壳给所有控件画 3px 外扩光晕。 | ✅ S4：改 0.7 整体降透明 |

### 2.3 Argus 组件面复审新增（X32，全部关闭）

| # | 档 | 差距 | 处置 |
| --- | --- | --- | --- |
| X32-1 | P2 | 搜索框按「品牌块与动作钮之间剩余空间」居中，1280 宽比窗口中心左偏约 76px；Argus 按视口居中再钳制。 | ✅ S5：视口居中 + 品牌/动作 bounds 钳制 |
| X32-2 | P2 | 标题栏仅品牌块与页签空白可拖动；Argus 整条标题行除控件外均为 Drag 区。 | ✅ S5：中部空白独立 Drag 区 |
| X32-3 | P3 | 折叠栏入口 32×32 icon_button（accent_soft/accent），快捷视图无 tooltip；Argus 为 40×36、选中 hover_strong + ink、每项带 page tooltip。 | ✅ S7：`rail_item` 原语 + 视图 tooltip |
| X32-4 | P3 | 评论/项目编辑/帮助弹层标题 13–14px semibold；Argus 通用对话框标题 20px display/500。 | ✅ S6：三处统一 `.dialog-title` 口径 |
| X32-5 | P3 | 快捷键帮助宽 560；Argus 780（edge 24）。 | ✅ S6：780 |
| X32-6 | P3 | 表格选中行直角满宽；Argus 行 rounded(4) 后铺选中底。 | ✅ S6：行/上下文描边同圆角 |
| X32-7 | P3 | 版本徽标只有左键进更新日志；Argus 悬停显示完整版本、右键复制版本号。 | ✅ S7：tooltip + 右键复制 |
| X32-8 | P3 | 侧栏拖宽热区 5px 且整条染强调色；Argus 8px 热区 + 2×32 握把（hover/focus 才显示）。 | ✅ S7：8px 热区 + 握把 |

### 2.4 Tauri 功能面复审新增（Y32，全部关闭）

| # | 档 | 差距 | 处置 |
| --- | --- | --- | --- |
| Y32-1 | P2 | 列表/表格/看板/日历行内提醒只画灰铃铛，缺 HH:mm 与「已到期」红态。 | ✅ `display_reminder` + 四个面统一 Bell/BellRing + 时刻 |
| Y32-2 | P2 | 快捷日期档把日期级入口写成 18:00；Tauri 日期级落本地零点、时间级用 22:00/09:00 分档。 | ✅ `quick_date_options` / `quick_datetime_options` 分语义 |
| Y32-3 | P3 | 状态筛选勾选「已完成」时「隐藏已完成」仍可用，勾选后列表清空。 | ✅ 同条件下置灰 |
| Y32-4 | P3 | 详情内联删除确认只有两钮，缺删除对象/连带范围说明。 | ✅ 子任务 N 条/关联双向/评论预览 |
| Y32-5 | P3 | 备份恢复预览只列前 5 条标题。 | ✅ 前 10 条逐行（项目/状态/优先级/截止） |
| Y32-6 | P3 | 详情提醒行缺重复规则徽标。 | ✅ accent_soft 重复徽标 |
| Y32-7 | P3 | 「拖拽顺序」档仍显示无效果的排序方向开关。 | ✅ 该档整行隐藏 |
| Y32-8 | P3 | 新建项目默认色固定蓝。 | ✅ 按现有数量在 10 色预设轮换 |

### 2.5 继续登记（不适用宿主边界，沿用 18ac §2.3）

CI artifact / 签名 Release / macOS·Linux 宿主 / 读屏实机 / 死代码仅登记等不可本机
闭环项继续有效，本轮不重复主张。

## 3. 阶段计划

| 批次 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 | 基线复验 + 双向审计 + 本文档 | §1/§2 入库，独立 commit | 0.5h |
| S1 | 共享遮罩 `ScrimState`（167ms 双向/反向/合成层）+ 四对话框接线 | 纯函数用例 ≥4；check 0 | 2h |
| S2 | 子菜单跟随父菜单滚动 | 纯函数用例 ≥2；check 0 | 1h |
| S3 | 选择浮层焦点留在触发钮 | ui_behavior 键盘路径；check 0 | 1h |
| S4 | 焦点视觉对齐 `gpui-base`（0.7 透明度） | check 0 | 0.5h |
| S5 | 搜索按视口居中 + 中部 Drag 区 | 几何不变；check 0 | 1.5h |
| S6 | 对话框标题/帮助宽度/表格选中圆角 | check 0 | 0.5h |
| S7 | 折叠栏 / 版本徽标 / 侧栏握把 | check 0 | 1h |
| S8 | Y32-1/2 P2 功能对齐 | 纯函数用例覆盖；check 0 | 3h |
| S9 | Y32-3~8 长尾 | check 0；每个独立 commit | 3h |
| S10 | 终验 | D-O1–D-O7 全绿 + 截图 + 20k 探针 | 2h |
| S11 | 收口 | 18ag/CHANGELOG/AGENTS/README/账本 | 0.7h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | `6d0cf9a3` | 基线 + 计划 | parity 四脚本 0 / check 0 |
| S1 | `528a3ac8` | 共享遮罩 167ms + 合成层 | check 0；pure_logic +4（117） |
| S2 | `19c7be5e` | 子菜单滚动跟随 | check 0；pure_logic +2（119） |
| S3 | `a3dec268` | 选择浮层焦点留在触发钮 | check 0；ui_behavior +1（5） |
| S4 | `edd713cc` | 控件焦点视觉 0.7 | check 0 |
| S5 | `23320a9a` | 标题栏搜索居中 + 中部 Drag | check 0 |
| S6 | `910d3392` | 对话框标题/帮助 780/表格行圆角 | check 0 |
| S7 | `01b454f9` | 折叠栏 rail_item / 版本徽标 / 侧栏握把 | check 0 |
| 格式 | `358ee74e` | 本轮改动文件 rustfmt | `cargo fmt --check` 0 |
| Y32-1 | `93fa25a7` | 行内提醒时刻 + 已到期红态 | check 0；pure_logic +1（120） |
| Y32-2 | `a6525388` | 快捷日期日期级/时间级语义 | check 0；pure_logic +1（121） |
| Y32-3/7 | `35bf8264` | 排序方向档隐藏 + 隐藏已完成禁用 | check 0 |
| Y32-8 | `76f3f7c4` | 新建项目默认色轮换 | check 0；pure_logic +1（122） |
| Y32-4/6 | `5907ba23` | 删除确认连带说明 + 提醒重复徽标 | check 0 |
| Y32-5 | `cd3862f5` | 备份预览前 10 条字段 | check 0 |
| 收口 | `ab331af4` | SelectHost derive Default（clippy 拦停修复） | clippy 0 |
| 收口 | `75f78c0a` | 开始日期显示改日期级 MM-DD | check/clippy/fmt 0 |

## 5. 终验证据

终验代码 HEAD 为 `75f78c0a`（全部功能提交 + clippy/显示收尾；本文档提交另计）。

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `clippy --lib -- -D warnings` | 退出码 0（34.82s 全量 / 5.16s 收尾复核，含 SelectHost derive Default 修复） |
| `cargo fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **122 passed / 0 failed**（2.10s / 2.22s；本轮 +9 例：遮罩×4、子菜单×2、提醒选择、快捷日期、默认色） |
| `ui_behavior --features ui-test` | **5 passed / 0 failed**（新增选择浮层键路径 1 例） |
| `geometry` ×2 | OK ×2：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34（与基线逐项一致） |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| 跨壳桥/依赖门禁 | `bridge-parity` 桌面 188 / 移动 200 通过；`mobile-bridge-audit` / `oss-parity` 通过 |
| release | `build --release --locked` 退出码 0（最终源码 7m19s）；`target/release/orbit-gpui.exe` **61,311,488 B**，sha256 前 16 `52804b0f1ba2aa6c` |
| 截图 | 7/7 ok（2264×1468）：01 列表、04 表格、13 新建抽屉（终版重采，开始日期显示 `12-15`）、14 详情、19 节假日设置、27 诊断、64 项目编辑；输出 `docs/screenshots/gpui/2026-12-15-round32` |
| 20k 性能（`gpui20k`，终版 3 runs） | 首帧 **344 / 349 / 474ms**；WS 120.3 / 120.4 / 120.3MB；ws_late 119.4 / 115.6 / 119.5MB；空闲 CPU 0 / 0.031 / 0.016s；滚动 CPU 2.453 / 2.391 / 2.375s（同夹具同机 A/B round29 旧 exe 为 **2.375 / 2.047s**，滚动档为环境波动；round31 记录 0.14–1.1s 为低负载时段）。首帧优于 round31 的 486/436/564ms，驻留内存与 round31 的 112.7–122.6MB 同区间 |

