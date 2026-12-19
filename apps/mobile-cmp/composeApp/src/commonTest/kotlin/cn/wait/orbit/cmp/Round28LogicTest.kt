package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.PlannedGroups
import cn.wait.orbit.cmp.data.TASK_WINDOW_PAGE
import cn.wait.orbit.cmp.data.nextWindowLimit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第二十八轮纯逻辑：计划内折叠键解析/切换（对齐 Flutter `todo_planned_collapsed`）。 */
class Round28LogicTest {
    @Test
    fun plannedCollapseParsesKnownKeysAndRoundTrips() {
        assertEquals(emptySet(), PlannedGroups.parse(""))
        assertEquals(setOf("earlier", "later"), PlannedGroups.parse(" earlier,unknown,later "))
        assertEquals("earlier,later", PlannedGroups.encode(setOf("later", "earlier")))
        assertEquals("today,tomorrow", PlannedGroups.toggle(PlannedGroups.toggle("", "today"), "tomorrow"))
        assertEquals("", PlannedGroups.toggle("today", "today"))
        assertEquals("earlier", PlannedGroups.keyForTitle("先前"))
        assertEquals("today", PlannedGroups.keyForTitle("今天"))
        assertEquals("tomorrow", PlannedGroups.keyForTitle("明天"))
        assertEquals("later", PlannedGroups.keyForTitle("稍后"))
        assertNull(PlannedGroups.keyForTitle("未知"))
        assertTrue(PlannedGroups.parse("today,later").containsAll(listOf("today", "later")))
    }

    @Test
    fun windowLimitGrowsByPageAndClampsToTotal() {
        assertEquals(200, TASK_WINDOW_PAGE)
        assertEquals(400, nextWindowLimit(200, 500))
        assertEquals(500, nextWindowLimit(400, 500))
        assertEquals(120, nextWindowLimit(200, 120))
        assertEquals(60, nextWindowLimit(0, 80, 60))
    }
}
