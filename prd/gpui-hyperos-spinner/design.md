# 设计文档：GPUI 加载动画修复与 HyperOS 口径统一

## 一、需求理解

修复 `apps/desktop-gpui` 转圈原语的 SVG 弧半径膨胀缺陷（分诊等加载态出现巨型蓝圆），并把该原语重写为与移动端同源的 HyperOS「静止细环 + 环内绕行实心点」；同时把全壳遗漏的不定态加载逐步统一到该原语（详见同目录 `requirements.md`）。

## 二、关键技术决策

1. **放弃 SVG `arc_to`，改用三次贝塞尔闭合圆**
   - `PathBuilder` 的 `arc_to` 会走 lyon 的 SVG 弧换算（端点过远自动放大半径），是本轮巨型圆盘的直接诱因；且弧终点必须加圆心，易错。
   - 新实现用四段三次贝塞尔逼近整圆（kappa = 0.5522848，径向误差 < 0.03% 半径，视觉无损），全部坐标显式计算为 `center + offset`：
     - 环：`PathBuilder::stroke(px(stroke))` + 圆路径 → 均匀描边细环（skia 描边轮廓）；
     - 点：`PathBuilder::fill()` + 圆路径 → 实心圆点；
     - 路径坐标由 canvas `bounds` 推导，天然限制在 `size × size` 内，不再可能溢出窗口。
   - 仍保留 `canvas` 自绘方案（官方 GPUI 0.3 的 `Transformation` 只支持 SVG，div 无法旋转），用 `with_animation` 逐帧写 `Cell<f32>` 后重绘。

2. **几何常量与移动端 HyperOS 口径逐项对齐**（flutter_miuix `MiuixInfiniteProgressIndicator` / `OrbitSpinner`）
   - `STROKE_RATIO = 0.08`（描边宽 / 边长）；`DOT_RATIO = 0.10`（绕行点半径 / 边长）；
   - 环半径 `ring = (size - stroke) / 2`；点轨道半径 `orbit = (ring - 2 * dot).max(0)`（同 Miuix painter `radius - 2 * orbitingDotSize`）；
   - 周期 `PERIOD_MS = 800`、线性；角度 `TAU * progress`，点偏移 `(orbit·cos, orbit·sin)`（y 向下，屏幕顺时针，3 点方向起步）。
   - 颜色：环与点同为实心单色（HyperOS 原版无淡色轨道），默认 `palette.accent`，新增 `spinner_colored(color, size)` 供主题色按钮/深底遮罩显式传前景色。
   - 动效：`Animation::new(Duration::from_millis(800)).repeat_synced()`（共享全局相位）；`reduced_motion()` 下强制 progress=0 且 `with_animation` 本身不续帧。
   - 纯几何函数 `metrics(size)` 与 `dot_offset(size, progress)` 与绘制解耦，供 `pure_logic` 单测锁口径；微小尺寸（orbit 下限 0）不产生负半径。

3. **原语 API 与布局约束**
   - 保留 `spinner(palette, size)` / `spinner_text(palette, label)` / `loading_row(palette, label, height)` 签名与现有调用点；`spinner_text` 保持「spinner 14px + 8 间距 + 文案」。
   - canvas 固定 `.size(px(size))`；spinner 放在 flex 行内，父容器负责居中/对齐（分诊 body 维持现有 `py(20) + flex justify_center`，不引入额外空白高度）。

4. **全壳收敛方式**
   - 纯文字载入行：`review.rs`、`stats.rs`、`detail.rs` 关联搜索、`settings.rs` 各 `empty_row` 载入分支统一换 `spinner_text` / `loading_row`，保留原有边距、字号、颜色；终态/空态文案不变。
   - `create.rs` 提交按钮：不再用 gpui-component `.loading()`（其内部是 Loader 图标 + ease_in_out），在 `submitting` 时去掉 `.label()`、改用按钮 children 依次挂 `spinner_colored(p.on_accent, 14.)` + 「创建中…」，并补 `accessibility_label`，`.disabled(submitting || title_empty)` 保持不可点。
   - `app/overlays.rs` 启动检查卡片：在标题/说明间补 20px spinner（`spinner(&p, 20.)`），其余布局不动。
   - `settings.rs` 更新检查/下载：忙碌态状态文字前挂 14px spinner（颜色沿用状态色），终态（已是最新/失败/发现新版本）保持纯文字着色。
   - 保留 `widgets::progress`（确定进度）与 `skeleton::pulse`（内容骨架），不在本次替换范围。

5. **其他桌面壳同步（用户已确认「全部桌面壳」）**
   - **Tauri**：`spinner.tsx` 几何改为 HyperOS 口径（viewBox 24：描边 = 24×0.08 = 1.92；环半径 = (24−1.92)/2 = 11.04；点半径 = 24×0.10 = 2.4；轨道半径 = 11.04 − 2×2.4 = 6.24；点放 12 点方向，整圆旋转）；去掉轨道 28% 透明度改为与点同色实心；`index.css` 的 `--animate-orbit-spin` 改 800ms linear；同步 `SPINNER_GEOMETRY` 字段与 `spinner.test.ts`。
   - **Rune**：`widgets::ring_spinner(p, t, size)` 保留签名与 `t` 相位（`(t * 1.25).rem_euclid(1.0)` 即 800ms/圈），内部改为：外框 `size×size`、`radius(size/2)` + `border(描边宽, accent 实色)` 形成静止细环；内部绝对定位一个 `2×dotRadius` 的实心圆点，圆心 = 中心 + `orbit·(cos θ, sin θ)`。`spinner_phase()` 单调秒与 `reduce_motion` 冻结逻辑沿用。
   - **NSH**：`kit.tsx` 新增 `Spinner` 原语：`Canvas` 绘制（`arc` 描边细环 + `save/translate/rotate/arc/fill/restore` 画绕行点），边长、颜色可配，默认 14px / `token("primary")`；用 `signal` + `requestAnimationFrame` 推进 800ms 相位并驱动 Canvas 重绘，`effect` 卸载时 `cancelAnimationFrame`，`reduceMotion()` 时只画首帧不排帧；`ProgressIndicator variant="infinite"` 的调用点按场景替换为 `Spinner`（保留确定进度 `linear` 与 `Progress` 语义）。

## 三、实现步骤

1. 在 `prd/gpui-hyperos-spinner/` 落盘需求/设计文档（本文件）。
2. 先补纯几何失败测试到 `tests/pure_logic.rs`（描边/点比例、环半径、轨道半径、四方位点偏移、极小尺寸下限），再重写 `src/ui/spinner.rs` 至绿色；跑 `pure_logic`。
3. 替换遗漏的不定态加载：`views/review.rs`、`views/stats.rs`、`views/detail.rs`、`views/create.rs`、`app/overlays.rs`、`views/settings.rs`（冲突/模板/通知/诊断/云端扫描/同步账本/云端备份/检查更新/下载更新/CSV 解析）。
4. 全量校验：`cd apps/desktop-gpui && build_gpui.bat check`、`clippy --all-targets`、`cargo fmt --check`、`test --test pure_logic`；用临时夹具库启动应用实机截图验证分诊弹层加载态（亮/暗色、2x 缩放）与至少一处设置/按钮内转圈。
5. 更新 `docs/05` 或相关文档中的桌面端 spinner 口径说明（如确认需要），保持与移动端同源描述一致。

## 四、边界与风险

- **首帧/低 DPI 细环**：描边 = 0.08×size，14px 时约 1.12px，1x 屏上偏细；按 HyperOS / 移动端同源比例不加下限，由路径抗锯齿保证可见性；如目检偏淡再统一调 token，不放宽到各调用点。
- **多个 spinner 同屏**：`with_animation` 固定 id 在兄弟节点重复时可能共享动画状态；使用 `repeat_synced()` 以全局时钟定相位，同屏多实例天然同相位，无状态冲突。
- **减少动效**：动画回调在 reduced-motion 下给 0，绘制端再兜底 `!reduced_motion()`，确保静止首帧；不请求动画帧，避免常驻逐帧重绘。
- **按钮内颜色**：`top` 主按钮为强调色实心底，转圈必须传 `on_accent`，否则与底色撞色看不见；`spinner_colored` 显式传色解决。
- **骨架与进度条边界**：统计/详情/搜索的骨架与所有确定进度条保持原样，避免把「有明确进度的语义」降级为不定态转圈（移动端 docs/05 同口径）。
- **其他桌面壳**：已按用户确认同步 Tauri/Rune/NSH；三壳均完成类型检查与自身测试，Rune/NSH 的个别失败用例与本批无关（见下节验证记录）。

## 五、验证记录

- **GPUI**：`cargo fmt -- --check` 干净；`cargo check` / `clippy --lib -- -D warnings` 通过；`pure_logic` **231 passed**（含新增 3 项几何用例）；实机目检（`examples/spinner_preview` 临时示例，验后已删）：分诊样卡内「正在载入未分组任务…」左侧为 14px 细环 + 点，卡内另列 14/24/32px 均正常，无任何溢出图形；相隔 350ms 两帧像素差 450px（圆点在绕行）。
- **Tauri**：`pnpm typecheck` 0；`pnpm test` 78 文件 / 840 用例全过（含 `spinner.test.ts` 4/4）。
- **Rune**：`cargo check --all-targets`（离线 + 本地同 rev patch）通过；`cargo test --lib` 282 过 / 1 失败（`service::tests::settings_backup_attachment_and_reminder_poll`，报「执行全量备份前请先解锁同步密码」——工作区另有 `logic/service/state` 并发改动，与本批 spinner 无关）。
- **NSH**：`nsh check . --format json` 0 错误 0 警告；`nsh test .` 全量 164 项中 159 过 / 5 失败（受并行编译抢占 CPU 影响：含启动 5s 超时、同步密码/提醒创建类既有抖动），复跑仅失败项后 3 项通过、剩余 2 项（`initializes sync encryption…`、`quick add inline controls…`）均为不经过 Spinner 的既有用例，如实登记。
- **门禁**：`gpui-style-audit` 126/126、`rune-style-audit` 129/129、`nsh-style-audit` 76/76、`cross-shell-geometry` OK、`ui-entry-parity` OK、`audit-unbounded --gate` 0 违规。
