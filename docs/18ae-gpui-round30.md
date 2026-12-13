# 18ae GPUI 第 30 轮（2026-12-14）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与发版
> 流程看齐 Tauri、先出分阶段计划、每个大步骤提交主分支、交付可运行可投产版本」。
>
> 上游口径：`gpui-kit` 最新发布为 0.13.0（2026-12-07），但**基准项目 Argus 仍锁
> `=0.12.0`**（`src-gpui/Cargo.toml:21`）且 vendor `gpui-pre 0.3.15` 为 Argus 同版补丁集。
> 1:1 基准优先，本轮维持 0.12.0 / 0.3.15 / Rust 1.100；升级 0.13.0 按 docs/20 §3
> 单独批次（U1–U10 全流程），不与功能混批。
>
> 与前序关系：18ad 已收口第 29 轮的置顶钮/分段控件/原语几何；本轮从 18ad §2.2/§2.3
> 的登记项中挑出仍可闭环的项，先复核「已实现但未登记关闭」的两项，再按批次落地真实缺口。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 106 |
| D-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O4 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `parity-report` 退出码 0 |
| D-O5 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；主路径截图目检 |
| D-O6 | 文档/Git 收口 | 18ae/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-14，HEAD `d104e662`）

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `pure_logic` | **106 passed / 0 failed** |
| `geometry` | OK：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | `GPUI_PARITY_OK`（130 项；Tauri 独有 31 白名单 31；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |

## 2. 审计与处置

### 2.1 已实现、登记未关闭（只补文档，不改代码）

| # | 登记项 | 复核证据 |
| --- | --- | --- |
| R30-1 | T29-6 统计热力图格子悬停提示 | `views/stats.rs:864-875` 每格 `tooltip::trigger`，文案「YYYY-MM-DD · 完成 N 项」；无需新增。 |
| R30-2 | T29-11 首次关闭到托盘一次性提示 | `main.rs:113-117` 读 `tray_hint_shown` 落盘并 `reminder::notify_tray_hint()`（系统通知），字段与文案均在。 |
| R30-3 | T29-7 详情描述悬浮预览 | **不适用**：本壳详情描述全量内联渲染（`views/detail.rs:3534`），无 Tauri `max-h` 截断前提；为对齐而新增折叠反而降低可读性，按「不做超需求」登记为不采纳。 |

### 2.2 本轮落地项

| # | 档 | 差距（Tauri/Argus 取证 → 本壳） | 批次 |
| --- | --- | --- | --- |
| G30-1 | P2 | 日历滚轮逐事件翻档（`calendar_view.rs:442/694/1597` 阈值 0.5px），触控板一次滑动手势连翻数月；Tauri `wheel-nav.ts` 为 24px 累积 + 150ms 前后沿节流 + 换向清零 + 行模式 ×16 折算 | S1 |
| G30-2 | P2 | 项目编辑回顾节奏缺「每天」档（Tauri `project-review.ts:11` 五档：每天/每周/每两周/每月/关闭；本壳 `app.rs:559` 只有四档） | S2 |
| G30-3 | P3 | 保存 `http://` 同步地址无明文警告（Tauri `sync-section.tsx:240-250` 保存成功后 toast.warning 10s） | S3 |
| G30-4 | P3 | 状态栏固定 31px，字号档放大后 12px 文字被裁（Argus `layout.rs:1701-1708` 用 `17 + text_growth(12,1.4)` + 6/8 内边距） | S4 |
| G30-5 | P3 | 节假日设置只显示年计数，无逐日清单（Tauri `calendar-section.tsx:313-409` 按年 details：MM-DD + 休/班徽标 + 名称，首年展开） | S5 |
| G30-6 | P3 | 节假日范围补写无进度/取消区（Tauri `use-holiday-progress.ts` starting/year/done/error 四阶段文案 + 百分比；本壳只有开始/结束两态文案） | S6 |

### 2.3 继续登记（本轮不做，理由）

| # | 登记项 | 理由 |
| --- | --- | --- |
| A29-7 | 表格行 Tab 停靠 | 需先做表级 roving focus，单独批次。 |
| A29-8/A29-15 | 弹层离场姿态接续 / 遮罩 167ms 双向 | 同属 presence 起点姿态字段，改动面覆盖确认/选择/菜单三类弹层；单批做避免回归。 |
| A29-9/10 | 菜单失焦/滚动跟随 | 需给菜单宿主加窗口事件与滚动观察，P3。 |
| A29-11 | 选择浮层焦点归属 | 现实现为键盘可用性服务，改动需重做键盘路径。 |
| A29-17 | 侧栏滚动条让位 | 需先给侧栏接 ScrollHandle + 自绘拇指，再量 max_offset 让位；单独批次。 |
| A29-20 | 全控件 3px 焦点光晕 | 整体焦点视觉决策，P3。 |
| T29-1 | 云端孤儿附件多选删除 | 数据破坏面大，需多选清单 + 二次确认。 |
| T29-2 | 主密码迁移后一键重启 | 需 detached relaunch 与单实例互斥量交接。 |
| T29-3/4/5 | DEV 播种确认 / 托盘快加聚焦 / 日历滚轮（已由 G30-1 覆盖语义） | 前三项仅 debug 或跨页焦点；滚轮语义并入 S1。 |
| T29-9~12 | 回顾每天档→S2；http 警告→S3；托盘提示已实现；退出同步遮罩 | 见 2.1/2.2。 |

## 3. 阶段计划

| 阶段 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 | 基线复验 + 双向审计 + 本文档 | §1/§2 入库，独立 commit | 0.5h |
| S1 | `ui/wheel.rs` 纯累积器 + 月/周/年三处接线 | 纯函数用例 ≥5（阈值/换向/节流/余量/行折算）；check 0 | 1.5h |
| S2 | 项目回顾「每天」档 | 五档横排不溢出（420 卡宽实测）；check 0 | 0.3h |
| S3 | 同步明文 HTTP 警告 | 保存成功且 endpoint 为 http:// 时出危险色提示行；https 或断开始终清除 | 0.5h |
| S4 | 状态栏高度随字号档 | `status_height()` 默认仍 31（geometry 不漂移），缩放档按 Argus 公式增长 | 0.5h |
| S5 | 节假日逐日清单 | 按年展开、首年默认展开、休/班徽标与名称；`list_holidays` 现有 API | 1.5h |
| S6 | 节假日范围进度/取消 | 四阶段文案与百分比纯函数 + 广播订阅 + 进度行/取消钮；结束后刷新清单 | 1.5h |
| S7 | 终验 | D-O1–D-O5 全绿 + 20k 性能探针不回归 + 截图目检 | 2h |
| S8 | 收口 | 18ae/CHANGELOG/AGENTS/账本；每批独立 commit | 0.7h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | 待填 | 基线 + 计划 | check 0 / pure_logic 106 / geometry 0 / parity 9/9 |
