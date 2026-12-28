package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.HapticPolicy
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.OrbitHapticKind
import kotlin.test.Test
import kotlin.test.assertEquals

/** 第四十六轮 UI 表现力纯逻辑：补充触感动作映射（长按/按压统一走 HapticPolicy）。 */
class Round46ExpressionTest {
    @Test
    fun hapticPolicyCoversPressAndLongPressActions() {
        assertEquals(OrbitHapticKind.CONFIRM, HapticPolicy.kindFor(OrbitHapticAction.LONG_PRESS))
        assertEquals(OrbitHapticKind.CONFIRM, HapticPolicy.kindFor(OrbitHapticAction.PRESS))
        assertEquals(
            OrbitHapticAction.entries.size,
            OrbitHapticAction.entries.map { HapticPolicy.kindFor(it) }.size,
        )
    }
}
