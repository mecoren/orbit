package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 第五十一轮功能覆盖：命令面板新增「切换每日摘要提醒」命令（目录/检索/设置往返）。 */
class Round51FeatureTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    @Test
    fun commandCatalogExposesDigestToggle() {
        val command = CommandCatalog.byId(CommandId.TOGGLE_DIGEST)
        assertEquals("切换每日摘要提醒", command.title)
        assertEquals("动作", command.group)
        assertTrue(
            CommandCatalog.search("摘要").any { it.first.id == CommandId.TOGGLE_DIGEST },
            "搜索「摘要」应命中每日摘要提醒命令",
        )
        assertTrue(
            CommandCatalog.search("digest").any { it.first.id == CommandId.TOGGLE_DIGEST },
            "关键词 digest 应命中每日摘要提醒命令",
        )
        val ids = CommandCatalog.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "命令目录不得重复登记 CommandId")
        assertEquals(CommandId.entries.toSet(), ids.toSet(), "每条 CommandId 都必须登记目录")
    }

    @Test
    fun digestToggleFlipsSettingAndRoundTrips() {
        val repo = OrbitRepository(MemStorage())
        assertFalse(repo.settings.digestEnabled, "每日摘要默认关闭")
        repo.updateSettings { it.copy(digestEnabled = !it.digestEnabled) }
        assertTrue(repo.settings.digestEnabled, "命令切换应开启每日摘要提醒")
        repo.updateSettings { it.copy(digestEnabled = !it.digestEnabled) }
        assertFalse(repo.settings.digestEnabled, "再次切换应恢复关闭")
    }
}
