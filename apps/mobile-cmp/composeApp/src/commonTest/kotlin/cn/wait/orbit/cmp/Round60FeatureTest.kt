package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** 第六十轮功能覆盖：命令面板补 9 档快捷视图直达与隐藏已完成切换，侧栏/命令共用状态入口。 */
class Round60FeatureTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    @Test
    fun commandCatalogExposesQuickViewsAndHideCompleted() {
        val quickViewIds = listOf(
            CommandId.QUICK_VIEW_MY_DAY,
            CommandId.QUICK_VIEW_TODAY,
            CommandId.QUICK_VIEW_UPCOMING,
            CommandId.QUICK_VIEW_NEXT_7_DAYS,
            CommandId.QUICK_VIEW_ALL,
            CommandId.QUICK_VIEW_OPEN,
            CommandId.QUICK_VIEW_DONE,
            CommandId.QUICK_VIEW_FAVORITE,
            CommandId.QUICK_VIEW_NO_DATE,
        )
        val ids = CommandCatalog.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "命令目录不得重复登记 CommandId")
        assertEquals(CommandId.entries.toSet(), ids.toSet(), "每条 CommandId 都必须登记目录")
        for (id in quickViewIds + CommandId.TOGGLE_HIDE_COMPLETED) {
            assertTrue(id in ids, "$id 应登记进命令目录")
        }
        assertEquals("我的一天", CommandCatalog.byId(CommandId.QUICK_VIEW_MY_DAY).title)
        assertEquals("导航", CommandCatalog.byId(CommandId.QUICK_VIEW_MY_DAY).group)
        assertTrue(
            CommandCatalog.search("我的一天").any { it.first.id == CommandId.QUICK_VIEW_MY_DAY },
            "搜索「我的一天」应命中快捷视图命令",
        )
        assertTrue(
            CommandCatalog.search("favorite").any { it.first.id == CommandId.QUICK_VIEW_FAVORITE },
            "英文关键词 favorite 应命中收藏快捷视图",
        )
        assertTrue(
            CommandCatalog.search("hide completed").any { it.first.id == CommandId.TOGGLE_HIDE_COMPLETED },
            "英文关键词 hide completed 应命中隐藏已完成切换",
        )
        assertTrue(
            CommandCatalog.search("隐藏已完成").any { it.first.id == CommandId.TOGGLE_HIDE_COMPLETED },
            "搜索「隐藏已完成」应命中隐藏已完成切换",
        )
    }

    @Test
    fun openQuickViewBuildsTaskListSpecAndToggleHideCompletedFlipsPreference() {
        val repo = OrbitRepository(MemStorage())
        val state = OrbitAppState(repo)
        state.openQuickView(QuickView.FAVORITE)
        val favorite = assertIs<Screen.TaskList>(state.currentScreen)
        assertEquals(QuickView.FAVORITE, favorite.spec.quickView)
        assertEquals("收藏", favorite.spec.title)
        assertFalse(favorite.spec.showCompletedDefault, "收藏快捷视图默认不展示已完成")

        state.openQuickView(QuickView.DONE)
        val done = assertIs<Screen.TaskList>(state.currentScreen)
        assertEquals(QuickView.DONE, done.spec.quickView)
        assertEquals("已完成", done.spec.title)
        assertTrue(done.spec.showCompletedDefault, "完成档默认展示已完成")

        assertTrue(repo.settings.hideCompleted)
        state.toggleHideCompleted()
        assertFalse(repo.settings.hideCompleted, "首次切换应关闭隐藏已完成")
        state.toggleHideCompleted()
        assertTrue(repo.settings.hideCompleted, "再次切换应恢复隐藏已完成")
    }
}
