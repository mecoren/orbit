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
    fun deleteRemovesReminder() {
        val repo = repo()
        val taskId = repo.createTask(TaskDraft(title = "提醒任务"))
        repo.addReminder(taskId, now)
        val id = repo.task(taskId)!!.reminders.single().id
        repo.deleteReminder(taskId, id)
        assertTrue(repo.task(taskId)!!.reminders.isEmpty())
    }
}
