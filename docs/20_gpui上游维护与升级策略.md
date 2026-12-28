# 20 GPUI 上游维护与升级策略

> 适用：`apps/desktop-gpui`（独立 Cargo workspace，包名 `orbit-gpui`）。
> 当前构建链（2026-12-29 起）：`gpui-kit =1.2.0` + 官方 `gpui 0.3.0` / `gpui_platform`
> （crates.io 精确锁版）；本地 `vendor/` 保存的 Argus 同版 `gpui-pre 0.3.15` 补丁集
> **已退出构建链**，仅作回溯与行为对照。本文回答两个问题：**官方后端升级怎么升、
> 历史 vendor 补丁与已知能力边界怎么维护**。
> 版本真值仍只在 `apps/desktop-tauri/package.json`（`pnpm bump` 同步八处清单），本文不重复。

## 1. 当前锁版基线

| 组件 | 版本 | 来源 | 说明 |
| --- | --- | --- | --- |
| `gpui-kit` | `=1.2.0` | crates.io 精确锁版 | 组件主体；1.x 起 Kit API 按 semver 稳定 |
| `gpui` / `gpui_platform` | `=0.3.0` | crates.io 官方独立发布 | 1.0 起默认后端（Windows：`gpui_platform_windows` + `gpui_renderer_d3d11`） |
| `gpui-pre` 补丁集 | `0.3.15`（冻结） | `apps/desktop-gpui/vendor/` | **已退出构建链**，仅作回溯参考；不再参与 `[patch.crates-io]` |
| Rust | `1.100` | `apps/desktop-gpui/rust-toolchain.toml` | 目录级工具链，不进根 workspace |

**硬约束（历史）**：`gpui-pre` 与 `gpui-pre-windows` 曾是同一补丁集的两半（新增 atlas
变体等），版本、源码修订必须一起动；只升一个会在 Windows 链接期或渲染路径炸。
2026-12-15 升级 `gpui-kit =1.0.0` 后默认后端切到官方 `gpui 0.3.0`（2026-12-22 升到 `1.1.0`，2026-12-29 升到 `1.2.0` 保持同后端），vendor 补丁集
整体退出构建链，这条约束只在回退到 0.13 及以下时适用。

**1.2 升级评估（2026-12-29，R71 阶段 0）**：`gpui-kit 1.1.0 → 1.2.0`（2026-12-28 发布，官方
`gpui 0.3.0` 不变；同步 `gpui-base` / `gpui-component` / `gpui-kit-assets` 到 1.2.0、传递
`gpui-fast 0.1.25` 只改 lock 不进官方后端构建）。release notes 明确「1.1 代码无需改动即编译」，
本仓逐条核对行为变更：
`AlertDialog` Primary 聚焦（本壳确认弹层为自绘 `Role::AlertDialog`，未接库内 AlertDialog）、
`ToggleGroup` 单 tab stop（本壳开关/分段为自绘原语）、`AppMenuBar` Alt/F10（未接）、
菜单打开高亮已选项（本壳菜单为自绘 `ui::menu`）、滚动条常显（Windows 无此分支）、
`NumberInput` 翻页步进（本壳数字输入未用库组件）、`TextView` 跳过 title/style/script（本壳
Markdown 预览为自绘）、`overflow_x_scroll` 调用顺序（未在 ToggleGroup/Toolbar/Tabs 叠用）。
结论：**无 API 删除/签名变化，无本仓调用点需迁移**；`Cargo.lock`、关于页/OSS/docs/parity-report
四处版本串已同步，静态门禁 `PARITY_REPORT_OK 14/14`。

**1.0 后端切换的行为差异与处置（2026-12-15，18aj 第 35 轮更新）**：

| vendor 能力（gpui-pre 0.3.15） | 官方 gpui 0.3.0 现状 | 本仓处置 |
| --- | --- | --- |
| 滚轮平滑滑行 / 100/3 px 行距 / `WHEEL_PAGESCROLL` 87.5% 整页 | 官方只有即时 `scroll_offset += line_height`；Windows 把整页哨兵乘成 ±4.29e9 行 | **已恢复**：`ui/smooth_scroll.rs` 应用层复刻 Argus/Chromium 曲线（时长 200→100ms、同向续速、反向从当前帧；整页按 87.5% 可视范围），接入任务列表/表格/回收站/议程/侧栏/菜单/选择浮层/帮助/确认弹层与自绘滚动条翻页；日历滚轮把超大行增量还原为 Pages 档。命令面板/搜索/时间轴等少量原生滚动容器仍为官方即时滚动（无自绘滑行）。 |
| 合成层遮罩 native 淡变 / `supports_composition_overlay` | 无合成层 API | 改为普通 div 遮罩 167ms 双向线性淡变；**Mica 窗口也淡变**（18aj 修复因 `!mica` 条件导致默认 Win11 遮罩硬切）；极端低 alpha 重混需真机复核。 |
| 任意子树绘制期变换 `paint_transform` / `LiveTransformValue` | 只有 SVG 的 `Transformation`，div/Style 无变换栈 | **不可应用层 1:1**：对话框卡面 96%↔100% 缩放降级为仅 opacity（presence 时钟保留 scale 纯函数，待上游 API）；页面入场、任务/项目行 FLIP、表格列拖拽用相对 `top/left` 近似（兄弟布局不变，动画期命中区随绘制位置移动）；图标动效仍走 SVG `Transformation`，未削弱。 |
| 页面入场 layout-only 首帧探针 `Window::is_layout_only` | 无 layout-only 检测 API | **已恢复等价实现（18aj）**：切页后先挂满位移，零尺寸 canvas 的 **paint** 回调确认首个真正呈现帧后，下一帧把入场时钟重锚到呈现时刻；不再吞快段。 |
| `hover_fills_in_place`、缓存视图重放、`request_isolated_animation_frame`、`ScrollRegion` 滚动复制 | 无对应能力；hover/动画/滚动帧整视图重绘 | 接受性能架构回退；20k/50k/100k 性能门禁与 18aj 终验复采兜底。**冷启动首帧**：官方 0.3.0 实测约 0.50–0.63s（空库与 20k 库同档），较 18ai vendor 基线 0.31–0.34s 高约 0.25s；内存（12s 稳态 ~98–104MB）、滚动 p95（0.43–0.49ms 干净窗）、包体（exe 59.2MiB/安装包 13.8MiB）仍达标，`baselines.json#gpui` 已按实测修订为 600ms/阈值 750ms。 |

## 2. 补丁集维护原则

> 现状：1.0 起构建使用官方 `gpui` 0.3.0 家族，`vendor/gpui-pre*` 不再被
> `[patch.crates-io]` 引用；`parity-report.mjs` 的 `engine` 项硬校验「无
> `[patch.crates-io]` / 无 `gpui-pre` 直接依赖 / lock 无 vendor 包」。下列原则保留给
> 「回退旧后端」或「重新 fork 官方 0.3.0」两种场景；没有账本条目的 vendor diff
> 仍视为脏改动。

1. **单一账本**：所有对 vendor 的改动逐条记在 `vendor/gpui-pre/ARGUS-PATCHES.md`，
   每条带「问题 / 改法 / 影响文件 / 上游状态（未提交 / 已提 PR / 已合入）」。
   没有账本条目的 vendor diff 视为脏改动，不得进 main。
2. **最小 diff**：只改复刻所必需的行为（视觉变换、文本测量缓存、滚轮滑行、
   AccessKit 节点等），不做顺手重构；上游原文件结构尽量保留，便于 rebase。
3. **优先上游**：能抽象成通用能力的补丁先提上游；上游接受后删除本地补丁并升级版本。
   上游明确拒绝的，才长期本地持有，并在账本写明拒绝理由与替代方案。
4. **升级与功能不混批**：上游升级单独 commit（`chore(gpui): 升级 …`），不与功能/样式
   改动同批；升级 commit 必须附基线对比数据，便于二分定位回归。
5. **许可证与来源**：vendor 保留上游 LICENSE 与版权头；新增文件在文件头注明来源与
   补丁编号。`oss-parity` 的清单同步更新（新增直接依赖必须登记）。

## 3. 上游升级流程（每次升版）

| 步骤 | 动作 | 通过标准 |
| --- | --- | --- |
| U1 | 读上游 release notes / diff，列出 API 变更与行为变更 | 形成「影响面清单」（本仓哪些文件/原语） |
| U2 | 在独立分支更新 `gpui-kit` / `gpui` / `gpui_platform` 版本（回退旧后端时才是 `gpui-pre` / `gpui-pre-windows` 三件） | 官方家族同版；`cargo update -p gpui` 锁文件一致 |
| U3 | 官方后端：核对本仓直接使用的 vendor API 调用点并迁移；回退/fork 时重放 `ARGUS-PATCHES.md` | 调用点清单为零或每条有替代；补丁有对应 hunk |
| U4 | `build_gpui.bat check --bins --examples` + `clippy --lib -- -D warnings` + `fmt --check` | 退出码 0 |
| U5 | `build_gpui.bat test --test pure_logic` | 用例数只增不减，全绿 |
| U6 | `node scripts/check-geometry.mjs` ×2 | 八项几何值与升级前一致（或差异有书面裁决） |
| U7 | `scripts/capture-screens.ps1` 63 场景 | 逐张目检差异点，无未登记视觉回归 |
| U8 | 20k/50k 性能采样（`scripts/perf-probe.ps1`） | 首帧/WS/p95 不劣于升级前同数据集 |
| U9 | 更新 `about_data::ENGINE_LABEL` / `TECH_STACK_LABEL` | `pure_logic` 的 manifest 守护通过 |
| U10 | 更新 `ARGUS-PATCHES.md` 与 18ab 台账，提交 | 账本、代码、文档同一 commit |

> `check --all-targets` 在 GPUI 宏展开上会病态变慢（本机历史上 >16min CPU），
> 本地按 `--bins --examples`；CI 的 `gpui-shell` job 同口径（`ci.yml`），不跑 `--all-targets`。

## 4. 安全与依赖响应

- **RustSec / Cargo audit**：发布流水线的 audit job 覆盖五个 `Cargo.lock`（根 / Tauri /
  GPUI / Rune / NSH）并硬拦截；2026-12-15 已将三处 `serde_json` 升到 1.0.157 消除
  RUSTSEC-2026-0649/0650/0659。出现
  RUSTSEC 告警时先判断是否可达（GPUI 壳不使用网络/解析不可信输入的部分可降级），
  可达即升级对应依赖或打 vendor 补丁，48h 内出结论。
- **gpui 上游停更风险**：`gpui-kit` / `gpui` / `gpui_platform` 均为 crates.io 精确锁版，
  `Cargo.lock` 入库；上游停更不影响可构建性；
  风险在 Windows 新系统行为（DWM/输入法/DPI）变化——每季度用最新 Windows
   Insider/正式版跑一次 `check-geometry` + 截图 + UIA 探针。
- **不可用升级的止损**：若新版本在 20k/50k 或 63 截图上出现无法在当批修掉的回归，
  回退 `Cargo.toml` 的 `gpui-kit` / `gpui` 版本 + `Cargo.lock` 到上一 tag（历史情况才需
  恢复 `[patch.crates-io]` 与 vendor），保留升级分支与失败证据，
  在 18ab 登记「暂缓原因 + 复查条件」。

## 5. 版本节奏

- **GPUI 上游升级不跟随每个 patch**：只在上游有本仓需要的修复/能力，或季度安全
  巡检时升级；避免把复刻基线变成移动靶。
- **Argus 基线变更**：`docs/18o §2.3` 的组件几何/材质/动效以 Argus 源码为准；
  Argus 仍锁 `gpui-kit 0.12.0` / vendor `gpui-pre 0.3.15`；本仓 2026-12-15 已按用户
  要求先切 `gpui-kit 1.0.0` + 官方 `gpui 0.3.0`，Argus 升级后先 diff 其 `frontend/`
  与上游 API，再决定是否跟随。几何与静态样式基准不变，动效中不可应用层等价项按 §1 表登记。
- **发布版本**：GPUI 壳与 Tauri 壳共用 `apps/desktop-tauri/package.json` 版本；
  `pnpm bump` 同步清单（当前 8 处）与 4 个 lock（含 GPUI），不需要单独改。

## 6. 回滚与取证

- 每个 GPUI 版本 tag 必须能复现：`Cargo.lock` 入库，构建脚本与
  `build_gpui.bat` 入库；不依赖本机缓存。
- 升级失败时保留：上游 diff、补丁冲突文件、失败截图/日志（`docs/screenshots/`
  本机 gitignore）、性能采样原始行；文字结论进 18ab，不把大文件入库。
- 回滚只回退 `gpui-kit` / `gpui` 版本与 `Cargo.lock`（只有回退到 0.13 及以下才恢复
  `[patch.crates-io]` 的 vendor 补丁），不动业务代码；回滚后必须重跑 U4–U9。
