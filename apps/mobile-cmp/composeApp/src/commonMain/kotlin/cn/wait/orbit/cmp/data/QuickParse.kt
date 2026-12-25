package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.nowLocalDateTime
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.Project
import kotlinx.datetime.LocalDate
import kotlin.math.roundToInt

/**
 * 当前本地时刻折算的「已过分钟」：当前分钟有秒数时 +1，使纯时刻 token
 * 落在当前分钟内时与 Flutter `combined.isBefore(now)` 同口径顺延到明天。
 */
fun currentParseMinutes(): Int {
    val now = nowLocalDateTime()
    return now.hour * 60 + now.minute + if (now.second > 0) 1 else 0
}

/** 快速添加中可被工具栏手动选择锁定的字段：锁定后文本解析跳过对应 token（保留在标题里）。 */
enum class QuickField {
    DUE,
    REMINDER,
    REPEAT,
    PRIORITY,
    PROJECT,
    LABELS,
}

data class ParsedQuickInput(
    val title: String,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val priority: Int? = null,
    val projectId: Long? = null,
    val labelIds: List<Long> = emptyList(),
    val repeatDays: Int = 0,
    val repeatWeekdays: Int = 0,
    val repeatMode: Int = 0,
    val repeatAfter: Int = 1,
    val durationMinutes: Int? = null,
    /** 「提前 N 分钟/小时提醒」：仅在同时解析出日期与时刻时生效。 */
    val reminderLeadMinutes: Int? = null,
    val repeatMonthMode: Int = 0,
    val repeatNthWeek: Int = 0,
)

private data class ParsedQuickRepeat(
    val mode: Int,
    val after: Int,
    val weekdays: Int,
    val monthMode: Int = 0,
    val nthWeek: Int = 0,
)

/**
 * 快速添加 NLP 规则解析器 v2（与 Flutter `parse_quick_input.dart` / 桌面
 * `parse-quick-input.ts` 同源；共享向量 `parse-quick-input-vectors.json` 为真值）。
 *
 * 日期：今天/明天/后天/大后天、今晚/明晚（裸词只给日期）、周X/星期X/礼拜X、
 * 下周X、M月d日/号；时刻：HH:mm（含全角冒号）、时段词+X点(半)、X点半/点钟、
 * 今晚/明晚X点、纯时刻已过顺延明天；时长：N小时M分钟/N小时/N分钟/Nh/半小时；
 * 重复：每天/每周X/每周/每月N号/每月；优先级 !1-!5；#项目 @标签（精确优先，
 * 其次前缀，可多个去重）。命中片段剥离并收敛空白；仅触发词返回空标题
 * （由调用方决定拒绝创建或回退原文，对齐 Flutter）。
 * [nowMinutes] 为当日已过分钟数（0..1439），仅用于纯时刻/按天重复的已过顺延判断。
 */
object QuickParse {
    private val weekdayCn =
        mapOf(
            "一" to 1,
            "二" to 2,
            "三" to 3,
            "四" to 4,
            "五" to 5,
            "六" to 6,
            "日" to 0,
            "天" to 0,
        )
    private val relativeDays = mapOf("今天" to 0, "明天" to 1, "后天" to 2, "大后天" to 3)
    private val pmParts = setOf("下午", "傍晚", "晚上")

    private fun nextMondayDelta(now: LocalDate): Int {
        val jsDay = now.dayOfWeek.isoDayNumber % 7
        val delta = (8 - jsDay) % 7
        return if (delta == 0) 7 else delta
    }

    private fun nextWeekWeekday(
        now: LocalDate,
        wd: Int,
    ): Int {
        val posFromMonday = (wd + 6) % 7
        return now.epochDay() + nextMondayDelta(now) + posFromMonday
    }

    /** 未来最近的 X 号（含今天；目标月无该日号则跳过，如 31 号跳过小月）；无效返回 null。 */
    private fun nextMonthlyAnchor(
        now: LocalDate,
        dayOfMonth: Int,
    ): Int? {
        val nowDay = now.epochDay()
        for (add in 0 until 12) {
            val total = now.year * 12 + now.month.ordinal + add
            val year = Math.floorDiv(total, 12)
            val month = Math.floorMod(total, 12) + 1
            val cand =
                try {
                    LocalDate(year, month, dayOfMonth)
                } catch (_: IllegalArgumentException) {
                    continue
                }
            if (cand.epochDay() >= nowDay) return cand.epochDay()
        }
        return null
    }

    private fun lastDayOfMonth(
        year: Int,
        month: Int,
    ): Int {
        val total = year * 12 + (month - 1) + 1
        val nextYear = Math.floorDiv(total, 12)
        val nextMonth = Math.floorMod(total, 12) + 1
        return LocalDate(nextYear, nextMonth, 1).epochDay() - 1
    }

    private fun nextNthWeekdayAnchor(
        now: LocalDate,
        nth: Int,
        weekdayIndex: Int,
    ): Int? {
        val nowDay = now.epochDay()
        for (add in 0..12) {
            val total = now.year * 12 + now.month.ordinal + add
            val year = Math.floorDiv(total, 12)
            val month = Math.floorMod(total, 12) + 1
            val cand = nthWeekdayOfMonth(year, month, nth, weekdayIndex) ?: continue
            if (cand >= nowDay) return cand
        }
        return null
    }

    /** 时段前缀 + 12 小时制小时 → 24 小时制；越界返回 null（与既有单时刻口径一致）。 */
    private fun to24Hour(
        part: String?,
        hour: Int,
    ): Int? {
        if (hour !in 0..23) return null
        return when (part) {
            null -> hour
            "中午" ->
                when (hour) {
                    12 -> 12
                    1, 2 -> hour + 12
                    11 -> 11
                    else -> null
                }
            in pmParts -> if (hour in 1..12) (if (hour < 12) hour + 12 else 12) else null
            "凌晨", "清晨", "早上", "上午" -> if (hour in 0..12) (if (hour == 12) 0 else hour) else null
            else -> null
        }
    }

    fun parse(
        input: String,
        today: LocalDate,
        projects: List<Project>,
        labels: List<Label>,
        nowMinutes: Int = 0,
        locked: Set<QuickField> = emptySet(),
    ): ParsedQuickInput {
        val raw = input
        val strips = mutableListOf<Pair<Int, Int>>()
        var dueDate: Int? = null
        var dueDateStart = -1
        var priority = 0
        var projectId: Long? = null
        val labelIds = mutableListOf<Long>()
        var duration: Int? = null
        var repeat: ParsedQuickRepeat? = null
        var repeatAnchor: Int? = null
        var timeH: Int? = null
        var timeM = 0
        var timeStart = -1
        var reminderLeadMinutes: Int? = null
        var reminderLeadRange: Pair<Int, Int>? = null
        val dueLocked = QuickField.DUE in locked
        val reminderLocked = QuickField.REMINDER in locked
        val repeatLocked = QuickField.REPEAT in locked

        fun setDueDate(
            start: Int,
            day: Int,
        ) {
            if (start >= dueDateStart) {
                dueDate = day
                dueDateStart = start
            }
        }

        fun setTime(
            start: Int,
            h: Int,
            m: Int,
        ) {
            if (start >= timeStart) {
                timeH = h
                timeM = m
                timeStart = start
            }
        }

        fun overlaps(
            start: Int,
            end: Int,
        ): Boolean = strips.any { start < it.second && it.first < end }

        fun take(
            regex: Regex,
            consume: (MatchResult) -> Boolean,
        ) {
            for (m in regex.findAll(raw)) {
                val start = m.range.first
                val end = m.range.last + 1
                if (overlaps(start, end)) continue
                if (!consume(m)) continue
                strips.add(start to end)
            }
        }

        val nowDay = today.epochDay()
        val jsDay = today.dayOfWeek.isoDayNumber % 7

        // ---- 重复（先于 周X/M月d日：每周X 内含 周X，先到先得防拆词）----
        if (!repeatLocked) {
            take(Regex("每(\\d{1,2})\\s*个?月")) { m ->
                val n = m.groupValues[1].toInt()
                if (n !in 1..99) return@take false
                repeat = ParsedQuickRepeat(mode = 3, after = n, weekdays = 0)
                repeatAnchor = nowDay
                true
            }
            take(Regex("每(\\d{1,2})\\s*周")) { m ->
                val n = m.groupValues[1].toInt()
                if (n !in 1..99) return@take false
                repeat = ParsedQuickRepeat(mode = 2, after = n, weekdays = 0)
                repeatAnchor = nowDay
                true
            }
            take(Regex("每(\\d{1,2})\\s*天")) { m ->
                val n = m.groupValues[1].toInt()
                if (n !in 1..999) return@take false
                repeat = ParsedQuickRepeat(mode = 1, after = n, weekdays = 0)
                repeatAnchor = nowDay
                true
            }
            take(Regex("每月最后(?:一)?个?(?:周|星期|礼拜)([一二三四五六日天])")) { m ->
                val wd = weekdayCn[m.groupValues[1]] ?: return@take false
                val weekdayIndex = (wd + 6) % 7
                val anchor = nextNthWeekdayAnchor(today, nth = 6, weekdayIndex = weekdayIndex) ?: return@take false
                repeat = ParsedQuickRepeat(mode = 3, after = 1, weekdays = 1 shl weekdayIndex, monthMode = 1, nthWeek = 6)
                repeatAnchor = anchor
                true
            }
            take(Regex("每月第([1-5])个?(?:周|星期|礼拜)([一二三四五六日天])")) { m ->
                val nth = m.groupValues[1].toInt()
                val wd = weekdayCn[m.groupValues[2]] ?: return@take false
                val weekdayIndex = (wd + 6) % 7
                val anchor = nextNthWeekdayAnchor(today, nth, weekdayIndex) ?: return@take false
                repeat = ParsedQuickRepeat(mode = 3, after = 1, weekdays = 1 shl weekdayIndex, monthMode = 1, nthWeek = nth)
                repeatAnchor = anchor
                true
            }
            take(Regex("每周([一二三四五六日天]{2,7})")) { m ->
                var mask = 0
                var minDelta = 7
                for (ch in m.groupValues[1]) {
                    val wd = weekdayCn[ch.toString()] ?: return@take false
                    mask = mask or (1 shl ((wd + 6) % 7))
                    val delta = (wd - jsDay + 7) % 7
                    if (delta < minDelta) minDelta = delta
                }
                if (mask == 0) return@take false
                repeat = ParsedQuickRepeat(mode = 2, after = 1, weekdays = mask)
                repeatAnchor = nowDay + minDelta
                true
            }
            take(Regex("每月(\\d{1,2})[日号]")) { m ->
                val anchor = nextMonthlyAnchor(today, m.groupValues[1].toInt()) ?: return@take false
                repeat = ParsedQuickRepeat(mode = 3, after = 1, weekdays = 0)
                repeatAnchor = anchor
                true
            }
            take(Regex("每周([一二三四五六日天])")) { m ->
                val wd = weekdayCn[m.groupValues[1]] ?: return@take false
                repeat = ParsedQuickRepeat(mode = 2, after = 1, weekdays = 1 shl ((wd + 6) % 7))
                repeatAnchor = nowDay + (wd - jsDay + 7) % 7
                true
            }
            take(Regex("(每天|每周|每月)")) { m ->
                val word = m.groupValues[1]
                // 「每月32号」整词已被上方 X号 形态拒绝时，裸词不得再吃掉 每月 前缀。
                if (word == "每月" && Regex("^\\s*\\d{1,2}\\s*[日号]").containsMatchIn(raw.substring(m.range.last + 1))) {
                    return@take false
                }
                repeat =
                    ParsedQuickRepeat(
                        mode =
                            when (word) {
                                "每天" -> 1
                                "每周" -> 2
                                else -> 3
                            },
                        after = 1,
                        weekdays = 0,
                    )
                repeatAnchor = nowDay
                true
            }
        }

        // ---- 提前提醒量（先占位防「提前10分钟」被时长解析吃掉；无日期+时刻时回退保原文）----
        take(Regex("提前\\s*(半|\\d{1,3})\\s*(分钟|分|小时|个小时)(?:提醒)?")) { m ->
            if (reminderLeadRange != null) return@take false
            val rawAmount = m.groupValues[1]
            val unit = m.groupValues[2]
            val isHours = unit.contains("小时")
            if (rawAmount == "半" && !isHours) return@take false
            val minutes = if (rawAmount == "半") 30 else rawAmount.toInt() * (if (isHours) 60 else 1)
            if (minutes !in 1..(30 * 24 * 60)) return@take false
            reminderLeadMinutes = minutes
            reminderLeadRange = m.range.first to (m.range.last + 1)
            true
        }

        if (!dueLocked) {
            // ---- 时间段：HH:mm-HH:mm → 起始时刻 + 时长（先于单时刻，防被拆成两个独立时刻）----
            take(Regex("(\\d{1,2})[:：](\\d{2})\\s*(?:-|~|～|到|至)\\s*(\\d{1,2})[:：](\\d{2})")) { m ->
                val s = m.range.first
                val e = m.range.last + 1
                if (s > 0 && raw[s - 1] in '0'..'9') return@take false
                if (e < raw.length && (raw[e] in '0'..'9' || raw[e] == ':' || raw[e] == '：')) return@take false
                val h1 = m.groupValues[1].toInt()
                val m1 = m.groupValues[2].toInt()
                val h2 = m.groupValues[3].toInt()
                val m2 = m.groupValues[4].toInt()
                if (h1 > 23 || h2 > 23 || m1 > 59 || m2 > 59) return@take false
                val start = h1 * 60 + m1
                val end = h2 * 60 + m2
                if (end <= start) return@take false
                setTime(s, h1, m1)
                duration = end - start
                true
            }
            // ---- 时间段：X点到Y点半（可带时段前缀；结束未写时段时继承起始时段）----
            take(
                Regex(
                    "(?:(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上)\\s*)?(\\d{1,2})\\s*点(半)?\\s*(?:-|~|～|到|至)\\s*" +
                        "(?:(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上)\\s*)?(\\d{1,2})\\s*点(半)?",
                ),
            ) { m ->
                val h1raw = m.groupValues[2].toInt()
                val h2raw = m.groupValues[5].toInt()
                val p1 = m.groups[1]?.value
                val p2 = m.groups[4]?.value
                val h1 = to24Hour(p1 ?: p2, h1raw) ?: return@take false
                val h2 = to24Hour(p2 ?: p1, h2raw) ?: return@take false
                val half1 = m.groups[3] != null
                val half2 = m.groups[6] != null
                val start = h1 * 60 + if (half1) 30 else 0
                val end = h2 * 60 + if (half2) 30 else 0
                if (start > 1439 || end > 1440 || end <= start) return@take false
                setTime(m.range.first, h1, if (half1) 30 else 0)
                duration = end - start
                true
            }

            // ---- 今晚/明晚X点（组合词：日期 + 晚间 12 小时制时刻），先于裸 今晚/明晚 ----
            take(Regex("(今晚|明晚)\\s*(\\d{1,2})\\s*点(?:钟)?(半)?")) { m ->
                val h = m.groupValues[2].toInt()
                if (h < 1 || h > 12) return@take false
                setDueDate(m.range.first, nowDay + if (m.groupValues[1] == "明晚") 1 else 0)
                setTime(m.range.first, if (h < 12) h + 12 else 12, if (m.groups[3] != null) 30 else 0)
                true
            }
            take(Regex("(今晚|明晚)")) { m ->
                setDueDate(m.range.first, nowDay + if (m.groupValues[1] == "明晚") 1 else 0)
                true
            }

            // ---- N天后 / 下月N号 / 月末 ----
            take(Regex("(\\d{1,3})\\s*天后")) { m ->
                val s = m.range.first
                if (s > 0 && raw[s - 1] in '0'..'9') return@take false
                val n = m.groupValues[1].toInt()
                if (n !in 1..3650) return@take false
                setDueDate(s, nowDay + n)
                true
            }
            take(Regex("下(?:个)?月(\\d{1,2})[日号]")) { m ->
                val dayOfMonth = m.groupValues[1].toInt()
                if (dayOfMonth !in 1..31) return@take false
                val total = today.year * 12 + today.month.ordinal + 1
                val year = Math.floorDiv(total, 12)
                val month = Math.floorMod(total, 12) + 1
                val cand =
                    try {
                        LocalDate(year, month, dayOfMonth)
                    } catch (_: IllegalArgumentException) {
                        return@take false
                    }
                setDueDate(m.range.first, cand.epochDay())
                true
            }
            take(Regex("(?:本月)?月末")) { m ->
                setDueDate(m.range.first, lastDayOfMonth(today.year, today.month.number))
                true
            }

            // ---- 相对日词（大后天 列在 后天 前，保证长词优先）----
            take(Regex("(?:大后天|后天|明天|今天)")) { m ->
                val token = m.value
                relativeDays[token]?.let { setDueDate(m.range.first, nowDay + it) }
                true
            }
            // ---- 下周X ----
            take(Regex("(?:下周|下星期|下礼拜)([一二三四五六日天])")) { m ->
                val wd = weekdayCn[m.groupValues[1]] ?: return@take false
                setDueDate(m.range.first, nextWeekWeekday(today, wd))
                true
            }
            // ---- 周X（未来最近，含今天）----
            take(Regex("(?:周|星期|礼拜)([一二三四五六日天])")) { m ->
                val wd = weekdayCn[m.groupValues[1]] ?: return@take false
                val delta = (wd - jsDay + 7) % 7
                setDueDate(m.range.first, nowDay + delta)
                true
            }
            // ---- M月d日 / M月d号 ----
            take(Regex("(\\d{1,2})月(\\d{1,2})[日号]")) { m ->
                val month = m.groupValues[1].toInt()
                val dayOfMonth = m.groupValues[2].toInt()
                if (month !in 1..12 || dayOfMonth !in 1..31) return@take false
                var cand =
                    try {
                        LocalDate(today.year, month, dayOfMonth)
                    } catch (_: IllegalArgumentException) {
                        return@take false
                    }
                if (cand.epochDay() < nowDay) {
                    cand =
                        try {
                            LocalDate(today.year + 1, month, dayOfMonth)
                        } catch (_: IllegalArgumentException) {
                            return@take false
                        }
                }
                setDueDate(m.range.first, cand.epochDay())
                true
            }

            // ---- 时刻：时段词 + X点(半)（越界词不识别保原文；中午 11/12/1/2 口语窗口）----
            take(Regex("(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上)\\s*(\\d{1,2})\\s*点(?:钟)?(半)?")) { m ->
                val part = m.groupValues[1]
                val h = m.groupValues[2].toInt()
                val halfMin = if (m.groups[3] != null) 30 else 0
                if (part == "中午") {
                    when {
                        h == 12 -> setTime(m.range.first, 12, halfMin)
                        h == 1 || h == 2 -> setTime(m.range.first, h + 12, halfMin)
                        h == 11 -> setTime(m.range.first, 11, halfMin)
                        else -> return@take false
                    }
                    return@take true
                }
                if (h > 12) return@take false
                if (part in pmParts) {
                    setTime(m.range.first, if (h < 12) h + 12 else 12, halfMin)
                } else {
                    setTime(m.range.first, h, halfMin)
                }
                true
            }
            // ---- 时刻：X点半 / X点钟（裸数字必须带 半/钟 后缀，防「三点原因」枚举误伤）----
            take(Regex("(\\d{1,2})\\s*点(?:钟|半)")) { m ->
                val h = m.groupValues[1].toInt()
                if (h > 23) return@take false
                setTime(m.range.first, h, if (m.value.endsWith("半")) 30 else 0)
                true
            }
            // ---- 时刻：HH:mm（前后不得粘连数字，防比分/时间戳误伤）----
            take(Regex("(\\d{1,2})[:：](\\d{2})")) { m ->
                val s = m.range.first
                val e = m.range.last + 1
                if (s > 0 && raw[s - 1] in '0'..'9') return@take false
                if (e < raw.length && (raw[e] in '0'..'9' || raw[e] == ':' || raw[e] == '：')) return@take false
                val h = m.groupValues[1].toInt()
                val min = m.groupValues[2].toInt()
                if (h > 23 || min > 59) return@take false
                setTime(s, h, min)
                true
            }
            // ---- 12 小时制英文：3pm / 11am（前后不得粘连 ASCII 字母数字）----
            take(Regex("(\\d{1,2})\\s*(am|pm)", RegexOption.IGNORE_CASE)) { m ->
                val s = m.range.first
                val e = m.range.last + 1
                if (s > 0 && raw[s - 1] in "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ") return@take false
                if (e < raw.length && raw[e] in "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ") return@take false
                val h = m.groupValues[1].toInt()
                if (h !in 1..12) return@take false
                val pm = m.groupValues[2].equals("pm", ignoreCase = true)
                val hour24 =
                    when {
                        pm && h == 12 -> 12
                        pm -> h + 12
                        h == 12 -> 0
                        else -> h
                    }
                setTime(s, hour24, 0)
                true
            }
        }

        // ---- 优先级 !1-!5（负向先行排除 !12 这类多位数的前缀误命中）----
        if (QuickField.PRIORITY !in locked) {
            take(Regex("!([1-5])(?!\\d)")) { m ->
                priority = m.groupValues[1].toInt()
                true
            }
        }
        // ---- 项目 #名称（名称不含空白、#!@ 与常用标点；精确优先，其次前缀）----
        val refPattern = "[^\\s#!@，。；、！？,.;;!?()（）\\[\\]【】\"“”]+"
        if (QuickField.PROJECT !in locked) {
            take(Regex("#($refPattern)")) { m ->
                val name = m.groupValues[1]
                val hit =
                    projects.firstOrNull { it.title == name }
                        ?: projects.firstOrNull { it.title.startsWith(name) }
                        ?: return@take false
                projectId = hit.id
                true
            }
        }
        // ---- 标签 @名称（可多个，去重，按命中顺序）----
        if (QuickField.LABELS !in locked) {
            take(Regex("@($refPattern)")) { m ->
                val name = m.groupValues[1]
                val hit =
                    labels.firstOrNull { it.title == name }
                        ?: labels.firstOrNull { it.title.startsWith(name) }
                        ?: return@take false
                if (hit.id !in labelIds) labelIds.add(hit.id)
                true
            }
        }

        // ---- 时长（多 token 后者覆盖，与日期同口径）----
        take(Regex("(\\d+)\\s*个?小时\\s*(\\d{1,2})\\s*分钟")) { m ->
            duration = m.groupValues[1].toInt() * 60 + m.groupValues[2].toInt()
            true
        }
        take(Regex("半\\s*个?小时")) { m ->
            val start = m.range.first
            val end = m.range.last + 1
            if (start > 0 && raw[start - 1] in "0123456789一两几个") return@take false
            if (end < raw.length && raw[end] in "后之以内") return@take false
            duration = 30
            true
        }
        take(Regex("(\\d+(?:\\.\\d+)?)\\s*(?:个?小时|分钟|[hH])")) { m ->
            val end = m.range.last + 1
            if (end < raw.length) {
                val c = raw[end]
                if (c in '0'..'9' || c in 'a'..'z' || c in 'A'..'Z') return@take false
                if (c in "后之以内") return@take false
            }
            val n = m.groupValues[1].toDouble()
            val isHours = Regex("[hH]|小时").containsMatchIn(m.value)
            duration = if (isHours) (n * 60).roundToInt() else n.roundToInt()
            true
        }

        // ---- 时刻与日期/重复锚点组合 ----
        var finalDue = dueDate
        if (finalDue == null && repeatAnchor != null) finalDue = repeatAnchor
        var dueTimeResult: Int? = null
        val tH = timeH
        if (tH != null) {
            val baseDue = finalDue ?: nowDay
            finalDue = baseDue
            val minutes = tH * 60 + timeM
            val beforeNow = baseDue < nowDay || (baseDue == nowDay && minutes < nowMinutes)
            // 已过顺延明天：仅无显式日期 token；按天重复同样顺延，周/月锚点保持序列对齐。
            if (dueDate == null && beforeNow && (repeat == null || repeat.mode == 1)) {
                finalDue = baseDue + 1
            }
            dueTimeResult = minutes
        }
        if (reminderLeadMinutes != null) {
            val validLead = !dueLocked && !reminderLocked && finalDue != null && dueTimeResult != null
            if (!validLead) {
                reminderLeadMinutes = null
                reminderLeadRange?.let { strips.remove(it) }
            }
        }

        // ---- 剥离命中区间并收敛空白 ----
        val buf = StringBuilder()
        var cursor = 0
        for ((start, end) in strips.sortedBy { it.first }) {
            if (start < cursor) continue
            buf.append(raw, cursor, start)
            cursor = end
        }
        buf.append(raw, cursor, raw.length)
        val title = buf.toString().replace(Regex("\\s{2,}"), " ").trim()
        val mode = repeat?.mode ?: 0
        return ParsedQuickInput(
            title = title,
            dueDate = finalDue,
            dueTime = dueTimeResult,
            priority = priority.takeIf { it > 0 },
            projectId = projectId,
            labelIds = labelIds.toList(),
            repeatDays =
                when (mode) {
                    1 -> 1
                    2 -> 7
                    3 -> 30
                    else -> 0
                },
            repeatWeekdays = repeat?.weekdays ?: 0,
            repeatMode = mode,
            repeatAfter = repeat?.after ?: 1,
            durationMinutes = duration,
            reminderLeadMinutes = reminderLeadMinutes,
            repeatMonthMode = repeat?.monthMode ?: 0,
            repeatNthWeek = repeat?.nthWeek ?: 0,
        )
    }
}
