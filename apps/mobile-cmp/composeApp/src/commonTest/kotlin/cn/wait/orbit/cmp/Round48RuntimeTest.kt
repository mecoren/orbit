package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.pinyin.Pinyin
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.AppInsightsCalc
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SearchCandidates
import cn.wait.orbit.cmp.data.SearchPinyinCache
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** 第四十八轮运行时 5.0：根装配 O(1) 摘要对拍 + 拼音检索倒排候选/回落/精确对拍。 */
class Round48RuntimeTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun assertHomeSummaryMatches(repo: OrbitRepository, today: Int) {
        val expected = AppInsightsCalc.compute(repo.activeTasks, today)
        val actual = repo.homeSummary(today)
        assertEquals(expected.todayActionCount, actual.todayActionCount, "今日待办数应与全表口径一致")
        assertEquals(expected.digestBody, actual.digestBody, "摘要正文应与全表口径逐字一致")
        assertEquals(actual.todayActionCount, actual.dueToday + actual.overdue)
        assertEquals(repo.insights(today).digestBody, actual.digestBody)
        assertSame(actual, repo.homeSummary(today), "同 revision 命中单槽快路径")
    }

    @Test
    fun homeSummaryMatchesFullScanAcrossMutations() {
        val today = todayLocal().epochDay()
        val repo = OrbitRepository(MemStorage())
        val todayTask = repo.createTask(TaskDraft(title = "今天到期", dueDate = today))
        val overdueTask = repo.createTask(TaskDraft(title = "逾期待办", dueDate = today - 2))
        repo.createTask(TaskDraft(title = "未来任务", dueDate = today + 3))
        val noDate = repo.createTask(TaskDraft(title = "无日期"))
        val doneToday = repo.createTask(TaskDraft(title = "今天完成", dueDate = today))
        repo.toggleDone(doneToday)
        assertHomeSummaryMatches(repo, today)

        repo.toggleDone(todayTask)
        assertHomeSummaryMatches(repo, today)

        repo.setDue(noDate, today)
        assertHomeSummaryMatches(repo, today)

        // 归档项目任务从 activeTasks 与摘要直方图同步剔除。
        val projectId = repo.createProject("归档项目", "#3B82F6")
        repo.createTask(TaskDraft(title = "归档内任务", projectId = projectId, dueDate = today - 1))
        repo.archiveProject(projectId)
        assertHomeSummaryMatches(repo, today)

        repo.softDelete(overdueTask)
        assertHomeSummaryMatches(repo, today)

        repo.restoreTask(overdueTask)
        assertHomeSummaryMatches(repo, today)
    }

    private fun expectedPinyinTaskIds(repo: OrbitRepository, query: String): List<Long> {
        val qLower = query.lowercase()
        return repo.activeTasks
            .withIndex()
            .filter { (_, task) ->
                val projection = Pinyin.project(task.title) ?: return@filter false
                Pinyin.matches(qLower, task.title.lowercase(), projection)
            }.sortedWith(
                compareByDescending<IndexedValue<Task>> { it.value.updatedAt }.thenBy { it.index },
            ).map { it.value.id }.take(20)
    }

    private fun expectedPinyinCommentIds(repo: OrbitRepository, query: String): List<Long> {
        val qLower = query.lowercase()
        data class Hit(val taskIndex: Int, val commentIndex: Int, val id: Long, val createdAt: Long)
        return repo.activeTasks
            .withIndex()
            .flatMap { (taskIndex, task) ->
                task.comments.mapIndexedNotNull { commentIndex, comment ->
                    val projection = Pinyin.project(comment.content) ?: return@mapIndexedNotNull null
                    if (!Pinyin.matches(qLower, comment.content.lowercase(), projection)) return@mapIndexedNotNull null
                    Hit(taskIndex, commentIndex, comment.id, comment.createdAt)
                }
            }.sortedWith(
                compareByDescending<Hit> { it.createdAt }.thenBy { it.taskIndex }.thenBy { it.commentIndex },
            ).map { it.id }.take(20)
    }

    @Test
    fun pinyinSearchCandidatesMatchReferenceAcrossHitMissAndComments() {
        val repo = OrbitRepository(MemStorage())
        val work = repo.createTask(TaskDraft(title = "工作总结汇报"))
        val review = repo.createTask(TaskDraft(title = "设计评审会议"))
        repo.createTask(TaskDraft(title = "Phase 1 发布"))
        repo.addComment(review, "阡陌测试")
        repo.addComment(review, "会议纪要总结")

        listOf("gzzj", "gongzuo", "zongjie", "sheji", "g", "huiyi", "zzj", "shejiping", "jiyao", "qianmo").forEach { query ->
            val actual = repo.search(query).tasks.map { it.id }
            assertEquals(expectedPinyinTaskIds(repo, query), actual, "查询 $query 的任务结果应与全表拼音扫描逐项一致")
            val actualComments = repo.search(query).comments.map { it.second.id }
            assertEquals(
                expectedPinyinCommentIds(repo, query),
                actualComments,
                "查询 $query 的评论结果应与全表拼音扫描逐项一致",
            )
        }
        assertTrue(repo.search("gzzj").tasks.any { it.id == work }, "首字母前缀应命中")
        assertTrue(repo.search("zongjie").tasks.any { it.id == work }, "全拼子串应命中")
        assertTrue(repo.search("sheji").tasks.any { it.id == review }, "首字母/全拼应命中")
        assertTrue(repo.search("g").tasks.any { it.id == work }, "单字符应命中")

        val commentHits = repo.search("qianmo").comments
        assertEquals(1, commentHits.size, "评论文本拼音应命中")
        assertEquals(review, commentHits.first().first.id)
        assertTrue(
            repo.search("qianmo").tasks.isEmpty(),
            "仅评论命中时任务段应为空：" + repo.search("qianmo").tasks.map { it.title },
        )

        val miss = repo.search("qzqz")
        assertTrue(miss.tasks.isEmpty() && miss.comments.isEmpty() && miss.projects.isEmpty(), "无候选元组应直接判定未命中")
    }

    @Test
    fun pinyinCandidatesFallbackWhenPostingIsLarge() {
        val many =
            (1L..5000L).map {
                Task(id = it, uuid = "many-$it", title = "性能", createdAt = 0, updatedAt = 0L)
            }
        val cache = SearchPinyinCache.build(many)
        assertTrue(cache.candidates("xingneng") is SearchCandidates.Sequential, "常见词候选超过阈值应回落全表扫描")
        assertTrue(cache.candidates("x") is SearchCandidates.Sequential, "常见单字候选超过阈值应回落全表扫描")
        assertTrue(cache.candidates("qzqz") is SearchCandidates.None, "缺失元组应直接判未命中")
        assertTrue(cache.estimatedBytes() > 0L)

        val small =
            listOf(
                Task(id = 11L, uuid = "s-11", title = "工作总结", createdAt = 0, updatedAt = 0L),
                Task(id = 12L, uuid = "s-12", title = "设计评审", createdAt = 0, updatedAt = 0L),
            )
        val smallCache = SearchPinyinCache.build(small)
        val candidates = smallCache.candidates("gzzj")
        assertTrue(candidates is SearchCandidates.Ids)
        assertTrue((candidates as SearchCandidates.Ids).ids.contains(11L))
        assertTrue(!candidates.ids.contains(12L))
    }
}
