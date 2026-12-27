package cn.wait.orbit.cmp.data

/**
 * 方向感知转场方向（第四十四轮）：列表视图档切换按枚举序、日历翻页按日期位移符号，
 * 纯函数便于单测；`NONE` 表示原地淡入落位（今天跳转/选中日变化）。
 */
enum class MotionDirection {
    NONE,
    FORWARD,
    BACKWARD,
}

fun motionDirection(
    fromOrdinal: Int,
    toOrdinal: Int,
): MotionDirection =
    when {
        toOrdinal > fromOrdinal -> MotionDirection.FORWARD
        toOrdinal < fromOrdinal -> MotionDirection.BACKWARD
        else -> MotionDirection.NONE
    }

fun motionDirectionForDelta(delta: Int): MotionDirection =
    when {
        delta > 0 -> MotionDirection.FORWARD
        delta < 0 -> MotionDirection.BACKWARD
        else -> MotionDirection.NONE
    }

/** 方向侧向符号（前进自右 +1 / 后退自左 -1 / 原地 0），供位移层复用。 */
fun motionDirectionSign(direction: MotionDirection): Float =
    when (direction) {
        MotionDirection.FORWARD -> 1f
        MotionDirection.BACKWARD -> -1f
        MotionDirection.NONE -> 0f
    }
