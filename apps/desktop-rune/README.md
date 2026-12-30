# Orbit · Rune 桌面壳

用 [Rune](https://github.com/anomalyco/rune) + Rune Kit 实现的 Orbit 桌面端。
布局/信息架构取本仓 Tauri 版，组件几何/材质/动效/性能架构以 GPUI 壳（Argus 基线）
为 1:1 参照；业务直连 `crates/orbit-core`，与 Tauri/GPUI 壳共用同一 SQLCipher 库、
主密码元数据、备份与云同步目录。

计划与验收口径：[`docs/19_rune-desktop-plan.md`](../../docs/19_rune-desktop-plan.md)。

## 构建 / 运行

```bash
cd apps/desktop-rune
cargo run                 # 开发运行（1280×832；Windows 默认 GPU/Mica，其它平台 Mica）
cargo --config .cargo/local.toml run  # 离线：把 Rune 补丁到本机 checkout
ORBIT_OPAQUE_WINDOW=1 cargo run   # 强制不透明窗（截图/自动化；未显式 ORBIT_RUNE_GPU=1 时走 CPU 回退）
ORBIT_RUNE_CPU=1 cargo run        # 旧 AMD 驱动回退：opaque + CpuPainter + wheel_glide(false) + spatial off
cargo test                # 无头 Runtime 用例
cargo clippy --all-targets -- -D warnings
cargo build --release --features tooling  # release 含 --snap/--tree/--script 无头工具
```

Rune 固定 `dev` rev（见 `Cargo.toml` 与 docs/19 §5）；Rust 工具链 1.99.1（本目录
`rust-toolchain.toml`）。数据目录与 Tauri 版同标识：release `cn.wait.orbit`，
debug `cn.wait.orbit.dev`，可用 `ORBIT_DATA_DIR=<绝对路径>` 覆盖。

> Rune / Rune Kit 固定在 `Cargo.toml` 的 `dev` rev（当前 `6346b81f`，
> 2026-12-30 最新 dev；该版已退役 wgpu/winit/parley fork，Windows 直连原生
> DX12/Win32 后端，不再需要 `[patch.crates-io]` 的 vendor 补丁）；`Cargo.lock`
> 固定依赖图。本机弱网可用 `.cargo/local.toml` 指向**同一 rev** 的本地
> checkout/worktree（路径不提交）。离线构建时先
> `git -C <rune> worktree add <dir> 6346b81f25e4edb0dd250752346fdb8bce78de80`，再把
> `local.toml` 的 path 指到
> `<dir>/crates/rune` 与 `<dir>/crates/rune-kit`；Windows 上还需复用已有 OpenSSL
> （`OPENSSL_DIR=<...>/openssl-build/install` + `OPENSSL_NO_VENDOR=1`），
> 否则 `openssl-src` 会因 MSYS perl 受限失败；另需把 `TEMP`/`TMP` 指向仓库内
> 绝对路径目录（如 `target/tmp`），否则 MSVC `lib.exe` 会因默认临时目录不可写报 1104。

本地离线开发：复制下面的补丁配置到 `.cargo/local.toml`（已 gitignore），
把 git 依赖指到本机 Rune checkout，然后所有 cargo 命令加
`--config .cargo/local.toml`：

```toml
[patch."https://github.com/anomalyco/rune"]
rune = { path = "<rune>/crates/rune" }
rune-kit = { path = "<rune>/crates/rune-kit" }
```

## 功能面（R58，2026-12-28）

- **上游追新**：Rune / Rune Kit `f4b57769` → 互联网最新 dev `ea6b329c`（2026-12-28 15:22:31 +1100，+1012 提交：`rune-layout`、Windows `dx12-backend` 拆为显式特性并已在 Windows target 依赖启用、直接 GPU 后端、文本/渲染/无障碍/滚动协议修复等）；零 API 适配；关于页/诊断/OSS 版本串 `dev ea6b329c`；三阶段计划落 `docs/71`。
- **功能对齐（GPUI 基准）**：待办页底部悬浮快速添加（32×32 加号，悬停/输入/聚焦/弹层任一触发向左右展开 400×32，提交/Esc 失焦回收，解析 chips 折行，批量条让位）+ 标题组并入页工具行；全局搜索 2.0（全部/任务/项目/评论/标签分类过滤+计数、近 8 条最近搜索落盘、关键词高亮原语、标签本地检索、行内完成/删除、列表查看全部/Ctrl+Enter、Ctrl+1…5 切分类）；命令面板 2.0（47 条命令含新建项目/置顶/侧栏/详情/已完成/搜索/重载/立即同步/8 个设置分区直达/切换密度，子序列模糊匹配+命中高亮，近 5 条最近命令落盘）；详情与批量复制任务（单次异步批处理 + TasksCreated upsert）；界面密度三档（紧凑/标准/宽松，标准档几何不变）+ 外观页「界面与动效」区 + 应用内减少动效三态；连续完成卡今日提示对齐；Logbook 2.0（全部/7/30/90 天 + 项目筛选 + 缓存摘要 + 行尾恢复/删除）。
- **UI 优化**：搜索防抖等待态加载骨架（相位呼吸）、列表标题关键词高亮、窄窗详情覆盖（内容宽不足 600pt 时覆盖右侧不挤压列表，宽窗仍并排）；`rune-style-audit` 61→**68/68**。
- **性能优化**：标签反查索引（`snapshot_gen` 缓存、候选 O(K) 裁剪保序）+ 快速添加 chips 单条 Rc 缓存（输入/工具/视图/取消/快照/今日口径失效）。
- **验证**：`cargo test --lib` **281 passed ×2**；`cargo fmt -- --check` / `cargo check --all-targets --features tooling` / `cargo clippy --all-targets --features tooling -- -D warnings` 0；`RUNE_PARITY_OK` / `UI_ENTRY_PARITY_OK` / `RUNE_STYLE_AUDIT_OK（68/68）` / `audit-unbounded --gate` 0 / `oss-parity --gate` / `VERSION_SYNC_OK 0.1.5` / `RUNE_GATE_OK（20 项）`；`perf_interact` 20k update p95 idle 0.124 / tapBoard 5.576 / tapList 3.911 / openTask 3.345 / scroll 3.436ms（已回写基线，阈值未放宽）；生产 release `orbit-rune.exe` **56,662,528 B**（sha256 `89afc1d45a7cc2e4…`）+ NSIS **18,606,069 B**；`present_probe` 受限会话读数按阈值不放宽保留原基线（边界见 docs/71 §5.3）；`cross-shell-geometry` 因并发 GPUI Arke 迁移与脚本基线漂移失败（Rune 侧几何未变，边界见 `docs/71 §5.3`）。

## 功能面（R54，2026-12-22）

- **上游追新**：Rune / Rune Kit `4093099add` → 互联网最新 dev `f4b57769`（2026-12-22 12:20 +1100，+102 提交：GPU/DX12/Vulkan 提交与 PSO 缓存、render-fx 模糊/drop-shadow uniform 打包、SVG FilterGraph/tight-bbox 复用、paint glyph 索引、BlurAtlas 顶点流 GPU slab、PNG/JPEG/WebP/AVIF/GIF/APNG 流式解码、a11y RootWebArea/scroll 焦点重定向/UIA Link 与 live-document range 修复、flex min-size 布局修复、text/font 形状缓存、input/focus 修复）；零 API 适配；关于页/诊断版本串 `dev f4b57769`；三阶段计划落 `docs/39`。
- **功能对齐（Tauri 基准）**：新建抽屉/任务右键/详情项目候选取消 30/40/200 截断改全量活跃项目；项目右键删除进入编辑器二次确认、子项目父级取右键项目；快捷键帮助抽 `SHORTCUT_GROUPS` 单一数据源（全局/任务列表/任务详情）并同步设置分区；`parse_hex` 统一 sRGB 解析；`task_mut` 乐观更新推进代际刷新今日条/关联索引/最近任务；提醒首轮跳过陈旧项并写通知历史；CSV 导入按成功预览门控并保留失败/逐行说明；备份恢复保持恢复中态 + schema 强制确认；日历月/周/年/议程日期口径切换；统计优先级含 0 档与完成数；搜索错误态与命令面板视图切换。
- **UI 优化**：设置行/字段/动作行与快捷键手册大字号自适应；月历格高随字号缩放、容量不足允许 0 并保留 `+N` 行；日期选择器卡宽/日期格/时分输入缩放与按钮 `min_h`；折叠过渡离页清理、reduced-motion 下定位高亮/图标 hover 不请求帧；`rune-style-audit` 扩至 **54/54**。
- **性能优化**：分组折叠缓存 `flat_rows` 走 O(n) 快路径并同步键盘行索引；时间轴按本地日分桶缓存（拖拽预览保留 flat 路径）；年视图右栏任务总数随缓存携带；同步加密状态缓存（渲染帧零锁零读盘）；设置搜索命中改 `Rc` + 动态目录代次（零逐帧克隆/哈希）。
- **验证**：`cargo test --lib` **266 passed ×2**；`cargo fmt --check` / `cargo check --all-targets --features tooling` / `cargo clippy --all-targets --features tooling -- -D warnings` 0；八门禁 ×2 全绿（`RUNE_PARITY_OK` 127/34/12、`UI_ENTRY_PARITY_OK`、`CROSS_SHELL_GEOMETRY_OK`、`RUNE_STYLE_AUDIT_OK（54/54）`、`audit-unbounded --gate` 0、`oss-parity --gate`、`VERSION_SYNC_OK 0.1.5`、`RUNE_GATE_OK（20 项）`）；生产 release `orbit-rune.exe` **79,861,248 B**（sha256 前 16 `21f87f5e2b96e829`），`perf_probe.py` 真窗启动两跑成功（2510ms/90ms，WS 155.4/153.1MB；受限会话 AUMID 错误码 5 空闲读数不作门禁，见 `docs/39 §五`）。

## 功能面（R53，2026-12-22）

- **上游追新**：Rune / Rune Kit `c5cfdca44d` → `c43facd477` → 终验前再追新至互联网最新 dev `4093099add`（2026-12-22 05:09 +1100：SVG 渐变/ICC LUT/BlurAtlas/AAC 解码等性能优化）；零 API 适配；`Cargo.lock` 补 `rune-text-types` 依赖；关于页/诊断/README 版本与构建说明同步；三阶段计划落 `docs/38`。
- **功能对齐（Tauri 基准）**：云端孤儿附件逐项勾选（全选/取消全选、已选汇总、5s 冷静期、选中/全部删除 hash+epoch CAS、stale/部分失败文案、删后自动重扫）；字体族设置跨壳对齐（`Prefs.font_family` + 共享镜像往返、外观页输入/应用/清除、`theme::set_font_family` 经 `Family::intern` 接管默认 sans 槽）；DEV-only 测试数据区（300/1,200/5,000 规模、两步确认、release 无入口）；表格排序方向/分组折叠/项目折叠/字体族持久化回归。
- **UI 优化**：云端孤儿行 hover/tooltip 与长文件名截断；900×600 × 字号档 0/2/4 × 全视图/页面/13 设置分区零横向 Escape（夹具覆盖新行）；`rune-style-audit` 42→**48/48**。
- **性能优化**：字体族热路径无锁（原子 Acquire/Release 缓存 interned 家族）；设置搜索命中缓存（查询串+动态来源指纹，单条有界，切分区/清搜索释放），搜索页每帧不再重建动态目录。
- **验证**：`cargo test --lib` **245 passed ×2**（最终 pin `4093099a`）；`cargo fmt -p orbit-rune -- --check` / check / clippy（含 tooling）0；八门禁全绿（`RUNE_PARITY_OK` 共享 127 / Tauri 34 / Rune 12；`UI_ENTRY_PARITY_OK`；`CROSS_SHELL_GEOMETRY_OK`；`RUNE_STYLE_AUDIT_OK（48/48）`；`audit-unbounded --gate` 0；`oss-parity --gate`；`VERSION_SYNC_OK 0.1.5`；`RUNE_GATE_OK（20 项）`）；生产 release `orbit-rune.exe` **79,917,568 B**（sha256 前 16 `61f5ef0c7763481a`），`perf_probe.py` 真窗启动两跑成功；边界见 `docs/38 §五`。

## 功能面（R51，2026-12-21）

- **四框架复评**：`docs/35` 更新 R50 证据并重算总分 **GPUI 87.50 > Rune 84.50 > Tauri 84.20（参考）> NSH 78.00**；Rune UI/功能全对齐计划全部落地。
- **UI 对齐/超出**：四象限展示名/Ⅰ-Ⅳ 罗马徽标/顶缘色带/象限色标题；统计页空库页面级空态；今日条「每日容量 + 480 占位 + min + tooltip」；全局搜索项目色；关于页更新「复制下载链接」；损坏偏好 `.corrupt-*` 隔离。
- **交互/无障碍**：8 套 Kit 按亮暗×高对比×Mica×字号解析并随字号/字重切换重建；输入 elevation 清空；减少动效 fold 即时落定 + spinner 冻结；附件预览 modal_trap；分段 radiogroup/radio/focus_group；导航 Current::Page；默认主题预设恢复跟随系统。
- **功能/安全**：批量条状态流转/我的一天动态增删/项目尾序撤销/项目菜单锚点修复；归档项目取消归档；同步提示去重 + 完成刷新设置/账本/云备份 + 后台失败 toast + 同步卡内进度取消；日历滚轮翻页/`+N` 当天任务浮层/年视图日期跳转；日期选择器农历/节气/休班；提醒相对截止档；批量删除确认；规划今天撤销；Esc 退出多选；通知历史 100 条。
- **门禁/验证**：`rune-gate` 修复 `--record-*` cwd 路径 + 100k 基线（`RUNE_GATE_OK（20 项）`）；`cargo test --lib` **228 passed ×2**；fmt/check/clippy（含 tooling）0；八门禁全绿；边界见 `docs/19 §63.5`。

## 功能面（R50，2026-12-20）

- **外观主题预设**：默认墨色 + Tauri 同款 5 套（黑曜石/深海/暮光/翡翠夜/日光，同 id/亮暗/强调色），
  外观页两行三列色板卡片（色板预览/选中态/即时生效），`theme_preset` 落盘 `rune_settings.json`；
  切亮暗模式或自定义主题与预设互斥（`set_theme_mode` / `apply_custom_theme`）。
- **回收站 3s 时停**：`DangerConfirm.hold_seconds`（默认 5s）；清空回收站/清理过期改 3 秒冷静期弹层
  （后果文案 + 倒计时禁用确认），清空仍保留 5s 撤销；危险弹层正文自动换行（长文案不裁切）；移除
  `trash_confirm`/`trash_purge_expired_confirm` 两段点击态。
- **GPU/Mica 默认恢复**：AMD 驱动 32.0.31007.5012 复验 GPU/Mica 20k idle 0.0、WS 123.1–125.2MB、
  private 90.9–92.9MB、暖启 62–86ms；Windows 真窗默认恢复透明/Mica + GPU（保留 wheel_glide 与
  `RUNE_SPATIAL_NODES` 新默认）；旧驱动可设 `ORBIT_RUNE_CPU=1` 回退 opaque + CpuPainter +
  `wheel_glide(false)` + spatial off，`ORBIT_OPAQUE_WINDOW=1` 仍用于无 Mica 自动化。
- **>100k 键集分页**：core 新增 `TaskSortKey::Updated`（`updated_at DESC, id DESC`）与
  `list_todo_tasks_page_with_description`；Rune 首屏快照改 1000/页键集循环，硬上限 100k→200k 并保留
  截断提示；实测 100001 条 `verify_snapshot` → `truncated=false`。
- **探针/门禁**：`rune-gate` 增 present 趋势段（p50/p95/max 硬上界 16.7/33.4/120，`--record-present`；
  `RUNE_GATE_OK（17 项）`）；新增 `.github/workflows/rune-probes.yml`（schedule+dispatch 跑
  HeadlessStepper `perf_interact`）；`cross-shell-geometry` 增圆角 4/字阶 4/色板 6 token 断言；
  Rune 单测增 900×600 表格横向滚动用例（卡片 ≥1020）。
- **验证**：fmt/check/clippy（含 tooling）0；`cargo test --lib` **214 passed ×2**；八门禁全绿；
  生产 release **78,930,432 B（75.27MiB，sha 前 16 `0fa1aa6471f2de61`）**；NSIS
  `Orbit-Rune_0.1.4_x64-setup.exe` **20,809,649 B（19.85MiB，sha 前 16 `fe3954ac9b9f9169`）**
  （`SetCompressorDictSize 64`）；tooling release 84,754,944 B；GPU/Mica 真窗 20k 86ms/125.2MB/
  private 92.9/idle 0、50k 65ms/158.9MB、100k 62ms/193.0MB；CPU 回退 20k 96.4MB/61.5MB/idle 0；
  `perf_interact` 干净 run6/7 上界 idle 0.06/tapBoard 7.981/tapList 6.349/scroll 4.582/openTask
  5.058ms；`present_probe` 上界 p50 10.453/p95 26.692/max 59.4ms；截图 `r50-*` 目检见
  [`docs/19 §62`](../../docs/19_rune-desktop-plan.md)。

## 功能面（R49，2026-12-20）

- **上游追新 c5cfdca44d（2026-12-20 14:42 +1100 dev HEAD）**：Rune / Rune Kit `b8a1011e57` →
  `c5cfdca44d`（+27 提交：paint/layout/text 热路径、SpatialNode 纯滚动作用域/LiveRect/等待轨吸收、
  BankStamp/动画 prop 掩码、idle shadow trim 后 compact glyph 状态修复、web_focus 模态保焦、
  LatchOp::Pulse 进场续播、macOS 预编译管线/系统强调色、Linux 高分辨滚轮、Markdown 纯 LTR
  跳过 BiDi 隔离符）；零 API 适配；关于页开源组件 `dev c5cfdca4`；复核 CPU painter 仍跳过
  localized/tile scroll（Windows CPU 真窗保留 `RUNE_SPATIAL_NODES=0`，GPU/无头保持新默认）。
- **功能/UX 对齐 Tauri**：保存筛选器四个日期字段（截止起/截止止/创建起/完成起）改日期选择弹层
  （仅日期、隐藏时分、写回 `YYYY-MM-DD`、有值显示清除钮、与截止快捷档互斥）；项目/标签候选
  「任意」清空、项目全量不截前 20、chip 自动折行；热力图月份刻度（`heatmap_month_labels`
  月首所在列「M月」+ 最小 4 列距，随格阵横滚）。
- **交互/无障碍/系统**：系统减少动效停播自定义图标 hover 微动效（Rune 动效由 runtime 即时落定）；
  系统提高对比度强化描边/控件/文字对比（色相与几何不动）；系统文本缩放 × 字号档收敛 0.75–1.6；
  `ambient_fps(60)` + `unfocused_fps(30)`（参考 opencode）。
- **性能/内存**：特性裁剪（`rune` `default-features=false` 显式特性、`rune-kit` 仅 `menu`）；
  `TaskRef` 瘦身（状态/截止文案 `Arc` 共享、纯小写标题不存副本、描述关键词命中按需计算）；
  列表行/分组头/看板卡片 `rune::memo` 记忆化；`perf_interact` 探针补 memo/paint 计数与
  `ORBIT_PERF_DUMP` 逐帧 dump。
- **验证**：fmt/check/clippy（含 tooling）0；`cargo test --lib` **209 passed ×2**；八门禁全绿
  （`RUNE_GATE_OK（14 项）`，阈值收紧：20k WS 130 / 50k 180 / private 100 / exe 80 / 交互 8ms）；
  正式无 tooling release **78,811,648 B**（75.2MiB，sha256 前 16 `4e46cfd95afee226`）；
  tooling release 84,609,536 B；真窗生产 exe 空库 68.7/32.5MB、20k 暖启 **65ms** / WS **93.8MB** /
  private 59.0MB / idle 0、50k 169ms / 120.4MB、100k 164.7MB、GPU 逃生 138.4MB / idle 0.0；
  `perf_interact` 干净窗口两跑上界 idle 0.101 / tapBoard **5.771** / tapList **6.074** /
  scroll 3.766 / openTask 4.383ms；`present_probe` 20k 复跑 p50 8.32 / p95 20.14ms、demo
  p50 8.97 / p95 16.42ms；截图 `r49-*` 目检见 [`docs/19 §61`](../../docs/19_rune-desktop-plan.md)。

## 功能面（R48，2026-12-20）

- **上游追新 b8a1011e57（2026-12-20 dev HEAD）**：Rune / Rune Kit `a2c59a47` → `b8a1011e57`
  （+13 提交：空间节点默认启用、O(dirty) damage/精确 ScrollBlit、嵌套虚拟列表暖拼接、
  SplitView 弹层层次、procwatch 分片计数、Linux/Android 修复）；零 API 适配；关于页开源组件
  版本 `dev b8a1011e`；Windows CpuPainter 真窗在 `main.rs` 最早阶段显式设 `RUNE_SPATIAL_NODES=0`
  以保住 localized/tile scroll 快路径，GPU/无头/`ORBIT_RUNE_GPU=1` 保持上游新默认。
- **功能缺口清零（Tauri 基准）**：非列表四视图底部复用同款快速添加栏；自动备份补齐每小时分钟 /
  每周星期 / 每月日期 / 每年月份+日期；提醒推迟以 `max(remind_at, now)` 为锚（站内卡+系统通知同源）
  并逐条展示到期站内提醒 + 详情打开时非相关 db-change 刷新详情；每日容量预算输入即时落盘；
  关联候选排除已关联；回收站显示剩余天数/即将清除、永久档禁用清理过期、进入复位二次确认并用
  `trash_gen` 刷新虚拟行；通知类型文案对齐 Tauri（含每日摘要）/历史 100 条/摘要点击唤起主窗；
  关于页数据库模式实时展示；侧栏项目行待回顾徽标；已保存筛选器截止窗口扩 1/3/7/14/30/90 天 +
  仅逾期；主题编辑器任意 HEX 色值输入；快捷键 `Ctrl+Shift+M` 多选；评论改多行 `TextArea`
  （Enter 换行 / Ctrl+Enter 提交）；热力图逐格日期/完成数 tooltip + 星期行标 + 少/多图例。
- **UI / 交互 / 布局**：设置侧导航独立滚动（900×600 全条目可达）；规划今天弹层单滚动区 +
  视口自适应高度；日历响应式（窄窗头部折行/右栏按宽隐藏/年视图 2 列/时间轴横向滚动+实测视口高/
  窄日格隐农历副标）；全模态键盘门控 + palette/search 短路；状态栏窄窗隐藏装饰文案且撤销块可收缩；
  侧栏有效宽统一标题栏/列表/表格/日历/统计；指标卡大字号收缩；看板列 Rc 共享 + 缓存键补
  `snapshot_gen`；分诊/日历右栏 O(1)；48 处交互角色补 focusable + Tab 可达 + focus ring +
  reduced transparency；虚拟列表 overscan 收紧至 0.75/0.35。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **204 passed ×2**；八门禁全绿；正式无 tooling
  release **80,986,112 B**（sha256 前 16 `124dbeef388dedaf` = 77.2MiB）；20k 86/94ms /
  WS 133.3–133.5MB / private 121.7MB / idle 0；50k 110/83ms / WS 173.6–176.4MB / idle 0；
  100k 93ms / WS 220.3MB / idle 0；GPU 逃生 20k 403ms / WS 191.0MB / idle 1.453s/5s
  （维持 CpuPainter 默认）；`perf_interact` 上界 idle 0.246 / tapBoard 12.9 / tapList 13.062 /
  scroll 6.167 / openTask 7.475ms；`present_probe` p50 16.99 / p95 26.64ms；截图 `r48-*` 目检见
  [`docs/19 §60`](../../docs/19_rune-desktop-plan.md)。

## 功能面（R47，2026-12-20）

- **上游追新 a2c59a47（2026-12-20 dev HEAD）**：Rune / Rune Kit `4c426d10` → `a2c59a47`
  （+16 提交：EG1-PR5 空间节点裁剪窗口、平滑纯滚动、虚拟化离屏非输入控件保焦、
  空间偏移绘制/命中几何一致、a11y 增量几何）；零 API 适配；`Cargo.lock` 依赖图不变；
  关于页开源组件版本 `dev a2c59a47`。
- **侧栏/列表交互**：窄窗自动折叠（Tauri `resolveSidebarCollapsed` 同口径：`<1024` 自动收起，
  手动覆盖优先并持久化）；未分组参与侧栏拖拽排序（默认置顶，前驱项目 `sidebar_ungrouped_after`
  持久化 + 项目可见序重编号落库）；列表/表格 Shift 区间多选（`Mods::SHIFT` + 可见行序锚点扩选）。
- **菜单/标签/诊断**：右键「截止日期」补相对快捷档（一小时后/今天晚些时候 22:00 已过隐藏/
  明天 09:00/下周一 09:00 + 选择日期和时间/清除）；标签管理行内编辑（行内输入 + 保存/取消）；
  诊断云端卡（云端仅推送/云端先拉后推，`service::run_pull_then_push` + `run_push_only_manual`）；
  设置搜索索引补云端存储/云端仅推送/云端先拉后推；`rune-parity` 白名单收敛。
- **UI/布局**：未分组按 Tauri 默认置顶修复 900×600/多项目下被侧栏滚动截断；项目行/未分组
  补 tooltip；标签行内输入改 grow 容器；外观页侧栏折叠开关与 rail 展开钮统一走手动覆盖口径。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **198 passed ×2**；八门禁全绿；正式无 tooling
  release **80,662,016 B**（sha256 前 16 `41925af5c00a4da7` = 76.9MiB）；20k 暖启 69ms·WS 132.7MB、
  50k 62ms·WS 171.2MB、100k 90ms·WS 216.2MB、idle 0；`ORBIT_RUNE_GPU=1` 20k 78ms·WS 191.5MB·
  idle 4.219s/5s（维持 CpuPainter 默认）；`perf_interact` idle 0.25 / tapBoard 17.78 / tapList 15.18 /
  scroll 5.63 / openTask 7.19ms；`present_probe` p50 16.97 / p95 33.30ms；截图 `r47-*` 目检通过。
  详见 [`docs/19 §59`](../../docs/19_rune-desktop-plan.md)。

## 功能面（R46，2026-12-20）

- **上游追新 4c426d10（2026-12-20 dev HEAD）**：Rune / Rune Kit `9442f6c11` → `4c426d10`
  （+317 提交：虚拟列表即时姿态预算与按需前缀引导、节点/布局内存压缩 136→120→104 B、
  DX12 提交/上传环与 PresentWorker、件级文本补丁、a11y 增量几何、UI 标点 ASCII 快路径等）；
  零 API 适配；`Cargo.lock` 随新依赖图更新（`rune-brotli` 退役、`rune-wgsl-gpu` 新增）；
  关于页开源组件版本同步 `dev 4c426d10`。
- **新建/快速添加**：新建抽屉与快速添加「提醒」菜单新增「选择日期和时间…」自定义时刻
  （`DateTarget::CreateReminder/QaReminder` 写回与清除）；快速添加输入非空时出现可点「添加」钮；
  新建抽屉标签区内联新建标签（同名直接勾选，新标签落库回填并自动勾选）。
- **确认与恢复预览**：新增普通二次确认弹层（断开同步、明文导出 JSON/CSV 风险告知，取消零写入）；
  恢复确认区补齐表计数 chips（固定业务表序/过滤 0 值/未知表尾随）与前 10 条任务样例
  （状态/截止/优先级/项目/墓碑）。
- **设置长尾**：设置数据装载节假日缓存全量，日历分区新增缓存概览与按年倒序分组（单年「更新」）；
  诊断本地未使用附件扫描后默认全选、逐项勾选（截前 20 项）、确认删除仅删勾选项，全不选时动作退「全选」。
- **日历长尾**：月/周右栏升级为可见范围聚合虚拟列表（日头+任务行，选中日高亮、点日头定位、空态占位）；
  周视图任务跨列拖拽改期（按真实列宽吸附）与空白列右键新建；时间轴重叠块分配泳道并排显示、
  今天列画当前时间线、无块时显示空态提示。
- **侧栏/筛选/列表长尾**：侧栏「已归档」项目组默认折叠（计数胶囊 + chevron）点击展开；筛选器行
  内编辑入口；筛选器截止快捷档与自定义截止起止区间互斥（UI 清空 + 保存构造兜底）；列表行关联标记
  升级为 LINK + 数量徽标（快照 `relation_counts` 投影，详情 patch/删除同步维护）。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **191 passed ×2**；八门禁 0；正式 release
  **80,151,040 B**（sha256 前 16 `e78832abdbc1c9f1` = 76.4MiB）；20k 暖启 145ms·WS 132.3MB·private 120.9MB、
  50k 67ms·WS 170.8MB、100k 60ms·WS 215.8MB、idle 0；`ORBIT_RUNE_GPU=1` 20k 81ms·WS 228.6MB·idle 4.766s/5s
  （维持 CpuPainter opaque 默认 + GPU 逃生）；`perf_interact` 20k 两次取上界 idle 0.22 / tapBoard 15.67 /
  tapList 14.84 / scroll 6.49 / openTask 6.27ms；截图 `r46-*` 6 张目检。NSIS 因本机缺 `makensis` 未重打（沿用 18.6MB）。
  详见 [`docs/19 §58`](../../docs/19_rune-desktop-plan.md)。

## 功能面（R45，2026-12-19）

- **上游追新 9442f6c11（最新 dev）**：Rune / Rune Kit `79686255` → `9442f6c11`（+40 提交：
  DX12 资源/导出句柄 Arc 合并、文本布局与 ASCII 跳过、排序统一 `rune_core::sort`、FxHash
  热路径、rune-kit `ButtonSkin` 图标 hover/pressed 态）；零 API 适配；`Cargo.lock` 61 个
  rune git 源一致（新增 `rune-alloc` 依赖边）。
- **版本账本**：关于页「开源许可/开源组件」Rune/Rune Kit 版本 `dev 2f4529ff` → `dev 9442f6c1`，
  新增防漂移单测校验 Cargo.toml rev。
- **设置动态检索**：设置搜索索引动态行（诊断数据表/日志文件、本地与云端备份、模板名、OSS
  组件、更新日志版本），结果页按动态说明/图标渲染；点击命中自动切关于页签并定位高亮行。
- **最小窗/高 DPI 布局收口**：全表面溢出断言扩为 1280×832 / 900×600 × 1.0/1.5/1.75 七组
  （含详情展开）零 Escape；表格/列表卡窄窗横向滚动（`TABLE_MIN_WIDTH=1020` /
  `LIST_CARD_MIN_WIDTH=600`）；日历月/周/年/时间轴、统计指标卡自适应与热力图横滚、矩阵与
  设置条件行 flex 收缩修复。
- **Tauri 功能对齐**：看板分组含已完成任务 + 状态/优先级/截止/项目/标签固定列与空列
  （优先级 P5→P0、状态「待办」）；列表首次默认隐藏已完成，`hide_completed=false` 时今天/
  近7天/收藏/我的一天含完成行、非手动排序完成沉尾；快速添加项目视图默认归属当前项目
  （显式「未分组」不回落）；同步密钥不匹配跳转设置→同步恢复面板、测试连接带 `session_token`
  （留空沿用已存）；列表 Space 激活当前行；新建抽屉开始日期默认今天；修复同步恢复文案空格。
- **验证**：fmt/check/clippy 0；`cargo test --lib` **179 passed ×2**；八门禁 0；正式 release
  **76,943,360 B**（sha256 前 16 `e694c8b1ae2a37ad` = 73.4MiB）；20k 暖启 171ms·WS 122.8MB、
  50k 125ms·WS 167.8MB、100k 167ms·WS 227.9MB、idle 0；`perf_interact` 20k（overscan 收紧后）：
  idle 0.160 / tapBoard 18.820 / tapList 14.010 / scroll 5.770 / openTask 5.930ms；`present_probe`
  demo 24 样本 p50 16.25 / p95 46.35ms；截图 `r45-*` 15 张目检。Windows GPU 逃生路径复测仍高
  （idle 1.359s/5s·WS 289.4MB），维持 CpuPainter 默认。NSIS 因本机缺 `makensis` 未重打（沿用 18.6MB）。
  详见 [`docs/19 §55.4`](../../docs/19_rune-desktop-plan.md)。

## 功能面（R44，2026-12-19）

- **上游追新 79686255（最新 dev）**：Rune / Rune Kit `78e03cdc` → `0211f940`（+139）→ `1e27d303`（+17）→ `79686255`
  （+27，2026-12-19 收口 dev HEAD，共 +183 提交）；零 API 适配；`Cargo.lock` 61 个 rune git 源离线重生成。新 API：
  `press_group`/`press_scale_xy`、`focus_group_memory`、wheel policy、`animated_height_auto`、
  Table 单列 resize、`virtual_keep_mounted_up_to`、`Runtime::overflow_warnings`。
- **开关按压 17×14**：轨道 `press_group()` + 拇指 `group_press_scale_xy(17/14, 1.0)` 与 hover
  `group_scale(14/12)` 相乘，达成 12→14→17×14（关闭 rune-kit 开关硬编码一项）；新增四态无头用例。
- **布局溢出收口**：新增 `all_surfaces_have_no_overflow_escapes`（亮/暗 × 5 视图 × 日历五档 ×
  5 页 × 设置 13 分区，首轮 772 处 Escape → 0）；修复侧栏行 margin 4pt、按钮底缘 3pt、标题栏
  搜索 17/68pt、月历日格长标题 200pt、时间轴拇指出裁剪区、年视图右栏虚拟列表缺滚动视口。
- **时间轴体验**：固定日期表头（不再随 24h 网格滚走）+ 列宽按可用宽自适应（两周/900 最小窗不裁列），
  拖拽换算用当帧列宽。
- **渲染路径**：最终 release 79686255 在 AMD RX 6600 XT 上 GPU 透明/Mica 20k 4.9–5.2s/5s·WS 273.5MB
  （1e27d303 debug opaque 20k 3.5/1.4s/5s·WS 443.3MB）；默认维持 CpuPainter opaque（0 CPU·~123–125MB），
  新增 `ORBIT_RUNE_GPU=1` 逃生开关（非 AMD/上游修复后可试 GPU）。
- **样式门禁**：`perf-metrics/rune-style-audit.mjs`（28 项：Apple 色板/同心圆角/字阶/几何/禁旧蓝/
  card 阴影/分段对比色/开关按压）已接入 CI perf-gate。
- **验证**：fmt/clippy 0；`cargo test --lib` **172 passed ×2**；八门禁 0；正式 release
  **77,067,776 B**（sha256 前 16 `1d5a4aefe2ef0be9`）；20k 暖启 89/115ms·WS 124.8MB、
  50k 暖启 61/71ms·WS 170.6MB、100k（100000 行不截断）启动 62/69ms·WS 216.2–216.7MB、
  idle 0；`perf_interact` 20k（tooling 1e27d303）：idle 0.239 / tapBoard 15.522 / tapList 15.472 / scroll 9.456 /
  openTask 7.481ms；截图 `r44-*` 22 张目检。NSIS 因本机缺 `makensis` 未重打（沿用 18.6MB）。

## 功能面（R42，2026-12-18）

- **上游追新 78e03cdc（最新 dev）**：Rune / Rune Kit 由 `6a1c02300` 追到 `78e03cdc`
  （+543 提交：rune-el、COLR v0/v1 字体、popup native_shadow/透明 shadow_insets、滚动/虚拟列表
  clamp、UIA/IME/文本缓存等修复）；零 API 适配；`Cargo.lock` 重新离线生成（61 个 rune git 源 +
  22 个传递 crate 版本刷新）。
- **Apple 风格收口（修复上一轮遗留真缺陷）**：分段控件选中文字改用 `on_accent`（原 `ink`
  与胶囊同色整段不可见）、页面视图段选中图标同改 `on_accent` 且胶囊化；`Palette` 的
  `over/composite/mix` 改 sRGB 空间合成，暗色卡片由 `#4d4d4e` 灰块纠正为 `#202124`；
  复选框/键帽同心 6 圆角（`RADIUS_INNER`）；主/次/幽灵按钮与空态 CTA 胶囊化 + semibold；
  危险确认按钮改浅灰底 ember 字（不再红底白字）；标题栏搜索胶囊；kit 圆角同步
  `md=14/lg=26/xl=26/field=12/popup_row=14`；12~56px 文本行高补齐（指标卡随字号档伸缩）；
  `card()` 阴影改纯黑（暗色不再白晕）。
- **布局瑕疵修复**：日历月格按格高与字号档动态计算可显示任务行数（`month_chip_capacity`），
  12px 注字号下不再把「+N 条」裁出格底；表格列宽/表头重排：排序摘要移入首列、列显隐改紧凑
  胶囊芯片（「列」+6 键、描边/底区分列标题）、`TITLE_COL_WIDTH=280`、表体行补列分隔占位，
  表头与数据列逐列共线且 1280 宽不再溢出。
- **Windows 真窗口渲染回退（最新 Rune DX12/AMD 驱动兼容）**：定位到最新 Rune 真实窗口 GPU
  路径（Mica/透明窗或 opaque sRGB 合成）在当前 AMD 驱动上使 `amdxc64.dll` 着色器编译线程
  常驻 100% CPU 且 GPU 常驻内存 ~250MB；Windows 真窗口默认改走 Rune 官方 `CpuPainter`
  （opaque + `cpu_first(Only)` + `wheel_glide(false)`），空闲 0 CPU、内存 123MB；无头
  截图/脚本（`--snap/--tree/--script/--plan/--window-script` 等）保留 GPU 离屏/脚本路径；
  macOS/Linux 保留 GPU/Mica 路径（未在本机实机复验）。真实窗口人工验证：切视图
  （看板/四象限/列表）、全部任务、滚轮列表滚动、点行开详情（Markdown 渲染）全部正常。
- **验证**：`cargo fmt --check` / `cargo check --all-targets` / `cargo clippy --all-targets -D warnings` 0；
  `cargo test --lib` **170 passed ×2**（新增分段文字对比色、文本行高、暗色 sRGB 卡片、kit 圆角、
  月历容量 5 条用例）；七门禁 0；正式 release 77,017,088 B（sha256 前 16
  `f1de0a8d8ca714cf`）；20k warm 启动 192/195ms（首跑 2616ms 冷扫离群）、WS 122.4–122.7MB、
  private 112.5–113.1MB、idle 0.0×3；50k 启动 77/118/128ms、WS 153.1–160.6MB、private
  144.5–151.3MB、idle 0.0×3（`baselines.json#rune` 已回写）；`perf_interact` 20k update p95：
  idle 0.299 / tapBoard 11.5 / tapList 17.4 / scroll 9.6 / openTask 12.1ms；截图 `r43-*` 覆盖浅/暗列表、
  看板/日历/表格/统计/详情/设置三页。NSIS 安装包因本机缺 `makensis` 未重打（沿用 R40
  产物基线 18.6MB，登记 docs/19 §53.3）。

## 功能面（R41，2026-12-17）

- **上游追新 6a1c02300**：Rune / Rune Kit 追到上游最新 dev（+376 提交：`rune-el` 抽取、
  层钩子降级 `register_layer_isolation`、排序统一 `rune_core::sort`、popup native_shadow /
  透明 shadow_insets、锚点 fit 修正、COLR v0/v1 字体），零 API 适配改动。
- **内容区图标一次性 hover 动效**：共用 `widgets::icon_hover_play`（hover 播一次、播完
  自动停、静止零续帧）；`icon_button` / `icon_button_small` 升 State 版按 `icon_pose`
  写姿态矩阵；接入侧栏 rail、详情标题与日期选择/子任务菜单、日历翻页/节假日刷新、
  时间步进、表格/列表/四象限行内收藏与我的一天、行内删除/编辑、toast/预览/批量标签关闭；
  补全工具栏三处未接姿态按钮、页面视图段 5 图标钮与 `window-pin` 触发回调；`Motion::of`
  补 `rail-*` / `detail-*` / `cal-*` / `picker-*` 与动态键族映射。
- **验证**：`cargo test --lib` **165 passed ×2**（新增 hover 动效用例）、fmt /
  clippy --all-targets 0、七门禁 0；正式 release 重建与 20k/50k 性能复采留待下一批
  （`docs/19 §52.3`）。

## 功能面（R40，2026-12-17）

- **节假日账本文案修正**：新增 `logic::holiday_status_text`（对齐 Tauri `holiday-meta.ts`）——
  `last_update_ms <= 0` 显示「尚未成功更新过」而不是把 0 渲染成 `1970-01-01 08:00`；
  `failure_count > 0` 附「连续失败 N 次」；`SettingsData` 补 `holiday_failure_count`，
  设置「日历」上次更新与日历页节假日刷新 tooltip 共用同一文案。
- **图标一次性 hover 动效通用化**：新增 State 版 `nav_row_motion` / `nav_row_motion_ex`
  （Argus `icon_motion` 同表：旋转/摆动/位移/鼓动；hover 触发一次、播完自动停零常驻帧、
  静止回落既有 `group_scale(1.1)`）；侧栏 8 快捷视图、回顾、页脚统计/回收站/设置/关于与
  设置分区轨 13 项全部接入，设置当前分区不触发（Argus `section_rail` 同口径）。
- **20k/50k 性能复采**：正式无 tooling release 复测 20k ×2（启动 84/66ms、WS
  129.4/128.0MB、private 128.3/127.7MB、idle 0.0×2）与 50k 行复制夹具 ×3（暖启 64/85ms、
  WS 161.0–161.7MB、private 160.7–161.4MB、idle 0.0×3；新库首启 2714ms 为杀软冷扫离群）；
  `baselines.json#rune` 同步。
- **验证**：`cargo test --lib` **164 passed ×2**、fmt / clippy --all-targets 0、七门禁 0；
  release 重建 **72,974,336 B**（sha256 前 16 `23a04f56f5c1e51e`）+ NSIS **19,536,399 B**；
  截图 `r40-*` 补齐全视图与设置分区目检（详见 docs/19 §51）。

## 功能面（R39，2026-12-17）

- **上游追新 2f4529ff**：Rune/Rune Kit 由 `ae4d6ab` 追到上游最新 dev（+705 提交），
  移除 `winit`/`sctk-adwaita`/`parley_engine`/`wgpu-hal`/`naga` 五条 patch 与对应
  lock 依赖图（总包数 479，较旧图减少约 2450 行 lock）；零 API 漂移，仅依赖升级。
- **设置条件折叠补齐**：`fold_block` 支持动态键；云端备份区、恢复确认、冲突清空确认、
  安全加密/明文字段组全部接入 300/200ms `ease_move` 折叠动效；`pending_restore_last`
  缓存上一份预览让清空后的折叠收场不瞬灭；新增 2 条无头用例。
- **透明窗栈预留**：新增 `build.rs` 对 Windows 目标传 `/STACK:8388608`；2f4529ff 透明窗
  （Mica/DirectComposition）完整应用启动栈深实测超 1 MiB（默认 PE 预留会在首帧前
  `STATUS_STACK_OVERFLOW`，不透明窗不受影响），8 MiB 按需提交、真实窗口 Mica 稳定。
- **输入到呈现探针**：新增 `scripts/present_probe.py`（真实窗口 `RUNE_PERF=1` + 本地
  OTLP collector + `--window-script`），采集 `rune.input_to_present_ms`。
- **验证**：`cargo check/clippy --all-targets` 0、fmt 0、`cargo test --lib`
  **163 passed ×2**、五门禁 0（详见 docs/19 §50）。

## 功能面（R25，2026-12-16）

- **单任务写局部 patch**：新增 `spawn_task_patch(task_id, fut)`——写成功后只重载该任务
  详情包，走 `Msg::TaskPatched` 局部更新快照任务行与投影（复用 R24
  `Snapshot::patch_from_detail` 与 `recompute_counts`），不再整量 `load_snapshot`。
  覆盖收藏 / 我的一天 / 截止 / 开始 / 优先级 / 更换项目 / 详情文本保存 / 非重复任务
  完成与重开 / 提醒 / 评论 / 单任务标签 / 分诊字段与撤销；详情打开时走
  `Msg::DetailPatched`。重复任务完成仍整量快照（会派生下一期新任务行），删除 / 新建 /
  批量 / 项目 / 恢复等结构性写保持原路径。
- **验证**：`cargo check/clippy --all-targets` 0、fmt 0、`cargo test --lib`
  **151 passed ×2**（沿用 R24 等价性/状态层用例）、五门禁 0。

## 功能面（R24，2026-12-16）

- **详情写局部 patch**：新增 `Snapshot::patch_from_detail`，详情写成功后只重载详情包，
  原地更新快照任务行（19 列）与标签/提醒/附件/未完成子任务/出边关联投影并用
  `recompute_counts` 重算计数；`spawn_detail_write` 走 `Msg::DetailPatched` 局部收敛
  （失败回落整量 reload）。新建标签、子任务转独立任务、状态切完成三类写保留整量快照
  路径。评论/标签/子任务/提醒/附件/关系/开始时长/状态/重复等详情写不再整量重查快照。
- **验证**：`detail_patch_matches_full_snapshot_reload` 逐步覆盖 15 类详情写与全新
  `load_snapshot` 逐字段等价；`detail_patch_updates_snapshot_without_full_reload`
  覆盖状态层代次推进与投影失效；`cargo test --lib` **151 passed ×2**，clippy 0、
  fmt 0、五门禁 0。

## 功能面（R23，2026-12-16）

- **首屏快照描述对齐**：`load_snapshot_with_limit` 改走
  `list_todo_tasks_with_description`（与 GPUI 同口径）——列表行内「有描述」图标、标题
  或描述关键词过滤（大小写不敏感）、详情描述初值重新成立；`TaskRef` 增
  `description_lower`（装载时一次折叠小写）。`rune-parity.mjs` 白名单补
  `list_todo_tasks` / `list_todo_tasks_with_description` 两条覆盖口径。
- **侧栏项目树跨快照复用**：缓存键从 `snapshot_gen` 换成输入指纹（项目集顺序/id/标题/
  颜色/父级 + 每项目未完成计数 + 折叠集 + 归档槽）；仅任务字段变化的快照直接复用旧树，
  计数/改名/折叠变化才重建（`#[cfg(test)] project_tree_builds()` 观察点）。
- **验证**：`cargo test --lib` **149 passed ×2**；clippy 0、fmt 0、五门禁 0；
  截图 `r23-list-descriptions.png`（每 4 条一个的描述图标 ≡ 出现在标题右侧元信息位）。

## 功能面（R22，2026-12-16）

- **看板列虚拟化**：取消每列 60 张硬上限（`MAX_CARDS` 与「还有 N 条」出口），列内改
  `virtual_rows` 可变高窗口化（实测高度按 key 记忆，首帧估算 68px）；同列拖拽排序用
  全量 id 表，列头保留全量计数，kit 垂直滚动条与虚拟窗口并存。
- **评论全量虚拟化**：详情评论不再 30 条分页 / 600 条封顶（删除 `detail_comment_limit`），
  `detail-comments` 走 `virtual_rows`（估算 46px、按评论 id 记忆高度），只构建详情
  视口 ± 两屏内的评论行；`comment_row` 单行构造。
- **无头回归**：`board_virtualizes_large_columns_without_cap`（300 卡：首屏挂载、
  第 300 张不构建、列头计数全量、无上限出口）与
  `detail_comments_virtualize_large_lists`（300 条：近端挂载、远端不构建、无
  `comments-more`）；`cargo test --lib` **146 passed ×2**；截图 `r22-board.png`。

## 功能面（R21，2026-12-15）

- **设置原语行（GPUI/Argus 1:1）**：13 分区全部设置行改为 68px——20px 图标列 + 13px
  标题 + 12px 说明，控件右置（GPUI `ui/settings.rs` 同几何）；标题→图标/说明映射集中在
  `ui/settings.rs::setting_meta`（120+ 项，未知项回落齿轮）；分区卡标题 18px。
- **设置搜索**：设置导航顶部 32px 搜索框（leading 图标 + 清空按钮），移植 Argus
  `section_search` 语义（空白拆分、大小写折叠、İ/ı→i、跨空白紧凑匹配、分区名 + 标题/说明
  全 token 命中）；命中按分区分组为 68px 卡片行，点一行即切分区并定位；空结果给清空入口；
  Esc 清空搜索。
- **深链定位高亮**：`State::locate_setting(section, title)` 用 Argus `located_tint`
  同款 1.8 秒 `(1-t)^3` 缓出（起始满强度强调色底 + 左缘 3px 强调色条）；`poll` 续帧、
  走完自动清空；标题栏同步徽标未配置时直接定位「服务器地址」。
- **字段级错误**：校验失败同时写顶部提示与行内错误（Argus `card_error` 同语义）：备份时刻/
  摘要时间/服务器地址/同步密码/当前·新同步密码/主密码/确认主密码/新密码/开机自启；
  备份路径按当前分区落到「从路径恢复」或「恢复备份」；顶部提示被成功消息替换后行内错误
  自动隐藏。
- **门禁**：`cross-shell-geometry.mjs` 新增 `settings_row=68` 与 `settings_title=18`
  （GPUI/Rune 双壳常量对齐，10 项）。
- **登记未做**：条件块折叠动效（Argus `folding`）、搜索仅索引固定目录项、输入框 boxed 面/
  开关 17×14/菜单 16+gap10 等 vendor patch 边界见 `docs/19` §32.3。

## 功能面（R13，2026-12-13）

- **项目回顾**：项目编辑器可直接开启/关闭回顾周期（周/双周/月/季度），新建项目同一
  表单一次设定；回顾中心不再是死入口。
- **快速新建**：列表视图聚焦底部快加框；看板/日历/表格/矩阵、命令面板、托盘、全局热键
  与页头「更多」统一打开新建抽屉（此前在非列表视图无响应）。
- **子任务树**：多层嵌套按深度缩进；行尾「⋯」菜单支持添加子级、上移一级、转为独立
  任务、删除；底部输入可挂到指定父级。
- **安全交互**：不可逆操作（备份恢复/重置云端/密钥升级/云端孤儿删除）统一 5 秒冷静期
  确认；项目删除有未完成任务拦截 + 5s 撤销窗口；新建抽屉关闭时提示放弃草稿。
- **备份恢复**：原生选择 `.orfullsync/.waitfullsync/.orsync`，选择或手输路径都先预览
  再确认覆盖。
- **外观**：自定义主题（名称/浅深基底/12 色强调色/实时预览/编辑删除），落
  `rune_settings.json`；详情描述悬浮预览（封顶 256 + 0.3–3 秒延迟 + 全量浮层）。
- **同步**：标题栏同步徽标显示阶段文案/百分比，可取消；回收站/项目删除均 5s 撤销。
- **批量**：完成/未完成、收藏/取消收藏、改期（今天/明天/下周一/清除）、优先级、项目、
  标签、删除。
- **其它**：年视图农历年名与初一/春节标记；菜单 Argus 淡入/即时关闭；输入框 32/px10/r4
  字段面；回收站自绘滚动条；表格/四象限/时间轴/统计热路径缓存。

## 功能面（R11，2026-12-13）

- **壳层**：1280×832 / min 900×600、48 标题栏（品牌/搜索/动作/窗控）、184 侧栏
  （rail 48）、32 动作行、31 状态栏；亮/暗 Palette 与 GPUI/Argus 同源。
- **任务**：列表/看板（项目·标签·优先级·截止·状态五维 + 跨列拖拽）/日历（月·周·议程·年，
  农历/节气/节假日）/表格（排序 + 列宽拖拽 + 四列显隐）/矩阵；新建、快速添加、详情编辑、
  勾选、收藏、我的一天、删除撤销、字段级撤销（Ctrl+Z 30 条）、多选批量、右键菜单、
  列表拖拽排序；今日条（今日已达成 + 已排/容量预算三档）。
- **筛选与标签**：状态筛选多选（待办/进行中/已完成连选）；保存筛选器 14 键编辑
  （状态/优先级/截止范围/收藏/项目/标签/日期区间/存在条件）与侧栏一键应用；
  标签管理弹层（新建/改名/改色/删除）。
- **分诊与回顾**：收件箱分诊（指派/今天·明天/清日期/优先级/跳过/删除 + 撤销栈）；
  周回顾三步向导、项目回顾中心「开始回顾」。
- **详情**：标签勾选与新建、子任务、评论、提醒、附件（文件选择/拖入/打开/移除）、
  项目/日期/重复规则、活动流。
- **搜索**：全局搜索（任务/项目/评论分组、键盘上下/回车）；命令面板 25 条动作。
- **设置**：外观/数据/待办/日历/安全/同步/备份/快捷键/模板/冲突记录/通知/诊断/关于
  13 分区；WebDAV/S3 配置与连接测试、同步密钥、定时同步五档间隔/改后即同步/超时、
  手动同步、同步历史；本地/云端备份
  列表与恢复预览、自动备份 6 档调度；冲突恢复/忽略/清空；模板结构化编辑器；
  明文 JSON/CSV、ICS、数据库维护、主密码设置/修改/清除。
- **系统集成**：托盘（显示/退出）、单实例、原生文件对话框、20 秒提醒轮询 + 应用内
  toast、`Alt+Shift+O` 全局快速添加、`notify-rust` 系统通知（完成/推迟/点击打开）；
  自动更新签名链仍由 Tauri 壳承担（docs/19 §6 D2）。

## 功能面（R4 增量，2026-12-11）

- **数据真源**：订阅 core db-change（250ms 合并 + 显式 reload 去重）；自动同步（间隔/
  失败退避/启动先拉后推）与 60s 管家（节假日/回收站 TTL/日志 TTL/每日摘要系统通知）；
  同步密码经 Windows Credential Manager 静默恢复；提醒轮询不再截断；自动备份本地失败
  不再误判成功。
- **壳层/原语**：右键与文本菜单改应用内浮层（Argus 卡面/30 行高/描边/无投影），
  「模板」「更多」接真实菜单；21 处滚动视口 4px 拇指滚动条；单键键帽；tooltip 上方
  弹出；页面 24px 上滑 250ms；右下角 4 条轻提示栈；弹层 modal_trap；标题栏搜索聚焦/
  清空/30% 夹 280–480；侧栏 5px 拖拽并持久化；X 收托盘 + 窗口尺寸恢复；Ctrl+P/K/Z。
- **内容面**：完整新建抽屉（日期/优先级/项目/标签/重复/子任务）；项目树/折叠/归档/
  项目编辑器（含父项目与删除确认）/后代作用域；列表键盘导航；详情状态/开始/时长/
  进度；看板卡片勾选收藏与已完成列；日历芯片拖拽改期；项目回顾中心。
- **登记未做**：docs/19 §14.3（CSV/ICS 导入 UI、周回顾向导/规划今天/分诊、时间轴、
  统计改 core 聚合、AUMID、图标动效/环形 spinner、菜单进出动画等）。

## 功能面（R5 增量，2026-12-11）

- **导入导出**：CSV/ICS 导入（原生打开对话框、循迹/Todoist/滴答/ICS 四档预设、
  前 50 行预览、确认写库）；明文 JSON/CSV、ICS 与同步密钥包走原生保存对话框。
- **通知与同步密钥**：设置「通知」分区最近 50 条通知历史与清空；同步密钥 v1/v2
  方案、改密（v2 失败回滚）、密钥包导出/导入（强制覆盖确认）、v1→v2 升级并 rekey、
  KeyMismatch 恢复面板；主密码启用/清除改进程内重启（旧池丢弃）。
- **任务流程**：周回顾三步向导、规划今天（core 排程预览 + 勾选应用）、分诊
  （未分组逐条指派项目/今天到期/跳过/删除）。
- **日历与详情**：时间轴档（1/3/7/14 天、24h 网格、带时刻任务块）、详情提醒预设、
  结构化重复编辑器、关联任务搜索/双向列表、活动流加载更多。
- **统计与表格**：统计改读 core `stats_api::aggregate`（年份切换），表格补标签与
  开始列（6 列显隐/拖宽），快速添加解析扩展（今晚/下周X/M月D日/时刻/@标签），
  批量优先级与移动项目。
- **系统与偏好**：开机自启（`--hidden`）、视图/表格/日历布局偏好持久化、重复任务
  下一期 toast、错误类型 toast、`logs/orbit.log` 与打开日志目录、关于页发布页入口；
  环形 spinner、`?` 快捷键手册、Ctrl+Tab 循环视图、Shift 区间多选、搜索 150ms 防抖。
- **时间轴滚动**：嵌套 grow 链里 `El::scroll()` 解析为 0 高（a11y 实测），时间轴改
  自绘滚动（定高视口 + 负偏移内容 + on_wheel + 4px 拇指），默认 07:00 起看。
- **边界**：窗口位置恢复（Rune 无公开 getter）、时间轴块拖拽、批量标签、云孤儿清理、
  菜单进出动画等登记于 docs/19 §15.2。

## 功能面（R6 增量，2026-12-12）

- **动效与浮层**：菜单行图标/危险行 + 167ms scale .96 进场；轻提示进 250ms / 出
  167ms；弹层遮罩淡入 + 卡面 scale .96→1；工具栏图标 hover 微缩放；侧栏指示条
  跨行弹簧滑移；标题栏置顶（pin，`set_always_on_top`）。
- **交互**：详情宽度拖拽（280–560 落盘）；时间轴块拖拽改期（跨列 + 15 分钟吸附）
  与拖底边改时长；批量标签（交集基线 + 差异增删）。
- **系统与数据**：窗口位置恢复（`window_placement.json`）；退出前同步（15s 超时
  放行 + 全屏遮罩）；诊断分区云端孤儿附件扫描/删除与孤儿分桶回收。
- **滚动**：清单/表格虚拟行自绘 4px 拇指（可见窗几何 + 拖拽 `scroll_to_y`）。
- **仍登记**：Windows 计划通知（AUMID + 系统 Toast 调度）、分段控件全站滑块
  （Rune 无公开文本测量）、`rune::memo`（实测已达标，负收益）。

## 功能面（R7 增量，2026-12-12）

- **列表/快加**：列头、逾期分组「顺延」、完成进度线；快加日期/提醒/优先级/项目
  四工具 + 可取消解析 chips；详情/新建/快加共用月历+时分选择弹层。
- **描述**：Markdown 预览（标题/列表/任务清单/引用/代码/删除线/链接），点击进编辑。
- **排序筛选**：六档排序 + 升降序 + 状态/优先级/标签快捷筛选；统计热力图按 core
  年度窗口整年铺格。
- **壳层**：tool_face 标题钮、自绘 46×32 窗控、搜索三态、状态栏可点版本/加密语义、
  新建任务右侧 560 全高抽屉、折叠 rail 全入口、跨视图批量条、行内元信息、
  右键菜单补打开/多选/标签/日期。
- **通知**：AUMID 注册 + 退出前 WinRT 计划提醒（未来 24h）+ 启动清理。
- **性能**：虚拟行版本、可见索引缓存、写后双 reload 去重、task_by_id O(1)。
- **登记未做**：字号字重、Toast 动作、设置/日历分段滑块、日历右栏、附件预览、
  提醒相对档（docs/19 §17.4；重复结束条件与 NLP 时长/重复已于 R15 接入）。
  R20 剩余：设置 68 单项卡/输入框 boxed 面/开关非等比按压需 vendor patch 或结构重构，
  看板列虚拟化、评论完整虚拟化、>50k 分页、本地未使用附件勾选 UI 见 docs/19 §31.4。

截图/夹具：
```bash
cargo run --example seed_demo -- --dir <data-dir> --count 40 --reset
ORBIT_DATA_DIR=<data-dir> cargo run -- --snap out.png --size 1280x832 --settle --script script.json
# script: {"events":[{"t":0.2,"type":"tap","key":"view-board"}]}
```

性能 / 可访问性探针（Windows 本机，2026-12-14）：

```powershell
# 20k/50k 启动、WS/private、空闲 CPU（窗口可见后 6s/12s 采样）
python -I scripts/perf_probe.py --exe target/release/orbit-rune.exe `
  --data-dir target/tmp/rune20k --runs 3

# 交互场景（虚拟时钟）：idle/切看板/切列表/滚动/打开详情的帧耗时 p50/p95
ORBIT_DATA_DIR=target/tmp/rune-20k cargo run --release --features tooling `
  --example perf_interact -- --out target/tmp/perf-interact.json
node ../../perf-metrics/rune-gate.mjs --record-interaction target/tmp/perf-interact.json

# 已启动实例的 UIA 复选框 + IME 探针（读屏同源）
powershell -ExecutionPolicy Bypass -File scripts/uia-probe.ps1 -ProcessId <pid>
```

读数回写 `perf-metrics/baselines.json#rune`，由 `node perf-metrics/rune-gate.mjs --gate` 校验。

### 本机构建注意（Windows，非代码问题）

1. **`%TEMP%` 对 cargo 子进程拒写**时，MSVC `lib.exe` 会报
   `LNK1104: 无法打开文件 ...\Temp\lnk{...}.tmp`。把 `TEMP`/`TMP` 指到仓库内目录：
   ```powershell
   $env:TEMP="$PWD\..\..\target\tmp"; $env:TMP=$env:TEMP
   ```
2. **OpenSSL**：`orbit-core` 经 `libsqlite3-sys/bundled-sqlcipher-vendored-openssl`
   编译 SQLCipher。本机若已有同项目构建产物，可复用其 OpenSSL：
   ```powershell
   $env:OPENSSL_DIR="<repo>\target\debug\build\openssl-sys-<hash>\out\openssl-build\install"
   $env:OPENSSL_NO_VENDOR="1"; $env:OPENSSL_STATIC="1"
   ```
   没有现成产物时让 `openssl-src` 自建（需要可用的 Perl/nasm）。
   本机若 Git-for-Windows 的 MSYS `perl` 在受限作业里建共享段失败
   （`NtCreateDirectoryObject ... 0xC0000022`），改用 Strawberry Perl + VS2022
   BuildTools 的 nmake/cl 环境（先 `call VsDevCmd.bat -arch=amd64`，再把
   `C:\Strawberry\perl\bin` 与 `C:\Strawberry\c\bin` 前置到 PATH）；
   `target/cargo-vs.bat` 即此包装（gitignored，仅本机）。
3. `vendor/cc` 是 cc-rs 的最小构建补丁：长路径下追加静态库时把归档名以相对路径
   交给 `lib.exe`（见 `vendor/cc/src/lib.rs` 的 Orbit patch 注释）；不改变业务语义。

## 目录

```text
src/main.rs      窗口装配（1280×832 / min 900×600 / Titlebar 48 / Mica）
src/app.rs       根视图：标题栏 + 侧栏 + 页面区 + 状态栏
src/theme.rs     Palette（亮/暗，Argus 令牌）+ 字体/文本样式
src/state.rs     主题档 / 页面 / 快捷视图等 UI 状态
src/service.rs   orbit-core 数据服务（快照/CRUD/同步/备份/提醒轮询）
src/settings.rs  rune_settings.json（设备 ID/主题/日历等壳层偏好）
src/ui/          设计 token / lucide 图标 / 原语 / 壳层控件
src/views/       列表 / 表格 / 看板 / 日历 / 详情 / 设置 / 统计 / 回收站
```

## 功能面（R8 增量，2026-12-12）

- **外观**：字号五档（0.875–1.375 全局缩放）、字重五档（300–700，仅裸文字跟随，
  显式 MEDIUM/SEMIBOLD 保持绝对值），设置页即时生效并落盘 `rune_settings.json`；
  分段控件统一 Argus 浮起滑块（按 `rune::text::measure` 量宽、250ms 弹簧），设置 5 处、
  日历档、导入预设、重复模式、提醒间隔全部同源。
- **提醒**：轻提示带标题与动作（查看任务 / 推迟 10·30 分钟 / 1 小时，删旧建新沿用持续
  提醒属性）；详情提醒行内编辑（时间 + 持续提醒开关 + 1/5/10/15/30/60 分钟档）；
  相对截止档（结束时 / 当天 09:00 / 前 1h·30m·15m，同刻去重）。
- **日历**：月/周右侧 260 固定栏（选中日任务清单、空态、底部按日新建）；顶部
  「按截止 / 按开始」口径切换并落盘；选中日高亮与今天强调并存。
- **重复**：结束条件（永不 / 按日期 / 按次数）、每月「第 N 个 / 最后一个周X」、
  按完成日推进；全部字段经 core 落库并在重开编辑器时回读。
- **关于**：应用信息 / 更新日志 / 开源许可 / 开源组件四页签（数据源：changelog 常量 +
  直接依赖清单）。
- **动效/预览**：菜单关闭 167ms 逆形变（`El::child_exit`，宿主常驻）；环形 spinner 改
  「36 点轨道 + 90° 亮弧」；图片附件 22×22 缩略图 + 820×600 lightbox（Esc/遮罩关闭，
  `ImageCache` 内容寻址解码）。
- **登记未做**：docs/19 §18.4（侧栏跨 section 滑移、附件粘贴、TaskRef 去克隆）。

## 功能面与发版（R9 增量，2026-12-13）

- **发版链路**：`pnpm bump` 同步 Rune `Cargo.toml [package]` 与 `Cargo.lock`；
  `release.yml` 三平台作业（Windows NSIS / macOS `.app.tar.gz` / Linux AppImage）+
  `latest-rune.json` 单点合成；安装包 `scripts/build-installer.ps1` + `installer/orbit-rune.nsi`
  （侧装 `Orbit Rune`，`-Replace` 覆盖 `orbit.exe`），CI 跑 install → `/UPDATE` →
  uninstall smoke。通道说明见 [`docs/08`](../../docs/08_发布与更新流程.md) §3.4。
- **应用内更新**：关于页「检查更新 → 下载并安装」，清单 `latest-rune.json`，minisign
  验签（与 Tauri/GPUI 同一把公钥），NSIS `/UPDATE` 静默升级后退出本进程；
  构建期 `ORBIT_RUNE_UPDATE_MANIFEST=latest-gpui.json` 可切 GPUI 通道做 A/B。
- **对标校验**：`node perf-metrics/rune-parity.mjs` 输出功能（core API 差集白名单）
  与流程（版本/发布/安装包/文档 14 项）两段报告，已接入 CI `perf-gate`。
- **功能长尾**：项目侧栏拖拽（同级重排/嵌套/提升）、子任务行内重命名、规划今天
  排程偏好（工作/午休/粒度/默认时长/含逾期）、今日摘要预览、三年节假日预取、
  详情 `Ctrl+V` 粘贴图片、项目/筛选器选中条绝对弹簧条。
- **登记余项**：`TaskRef` 标题去克隆（性能微优化，见 docs/19 §19.5）。
