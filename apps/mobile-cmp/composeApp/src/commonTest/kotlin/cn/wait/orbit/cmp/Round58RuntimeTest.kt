package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.REVIEW_STALL_DAYS
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals

/** 第五十八轮运行时：周回顾三组归集单槽 memo 与未缓存归集逐项对拍（含项目范围、停滞与跨日）。 */
class Round58RuntimeTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun assertReviewMatch(
        repo: OrbitRepository,
        today: Int,
        label: String,
        projectId: Long? = null,
    ) {
        val computed = repo.weeklyReviewComputed(today, projectId)
        val cached = repo.weeklyReview(today, projectId)
        assertEquals(computed, cached, "$label：weeklyReview memo 应与未缓存归集逐项一致")
        assertEquals(computed, repo.weeklyReview(today, projectId), "$label：二次读取命中缓存仍一致")
    }

    @Test
    fun weeklyReviewMemoMatchesUncachedAcrossMutations() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        assertReviewMatch(repo, today, "空库")

        val projectA = repo.createProject("第五十八轮 A", "#3B82F6")
        val projectB = repo.createProject("第五十八轮 B", "#3B82F6")
        val overdue = repo.createTask(TaskDraft(title = "逾期", dueDate = today - 2, projectId = projectA))
        val undated = repo.createTask(TaskDraft(title = "无日期", projectId = projectA))
        val normal = repo.createTask(TaskDraft(title = "正常", dueDate = today + 3, projectId = projectB))
        val done = repo.createTask(TaskDraft(title = "已完成", dueDate = today - 3, projectId = projectA))
        repo.toggleDone(done)
        assertReviewMatch(repo, today, "初始建任务")
        assertReviewMatch(repo, today, "项目范围 A", projectId = projectA)
        assertReviewMatch(repo, today, "项目范围 B", projectId = projectB)
        assertReviewMatch(repo, today, "不存在的项目", projectId = 999_999L)

        repo.setDue(undated, today - 1)
        assertReviewMatch(repo, today, "补截止后转逾期")
        repo.setDue(normal, today - 5)
        assertReviewMatch(repo, today, "提前截止")
        repo.toggleDone(overdue)
        assertReviewMatch(repo, today, "完成逾期")
        repo.toggleDone(overdue)
        assertReviewMatch(repo, today, "取消完成")
        repo.softDelete(undated)
        assertReviewMatch(repo, today, "软删")
        repo.restoreTask(undated)
        assertReviewMatch(repo, today, "恢复")
        repo.updateTask(normal) { it.copy(title = "改名") }
        assertReviewMatch(repo, today, "改标题")
        repo.setDue(normal, null)
        assertReviewMatch(repo, today, "清截止转无日期")
        assertReviewMatch(repo, today + 1, "跨日口径")
        assertReviewMatch(repo, today + 1, "跨日项目范围", projectId = projectA)

        // 停滞组需要 updatedAt 早于 7 天前：用快照回滚注入历史时间戳（同时验证 restore 清槽）。
        val staleAt = epochDayStartMillis(today - REVIEW_STALL_DAYS - 2)
        val snapshot = repo.snapshotForExport()
        val aged =
            snapshot.copy(
                tasks = snapshot.tasks.map { task -> if (task.id == overdue) task.copy(updatedAt = staleAt) else task },
            )
        repo.restore(aged)
        assertReviewMatch(repo, today, "回滚注入停滞任务")
        assertEquals(
            true,
            repo.weeklyReview(today).stalled.any { it.id == overdue },
            "updatedAt 早于 7 天前的未完成任务应进入停滞组",
        )
        assertReviewMatch(repo, today, "停滞项目范围", projectId = projectA)

        repo.updateTask(overdue) { it.copy(title = "唤醒") }
        assertReviewMatch(repo, today, "更新后离开停滞组")
    }
}
