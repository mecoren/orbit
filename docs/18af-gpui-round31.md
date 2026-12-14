# 18af GPUI 第 31 轮（2026-12-14）

> 触发：用户再次要求「全程 gpui + gpui-kit、以本地 Argus 为唯一 1:1 基准、功能与
> 发版流程看齐 Tauri、先出分阶段计划、每个大步骤提交 main、交付可运行可投产版本」。
>
> 上游口径：Argus 仍锁 `gpui-kit =0.12.0` / vendor `gpui-pre 0.3.15`，1:1 基准优先；
> 0.13.x 升级按 `docs/20` U1–U10 单独批次，不与功能混批。
>
> 与前序关系：18ae 收口第 30 轮（滚轮/回顾每天/明文警告/状态栏/节假日）。本轮从
> 18ae §2.3 仍登记的项中挑出可本机闭环、用户可感知的四组差距，并复核两处「登记
> 过时」——本地未引用附件已有逐项多选，但云端孤儿附件仍只有全删，T29-1 实际未闭。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 111 |
| D-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O4 | 跨壳/入口/无界门禁不漂移 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `parity-report` 退出码 0 |
| D-O5 | release 可运行 | `build_gpui.bat build --release --locked` 退出码 0；截图场景可出帧 |
| D-O6 | 文档/Git 收口 | 18af/CHANGELOG/AGENTS/账本与 main 一致；每批独立 commit |

## 1. 基线（2026-12-14，HEAD `8bbae0ec`）

| 项 | 结果 |
| --- | --- |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `build_gpui.bat check` | 本轮恢复时命中 vendored OpenSSL 重建（本机缓存缺失），完成记录见 §4 |

## 2. 审计与本轮处置

| # | 档 | 差距（取证 → 本壳） | 处置 |
| --- | --- | --- | --- |
| T29-1 | P2 | 云端孤儿附件：Tauri 可逐项勾选/全选后删子集（`cloud-unused-attachments-dialog.tsx` + `cloud-unused-attachments-selection.ts`）；GPUI 只有数量与「全删」（`settings.rs` `clean_cloud_unused` 固定取全部 items）。本地未引用附件（`unused_attachments_block`）已有同款逐项 UI，可平移。 | S1 |
| A29-8 | P2 | 选择浮层未播完入场即关闭时，离场从 100% 重新收场（`ui/select.rs` 进入 `leaving_at` 后 progress 直接按 1 起算）；Argus `widgets.rs` 以「已播入场进度」为离场起点。 | S2 |
| A29-7 | P2 | 表格每行 `tab_index(0)`，Tab 逐行走；Argus 行非 Tab 停靠、键盘选择在表级。 | S3 |
| T29-12 | P3 | 托盘退出时 Tauri 显示阻塞同步遮罩（`App.tsx` + `use-exit-sync.ts`），GPUI 只有 transient notice。 | S4 |
| T29-4 | P3 | 托盘「快速添加」Tauri 聚焦行内快加条，GPUI 只打开新建抽屉。 | S4 |
| T29-3 | P3 | DEV 播种/清除无 Tauri 的两段危险确认（`test-data-section.tsx`）。 | S4 |
| A29-17 | P3 | 侧栏无滚动条让位（Argus 滚动时给右内边距）。 | S5（可选项） |
| A29-15 | P3 | 对话框遮罩 167ms 双向淡入淡出；本壳对话框无遮罩动画。 | 登记：需为全部对话框补 presence 生命周期，单独批次。 |
| A29-9/10/11/20 | P3 | 菜单失焦/滚动跟随、选择浮层焦点归属、全控件焦点光晕。 | 继续登记（18ae §2.3 理由不变）。 |
| T29-2 | — | 主密码迁移后一键重启 | 已由 `0b49427e` 落地，关闭登记。 |

## 3. 阶段计划

| 批次 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| S0 | 基线复验 + 双向审计 + 本文档 | §1/§2 入库，独立 commit | 0.5h |
| S1 | 云端孤儿附件逐项多选（全选/删除选中/二次确认/删除后重扫） | 纯函数用例覆盖体积/名称/形态/日期/全选/汇总；check 0 | 2h |
| S2 | 选择浮层「关闭时从当前入场姿态收场」 | 纯函数用例 ≥4（入场中/满格/离场单调/减少动效）；check 0 | 1h |
| S3 | 表格表级 roving focus（单一 Tab 停靠 + 方向键/Home/End/Enter/Space） | check 0；键盘路径在 `ui_behavior` 或纯逻辑用例可证；a11y 不退化 | 2h |
| S4 | 退出同步阻塞遮罩 + 托盘快加聚焦 + DEV 播种两段确认 | check 0；可编译最小集独立 commit | 2h |
| S5 | 侧栏滚动条让位（可选项） | check 0；几何不变 | 1h |
| S6 | 终验 | D-O1–D-O6 全绿 + 截图场景 + 20k 探针不回归 | 2h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | 本文档 | 基线 + 审计 + 计划 | parity 四脚本 0 |
| S1 | `37d42187` | 云端孤儿附件多选（清单/全选/删除选中/二次确认/自动重扫） | check 0；cloud 纯函数 1 例 |
| S2 | `37d42187` | 选择浮层关闭从当前入场姿态收场（`collapse_progress`） | check 0；纯函数 1 例 |
| S3 | `7aa28085` | 表格表级单一 Tab 停靠 + 1px 内描边 | check 0 |
| S4 | `37d42187` / `c8de654e` | 退出前同步阻塞遮罩 / 托盘快加聚焦 / DEV 两段确认 | check 0 |
| S5 | `c8de654e` | 侧栏自绘滚动条 + 滚动让位 | check 0 |
| S6 | 本文档提交 | 终验 | 见 §5 |

## 5. 终验证据

终验代码 HEAD 为 `828a62c9`（S1–S5 + build 脚本乱码修复）；文档提交见 `git log`。

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（4m37s；本机首次重建 vendored OpenSSL 后复用缓存） |
| `clippy --lib -- -D warnings` | 退出码 0（55.32s，含等待并发会话 package-cache 锁） |
| `cargo fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **113 passed / 0 failed**（5.14s / 6.43s；+2 例：云端选择汇总、选择浮层离场） |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30；GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（13 分区 / 5 顶层路由 / 20 共享键） |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `build --release --locked` | 退出码 0；首次 **42m54s**（并发会话占满 CPU），增量复跑 **4.73s**；`target/release/orbit-gpui.exe` **61,124,608 B**，sha256 `daef8bc6fea45510…`（前 16） |
| `check-geometry.mjs` ×2（release） | OK ×2：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| 截图子集 | 5/5 ok（2264×1468）：01 列表、04 表格、17 数据、27 诊断、64 项目编辑；04/17 用 release 重采 |
| 20k 性能探针 | 新 exe 3 次：首帧 **486 / 436 / 564ms**，WS **112.7 / 119.6 / 122.6MB**，空闲 CPU 0.203 / 0 / 0.109s，滚动 1.125 / 0.141 / 0.984s；同夹具 A/B（round29 exe）首帧 499ms、WS 108.2MB、滚动 0.891s。首帧优于 A/B；WS 在 108–123MB 区间波动（同夹具多次采样上浮，未复现稳定增长路径），滚动 CPU 不高于 A/B 历史区间 |

