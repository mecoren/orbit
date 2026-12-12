# 18ac GPUI 对标检查报告与第 28 轮收口

> 触发：2026-12-13 用户再次要求「全程 gpui + gpui-kit、以本地 Argus
> （`D:\DevTools\project\Argus`）为唯一 1:1 基准、功能与发版流程全面看齐 Tauri 产品、
> 先出分阶段计划、每个大步骤提交主分支、交付可直接运行可投产版本」。
>
> 与前序关系：18a–18ab 已逐批关闭信息架构、功能面、共享原语、性能与生产化；
> 18ab §12.3 登记的不可本机闭环项（CI artifact / 签名 Release / macOS·Linux 宿主 /
> 死代码仅登记）继续有效，本文件不重复主张。本轮新增「对齐度校验机制」：
> 把可自动核对的功能面与流程面固化成脚本，定期输出本报告同构的对标结果。
>
> 口径不变：**信息架构与功能面取本仓 Tauri 桌面版；共享组件几何、材质、动效、
> 交互语义与性能架构取 Argus 源码逻辑值**；上游版本与 Argus 同版锁定
> （gpui-kit `=0.12.0` / vendor gpui-pre `0.3.15` / Rust 1.100），不单独升级。
> 说明：crates.io 已有 gpui-kit 0.13.0 与 gpui-pre 0.3.16（2026-12-07 发布），
> 但 Argus 2026-12-11 最新提交仍锁 0.12.0 / 0.3.15，1:1 基准优先，升级需等
> Argus 先行并重新核对其补丁集，见 `docs/20_gpui上游维护与升级策略.md`。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| C-O1 | 编译/静态检查全绿 | `build_gpui.bat check`、`clippy --lib -- -D warnings`、`fmt --check` 退出码 0 |
| C-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` 两次，≥ 97（18ab 终版基线） |
| C-O3 | 几何基线不漂移 | `node scripts/check-geometry.mjs` 两次退出码 0，数值与 18x–18ab 一致 |
| C-O4 | 双壳能力无未登记漂移 | `node perf-metrics/gpui-parity.mjs` 退出码 0 |
| C-O5 | 对齐度报告可自动生成 | 新增对标检查脚本退出码 0，覆盖版本/CI/发布/安装器/更新链 |
| C-O6 | release 可运行 | `build_gpui.bat build --release` 0；exe 出窗、主路径可操作 |
| C-O7 | 视觉无回归 | `scripts/capture-screens.ps1` 63 场景全过 |
| C-O8 | 性能不劣化 | 20k 首帧中位 ≤350ms、WS ≤110MB；50k 首帧 ≤400ms（18z/18aa 口径） |
| C-O9 | 交付链可复建 | NSIS 安装包构建成功 |
| C-O10 | 文档/Git 收口 | 18ac/CHANGELOG/账本/README 与 main 一致；`git log origin/main..HEAD` 仅本轮提交 |

## 1. 本轮基线（2026-12-13，HEAD `cb151969`，工作区干净）

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 0（首次全量依赖编译后增量） |
| `cargo fmt --check`（GPUI 目录） | 0 |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 处 / 0 组 |
| `node perf-metrics/gpui-parity.mjs` | 两侧共 125 项；Tauri 独有 34（白名单 34）；GPUI 独有 14（白名单 14）；`GPUI_PARITY_OK` |
| `node scripts/check-geometry.mjs`（release exe 2026-12-12 构建） | OK：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34，退出码 0 |
| `build_gpui.bat test --test pure_logic` | 97 passed / 0 failed（2.47s） |

## 2. 三路只读审计（2026-12-13）

> 审计范围：① Argus `src-gpui` 原语/布局/交互/动效 vs 本壳；② Tauri 命令与 UI 入口
> vs 本壳；③ 发版/CI/安装/更新链 vs Tauri 流程与 `docs/18v`。结论在施工前定档，
> P0/P1 本批闭环，P2 与宿主边界逐项登记。

（审计回传后回填）

## 3. 阶段计划

| 阶段 | 内容 | 交付标准 / 验收 | 预估 |
| --- | --- | --- | --- |
| C0 基线+计划 | 本文件 §1/§3 入库 | 文档核对 | 0.25h |
| C1 审计定档 | 三路审计差距表回填 §2 | 每条 file:line 取证 | 0.5h |
| C2 UI/功能整改 | §2 的 P0/P1 项按模块批次落地 | check/clippy/fmt 0；pure_logic 只增不减 | 2–4h |
| C3 对标检查机制 | 自动化对标脚本 + 报告输出 | 脚本退出码 0；覆盖版本/CI/发布/安装/更新 | 1h |
| C4 终验 | release + 截图 + 几何 ×2 + pure_logic ×2 + 性能 + 安装包 | C-O1–C-O9 全绿 | 1.5h |
| C5 收口 | 18ac/CHANGELOG/READM/账本，独立 commit 推 main | C-O10 | 0.5h |

## 4. 落地记录

（施工中回填）

## 5. 终验证据

（终验后回填）

## 6. 宿主边界（不宣称完成）

沿用 18ab §8/§12.3：CI `gpui-shell-unix` 失败用例需下一次 run 的 artifact；
真实签名 Release 需 updater 私钥与已发布 `latest-gpui.json`；macOS/Linux 安装/IME/
读屏/托盘/前台归属需真机；`views/matrix.rs` 等死代码按项目规则只登记不删除。
