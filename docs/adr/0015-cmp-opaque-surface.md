# ADR 0015：CMP 壳暂不接 OS4 实时玻璃

- 状态：Accepted（2026-12-14）
- 相关：`apps/mobile-cmp`、`apps/mobile`、`docs/16`、`docs/05`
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
