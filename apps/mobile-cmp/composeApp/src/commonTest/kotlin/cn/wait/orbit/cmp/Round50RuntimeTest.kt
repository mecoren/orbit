package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.AppInsights
import cn.wait.orbit.cmp.data.AppInsightsCalc
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** 第五十轮运行时 6.0：小组件 Top-7 增量缓存（insights O(1)）与全表口径逐项对拍。 */
class Round50RuntimeTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun assertInsightsMatch(
        repo: OrbitRepository,
        today: Int,
        label: String,
    ) {
        val expected = AppInsightsCalc.compute(repo.activeTasks, today)
        val actual = repo.insights(today)
        assertEquals(expected.todayActionCount, actual.todayActionCount, "$label：今日待办数应与全表口径一致")
        assertEquals(expected.digestBody, actual.digestBody, "$label：摘要正文应与全表口径逐字一致")
        assertEquals(
            expected.widgetSnapshot.items,
            actual.widgetSnapshot.items,
            "$label：小组件 Top-7 条目应与全表口径逐项一致",
        )
        assertEquals(expected.widgetSnapshot.count, actual.widgetSnapshot.count, "$label：小组件计数一致")
        assertEquals(0L, actual.widgetSnapshot.updatedAt, "$label：updatedAt 口径不变")
    }

    @Test
    fun insightsMatchesFullComputeAcrossMutations() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        val project = repo.createProject("第五十轮", "#3B82F6")

        // 超过 7 条到期候选，混合优先级/截止日/id 顺序，覆盖 Top-7 截断与稳定排序。
        val dueIds = ArrayList<Long>()
        for (index in 0 until 10) {
            dueIds +=
                repo.createTask(
                    TaskDraft(
                        title = "候选 $index",
                        dueDate = today - (index % 4),
                        priority = index % 5,
                        projectId = if (index % 2 == 0) project else null,
                    ),
                )
        }
        repo.createTask(TaskDraft(title = "未来任务", dueDate = today + 2, priority = 5))
        repo.createTask(TaskDraft(title = "无日期", priority = 5))
        val done = repo.createTask(TaskDraft(title = "已完成", dueDate = today, priority = 5))
        repo.toggleDone(done)
        assertInsightsMatch(repo, today, "初始")

        // 编辑非 Top-7 任务（标题/描述）→ 增量路径保持 Top-7。
        val nonTop = dueIds.first { id -> repo.insights(today).widgetSnapshot.items.none { it.id == id } }
        repo.updateTask(nonTop) { it.copy(title = "改名候选", description = "描述") }
        assertInsightsMatch(repo, today, "非 Top-7 改名")

        // 新建高优先级当日任务 → 顶到 Top-7 首位并挤出末尾。
        val urgent = repo.createTask(TaskDraft(title = "最高优先级", dueDate = today, priority = 5))
        assertInsightsMatch(repo, today, "新建最高优先级")
        assertEquals(urgent, repo.insights(today).widgetSnapshot.items.first().id)

        // 修改 Top-7 成员的排序键（优先级/截止日）→ 重算路径与全表一致。
        repo.setPriority(urgent, 0)
        assertInsightsMatch(repo, today, "Top-7 优先级下调")
        repo.setDue(urgent, today - 3)
        assertInsightsMatch(repo, today, "Top-7 改期")

        // Top-7 成员完成 / 软删 / 恢复 / 归档项目 → 候选集收缩与回补。
        repo.toggleDone(urgent)
        assertInsightsMatch(repo, today, "Top-7 完成")
        repo.toggleDone(urgent)
        assertInsightsMatch(repo, today, "Top-7 取消完成")
        repo.softDelete(urgent)
        assertInsightsMatch(repo, today, "Top-7 软删")
        repo.restoreTask(urgent)
        assertInsightsMatch(repo, today, "Top-7 恢复")
        repo.archiveProject(project)
        assertInsightsMatch(repo, today, "项目归档")
        repo.restoreProject(project)
        assertInsightsMatch(repo, today, "项目恢复")

        // 批量完成与恢复。
        repo.batchSetDone(dueIds.take(4))
        assertInsightsMatch(repo, today, "批量完成")
        repo.batchSetDone(emptyList())
        assertInsightsMatch(repo, today, "空批量")

        // 跨日读取：同缓存按日隔离，另一天仍与全表口径一致。
        assertInsightsMatch(repo, today + 1, "次日")
        assertInsightsMatch(repo, today, "回到当日")
    }

    @Test
    fun insightsHotPathReturnsCachedInstanceAndWidgetLimitMatchesBuilder() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        for (index in 0 until 12) {
            repo.createTask(TaskDraft(title = "到期 $index", dueDate = today, priority = index % 6))
        }
        val first = repo.insights(today)
        val second = repo.insights(today)
        assertSame(first, second, "同 revision 同日的 insights 应命中单槽快路径")
        assertEquals(WidgetSnapshotBuilder.LIMIT, first.widgetSnapshot.items.size)
        assertTrue(first.widgetSnapshot.items.zipWithNext().all { (a, b) ->
            a.priority > b.priority || (a.priority == b.priority && (a.id < b.id))
        }, "Top-7 应按优先级降序、id 升序稳定排列")
        assertEquals(first.widgetSnapshot.count, first.todayActionCount)
    }
}
