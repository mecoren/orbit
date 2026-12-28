// 工作区可用宽度与视图响应式断点（纯函数，GPUI Arke 几何同口径）。
// 断点按「扣掉侧栏 + 详情栏 + 页面内边距后的真实内容宽」判定，而非窗口宽度——
// 1280 宽但详情展开时内容区只剩 716，若仍按窗口宽展示表格附加列/日历双栏会挤压标题。

export const NAV_EXPANDED_WIDTH = 248;
export const NAV_COLLAPSED_WIDTH = 52;
export const NAV_MIN_WIDTH = 180;
export const NAV_MAX_WIDTH = 420;
export const DETAIL_PANE_WIDTH = 348;
export const DETAIL_MIN_WIDTH = 280;
export const DETAIL_MAX_WIDTH = 640;
export const DETAIL_WINDOW_SHARE = 0.45;
export const CONTENT_MIN_WIDTH_WITH_DETAILS = 620;
export const PAPER_GAP = 4;
export const PAPER_RADIUS = 8;
export const PAGE_INLINE_GUTTER = 16;

/** 侧导航宽度吸附（GPUI `clamp_nav_width`）：180–420 取整，非法值回落 248。 */
export function clampNavWidth(width: number): number {
  return Number.isFinite(width)
    ? Math.round(Math.min(NAV_MAX_WIDTH, Math.max(NAV_MIN_WIDTH, width)))
    : NAV_EXPANDED_WIDTH;
}

/** 详情栏默认宽度（GPUI `default_details_width`）：内容宽 22%，clamp 280–380 取整。 */
export function defaultDetailsWidth(contentWidth: number): number {
  if (!Number.isFinite(contentWidth) || contentWidth <= 0) return DETAIL_PANE_WIDTH;
  return Math.round(Math.min(380, Math.max(DETAIL_MIN_WIDTH, contentWidth * 0.22)));
}

/** 详情栏宽度吸附（GPUI `clamp_details_width`）：280–640 且 ≤ 视口 45%。 */
export function clampDetailsWidth(width: number, viewportWidth: number): number {
  const cap = Math.max(0, viewportWidth * DETAIL_WINDOW_SHARE);
  if (!Number.isFinite(width)) return Math.min(DETAIL_PANE_WIDTH, cap);
  return Math.min(cap, Math.min(DETAIL_MAX_WIDTH, Math.max(DETAIL_MIN_WIDTH, Math.round(width))));
}

/** 解析详情宽度（GPUI `resolve_details_width`）：saved ≤ 0 取内容宽 22% 默认值。 */
export function resolveDetailsWidth(
  saved: number,
  viewportWidth: number,
  navWidth: number,
): number {
  const content = Math.max(0, viewportWidth - navWidth - PAPER_GAP);
  const base = Number.isFinite(saved) && saved > 0 ? saved : defaultDetailsWidth(content);
  return clampDetailsWidth(base, viewportWidth);
}

/** 详情栏是否改为右缘覆盖抽屉（GPUI `details_overlay_mode`）。 */
export function detailsOverlayMode(
  viewportWidth: number,
  navWidth: number,
  detailsWidth: number,
): boolean {
  return (
    viewportWidth - navWidth - PAPER_GAP - 10 - detailsWidth < CONTENT_MIN_WIDTH_WITH_DETAILS
  );
}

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
