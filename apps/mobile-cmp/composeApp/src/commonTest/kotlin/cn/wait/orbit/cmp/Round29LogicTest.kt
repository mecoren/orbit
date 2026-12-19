package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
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
import kotlin.test.assertNotSame
import kotlin.test.assertSame
import kotlin.test.assertTrue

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
