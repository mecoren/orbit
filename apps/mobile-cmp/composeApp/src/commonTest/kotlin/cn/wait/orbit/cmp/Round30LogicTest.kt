package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.ActivityFormat
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class Round30Storage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十轮逻辑回归：同步 ID 重映射、活动文案、统计/解析/导入边界与子对象时间戳。 */
class Round30LogicTest {
    private fun task(
        id: Long,
        uuid: String = "t-$id",
        projectId: Long? = null,
        labelIds: List<Long> = emptyList(),
        status: TaskStatus = TaskStatus.PENDING,
        doneAt: Int? = null,
        updatedAt: Long = 1,
        createdAt: Int = 1,
    ) = Task(
        id = id,
        uuid = uuid,
        title = "任务$id",
        projectId = projectId,
        labelIds = labelIds,
        status = status,
        doneAt = doneAt,
        createdAt = createdAt,
        updatedAt = updatedAt,
    )

    @Test
    fun mergeFromRemoteRemapsCollidingIdsAndReferences() {
        val repo = OrbitRepository(Round30Storage())
        val localProject = repo.createProject("本地项目", "#111111")
        val localLabel = repo.createLabel("本地标签", "#222222")
        val localTask = repo.createTask(TaskDraft(title = "本地任务", projectId = localProject, labelIds = listOf(localLabel)))

        val remote =
            OrbitData(
                projects = listOf(Project(id = localProject, uuid = "remote-proj", title = "远端项目", updatedAt = 10)),
                labels = listOf(Label(id = localLabel, title = "远端标签", hexColor = "#333333", uuid = "remote-label", updatedAt = 10)),
                tasks =
                    listOf(
                        task(1, uuid = "remote-task-a", projectId = localProject, labelIds = listOf(localLabel), updatedAt = 10),
                        task(2, uuid = "remote-task-b", updatedAt = 10),
                    ),
                templates =
                    listOf(
                        TaskTemplate(
                            id = 1,
                            name = "远端模板",
                            title = "模板",
                            projectId = localProject,
                            labelIds = listOf(localLabel),
                            uuid = "remote-template",
                            updatedAt = 10,
                        ),
                    ),
                savedFilters =
                    listOf(
                        SavedFilter(
                            id = 1,
                            name = "远端筛选",
                            conditions =
                                TaskFilterConditions(
                                    projectIds = setOf(localProject),
                                    labelIds = setOf(localLabel),
                                ),
                            uuid = "remote-filter",
                            updatedAt = 10,
                        ),
                    ),
                relations =
                    listOf(
                        TaskRelation(
                            id = 1,
                            uuid = "remote-rel",
                            taskId = 1,
                            otherTaskId = 2,
                            relationType = "blocks",
                            createdAt = 10,
                            updatedAt = 10,
                        ),
                    ),
                nextId = 3,
            )
        repo.mergeFromRemote(remote, baselineMs = null)

        val allTaskIds = repo.data.tasks.map { it.id }
        assertEquals(allTaskIds.distinct(), allTaskIds, "合并后任务 ID 不得撞号")
        assertEquals(
            repo.data.projects
                .map { it.id }
                .distinct()
                .size,
            repo.data.projects.size,
        )
        val remoteA = repo.data.tasks.first { it.uuid == "remote-task-a" }
        val remoteB = repo.data.tasks.first { it.uuid == "remote-task-b" }
        val remoteProject = repo.data.projects.first { it.uuid == "remote-proj" }
        val remoteLabel = repo.data.labels.first { it.uuid == "remote-label" }
        assertNotEquals(localProject, remoteProject.id)
        assertNotEquals(localLabel, remoteLabel.id)
        assertNotEquals(localTask, remoteA.id)
        assertEquals(
            localProject,
            repo.data.tasks
                .first { it.id == localTask }
                .projectId,
        )
        assertEquals(remoteProject.id, remoteA.projectId)
        assertEquals(listOf(remoteLabel.id), remoteA.labelIds)
        val rel = repo.data.relations.single { it.uuid == "remote-rel" }
        assertEquals(remoteA.id, rel.taskId)
        assertEquals(remoteB.id, rel.otherTaskId)
        val filter = repo.data.savedFilters.single { it.uuid == "remote-filter" }
        assertEquals(setOf(remoteProject.id), filter.conditions.projectIds)
        assertEquals(setOf(remoteLabel.id), filter.conditions.labelIds)
        val template = repo.data.templates.single { it.uuid == "remote-template" }
        assertEquals(remoteProject.id, template.projectId)
        assertEquals(listOf(remoteLabel.id), template.labelIds)
        assertTrue(repo.data.nextId > maxOf(remoteA.id, remoteB.id, remoteProject.id, remoteLabel.id))
    }

    @Test
    fun statsCountsDoneWithoutDoneAtAndClampsYears() {
        val today = todayLocal()
        val futureYear = LocalDate(2100, 1, 1).epochDay()
        val tasks =
            listOf(
                task(1, status = TaskStatus.DONE, doneAt = today.epochDay()),
                task(2, status = TaskStatus.DONE, doneAt = null),
                task(3, status = TaskStatus.PENDING),
                task(4, status = TaskStatus.DONE, doneAt = futureYear),
            )
        val stats = StatsCalc.aggregate(tasks, emptyList(), today.year, today)
        assertEquals(4, stats.total)
        assertEquals(3, stats.done)
        assertEquals(1, stats.pending)
        assertEquals(stats.total, stats.done + stats.pending)
        assertTrue(stats.availableYears.all { it in 1900..today.year })
        assertTrue(futureYear !in stats.availableYears)
    }

    @Test
    fun activityFormatMirrorsFlutterStructuredDetail() {
        assertEquals(
            "更新（优先级：低 → 紧急）",
            ActivityFormat.describe("update", """{"changes":[{"field":"priority","from":1,"to":4}]}"""),
        )
        assertEquals("添加标签「工作」", ActivityFormat.describe("label_add", """{"label":"工作"}"""))
        assertEquals("添加子任务「子项」", ActivityFormat.describe("subtask_add", """{"target":"子项"}"""))
        assertEquals("更新（标题、截止日期）", ActivityFormat.describe("update", """{"fields":["title","due_date"]}"""))
        assertEquals("完成子任务「子项」", ActivityFormat.describe("subtask_done", """{"target":"子项"}"""))
        // 非法/纯文本 detail 回退基础文案（对齐 Flutter describeActivity），不透出原文。
        assertEquals("完成子任务", ActivityFormat.describe("subtask_done", "完成子任务「子项」"))
    }

    @Test
    fun childMutationsBumpParentUpdatedAtAndRestoreDetachesDeletedProject() {
        val repo = OrbitRepository(Round30Storage())
        val today = todayLocal().epochDay()
        val project = repo.createProject("项目", "#123456")
        val id = repo.createTask(TaskDraft(title = "任务", projectId = project))
        repo.updateTask(id) { it.copy(updatedAt = epochDayStartMillis(today - 5)) }
        repo.addSubtask(id, "子任务")
        assertEquals(today, epochDayOfMillis(repo.task(id)!!.updatedAt))
        repo.updateTask(id) { it.copy(updatedAt = epochDayStartMillis(today - 5)) }
        repo.addComment(id, "评论")
        assertEquals(today, epochDayOfMillis(repo.task(id)!!.updatedAt))
        repo.updateTask(id) { it.copy(updatedAt = epochDayStartMillis(today - 5)) }
        repo.addReminder(id, 1_800_000_000_000L)
        assertEquals(today, epochDayOfMillis(repo.task(id)!!.updatedAt))
        repo.updateTask(id) { it.copy(updatedAt = epochDayStartMillis(today - 5)) }
        repo.addAttachment(id, "a.txt", "text/plain", "AA==")
        assertEquals(today, epochDayOfMillis(repo.task(id)!!.updatedAt))

        val deletedProject = repo.createProject("将删除项目", "#654321")
        val other = repo.createTask(TaskDraft(title = "回收站任务", projectId = deletedProject))
        repo.softDelete(other)
        repo.deleteProject(deletedProject)
        repo.restoreTask(other)
        assertNull(repo.task(other)!!.projectId, "恢复任务时所属项目已删除应解绑到未分组")
    }

    @Test
    fun csvImportMatchesOnlyAliveProjectsAndQuickParseRollsCurrentMinute() {
        val repo = OrbitRepository(Round30Storage())
        val dead = repo.createProject("旧项目", "#111111")
        repo.deleteProject(dead)
        val csv = "title,project,due_date\n导入任务,旧项目,\n"
        val stats = repo.importCsvPreset(csv, CsvImportPreset.ORBIT)
        assertEquals(1, stats.success)
        val imported = repo.data.tasks.first { it.title == "导入任务" }
        assertNotEquals(dead, imported.projectId)
        val alive = repo.data.projects.first { it.id == imported.projectId }
        assertNull(alive.deletedAt)

        val today = todayLocal()
        val atTen =
            QuickParse.parse(
                "10:00 开会",
                today,
                emptyList(),
                emptyList(),
                nowMinutes = 10 * 60 + 1,
            )
        assertEquals(today.epochDay() + 1, atTen.dueDate)
        val atTenExact =
            QuickParse.parse(
                "10:00 开会",
                today,
                emptyList(),
                emptyList(),
                nowMinutes = 10 * 60,
            )
        assertEquals(today.epochDay(), atTenExact.dueDate)
    }

    @Test
    fun projectsDueForReviewSortsByOverdueDaysThenTitle() {
        val repo = OrbitRepository(Round30Storage())
        val today = todayLocal().epochDay()
        val a = repo.createProject("B 项目", "#111111")
        val b = repo.createProject("A 项目", "#222222")
        val c = repo.createProject("C 项目", "#333333")
        repo.updateProject(a) { it.copy(reviewIntervalDays = 7, reviewLastAt = today - 10, reviewSnoozeUntil = null) }
        repo.updateProject(b) { it.copy(reviewIntervalDays = 7, reviewLastAt = today - 10, reviewSnoozeUntil = null) }
        repo.updateProject(c) { it.copy(reviewIntervalDays = 7, reviewLastAt = today - 8, reviewSnoozeUntil = null) }
        val ordered = repo.projectsDueForReview().map { it.title }
        assertEquals(listOf("A 项目", "B 项目", "C 项目"), ordered)
    }
}
