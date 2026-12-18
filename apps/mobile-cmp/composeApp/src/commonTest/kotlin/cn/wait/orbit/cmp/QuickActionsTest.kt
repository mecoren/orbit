package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.QuickActionId
import cn.wait.orbit.cmp.data.QuickActions
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.ReorderHover
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.reorderHover
import cn.wait.orbit.cmp.navigation.OrbitAppState
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class QaStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 快速操作配置容错与重排；快捷输入新语法。 */
class QuickActionsTest {
    private val defaults =
        QuickActions.read(
            QuickActionId.defaultEnabled.map { it.name },
            QuickActionId.defaultHidden.map { it.name },
        )

    @Test
    fun defaultsAndUnknownNamesTolerated() {
        assertEquals(QuickActionId.defaultEnabled, defaults.first)
        assertEquals(QuickActionId.defaultHidden, defaults.second)
        val (on, off) = QuickActions.read(emptyList(), listOf("DUE", "NOT_A_REAL_ACTION"))
        // 未知档忽略；空配置时全部档位落进「更多」（不凭空丢档）
        assertEquals(emptyList(), on)
        assertTrue(QuickActionId.entries.all { it in off })
    }

    @Test
    fun moveAndReorderAreStable() {
        val (on, off) = defaults
        val (on2, off2) = QuickActions.move(QuickActionId.DUE, false, on, off)
        assertEquals(on - QuickActionId.DUE, on2)
        assertEquals(QuickActionId.DUE, off2.last())
        val (on3, _) = QuickActions.move(QuickActionId.DUE, true, on2, off2)
        assertEquals(on.toSet(), on3.toSet())
        assertEquals(QuickActionId.DUE, on3.last())
        assertEquals(listOf(on[1], on[0]) + on.drop(2), QuickActions.reorderWithin(on, 0, 1))
        assertEquals(on, QuickActions.reorderWithin(on, 0, 0))
    }

    @Test
    fun repositoryPersistsQuickActionPrefs() {
        val repo = OrbitRepository(QaStorage())
        val (on, off) = repo.quickActions()
        repo.setQuickActions(off, on)
        val (on2, off2) = repo.quickActions()
        assertEquals(off, on2)
        assertEquals(on, off2)
    }

    @Test
    fun reorderHoverCrossesSectionsAndSupportsEmptyTarget() {
        assertEquals(
            ReorderHover(true, 1),
            reorderHover(fromEnabled = true, fromIndex = 1, enabledCount = 3, hiddenCount = 2, deltaSlots = 0),
        )
        // 启用段最后一行向下拖一格 → 进入隐藏段槽 0；再向下两格 → 隐藏段槽 2（可追加到尾部）。
        assertEquals(
            ReorderHover(false, 0),
            reorderHover(fromEnabled = true, fromIndex = 2, enabledCount = 3, hiddenCount = 2, deltaSlots = 1),
        )
        assertEquals(
            ReorderHover(false, 2),
            reorderHover(fromEnabled = true, fromIndex = 2, enabledCount = 3, hiddenCount = 2, deltaSlots = 3),
        )
        // 隐藏段第一行向上拖 → 回到启用段；空隐藏段也能拖出。
        assertEquals(
            ReorderHover(true, 1),
            reorderHover(fromEnabled = false, fromIndex = 0, enabledCount = 3, hiddenCount = 2, deltaSlots = -2),
        )
        assertEquals(
            ReorderHover(false, 0),
            reorderHover(fromEnabled = true, fromIndex = 1, enabledCount = 2, hiddenCount = 0, deltaSlots = 1),
        )
    }

    @Test
    fun navModulesPersistDisabledOrderAndKeepAtLeastOneEnabled() {
        val repo = OrbitRepository(QaStorage())
        val state = OrbitAppState(repo)
        val enabled = listOf(NavModule.CALENDAR, NavModule.TODAY, NavModule.SETTINGS)
        val disabled = listOf(NavModule.STATS, NavModule.MATRIX, NavModule.TRASH, NavModule.SEARCH, NavModule.SIDEBAR)
        state.updateEnabledModules(enabled, disabled)
        assertEquals(enabled, repo.settings.enabledModules)
        assertEquals(disabled, repo.settings.disabledModules)
        // 重新启用其中一个：读路径过滤已启用项，其余顺序保留。
        state.updateEnabledModules(listOf(NavModule.STATS) + enabled, disabled - NavModule.STATS)
        assertEquals(disabled - NavModule.STATS, repo.settings.disabledModules)
        assertEquals(NavModule.TODAY, state.activeModule)
    }

    @Test
    fun quickParseSupportsBangAndNaturalTimes() {
        val today = LocalDate(2026, 12, 14)
        val bang = QuickParse.parse("交周报 !3", today, emptyList(), emptyList())
        assertEquals(3, bang.priority)
        assertEquals("交周报", bang.title)

        val tonight = QuickParse.parse("看电影 今晚", today, emptyList(), emptyList())
        assertEquals(today.toEpochDays().toInt(), tonight.dueDate)
        // 裸「今晚」只给日期不猜时刻（对齐 Flutter/共享向量「明晚裸词只给日期」）。
        assertEquals(null, tonight.dueTime)

        val afternoon = QuickParse.parse("开会 明天 下午3点", today, emptyList(), emptyList())
        assertEquals(today.toEpochDays().toInt() + 1, afternoon.dueDate)
        assertEquals(15 * 60, afternoon.dueTime)

        val duration = QuickParse.parse("写方案 半小时", today, emptyList(), emptyList())
        assertEquals(30, duration.durationMinutes)

        val weekly = QuickParse.parse("复盘 每周三", today, emptyList(), emptyList())
        assertEquals(7, weekly.repeatDays)
        assertEquals(1 shl 2, weekly.repeatWeekdays)
    }
}
