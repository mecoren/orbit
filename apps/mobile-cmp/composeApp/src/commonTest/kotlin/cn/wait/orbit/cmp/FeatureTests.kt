package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.crypto.EncryptedPayload
import cn.wait.orbit.cmp.core.holiday.HolidayData
import cn.wait.orbit.cmp.core.lunar.LunarCalendar
import cn.wait.orbit.cmp.core.lunar.LunarDate
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskListOptions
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
