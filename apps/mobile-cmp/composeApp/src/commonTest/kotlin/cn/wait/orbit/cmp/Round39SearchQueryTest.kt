package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.SearchDue
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.SearchTokenKind
import cn.wait.orbit.cmp.data.model.Attachment
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import cn.wait.orbit.cmp.navigation.fuzzyMatch
import cn.wait.orbit.cmp.ui.components.highlightRanges
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第三十九轮阶段三：搜索查询解析/匹配、模糊命令匹配与多词高亮纯逻辑。 */
class Round39SearchQueryTest {
    private val today = 20_000

    private fun task(
        id: Long = 1,
        title: String = "写移动端对齐方案",
        projectId: Long? = 10,
        labels: List<Long> = listOf(5),
        done: Boolean = false,
        due: Int? = today + 1,
        priority: Int = 3,
        reminders: List<Reminder> = listOf(Reminder(1, 1_000L)),
        attachments: List<Attachment> = listOf(Attachment(1, "a.txt", "text/plain", 1, "YQ==", 1)),
        subtasks: List<Subtask> = listOf(Subtask(1, "子任务")),
        description: String? = "包含 Alpha 描述",
    ): Task =
        Task(
            id = id,
            uuid = "t-$id",
            title = title,
            description = description,
            projectId = projectId,
            priority = priority,
            status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
            doneAt = if (done) today else null,
            dueDate = due,
            labelIds = labels,
            reminders = reminders,
            attachments = attachments,
            subtasks = subtasks,
            createdAt = today - 1,
            updatedAt = today.toLong(),
        )

    @Test
    fun plainQueryStaysUnstructured() {
        val q = SearchQuery.parse("Alpha  任务 1")
        assertFalse(q.structured)
        assertEquals(listOf("Alpha", "任务", "1"), q.terms)
        assertTrue(q.excludedTerms.isEmpty())
        assertTrue(q.tokens.isEmpty())
        // 不认识的 key:value 保持普通词（如时间、URL 形态）。
        val unknown = SearchQuery.parse("time:12 https://example.com")
        assertFalse(unknown.structured)
        assertEquals(listOf("time:12", "https://example.com"), unknown.terms)
    }

    @Test
    fun structuredQueryParsesOperatorsQuotesAndExclusions() {
        val raw =
            "\"hello world\" -spam project:工作 tag:重要 is:open due:overdue priority:>=3 has:reminder has:attachment has:subtask"
        val q = SearchQuery.parse(raw)
        assertTrue(q.structured)
        assertEquals(listOf("hello world"), q.terms)
        assertEquals(listOf("spam"), q.excludedTerms)
        assertEquals("工作", q.projectName)
        assertEquals("重要", q.tagName)
        assertEquals(false, q.done)
        assertEquals(SearchDue.OVERDUE, q.due)
        assertEquals(3, q.priorityMin)
        assertTrue(q.hasReminder && q.hasAttachment && q.hasSubtask)
        assertTrue(q.quotedPhrase)
        assertEquals(
            listOf(
                SearchTokenKind.EXCLUDE,
                SearchTokenKind.PROJECT,
                SearchTokenKind.TAG,
                SearchTokenKind.STATUS,
                SearchTokenKind.DUE,
                SearchTokenKind.PRIORITY,
                SearchTokenKind.HAS,
                SearchTokenKind.HAS,
                SearchTokenKind.HAS,
            ),
            q.tokens.map { it.kind },
        )
        assertEquals(listOf("hello world"), q.highlightTerms)
        assertTrue(
            q.tokens
                .first { it.kind == SearchTokenKind.PROJECT }
                .label
                .contains("工作"),
        )
    }

    @Test
    fun removingTokensRebuildsQueryAndClearFiltersKeepsFreeTerms() {
        val q = SearchQuery.parse("Alpha project:工作 tag:重要 is:open due:today p:4 has:subtask -spam")
        val project = q.tokens.first { it.kind == SearchTokenKind.PROJECT }
        val withoutProject = SearchQuery.parse(q.withoutToken(project))
        assertNull(withoutProject.projectName)
        assertEquals("Alpha", withoutProject.terms.single())
        assertEquals("重要", withoutProject.tagName)
        val cleared = SearchQuery.parse(q.clearFilters())
        assertEquals("Alpha", cleared.terms.single())
        assertTrue(cleared.excludedTerms.isEmpty())
        assertFalse(cleared.structured)
    }

    @Test
    fun structuredMatcherAppliesAllOperatorsAndExclusions() {
        val base = task()
        val excluded = SearchQuery.parse("Alpha -beta")
        assertTrue(excluded.matches(base, today, setOf(10L), 5L))
        val wrongProject = SearchQuery.parse("project:个人")
        assertFalse(wrongProject.matches(base, today, setOf(11L), 5L))
        assertTrue(wrongProject.matches(base, today, setOf(10L, 11L), 5L))
        assertFalse(SearchQuery.parse("tag:会议").matches(base, today, setOf(10L), 6L))
        assertTrue(SearchQuery.parse("tag:重要").matches(base, today, setOf(10L), 5L))
        assertFalse(SearchQuery.parse("is:done").matches(base, today, setOf(10L), 5L))
        assertTrue(SearchQuery.parse("is:open").matches(base, today, setOf(10L), 5L))
        assertTrue(SearchQuery.parse("due:week").matches(base, today, setOf(10L), 5L))
        assertFalse(SearchQuery.parse("due:today").matches(base, today, setOf(10L), 5L))
        assertFalse(SearchQuery.parse("due:none").matches(base, today, setOf(10L), 5L))
        assertTrue(SearchQuery.parse("priority:>=3").matches(base, today, setOf(10L), 5L))
        assertFalse(SearchQuery.parse("priority:>=4").matches(base, today, setOf(10L), 5L))
        assertTrue(SearchQuery.parse("p:3").matches(base, today, setOf(10L), 5L))
        assertTrue(SearchQuery.parse("has:reminder has:attachment has:subtask").matches(base, today, setOf(10L), 5L))
        assertFalse(SearchQuery.parse("has:reminder").matches(base.copy(reminders = emptyList()), today, setOf(10L), 5L))
        assertFalse(
            SearchQuery.parse("due:overdue").matches(
                base.copy(dueDate = today - 1, status = TaskStatus.DONE, doneAt = today),
                today,
                setOf(10L),
                5L,
            ),
        )
        assertTrue(SearchQuery.parse("due:overdue").matches(base.copy(dueDate = today - 1), today, setOf(10L), 5L))
    }

    @Test
    fun fuzzyMatchScoresSubsequencesAndReturnsHighlightRanges() {
        val m = fuzzyMatch("xdt", "写移动端对齐方案")
        assertNull(m)
        val hit = fuzzyMatch("移动方案", "写移动端对齐方案")
        assertNotNull(hit)
        assertTrue(hit.score > 0)
        assertTrue(hit.ranges.isNotEmpty())
        assertEquals("写移动端对齐方案".substring(hit.ranges.first().first, hit.ranges.first().last + 1), "移动")
        val exact = fuzzyMatch("新建任务", "新建任务")
        val loose = fuzzyMatch("新建任务", "在侧栏新建一个任务")
        assertNotNull(exact)
        assertNotNull(loose)
        assertTrue(exact.score > loose.score)
        assertTrue(fuzzyMatch("  新 建 ", "新建任务") != null)
        assertNull(fuzzyMatch("不存在", "新建任务"))
    }

    @Test
    fun commandCatalogFiltersByTitleKeywordsAndStableOrder() {
        val blank = CommandCatalog.search(" ")
        assertEquals(CommandCatalog.all.size, blank.size)
        val stats = CommandCatalog.search("统计")
        assertTrue(stats.any { it.first.id == CommandId.GO_STATS })
        val backup = CommandCatalog.search("backup")
        assertTrue(backup.any { it.first.id == CommandId.GO_BACKUP })
        val motion = CommandCatalog.search("减弱动态")
        assertTrue(motion.any { it.first.id == CommandId.TOGGLE_REDUCE_MOTION })
        assertTrue(CommandCatalog.search("zzz-no-such").isEmpty())
    }

    @Test
    fun multiTermHighlightRangesMergeWithoutOverlap() {
        val merged = highlightRanges("写移动端对齐方案与移动测试", listOf("移动", "端对齐", "测试"))
        assertEquals(listOf(1..5, 9..12), merged)
        assertEquals(listOf(0..1), highlightRanges("ab", listOf("a", "b", " ")))
    }
}
