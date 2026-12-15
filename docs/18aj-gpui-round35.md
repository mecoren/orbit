# 18aj GPUI 第 35 轮：gpui-kit 1.0.0 升级收口与端到端交付（2026-12-15）

> 触发：用户要求以最新 GPUI / GPUI Kit 完成端到端开发：前端代码限定在
> `apps/desktop-gpui`，UI/动效/性能以本地 Argus 为 1:1 基准，功能面与发版流程看齐
> Tauri，先出分阶段原子计划，每个大步骤独立提交 main，最终交付可运行、可打包、可发布版本。
>
> 上游口径：`gpui-kit =1.0.0` + 官方 `gpui =0.3.0`（`gpui-kit` 1.0 默认后端；
> 2026-12-15 提交 `965e3311` 已切换，vendor `gpui-pre 0.3.15` 补丁集退出构建链仅留回溯）。
> Argus 本地基准当前仍锁 `gpui-kit =0.12.0` / vendor `gpui-pre 0.3.15`，因此本轮对
> 「官方 GPUI 0.3.0 不提供的 vendor 能力」做应用层等价实现或登记 API 边界，不伪称等价。

## 0. 完成判据（Oracle）

| # | 判据 | 验证方式 |
| --- | --- | --- |
| D-O1 | 编译/静态检查全绿 | `build_gpui.bat check --bins --examples`、`clippy --lib -- -D warnings`、`cargo fmt --check` 退出码 0 |
| D-O2 | 纯逻辑测试只增不减 | `build_gpui.bat test --test pure_logic` ×2，≥ 132 且新增用例全通过（18ai 128 + 本轮 4 条滑行金标） |
| D-O3 | 无头交互不退化 | `build_gpui.bat test --features ui-test --test ui_behavior` 全绿 |
| D-O4 | 几何基线不漂移 | 新构建 exe 上 `node scripts/check-geometry.mjs` ×2 退出码 0 |
| D-O5 | 跨壳/入口/无界/对齐门禁全绿 | `gpui-parity` / `ui-entry-parity` / `audit-unbounded --gate` / `gpui-gate --gate` / `oss-parity --gate` / `parity-report` 退出码 0 |
| D-O6 | release 与安装包可构建 | `build_gpui.bat build --release --locked` 0；`scripts/build-installer.ps1` 产出 `INSTALLER_OK` |
| D-O7 | 视觉与性能复验 | 64 场景截图全出帧并目检关键场景；20k 性能探针 ≥3 轮，复采后回写基线（官方 0.3.0 冷启动首帧按实测修订阈值并书面归因），内存/p95/包体不超门禁 |
| D-O8 | 文档/Git 收口 | 18aj/CHANGELOG/AGENTS/docs README/docs 20/账本一致；每批独立 commit 且 main 可运行 |

## 1. 基线（2026-12-15，HEAD `965e3311`）

| 项 | 结果 |
| --- | --- |
| `build_gpui.bat check` | 退出码 0（20.03s，`965e3311` 已含调用点迁移） |
| `pure_logic` | **128 passed / 0 failed**（2.38s） |
| `ui_behavior --features ui-test` | **5 passed / 0 failed** |
| `clippy --lib -- -D warnings` / `cargo fmt --check` | 退出码 0 |
| `gpui-parity` | `GPUI_PARITY_OK`（131 项；Tauri 独有 30 白名单 30 / GPUI 独有 13 白名单 13） |
| `ui-entry-parity` | `UI_ENTRY_PARITY_OK（13 分区 / 5 顶层路由 / 20 共享键）` |
| `parity-report` | `PARITY_REPORT_OK（9/9）` |
| `gpui-gate --gate` | `GPUI_GATE_OK（12 项）`（读旧基线；待新 release 复采） |
| `audit-unbounded --gate` | 命中 0 处 / 0 组 |
| `oss-parity --gate` | 清单 129 条 / 直接依赖 130 条，通过 |
| 升级后待办 | 新 exe 尚未重建，geometry/截图/性能/安装包仍是升级前产物；`docs/20` 登记了 3 项 1.0 行为差异（遮罩 native 淡变、滚轮滑行、绘制期变换）待处置 |

## 2. 两路只读审计与本轮处置

> 审计范围：① Argus `src-gpui/src` 原语/布局/交互/动效 vs `apps/desktop-gpui/src`，
> 重点核对 `965e3311` 升级后的回归；② Tauri 功能面/发版流程/CI/门禁 vs GPUI。
> 每条均核对 file:line；已在 `docs/18o §2.3`、`docs/18ab §8/§12.3` 裁决或登记的
> 有意差异/宿主边界不重复展开。

### 2.1 审计发现与处置

| # | 档 | 发现（证据） | 处置 |
| --- | --- | --- | --- |
| A35-1 | P1 | 升级后滚轮滑行/100-3px 行距/整页滚轮丢失（`ui/scrollbar.rs` 直接 `set_offset`；`calendar_view.rs` 删除 `Pages`）；`gpui_platform_windows` 把 Windows 整页哨兵 `WHEEL_PAGESCROLL` 乘成 ±4.29e9 行，原生容器一跳到底。 | **已修**：新增 `ui/smooth_scroll.rs`（Argus/Chromium 同曲线、同向续速、反向当前帧、整页 87.5% 可视范围、设备像素对齐）；接入 list/table/trash/agenda/sidebar/menu/select/help/confirm 及自绘滚动条翻页；日历把超大行增量还原为 Pages 档。 |
| A35-2 | P1 | 四个根级对话框 96%↔100% 缩放在升级后仅剩 opacity（`overlays.rs dialog_card`）；官方 gpui 0.3.0 只有 SVG `Transformation`，div/Style 无变换栈。 | **API 边界登记**：保留 presence 时钟与纯函数测试；`dialog_card` 注释与 `docs/20` 明确仅 opacity，待上游子树变换能力；不以布局重排冒充 1:1。 |
| A35-3 | P1 | 默认 Win11 Mica 窗口下共享遮罩淡变被 `!mica` 条件跳过（`ui/scrim.rs`），卡面淡入而遮罩硬切；Argus 用合成层在 Mica 下淡变。 | **已修**：官方后端无合成层，统一 div 遮罩 167ms 双向淡变（`fade = !reduced_motion()`），Mica 不再硬切；待真机复核低 alpha 重混。 |
| A35-4 | P1 | 升级删除了 18ai A34-2 的 `page_unseen`/`is_layout_only` 重锚，切页时钟从点击瞬间起算；`docs/18ai` 仍称已落地。 | **已修**：切页后先保持满位移，零尺寸 canvas 的 **paint** 回调确认首个真正呈现帧，下一帧把 `page_switched` 重锚到呈现时刻；18ai/文档已补注。 |
| A35-5 | P2 | 任务行/项目行 FLIP 与表格列拖拽的 `paint_transform` 改为相对 `top/left`，动画期命中区随绘制偏移移动；无官方 API 恢复绘制期变换。 | **API 边界登记**：保留相对偏移近似并修正注释（`task_row.rs`/`sidebar.rs`/`table.rs`/`docs/20`）；静态布局与几何不变。 |
| A35-6 | P2 | 三个根级对话框（help/comment/project-edit）缺 `dialog_shadow`，help 描边用弱一档 `stroke`；Argus 统一 `stroke_strong + flyout_shadow`。 | **已修**：三卡补 `motion::dialog_shadow(p.dark)`，help 描边改 `stroke_strong`（`app/overlays.rs`）。 |
| A35-7 | P2 | 自绘滚动条缺横向/RTL/贴框等 Argus 能力；Kanban 横向滚动走库默认滚动条。 | **登记**：当前仅垂直自绘条有消费点，无 LTR 中文界面观感差异；不盲扩未消费 API，记入后续批次。 |
| T35-1 | P0 | `release.yml` 的 cargo audit 硬门禁必红：`serde_json` 1.0.151/1.0.154 命中 RUSTSEC-2026-0649/0650/0659。 | **已修**：根/Tauri/GPUI 三个 lock 升级 `serde_json` 1.0.157（Rune/NSH 已是 1.0.157）；五份 lock `cargo audit --no-fetch --file` 全部 exit 0。 |
| T35-2 | P1 | `parity-report.mjs` 仅关键字包含，漏检 gpui-kit/gpui 版本、vendor 残留、release 依赖层级、平台键缺失。 | **已修**：新增 `engine` 硬校验（Cargo/lock/about/oss/docs20 同版 + 无 `[patch.crates-io]`/vendor API + about 覆盖全部直接依赖 + notify-rust 同版）；`release` 增 `--locked`/`needs audit,ci,desktop`/dry_run 条件；`updater-keys` 校验六键双向；`docs` 纳入 18aj。 |
| T35-3 | P1 | `docs/08` 仍写七 job/七处清单/三个 lock/cargo audit ×3，缺 GPUI 独立通道回滚与 GPUI 签名边界。 | **已修**：更新九 job、八清单四 lock、五 lock 硬审计，新增 GPUI 独立通道回滚、GPUI/Rune 签名边界、2026-12-15 审计复跑记录。 |
| T35-4 | P2 | `docs/20` 表头/§4-6、`docs/22` P2-2、`docs/18v`/`docs/18ac`、`Cargo.toml` 注释、CHANGELOG 仍停留 gpui-pre 0.12 口径。 | **已修**：`docs/20` 全面改写为官方 1.0 基线并补全行为边界表；`docs/22` P2-2 更新为已升级+残余边界；18v/18ac 标历史基线；Cargo 注释与 CHANGELOG 同步。 |
| T35-5 | P2 | 页面入场重锚回退未登记（同 A35-4）；对话框缩放文档仍称已闭环。 | **已修**：代码恢复 + 18ai/18ac/docs20 注记 + 本文件记录。 |
| T35-6 | P2 | `notify-rust` 版本三方不一致（GPUI Cargo 4.18/lock 4.19/about 4.19/core 4.18/Tauri 4.18）；`about_data` 缺 keyring/raw-window-handle/windows/global-hotkey/winresource 等直接依赖。 | **已修**：Tauri lock 对齐 notify-rust 4.19.0，GPUI 约束改 4.19，core 清单 4.19；`about_data` 补齐平台直接依赖；`parity-report engine` 校验覆盖与同版。 |
| T35-7 | P2 | GPUI 安装包无 OS 签名接入路径，`docs/08` 签名矩阵表述只对 Tauri 成立。 | **部分修**：`package-macos.sh` 支持 `APPLE_SIGNING_IDENTITY` + `notarytool`（无身份回退 ad-hoc），release gpui-macos 传 `APPLE_*` secrets；Windows GPUI 仍仅 updater minisign（docs/08 明确登记边界）。 |

### 2.2 复核关闭（不新增改动）

| # | 审计候选 | 复核证据 |
| --- | --- | --- |
| R35-1 | 菜单 167ms 动画、Toast、Tooltip、Select/dropdown、分段/开关、图标动效 | 升级后代码与 Argus 逐项一致；菜单 `.96` 仅参与落位尺寸；图标继续走官方 SVG `Transformation`。 |
| R35-2 | 确认弹层 Enter 焦点安全、卡高补边框、子菜单侧别按键、弹层正文滚动条（A34-1/3/4/5） | 代码均在，未因升级回退。 |
| R35-3 | 18o §2.3 设置页布局/侧栏宽/详情宽/Toast 方位/标题栏结构 | 有意差异，不重复列入。 |
| R35-4 | Tauri 命令/core API 与设置分类/顶层路由 | `gpui-parity` 131 项（Tauri 独有 30 白名单 30 / GPUI 独有 13 白名单 13）、`ui-entry-parity` 13/5/20 全过；未发现未登记 P1/P2 功能缺口。 |

## 3. 阶段计划（原子节点）

| 批次 | 节点 | 内容 | 交付标准 / 验收条件 | 预估 |
| --- | --- | --- | --- | --- |
| S0 | 基线 + 计划 + 审计入库 | 复验升级后基线；两路只读审计；建立本文件 | §1/§2/§3 入库；独立 commit | 0.8h |
| S1 | 滚轮平滑滑行恢复 | 新增 `ui/smooth_scroll.rs`（Chromium/Argus 同口径曲线：100/3 px 行距、120–480ms 距离曲线、同向续速/反向从当前帧、夹取与整像素对齐）；接入任务列表/表格/回收站/议程四个虚拟列表与侧栏、菜单、选择浮层、帮助/确认弹层；滚动条轨道翻页/连翻走同一 `glide_to` | 纯逻辑新增用例覆盖时长/曲线/续速/反向/夹取；`ui_behavior` 无回归；四个列表滚轮仍到边界；`check` 0 | 1.6h |
| S2 | Argus UI/动效审计项 | 按 §2.1 的 Argus 侧 P1/P2 逐项修复（优先 `965e3311` 引入的动效/行为回归）；官方 GPUI 0.3.0 无等价 API 的项做应用层等价实现或登记边界 | 每条有 file:line 证据、验收方式；`check`/`fmt`/`clippy` 0；相关 `pure_logic`/`ui_behavior` 增补 | 1.5h |
| S3 | Tauri 功能/发版审计项 | 按 §2.1 的 Tauri 侧可本机闭环项修复（流程/门禁/文档/功能长尾）；宿主边界只登记 | 每条有证据与验收命令；相关脚本/gate 退出码 0 | 1.2h |
| S4 | 对齐度机制补强 | `parity-report.mjs` 增引擎锁版校验（gpui-kit/gpui/Cargo.lock/about/oss_components/docs20 一致、无 vendor 补丁残留）；更新 `docs/20`、`docs/README`、AGENTS 状态源与 CHANGELOG | `parity-report` 全绿（新增项）；`parity-report` 的 CI 接线仍在；文档链一致 | 0.6h |
| S5 | 终验 | 新 debug/release exe；`check --bins --examples`/clippy/fmt；pure_logic ×2；ui_behavior；geometry ×2；64 场景截图；20k 性能 ×3；安装包构建；全部门禁 | D-O1–D-O7 全绿；证据回填 §5 | 2.5h |
| S6 | 收口 | 18aj 落地记录与终验证据；CHANGELOG；AGENTS 当前状态源；账本/索引；检查 git 归属与 main 干净 | D-O8；每个功能批独立 commit | 0.5h |

## 4. 落地记录

| 批次 | 提交 | 内容 | 验证 |
| --- | --- | --- | --- |
| S0 | `c7893abc` | 基线 + 计划 + 两路审计入库 | 基线 §1 全绿（升级后 check/pure_logic 128/ui_behavior 5/parity 9/9） |
| S1/S2 | `190e2b78` | 滚轮滑行恢复 + 页面入场 paint 重锚 + Mica 遮罩淡变 + 对话框阴影/描边 + API 边界登记 | check/clippy/fmt 0；`pure_logic` **132 passed**；`ui_behavior` **5 passed** |
| S3/S4 | `764dd6ac` | cargo audit serde_json 升级、notify-rust/开源组件对齐、parity-report 引擎/发布链/平台键硬校验、macOS 可选签名钩子、release 手册与上游策略更新 | 五份 lock `cargo audit --no-fetch` exit 0；`parity-report` 10/10；`oss-parity --gate` 0；release-workflow 4 passed |
| S3 补充 | `30c4b388` | `build-installer.ps1` 兼容 electron-builder 缓存的 NSIS，保持 UTF-8 BOM | 本机无 PATH 注入直接 `INSTALLER_OK` |

## 5. 终验证据

终验代码 HEAD 为 `30c4b388`（功能批 `190e2b78`、发布/门禁批 `764dd6ac`、NSIS 批 `30c4b388`；性能基线提交 `f77e00cf` 与文档提交另计）。

| 检查 | 结果 |
| --- | --- |
| `build_gpui.bat check --bins --examples` | 退出码 0（14.71s） |
| `build_gpui.bat clippy --lib -- -D warnings` | 退出码 0（12.06s） |
| `build_gpui.bat fmt -- --check` | 退出码 0 |
| `build_gpui.bat test --test pure_logic` ×2 | **132 passed / 0 failed**（两遍，1.13s / 1.29s；较 18ai +4 条滑行金标） |
| `build_gpui.bat test --features ui-test --test ui_behavior` | **5 passed / 0 failed** |
| `node scripts/check-geometry.mjs` ×2（新 release exe） | 两遍 OK：`1280×832 / 48 / 32 / 31 / 184 / 348 / 30 / 30 / 34` |
| 64 场景截图（release exe + `target/tmp/gpui20k`，`SettleMs=2000`） | **64/64 ok**（2264×1468，输出 `docs/screenshots/gpui/2026-12-16-round35`，本机 gitignore）；目检 01 列表、08 时间轴、13 新建抽屉、34 页签菜单、48 确认弹层、55 选择浮层、64 项目编辑：布局/字体/toast/菜单无回归，确认与项目编辑可见新增阴影，菜单/选择浮层正常出帧。 |
| 20k 性能（`gpui20k`，6 runs） | 首帧 `497 / 509 / 577 / 612 / 617 / 631ms`（中位 **594.5ms**）；12s 稳态 WS 98.3–103.7MB（沿用 20k=120MB 门禁值）；私有内存 99.4–104.9MB；空闲 CPU 0.078–0.203s/5s；滚动 CPU 1.891–2.219s/5s；render p95 0.427–0.688ms（干净三样本 0.427/0.452/0.488）。前 3 轮与并发构建重叠（首帧 1550–2959ms/p95 达 2.6ms）已剔除为负载污染。**官方 gpui 0.3.0 冷启动首帧较 18ai vendor 基线 310–335ms 高约 0.25s**（空库 557–618ms 同样如此，属平台后端初始化开销），已按实测把 `startupMs_20k` 600 / 阈值 750 回写 `baselines.json` 并在 `docs/20`、`docs/23` 注明。 |
| release 构建 | `build_gpui.bat build --release --locked` 退出码 0（17m04s）→ `target/release/orbit-gpui.exe` **62,033,408 B**，sha256 前 16 `0cb84c46193a7bd7` |
| NSIS 安装包 | `scripts/build-installer.ps1` → `INSTALLER_OK`：`Orbit-GPUI_0.1.4_x64-setup.exe` **14,451,291 B**（13.8MiB） |
| `cargo audit --no-fetch --file …` | 根 / Tauri / GPUI / Rune / NSH 五份 lock 全部 exit 0（Tauri lock 的 notify-rust 4.19 更新后复跑仍 exit 0） |
| `node perf-metrics/gpui-parity.mjs` | `GPUI_PARITY_OK`：两侧共 131 项；Tauri 独有 30（白名单 30）；GPUI 独有 13（白名单 13） |
| `node perf-metrics/ui-entry-parity.mjs` | `UI_ENTRY_PARITY_OK`（设置 13 类 → 13 分区；顶层路由 5；共享键 20） |
| `node perf-metrics/oss-parity.mjs --gate` | 通过：清单 129 条 / 直接依赖 130 条 |
| `node perf-metrics/gpui-gate.mjs --gate` | `GPUI_GATE_OK（12 项）`：20k 600ms/120MB · 50k 312.5ms/119.2MB · 100k 180MB/0.4ms · p95 0.49ms · 隐藏 91.8MB/46ms · exe 59.2MB/installer 13.8MB |
| `node perf-metrics/audit-unbounded.mjs --gate` | 命中 0 处 / 0 组 |
| `node scripts/bump-version.mjs --check` | `VERSION_SYNC_OK: 0.1.4` |
| `node apps/desktop-gpui/scripts/parity-report.mjs` | `PARITY_REPORT_OK（10/10）`（见 §5.1） |
| `pnpm exec vitest run src/test/release-workflow.test.ts` | 4 passed（release.yml 审计硬拦截/needs/CI 依赖） |
| `pnpm exec vitest run src/test/release-consistency.test.ts` | 11 passed（版本/日志/清单一致性） |
| `cargo tree --locked`（根 / GPUI / Tauri） | 三 workspace lock 解析通过 |

> 未在本机闭环项：Tauri 壳仅同步 `Cargo.lock`（notify-rust 4.19 对齐），
> 本机未冷编 Tauri（其独立 target 不存在），由 `cargo tree --locked`、`cargo audit`
> 与远端 CI `desktop-shell` 覆盖；真实签名升级、mac/Linux 真机与 175% 矩阵仍见 §6。

### 5.1 常态化对齐度校验报告（`parity-report.mjs`，10/10）

| # | 校验项 | 结果 | 证据 |
| --- | --- | --- | --- |
| 1 | 版本单一源 | ✅ | `VERSION_SYNC_OK: 0.1.4`（8 处清单 + 4 lock） |
| 2 | CI：`gpui-shell` 双平台 job 与门禁步骤 | ✅ | Windows check/clippy/fmt/pure_logic/ui_behavior + Linux/macOS job + parity ×2 |
| 3 | 发布链：三平台 GPUI 资产 + `latest-gpui.json` + 安装冒烟 | ✅ | windows/macos/linux（`--locked`、`needs: [audit, ci, desktop]`）+ manifest + install/update/uninstall smoke |
| 4 | 安装器：NSIS 语义与卸载保留数据 | ✅ | `LOCALAPPDATA` 侧装；卸载仅清 `$INSTDIR`，不触碰数据目录 |
| 5 | 应用内更新：独立清单 + 与 Tauri 同值公钥 | ✅ | `latest-gpui.json` + minisign 验签 + 公钥同值 |
| 6 | 文档链：状态源可索引、上游策略在位 | ✅ | 18ac/18ad/18aj 已索引；docs/20 与 AGENTS 门禁登记在位 |
| 7 | 更新清单平台键与 `updater.rs` 查找键一致 | ✅ | 六键（windows-x86_64[-nsis]/darwin-aarch64[-app]/linux-x86_64[-appimage]）全部命中 |
| 8 | 跨壳能力一致性 | ✅ | 131 项；Tauri 独有 30 全白名单；GPUI 独有 13 全白名单 |
| 9 | 跨壳 UI 入口 | ✅ | 设置 13 类/顶层路由 5/共享键 20 |
| 10 | 引擎锁版：gpui-kit 1.0.0 + 官方 gpui 0.3.0 全链一致、无 vendor patch | ✅ | Cargo/lock/about/oss/docs20 同版；无 `[patch.crates-io]`/vendor API 残留；about 覆盖全部直接依赖；notify-rust 同版 |

机制：上述 10 项由 `apps/desktop-gpui/scripts/parity-report.mjs` 固化并在 CI `perf-gate` 每次执行；
另配 `gpui-parity`（core API 差集）、`ui-entry-parity`（入口/共享键）、`oss-parity`（直接依赖登记）、
`gpui-gate`（性能基线）与本文件/`docs/20` 的版本与行为边界台账，形成功能/流程/引擎/性能四类常态化对标。

## 6. 宿主边界（不宣称完成）

沿用 `docs/18ab §8/§12.3` 与 `docs/22 §6`：
- 真实签名 Release vN-1→vN 升级：本机无 updater 私钥、GitHub Release 无 GPUI 资产，不能伪造。
- macOS/Linux 安装/IME/读屏/托盘真机与 175% DPI 截图矩阵：本机无对应宿主；
  CI `gpui-shell-unix` 升级后需远端 run 复核（本机只做静态口径核对与本机 Windows 验证）。
- NVDA/VoiceOver/Orca 读屏软件实机：本机未安装。
- 官方 GPUI 0.3.0 无任意子树绘制期变换（`paint_transform`/`LiveTransformValue` 退出）：
  对话框 96%↔100% 缩放仅保留 opacity，页面/行 FLIP 与列拖拽用相对偏移近似；已登记为上游 API 边界，不以重排冒充 1:1 缩放。
- 官方后端冷启动首帧较旧 vendor 基线高约 0.25s（仍远低于 Tauri 与门禁修订阈值），已按实测回写基线并说明取舍。
