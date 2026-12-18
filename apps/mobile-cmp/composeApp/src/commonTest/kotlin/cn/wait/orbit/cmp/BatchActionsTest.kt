package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.BatchActions
import cn.wait.orbit.cmp.data.BatchReschedule
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.RepeatMode
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class BatchMemStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

private fun batchDay(
    y: Int,
    m: Int,
    d: Int,
): Int = LocalDate(y, m, d).epochDay()

/** 第二十八轮：批量操作双向派生（对齐 Flutter batch_actions.dart）与快捷改期档。 */
class BatchActionsTest {
    @Test
    fun targetsDeriveBidirectionallyFromSelection() {
        val repo = OrbitRepository(BatchMemStorage())
        val today = todayLocal().epochDay()
        val a = repo.createTask(TaskDraft(title = "a", dueDate = today, priority = 1))
        val b = repo.createTask(TaskDraft(title = "b", dueDate = today, priority = 2))
        val selected = listOf(repo.task(a)!!, repo.task(b)!!)

        assertTrue(BatchActions.toggleDoneTarget(selected), "含未完成 → 统一完成")
        assertTrue(BatchActions.statusToDoingTarget(selected), "含未完成 → 推进进行中")
        assertTrue(BatchActions.myDayJoinTarget(selected, today), "全不在今天 → 加入")
        assertTrue(BatchActions.myDayJoinTarget(selected, today + 1), "均不在指定日 → 加入")
        assertTrue(BatchActions.favoriteTarget(selected))

        repo.batchUpdate(
            listOf(a, b),
        ) { it.copy(favorite = true, myDayDate = today, status = cn.wait.orbit.cmp.data.model.TaskStatus.DONE) }
        val done = listOf(repo.task(a)!!, repo.task(b)!!)
        assertFalse(BatchActions.toggleDoneTarget(done), "全完成 → 取消完成")
        assertFalse(BatchActions.statusToDoingTarget(done), "全完成 → 移回待办")
        assertFalse(BatchActions.myDayJoinTarget(done, today), "全在今天 → 移出")
        assertFalse(BatchActions.favoriteTarget(done), "全收藏 → 取消收藏")
    }

    @Test
    fun rescheduleChoicesUseNextMondayAndClear() {
        val saturday = batchDay(2026, 12, 19)
        val monday = batchDay(2026, 12, 21)
        assertEquals(saturday, BatchActions.rescheduleDay(BatchReschedule.TODAY, saturday))
        assertEquals(saturday + 1, BatchActions.rescheduleDay(BatchReschedule.TOMORROW, saturday))
        assertEquals(monday, BatchActions.rescheduleDay(BatchReschedule.NEXT_WEEK, saturday))
        assertEquals(monday + 7, BatchActions.rescheduleDay(BatchReschedule.NEXT_WEEK, monday))
        assertNull(BatchActions.rescheduleDay(BatchReschedule.CLEAR, saturday))
        assertEquals(18 * 60, BatchActions.DUE_TIME_MINUTES)
    }

    @Test
    fun batchCompleteAdvancesRepeatingTasksAndReopensOnSecondCall() {
        val repo = OrbitRepository(BatchMemStorage())
        val today = todayLocal().epochDay()
        val normal = repo.createTask(TaskDraft(title = "普通", dueDate = today))
        val repeating =
            repo.createTask(
                TaskDraft(title = "每天", dueDate = today, repeatMode = RepeatMode.DAILY, repeatAfter = 1),
            )

        val first = repo.batchSetDone(listOf(normal, repeating))
        assertTrue(first.targetDone)
        assertEquals(2, first.changed)
        assertEquals(1, first.spawned)
        assertTrue(repo.task(normal)!!.done)
        assertTrue(repo.task(repeating)!!.done)
        val spawned = repo.activeTasks.firstOrNull { it.title == "每天" && !it.done }
        assertTrue(spawned != null, "重复任务批量完成应生成下一实例")
        assertEquals(today + 1, spawned!!.dueDate)

        val second = repo.batchSetDone(listOf(normal, repeating))
        assertFalse(second.targetDone)
        assertEquals(2, second.changed)
        assertEquals(0, second.spawned)
        assertFalse(repo.task(normal)!!.done)
        assertFalse(repo.task(repeating)!!.done)
    }

    @Test
    fun batchRescheduleWritesQuickChoicesAtSixPm() {
        val repo = OrbitRepository(BatchMemStorage())
        val today = todayLocal().epochDay()
        val id = repo.createTask(TaskDraft(title = "待改期", dueDate = today + 2, dueTime = 9 * 60))

        repo.batchReschedule(listOf(id), BatchReschedule.TODAY)
        assertEquals(today, repo.task(id)!!.dueDate)
        assertEquals(18 * 60, repo.task(id)!!.dueTime)

        repo.batchReschedule(listOf(id), BatchReschedule.TOMORROW)
        assertEquals(today + 1, repo.task(id)!!.dueDate)
        assertEquals(18 * 60, repo.task(id)!!.dueTime)

        repo.batchReschedule(listOf(id), BatchReschedule.NEXT_WEEK)
        val nextMonday =
            dateFromEpochDay(today).let { d ->
                val iso = d.dayOfWeek.ordinal + 1
                today + (8 - iso)
            }
        assertEquals(nextMonday, repo.task(id)!!.dueDate)
        assertEquals(18 * 60, repo.task(id)!!.dueTime)

        repo.batchReschedule(listOf(id), BatchReschedule.CLEAR)
        assertNull(repo.task(id)!!.dueDate)
        assertNull(repo.task(id)!!.dueTime)
    }
}
