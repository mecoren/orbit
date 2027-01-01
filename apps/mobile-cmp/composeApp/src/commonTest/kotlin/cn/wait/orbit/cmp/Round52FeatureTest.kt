package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第五十二轮功能覆盖：命令面板新增「规划今天」命令（对齐 GPUI PlanDay / 排程弹层入口）。 */
class Round52FeatureTest {
    @Test
    fun commandCatalogExposesPlanDay() {
        val command = CommandCatalog.byId(CommandId.PLAN_DAY)
        assertEquals("规划今天", command.title)
        assertEquals("动作", command.group)
        assertTrue(
            CommandCatalog.search("规划今天").any { it.first.id == CommandId.PLAN_DAY },
            "搜索「规划今天」应命中规划今天命令",
        )
        assertTrue(
            CommandCatalog.search("排程").any { it.first.id == CommandId.PLAN_DAY },
            "关键词「排程」应命中规划今天命令",
        )
        val ids = CommandCatalog.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "命令目录不得重复登记 CommandId")
        assertEquals(CommandId.entries.toSet(), ids.toSet(), "每条 CommandId 都必须登记目录")
    }

    @Test
    fun planDayCommandMatchesEnglishAndAliasQueries() {
        for (query in listOf("plan day", "schedule", "作息")) {
            assertTrue(
                CommandCatalog.search(query).any { it.first.id == CommandId.PLAN_DAY },
                "关键词 $query 应命中规划今天命令",
            )
        }
        assertEquals(
            CommandId.PLAN_DAY,
            CommandCatalog.all.first { it.id == CommandId.PLAN_DAY }.id,
            "目录应可反查规划今天命令",
        )
    }
}
