package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.crypto.EncryptedPayload
import cn.wait.orbit.cmp.core.holiday.HolidayData
import cn.wait.orbit.cmp.core.lunar.LunarCalendar
import cn.wait.orbit.cmp.core.lunar.LunarDate
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.nowLocalDateTime
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class MemStorage(initial: String? = null) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

private fun emptyRepo(): OrbitRepository =
    OrbitRepository(MemStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

class LunarAndHolidayTest {
    @Test
    fun springFestivalAndSolarTerm() {
        val lunar = assertNotNull(LunarCalendar.info(LocalDate(2024, 2, 10)))
        assertEquals(1, lunar.month)
        assertEquals(1, lunar.day)
        assertEquals("正月", lunar.monthName)
        assertEquals("初一", lunar.dayName)
        assertEquals("立春", LunarCalendar.info(LocalDate(2024, 2, 4))?.solarTerm)
    }

    @Test
    fun lunarYearLabelFollowsGanzhiAndZodiac() {
        assertEquals("甲辰龙年", LunarCalendar.lunarYearLabel(2024))
        assertEquals("丙午马年", LunarCalendar.lunarYearLabel(2026))
        assertEquals("庚子鼠年", LunarCalendar.lunarYearLabel(2020))
    }

    @Test
    fun repeatSpawnCarriesRemindersShiftedToNextInstance() {
        val repo = emptyRepo()
        val today = cn.wait.orbit.cmp.core.time.todayLocal().epochDay()
        val labelId = repo.createLabel("重复标签", "#111111")
        val taskId = repo.createTask(
            TaskDraft(
                title = "每日站会",
                dueDate = today,
                repeatMode = 1,
                labelIds = listOf(labelId),
                subtaskTitles = listOf("准备议程"),
            ),
        )
        assertTrue(repo.addAttachment(taskId, "note.txt", "text/plain", "aGVsbG8="))
        val parentSubtask = repo.task(taskId)!!.subtasks.single()
        repo.addSubtask(taskId, "确认纪要", parentId = parentSubtask.id)
        val remindAt = kotlin.time.Clock.System.now().toEpochMilliseconds() + 3_600_000L
        repo.addReminder(taskId, remindAt)
        val result = assertNotNull(repo.toggleDone(taskId))
        val spawned = assertNotNull(result.spawned)
        assertEquals(1, spawned.reminders.size)
        assertEquals(remindAt + 86_400_000L, spawned.reminders.first().remindAt)
        assertTrue(spawned.reminders.first().id > taskId)
        assertTrue(result.task.reminders.isEmpty(), "已完成实例不再持有提醒（对齐 core 软删旧行）")
        assertTrue(
            repo.dueReminders(Long.MAX_VALUE).none { it.first.id == taskId },
            "已完成任务不进入到期提醒（仅下一实例可提醒）",
        )
        // 对齐 core plan_next_recurring_instance：下一实例只克隆子任务标题，不复制标签/附件。
        assertTrue(spawned.labelIds.isEmpty(), "下一实例不复制标签")
        assertTrue(spawned.attachments.isEmpty(), "下一实例不复制附件")
        assertEquals(listOf("准备议程", "确认纪要"), spawned.subtasks.map { it.title })
        assertTrue(spawned.subtasks.all { !it.done })
        val clonedParent = spawned.subtasks.first { it.title == "准备议程" }
        val clonedChild = spawned.subtasks.first { it.title == "确认纪要" }
        assertEquals(clonedParent.id, clonedChild.parentId, "嵌套子任务 parentId 应重映射到新父行")
        assertTrue(spawned.subtasks.none { it.id == parentSubtask.id })
        assertTrue(spawned.subtasks.none { it.id == clonedParent.parentId || it.id == parentSubtask.id })
    }

    @Test
    fun completingPlainTaskDropsRemindersAndDueQuerySkipsDoneZombies() {
        val repo = emptyRepo()
        val taskId = repo.createTask(TaskDraft(title = "一次性任务"))
        val remindAt = kotlin.time.Clock.System.now().toEpochMilliseconds() - 1_000L
        repo.addReminder(taskId, remindAt)
        val done = assertNotNull(repo.toggleDone(taskId))
        assertTrue(done.task.reminders.isEmpty(), "普通任务完成同样清空提醒")
        assertTrue(repo.dueReminders(Long.MAX_VALUE).isEmpty())

        // 历史/同步遗留的「已完成 + 未通知提醒」僵尸行：dueReminders 过滤兜底。
        val zombie = Task(
            id = 7,
            uuid = "zombie-7",
            title = "已完成遗留",
            status = TaskStatus.DONE,
            reminders = listOf(cn.wait.orbit.cmp.data.model.Reminder(id = 70, remindAt = 1L)),
            createdAt = 0,
            updatedAt = 0,
        )
        val withZombie = OrbitRepository(
            MemStorage(Json.encodeToString(OrbitData.serializer(), OrbitData(tasks = listOf(zombie), nextId = 100))),
        )
        assertTrue(withZombie.dueReminders(Long.MAX_VALUE).isEmpty())
    }

    @Test
    fun postponeOverdueLandsOnSixPmAndSkipsToTomorrowWhenPast() {
        val repo = emptyRepo()
        val today = todayLocal().epochDay()
        val taskId = repo.createTask(TaskDraft(title = "逾期任务", dueDate = today - 1, dueTime = 9 * 60))
        repo.postponeOverdue(listOf(taskId))
        val task = assertNotNull(repo.task(taskId))
        val now = nowLocalDateTime()
        val expectedDay = if (now.hour * 60 + now.minute >= 18 * 60) today + 1 else today
        assertEquals(expectedDay, task.dueDate)
        assertEquals(18 * 60, task.dueTime)
    }

    @Test
    fun syncMergeMergesLabelsByUuidInsteadOfReplacingTable() {
        val repo = emptyRepo()
        val localId = repo.createLabel("本机标签", "#111111")
        val local = repo.labels.first { it.id == localId }
        val remote = OrbitData(
            labels = listOf(
                local.copy(title = "远端改名", updatedAt = local.updatedAt + 1),
                Label(id = 999, title = "远端新增", hexColor = "#222222", uuid = "remote-label-1", updatedAt = 5),
            ),
            nextId = 1000,
        )
        repo.mergeFromRemote(remote)
        assertEquals(2, repo.labels.size)
        assertEquals("远端改名", repo.labels.first { it.uuid == local.uuid }.title)
        assertNotNull(repo.labels.firstOrNull { it.uuid == "remote-label-1" })
    }

    @Test
    fun plaintextExportStripsSyncCredentialsAndLocalArchives() {
        val repo = emptyRepo()
        repo.updateSettings {
            it.copy(
                syncConfig = SyncConfig(
                    enabled = true,
                    serverUrl = "https://dav.orbit-secret.example",
                    username = "orbit-user-7f",
                    password = "orbit-dav-password-9f",
                    accessKey = "orbit-ak-3c",
                    secretKey = "orbit-sk-5d",
                    syncPassword = "orbit-legacy-pw-1a",
                ),
            )
        }
        repo.logNotification("reminder_due", 1, "测试任务")
        val text = repo.exportJson()
        assertTrue("orbit-dav-password-9f" !in text)
        assertTrue("orbit-sk-5d" !in text)
        assertTrue("dav.orbit-secret.example" !in text)
        // 业务数据仍完整导出
        assertTrue("\"tasks\"" in text)
    }

    @Test
    fun daySubLabelPrioritizesFestivalsThenSolarTermThenLunarDay() {
        // 公历节日优先级最高
        assertEquals("元旦", LunarCalendar.label(LocalDate(2026, 1, 1)))
        assertEquals("国庆节", LunarCalendar.label(LocalDate(2026, 10, 1)))
        // 农历节日（2024-02-10 = 正月初一 春节）
        assertEquals("春节", LunarCalendar.label(LocalDate(2024, 2, 10)))
        // 除夕（2024-02-09 = 腊月三十）
        assertEquals("除夕", LunarCalendar.label(LocalDate(2024, 2, 9)))
        // 中秋（2024-09-17 = 八月十五）
        assertEquals("中秋节", LunarCalendar.label(LocalDate(2024, 9, 17)))
        // 节气优先于普通农历日
        assertEquals("立春", LunarCalendar.label(LocalDate(2024, 2, 4)))
        // 普通日回落农历日名
        assertEquals("初二", LunarCalendar.label(LocalDate(2024, 2, 11)))
    }

    @Test
    fun holidayAutoUpdateFlagPersists() {
        val repo = emptyRepo()
        assertTrue(repo.settings.holidayAutoEnabled)
        repo.updateSettings { it.copy(holidayAutoEnabled = false) }
        assertEquals(false, repo.settings.holidayAutoEnabled)
        repo.saveHolidays(
            listOf(cn.wait.orbit.cmp.data.model.HolidayEntry("2027-01-01", "元旦", true)),
        )
        assertEquals(listOf(2027), repo.holidayYears())
    }

    @Test
    fun embeddedHolidaysCover2026() {
        val jan1 = HolidayData.days.firstOrNull { it.date == "2026-01-01" }
        assertNotNull(jan1)
        assertTrue(jan1.isOffDay)
        assertTrue(HolidayData.days.any { it.date == "2026-02-17" && it.isOffDay })
    }
}

class EncryptionRepositoryTest {
    @Test
    fun enableUnlockWrongPasswordAndDisable() {
        val storage = MemStorage(Json.encodeToString(OrbitData.serializer(), OrbitData()))
        val repo = OrbitRepository(storage)
        repo.createTask(TaskDraft(title = "加密任务"))
        repo.enableEncryption("master-123")
        val plain = storage.text.orEmpty()
        assertTrue(EncryptedPayload.isEncrypted(plain))

        val unlocked = OrbitRepository(storage, "master-123")
        assertEquals(1, unlocked.activeTasks.size)
        assertTrue(unlocked.encrypted)

        assertFailsWith<cn.wait.orbit.cmp.data.WrongPasswordException> {
            OrbitRepository(storage, "wrong-pass")
        }
        assertTrue(unlocked.disableEncryption("master-123"))
        assertTrue(!EncryptedPayload.isEncrypted(storage.text))
        assertEquals(1, OrbitRepository(storage).activeTasks.size)
    }
}

class ImportExportTest {
    @Test
    fun csvRoundTripWithProjectAndLabel() {
        val repo = emptyRepo()
        val projectId = repo.createProject("工作", "#3B82F6")
        val labelId = repo.createLabel("重要", "#EF4444")
        repo.createTask(
            TaskDraft(
                title = "写周报", description = "含,逗号", projectId = projectId,
                priority = 3, dueDate = LocalDate(2026, 12, 20).toEpochDays().toInt(),
                labelIds = listOf(labelId),
            ),
        )
        val csv = repo.exportCsv()
        val target = emptyRepo()
        assertEquals(1, target.importCsv(csv))
        val task = target.activeTasks.first()
        assertEquals("写周报", task.title)
        assertEquals("含,逗号", task.description)
        assertEquals(3, task.priority)
        assertEquals("工作", target.project(task.projectId)?.title)
        assertEquals(listOf("重要"), target.labelsOf(task).map { it.title })
    }

    @Test
    fun icsContainsVtodo() {
        val repo = emptyRepo()
        repo.createTask(TaskDraft(title = "导出任务", dueDate = LocalDate(2026, 12, 20).toEpochDays().toInt()))
        val ics = repo.exportIcs()
        assertTrue(ics.contains("BEGIN:VTODO"))
        assertTrue(ics.contains("SUMMARY:导出任务"))
        assertTrue(ics.contains("END:VCALENDAR"))
    }

    @Test
    fun jsonRoundTripKeepsAttachmentsAndFilters() {
        val repo = emptyRepo()
        val id = repo.createTask(TaskDraft(title = "附件任务"))
        repo.addAttachment(id, "a.txt", "text/plain", "aGVsbG8=")
        repo.createSavedFilter("重要未完成", TaskFilterConditions(priorities = setOf(3, 4), statuses = setOf(TaskStatus.PENDING)))
        val backup = repo.exportJson()
        val restored = emptyRepo()
        assertEquals(1, restored.importJson(backup))
        assertEquals(1, restored.task(id)?.attachments?.size)
        assertEquals(1, restored.data.savedFilters.size)
    }
}

class FilterAndMergeTest {
    @Test
    fun savedFilterConditionsApply() {
        val repo = emptyRepo()
        val p = repo.createProject("P", "#3B82F6")
        repo.createTask(TaskDraft(title = "高优", priority = 4, projectId = p))
        repo.createTask(TaskDraft(title = "低优", priority = 1, projectId = p))
        val spec = TaskListSpec(
            title = "高优",
            conditions = TaskFilterConditions(priorities = setOf(4), projectIds = setOf(p)),
        )
        val result = TaskQuery.filter(repo.activeTasks, spec, TaskListOptions(), setOf(p))
        assertEquals(listOf("高优"), result.map { it.title })
    }

    @Test
    fun mergePicksNewerAndKeepsTombstones() {
        val local = emptyRepo()
        val remote = emptyRepo()
        val id = local.createTask(TaskDraft(title = "旧标题"))
        val localTask = local.task(id)!!
        remote.importJson(local.exportJson())
        remote.updateTask(id) { it.copy(title = "新标题", updatedAt = 99999) }
        local.mergeFromRemote(remote.data)
        assertEquals("新标题", local.task(id)?.title)

        local.softDelete(id)
        assertTrue(local.task(id)!!.inTrash)
        local.mergeFromRemote(remote.data.copy(tasks = remote.data.tasks.filter { it.id != id }))
        assertNotNull(local.task(id), "远端缺失不应复活或删除本地墓碑")
    }
}
