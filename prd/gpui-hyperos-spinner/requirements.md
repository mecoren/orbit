# 需求文档：GPUI 加载动画修复与 HyperOS 口径统一

## 一、需求理解

点开「分诊收件箱」时，弹层内会出现一个覆盖大半窗口的巨型蓝色圆盘（用户截图），而不是正常的 14px 行内加载转圈。需要根治该缺陷，并全面盘查 `apps/desktop-gpui` 桌面壳的所有加载态：凡是「不定态、只表示正在转」的加载动画，统一为澎湃 OS（HyperOS / Miuix `InfiniteProgressIndicator`）口径——**静止细环 + 环内匀速绕行的实心圆点**。

## 二、根因（盘查结论）

`apps/desktop-gpui/src/ui/spinner.rs` 中 `arc_segments` 拼接 SVG 弧时，把 `(r·cosθ, r·sinθ)` 当作 `arc_to` 的终点，**漏加了圆心 `center`**：

- 弧终点因此落在窗口原点附近，与真实起点（画布中心 + r）距离远大于 `2r`；
- lyon 的 SVG 弧实现按规范（F.6.6）在端点过远时把半径放大到「半弦长」，14px 转圈的弧被放大成半径约数百像素的巨型圆盘，越出 canvas 覆盖弹层与窗口；
- 内外弧方向/顺序也有误，重叠子路径的缝隙露出下方白色卡片与文字，形成截图中的白线/白框痕迹；
- 缺陷在 `spinner()` 原语内部，所有调用点（分诊、筛选器、标签、规划今天、设置、退出同步遮罩）都会复现，分诊打开时最显眼。

另外，原实现画的是 Argus 口径「22% 淡色整轨 + 90° 强调弧旋转」，与移动端已收口的 HyperOS 口径（细环 + 绕行点，800ms）不一致；全壳还有多处加载态仍是纯文字或 gpui-component 自带 Loader 图标旋转，需要统一。

## 三、功能需求

### 1. 重写加载转圈原语（HyperOS 口径）

- 几何与移动端 `orbit_spinner.dart` / flutter_miuix `MiuixInfiniteProgressIndicator` 同源：
  - 描边宽 = 边长 × 0.08；
  - 环半径 = (边长 − 描边宽) / 2；
  - 绕行点半径 = 边长 × 0.10；
  - 点心轨道半径 = 环半径 − 2 × 点半径（下限 0）。
- 动效：环静止，实心圆点自 3 点方向顺时针匀速绕行一圈，周期固定 800ms、线性无缓动；多实例共享全局相位；系统「减少动效」开启时只画静止首帧、不请求动画帧。
- 颜色：默认取主题强调色；提供显式传色入口，供主题色实心按钮 / 深色遮罩内用前景色；环与点同色实心（HyperOS 原版）。
- 绘制完全收敛在 `size × size` 的 canvas 内，不再使用会触发半径重算的 SVG `arc_to`。
- 原语签名 `spinner(palette, size)` / `spinner_text(palette, label)` / `loading_row(palette, label, height)` 保持兼容；新增 `spinner_colored(color, size)` 与可测的纯几何函数。

### 2. 全壳加载态盘查与统一

| 位置 | 场景 | 现状 | 处理 |
|---|---|---|---|
| `ui/spinner.rs` | 转圈原语本身 | SVG 弧漏加圆心 → 巨型圆盘；画的是 22% 轨 + 90° 弧 | 重写为 HyperOS 细环 + 绕行点，圆路径内置在 canvas 内 |
| `views/triage.rs` 分诊载入 | 弹层 body 加载 | `spinner_text` | 随原语修复，显示 14px 环 + 点 + 文案 |
| `views/saved_filter.rs` / `views/label_manager.rs` / `views/plan_day.rs` | 筛选器 / 标签 / 今日排程载入 | `spinner_text` | 随原语修复 |
| `views/settings.rs` 节假日进度、本地备份载入 | 进度未知 / 列表载入 | `spinner(p, 14)` / `spinner_text` | 随原语修复 |
| `app.rs` 退出前同步遮罩 | 全窗遮罩卡片 | `spinner(&p, 24)` | 随原语修复 |
| `views/review.rs` 项目回顾载入 | 空列表提示 | 纯文字「正在检查待回顾项目…」 | 改为 `spinner_text` |
| `views/stats.rs` 刷新中 | 已有数据时顶部状态行 | 纯文字「刷新中…」 | 改为 `spinner_text` |
| `views/detail.rs` 关联任务搜索中 | Popover 列表占位 | 纯文字「搜索中…」 | 改为 `spinner_text` |
| `views/create.rs` 创建提交按钮 | 按钮 loading | gpui-component `.loading()` 内置 Loader 图标缓动旋转 | 改为本仓 spinner（`on_accent` 前景色）+「创建中…」 |
| `app/overlays.rs` 启动检查数据库 | 启动中心卡片 | 静态图标 + 文字，无加载动效 | 文案行补 20px spinner |
| `views/settings.rs` 纯文字载入行 | 冲突记录 / 模板列表 / 通知历史 / 诊断快照 / 云端孤儿扫描 / 同步账本 / 云端备份 / 检查更新 / 下载更新 / CSV 解析 | 纯文字或 `empty_row` 文案 | 载入态统一换 `spinner_text` / `loading_row`；终态文案与确定进度条不动 |

### 3. 保留项（不属于不定态转圈）

- `widgets::progress` 确定进度条（分诊进度、节假日年份补写、同步百分比、CSV 导入进度等）保持；
- `skeleton::pulse` 内容占位骨架（统计首屏、详情抽屉、搜索浮层）保持，它们是「内容即将出现」的占位，不是转圈。

### 4. 范围：全部桌面壳统一（用户已确认）

- `apps/desktop-gpui`：按上文重写 `ui/spinner.rs`（HyperOS 细环 + 绕行点）并收敛全壳遗漏加载态（本次主战场）。
- `apps/desktop-tauri`：`components/ui/spinner.tsx` 已是「环 + 绕行点」，但为旧口径（1.2s、轨道透明度 0.28、点半径 34% 环半径、轨道 42%）；改为 HyperOS 口径（800ms、描边 8%、点半径 10% 边长、轨道 = 环半径 − 2×点半径、实心环）；同步 `index.css` 的 `--animate-orbit-spin` 时长与 `spinner.test.ts`。
- `apps/desktop-rune`：`ui/widgets.rs::ring_spinner` 现为 36 个淡点轨道 + 12 点头亮尾淡 90° 弧（800ms 旋转）；改为「静止描边细环 + 环内绕行实心点」，几何与 GPUI/移动端同源（周期 800ms，相位仍取 `State::spinner_phase()`）。
- `apps/desktop-nsh`：无环形 + 点原语，不定态用线性 `Progress`（`ProgressIndicator variant="infinite"`）。在 `app/kit.tsx` 新增 HyperOS `Spinner`（nsh 原生 Canvas 绘制细环 + 绕行点，rAF/信号驱动，`reduceMotion()` 时静止），并把 `variant="infinite"` 的加载占位（启动/详情/统计/分诊/节假日等）替换为环形 + 点。

## 四、验收标准

- 点开分诊：弹层内只出现 14px「细环 + 绕行点」加载态，位于「正在载入未分组任务…」左侧，窗口内无任何巨型蓝圆或溢出图形；亮/暗主题与 1x/2x 缩放下均正常。
- 所有 `spinner` 调用点显示一致的 HyperOS 转圈，且严格限制在各自 `size × size` 占位内。
- 盘查清单中所有不定态加载均改为该转圈（或转圈 + 文案）；确定进度条与骨架占位不受影响。
- 「减少动效」开启时转圈为静止首帧且不持续请求重绘。
- 纯几何单测（比例、轨道半径、点位置随进度、极小尺寸下限）通过；`cargo check` / `clippy` / `fmt` / `pure_logic` 通过；实机截图留证。
