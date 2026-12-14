package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/**
 * 每日摘要计数与正文（对齐 core `digest_api::summary_body` 口径）。
 *
 * 计数窗口：今日截止 = `dueDate == 今天` 的未完成；逾期 = `dueDate < 今天`
 * 的未完成；今日完成 = `doneAt == 今天`。正文是排程/触发那一刻的快照。
 */
object DigestLogic {
    data class Counts(val dueToday: Int, val overdue: Int, val doneToday: Int)

    fun counts(tasks: List<Task>, today: Int): Counts {
        var dueToday = 0
        var overdue = 0
        var doneToday = 0
        for (task in tasks) {
            if (task.inTrash) continue
            if (task.done) {
                if (task.doneAt == today) doneToday++
                continue
            }
            val due = task.dueDate ?: continue
            when {
                due == today -> dueToday++
                due < today -> overdue++
            }
        }
        return Counts(dueToday, overdue, doneToday)
    }

    /** 通知正文单一真相源：无待办给休息语；有逾期/完成按 core 固定措辞追加。 */
    fun body(tasks: List<Task>, today: Int): String {
        val c = counts(tasks, today)
        if (c.dueToday == 0 && c.overdue == 0) return "今天没有待办，休息一下吧"
        val text = StringBuilder("今日 ${c.dueToday} 项")
        if (c.overdue > 0) text.append(" · 逾期 ${c.overdue} 项")
        if (c.doneToday > 0) text.append(" · 已完成 ${c.doneToday} 项")
        return text.toString()
    }
}
