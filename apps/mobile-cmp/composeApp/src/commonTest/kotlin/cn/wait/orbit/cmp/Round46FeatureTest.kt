package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.pinyin.Pinyin
import cn.wait.orbit.cmp.core.pinyin.PinyinData
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.ListKey
import cn.wait.orbit.cmp.data.ListKeyboard
import cn.wait.orbit.cmp.data.ListKeyboardAction
import cn.wait.orbit.cmp.data.ListKeyboardState
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TableSortColumn
import cn.wait.orbit.cmp.data.TableSortState
import cn.wait.orbit.cmp.data.TextInputPolicy
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.sortTableTasks
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第四十六轮功能覆盖：拼音/首字母搜索、列表键盘工作流、表格优先级/开始排序、文本输入策略。 */
class Round46FeatureTest {
    private val today = todayLocal().epochDay()

    private class MemoryStorage : OrbitStorage {
        private var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }

        override val supportsJournal: Boolean = true

        override fun appendJournal(line: String) {}

        override fun clearJournal() {}

        override fun writeJournal(text: String) {}
    }

    @Test
    fun pinyinProjectionAndQueryGateMatchCoreSemantics() {
        assertEquals("gong", PinyinData.syllableOf('工'))
        assertEquals("zuo", PinyinData.syllableOf('作'))
        assertEquals("nü", PinyinData.syllableOf('女'))
        val work = Pinyin.project("工作总结")
        assertEquals("gongzuozongjie", work?.full)
        assertEquals("gzzj", work?.initials)
        val mixed = Pinyin.project("设计 2026")
        assertEquals("sheji 2026", mixed?.full)
        assertEquals("sj 2026", mixed?.initials)
        assertNull(Pinyin.project("Phase 1"))
        assertEquals("ling", Pinyin.project("〇")?.full)
        assertTrue(Pinyin.isPinyinQuery("gzzj"))
        assertTrue(Pinyin.isPinyinQuery("GongZuo"))
        assertFalse(Pinyin.isPinyinQuery("工作"))
        assertFalse(Pinyin.isPinyinQuery("gz1"))
        assertFalse(Pinyin.isPinyinQuery(""))
        assertTrue(Pinyin.matches("gzzj", "工作总结", work))
        assertTrue(Pinyin.matches("gongzuo", "工作总结", work))
        assertTrue(Pinyin.matches("gongz", "工作总结", work))
        assertFalse(Pinyin.matches("zzj", "工作总结", work))
        assertTrue(Pinyin.matches("phase", "phase 1", null))
    }

    @Test
    fun repositoryGlobalSearchMergesPinyinHitsWithExactPriority() {
        val repo = OrbitRepository(MemoryStorage())
        val workTask = repo.createTask(TaskDraft(title = "工作总结"))
        val designTask = repo.createTask(TaskDraft(title = "设计评审"))
        val exactTask = repo.createTask(TaskDraft(title = "Alpha 工作总结"))
        repo.createTask(TaskDraft(title = "gongzuo 周报"))
        val commentTask = repo.createTask(TaskDraft(title = "普通任务"))
        repo.addComment(commentTask, "项目周报要发")
        repo.createProject("工作项目", "#3B82F6")

        // 首字母前缀命中：gzzj → 工作总结；全拼子串命中：gongzuo → 工作总结/Alpha 工作总结/工作项目；
        // 精确命中优先（gongzuo 周报 排在最前，且不重复）。
        val initials = repo.search("gzzj")
        assertEquals(listOf("工作总结"), initials.tasks.map { it.title })
        val full = repo.search("gongzuo")
        assertTrue(full.tasks.any { it.id == workTask })
        assertTrue(
            full.tasks
                .map { it.id }
                .distinct()
                .size == full.tasks.size,
            "拼音合并不得重复任务",
        )
        assertEquals("gongzuo 周报", full.tasks.first().title)
        assertTrue(full.projects.any { it.title == "工作项目" }, "项目拼音命中")
        val design = repo.search("sj")
        assertEquals(listOf("设计评审"), design.tasks.map { it.title })
        val comment = repo.search("xmzb")
        assertEquals(listOf("项目周报要发"), comment.comments.map { it.second.content })
        assertEquals(
            commentTask,
            comment.comments
                .first()
                .first.id,
        )
        val exact = repo.search("Alpha")
        assertEquals(listOf(exactTask), exact.tasks.map { it.id })
        assertTrue(exact.tasks.none { it.id == workTask }, "精确查询不应误并拼音结果")

        // 修改标题后拼音投影同步（增量文档重建）。
        repo.updateTask(workTask) { it.copy(title = "发布计划") }
        assertTrue(repo.search("gzzj").tasks.none { it.id == workTask })
        assertEquals(
            listOf("发布计划"),
            repo
                .search("fbjh")
                .tasks
                .filter { it.id == workTask }
                .map { it.title },
        )
        assertEquals(
            designTask,
            repo
                .search("sheji")
                .tasks
                .single { it.id == designTask }
                .id,
        )

        // 拼音命中同样遵守 20 条上限。
        repeat(25) { index -> repo.createTask(TaskDraft(title = "周报 $index")) }
        val capped = repo.search("zb")
        assertTrue(capped.tasks.isNotEmpty())
        assertTrue(capped.tasks.size <= 20, "拼音结果应截断到 20 条")
    }

    @Test
    fun listKeyboardWorkflowMapsKeysAndRangeSelection() {
        val ids = listOf(10L, 20L, 30L, 40L)
        val initial = ListKeyboardState()
        val next = ListKeyboard.handle(ListKey.NEXT, false, ids, initial)
        assertEquals(10L, next.state.cursorId)
        assertEquals(ListKeyboardAction.MOVE, next.action)
        val moved = ListKeyboard.handle(ListKey.NEXT, false, ids, next.state)
        assertEquals(20L, moved.state.cursorId)
        val prev = ListKeyboard.handle(ListKey.PREV, false, ids, moved.state)
        assertEquals(10L, prev.state.cursorId)
        val clamped = ListKeyboard.handle(ListKey.PREV, false, ids, prev.state)
        assertEquals(10L, clamped.state.cursorId)

        // Shift+J 以锚点扩选闭区间并进入多选态。
        val anchorState = ListKeyboardState(cursorId = 20L)
        val range = ListKeyboard.handle(ListKey.NEXT, true, ids, anchorState)
        assertEquals(ListKeyboardAction.MOVE, range.action)
        assertEquals(setOf(20L, 30L), range.state.selectedIds)
        assertTrue(range.state.selectionMode)
        assertEquals(20L, range.state.anchorId)
        val rangeBack = ListKeyboard.handle(ListKey.PREV, true, ids, range.state)
        assertEquals(20L, rangeBack.state.cursorId)
        assertEquals(setOf(20L), rangeBack.state.selectedIds, "Shift 扩选以锚点为界，回退收缩到锚点")
        val rangeBack2 = ListKeyboard.handle(ListKey.PREV, true, ids, rangeBack.state)
        assertEquals(10L, rangeBack2.state.cursorId)
        assertEquals(setOf(10L, 20L), rangeBack2.state.selectedIds)

        // x 切换光标选中；再按取消选中并退出多选。
        val selected = ListKeyboard.handle(ListKey.SELECT, false, ids, moved.state)
        assertEquals(setOf(20L), selected.state.selectedIds)
        assertTrue(selected.state.selectionMode)
        assertEquals(ListKeyboardAction.SELECT, selected.action)
        val unselected = ListKeyboard.handle(ListKey.SELECT, false, ids, selected.state)
        assertFalse(unselected.state.selectionMode)
        assertTrue(unselected.state.selectedIds.isEmpty())
        assertEquals(ListKeyboardAction.UNSELECT, unselected.action)

        // Enter/Space/? 动作透传；Esc 多选清选、非多选返回 BACK；空列表无副作用。
        assertEquals(ListKeyboardAction.OPEN, ListKeyboard.handle(ListKey.OPEN, false, ids, moved.state).action)
        assertEquals(ListKeyboardAction.TOGGLE_DONE, ListKeyboard.handle(ListKey.TOGGLE_DONE, false, ids, moved.state).action)
        assertEquals(ListKeyboardAction.HELP, ListKeyboard.handle(ListKey.HELP, false, ids, moved.state).action)
        val cleared = ListKeyboard.handle(ListKey.ESC, false, ids, selected.state)
        assertEquals(ListKeyboardAction.CLEAR, cleared.action)
        assertTrue(cleared.state.selectedIds.isEmpty() && !cleared.state.selectionMode)
        assertEquals(ListKeyboardAction.BACK, ListKeyboard.handle(ListKey.ESC, false, ids, moved.state).action)
        val empty = ListKeyboard.handle(ListKey.NEXT, false, emptyList(), initial)
        assertEquals(ListKeyboardAction.NONE, empty.action)
        assertNull(empty.state.cursorId)
        assertEquals(listOf(20L, 30L), ListKeyboard.selectionRange(ids, 20L, 30L))
        assertEquals(listOf(20L, 30L), ListKeyboard.selectionRange(ids, 30L, 20L))
        assertTrue(ListKeyboard.selectionRange(ids, 20L, 99L).isEmpty())
    }

    @Test
    fun tableSortPriorityAndStartAndTextInputPolicy() {
        fun task(
            id: Long,
            title: String,
            priority: Int = 0,
            startDate: Int? = null,
            startTime: Int? = null,
            createdAt: Int = id.toInt(),
        ): Task =
            Task(
                id = id,
                uuid = "t-$id",
                title = title,
                priority = priority,
                startDate = startDate,
                startTime = startTime,
                createdAt = createdAt,
                updatedAt = epochDayStartMillis(today),
            )

        val tasks =
            listOf(
                task(1, "无优先级", priority = 0),
                task(2, "高优先级", priority = 5),
                task(3, "中优先级", priority = 3),
            )
        assertEquals(
            listOf("高优先级", "中优先级", "无优先级"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.PRIORITY, SortDirection.DESC), { null }, { null }).map { it.title },
        )
        assertEquals(
            listOf("无优先级", "中优先级", "高优先级"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.PRIORITY, SortDirection.ASC), { null }, { null }).map { it.title },
        )

        val started =
            listOf(
                task(10, "无开始"),
                task(11, "明天 09:30", startDate = today + 1, startTime = 9 * 60 + 30),
                task(12, "今天 08:00", startDate = today, startTime = 8 * 60),
            )
        assertEquals(
            listOf("今天 08:00", "明天 09:30", "无开始"),
            sortTableTasks(started, TableSortState(TableSortColumn.START, SortDirection.ASC), { null }, { null }).map { it.title },
        )
        assertEquals(
            listOf("明天 09:30", "今天 08:00", "无开始"),
            sortTableTasks(started, TableSortState(TableSortColumn.START, SortDirection.DESC), { null }, { null }).map { it.title },
        )
        assertEquals("优先级", TableSortColumn.PRIORITY.label)
        assertEquals("开始", TableSortColumn.START.label)

        assertEquals("5000", TextInputPolicy.MAX_LENGTH.toString())
        assertEquals(5000, TextInputPolicy.limit("x".repeat(6000)).length)
        assertEquals("abc", TextInputPolicy.limit("abc", 3))
        assertEquals("ab", TextInputPolicy.limit("abc", 2))
        assertEquals("", TextInputPolicy.limit("abc", 0))
        assertTrue(TextInputPolicy.isSubmitShortcut(true, true))
        assertFalse(TextInputPolicy.isSubmitShortcut(true, false))
        assertFalse(TextInputPolicy.isSubmitShortcut(false, true))
    }
}
