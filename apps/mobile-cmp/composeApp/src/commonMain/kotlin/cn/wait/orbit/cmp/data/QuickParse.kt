package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.startOfWeek
import cn.wait.orbit.cmp.core.time.isoDayNumber
import kotlinx.datetime.LocalDate

data class ParsedQuickInput(
    val title: String,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val priority: Int? = null,
    val projectId: Long? = null,
    val labelIds: List<Long> = emptyList(),
    val repeatDays: Int = 0,
)

/**
 * 快速添加的自然语言解析（对齐 Flutter parse_quick_input 的常用子集）。
 *
 * 支持：今天/明天/后天/大后天、周X/下周/下周X、M月D日、P1-P5、
 * #项目名、@标签名、每天/每周/每月。命中片段从标题剥离，剩余文字
 * 去多余空格；只有触发词时回落「未命名任务」。
 */
object QuickParse {

    fun parse(
        input: String,
        today: LocalDate,
        projects: List<cn.wait.orbit.cmp.data.model.Project>,
        labels: List<cn.wait.orbit.cmp.data.model.Label>,
    ): ParsedQuickInput {
        var text = " $input "
        var due: Int? = null
        var dueTime: Int? = null
        var priority: Int? = null
        var projectId: Long? = null
        var repeatDays = 0
        val labelIds = mutableListOf<Long>()

        // 项目 / 标签
        Regex("#([^\\s#@]+)").findAll(text).toList().forEach { match ->
            val name = match.groupValues[1]
            val project = projects.firstOrNull { it.title.equals(name, true) }
            if (project != null) {
                projectId = project.id
                text = text.replace(match.value, " ")
            }
        }
        Regex("@([^\\s#@]+)").findAll(text).toList().forEach { match ->
            val name = match.groupValues[1]
            val label = labels.firstOrNull { it.title.equals(name, true) }
            if (label != null) {
                labelIds += label.id
                text = text.replace(match.value, " ")
            }
        }

        // 优先级
        Regex("(?i)(?<![A-Za-z])P([1-5])(?![0-9])").find(text)?.let { match ->
            priority = match.groupValues[1].toInt()
            text = text.replace(match.value, " ")
        }

        // 重复
        listOf("每天" to 1, "每周" to 7, "每月" to 30).forEach { (word, days) ->
            if (text.contains(word)) {
                repeatDays = days
                text = text.replace(word, " ")
            }
        }

        // 时刻 HH:mm（命中即视为今天有时刻的截止）
        Regex("(?<!\\d)([01]?\\d|2[0-3]):([0-5]\\d)(?!\\d)").find(text)?.let { match ->
            dueTime = match.groupValues[1].toInt() * 60 + match.groupValues[2].toInt()
            text = text.replace(match.value, " ")
        }

        // 绝对日期 M月D日
        Regex("(\\d{1,2})月(\\d{1,2})日").find(text)?.let { match ->
            val month = match.groupValues[1].toInt()
            val day = match.groupValues[2].toInt()
            if (month in 1..12 && day in 1..31) {
                val thisYear = LocalDate(today.year, month, day)
                due = if (thisYear >= today) thisYear.epochDay() else LocalDate(today.year + 1, month, day).epochDay()
                text = text.replace(match.value, " ")
            }
        }

        if (due == null) {
            val weekdayNames = listOf("一", "二", "三", "四", "五", "六", "日")
            var matched = false
            Regex("下周([一二三四五六日天])?").find(text)?.let { match ->
                val suffix = match.groupValues[1]
                val nextMonday = today.startOfWeek().let { LocalDate.fromEpochDays((it.epochDay() + 7).toLong()) }
                val offset = when (suffix) {
                    "", "一" -> 0
                    "二" -> 1
                    "三" -> 2
                    "四" -> 3
                    "五" -> 4
                    "六" -> 5
                    else -> 6
                }
                due = LocalDate.fromEpochDays((nextMonday.epochDay() + offset).toLong()).epochDay()
                text = text.replace(match.value, " ")
                matched = true
            }
            if (!matched) {
                Regex("(?:周|星期)([一二三四五六日天])").find(text)?.let { match ->
                    val char = match.groupValues[1]
                    val target = if (char == "天") 7 else weekdayNames.indexOf(char) + 1
                    val delta = (target - today.dayOfWeek.isoDayNumber + 7) % 7
                    due = today.epochDay() + delta
                    text = text.replace(match.value, " ")
                    matched = true
                }
            }
            if (!matched) {
                val relative = listOf(
                    "大后天" to 3,
                    "后天" to 2,
                    "明天" to 1,
                    "今天" to 0,
                )
                for ((word, offset) in relative) {
                    if (text.contains(word)) {
                        due = today.epochDay() + offset
                        text = text.replace(word, " ")
                        break
                    }
                }
            }
        }

        if (dueTime != null && due == null) due = today.epochDay()
        val title = text.replace(Regex("\\s+"), " ").trim().ifEmpty { "未命名任务" }
        return ParsedQuickInput(
            title = title,
            dueDate = due,
            dueTime = dueTime,
            priority = priority,
            projectId = projectId,
            labelIds = labelIds,
            repeatDays = repeatDays,
        )
    }
}
