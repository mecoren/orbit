package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.DayPlanPrefs

/**
 * 本地启发式日排程（F3 / ADR 0013，对齐 core `day_planner_api`）。
 *
 * 确定性纯函数：相同输入相同输出（bucket → 桶内 key → duration → id 全键
 * 稳定）。所有运算在「相对今天零点的分钟」整数域完成，毫秒/日期换算只在
 * 仓库边界做；不联网、不读写库。
 */

private const val MINUTES_PER_DAY = DayPlanPrefs.MINUTES_PER_DAY

/** 排程器输入（从任务行投影；纯函数测试直接构造）。 */
data class PlannerTask(
    val id: Long,
    val title: String,
    val priority: Int,
    /**
     * 截止相对今天零点的分钟：负数 = 逾期；0 = 今天纯日期；
     * 1..1439 = 今天带时刻；≥1440 = 未来（候选已排除，兜底按未来档）。
     */
    val dueMinute: Int?,
    /** 我的一天 = 今天。 */
    val isMyDay: Boolean,
    val durationMinutes: Int?,
)

/** 单个排程建议（时段 + 任务 + 可解释理由）。 */
data class PlanSlot(
    val taskId: Long,
    val title: String,
    val startMinute: Int,
    val endMinute: Int,
    val durationMinutes: Int,
    val reason: String,
)

/** 未排入任务与原因。 */
data class UnscheduledTask(
    val taskId: Long,
    val title: String,
    val reason: String,
)

/** 只读预览结果（dayEpochDay = 预览基准日，应用时原样写回）。 */
data class DayPlan(
    val dayEpochDay: Int,
    val slots: List<PlanSlot>,
    val unscheduled: List<UnscheduledTask>,
    val capacityMinutes: Int,
    val loadMinutes: Int,
    val overloaded: Boolean,
)

/** 应用输入：预览结果中用户勾选的单条。 */
data class ApplySlotInput(val taskId: Long, val startMinute: Int)

/** 单行应用结果（撤销快照）。 */
data class AppliedRow(
    val taskId: Long,
    val prevStartDate: Int?,
    val prevStartTime: Int?,
    val prevMyDayDate: Int?,
)

data class ApplyResult(val applied: List<AppliedRow>)

private fun PlannerTask.durationOrDefault(prefs: DayPlanPrefs): Int =
    durationMinutes?.takeIf { it > 0 } ?: prefs.defaultTaskMinutes

/** 排序桶：0 逾期 → 1 今日带时刻（EDF）→ 2 今日/未来纯日期 → 3 我的一天 → 4 未排期带时长。 */
private fun bucketOf(task: PlannerTask): Int {
    val due = task.dueMinute
    return when {
        due == null -> if (task.isMyDay) 3 else 4
        due < 0 -> 0
        due in 1 until MINUTES_PER_DAY -> 1
        else -> 2
    }
}

/** 本地 HH:mm 文案（相对今天零点的分钟）。 */
private fun hhmm(minute: Int): String =
    "${(minute / 60).toString().padStart(2, '0')}:${(minute % 60).toString().padStart(2, '0')}"

/**
 * 排程纯函数：候选任务 → (已排时段, 未排入)。
 *
 * 排序：bucket → 桶内 key（逾期/带时刻=截止升序，其余=优先级降序）
 * → duration 升序 → id 升序。段内放置从 `max(段起, now)` 向上对齐粒度；
 * 今日带时刻截止是硬线（放不下即未排入，不挪截止）。
 */
fun planDaySlots(
    tasks: List<PlannerTask>,
    prefs: DayPlanPrefs,
    nowMinute: Int,
): Pair<List<PlanSlot>, List<UnscheduledTask>> {
    val gran = prefs.granularityMinutes.coerceAtLeast(1)
    val candidates = tasks
        .filter { prefs.includeOverdue || it.dueMinute == null || it.dueMinute >= 0 }
        .sortedWith(
            compareBy<PlannerTask> { bucketOf(it) }
                .thenBy { task ->
                    when (bucketOf(task)) {
                        0, 1 -> task.dueMinute ?: 0
                        else -> -task.priority
                    }
                }
                .thenBy { it.durationOrDefault(prefs) }
                .thenBy { it.id },
        )

    val lunchActive = prefs.lunchStartMinute > prefs.workStartMinute &&
        prefs.lunchEndMinute < prefs.workEndMinute
    val segments = if (lunchActive) {
        listOf(
            prefs.workStartMinute to prefs.lunchStartMinute,
            prefs.lunchEndMinute to prefs.workEndMinute,
        )
    } else {
        listOf(prefs.workStartMinute to prefs.workEndMinute)
    }

    var cursor = nowMinute
    var prevEnd: Int? = null
    val slots = mutableListOf<PlanSlot>()
    val unscheduled = mutableListOf<UnscheduledTask>()

    for (task in candidates) {
        val duration = task.durationOrDefault(prefs)
        val deadline = task.dueMinute?.takeIf { it > 0 && it < MINUTES_PER_DAY }

        var placed: Pair<Int, Int>? = null
        for ((segStartRaw, segEnd) in segments) {
            val segStart = maxOf(segStartRaw, cursor)
            val start = segStart + (gran - segStart.mod(gran)).mod(gran)
            val end = start + duration
            if (start >= segEnd || end > segEnd) continue
            if (deadline != null && end > deadline) continue
            placed = start to end
            break
        }

        val slot = placed
        if (slot == null) {
            val reason = when {
                nowMinute >= prefs.workEndMinute -> "已过工作时间"
                deadline != null -> "晚于截止 ${hhmm(deadline)}"
                else -> "今日时段已满"
            }
            unscheduled += UnscheduledTask(task.id, task.title, reason)
            continue
        }

        val (start, end) = slot
        val bucket = bucketOf(task)
        val reason = when {
            bucket == 0 -> {
                val overdueMinutes = -(task.dueMinute ?: 0)
                "已逾期 ${(overdueMinutes + MINUTES_PER_DAY - 1) / MINUTES_PER_DAY} 天"
            }
            deadline != null -> "截止 ${hhmm(deadline)}"
            task.priority >= 4 -> "紧急优先"
            task.priority == 3 -> "高优先级"
            bucket == 3 -> "我的一天"
            prevEnd != null && start > prevEnd -> "填充空档"
            else -> "顺序安排"
        }
        prevEnd = end
        cursor = end
        slots += PlanSlot(task.id, task.title, start, end, duration, reason)
    }

    return slots to unscheduled
}

/** 今天剩余可排容量（分钟）：各段扣除已过部分（对齐 core capacity_minutes）。 */
fun dayPlanCapacityMinutes(prefs: DayPlanPrefs, nowMinute: Int): Int {
    val lunchActive = prefs.lunchStartMinute > prefs.workStartMinute &&
        prefs.lunchEndMinute < prefs.workEndMinute
    return if (lunchActive) {
        maxOf(0, prefs.lunchStartMinute - maxOf(prefs.workStartMinute, nowMinute)) +
            maxOf(0, prefs.workEndMinute - maxOf(prefs.lunchEndMinute, nowMinute))
    } else {
        maxOf(0, prefs.workEndMinute - maxOf(prefs.workStartMinute, nowMinute))
    }
}
