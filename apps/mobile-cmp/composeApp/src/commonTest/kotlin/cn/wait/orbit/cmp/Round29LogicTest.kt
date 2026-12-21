package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.platform.PendingReminderAction
import cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.ReminderActionProcessor
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.ThemeMode
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.screens.BoardGroupBy
import cn.wait.orbit.cmp.ui.screens.boardColumns
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotSame
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlin.time.Clock

private class Round29Storage(
    initial: String? = null,
) : OrbitStorage {
    private var text: String? = initial

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

private fun round29Repo(): OrbitRepository = OrbitRepository(Round29Storage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

class Round29LogicTest {
    @Test
    fun settingsWritesReuseDerivedTaskIndexesAndTaskWritesInvalidate() {
        val repo = round29Repo()
        val projectId = repo.createProject("工作", "#3B82F6")
        val labelId = repo.createLabel("重要", "#EF4444")
        val taskId =
            repo.createTask(
                TaskDraft(title = "缓存验证", projectId = projectId, labelIds = listOf(labelId)),
            )
        val activeBefore = repo.activeTasks
        val projectsBefore = repo.projects
        val labelsBefore = repo.labels

        // 设置/主题写入保持业务列表引用不变，不应触发 20k 任务索引重建。
        repo.updateSettings { it.copy(themeMode = ThemeMode.DARK) }
        assertSame(activeBefore, repo.activeTasks)
        assertSame(projectsBefore, repo.projects)
        assertSame(labelsBefore, repo.labels)
        assertEquals(1, repo.openCount(projectId))
        assertEquals(taskId, repo.task(taskId)?.id)

        // 任务写路径必须让旧索引失效并反映新状态。
        repo.createTask(TaskDraft(title = "新任务", projectId = projectId))
        assertNotSame(activeBefore, repo.activeTasks)
        assertEquals(2, repo.activeTasks.size)
        assertEquals(2, repo.openCount(projectId))
        assertEquals(1, repo.labelsOf(repo.task(taskId)!!).size)
    }

    @Test
    fun repeatTaskSpawnsNextViaStatusFormAndCreateDone() {
        val repo = round29Repo()
        val today = todayLocal().epochDay()
        // 1) setStatus(DONE) 走统一完成引擎
        val a = repo.createTask(TaskDraft(title = "状态完成", dueDate = today, repeatMode = 1, repeatAfter = 1))
        repo.setStatus(a, TaskStatus.DONE)
        assertTrue(repo.task(a)!!.done)
        val aNext = repo.activeTasks.firstOrNull { it.id != a && it.title == "状态完成" }
        assertEquals(today + 1, aNext?.dueDate)

        // 2) 完整表单编辑：结束条件/每月模式不丢，跨 DONE 派生下一期且次数递减
        val b =
            repo.createTask(
                TaskDraft(title = "表单完成", dueDate = today, repeatMode = 1, repeatAfter = 1),
            )
        repo.updateTaskFromForm(
            b,
            TaskDraft(
                title = "表单完成",
                dueDate = today,
                repeatMode = 1,
                repeatAfter = 1,
                repeatEndType = 2,
                repeatEndParam = 3,
                repeatMonthMode = 1,
                repeatNthWeek = 2,
                status = TaskStatus.DONE,
            ),
        )
        val bDone = repo.task(b)!!
        assertTrue(bDone.done)
        assertEquals(2, bDone.repeatEndType)
        assertEquals(3, bDone.repeatEndParam)
        assertEquals(1, bDone.repeatMonthMode)
        assertEquals(2, bDone.repeatNthWeek)
        val bNext = repo.activeTasks.firstOrNull { it.id != b && it.title == "表单完成" }
        assertEquals(today + 1, bNext?.dueDate)
        assertEquals(2, bNext?.repeatEndParam)

        // 3) 创建即完成同样派生下一期
        val c =
            repo.createTask(
                TaskDraft(
                    title = "创建完成",
                    dueDate = today,
                    repeatMode = 1,
                    repeatAfter = 1,
                    status = TaskStatus.DONE,
                ),
            )
        assertTrue(repo.task(c)!!.done)
        assertEquals(1, repo.activeTasks.count { it.title == "创建完成" && it.id != c })
    }

    @Test
    fun archivedProjectTasksExcludedFromAggregatesButVisibleWhenScoped() {
        val repo = round29Repo()
        val active = repo.createProject("活跃", "#3B82F6")
        val archived = repo.createProject("归档", "#6B7280")
        val visible = repo.createTask(TaskDraft(title = "可见", projectId = active))
        val hidden = repo.createTask(TaskDraft(title = "归档内", projectId = archived))
        repo.archiveProject(archived)

        assertEquals(listOf(visible), repo.activeTasks.map { it.id })
        assertEquals(setOf(visible, hidden), repo.allActiveTasks.map { it.id }.toSet())
        assertEquals(0, repo.openCount(archived))
        assertEquals(1, repo.allOpenTaskCount())
        assertTrue(repo.search("归档内").tasks.isEmpty())
        assertEquals(listOf(visible), repo.search("可见").tasks.map { it.id })
        assertEquals(1, repo.activeTasks.size)
    }

    @Test
    fun snoozeFromSpoolUsesActionTimeAndDropsStaleIntent() {
        val repo = round29Repo()
        val now = Clock.System.now().toEpochMilliseconds()
        val id = repo.createTask(TaskDraft(title = "提醒"))
        repo.addReminder(id, now - 60_000L)
        val reminderId =
            repo
                .task(id)!!
                .reminders
                .first()
                .id
        val actionAt = now - 5 * 60_000L
        val message =
            ReminderActionProcessor.apply(
                repo,
                PendingReminderAction(id, reminderId, "snooze30", actionAt),
                nowMillis = now,
            )
        assertEquals("已推迟 30 分钟", message)
        assertEquals(
            actionAt + 30 * 60_000L,
            repo
                .task(id)!!
                .reminders
                .first()
                .remindAt,
        )

        // 动作发生很久以后才回前台：目标已过期，丢弃意图不改写提醒（避免二次叠加推迟）。
        val before =
            repo
                .task(id)!!
                .reminders
                .first()
                .remindAt
        assertNull(
            ReminderActionProcessor.apply(
                repo,
                PendingReminderAction(id, reminderId, "snooze30", now - 2 * 60 * 60_000L),
                nowMillis = now,
            ),
        )
        assertEquals(
            before,
            repo
                .task(id)!!
                .reminders
                .first()
                .remindAt,
        )
    }

    @Test
    fun csvHasBomAndIcsCarriesCompletedAndTimezone() {
        val repo = round29Repo()
        val today = todayLocal().epochDay()
        val doneId = repo.createTask(TaskDraft(title = "已完成", dueDate = today, dueTime = 9 * 60))
        repo.toggleDone(doneId)
        repo.createTask(TaskDraft(title = "无时刻", dueDate = today + 1))
        val csv = repo.exportCsv()
        assertTrue(csv.startsWith("\uFEFFid,title"))
        assertEquals(2, round29Repo().importCsvPreset(csv, CsvImportPreset.ORBIT).success)
        // ICS：含完成态、VTIMEZONE、UTC DTSTAMP 与本地时区 DUE（纯日期当天 00:00，对齐 core）。
        val ics = repo.exportIcs()
        assertTrue(ics.contains("BEGIN:VTIMEZONE"))
        assertTrue(Regex("DUE;TZID=[^:]+:${icsDate(today + 1)}T000000\\r\\n").containsMatchIn(ics))
        assertTrue(ics.contains("STATUS:COMPLETED"))
        assertTrue(ics.contains("COMPLETED:"))
        assertTrue(Regex("DTSTAMP:\\d{8}T\\d{6}Z").containsMatchIn(ics))
        // 只能导入未删除的 2 条（完成 + 未完成）。
        val preview =
            cn.wait.orbit.cmp.data
                .previewCsvImport(ics, CsvImportPreset.ICS)
        assertEquals(2, preview.stats.success)
    }

    private fun icsDate(day: Int): String {
        val d =
            cn.wait.orbit.cmp.core.time
                .dateFromEpochDay(day)
        return "${d.year}${d.month.number.toString().padStart(2, '0')}${d.day.toString().padStart(2, '0')}"
    }

    @Test
    fun syncPayloadStripsCredentialsAndBusinessSeqIgnoresSettings() {
        val repo = round29Repo()
        val beforeSeq = repo.businessWriteSeq
        repo.updateSettings {
            it.copy(
                deviceId = "my-device-123",
                syncConfig = it.syncConfig.copy(serverUrl = "https://dav.example", username = "u", password = "secret-sync"),
            )
        }
        assertEquals(beforeSeq, repo.businessWriteSeq)
        val payload = repo.exportSyncJson()
        assertFalse(payload.contains("secret-sync"))
        assertFalse(payload.contains("my-device-123"))
        assertTrue(payload.contains("syncConfig"))
        repo.createTask(TaskDraft(title = "业务写"))
        assertEquals(beforeSeq + 1, repo.businessWriteSeq)
    }

    @Test
    fun widgetSnapshotSortsByPriorityThenDue() {
        val repo = round29Repo()
        val today = todayLocal().epochDay()
        val low = repo.createTask(TaskDraft(title = "低", dueDate = today, priority = 1))
        val highLate = repo.createTask(TaskDraft(title = "高晚", dueDate = today + 2, priority = 5))
        val highEarly = repo.createTask(TaskDraft(title = "高早", dueDate = today, priority = 5))
        val snapshot = WidgetSnapshotBuilder.build(repo.activeTasks, today + 2, now = 1L)
        assertEquals(listOf(highEarly, highLate, low), snapshot.items.map { it.id })
    }

    @Test
    fun boardProjectGroupingPreservesTasksAndSkipsEmptyColumns() {
        val repo = round29Repo()
        val work = repo.createProject("工作", "#3B82F6")
        val life = repo.createProject("生活", "#22C55E")
        val a = repo.createTask(TaskDraft(title = "A", projectId = work))
        val b = repo.createTask(TaskDraft(title = "B", projectId = work))
        val c = repo.createTask(TaskDraft(title = "C", projectId = life))
        val d = repo.createTask(TaskDraft(title = "D"))
        val state = OrbitAppState(repo)

        val columns = boardColumns(repo.activeTasks, BoardGroupBy.PROJECT, state)
        val byKey = columns.associateBy { it.key }
        // 看板分组保持传入列表顺序（activeTasks 新任务在前）。
        assertEquals(listOf(b, a), byKey["p$work"]?.tasks?.map { it.id })
        assertEquals(listOf(c), byKey["p$life"]?.tasks?.map { it.id })
        assertEquals(listOf(d), byKey["none"]?.tasks?.map { it.id })
        assertTrue(columns.none { it.tasks.isEmpty() })

        // 状态档同样单遍分组且保留全部任务。
        val statusCols = boardColumns(repo.activeTasks, BoardGroupBy.STATUS, state)
        assertEquals(4, statusCols.sumOf { it.tasks.size })
        assertEquals(
            TaskStatus.PENDING,
            statusCols
                .first { it.key == TaskStatus.PENDING.name }
                .tasks
                .first()
                .status,
        )
    }

    @Test
    fun boardLabelGroupingUsesSmallestLabelAsPrimaryAndKeepsUnlabeled() {
        val repo = round29Repo()
        val first = repo.createLabel("一二三", "#EF4444")
        val second = repo.createLabel("二", "#3B82F6")
        val both = repo.createTask(TaskDraft(title = "双标签", labelIds = listOf(second, first)))
        val onlySecond = repo.createTask(TaskDraft(title = "单标签", labelIds = listOf(second)))
        val none = repo.createTask(TaskDraft(title = "无标签"))
        val state = OrbitAppState(repo)

        val columns = boardColumns(repo.activeTasks, BoardGroupBy.LABEL, state)
        val byKey = columns.associateBy { it.key }
        assertEquals(listOf(both), byKey["lbl:$first"]?.tasks?.map { it.id })
        assertEquals(listOf(onlySecond), byKey["lbl:$second"]?.tasks?.map { it.id })
        assertEquals(listOf(none), byKey["lbl:none"]?.tasks?.map { it.id })
    }
}
