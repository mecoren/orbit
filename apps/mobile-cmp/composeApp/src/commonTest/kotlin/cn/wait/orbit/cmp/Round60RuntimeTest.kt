package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.DayPlanPrefs
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.datetime.LocalDateTime
import kotlin.test.Test
import kotlin.test.assertEquals

/** 第六十轮运行时：规划今天预览单槽 memo 与未缓存全表扫描逐项对拍（含偏好/跨分钟/跨日/回滚）。 */
class Round60RuntimeTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun assertPlanMatch(
        repo: OrbitRepository,
        prefs: DayPlanPrefs,
        now: LocalDateTime,
        label: String,
    ) {
        val computed = repo.dayPlanPreviewComputed(prefs, now)
        val cached = repo.dayPlanPreview(prefs, now)
        assertEquals(computed, cached, "$label：dayPlanPreview memo 应与未缓存预览逐项一致")
        assertEquals(computed, repo.dayPlanPreview(prefs, now), "$label：二次读取命中缓存仍一致")
    }

    @Test
    fun dayPlanMemoMatchesUncachedAcrossMutations() {
        val today = LocalDateTime(2026, 12, 24, 9, 30)
        val todayDay = today.date.epochDay()
        val repo = OrbitRepository(MemStorage())
        val prefs = repo.dayPlanPrefs()
        assertPlanMatch(repo, prefs, today, "空库")

        val dueToday = repo.createTask(TaskDraft(title = "今日到期", dueDate = todayDay, dueTime = 10 * 60))
        val overdue = repo.createTask(TaskDraft(title = "逾期", dueDate = todayDay - 2))
        val myDay = repo.createTask(TaskDraft(title = "我的一天", myDay = true, durationMinutes = 45))
        val undated = repo.createTask(TaskDraft(title = "带时长未排期", durationMinutes = 30))
        val done = repo.createTask(TaskDraft(title = "已完成", dueDate = todayDay))
        repo.toggleDone(done)
        assertPlanMatch(repo, prefs, today, "初始建任务")

        repo.setMyDay(myDay, false)
        assertPlanMatch(repo, prefs, today, "移出我的一天")
        repo.setMyDay(myDay, true)
        assertPlanMatch(repo, prefs, today, "加入我的一天")
        repo.setDue(overdue, todayDay)
        assertPlanMatch(repo, prefs, today, "改截止为今天")
        repo.setDue(dueToday, null)
        assertPlanMatch(repo, prefs, today, "清截止转未排期")
        repo.updateTask(undated) { it.copy(durationMinutes = 60) }
        assertPlanMatch(repo, prefs, today, "改预计时长")
        repo.toggleDone(overdue)
        assertPlanMatch(repo, prefs, today, "完成后移出候选")
        repo.softDelete(undated)
        assertPlanMatch(repo, prefs, today, "软删")
        repo.restoreTask(undated)
        assertPlanMatch(repo, prefs, today, "恢复")

        val noOverdue = repo.setDayPlanPrefs(prefs.copy(includeOverdue = false))
        assertPlanMatch(repo, noOverdue, today, "关闭逾期候选偏好")
        val custom = repo.setDayPlanPrefs(noOverdue.copy(granularityMinutes = 30, defaultTaskMinutes = 60))
        assertPlanMatch(repo, custom, today, "改粒度与兜底时长")

        val laterMinute = LocalDateTime(2026, 12, 24, 9, 50)
        assertPlanMatch(repo, custom, laterMinute, "同日分钟推进")
        val nextDay = LocalDateTime(2026, 12, 25, 9, 30)
        assertPlanMatch(repo, custom, nextDay, "跨日口径")

        val snapshot = repo.snapshotForExport()
        val edited =
            snapshot.copy(
                tasks = snapshot.tasks.map { task -> if (task.id == dueToday) task.copy(dueDate = todayDay + 1) else task },
            )
        repo.restore(edited)
        assertPlanMatch(repo, custom, today, "快照回滚（restore 清槽）")
    }
}
