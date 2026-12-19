package cn.wait.orbit.cmp.data

/** 大列表初始窗口与每次加载增量（列表/表格/看板/四象限共用）。 */
const val TASK_WINDOW_PAGE = 200

/** 看板/四象限每列/每格初始窗口（保持宽屏多列首屏轻量，可继续加载）。 */
const val BOARD_WINDOW_PAGE = 60

/** 下一档窗口上限（不超过总量）。 */
fun nextWindowLimit(
    current: Int,
    total: Int,
    page: Int = TASK_WINDOW_PAGE,
): Int = minOf(total, current + page)
