package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.ActivityFormat
import cn.wait.orbit.cmp.data.CoreBackupCodec
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.RepeatMode
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class Round31Storage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十一轮数据语义回归：冲突恢复/附件保留、子对象活动、重复语义、CSV 时刻与子任务搜索。 */
class Round31LogicTest {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private fun conflict(
        id: Long,
        table: String,
        recordUuid: String,
        loserPayload: String,
    ) = SyncConflict(
        id = id,
        tableName = table,
        recordUuid = recordUuid,
        recordTitle = "冲突$id",
        decision = "lww",
        loserSide = "local",
        winnerSide = "remote",
        loserPayload = loserPayload,
        winnerPayload = loserPayload,
        loserUpdatedAt = 1,
        winnerUpdatedAt = 2,
        createdAt = 100L + id,
    )

    @Test
    fun restoreConflictPreservesAttachments() {
        val repo = OrbitRepository(Round31Storage())
        val id = repo.createTask(TaskDraft(title = "本机附件"))
        assertTrue(repo.addAttachment(id, "a.txt", "text/plain", "AQIDBA=="))
        val local = repo.task(id)!!
        val loser = local.copy(title = "败方标题", attachments = emptyList())
        repo.restore(
            repo.data.copy(
                syncConflicts = listOf(
                    conflict(1, "task", local.uuid, json.encodeToString(Task.serializer(), loser)),
                ),
            ),
        )
        assertTrue(repo.restoreConflict(1))
        val restored = repo.task(id)!!
        assertEquals("败方标题", restored.title)
        assertEquals(1, restored.attachments.size, "恢复任务不得丢失本机附件")
    }

    @Test
    fun restoreConflictSupportsLabelTemplateFilterAndRelation() {
        val repo = OrbitRepository(Round31Storage())
        val labelId = repo.createLabel("标签", "#111111")
        val templateId = repo.createTemplate(TaskTemplate(id = 0, name = "模板", title = "任务"))
        val filterId = repo.createSavedFilter("筛选", TaskFilterConditions())
        val a = repo.createTask(TaskDraft(title = "A"))
        val b = repo.createTask(TaskDraft(title = "B"))
        assertTrue(repo.addRelation(a, b, "relates_to"))
        val label = repo.labels.first { it.id == labelId }
        val template = repo.templates.first { it.id == templateId }
        val filter = repo.savedFilters.first { it.id == filterId }
        val relation = repo.data.relations.first { it.taskId == a }
        repo.restore(
            repo.data.copy(
                syncConflicts = listOf(
                    conflict(
                        1,
                        "label",
                        label.uuid,
                        json.encodeToString(Label.serializer(), label.copy(title = "旧标签")),
                    ),
                    conflict(
                        2,
                        "template",
                        template.uuid,
                        json.encodeToString(TaskTemplate.serializer(), template.copy(name = "旧模板")),
                    ),
                    conflict(
                        3,
                        "saved_filter",
                        filter.uuid,
                        json.encodeToString(SavedFilter.serializer(), filter.copy(name = "旧筛选")),
                    ),
                    conflict(
                        4,
                        "task_relation",
                        relation.uuid,
                        json.encodeToString(TaskRelation.serializer(), relation.copy(relationType = "blocks")),
                    ),
                ),
            ),
        )
        assertTrue(repo.restoreConflict(1))
        assertTrue(repo.restoreConflict(2))
        assertTrue(repo.restoreConflict(3))
        assertTrue(repo.restoreConflict(4))
        assertEquals("旧标签", repo.labels.first { it.id == labelId }.title)
        assertEquals("旧模板", repo.templates.first { it.id == templateId }.name)
        assertEquals("旧筛选", repo.savedFilters.first { it.id == filterId }.name)
        assertEquals("blocks", repo.data.relations.first { it.id == relation.id }.relationType)
    }

    @Test
    fun childActionsWriteFlutterCompatibleActivityAndFormat() {
        val repo = OrbitRepository(Round31Storage())
        val taskId = repo.createTask(TaskDraft(title = "活动"))
        val otherId = repo.createTask(TaskDraft(title = "关联目标"))
        val labelId = repo.createLabel("紧急", "#EF4444")
        repo.toggleLabel(taskId, labelId)
        repo.addSubtask(taskId, "子项")
        val subtaskId = repo.task(taskId)!!.subtasks.single().id
        repo.toggleSubtask(taskId, subtaskId)
        repo.addComment(taskId, "评论内容")
        val commentId = repo.task(taskId)!!.comments.single().id
        repo.deleteComment(taskId, commentId)
        repo.addReminder(taskId, 1_800_000_000_000L)
        val reminderId = repo.task(taskId)!!.reminders.single().id
        repo.deleteReminder(taskId, reminderId)
        assertTrue(repo.addRelation(taskId, otherId))
        repo.deleteRelation(repo.data.relations.first().id)
        repo.addSubtask(taskId, "待删")
        val toDelete = repo.task(taskId)!!.subtasks.last().id
        repo.deleteSubtask(taskId, toDelete)
        repo.softDelete(taskId)
        repo.restoreTask(taskId)

        val activities = repo.task(taskId)!!.activities
        val kinds = activities.map { it.kind }
        listOf(
            "label_add",
            "subtask_add",
            "subtask_done",
            "comment_add",
            "comment_delete",
            "reminder_add",
            "reminder_delete",
            "link_add",
            "link_remove",
            "subtask_delete",
            "delete",
            "restore",
        ).forEach { kind -> assertTrue(kind in kinds, "缺少活动事件 $kind：$kinds") }
        assertEquals("添加标签「紧急」", ActivityFormat.describe(activities.first { it.kind == "label_add" }.kind, activities.first { it.kind == "label_add" }.detail))
        assertEquals("完成子任务「子项」", ActivityFormat.describe("subtask_done", activities.first { it.kind == "subtask_done" }.detail))
    }

    @Test
    fun activityFormatFormatsRepeatRule() {
        val detail =
            """{"mode":2,"after":1,"weekdays":10,"end_type":2,"end_param":3,"from_done":0,"month_mode":0,"nth_week":0}"""
        assertEquals("更新（重复规则：无 → 每周二四（剩 3 次））", ActivityFormat.describe("update", """{"changes":[{"field":"repeat_rule","from":null,"to":$detail}]}"""))
    }

    @Test
    fun repeatSpawnShiftsAllRemindersByRealDeltaAndPreservesTime() {
        val repo = OrbitRepository(Round31Storage())
        val today = todayLocal().epochDay()
        val remindAt = 1_900_000_000_000L
        val id = repo.createTask(
            TaskDraft(
                title = "重复提醒",
                dueDate = today,
                dueTime = 10 * 60,
                repeatMode = RepeatMode.DAILY,
                repeatAfter = 1,
                reminderAt = remindAt,
                reminderConstant = true,
                reminderIntervalMs = 600_000L,
            ),
        )
        val spawned = assertNotNull(repo.toggleDone(id)?.spawned)
        assertEquals(today + 1, spawned.dueDate)
        assertEquals(10 * 60, spawned.dueTime)
        val carried = spawned.reminders.single()
        assertEquals(remindAt + 86_400_000L, carried.remindAt)
        assertTrue(carried.isConstant)
        assertEquals(600_000L, carried.intervalMs)
        val rollover = repo.task(id)!!.activities.any { it.kind == "repeat_rollover" }
        assertTrue(rollover, "重复滚动应写 repeat_rollover 活动")
    }

    @Test
    fun csvRoundTripKeepsDueAndStartTimesAndIncludesArchivedTasks() {
        val repo = OrbitRepository(Round31Storage())
        val today = todayLocal().epochDay()
        val projectId = repo.createProject("归档项目", "#3B82F6")
        val taskId = repo.createTask(
            TaskDraft(
                title = "带时刻任务",
                projectId = projectId,
                dueDate = today + 1,
                dueTime = 14 * 60 + 30,
                startDate = today,
            ),
        )
        repo.updateTask(taskId) { it.copy(startTime = 9 * 60 + 15) }
        repo.archiveProject(projectId)
        val csv = repo.exportCsv(includeDeleted = false)
        assertTrue(csv.contains("带时刻任务"), "归档项目任务不应从导出消失")
        val target = OrbitRepository(Round31Storage())
        assertEquals(1, target.importCsvPreset(csv, CsvImportPreset.ORBIT).success)
        val imported = target.data.tasks.first { it.title == "带时刻任务" }
        assertEquals(today + 1, imported.dueDate)
        assertEquals(14 * 60 + 30, imported.dueTime)
        assertEquals(today, imported.startDate)
        assertEquals(9 * 60 + 15, imported.startTime)
    }

    @Test
    fun searchMatchesSubtaskTitle() {
        val repo = OrbitRepository(Round31Storage())
        val id = repo.createTask(TaskDraft(title = "父任务"))
        repo.addSubtask(id, "子任务关键字")
        val hit = repo.search("子任务关键字")
        assertEquals(listOf(id), hit.tasks.map { it.id })
    }

    @Test
    fun ofs2ReadsOversizedRowSplitAcrossFrames() {
        val big = "a".repeat(CoreBackupCodec.FRAME_PLAIN_MAX + 4096)
        val data =
            OrbitData(
                tasks = listOf(
                    Task(id = 1, uuid = "big-row", title = "超大行", description = big, createdAt = 1, updatedAt = 1),
                ),
            )
        val bytes = CoreBackupCodec.export(data, "secret-123", "dev-test", includeExtension = false)
        val read = CoreBackupCodec.read(bytes, "secret-123")
        val row = read.tables["todo_tasks"]!!.single()
        assertEquals(big.length, row["description"]!!.jsonPrimitive.content.length)
    }

    @Test
    fun ofs2EmptyBackupRoundTrips() {
        val bytes = CoreBackupCodec.export(OrbitData(), "secret-123", "dev-test", includeExtension = false)
        val read = CoreBackupCodec.read(bytes, "secret-123")
        assertTrue(read.tableCounts.values.all { it == 0 })
        assertTrue(read.tables.values.all { it.isEmpty() })
    }
}
