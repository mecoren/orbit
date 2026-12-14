# 18ah GPUI 第 33 轮（2026-12-15）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与
> 发版流程看齐 Tauri、先出分阶段计划、每个大步骤提交主分支、交付可运行可投产版本」。
>
> 上游口径：Argus 仍锁 `gpui-kit =0.12.0` / vendor `gpui-pre 0.3.15` / Rust 1.100；
> 0.13.x 升级按 `docs/20` U1–U10 单独批次，不与功能混批。
>
> 与前序关系：18ag 收口第 32 轮。本轮先复验基线，再跑两路只读全量复审（Argus 组件面 /
> Tauri 功能面）——18ad/18ae/18ag 登记的 A29 与 T29 项已全部关闭或复核为过时。本轮新增
> A33/T33 共 3 项可本机闭环差距，另复核关闭 3 条过时登记。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 122 |
| D-O3 | 无头交互不退化 | `build_gpui.bat test --features ui-test --test ui_behavior` 全绿 |
| D-O4 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O5 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `parity-report` 退出码 0 |
| D-O6 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；截图场景可出帧 |
| D-O7 | 文档/Git 收口 | 18ah/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-15，HEAD `b2d846d3`）

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `pure_logic` ×2 | **122 passed / 0 failed**（两遍） |
| `ui_behavior --features ui-test` | **5 passed / 0 failed** |
| `clippy --lib -- -D warnings` | 退出码 0 |
| `cargo fmt --check` | 退出码 0 |
| `geometry` ×2 | OK ×2：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |

## 2. 审计与本轮处置

两路只读审计（Argus `src-gpui` 组件/布局/动效；Tauri `todo/desktop` 全视图 +
`todo/shared` + settings 12 分区 + 标题栏/托盘/命令面板/全局搜索）逐条给出 file:line
证据后，本轮确认以下差距与过时登记。

### 2.1 本轮落地

| # | 档 | 差距（取证 → 本壳） | 处置 |
| --- | --- | --- | --- |
| A33-1 | P2 | 四个根级对话框（确认/评论/项目编辑/快捷键帮助）的入退场各自用 `with_animation` 的 delta 从 0 起算：入场 250ms 窗内点遮罩/Esc 关闭时，卡片会先跳回 100% 再从满不透明收场。Argus `dialogs/presence.rs:44-55` 以「入场已播时长 − 离场已播时长」求当前姿态，从当前姿态继续收。 | S1：新增 `ui/presence.rs`（`pose`/`Presence` 时钟，Argus 常量与曲线 1:1）+ `dialog_card` 统一承载四层；退场卸载定时取 `EXIT_FADE_MS`；退场窗内重开时旧定时器按 presence 离场标记判定，不误关新弹层。 |
| T33-1 | P2 | 锁定态无法清除本机记住的同步密码缓存：Tauri 只要有同步密码就渲染「忘记此设备的同步密码缓存」（`sync-section.tsx:706-730`），确认后只清钥匙串缓存（`sync_crypto_cmd.rs:299-302`）、当前会话仍保持解锁（成功提示 `:580`）；GPUI 唯一入口「忘记会话」在 `.when(unlocked)` 分支内，且语义是「锁定 + 清内存密钥 + 删缓存」，锁定态用户无路可清。 | S2：改为「忘记密码缓存」——`has_password` 即显示（锁定/解锁均可），行内二次确认（取消/确认清除），动作只 `keystore::clear_cached_sync_password()`，不锁定、不动内存 Data Key；消息按解锁态区分文案。旧 `forget_sync_session` 删除（其能力 = 锁定 + 本动作，无信息丢失）。 |
| A33-3 | P3 | 页签动作组控件间距 2px、分隔线左右 6px，整排偏挤；Argus `layout.rs:1084` 为 `gap_2`=8、`:1089` 分隔线 `mx_1`=4。 | S3：动作组 gap 改 8，页签栏分隔线 `mx(4)`（标题栏分隔线不动）。 |

### 2.2 复核关闭（登记过时，不新增改动）

| # | 审计候选 | 复核证据 |
| --- | --- | --- |
| R33-1 | 任务列表逐行 `tab_index(0)`、缺方向键遍历（称上一轮只改了表格） | **非差距**：Tauri 列表行本身也是 `tabIndex={0}`（`task-list-view.tsx:1074`），方向键是行级冒泡到列表层；本壳 `app/navigation.rs:145-170` 已实现 j/k/↑↓/PageUp/PageDown/Home/End 光标导航与滚动跟随（`scroll_cursor_into_view`），表格另有独立 `scroll_table_cursor`。行级 tab 与 j/k 冒泡路径和 Tauri 同构。 |
| R33-2 | 新建抽屉/详情焦点在输入框时 Esc 可能被 Input 消费 | **非差距**：gpui-base 0.12 `input/base/state.rs:2646-2690` 的 Escape action 只在多光标/悬浮弹层/内联补全等内层表面存在时消费，普通输入框走 `cx.propagate()`；本仓无 `clean_on_escape` 调用，根级兜底（`app.rs:4723` 起）能收到 Esc。`create.rs` 旧注释的「可能不触发」为防御性假设，不改行为。 |
| R33-3 | 设置页每项应为 Argus 式 r6 独立卡（本壳为 r8 分组卡） | **有意差异**：按 `docs/18o §2.3`「布局取 Tauri、组件取 Argus」，设置页分区/分组取 Tauri 分组卡；行内规格（68 高、20px ink 图标、13px 标题、12px 说明）已按 Argus `pages/settings/cards.rs:189-255` 对齐。改逐项独立卡会偏离 Tauri 信息架构并造成全页重排，登记不采纳。 |

### 2.3 继续登记（宿主边界，沿用 18ab §8/§12.3）

签名 Release 跨版本升级（无私钥/无已发布 `latest-gpui.json`）、macOS/Linux 安装/
IME/读屏/托盘真机、CI `gpui-shell-unix` artifact 复核——本机不可闭环，不宣称完成。

## 3. 阶段计划

| 批次 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 | 基线复验 + 两路审计 + 本文档 | §1/§2 入库，独立 commit | 0.5h |
| S1 | 对话框共享 presence（四层接线） | 纯函数用例 ≥4；check 0 | 1.5h |
| S2 | 锁定态清除同步密码缓存 | check/clippy 0；入口文案与确认语义对齐 Tauri | 1h |
| S3 | 页签动作组间距对齐 Argus | check 0；截图目检 | 0.5h |
| S4 | 终验 | D-O1–D-O6 全绿 + 截图 + 20k 探针 | 2h |
| S5 | 收口 | 18ah/CHANGELOG/AGENTS/账本 | 0.7h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | `b2795952` | 基线 + 计划 | 见 §1 |
| S1 | `4146fb1f` | `ui/presence.rs` + 四层接线 | check 0；pure_logic **126**（+4）；clippy 0 |
| S2 | `ccd47830` | 同步密码缓存清除 | check 0（随 S1 校验编译覆盖） |
| S3 | `501c7fcb` | 页签间距 | check 0 |

## 5. 终验证据

终验代码 HEAD 为 `501c7fcb`（三个功能提交；本文档提交另计）。

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `clippy --lib -- -D warnings` | 退出码 0 |
| `cargo fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **126 passed / 0 failed** |
| `ui_behavior --features ui-test` | **5 passed / 0 failed** |
| `geometry` ×2（新 exe） | OK ×2：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK（13 / 5 / 20）` |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| release | `build --release --locked` 退出码 0（9m41s）；`target/release/orbit-gpui.exe` **61,315,584 B**，sha256 前 16 `a0460ac42671b0f3` |
| 截图 | 8/8 ok（2264×1468）：01 列表、04 表格、13 新建抽屉、14 详情、21 同步设置、34 页签菜单、48 确认弹层、64 项目编辑 |
| 20k 性能（`gpui20k`，3 runs） | 首帧 **339 / 816 / 521ms**；WS 119.6 / 120.2 / 120.3MB；private 115 / 115.8 / 115.6MB；空闲 CPU 0.031 / 0.609 / 0.016s per 5s；滚动 CPU 1.5 / 0.734 / 0.922s。run2/3 与并行会话 cargo 构建（04:04 起）重叠，首帧按低负载 run1 的 **339ms** 看与 round32 的 344/349/474ms 同档、内存同区间 |
