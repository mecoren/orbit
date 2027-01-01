package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第五十八轮功能覆盖：命令面板新增「周回顾」命令（直达逾期 / 无日期 / 停滞三步向导）。 */
class Round58FeatureTest {
    @Test
    fun commandCatalogExposesWeeklyReview() {
        val command = CommandCatalog.byId(CommandId.WEEKLY_REVIEW)
        assertEquals("周回顾", command.title)
        assertEquals("动作", command.group)
        assertTrue(
            CommandCatalog.search("周回顾").any { it.first.id == CommandId.WEEKLY_REVIEW },
            "搜索「周回顾」应命中原生命令",
        )
        val ids = CommandCatalog.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "命令目录不得重复登记 CommandId")
        assertEquals(CommandId.entries.toSet(), ids.toSet(), "每条 CommandId 都必须登记目录")
    }

    @Test
    fun weeklyReviewCommandMatchesEnglishAndAliasQueries() {
        for (query in listOf("weekly review", "review", "逾期", "无日期", "停滞")) {
            assertTrue(
                CommandCatalog.search(query).any { it.first.id == CommandId.WEEKLY_REVIEW },
                "关键词 $query 应命中周回顾命令",
            )
        }
    }
}
