package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.DigestLogic
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals

/** 第五十一轮运行时 6.1：设置页小组件刷新与每日摘要预览改走 O(1) 缓存，与全表口径逐项对拍。 */
class Round51RuntimeTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun assertWidgetMatch(
        repo: OrbitRepository,
        today: Int,
        now: Long,
        label: String,
    ) {
        val expected = WidgetSnapshotBuilder.build(repo.activeTasks, today, now = now)
        val actual = repo.widgetSnapshot(today, now = now)
        assertEquals(expected.count, actual.count, "$label：小组件计数应与全表口径一致")
        assertEquals(expected.items, actual.items, "$label：小组件 Top-7 条目应与全表口径逐项一致")
        assertEquals(now, actual.updatedAt, "$label：updatedAt 应取本次刷新时刻")
    }

    private fun assertDigestMatch(
        repo: OrbitRepository,
        today: Int,
        label: String,
    ) {
        assertEquals(
            DigestLogic.body(repo.activeTasks, today),
            repo.digestBody(today),
            "$label：每日摘要正文应与全表口径逐字一致",
        )
    }

    @Test
    fun widgetSnapshotMatchesFullBuilderAcrossMutations() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        val project = repo.createProject("第五十一轮", "#3B82F6")
        val dueIds = ArrayList<Long>()
        for (index in 0 until 9) {
            dueIds +=
                repo.createTask(
                    TaskDraft(
                        title = "到期候选 $index",
                        dueDate = today - (index % 3),
                        priority = index % 5,
                        projectId = if (index % 2 == 0) project else null,
                    ),
                )
        }
        repo.createTask(TaskDraft(title = "未来任务", dueDate = today + 2, priority = 5))
        repo.createTask(TaskDraft(title = "无日期任务", priority = 5))
        val done = repo.createTask(TaskDraft(title = "已完成任务", dueDate = today, priority = 5))
        repo.toggleDone(done)
        assertWidgetMatch(repo, today, now = 111L, label = "初始")

        val nonTop = dueIds.first { id -> repo.widgetSnapshot(today, now = 1L).items.none { it.id == id } }
        repo.updateTask(nonTop) { it.copy(title = "改名候选", description = "描述") }
        assertWidgetMatch(repo, today, now = 222L, label = "非 Top-7 改名")

        val urgent = repo.createTask(TaskDraft(title = "最高优先级", dueDate = today, priority = 5))
        assertWidgetMatch(repo, today, now = 333L, label = "新建最高优先级")
        assertEquals(urgent, repo.widgetSnapshot(today, now = 333L).items.first().id)

        repo.setPriority(urgent, 0)
        assertWidgetMatch(repo, today, now = 444L, label = "Top-7 优先级下调")
        repo.setDue(urgent, today - 2)
        assertWidgetMatch(repo, today, now = 555L, label = "Top-7 改期")

        repo.toggleDone(urgent)
        assertWidgetMatch(repo, today, now = 666L, label = "Top-7 完成")
        repo.toggleDone(urgent)
        assertWidgetMatch(repo, today, now = 777L, label = "Top-7 取消完成")

        val last = repo.widgetSnapshot(today, now = 888L).items.last().id
        repo.softDelete(last)
        assertWidgetMatch(repo, today, now = 999L, label = "Top-7 软删")
        repo.restoreTask(last)
        assertWidgetMatch(repo, today, now = 1234L, label = "Top-7 恢复")

        repo.batchSetDone(repo.activeTasks.filter { !it.done }.take(3).map { it.id })
        assertWidgetMatch(repo, today, now = 4321L, label = "批量完成")
    }

    @Test
    fun digestBodyMatchesFullDigestAcrossMutations() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        assertDigestMatch(repo, today, "空库")

        val overdue = repo.createTask(TaskDraft(title = "逾期", dueDate = today - 2))
        val dueToday = repo.createTask(TaskDraft(title = "今日截止", dueDate = today))
        val future = repo.createTask(TaskDraft(title = "未来", dueDate = today + 3))
        repo.createTask(TaskDraft(title = "无日期"))
        assertDigestMatch(repo, today, "初始建任务")

        repo.setDue(overdue, today)
        assertDigestMatch(repo, today, "逾期改今日")
        repo.toggleDone(dueToday)
        assertDigestMatch(repo, today, "完成今日任务")
        repo.toggleDone(dueToday)
        assertDigestMatch(repo, today, "取消完成")
        repo.setDue(future, today - 1)
        assertDigestMatch(repo, today, "未来改逾期")
        repo.softDelete(overdue)
        assertDigestMatch(repo, today, "软删逾期")
        repo.restoreTask(overdue)
        assertDigestMatch(repo, today, "恢复逾期")
    }
}
