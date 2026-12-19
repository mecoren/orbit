package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.platform.PendingReminderAction
import cn.wait.orbit.cmp.core.time.nowLocalDateTime
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.TaskDraft

/** 分享文本 → NLP 解析 → 直接建任务（对齐 Flutter `ShareReceiver.createTaskFromSharedText`）。 */
object ShareIntake {

    fun createTaskFromText(repo: OrbitRepository, text: String): Long? {
        val raw = text.trim()
        if (raw.isEmpty()) return null
        val today = todayLocal()
        val now = nowLocalDateTime()
        val parsed = QuickParse.parse(
            input = raw,
            today = today,
            projects = repo.projects,
            labels = repo.labels,
            nowMinutes = now.hour * 60 + now.minute,
        )
        val title = parsed.title.trim().ifBlank { raw }
        return repo.createTask(
            TaskDraft(
                title = title,
                projectId = parsed.projectId,
                priority = parsed.priority ?: 0,
                dueDate = parsed.dueDate,
                dueTime = parsed.dueTime,
                durationMinutes = parsed.durationMinutes,
                repeatDays = parsed.repeatDays,
                repeatWeekdays = parsed.repeatWeekdays,
                repeatMode = parsed.repeatMode,
                repeatAfter = parsed.repeatAfter,
                labelIds = parsed.labelIds,
            ),
        )
    }
}

/**
 * 通知动作落库（完成/推迟）：锁屏或杀进程期间由 Android 广播先入 SharedPreferences 队列，
 * 应用回到前台/解锁后逐条应用。完成动作幂等——已完成任务不会被重复点击重新打开。
 */
object ReminderActionProcessor {

    /**
     * 落库一条后台通知动作。[nowMillis] 可注入用于测试；推迟目标时刻按
     * 动作发生时刻 [PendingReminderAction.atMillis] 计算（与广播接收器立即排的
     * 闹钟同一目标），避免回前台后二次叠加推迟；目标已过期则丢弃（对齐 Flutter
     * landSnoozeInDb 的 nextAt <= now 丢弃口径）。
     */
    fun apply(
        repo: OrbitRepository,
        action: PendingReminderAction,
        nowMillis: Long = kotlin.time.Clock.System.now().toEpochMilliseconds(),
    ): String? {
        val task = repo.task(action.taskId) ?: return null
        if (task.inTrash || task.done) return null
        return when (action.action) {
            "complete" -> {
                val result = repo.toggleDone(action.taskId) ?: return null
                repo.logNotification("complete", action.taskId, result.task.title)
                if (result.spawned != null) "已完成 · 下一期已生成" else "已完成"
            }
            "snooze", "snooze10", "snooze30", "snooze60" -> {
                val minutes = when (action.action) {
                    "snooze10" -> 10
                    "snooze30" -> 30
                    else -> 60
                }
                val reminderId = action.reminderId.takeIf { id -> task.reminders.any { it.id == id } } ?: return null
                val base = action.atMillis.takeIf { it > 0L } ?: nowMillis
                if (base + minutes * 60_000L <= nowMillis) return null
                repo.snoozeReminder(action.taskId, reminderId, minutes, baseMillis = base)
                "已推迟 $minutes 分钟"
            }
            else -> null
        }
    }

    fun applyAll(repo: OrbitRepository, actions: List<PendingReminderAction>): List<String> =
        actions.mapNotNull { apply(repo, it) }
}
