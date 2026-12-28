package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.RecentSearches
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.SearchQuickFilters
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第四十五轮功能覆盖纯逻辑：搜索 2.0 最近搜索清洗/快捷筛选，及列表关键词筛选状态。 */
class Round45FeatureTest {
    private class MemoryStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun repo(): Pair<OrbitRepository, MemoryStorage> {
        val storage = MemoryStorage()
        return OrbitRepository(storage) to storage
    }

    @Test
    fun recentSearchesNormalizeAddRemoveAndLimit() {
        val raw =
            listOf(
                "  Alpha  ",
                "",
                "alpha",
                "Beta\n任务",
                "Gamma" + "x".repeat(200),
                "Delta",
                "epsilon",
                "Zeta",
                "Eta",
                "Theta",
                "Iota",
                "Kappa",
            )
        val normalized = RecentSearches.normalize(raw)
        assertEquals(8, normalized.size, "最近搜索上限应为 8")
        assertEquals("Alpha", normalized[0], "首项应清掉首尾空白")
        assertEquals("Beta 任务", normalized[1], "换行应清洗为空格")
        assertTrue(normalized[2].startsWith("Gamma") && normalized[2].length <= RecentSearches.MAX_LENGTH)
        assertEquals(1, normalized.count { it.equals("alpha", ignoreCase = true) }, "不应保留大小写重复项")

        assertEquals(listOf("New", "alpha", "Beta"), RecentSearches.add("New", listOf("alpha", "Beta", "New")))
        assertEquals(listOf("new", "alpha", "Beta"), RecentSearches.add("new", listOf("alpha", "New", "Beta")))
        assertEquals(listOf("alpha", "Beta"), RecentSearches.remove("new", listOf("alpha", "New", "Beta")))
        assertEquals(emptyList(), RecentSearches.remove("Alpha", listOf("alpha")))
        assertEquals(listOf("alpha"), RecentSearches.add("   \n ", listOf("alpha")))
    }

    @Test
    fun searchQuickFiltersAppendTokensAndParseStructured() {
        for (item in SearchQuickFilters.items) {
            val parsed = SearchQuery.parse(item.token)
            assertTrue(parsed.structured, "快捷筛选 ${item.label} 应解析为结构化查询")
            assertEquals(1, parsed.tokens.size, "快捷筛选 ${item.label} 应解析为单个条件 chip")
            assertTrue(
                parsed.tokens
                    .single()
                    .label
                    .isNotEmpty(),
            )
        }
        assertEquals("is:open", SearchQuickFilters.append("", "is:open"))
        assertEquals("Alpha is:open", SearchQuickFilters.append("  Alpha  ", "is:open"))
        assertEquals("Alpha is:open due:today", SearchQuickFilters.append("Alpha is:open", "due:today"))
        assertEquals("Alpha is:open", SearchQuickFilters.append("Alpha is:open", "is:open"))
    }

    @Test
    fun searchHistoryPersistsThroughAppStateAndStorageRoundTrip() {
        val (repository, storage) = repo()
        val state = OrbitAppState(repository)
        state.rememberSearch("  Alpha  ")
        state.rememberSearch("Beta")
        state.rememberSearch("alpha")
        assertEquals(listOf("alpha", "Beta"), state.recentSearches(), "再次搜索应大小写去重并提前")

        // 重新打开仓库（模拟重启）后设置仍保留，读取时清洗。
        val reloaded = OrbitRepository(storage)
        val reloadedState = OrbitAppState(reloaded)
        assertEquals(listOf("alpha", "Beta"), reloadedState.recentSearches())
        assertEquals(listOf("alpha", "Beta"), reloaded.settings.recentSearches)

        reloadedState.removeRecentSearch("BETA")
        assertEquals(listOf("alpha"), reloadedState.recentSearches())
        reloadedState.clearRecentSearches()
        assertTrue(reloadedState.recentSearches().isEmpty())

        val raw =
            Json {
                encodeDefaults = true
                ignoreUnknownKeys = true
            }.encodeToString(OrbitData.serializer(), OrbitData())
        assertTrue(raw.contains("recentSearches"), "设置 JSON 应带默认 recentSearches 字段")
    }
}
