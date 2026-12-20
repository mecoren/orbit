package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.platform.PendingReminderAction
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.ReminderActionProcessor
import cn.wait.orbit.cmp.data.ShareIntake
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock

private class ShareSpoolMem : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十八轮：分享文本直接 NLP 建任务 + 通知动作后台队列落库。 */
class Round28ShareAndSpoolTest {
    @Test
    fun sharedTextCreatesTaskDirectlyWithParsedFields() {
        val repo = OrbitRepository(ShareSpoolMem())
        val projectId = repo.createProject("工作", "#3B82F6")
        val labelId = repo.createLabel("紧急", "#EF4444")
        val id = ShareIntake.createTaskFromText(repo, "明天 15:00 !3 写周报 #工作 @紧急")
        assertNotNull(id)
        val task = repo.task(id)!!
        assertEquals("写周报", task.title)
        assertEquals(todayLocal().epochDay() + 1, task.dueDate)
        assertEquals(15 * 60, task.dueTime)
        assertEquals(3, task.priority)
        assertEquals(projectId, task.projectId)
        assertTrue(labelId in task.labelIds)
        assertNull(ShareIntake.createTaskFromText(repo, "   "))
        // 纯触发词剥离后标题为空：回退原始文本（对齐 Flutter ShareReceiver）。
        val fallbackId = ShareIntake.createTaskFromText(repo, "明天")
        assertNotNull(fallbackId)
        assertEquals("明天", repo.task(fallbackId)!!.title)
    }

    @Test
    fun notificationActionsApplyIdempotentlyFromSpool() {
        val repo = OrbitRepository(ShareSpoolMem())
        val today = todayLocal().epochDay()
        val id = repo.createTask(TaskDraft(title = "提醒任务", dueDate = today))
        val now = Clock.System.now().toEpochMilliseconds()
        repo.addReminder(id, now - 1_000, intervalMs = 600_000, isConstant = true)
        val reminderId =
            repo
                .task(id)!!
                .reminders
                .first()
                .id

        val snoozeMessage =
            ReminderActionProcessor.apply(
                repo,
                PendingReminderAction(id, reminderId, "snooze30", now),
            )
        assertEquals("已推迟 30 分钟", snoozeMessage)
        val snoozed = repo.task(id)!!.reminders.first()
        assertTrue(snoozed.remindAt >= now + 29 * 60_000L, "推迟后提醒时间应顺延 30 分钟")
        assertTrue(repo.notificationLog("snooze", 10).any { it.taskId == id })

        val doneMessage =
            ReminderActionProcessor.apply(
                repo,
                PendingReminderAction(id, reminderId, "complete", now),
            )
        assertEquals("已完成", doneMessage)
        assertTrue(repo.task(id)!!.done)
        assertTrue(repo.notificationLog("complete", 10).any { it.taskId == id })

        // 重复点击「完成」幂等：已完成任务不会被重新打开，也不重复记日志。
        val logCount = repo.notificationLog("complete", 10).size
        assertNull(ReminderActionProcessor.apply(repo, PendingReminderAction(id, reminderId, "complete", now)))
        assertTrue(repo.task(id)!!.done)
        assertEquals(logCount, repo.notificationLog("complete", 10).size)

        // 提醒/任务不存在时静默忽略，不抛异常。
        assertNull(ReminderActionProcessor.apply(repo, PendingReminderAction(99_999, reminderId, "snooze10", now)))
    }
}
