package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.ConstantInterval
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class ReminderStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 持续提醒：间隔钳制、开关保留、到点续排。 */
class ReminderTest {
    private val now = 1_800_000_000_000L

    private fun repo(): OrbitRepository = OrbitRepository(ReminderStorage())

    @Test
    fun intervalIsNormalizedAndPreservedWhenDisabled() {
        val repo = repo()
        val id = repo.createTask(TaskDraft(title = "提醒任务"))
        repo.addReminder(id, now, intervalMs = 30_000L, isConstant = true)
        val reminder = repo.task(id)!!.reminders.single()
        assertEquals(ConstantInterval.MIN_MS, reminder.intervalMs)
        assertTrue(reminder.isConstant)

        repo.setReminderConstant(id, reminder.id, isConstant = false)
        val off = repo.task(id)!!.reminders.single()
        assertFalse(off.isConstant)
        assertEquals(ConstantInterval.MIN_MS, off.intervalMs)

        repo.setReminderConstant(id, reminder.id, isConstant = true)
        val on = repo.task(id)!!.reminders.single()
        assertTrue(on.isConstant)
        assertEquals(ConstantInterval.MIN_MS, on.intervalMs)
    }

    @Test
    fun firingAdvancesConstantReminderButNotSingleShot() {
        val repo = repo()
        val taskId = repo.createTask(TaskDraft(title = "提醒任务"))
        repo.addReminder(taskId, now, intervalMs = 10 * 60_000L, isConstant = true)
        val constant = repo.task(taskId)!!.reminders.single()
        repo.markReminderNotified(taskId, constant.id, now = now + 1)
        val advanced = repo.task(taskId)!!.reminders.single()
        assertFalse(advanced.notified)
        assertEquals(now + 1 + 10 * 60_000L, advanced.remindAt)

        repo.addReminder(taskId, now)
        val single = repo.task(taskId)!!.reminders.last()
        repo.markReminderNotified(taskId, single.id, now = now + 1)
        assertTrue(repo.task(taskId)!!.reminders.last().notified)
    }

    @Test
    fun updateReminderMovesTimeAndKeepsConstant() {
        val repo = repo()
        val taskId = repo.createTask(TaskDraft(title = "提醒任务"))
        repo.addReminder(taskId, now, intervalMs = 15 * 60_000L, isConstant = true)
        val id = repo.task(taskId)!!.reminders.single().id
        repo.updateReminder(taskId, id, remindAt = now + 3_600_000L, isConstant = true)
        val updated = repo.task(taskId)!!.reminders.single()
        assertEquals(now + 3_600_000L, updated.remindAt)
        assertEquals(id, updated.id)
        assertEquals(15 * 60_000L, updated.intervalMs)
        assertTrue(updated.isConstant)
    }

    @Test
    fun constantIntervalLabelRoundsToNearestMinute() {
        // 对齐 Flutter `(normalized / 60000).round()`。
        assertEquals("每 2 分钟", ConstantInterval.label(90_000L))
        assertEquals("每 5 分钟", ConstantInterval.label(ConstantInterval.DEFAULT_MS))
        assertEquals("每 1 小时", ConstantInterval.label(60 * 60_000L))
    }

    @Test
    fun formEditReplacesOnlyFirstReminderByTime() {
        val repo = repo()
        val taskId = repo.createTask(TaskDraft(title = "提醒任务"))
        repo.addReminder(taskId, now)
        repo.addReminder(taskId, now + 3_600_000L)
        val (first, second) = repo.task(taskId)!!.reminders.map { it.id }
        repo.updateTaskFromForm(taskId, TaskDraft(title = "提醒任务", reminderAt = now + 7_200_000L))
        val reminders = repo.task(taskId)!!.reminders
        assertEquals(2, reminders.size)
        assertEquals(listOf(first, second), reminders.map { it.id }, "编辑首条后其余提醒顺序与 id 不变")
        assertEquals(now + 7_200_000L, reminders.first { it.id == first }.remindAt)
        assertEquals(now + 3_600_000L, reminders.first { it.id == second }.remindAt)
    }

    @Test
    fun deleteRemovesReminder() {
        val repo = repo()
        val taskId = repo.createTask(TaskDraft(title = "提醒任务"))
        repo.addReminder(taskId, now)
        val id = repo.task(taskId)!!.reminders.single().id
        repo.deleteReminder(taskId, id)
        assertTrue(repo.task(taskId)!!.reminders.isEmpty())
    }
}
