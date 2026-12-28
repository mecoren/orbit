package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.ListFilterKind
import cn.wait.orbit.cmp.data.activeListFilters
import cn.wait.orbit.cmp.data.clearAllListFilters
import cn.wait.orbit.cmp.data.clearListFilter
import cn.wait.orbit.cmp.data.hasActiveListFilters
import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.BottomBarStyle
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.resolveBottomBarStyle
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 第四十七轮：外观底栏样式解析/序列化 + 列表激活筛选摘要纯函数。 */
class Round47FeatureTest {
    @Test
    fun bottomBarStyleResolvesKnownAndUnknownValues() {
        assertEquals(BottomBarStyle.OS4, resolveBottomBarStyle("OS4"))
        assertEquals(BottomBarStyle.FLOATING, resolveBottomBarStyle("floating"))
        assertEquals(BottomBarStyle.CLASSIC, resolveBottomBarStyle(" CLASSIC "))
        assertEquals(BottomBarStyle.OS4, resolveBottomBarStyle(""))
        assertEquals(BottomBarStyle.OS4, resolveBottomBarStyle("unknown"))
    }

    @Test
    fun settingsRoundTripKeepsBottomBarStyleAndLegacyDefault() {
        val json =
            Json {
                encodeDefaults = true
                ignoreUnknownKeys = true
            }
        assertEquals("OS4", AppSettings().bottomBarStyle)
        val encoded = json.encodeToString(AppSettings.serializer(), AppSettings(bottomBarStyle = "FLOATING"))
        assertTrue(encoded.contains("\"bottomBarStyle\":\"FLOATING\""))
        assertEquals("FLOATING", json.decodeFromString(AppSettings.serializer(), encoded).bottomBarStyle)

        // 旧备份缺少该字段：解析回落默认 OS4，不破坏既有数据兼容。
        val legacy = encoded.replace("\"bottomBarStyle\":\"FLOATING\",", "")
        assertEquals("OS4", json.decodeFromString(AppSettings.serializer(), legacy).bottomBarStyle)
    }

    @Test
    fun activeListFilterSummaryBuildsAndClearsEachDimension() {
        val options =
            TaskListOptions(
                keyword = "  Alpha ",
                statusFilter = setOf(TaskStatus.DOING, TaskStatus.PENDING),
                priorityFilter = setOf(3, 1),
                labelFilter = setOf(7L, 2L),
            )
        val filters = activeListFilters(options) { id -> if (id == 7L) "工作" else null }
        assertEquals(
            listOf(
                ListFilterKind.KEYWORD,
                ListFilterKind.STATUS,
                ListFilterKind.PRIORITY,
                ListFilterKind.LABEL,
            ),
            filters.map { it.kind },
        )
        assertEquals("关键词：Alpha", filters[0].label)
        assertEquals("状态：待办、进行中", filters[1].label)
        assertEquals("优先级：低、高", filters[2].label)
        assertEquals("标签：标签#2、工作", filters[3].label)
        assertTrue(hasActiveListFilters(options))

        assertEquals("", clearListFilter(options, ListFilterKind.KEYWORD).keyword)
        assertTrue(clearListFilter(options, ListFilterKind.STATUS).statusFilter.isEmpty())
        assertTrue(clearListFilter(options, ListFilterKind.PRIORITY).priorityFilter.isEmpty())
        assertTrue(clearListFilter(options, ListFilterKind.LABEL).labelFilter.isEmpty())

        val cleared = clearAllListFilters(options)
        assertFalse(hasActiveListFilters(cleared))
        assertFalse(hasActiveListFilters(TaskListOptions(keyword = "   ")))
    }
}
