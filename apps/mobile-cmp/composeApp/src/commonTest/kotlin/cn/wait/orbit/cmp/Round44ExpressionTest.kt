package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.CompletionFeedback
import cn.wait.orbit.cmp.data.MotionDirection
import cn.wait.orbit.cmp.data.motionDirection
import cn.wait.orbit.cmp.data.motionDirectionForDelta
import cn.wait.orbit.cmp.data.motionDirectionSign
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第四十四轮 UI 表现力：方向感知转场方向与完成反馈曲线纯函数。 */
class Round44ExpressionTest {
    @Test
    fun motionDirectionMapsOrdinalAndCalendarDelta() {
        assertEquals(MotionDirection.NONE, motionDirection(2, 2))
        assertEquals(MotionDirection.FORWARD, motionDirection(0, 1))
        assertEquals(MotionDirection.BACKWARD, motionDirection(3, 1))
        assertEquals(MotionDirection.FORWARD, motionDirectionForDelta(1))
        assertEquals(MotionDirection.BACKWARD, motionDirectionForDelta(-1))
        assertEquals(MotionDirection.NONE, motionDirectionForDelta(0))
        assertEquals(1f, motionDirectionSign(MotionDirection.FORWARD))
        assertEquals(-1f, motionDirectionSign(MotionDirection.BACKWARD))
        assertEquals(0f, motionDirectionSign(MotionDirection.NONE))
    }

    @Test
    fun completionFeedbackFlashFadesOutAndPopPeaksAtMidpoint() {
        assertEquals(CompletionFeedback.MAX_FLASH_ALPHA, CompletionFeedback.flashAlpha(0f))
        val half = CompletionFeedback.flashAlpha(0.5f)
        assertTrue(half < CompletionFeedback.MAX_FLASH_ALPHA && half > 0f)
        assertEquals(0f, CompletionFeedback.flashAlpha(1f))
        // 单调递减（含越界钳制）。
        var previous = CompletionFeedback.flashAlpha(0f)
        for (step in 1..20) {
            val current = CompletionFeedback.flashAlpha(step / 20f)
            assertTrue(current <= previous + 1e-6f, "flashAlpha 应单调递减")
            previous = current
        }
        assertEquals(CompletionFeedback.MAX_FLASH_ALPHA, CompletionFeedback.flashAlpha(-1f))
        assertEquals(0f, CompletionFeedback.flashAlpha(2f))

        assertEquals(1f, CompletionFeedback.popScale(0f))
        assertEquals(1f + CompletionFeedback.POP_PEAK, CompletionFeedback.popScale(0.5f), 1e-4f)
        assertEquals(1f, CompletionFeedback.popScale(1f))
        assertEquals(1f, CompletionFeedback.popScale(-1f))
        assertEquals(1f, CompletionFeedback.popScale(3f))
        assertTrue(CompletionFeedback.popScale(0.25f) > 1f)
        assertTrue(CompletionFeedback.popScale(0.75f) > 1f)
    }
}
