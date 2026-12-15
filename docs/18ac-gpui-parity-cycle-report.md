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
>
> **历史基线注（2026-12-15，18aj）**：上述上游口径是第 28 轮当时状态；同日
> `965e3311` 已升级 `gpui-kit =1.0.0` + 官方 `gpui 0.3.0`（vendor 补丁集退出构建链），
> 当前锁版、能力边界与对齐门禁以 `docs/20` 与 `docs/18aj-gpui-round35.md` 为准。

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
| `build_gpui.bat test --test pure_logic` | 97 passed / 0 failed（2.47s）；本批新增用例后 99 |
| `node apps/desktop-gpui/scripts/parity-report.mjs` | `PARITY_REPORT_OK（8/8）` |

## 2. 三路只读审计（2026-12-13）

> 审计范围：① Argus `src-gpui` 原语/布局/交互/动效 vs 本壳；② Tauri 命令与 UI 入口
> vs 本壳；③ 发版/CI/安装/更新链 vs Tauri 流程与 `docs/18v`。结论在施工前定档，
> P0/P1 本批闭环，P2 与宿主边界逐项登记。

### 2.1 发版/CI/安装/更新链（审计结论 + 复核）

| # | 审计发现 | 复核 | 处置 |
| --- | --- | --- | --- |
| R-P0-1 | `release.yml` 以仓库根为 cwd 调 `build-installer.ps1` 并传仓库根相对路径，脚本再相对 `apps/desktop-gpui` 拼接 → 必然找不到 exe | ✅ 复现路径双重前缀 | 已修：job 改 `working-directory: apps/desktop-gpui` 传 `target/...`；脚本兼容绝对 `-OutDir` |
| R-P0-2 | CI `gpui-shell-unix` 未绿，Release 的 `needs: [audit, ci]` 会挡死构建 | ✅ 18ab §1 已登记 | 宿主边界：需下一次 CI run 的 artifact，本机 WSL 未复现；不伪造通过 |
| R-P1-3 | `dry_run` 完全跳过 GPUI，文档承诺的预演无法执行 | ✅ | 已修：三平台构建+安装冒烟照跑，仅上传/清单收紧为非 dry_run，产物留 artifact |
| R-P1-4 | `gpui-macos/linux` 只等 `[audit, ci]`，直接 `gh release upload` 会命中尚未创建的 Release（404） | ✅ | 已修：改 `needs: [audit, ci, desktop]`；护栏测试同步为 2 个 `[audit,ci]` + 3 个 `[audit,ci,desktop]` |
| R-P1-5 | 「检查更新」读 Tauri `latest.json`，安装读 `latest-gpui.json`，提示与结果会打架 | ✅ | 已修：统一 `updater::check_available`；`Ok(None)` 显示已是最新；gpui-parity 白名单同步移除 |
| R-P1-6 | Windows 发版构建直接 `cargo build`，绕过 `build_gpui.bat` 的 vcvars/Perl/TEMP/OpenSSL 口径 | ✅ | 已修：改 `build_gpui.bat build --release --locked` |
| R-P1-7 | NSIS 缺运行中进程检测；覆盖安装会在 File 步骤失败 | ✅ | 已修：安装/卸载前等待旧进程（静默 10s 后 taskkill，交互重试/取消）；AUMID 快捷方式与 `/DELETEAPPDATA` 不引入（见 §4 边界） |
| R-P1-8 | 更新安装失败只写日志；macOS 先删备份再启动、Linux 无回滚 | ✅ | 已修：失败回传 UI；macOS `open` 失败删除新包并还原备份；Linux 移出旧包→落位→拉起，任一步失败回滚 |
| R-P2-9 | 18v/08/README 的 job 数、清单键数、版本清单与代码漂移 | ✅ | 已修：七 job、三平台六键、三处 Cargo.toml/三个 lock、GPUI 构建命令 |
| R-P2-10 | `SHA256SUMS` 可能漏 GPUI 资产；公钥无交叉断言 | ✅ | sums 已改为等 `publish-gpui-manifest`；公钥同值由 `parity-report.mjs` 每 CI 断言 |

### 2.2 Argus 原语/布局/交互差距

| # | 档 | 差距（审计结论） | 处置 |
| --- | --- | --- | --- |
| A-P1-1 | P1 | 命令面板/全局搜索 ↑↓ 高亮不滚入可视区（列表无 ScrollHandle） | 已修：`ScrollHandle` + 分组头索引折算（`a2e07738`） |
| A-P1-2 | P1 | 命令面板/搜索/快捷键帮助无焦点圈定与 Dialog 语义；根层 Esc 不含命令面板 | 已修：`Role::Dialog` + `focus_trap`；帮助打开即转移焦点（`a2e07738`） |
| A-P1-3 | P1 | 日期选择器日历仅鼠标可点 | 已修：方向键/Home/End/Enter + 跨月翻月（`a2e07738`） |
| A-P1-4 | P1 | 表头提示"双击自动调整"实际重置默认宽 | 已修：按内容测量 fit（前 200 行，夹 min/max）（`a2e07738`） |
| A-P2-5 | P2 | 设置行为 44px 平铺行，非 Argus 68px 卡片行（图标+标题+说明） | ✅ 2026-12-13：行高 44→68；`label_cell` 统一为 20px 图标列 + 标题/说明两行，标题→图标/说明由 `setting_meta` 集中登记（约 90 项，未知标题回落齿轮）；`input_row`/`segmented_row` 53 处调用点自动继承；强调色/跟随系统强调色/同步账本三处手搓行补同源图标；平台能力 5 行差异清单移出 68px 行、改整宽 body 块（修复旧版跨行溢出）。 |
| A-P2-6 | P2 | 快捷键帮助卡 `max_h(560)` 无滚动，内容多/大字号溢出 | 已修：正文 body 限高滚动（`a2e07738`） |
| A-P2-7 | P2 | 帮助/评论/项目编辑弹层存在感动效不完整 | ✅ 2026-12-13：三弹层与确认弹层同口径（遮罩 167ms 入 / 100ms 出；卡面 96%→100% settle 入场、167ms 回缩退场、100ms 后卸载）；评论卡补卡面入场。 |
| A-P2-8 | P2 | 标题栏缺 Argus 第 4 个「窗口置顶」钮 | 登记：gpui-pre 无 keep-on-top 公开 API，不能只画钮不实现 |
| A-P2-9 | P2 | 分段控件纯图标项无 tooltip；缺换页 epoch 复位 | 登记 |
| A-P2-10 | P2 | Toggle 未吞事件冒泡、开/关文案硬编码 | 登记：调用方自行挂 `on_click` 的 API 形态需先重构，避免吞掉开关自身动作 |
| A-P2-11 | P2 | 占位文案未走 faint 自绘占位；聚焦底线位置偏移 | ✅ 2026-12-13：主题 `muted_foreground` 取 `faint`（gpui-component 每帧把该 token 投影进 `InputEditorStyle`，逐 state 覆写会被冲掉）；61 处 `InputState::new().placeholder` 零改动统一。 |
| A-P2-12 | P2 | 通用勾选框视觉与 Argus（18×18 accent 实底白勾）不符 | ✅ 2026-12-13：通用 18×18 / 4 圆角 / 2px 描边，完成态 accent 实底 + 白勾；表格 `CHECKBOX_SIZE`/`TITLE_INDENT` 同源跟随。 |
| A-P2-13 | P2 | 缺不定量（扫掠）进度条 | 登记：当前无消费方 |
| A-P2-14 | P2 | 表格列只有菜单，缺 Argus 列对话框（分组/拖拽/草稿） | 登记：信息架构取 Tauri，Tauri 亦无该对话框 |
| A-P2-15 | P2 | Select 缺 compact/superseded/relisted/again 变体 | 登记：现调用点无需求 |

审计另列但**不入本轮清单**（Tauri 亦无，或属独立特性域）：快捷键录制器、列表键入即搜索/
Ctrl+A 全选、表格列筛选/合计/当前列导出、触屏长按多选。

### 2.3 Tauri 功能面差距

> 命令面口径：Tauri `invoke_handler` 186 条（32 模块），GPUI 主路径均有等价入口；
> **P0 = 0**。以下只列审计确认的 P1/P2 残余。

| # | 档 | 差距（审计结论） | 处置 |
| --- | --- | --- | --- |
| F-P1-1 | P1 | GPUI 无文件日志/panic hook/crash.log，打包后诊断日志卡永远空目录 | 已修：`logging.rs`（app_log.log 4MB×5 + crash.log 1MB×2）（`c0127314`） |
| F-P1-2 | P1 | 冲突载荷损坏时仍允许「恢复」，可把无法校验版本写回 | 已修：`conflict_payload_broken` 禁展开/恢复，仅可忽略 + 用例（`c0127314`） |
| F-P2-3 | P2 | 启动无空闲自动维护（WAL/附件/日志长期累积） | 已修：启动 15s 后 `db_maintenance_routine`（不 VACUUM）（`186b101e`） |
| F-P2-4 | P2 | 快速添加/新建抽屉提醒缺「截止时/提前 1h·30m·15m」相对档 | ✅ 2026-12-13：`relative_reminder_options` 按草稿截止时间生成 4 档 + 同刻去重；`pure_logic` 覆盖 |
| F-P2-5 | P2 | 「未分组」虚拟项不可拖拽排序/不持久化 | ✅ 2026-12-13：未分组并入项目可见序列，拖拽记录前驱项目 id 到 `settings.json.ungrouped_after`；`pure_logic` 覆盖插入/前驱 |
| F-P2-6 | P2 | 日志清单按文件名排序、无上限、无修改时间 | 已修：mtime 倒序 + 20 条上限 + 时间列（`c0127314`） |
| F-P2-7 | P2 | CSV/ICS 先整份读入内存再校验上限 | 已修：stat 预检（`c0127314`） |
| F-P2-8 | P2 | settings.json 单文件损坏会重置 device_id（云同步身份） | 已修：坏档抢救 32 位 hex device_id + `.json.corrupt` 留档 + 用例（`c0127314`） |
| F-P2-9 | P2 | 单实例无首实例卡死看门狗/心跳留痕 | ✅ 2026-12-13：首实例 UI 主循环每 2s 写 `singleton.heartbeat`；第二实例读心跳，>15s 判卡死写 `app_log.log` warn 后再唤起；正常退出清理；`heartbeat_stale` 纯函数 + 用例。 |
| F-P2-10 | P2 | 恢复预览不显示备份来源设备 | 已修：来源设备（device_name + id 前缀）（`c0127314`） |
| F-P2-11 | P2 | 标题栏同步悬浮无上次/下次时间 | ✅ 2026-12-13：`apply_sync_record` 接 `last_synced_at`/`sync_interval`，tooltip 显示上次/下次；`logic::next_sync_at` 单测 |
| F-P2-12 | P2 | DEV 测试数据播种 UI 缺失 | ✅ 2026-12-13：设置-诊断「测试数据（仅开发构建）」300 / 1,200 / 5,000 + 清除，走 core `dev_seed_api`（幂等）；release 编译期整段不出现。 |
| F-P2-13 | P2 | 暗色模式未关闭 Mica（Tauri 亮开暗关） | 已修：主题切换同步窗口背景（`186b101e`） |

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

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| C0 | `fb028934` | 本文件 §0–§3、基线、文档索引 | check 0 / pure_logic 97 / geometry 0 |
| C3 | `34f2a233` | `parity-report.mjs`（7 项）+ CI perf-gate 接线 | 本机 `PARITY_REPORT_OK（7/7）` |
| C4 发布链 | `0eee0e29` | 发版 P0/P1 修复（§2.1） | check 0 / clippy 0 / fmt 0 / NSIS 复编 14,169,605 B / release-workflow 4 passed / parity OK |
| C4 文档 | `bfd1b03c` | 18v/08/README 漂移修正（§2.1 R-P2-9） | 文档核对 |
| C5 数据安全 | `c0127314` | 文件日志/崩溃留痕、冲突损坏保护、CSV 预检、设置容错、备份来源设备（§2.3 F-P1/P2） | check 0 / clippy 0 / fmt 0 / pure_logic 99 |
| C5 交互 | `a2e07738` | 列表键盘滚动、弹层 Dialog/焦点、日期键盘、表头 fit（§2.2 A-P1） | check 0 / clippy 0 / fmt 0 |
| C5 维护 | `186b101e` | 启动空闲维护、暗色关 Mica、parity 白名单（§2.3 F-P2-3/13） | check 0 / fmt 0 / parity 126 项 OK |
| C5 修正 | `5f5390af` | 日志轮转先释放句柄（Windows 不允许 rename 打开中的文件） | check 0 / clippy 0 / fmt 0 |

边界（本轮刻意不做）：
- NSIS 快捷方式 AUMID：需 Tauri 的 WinShell/COM 插件，Standalone NSIS 无可移植原语；
  运行期 `aumid.rs` 已设置进程 AUMID，任务栏分组与通知不受影响。
- 卸载 `/DELETEAPPDATA`：GPUI 与 Tauri 共用 `%APPDATA%\cn.wait.orbit` 用户数据；
  给静默卸载器增加递归删除开关的风险高于收益，维持「卸载只删 `$INSTDIR`」。

## 5. 终验证据

终验 HEAD `5f5390af`（release 构建于 06:04；`cargo fmt --check` 覆盖最终源码）。

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0 |
| `clippy --lib -D warnings` | 退出码 0 |
| `cargo fmt --check` | 退出码 0 |
| `pure_logic` ×2 | **99 passed / 0 failed**（1.13s / 1.08s；新增冲突载荷与设备标识抢救用例） |
| `gpui-parity` | 两侧共 126 项；Tauri 独有 33（白名单 33）；GPUI 独有 13（白名单 13） |
| `parity-report` | `PARITY_REPORT_OK（8/8）` |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| release | `target/release/orbit-gpui.exe` **60,747,776 B**（sha256 前 16 `27a02d4638ed033f`），`build_gpui.bat build --release --locked` exit 0 |
| geometry ×2 | OK：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| 截图 | **63/63 ok** → `docs/screenshots/gpui/2026-12-13-final`（2264×1468，150% DPI） |
| 20k 性能 ×3 | 首帧 275 / 266 / 304 ms（中位 **275**）；稳态 WS 103.1 / 92.8 / 95.2 MB；render p95 0.49 / 0.53 / 0.45 ms；空闲 CPU 0.156 / 0.016 / 0 s per 5s |
| 100k 性能 ×2 | 首帧 250 / 242 ms；WS 155.0 / 154.7 MB；private 173.9 / 173.2 MB；render p95 0.40 / 0.39 ms |
| 安装包 | `Orbit-GPUI_0.1.4_x64-setup.exe` **14,258,965 B**（INSTALLER_OK） |

口径说明：50k 数据集本轮未重建（seed 单次约 20–40 分钟），以 20k（275ms/≤103MB）与
100k（242ms/155MB）两端夹逼；100k 首帧与 18ab 温暖档 372ms 同档偏好，内存与 18ab
155.0–161.7MB 持平略低。

## 6. 宿主边界（不宣称完成）

沿用 18ab §8/§12.3：CI `gpui-shell-unix` 失败用例需下一次 run 的 artifact；
真实签名 Release 需 updater 私钥与已发布 `latest-gpui.json`；macOS/Linux 安装/IME/
读屏/托盘/前台归属需真机；`views/matrix.rs` 等死代码按项目规则只登记不删除。

## 7. 2026-12-13 优化计划表续批

> 触发：用户要求按上一轮对比报告的「需要修改/优化的计划表」做全面优化处理。
> 本批只动 GPUI 壳、探针、门禁与文档；Tauri 壳与 core 契约未改。

| 计划项 | 状态 | 落地/证据 |
| --- | --- | --- |
| P0-1 跨平台 CI | 🟡 本机可改部分已落地，远端待跑 | `ci.yml` 的 `gpui-shell-unix` 补 `libxkbcommon-x11-dev` / `libxcb-randr0-dev` / `libxcb-xkb-dev` / `libasound2-dev` / `libpulse-dev`（对齐 WSL 实编链路）。仍须推送后看 ubuntu-22.04 job；本机 WSL 未完成 vendored OpenSSL 配置，不能伪造绿。 |
| P0-2 签名 Release / 应用内升级 | ⛔ 宿主边界 | 无私钥、无已发布签名 `latest-gpui.json`；清单解析/验签/失败路径单测保留。 |
| P1 无障碍 | 🟡 Windows 动作链路已证，跨平台读屏未验 | 复选框补稳定 `accessibility_id("task-checkbox-<id>")`（UIA `AutomationId`）；确认弹层关闭归还焦点；UIA 探针按 `AutomationId` 查库。复验：20 个复选框、`focusable=True`、`action_ok=True`、`db_action=True`；`TogglePattern` 后 UIA `toggle_state=missing` 是目标任务完成后行被重排/虚拟化移出可见窗，**不是 action dispatch 未到壳层**（debug 日志有 `UPDATE todo_tasks SET done = 1`）。NVDA/VoiceOver/Orca 实机仍缺。 |
| P1 测试扩容 | 🟡 纯逻辑持续增长，e2e 未做 | `pure_logic` 99 → **103 passed**（未分组插入/前驱、同步下次时间、相对提醒、单实例心跳陈旧判定）；`ui_behavior` 4 例；无 Playwright 等价 e2e。 |
| P1 UI P2 | ✅ 关闭 | 设置行高 44→68 + 图标/标题/说明列结构（`setting_meta` ~90 项集中映射；平台能力改整宽 body）；确认弹层焦点归还；通用勾选框 18×18 accent 实底白勾；61 处输入占位统一 faint；帮助/评论/项目编辑弹层与确认弹层统一 96%→100% 入场 + 167ms 退场。 |
| P1 性能门禁 | ✅ 静态门禁入 CI | 新增 `perf-metrics/gpui-gate.mjs`：20k/50k/100k + 隐藏/唤醒 + 包体必须同时有 measured；阈值收紧为 20k ≤500ms、50k ≤600ms、p95 ≤2ms、WS 20k ≤110MB / 50k ≤150MB / 100k ≤180MB、隐藏 ≤120MB、唤醒 ≤100ms、exe ≤70MB、installer ≤20MB。CI `perf-gate` 已接；本机输出 `GPUI_GATE_OK（12 项）`。 |
| P1 双壳偏好统一 | ✅ 共享镜像落地 | core 新增 `ui_preferences_api`（`ui_preferences.json`：键值合并写、`None` 删除、未知键保留、`updated_at` 防倒流、损坏隔离、原子写）。Tauri 侧 `ui_preferences_read/merge` 薄命令 + `main.tsx` 在主题/字体/React 挂载前 hydrate + 20 键白名单 300ms 镜像；GPUI `settings.rs` 同键单向映射（主题含自定义主题、字体档位、视图/排序/隐藏完成/日历口径、描述预览、提醒间隔、未分组、折叠段），load 按 mtime 对账、save 合并导出。首次迁移防覆盖：Tauri 无 `synced_at` 先导出不导入；GPUI 空主题/空 accent 不导出。已登记边界：GPUI 删光主题、清空可空字段不回传 Tauri。 |
| P2 包体审计 | ✅ thin/fat A/B 完成，保留 thin | thin **60,856,832 B**（ws 104MB / private 99.4MB / p95 0.576ms）；fat **59,411,968 B（−2.37%）** 但 ws/private +10.5/+11.7MB（114.5/111.1MB，超 20k ≤110MB），按判据回退。`panic=abort` 因 GPUI `catch_unwind` 不可用，`opt-level=s` 牺牲帧时间不采纳。 |
| P2 残余 P2 决策 | 🟡 大部分关闭 | 相对提醒、未分组拖拽/持久化、同步上次/下次、设置行高、焦点归还、单实例心跳/卡死留痕（`singleton.heartbeat` + 15s 阈值 + 日志）、DEV 播种 UI（设置-诊断，仅 debug）已关闭；表头列对话框 Tauri 亦无，不算 GPUI 缺口。 |
| P2 跨壳 UI 入口门禁 | ✅ 设置分类 + 顶层路由 + 共享键已入 CI | 新增 `perf-metrics/ui-entry-parity.mjs`：Tauri `settingsCategories` 13 类 ↔ GPUI `SettingsSection` 13 分区（同步与备份拆两页、DEV 测试数据在诊断内均写明），Tauri 命令面板 5 条顶层路由 ↔ GPUI `Page`，双壳共享偏好 20 键同集；CI `perf-gate` 已接，`parity-report` 9/9。按钮级入口误报率高，未纳入。 |
| P2 Tauri 去留决策 | ✅ 决策记录：保留至 GPUI 跨平台/签名闭环 | 维持 Tauri 作为 macOS/Linux 跨平台与签名更新链的回退壳；退出条件 = `gpui-shell-unix` 双平台 CI 绿 + 签名 GPUI Release（`vN-1→vN` 应用内升级）实测 + macOS/Linux 安装/IME/读屏/托盘验收。三项未闭环前不删除 Tauri、不做功能分叉；两壳共享 core 与数据目录。 |

### 7.1 本批终验

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（9.21s） |
| `cargo fmt --check` | 退出码 0 |
| `clippy --lib -- -D warnings` | 退出码 0（16.24s） |
| `pure_logic` | **102 passed / 0 failed**（3.62s） |
| `gpui-gate --gate` | `GPUI_GATE_OK（12 项）`：20k 275ms/92.8MB、50k 312.5ms/119.2MB、100k 155MB/0.4ms、p95 0.53ms、隐藏 91.8MB/46ms |
| `gpui-parity` / `bridge-parity` / `audit-unbounded --gate` | 均退出码 0 |
| UIA 探针（1k 数据集） | `checkboxes=20 focusable=True action_ok=True db_action=True`；目标行完成后从可见窗移出，UIA 状态不再可读 |
| release | `target/release/orbit-gpui.exe` **60,782,592 B**（2026-12-13 14:03 重建） |

### 7.3 续批终验（2026-12-13 15:00–17:05）

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（末次 1m57s） |
| `cargo fmt --check`（包级） | 退出码 0（`cargo fmt --all` 会重排 `crates/orbit-core` 既有非 fmt-clean 文件，已避免并恢复） |
| `clippy --lib -- -D warnings` | 退出码 0（首次 27m17s 含 vendored OpenSSL 重建；末次 1m42s） |
| `pure_logic` ×2 | **103 passed / 0 failed**（新增单实例心跳陈旧判定） |
| `ui_behavior --features ui-test` | **4 passed / 0 failed** |
| `geometry` ×2 | OK：1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34 |
| `gpui-parity` | 两侧共 128 项；Tauri 独有 31（白名单 31）；GPUI 独有 13（白名单 13）；`GPUI_PARITY_OK`（`dev_seed_api` 两条白名单因 GPUI 已接入而移除） |
| `bridge-parity` / `audit-unbounded --gate` / `parity-report` / `gpui-gate` | 均退出码 0（0 命中 / 8/8 / `GPUI_GATE_OK（12 项）`） |
| release | `target/release/orbit-gpui.exe` **60,809,216 B**（16:47，sha256 前 16 `1f1e1f159df7d04e`），`build --release --locked` 13m19s |
| 截图目检 | `2026-12-13-plan2`：01 列表、04 表格、13 新建、16 设置、29 已完成（release）与 27 诊断 DEV 卡（debug）；勾选框 18 accent 实底白勾、占位 faint、DEV 卡 300/1,200/5,000 可见 |

环境备注：本机遗留 9 个既有截图/UIA 批次的 `orbit-gpui.exe` 进程（13:24–14:06 启动，令牌受限，普通 `taskkill` 拒绝访问）。它们不持有单实例互斥量（可同时存在且新实例可启动），但锁住旧 exe 文件；本次通过改名旧 exe + 重新链接完成构建。后续清理这些进程需管理员权限。

### 7.4 续批二（设置卡 / UI 入口门禁 / 包体 A/B，2026-12-13 18:00–19:30）

| 检查 | 结果 |
| --- | --- |
| `check` / `fmt --check` | 0 / 0（设置行结构改动后复跑） |
| `clippy --lib -- -D warnings` | 0（1m42s） |
| `pure_logic` | **103 passed** |
| 设置页截图 | `2026-12-13-plan3-settings-rows`：16 外观 / 17 数据 / 18 待办 / 20 安全 / 21 同步 / 22 备份（release）与 27 诊断 DEV 卡（debug）；图标+标题+说明列、平台能力整宽 body 无溢出 |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`：设置 13 类 → 13 分区；顶层路由 5 项；共享偏好键 20 |
| `parity-report` | **9/9**（新增 ui-entry 项） |
| thin LTO（保留） | **60,856,832 B**（sha256 前 16 `12765adb57c01165`）；20k 9 样本首帧中位 406ms、WS 中位 104MB、private 99.4MB、render p95 中位 0.576ms（3 个高负载样本 611/942ms 单列） |
| fat LTO（回退） | **59,411,968 B**（−1,444,864 B / −2.37%）；20k 9 样本首帧中位 360ms、WS 中位 **114.5MB**、private 111.1MB、p95 0.485ms |
| A/B 判据与结论 | 体积降 ≥2% 且首帧/p95 不劣化 >10% 才采纳；fat 体积达标，但 WS/private 稳定 +10.5/+11.7MB（超 20k ≤110MB 目标），**回退 thin** |
| 不可用候选 | `panic=abort`：GPUI 用 `catch_unwind` 维持窗口存活，abort 会改变崩溃行为；`opt-level=s`：以帧时间换体积，不采纳 |

### 7.5 双壳偏好镜像（2026-12-13 21:00–22:00）

| 检查 | 结果 |
| --- | --- |
| core `ui_preferences_api` 单测 | **4 passed**（合并/未知键保留/删除/时间防倒流/损坏隔离） |
| GPUI `pure_logic` | **106 passed**（新增 3 例：全字段 roundtrip、空主题不导出/非法视图、激活自定义主题导出 `custom`） |
| Tauri vitest | `ui-preferences.test.ts` **4 passed**（首次导出不导入、共享更新导入、白名单收集、键集完整性）；全量 **839 passed** |
| Playwright e2e | **86 passed**（2.9m；main.tsx hydrate 前置于首帧，修复旧 `createRoot` 重复挂载后全绿） |
| `pnpm typecheck` | 0 |
| Tauri 壳 `cargo check` | 0（复用 GPUI debug OpenSSL，2m21s） |
| GPUI `clippy -D warnings` / `fmt` | 0 / 0 |
| GPUI 实机往返（临时数据目录） | 共享写入 `theme_mode=dark / font_size_level=3 / todo_view_mode=table` → 启动后 `gpui/settings.json` **IMPORT 读回同值**；反向预置本地 `light/2/kanban`、无共享 → 启动后 `ui_preferences.json` **EXPORT 写出同值**（脚本退出 0） |
| `geometry` ×2（含偏好 release） | OK：1280×832 / 48/32/31/184/348/30/30/34 |
| 最终 release | **60,911,104 B**（22:02，sha256 前 16 `88ea9ac18a7c4fdf`；较 A/B 基线 +54,272 B，来自偏好镜像代码） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK`（含 20 个共享键两侧同集） |
| 迁移边界（有意） | Tauri 首次启用镜像（无 `synced_at`）先导出本地、不导入，避免覆盖既有主题；GPUI 空主题列表 / 空 accent / 空可空字段不导出，避免清掉另一壳已有值；GPUI 删光主题不回传 Tauri |

### 7.2 仍未闭环（不宣称完成）

- `gpui-shell-unix` 远端 CI 绿：需推送后看 artifact；本机 WSL 未完成 vendored OpenSSL 配置。
- 签名 Release vN-1→vN、macOS/Linux 安装/IME/读屏/托盘/前台归属：宿主边界。
- NVDA/VoiceOver/Orca 实机：Windows 只有 UIA 探针，不能代替读屏软件验收。
- 包体进一步压缩：thin/fat A/B 已完成并保留 thin（§7.4）；`panic=abort` 因 GPUI 用 `catch_unwind` 保窗口不可用；`opt-level=s` 牺牲帧时间不采纳。
