package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/**
 * 时间轴时段块（对齐 Flutter `logic/time_block.dart` / 桌面 time-block.ts）。
 *
 * 口径：
 * 1. 起点优先 startDate + startTime（用户显式排程最强）；否则 dueDate + dueTime
 *    按截止倒推时长（「该时刻要完成」的块向截止收拢）。
 * 2. 块长 = durationMinutes（>0）；未设时长给 30 分钟默认最小可视块。
 * 3. 块渲染在起点所在日；起止 clamp 到该日 [00:00, 24:00]。
 * 4. 同日重叠贪心分车道（复用最早空闲车道），UI 并排渲染。
 */
data class TimelineBlock(
    val task: Task,
    val startMinute: Int,
    val endMinute: Int,
    /** 同日重叠车道（0 起）与总车道数，UI 按比例分宽并排。 */
    val lane: Int = 0,
    val laneCount: Int = 1,
)

const val DEFAULT_BLOCK_MINUTES = 30

fun timelineBlocksForDay(tasks: List<Task>, day: Int): List<TimelineBlock> {
    val blocks = tasks.asSequence()
        .filter { !it.inTrash }
        .mapNotNull { task ->
            val duration = task.durationMinutes?.takeIf { it > 0 } ?: DEFAULT_BLOCK_MINUTES
            when {
                task.startDate != null && task.startTime != null -> {
                    if (task.startDate != day) return@mapNotNull null
                    val start = task.startTime!!.coerceIn(0, 1439)
                    TimelineBlock(task, start, (start + duration).coerceAtMost(1440))
                }
                task.dueDate == day && task.dueTime != null -> {
                    val due = task.dueTime!!.coerceIn(0, 1439)
                    val start = (due - duration).coerceAtLeast(0)
                    TimelineBlock(task, start, due.coerceAtLeast(start + 1).coerceAtMost(1440))
                }
                else -> null
            }
        }
        .sortedWith(compareBy({ it.startMinute }, { it.task.id }))
        .toList()

    // 贪心车道：按起点升序，放到第一个「尾已收」的车道，否则新开一条。
    val laneEnds = mutableListOf<Int>()
    val lanes = IntArray(blocks.size)
    blocks.forEachIndexed { index, block ->
        var lane = laneEnds.indexOfFirst { it <= block.startMinute }
        if (lane < 0) {
            lane = laneEnds.size
            laneEnds.add(block.endMinute)
        } else {
            laneEnds[lane] = block.endMinute
        }
        lanes[index] = lane
    }
    val laneCount = ((lanes.maxOrNull() ?: -1) + 1).coerceAtLeast(1)
    return blocks.mapIndexed { index, block ->
        block.copy(lane = lanes[index], laneCount = laneCount)
    }
}
