package cn.wait.orbit.cmp

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import cn.wait.orbit.cmp.core.theme.orbitColorsFrom
import cn.wait.orbit.cmp.data.HeatmapGeometry
import cn.wait.orbit.cmp.data.SwipePhysics
import top.yukonga.miuix.kmp.theme.darkColorScheme
import top.yukonga.miuix.kmp.theme.lightColorScheme
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第四十一轮阶段三：手势物理、热力图坐标换算与纯黑/高对比主题派生。 */
class Round41ExpressionTest {
    private fun luminance(color: Color): Double {
        fun channel(value: Float): Double {
            val v = value.toDouble()
            return if (v <= 0.03928) v / 12.92 else ((v + 0.055) / 1.055).pow(2.4)
        }
        return 0.2126 * channel(color.red) + 0.7152 * channel(color.green) + 0.0722 * channel(color.blue)
    }

    private fun contrast(
        foreground: Color,
        background: Color,
    ): Double {
        val fg = foreground.compositeOver(background)
        val l1 = luminance(fg)
        val l2 = luminance(background)
        return (max(l1, l2) + 0.05) / (min(l1, l2) + 0.05)
    }

    @Test
    fun swipePhysicsDampsOverscrollAndCommitsByThresholdOrVelocity() {
        val width = 100f
        assertEquals(40f, SwipePhysics.resistance(40f, width))
        assertEquals(-40f, SwipePhysics.resistance(-40f, width))

        val overscroll = SwipePhysics.resistance(200f, width)
        assertTrue(overscroll > width, "越界后应继续跟手而不是硬截断")
        assertTrue(overscroll <= width * (1f + SwipePhysics.MAX_OVERSCROLL_FRACTION) + 0.001f)
        assertEquals(-overscroll, SwipePhysics.resistance(-200f, width))

        assertEquals(0.4f, SwipePhysics.actionProgress(40f, width))
        assertEquals(1f, SwipePhysics.actionProgress(200f, width))
        assertEquals(0f, SwipePhysics.actionProgress(0f, width))

        // 距离阈值直接提交。
        assertEquals(1, SwipePhysics.shouldCommit(60f, 56f, 0f))
        assertEquals(-1, SwipePhysics.shouldCommit(-60f, 56f, 0f))
        assertEquals(0, SwipePhysics.shouldCommit(40f, 56f, 0f))
        // 甩动速度 + 已拉出 45% 阈值也能提交；反向速度不提交。
        assertEquals(1, SwipePhysics.shouldCommit(30f, 56f, SwipePhysics.FLING_COMMIT_VELOCITY + 100f))
        assertEquals(-1, SwipePhysics.shouldCommit(-30f, 56f, -(SwipePhysics.FLING_COMMIT_VELOCITY + 100f)))
        assertEquals(0, SwipePhysics.shouldCommit(30f, 56f, -(SwipePhysics.FLING_COMMIT_VELOCITY + 100f)))
        assertEquals(0, SwipePhysics.shouldCommit(10f, 56f, SwipePhysics.FLING_COMMIT_VELOCITY + 100f))
    }

    @Test
    fun heatmapGeometryMapsPositionToDayAndRejectsOutOfBounds() {
        val step = 14f
        val label = 14f
        val gridStart = 100
        val end = 100 + 6 * 7 + 3
        assertEquals(100, HeatmapGeometry.dayAt(0f, 14f, step, label, weeks = 6, gridStartDay = gridStart, endDay = end))
        assertEquals(100 + 1 * 7 + 2, HeatmapGeometry.dayAt(15f, 43f, step, label, weeks = 6, gridStartDay = gridStart, endDay = end))
        assertNull(HeatmapGeometry.dayAt(10f, 5f, step, label, weeks = 6, gridStartDay = gridStart, endDay = end))
        assertNull(HeatmapGeometry.dayAt(-1f, 20f, step, label, weeks = 6, gridStartDay = gridStart, endDay = end))
        assertNull(HeatmapGeometry.dayAt(100f, 20f, step, label, weeks = 6, gridStartDay = gridStart, endDay = end))
        assertNull(HeatmapGeometry.dayAt(0f, 200f, step, label, weeks = 6, gridStartDay = gridStart, endDay = end))
        assertNull(
            HeatmapGeometry.dayAt(5 * step + 1f, label + 6 * step + 1f, step, label, weeks = 6, gridStartDay = gridStart, endDay = 140),
        )
    }

    @Test
    fun oledBlackAndHighContrastDeriveAccessibleColors() {
        val light = orbitColorsFrom(lightColorScheme(), dark = false)
        val lightHc = orbitColorsFrom(lightColorScheme(), dark = false, oledBlack = true, highContrast = true)
        assertEquals(light.background, lightHc.background, "纯黑模式只在暗色生效")
        assertTrue(lightHc.secondaryText != light.secondaryText)

        val oled = orbitColorsFrom(darkColorScheme(), dark = true, oledBlack = true)
        assertEquals(Color.Black, oled.background)
        assertTrue(oled.surface != oled.background, "卡面与纯黑背景应有近黑层级区分")

        val oledHc = orbitColorsFrom(darkColorScheme(), dark = true, oledBlack = true, highContrast = true)
        for (colors in listOf(lightHc, oledHc)) {
            assertTrue(contrast(colors.titleText, colors.background) >= 7.0, "标题文字应达到 AAA 对比度")
            assertTrue(contrast(colors.bodyText, colors.background) >= 7.0, "正文应达到 AAA 对比度")
            assertTrue(contrast(colors.secondaryText, colors.background) >= 4.5, "次要文字应达到 AA 对比度")
        }
    }
}
