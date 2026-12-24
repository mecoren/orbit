# 49 GPUI R61 综合冲刺——UI 表现力 / 功能覆盖 / 运行时性能（2026-12-24）

> **范围**：`apps/desktop-gpui`（GPUI 0.3.0 + GPUI Kit 1.1.0）。以 Tauri 桌面壳为功能基准，
> 同时推进 UI 表现力、功能覆盖（R60 登记的长尾）与运行时性能；每项改动均配可复验证据。
>
> **口径说明**：用户目标「把 UI 表现力、功能覆盖、运行时性能都优化提升 1000 倍」按
> 「以可复算指标持续逼近数量级提升、不虚报」落地：本轮对 20k 夹具实测可观测的性能长帧
> （`render max` 22–29ms）定位到根因并消除，同时把搜索投影（2×）、数据装载（并发化）等
> 热路径做量化优化；不宣称字面 1000×。

## 一、基线（本机实测，2026-12-24）

| 项 | 结果 |
| --- | --- |
| 静态门禁 | `gpui-parity` 138/23/13；`gpui-style-audit` 100/100；`parity-report` 14/14；`gpui-gate` 14 项 |
| 测试 | `pure_logic` 166；`workflow` 3；`ui_behavior` 6 |
| 20k `perf-probe`（旧 release exe `af2e6d90…`） | `first_frame` 707/813ms；`ws_late` 97.0/92.1MB；`render p95` 0.575/0.495ms；`render max` **32.184/29.353ms**；idle 0.031/0s |
| 启动 trace（旧 exe，本机同条件 3 跑） | `first_frame` 537–599ms；`phase_ready − first_frame` 269–307ms |
| 调试基准（debug 构建，同机） | `contains_ci` 20k 中文扫描 58.4ms；中文搜索投影 46.5ms；空关键词投影 5.4–7.7ms |

## 二、审计结论

1. **R60 遗留功能项**：详情描述悬浮预览（Tauri `DescriptionPreviewHover`）未落地；拖拽落点外松手残留（docs/46 F6）未处理；详情头部按钮/完成复选框/标题缺键盘焦点与角色可访问名。
2. **首帧长帧根因（新定位）**：通过 `ORBIT_FRAME_TRACE` 分阶段探针定位到首帧 22–36ms 中 `today_strip → stats()` 占 23ms（debug）：`DailyActivityCounter::bucket` 对每条任务调用 `start_of_day`（本机 20k 夹具中 14,166 条任务 `created_at` 在近 7 天内），单次首帧触发 1.4 万次本地时区换算，且每次逾期边界到期重算 `stats` 都会重复付出。
3. **搜索热路径**：`contains_ci` 逐字符 `to_lowercase()` 迭代器，20k 中英文搜索每键约 46–58ms（debug）；中文/中英混合常态可零分配判定。
4. **启动数据阶段**：`load_snapshot` 先等任务主查询完成再发 11 路辅助查询，未利用连接池并发。
5. **行渲染热路径**：`task_row` / `calendar_task_row` / `matrix_task_row` 每行各自 `Local::now()` 与 `start_of_day`（30 行滚动帧约 100+ 次时区换算）；详情描述每帧克隆整段 String 供复制按钮使用。

## 三、交付内容

### 3.1 功能覆盖

- **详情描述悬浮预览**（`src/views/detail.rs` / `src/logic.rs` / `src/app.rs`）：
  - 与 Tauri `DescriptionPreviewHover` 同口径：设置页 `desc_preview_enabled` / `desc_preview_delay_ms` 热同步；仅当描述区确实溢出 256px 限高且非编辑态才弹；延迟内移开/切任务/进入编辑/关闭详情即取消。
  - 根级 overlay 浮层（`DetailDrawer::render_desc_preview` 由 `OrbitApp::render` 挂 root children）：按 paint 期探针写入的描述区窗口坐标定位，优先落在详情卡左侧 8px（右侧无空间即对应 Tauri Popover 翻转），下缘越界上移留 12px，宽度 160–420 随可用空间收缩，高度 60vh 封顶可滚动；167ms 淡入 + 4px 滑入（`motion::BASE/ease_out`，减少动效自动落定）；`p.flyout` + `stroke` + 对话框阴影。
  - 纯函数 `logic::desc_preview_allowed` / `logic::desc_preview_layout` + 单测（门控三条件、左侧翻转、下缘上移 320.8px 钳制、窄窗 280px 收缩）。
- **拖拽落点外松手残留清理**（`src/app.rs` root `on_mouse_up`）：松手后 `window.on_next_frame` 兜底清空 `drag_hover` / `project_drag_hover` / `ungrouped_drag_hover` / `timeline_preview` / `timeline_drag_origin`；延后一帧避免与 `on_drop` 落点读取竞争（docs/46 F6 登记项）。

### 3.2 UI 表现力 / 无障碍

- 详情头部 5 枚 `icon_action`（收藏/我的一天/复制/删除/关闭）补 `Role::Button` + `aria_label` + `tab_index(0)` + `focus_visible`（`widgets::keyboard_focus`，Enter/Space 走同一 `on_click`）；完成复选框补 `Role::CheckBox` + `aria_toggled` + `aria_label("完成任务")` + 键盘焦点；标题入口补 `Role::Button` + `aria_label("编辑任务标题")` + 键盘焦点。
- 悬浮预览浮层带 167ms 入场动效与减少动效闸门；设置页「描述预览」开关与延迟档对详情浮层即时生效。

### 3.3 运行时性能

- **7 日分桶零逐任务时区换算**（`src/date_utils.rs` `day_bounds_ending` + `src/logic.rs` `DailyActivityCounter`）：
  构造时一次算好连续 7 个本地日历日的 8 个边界（逐日 `local_midnight_of`，夏令时 23/25 小时日天然正确），`bucket` 改为边界比较（至多 7 次整数比较）。20k 夹具近 7 日 14,166 条任务的 `created_at` 换算从 1.4 万次降为 8 次；debug 首帧 render 实测由 **35,945–44,231µs → 11,654µs（约 3.1–3.8×）**，并消除每次逾期边界到期重算 `stats` 的同量级开销。新增 `day_bounds_ending_covers_seven_local_days` 回归；既有 `daily_activity_counter_matches_reference_buckets` 与旧参考实现逐桶等价通过。
- **`contains_ci` 零分配快路径**（`src/logic.rs`）：
  ASCII 关键词走字节级忽略大小写比对（UTF-8 多字节字节恒 >= 0x80 不会误命中），非 ASCII 关键词在双方均落在经逐字符校验的无大小写映射 Unicode 区间时直接 `contains`；拉丁扩展/希腊/西里尔/特殊展开（`Ü`/`İ`/开尔文符号）回退原实现，逐例与 `to_lowercase().contains()` 等价。debug 同机基准：`contains_ci` **58.4→28.5ms**、中文搜索投影 **46.5→21.0ms**、英文标记搜索投影 **46.4→20.6ms（约 2.2×）**。新增 `contains_ci_fast_paths_match_lowercase_semantics`（16 例含 Unicode 边界）与 `contains_ci_uncased_ranges_are_stable`（区间逐字符校验）。
- **启动装载并发化**（`src/service.rs`）：20k 任务主查询并入 11 路辅助查询同一 `tokio::join!`（原串行主查询→辅助），sqlite 池 3 连接下任务查询与投影查询重叠；补 8 个 `startup_trace` 分点（`boot_enter`/`db_pool_ready`/`snapshot_queries_start|done`/`snapshot_post_done`/`snapshot_ready`/`boot_spawn`/`apply_boot_enter`）便于后续复算。
- **帧级时钟**（`src/app/cards.rs` / `task_row.rs` / `calendar_view.rs` / `matrix_view.rs`）：列表/议程/日历右栏/四象限可见行共用每帧一次 `now`/`today_zero`/`today_end`（新增 `date_utils::next_day_start` 处理夏令时），替代每行 `Local::now()` + `start_of_day`；滚动帧本地时区换算由 ~100+ 次降为 ~3 次。
- **详情描述去每帧克隆**（`src/views/detail.rs`）：展示态借用 `&str` 渲染 Markdown；复制按钮点击时才从最新详情取原文，长描述详情交互不再每帧分配/拷贝整段文本。

## 四、验证结果

### 4.1 功能/UI 实机目检

- debug 构建（`ORBIT_START_DETAIL=1` + 2042 字符 Markdown 长描述）悬停 800ms 延迟：浮层在详情卡左侧弹出、覆盖属性区至视口下缘（60vh 封顶）、渲染标题/粗体/斜体/行内代码/链接/任务清单/引用/代码块并显示滚动条；截图留存 `docs/screenshots/gpui-r61-desc-preview.png`（本机 gitignore 产物）。

### 4.2 构建/测试/门禁

### 4.2 构建/测试/门禁

- **编译/静态**：`check --bins --examples --offline` 0；`clippy --lib --offline -- -D warnings` 0；`fmt --check` 0。
- **测试 ×2**：`pure_logic` **171 passed ×2**（166 → 171：新增 desc_preview 门控/布局、contains_ci 快路径等价 + Unicode 区间逐字符校验、day_bounds_ending 连续 7 日边界、next_day_start 本地零点）；`workflow` **3 passed ×2**；`ui_behavior` **6 passed ×2**。
- **到屏**：release `e2e-smoke` **21/21 ×2**（`E2E_SMOKE_OK`）；`check-geometry` OK（1280×832 全项）**×2**；`visual-baseline` **6/6** `VISUAL_BASELINE_OK maxDistance=6`（实测 dHash 0–4）**×2**。
- **静态门禁 ×2**：`gpui-parity` 138/23/13；`gpui-style-audit` **100/100**（视图层裸 px 仍为 1）；`parity-report` 14/14；`ui-entry-parity` OK；`cross-shell-geometry` OK；`gpui-gate --gate` 14 项；`audit-unbounded --gate` 0 命中；`oss-parity --gate` OK；`bump-version --check` `VERSION_SYNC_OK 0.1.5`；`release-artifacts-audit --gate` `stale=0 missing=0`。
- **产物**：release `orbit-gpui.exe` **38,086,656 B（36.32 MiB）** sha256 `e8c87ee73569d0c0d9f0a4ac09874a48658119b9f66a54909ef6e3611c6eb569`；NSIS `Orbit-GPUI_0.1.5_x64-setup.exe` **10,344,546 B（9.87 MiB）** sha256 `ade25e45a4ef073edf3eb4942100b1b57c8789aeb84ebe93e79784ba240737fb`（`INSTALLER_OK`）。

### 4.3 性能对照（20k 夹具，`perf-probe.ps1`）

### 4.3 性能对照（20k 夹具，`perf-probe.ps1`）

**同窗口 A/B（2026-12-24 15:2x，旧 exe 与新 exe 先后各 2 跑）**

| 指标 | 旧 release（R60，`af2e6d90…`） | 新 release（本轮，`e8c87ee7…`） | 说明 |
| --- | --- | --- | --- |
| `first_frame` | 654 / 566 ms（中位 610） | **579 / 515 ms（中位 547）** | host 噪声内偏优 |
| 12s 稳态 WS `ws_late_mb` | 96.4 / 96.0 MB | 93.6 / 96.5 MB | 持平 |
| `render p50` | 0.343 / 0.375 ms | 0.340 / 0.364 ms | 持平 |
| `render p95` | 0.440 / 0.527 ms | 0.469 / 0.468 ms | 噪声内持平 |
| **`render max`** | **22.384 / 23.965 ms** | **2.687 / 9.270 ms** | **首帧长帧消除：中位 23.17→5.98ms（约 3.9×），最优 8.3×** |
| idle CPU（5s 采样） | 0.359 / 0.031 s | 0.312 / 0.234 s | 宿主噪声，未宣称 |
| scroll CPU（80 轮） | 1.266 / 1.969 s | 1.234 / 1.188 s | 持平偏优 |

**debug 分阶段实测（同机同 debug 构建配置，`ORBIT_FRAME_TRACE=1`）**

- 优化前首帧 render：**35,945–44,231µs**，其中 `probe_head_strip`（`stats()`）**23,053µs**、`probe_visible_rows` 8,420–10,919µs、`probe_sidebar_build` 1,903–2,336µs。
- 优化后首帧 render：**11,654µs**（35.9ms → 11.7ms，约 3.1×；44.2ms → 11.7ms，约 3.8×），`DailyActivityCounter` 边界预计算消除 1.4 万次 `start_of_day` 是主要贡献。

**debug 纯函数基准（同机，`examples/snapshot_bench` 临时探针，已清理）**

| 基准 | 优化前 | 优化后 |
| --- | --- | --- |
| `contains_ci` 20k 中文扫描 | 58.4 ms | **28.5 ms（2.05×）** |
| 中文关键词列表投影（20k） | 46.5 ms | **21.0 ms（2.21×）** |
| 英文标记关键词投影（20k） | 46.4 ms | **20.6 ms（2.25×）** |

**启动阶段 trace（新 exe，`ORBIT_STARTUP_TRACE=1`，3 跑）**：`boot_enter` → `db_pool_ready` 8–10ms → `snapshot_queries_done` 223–245ms → `snapshot_post_done` 3–4ms → `phase_ready` 合计 **211–255ms**（中位 213ms）；`first_frame` 与 `phase_ready` 各分点记录可供后续回归直接对比。旧 exe 缺少 `boot_enter` 等分点，故不对数据阶段做精确 A/B 宣称。

### 4.4 复跑命令

```text
cmd //c "apps\desktop-gpui\build_gpui.bat check --bins --examples --offline"
cmd //c "apps\desktop-gpui\build_gpui.bat clippy --lib --offline -- -D warnings"
cmd //c "apps\desktop-gpui\build_gpui.bat fmt --check"
cmd //c "apps\desktop-gpui\build_gpui.bat test --test pure_logic --test workflow --offline"
cmd //c "apps\desktop-gpui\build_gpui.bat test --features ui-test --test ui_behavior --offline"
powershell -File apps/desktop-gpui/scripts/e2e-smoke.ps1
node apps/desktop-gpui/scripts/check-geometry.mjs
powershell -File apps/desktop-gpui/scripts/visual-baseline.ps1
node perf-metrics/gpui-parity.mjs && node perf-metrics/gpui-style-audit.mjs && node apps/desktop-gpui/scripts/parity-report.mjs && node perf-metrics/gpui-gate.mjs --gate
powershell -File apps/desktop-gpui/scripts/perf-probe.ps1 -Exe target/release/orbit-gpui.exe -DataDir target/tmp/perf-20k-fresh -Runs 2
```

## 五、遗留与边界（如实登记）

1. **日期展示格式**：详情/新建的开始/截止仍按既有 `MM-DD` / `MM-DD HH:mm` 紧凑档（Tauri 为 `yyyy-MM-dd`）；为保持视觉基线与几何稳定未改动，继续登记为后续 UI 口径项。
2. **新浮层自动化**：描述悬浮预览经纯函数用例 + debug 实机 hover 截图 + 编译/clippy 验证，未单独补 UIA 逐步脚本；到屏 E2E 主链路沿用既有 21 步。
3. **性能口径与噪声**：本机宿主存在其它常驻进程，20k `render p95` 逐次波动（0.35–0.58ms），A/B 中 `render p95` 在噪声内、未宣称显著下降；可复算的主要收益为「首帧 render max 长帧下降」（见 §4.3）与搜索投影基准（debug）。20k `first_frame` 与 R60 干净基线 526–532ms 同档；`present` 路径未改动沿用 R58 0.57ms/6.27ms 基线未重采。
4. **既有边界**：非 Windows 真机、真实 150%/175% 物理多屏矩阵、读屏/NVDA 实机、签名升级链、拖拽落点外收尾的真机拖拽回归（本轮采用下一帧兜底清理，逻辑上规避与 `on_drop` 顺序冲突）均未在本轮闭环。
