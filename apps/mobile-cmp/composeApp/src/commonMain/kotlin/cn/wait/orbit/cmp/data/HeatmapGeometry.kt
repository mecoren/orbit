package cn.wait.orbit.cmp.data

import kotlin.math.floor

/** 热力图坐标换算（纯逻辑）：像素点 → epochDay，越界 / 月份标签区返回 null。 */
object HeatmapGeometry {
    fun dayAt(
        xPx: Float,
        yPx: Float,
        stepPx: Float,
        labelHeightPx: Float,
        weeks: Int,
        gridStartDay: Int,
        endDay: Int,
    ): Int? {
        if (stepPx <= 0f || weeks <= 0 || yPx < labelHeightPx) return null
        val col = floor(xPx / stepPx).toInt()
        val row = floor((yPx - labelHeightPx) / stepPx).toInt()
        if (col !in 0 until weeks || row !in 0..6) return null
        val day = gridStartDay + col * 7 + row
        return if (day in gridStartDay..endDay) day else null
    }
}
