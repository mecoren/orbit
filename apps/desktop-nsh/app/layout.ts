// 工作区可用宽度与视图响应式断点（纯函数）。
// 断点按「扣掉侧栏 + 详情栏 + 页面内边距后的真实内容宽」判定，而非窗口宽度——
// 1280 宽但详情展开时内容区只剩 716，若仍按窗口宽展示表格附加列/日历双栏会挤压标题。

export const NAV_EXPANDED_WIDTH = 184;
export const NAV_COLLAPSED_WIDTH = 48;
export const DETAIL_PANE_WIDTH = 348;
export const PAGE_INLINE_GUTTER = 32;

/** 主内容区可用宽度（窗口 − 侧栏 − 详情栏 − 页边距）。 */
export function workspaceWidth(
  windowWidth: number,
  railVisible: boolean,
  railExpanded: boolean,
  sidebarCollapsed: boolean,
  detailOpen: boolean,
): number {
  const rail = railVisible
    ? railExpanded && !sidebarCollapsed
      ? NAV_EXPANDED_WIDTH
      : NAV_COLLAPSED_WIDTH
    : 0;
  const detail = detailOpen ? DETAIL_PANE_WIDTH : 0;
  return Math.max(0, Math.round(windowWidth) - rail - detail - PAGE_INLINE_GUTTER);
}

/** 列表行是否显示项目/截止列（≥680 才够标题 + 两列）。 */
export function listColumnsVisible(contentWidth: number): boolean {
  return contentWidth >= 680;
}

/** 表格是否显示项目/状态/开始/标签/时长等附加列（≥880）。 */
export function tableWide(contentWidth: number): boolean {
  return contentWidth >= 880;
}

/** 日历是否并排展示右侧任务面板（≥880）。 */
export function calendarWide(contentWidth: number): boolean {
  return contentWidth >= 880;
}

/** 极短窗口（高 < 420pt；如 900×600 物理窗 + 175% 缩放）：折叠次要 chrome 保证列表可视行。 */
export function shortLayout(windowHeight: number): boolean {
  return windowHeight < 420;
}
