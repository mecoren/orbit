package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.ui.components.highlightRanges
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 搜索命中高亮区间：大小写不敏感、不重叠、按起点升序。 */
class HighlightRangesTest {
    @Test
    fun matchesCaseInsensitivelyAndMultipleTimes() {
        assertEquals(listOf(0..2, 6..8), highlightRanges("Orbit orbit", "orb"))
        assertEquals(listOf(3..4, 8..9), highlightRanges("项目 增量 和 增量 计划", "增量"))
    }

    @Test
    fun nonOverlappingFromLeftToRight() {
        assertEquals(listOf(0..1, 2..3), highlightRanges("aaaa", "aa"))
        assertEquals(listOf(1..2, 3..4), highlightRanges("ababa", "ba"))
    }

    @Test
    fun blankOrTooLongQueryYieldsNoRanges() {
        assertTrue(highlightRanges("任务", "").isEmpty())
        assertTrue(highlightRanges("任务", "   ").isEmpty())
        assertTrue(highlightRanges("", "任务").isEmpty())
        assertTrue(highlightRanges("任务", "任务清单").isEmpty())
        assertTrue(highlightRanges("任务", "不存在").isEmpty())
    }

    @Test
    fun queryIsTrimmedBeforeMatching() {
        assertEquals(listOf(0..1), highlightRanges("任务清单", " 任务 "))
    }
}
