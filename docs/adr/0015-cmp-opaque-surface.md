# ADR 0015：CMP 壳暂不接 OS4 实时玻璃（壳层部分已于 2026-12-15 被 SaltUI 玻璃取代）

- 状态：**壳层部分 Superseded（2026-12-15，见文末「第十四轮更新」）**；背景与页头部分仍有效
- 相关：`apps/mobile-cmp`、`apps/mobile-flutter`、`docs/16`、`docs/05`
- 触发：CMP vs Flutter 对比评估 P1-1「玻璃/弹层决策」

## 背景

Flutter 移动端的页头/底栏/FAB 使用 flutter_miuix 的 OS4 玻璃（`MiuixGlassPanel` +
`MiuixLayerBackdropCapture` + 实时背景采样），并为此维护了捕获树、键盘期暂停重录、
弹层形变期闸门等一整套性能护栏。CMP 壳当前使用实色面 + 1px 描边分层，UI 层
`grep "Glass|blur|Backdrop"` 为 0。

CMP 若接同等玻璃，需要：

1. 建立跨页面/弹层的背景捕获树（CMP 目前没有 `MiuixLayerBackdropCapture` 等价层）；
2. 处理桌面 JVM 与 Android 的采样差异（离屏渲染/无头桌面没有真实窗口背景）；
3. 在弹层形变、键盘、列表滚动期间做同样的暂停/冻结策略，否则每帧整页重采样；
4. 为无采样器场景回落实色，避免黑屏/灰白板。

这是一项独立的 UI 架构工程，不是换一个组件就能完成。

## 决策

本批 **不接实时玻璃**，CMP 页头/底栏/FAB/弹层保持实色面 + 描边分层；理由：

- 本轮目标是功能/性能/安全闭环，玻璃会引入新的采样与性能风险；
- CMP 已有 21 张离屏截图与 5 场景性能门禁，先保证可复现证据；
- Flutter 的玻璃实现绑定其捕获树与键盘/弹层护栏，CMP 不能只抄表面。

该决定登记为**有意差异**，不删除、不隐藏：

- `docs/PARITY.md` 的「弹层容器」保持 🟡；
- 对比评分 A1/A3 的 CMP 分数不因本 ADR 上调；
- 未来接玻璃必须单独立项，验收包含：真实桌面会话截图、Android 真机帧耗时、
  无采样器回退、弹层形变期零重采样。

## 弹层容器

本批同样保留自绘浮起卡（`OrbitSheet` / `OrbitConfirmSheet`，左右下 16 留白、28 圆角、
库内 folmeSpring），不迁 Miuix `OverlayBottomSheet`。原因是 CMP 的 Overlay 只有单槽，
日期/提醒/项目等 30+ 选择器依赖「替换内容再重开」的语义；整体迁移需要先重做 Overlay
栈与焦点归属，属于独立专项。`docs/PARITY.md` 的「弹层容器」保持 🟡。

## 后果

- CMP 与 Flutter 的视觉观感仍有可感知差距（尤其页头/底栏的液态玻璃）；
- 换来更简单的渲染路径与更低的性能风险；
- 若产品要求 1:1 复刻 Flutter 玻璃，需按上述验收单独立项，而不是在本批夹带。

## 第十四轮更新（2026-12-15）：底栏与 FAB 接入 SaltUI 原生玻璃

SaltUI 3.1.0 自带 `rememberGlassSource` / `Modifier.glassSource` / `Modifier.glass`
（底层 Haze 采样 + 模糊/折射），且本身就是项目允许的两套 UI 库之一，不需要再引入
第三套依赖或自建捕获树。因此本 ADR 中「页头/底栏/FAB 保持实色面」的结论被**部分取代**：

- **已接**：主壳悬浮底栏与 FAB 改为 SaltUI 玻璃面。页面内容标为 `glassSource`，
  底栏/FAB 作为兄弟节点消费同一 source；手机端内容铺到屏幕底边（对齐 Flutter
  `extendBody`），14 个带壳页面的滚动尾部补 `orbitBottomNavClearance(extra)`，
  多选操作条同样抬到底栏之上。
- **几何 1:1**：底栏高度 54、左右 12、上 8、下 12 + 系统手势区、宽屏 520 封顶居中，
  纯图标 24dp、选中主题色、角标 9sp 99+；FAB 56dp 玻璃圆钮 + 描边 + 投影 + 主题色加号
  （无采样源时回落实心强调色，不黑屏不灰白板）。
- **页头**：本轮只把清单根页的 OS4 居中形态与今天页头（标题+下箭头+计数+日期副标）
  对齐 Flutter；**页头实时玻璃采样尚未接入**，仍是实色面 + 内容在其下方裁切滚动，
  这一部分继续按本 ADR 的谨慎原则保留，后续单独立项。
- **弹层**：仍按 ADR 0016 走 Miuix `OverlayBottomSheet`，不受本轮影响。
- **回退**：玻璃消费集中在 `OrbitGlassPanel`；若某平台 Haze 不可用，去掉消费方的
  `OrbitGlassPanel`/`glassSource` 即回到实色面，`OrbitFab` 的 `glassSource == null`
  分支就是实心回退。
- **验证**：`:composeApp:desktopTest` **213/213 ×2**；`OrbitGlassTest` 断言底栏区域
  像素标准差 > 8（采样失效退化为实色时必红）与底栏/FAB 几何；Pixel_9_Pro_XL
  Android 模拟器截图确认底栏/FAB 玻璃与滚动内容模糊（`docs/screenshots/` 本机留存）。
