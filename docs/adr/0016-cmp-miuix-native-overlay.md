# ADR 0016：CMP 弹层迁 Miuix 原生 OverlayBottomSheet

- 状态：Accepted（2026-12-14）
- 相关：`apps/mobile-cmp`、ADR 0015（实时玻璃决定）
- 取代：ADR 0015「弹层容器」一节（实时玻璃一节仍有效）

## 背景

CMP 壳此前的弹层是自绘宿主 `OrbitOverlayHost`：0.45 遮罩 + `AnimatedVisibility`
+ 手写浮起卡（左右下 16 留白、28 圆角），只有进场/退场弹簧借了库内 `folmeSpring`。
用户口径要求「所有动态效果与动画以 Miuix 原生实现为准」；ADR 0015 曾把整体迁移
登记为后续专项，理由是库内弹层需要宿主、且 35 处调用点依赖单槽 Overlay 语义。

Miuix 0.9.4 已提供 `OverlayBottomSheet`：原生遮罩、folme 弹簧、拖拽下滑关闭、
返回键（`NavigationBackHandler`）、IME 避让与嵌套滚动；渲染依赖根 `Miuix Scaffold`
提供的 `LocalDialogStates` 宿主。

## 决策

1. `App.kt` 根装配包一层 `Miuix Scaffold`（`containerColor = Color.Transparent`、
   `contentWindowInsets = WindowInsets(0,0,0,0)`），只用于提供弹层宿主，不改变既有布局。
2. `OrbitSheet` 内部改为 `OverlayBottomSheet(show = true, …)`，保留 Orbit 标题行
   （副标题 + 关闭钮）与内容区；`OrbitOverlayState` 单槽语义与 35 处调用点不变。
3. `OrbitOverlayHost` 退化为单槽挂载（不再画遮罩/动画）。
4. 视觉参数取项目 token：`cornerRadius = OrbitShapes.radiusXl`、横向
   `outsideMargin = 16dp`、内容 `insideMargin = 20dp/16dp`、拖拽柄取 `iconText`
   （库内在该色上再乘 0.2 alpha）；内容补 `navigationBarsPadding()` 让开手势区。
5. 弹层重开（选择器替换单槽内容）时输入框焦点按帧重试，避免首帧落在未放置节点上。

## 后果

- 退场/拖动/遮罩/返回键行为由库统一，不再与 Flutter 端各自维护一套时序；
- 几何差异：库内弹层贴底（底部无 16dp 留白），横向仍保留 16dp 留白与 28 圆角，
  这是 Miuix 原生形态；`docs/PARITY.md` 的「弹层容器」由 🟡 转 ✅；
- 实时玻璃仍按 ADR 0015 不接（独立专项，不在本次弹层迁移内）；
- 直接渲染弹层的组件测试必须与根装配同构（补 `Miuix Scaffold`），
  `WeeklyReviewSheetTest` 已按此修正；`OrbitUiSmokeTest` 新增
  `01a-quick-add-sheet` 截图作为视觉证据。

## 验证

- `:composeApp:desktopTest` 112/112 连续两遍通过；
- `:androidApp:assembleDebug` 成功（弹层经根 Scaffold 宿主在 Android 生效）；
- 离屏截图 `docs/screenshots/01a-quick-add-sheet.png`：遮罩、28 圆角、拖拽柄、
  16dp 横向留白与底部弹层形态均正确。
