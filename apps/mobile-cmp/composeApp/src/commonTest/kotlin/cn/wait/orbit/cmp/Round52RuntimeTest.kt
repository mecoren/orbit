package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.EisenhowerQuadrant
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.groupEisenhower
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals

/** 第五十二轮运行时 6.2：四象限分桶 O(1) 缓存与全表 groupEisenhower 口径逐桶逐项对拍。 */
class Round52RuntimeTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun assertMatrixMatch(
        repo: OrbitRepository,
        today: Int,
        label: String,
    ) {
        assertEquals(
            groupEisenhower(repo.activeTasks, today),
            repo.eisenhowerBuckets(today),
            "$label：四象限分桶应与全表 groupEisenhower 逐桶逐项一致",
        )
    }

    @Test
    fun eisenhowerBucketsMatchFullGroupingAcrossMutations() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        assertMatrixMatch(repo, today, "空库")

        val project = repo.createProject("第五十二轮", "#3B82F6")
        val urgentImportant =
            repo.createTask(TaskDraft(title = "重要且紧急", dueDate = today - 1, priority = 5, projectId = project))
        val important = repo.createTask(TaskDraft(title = "重要不紧急", dueDate = today + 5, priority = 4))
        val urgent = repo.createTask(TaskDraft(title = "不重要但紧急", dueDate = today, priority = 1))
        val neither = repo.createTask(TaskDraft(title = "不重要不紧急", priority = 0))
        val done = repo.createTask(TaskDraft(title = "已完成", dueDate = today, priority = 5))
        repo.toggleDone(done)
        assertMatrixMatch(repo, today, "初始建任务")
        assertEquals(
            true,
            repo.eisenhowerBuckets(today).getValue(EisenhowerQuadrant.URGENT_IMPORTANT).any { it.id == urgentImportant },
            "逾期 + 高优先级应落入重要且紧急象限",
        )

        repo.setPriority(important, 5)
        assertMatrixMatch(repo, today, "优先级上调")
        repo.setDue(urgent, today + 9)
        assertMatrixMatch(repo, today, "延期出紧急")
        repo.setPriority(neither, 4)
        assertMatrixMatch(repo, today, "无截止重要")
        repo.toggleDone(urgentImportant)
        assertMatrixMatch(repo, today, "完成")
        repo.toggleDone(urgentImportant)
        assertMatrixMatch(repo, today, "取消完成")
        repo.toggleDone(done)
        assertMatrixMatch(repo, today, "已完成取消完成")
        repo.softDelete(important)
        assertMatrixMatch(repo, today, "软删")
        repo.restoreTask(important)
        assertMatrixMatch(repo, today, "恢复")
        repo.batchSetDone(listOf(urgent, neither))
        assertMatrixMatch(repo, today, "批量完成")
        repo.setPriority(urgent, 5)
        repo.toggleDone(urgent)
        assertMatrixMatch(repo, today, "批量后改优先级并取消完成")
        repo.updateTask(urgent) { it.copy(title = "改名不改分组") }
        assertMatrixMatch(repo, today, "改标题")
        assertMatrixMatch(repo, today + 1, "跨日口径")
    }
}
