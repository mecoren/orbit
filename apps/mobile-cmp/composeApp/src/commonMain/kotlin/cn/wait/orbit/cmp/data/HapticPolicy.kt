package cn.wait.orbit.cmp.data

import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType

/** 触感动作分类（第四十五轮）：纯函数策略，UI 只按动作请求触感，不散落裸 HapticFeedbackType。 */
enum class OrbitHapticAction {
    COMPLETE,
    REOPEN,
    FAVORITE_ON,
    FAVORITE_OFF,
    MY_DAY_ON,
    MY_DAY_OFF,
    PRIORITY,
    DRAG_START,
    DRAG_DROP,
    SWIPE_THRESHOLD,
    SWIPE_COMMIT,
    DELETE_CONFIRM,
    LONG_PRESS,
    PRESS,
}

/** 触感语义档：开关/选择成功、关闭/撤回、确认（拖拽/阈值/危险动作）。 */
enum class OrbitHapticKind {
    TOGGLE_ON,
    TOGGLE_OFF,
    CONFIRM,
}

object HapticPolicy {
    fun kindFor(action: OrbitHapticAction): OrbitHapticKind =
        when (action) {
            OrbitHapticAction.COMPLETE,
            OrbitHapticAction.FAVORITE_ON,
            OrbitHapticAction.MY_DAY_ON,
            -> OrbitHapticKind.TOGGLE_ON
            OrbitHapticAction.REOPEN,
            OrbitHapticAction.FAVORITE_OFF,
            OrbitHapticAction.MY_DAY_OFF,
            -> OrbitHapticKind.TOGGLE_OFF
            OrbitHapticAction.PRIORITY,
            OrbitHapticAction.DRAG_START,
            OrbitHapticAction.DRAG_DROP,
            OrbitHapticAction.SWIPE_THRESHOLD,
            OrbitHapticAction.SWIPE_COMMIT,
            OrbitHapticAction.DELETE_CONFIRM,
            OrbitHapticAction.LONG_PRESS,
            OrbitHapticAction.PRESS,
            -> OrbitHapticKind.CONFIRM
        }
}

/**
 * 统一触感门控（第四十八轮，参考 c001apk `rememberConfiguredHapticFeedback`）：
 * 把根装配提供的 `LocalHapticFeedback` 包一层总开关，关闭时所有触感
 * （[performOrbitHaptic]、组件内置触感、Miuix `scrollEndHaptic`）统一下发为空操作。
 */
fun gateHapticFeedback(
    system: HapticFeedback,
    enabled: Boolean,
): HapticFeedback =
    if (enabled) {
        system
    } else {
        object : HapticFeedback {
            override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) = Unit
        }
    }

/** 统一触感触发（供 UI 调用；减弱动态不影响触感，由系统触感设置兜底）。 */
fun performOrbitHaptic(
    haptics: HapticFeedback,
    action: OrbitHapticAction,
) {
    val type =
        when (HapticPolicy.kindFor(action)) {
            OrbitHapticKind.TOGGLE_ON -> HapticFeedbackType.ToggleOn
            OrbitHapticKind.TOGGLE_OFF -> HapticFeedbackType.ToggleOff
            OrbitHapticKind.CONFIRM -> HapticFeedbackType.LongPress
        }
    haptics.performHapticFeedback(type)
}
