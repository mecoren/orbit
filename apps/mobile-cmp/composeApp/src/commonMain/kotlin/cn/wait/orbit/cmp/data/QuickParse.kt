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
    val repeatWeekdays: Int = 0,
    val durationMinutes: Int? = null,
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

        // 优先级：Flutter 口径 !1-!5；P1-P5 保留为兼容别名
        Regex("(?i)(?:P|!)([1-5])(?![0-9])").find(text)?.let { match ->
            priority = match.groupValues[1].toInt()
            text = text.replace(match.value, " ")
        }

        // 时长（半小时 / 30分钟 / 1.5小时）
        var duration: Int? = null
        if (text.contains("半小时")) {
            duration = 30
            text = text.replace("半小时", " ")
        } else {
            Regex("(\\d+(?:\\.\\d+)?)\\s*(小时|h|分钟|min)", RegexOption.IGNORE_CASE).find(text)?.let { match ->
                val value = match.groupValues[1].toDoubleOrNull()
                if (value != null) {
                    duration = (if (match.groupValues[2].lowercase().startsWith("h") || match.groupValues[2] == "小时") value * 60 else value).toInt()
                    text = text.replace(match.value, " ")
                }
            }
        }

        // 重复：每周X → 7 天 + 星期掩码；再落每天/每周/每月
        var weekdays = 0
        Regex("每周([一二三四五六日天])").find(text)?.let { match ->
            val char = match.groupValues[1]
            val index = listOf("一", "二", "三", "四", "五", "六", "日", "天").indexOf(char)
            weekdays = 1 shl (if (index == 7) 6 else index)
            repeatDays = 7
            text = text.replace(match.value, " ")
        }
        if (repeatDays == 0) {
            listOf("每天" to 1, "每周" to 7, "每月" to 30).forEach { (word, days) ->
                if (text.contains(word)) {
                    repeatDays = days
                    text = text.replace(word, " ")
                }
            }
        }

        // 今晚/明晚 → 20:00（与 Flutter 口语档一致）
        if (text.contains("今晚")) {
            due = today.epochDay()
            dueTime = 20 * 60
            text = text.replace("今晚", " ")
        } else if (text.contains("明晚")) {
            due = today.epochDay() + 1
            dueTime = 20 * 60
            text = text.replace("明晚", " ")
        } else {
            // 上午/下午/晚上 X点
            Regex("(上午|下午|晚上|中午|早上)(\\d{1,2})点").find(text)?.let { match ->
                val hour = match.groupValues[2].toInt()
                if (hour in 0..23) {
                    dueTime = when (match.groupValues[1]) {
                        "下午" -> (if (hour < 12) hour + 12 else hour) * 60
                        "晚上" -> (if (hour < 12) hour + 12 else hour) * 60
                        "中午" -> (if (hour < 12) hour + 12 else hour) * 60
                        else -> hour * 60
                    }
                    text = text.replace(match.value, " ")
                }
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
            repeatWeekdays = weekdays,
            durationMinutes = duration,
        )
    }
}
