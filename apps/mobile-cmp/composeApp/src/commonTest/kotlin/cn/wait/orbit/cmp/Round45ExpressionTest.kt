package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.HapticPolicy
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.OrbitHapticKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第四十五轮 UI 表现力纯逻辑：触感策略全动作映射，防止裸 HapticFeedbackType 回潮。 */
class Round45ExpressionTest {
    @Test
    fun hapticPolicyMapsEveryActionToExpectedKind() {
        val expected =
            mapOf(
                OrbitHapticAction.COMPLETE to OrbitHapticKind.TOGGLE_ON,
                OrbitHapticAction.FAVORITE_ON to OrbitHapticKind.TOGGLE_ON,
                OrbitHapticAction.MY_DAY_ON to OrbitHapticKind.TOGGLE_ON,
                OrbitHapticAction.REOPEN to OrbitHapticKind.TOGGLE_OFF,
                OrbitHapticAction.FAVORITE_OFF to OrbitHapticKind.TOGGLE_OFF,
                OrbitHapticAction.MY_DAY_OFF to OrbitHapticKind.TOGGLE_OFF,
                OrbitHapticAction.PRIORITY to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.DRAG_START to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.DRAG_DROP to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.SWIPE_THRESHOLD to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.SWIPE_COMMIT to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.DELETE_CONFIRM to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.LONG_PRESS to OrbitHapticKind.CONFIRM,
                OrbitHapticAction.PRESS to OrbitHapticKind.CONFIRM,
            )
        assertEquals(OrbitHapticAction.entries.toSet(), expected.keys, "新增动作必须补齐触感策略")
        for ((action, kind) in expected) {
            assertEquals(kind, HapticPolicy.kindFor(action), "触感映射不一致：$action")
        }
        assertTrue(OrbitHapticKind.entries.contains(OrbitHapticKind.TOGGLE_ON))
    }
}
