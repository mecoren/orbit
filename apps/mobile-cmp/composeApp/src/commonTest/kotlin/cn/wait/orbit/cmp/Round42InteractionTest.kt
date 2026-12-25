package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import cn.wait.orbit.cmp.data.PressHighlight
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.SettingsSearch
import cn.wait.orbit.cmp.navigation.orbitExpansionSourceKey
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** 第四十二轮：参考开源交互升级的纯逻辑断言（共享元素来源键 / 设置搜索 / 按压高光）。 */
class Round42InteractionTest {
    @Test
    fun expansionSourceKeyIsStableAndUniquePerTask() {
        assertEquals("task-row-7", orbitExpansionSourceKey(7))
        assertEquals(orbitExpansionSourceKey(7), orbitExpansionSourceKey(7))
        assertNotEquals(orbitExpansionSourceKey(7), orbitExpansionSourceKey(8))
    }

    @Test
    fun pressHighlightGeometryAndAlpha() {
        val area = Size(100f, 100f)
        assertEquals(Offset(50f, 50f), PressHighlight.center(area, null))
        assertEquals(Offset(10f, 20f), PressHighlight.center(area, Offset(10f, 20f)))

        val start = PressHighlight.radius(area, 0f)
        val full = PressHighlight.radius(area, 1f)
        assertTrue(start > 0f && full > start)
        assertEquals(full, PressHighlight.radius(area, 2f), "进度越界应夹取到终态")

        assertEquals(0f, PressHighlight.alpha(PressHighlight.MAX_ALPHA, 0f))
        assertEquals(PressHighlight.MAX_ALPHA, PressHighlight.alpha(PressHighlight.MAX_ALPHA, 1f))
        assertEquals(PressHighlight.MAX_ALPHA, PressHighlight.alpha(PressHighlight.MAX_ALPHA, 2f))
    }

    @Test
    fun settingsSearchMatchesTitleKeywordsAndAllTokens() {
        assertEquals(Screen.Appearance, SettingsSearch.match("纯黑").single().screen)
        assertEquals(Screen.SyncSettings, SettingsSearch.match("webdav").single().screen)
        assertEquals(Screen.Backup, SettingsSearch.match("备份 恢复").single().screen)
        assertEquals(Screen.About, SettingsSearch.match("更新通道").single().screen)
        assertTrue(SettingsSearch.match("不存在的设置").isEmpty())
        assertTrue(SettingsSearch.match("   ").isEmpty())
    }
}
