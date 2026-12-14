package cn.wait.orbit.cmp.core.lunar

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import kotlinx.datetime.LocalDate

data class LunarDate(
    val year: Int,
    val month: Int,
    val day: Int,
    val isLeap: Boolean,
    val monthName: String,
    val dayName: String,
    val solarTerm: String?,
)

/**
 * 公历 → 农历 + 节气（1900-2100，离线）。
 *
 * 数据表来自 solarlunar（MIT）；算法按 JS 原实现逐行移植，含闰月回退与
 * 节气查表。仅用于日历展示，不参与任务日期运算（任务仍按本地日界 epochDay）。
 */
object LunarCalendar {

    private const val BASE_YEAR = 1900
    private val baseDay = LocalDate(1900, 1, 31).toEpochDays()

    // bounded: 1024 条 LRU 近似（超限移除最早插入），月历一屏最多 42 次查询。
    private val cache = LinkedHashMap<Int, LunarDate?>()

    fun info(date: LocalDate): LunarDate? {
        val day = date.toEpochDays().toInt()
        if (cache.containsKey(day)) return cache[day]
        val result = compute(date)
        if (cache.size >= 1024) {
            cache.remove(cache.keys.first())
        }
        cache[day] = result
        return result
    }

    /** 农历副标签：公历节日 > 农历节日/除夕 > 节气 > 初一显示月名 > 农历日。 */
    fun label(date: LocalDate): String? {
        SOLAR_FESTIVALS[date.month.number * 100 + date.day]?.let { return it }
        val lunar = info(date) ?: return null
        LUNAR_FESTIVALS[lunar.month * 100 + lunar.day]?.let { return it }
        // 除夕：腊月（非闰）最后一天。农历月有 29/30 两天之分，用次日是否为
        // 正月初一来兜底判定，避免为此引入农历→公历反查表。
        if (!lunar.isLeap && lunar.month == 12) {
            val next = info(dateFromEpochDay(date.epochDay() + 1))
            if (lunar.day == 30 || (next != null && next.month == 1 && next.day == 1)) return "除夕"
        }
        lunar.solarTerm?.let { return it }
        return if (lunar.day == 1) {
            (if (lunar.isLeap) "闰" else "") + lunar.monthName
        } else {
            lunar.dayName
        }
    }

    /**
     * 干支生肖年标签（如「丙午马年」），对齐 Flutter `ChineseAlmanac.lunarYearLabel`。
     *
     * 以公历年为基准（春节前仍显示该公历年干支，与年视图口径一致）。
     */
    fun lunarYearLabel(year: Int): String {
        val idx = year - 4
        return GAN[idx.mod(10)] + ZHI[idx.mod(12)] + ZODIAC[idx.mod(12)] + "年"
    }

    private val GAN = listOf("甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸")
    private val ZHI = listOf("子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥")
    private val ZODIAC = listOf("鼠", "牛", "虎", "兔", "龙", "蛇", "马", "羊", "猴", "鸡", "狗", "猪")

    /** 公历节日（对齐 Flutter `ChineseAlmanac._solarFestivals`，key = 月 * 100 + 日）。 */
    private val SOLAR_FESTIVALS = mapOf(
        101 to "元旦",
        214 to "情人节",
        308 to "妇女节",
        312 to "植树节",
        401 to "愚人节",
        501 to "劳动节",
        504 to "青年节",
        601 to "儿童节",
        701 to "建党节",
        801 to "建军节",
        903 to "抗战胜利",
        910 to "教师节",
        918 to "九一八",
        930 to "烈士纪念日",
        1001 to "国庆节",
        1213 to "国家公祭日",
        1224 to "平安夜",
        1225 to "圣诞节",
    )

    /** 农历节日（对齐 Flutter `ChineseAlmanac._lunarFestivals`，key = 农历月 * 100 + 日）。 */
    private val LUNAR_FESTIVALS = mapOf(
        101 to "春节",
        115 to "元宵节",
        202 to "龙抬头",
        505 to "端午节",
        707 to "七夕节",
        715 to "中元节",
        815 to "中秋节",
        909 to "重阳节",
        1208 to "腊八节",
    )

    private fun compute(date: LocalDate): LunarDate? {
        if (date.year !in 1900..2100) return null
        if (date.year == 1900 && date.month.number == 1 && date.day < 31) return null
        var offset = (date.toEpochDays() - baseDay).toInt()
        if (offset < 0) return null
        var year = BASE_YEAR
        var temp = 0
        while (year <= 2100 && offset > 0) {
            temp = yearDays(year)
            offset -= temp
            year++
        }
        if (offset < 0) {
            offset += temp
            year--
        }
        val lunarYear = year
        val leap = leapMonth(lunarYear)
        var isLeap = false
        var month = 1
        while (month < 13 && offset > 0) {
            if (leap > 0 && month == leap + 1 && !isLeap) {
                month--
                isLeap = true
                temp = leapDays(lunarYear)
            } else {
                temp = monthDays(lunarYear, month)
            }
            if (isLeap && month == leap + 1) {
                isLeap = false
            }
            offset -= temp
            month++
        }
        if (offset == 0 && leap > 0 && month == leap + 1) {
            if (isLeap) {
                isLeap = false
            } else {
                isLeap = true
                month--
            }
        }
        if (offset < 0) {
            offset += temp
            month--
        }
        val lunarMonth = month
        val lunarDay = offset + 1
        return LunarDate(
            year = lunarYear,
            month = lunarMonth,
            day = lunarDay,
            isLeap = isLeap,
            monthName = N_STR3[(lunarMonth - 1).coerceIn(0, 11)] + "月",
            dayName = chinaDay(lunarDay),
            solarTerm = solarTermOf(date),
        )
    }

    private fun chinaDay(day: Int): String = when (day) {
        10 -> "初十"
        20 -> "二十"
        30 -> "三十"
        else -> N_STR2[(day / 10).coerceIn(0, 3)] + N_STR1[(day % 10).coerceIn(0, 9)]
    }

    private fun yearDays(year: Int): Int {
        var sum = 348
        var bit = 0x8000
        while (bit > 0x8) {
            if ((LUNAR_INFO[year - BASE_YEAR] and bit) != 0) sum += 1
            bit = bit shr 1
        }
        return sum + leapDays(year)
    }

    private fun leapMonth(year: Int): Int = LUNAR_INFO[year - BASE_YEAR] and 0xf

    private fun leapDays(year: Int): Int =
        if (leapMonth(year) != 0) {
            if ((LUNAR_INFO[year - BASE_YEAR] and 0x10000) != 0) 30 else 29
        } else {
            0
        }

    private fun monthDays(year: Int, month: Int): Int =
        if ((LUNAR_INFO[year - BASE_YEAR] and (0x10000 shr month)) != 0) 30 else 29

    /** 第 n 个节气（1=小寒 … 24=冬至）在当月的公历日。 */
    fun termDay(year: Int, n: Int): Int {
        if (year !in 1900..2100 || n !in 1..24) return -1
        val table = LTERM_INFO[year - BASE_YEAR]
        val info = (0 until 6).map { index ->
            safeSub(table, index * 5, 5).toIntOrNull(16)?.toString().orEmpty()
        }
        val calDay = info.flatMap { value ->
            listOf(
                safeSub(value, 0, 1),
                safeSub(value, 1, 2),
                safeSub(value, 3, 1),
                safeSub(value, 4, 2),
            )
        }
        return calDay.getOrNull(n - 1)?.toIntOrNull() ?: -1
    }

    private fun safeSub(value: String, start: Int, length: Int): String {
        if (start >= value.length) return ""
        return value.substring(start, minOf(start + length, value.length))
    }

    private fun solarTermOf(date: LocalDate): String? {
        val month = date.month.number
        val candidates = listOf(month * 2 - 1, month * 2)
        candidates.forEach { n ->
            if (termDay(date.year, n) == date.day) {
                return LUNAR_TERMS.getOrNull(n - 1)
            }
        }
        return null
    }
}
