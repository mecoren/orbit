package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 第五十轮功能覆盖：命令面板新增「切换触感反馈」命令（目录/检索/设置往返）。 */
class Round50FeatureTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    @Test
    fun commandCatalogExposesHapticToggle() {
        val command = CommandCatalog.byId(CommandId.TOGGLE_HAPTIC)
        assertEquals("切换触感反馈", command.title)
        assertEquals("动作", command.group)
        assertTrue(
            CommandCatalog.search("触感").any { it.first.id == CommandId.TOGGLE_HAPTIC },
            "搜索「触感」应命中触感反馈命令",
        )
        assertTrue(
            CommandCatalog.search("haptic").any { it.first.id == CommandId.TOGGLE_HAPTIC },
            "关键词 haptic 应命中触感反馈命令",
        )
        val ids = CommandCatalog.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "命令目录不得重复登记 CommandId")
        assertEquals(CommandId.entries.toSet(), ids.toSet(), "每条 CommandId 都必须登记目录")
    }

    @Test
    fun hapticToggleFlipsSettingAndRoundTrips() {
        val repo = OrbitRepository(MemStorage())
        assertTrue(repo.settings.hapticFeedback)
        repo.updateSettings { it.copy(hapticFeedback = !it.hapticFeedback) }
        assertFalse(repo.settings.hapticFeedback, "命令切换应关闭触感反馈")
        repo.updateSettings { it.copy(hapticFeedback = !it.hapticFeedback) }
        assertTrue(repo.settings.hapticFeedback, "再次切换应恢复开启")
    }
}
