package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.IncrementalJournal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.flattenSubtasks
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class DataFixStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十七轮数据层审计修复：增量日志默认值回退、远端项目父级映射、今天筛选与复制子任务层级。 */
class Round57DataFixTest {

    @Test
    fun batchFieldPatchKeepsResetsToDefaultsThroughJournalReplay() {
        val repo = OrbitRepository(DataFixStorage())
        val projectId = repo.createProject("项目", "#3B82F6")
        val today = todayLocal().epochDay()
        val first =
            repo.createTask(
                TaskDraft(
                    title = "批量 A",
                    projectId = projectId,
                    dueDate = today,
                    dueTime = 18 * 60,
                    myDay = true,
                    favorite = true,
                ),
            )
        val second =
            repo.createTask(
                TaskDraft(
                    title = "批量 B",
                    projectId = projectId,
                    dueDate = today,
                    dueTime = 18 * 60,
                    myDay = true,
                    favorite = true,
                ),
            )
        val before = repo.data
        repo.batchUpdate(listOf(first, second)) {
            it.copy(dueDate = null, dueTime = null, projectId = null, myDayDate = null, favorite = false)
        }
        val after = repo.data
        val delta = assertNotNull(IncrementalJournal.diff(before, after))
        assertNotNull(delta.batchFields, "两条任务批量清空字段应走 batchFields 紧凑补丁")
        val replayed = IncrementalJournal.apply(before, delta)
        assertEquals(after.tasks, replayed.tasks, "日志回放/重做后批量重置为默认值的字段不得复活旧值")
    }

    @Test
    fun remoteProjectParentIdFollowsRemappedLocalId() {
        val repo = OrbitRepository(DataFixStorage())
        val remote =
            OrbitData(
                nextId = 3,
                projects =
                    listOf(
                        Project(id = 1, uuid = "p-parent", title = "父项目", sortOrder = 0),
                        Project(id = 2, uuid = "p-child", title = "子项目", sortOrder = 1, parentId = 1),
                    ),
            )
        repo.mergeFromRemote(remote)
        val parent = repo.projects.first { it.uuid == "p-parent" }
        val child = repo.projects.first { it.uuid == "p-child" }
        assertTrue(child.id != parent.id)
        assertEquals(parent.id, child.parentId, "同步远端项目父子引用必须随本地 id 重映射，不得指向旧远端 id")
    }

    @Test
    fun duplicateTaskRemapsNestedSubtaskParents() {
        val repo = OrbitRepository(DataFixStorage())
        val sourceId = repo.createTask(TaskDraft(title = "含子任务"))
        repo.addSubtask(sourceId, "A")
        val a = repo.task(sourceId)!!.subtasks.first()
        repo.addSubtask(sourceId, "B", parentId = a.id)

        val copyId = assertNotNull(repo.duplicateTask(sourceId))
        val sourceTask = assertNotNull(repo.task(sourceId))
        val copyTask = assertNotNull(repo.task(copyId))
        val copyA = copyTask.subtasks.first { it.title == "A" }
        val copyB = copyTask.subtasks.first { it.title == "B" }
        assertEquals(copyA.id, copyB.parentId, "复制后的嵌套子任务必须指向副本自己的父级 id")
        assertEquals(
            flattenSubtasks(sourceTask.subtasks).map { it.depth },
            flattenSubtasks(copyTask.subtasks).map { it.depth },
            "复制后子任务树层级应与源任务一致",
        )
        assertTrue(copyA.id != a.id)
    }

    @Test
    fun todayWindowMatchesDueTodayOnly() {
        val repo = OrbitRepository(DataFixStorage())
        val today = todayLocal().epochDay()
        val dueToday = repo.createTask(TaskDraft(title = "今天", dueDate = today))
        val dueTomorrow = repo.createTask(TaskDraft(title = "明天", dueDate = today + 1))
        val conditions = TaskFilterConditions(dueWithinDays = 1)
        assertTrue(TaskQuery.matchesConditions(repo.task(dueToday)!!, conditions, today))
        assertTrue(!TaskQuery.matchesConditions(repo.task(dueTomorrow)!!, conditions, today))
    }
}
