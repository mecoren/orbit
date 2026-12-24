package cn.wait.orbit.cmp

import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.ui.components.OrbitWindowClass
import cn.wait.orbit.cmp.ui.components.orbitDetailPaneWidth
import cn.wait.orbit.cmp.ui.components.orbitWindowClass
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第三十九轮阶段二：窗口分级与分栏宽度纯函数回归。 */
class Round39AdaptiveLogicTest {
    @Test
    fun windowClassesSplitAt840And1200() {
        assertEquals(OrbitWindowClass.COMPACT, orbitWindowClass(412.dp))
        assertEquals(OrbitWindowClass.COMPACT, orbitWindowClass(839.dp))
        assertEquals(OrbitWindowClass.MEDIUM, orbitWindowClass(840.dp))
        assertEquals(OrbitWindowClass.MEDIUM, orbitWindowClass(1199.dp))
        assertEquals(OrbitWindowClass.EXPANDED, orbitWindowClass(1200.dp))
        assertEquals(OrbitWindowClass.EXPANDED, orbitWindowClass(1920.dp))
    }

    @Test
    fun detailPaneWidthClampsAndKeepsMasterMinimumAt1200() {
        val available = 1200.dp - 280.dp // Expanded 减去常驻导航轨宽度
        val detail = orbitDetailPaneWidth(available)
        assertTrue(detail >= 360.dp, "详情栏不得小于 360dp：$detail")
        assertTrue(detail <= 480.dp, "详情栏不得大于 480dp：$detail")
        assertTrue(available - detail - 1.dp >= 420.dp, "主栏应至少 420dp：${available - detail - 1.dp}")
        assertEquals(480.dp, orbitDetailPaneWidth(1600.dp))
        assertEquals(360.dp, orbitDetailPaneWidth(720.dp))
    }
}
