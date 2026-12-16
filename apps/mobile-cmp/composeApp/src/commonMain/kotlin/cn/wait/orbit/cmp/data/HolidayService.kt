package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.HolidayEntry
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * 节假日数据源：NateScarlet/holiday-cn（国务院公告整理）。
 * 按年拉取并写入本地缓存，离线时使用内置 2025-2026 快照。
 */

/**
 * 「立即更新」应拉取的年份范围（对齐 Flutter core 自动更新口径）：
 * 今年；12 月追加明年。此前弹层按钮文案写「更新今年与明年」却只拉一年，已修。
 */
fun holidayUpdateScopeYears(year: Int, month: Int): List<Int> =
    buildList {
        add(year)
        if (month == 12) add(year + 1)
    }

class HolidayService {
    private val json = Json { ignoreUnknownKeys = true }

    @Serializable
    private data class YearFile(
        val year: Int = 0,
        val days: List<DayEntry> = emptyList(),
    )

    @Serializable
    private data class DayEntry(
        val name: String = "",
        val date: String = "",
        val isOffDay: Boolean = false,
    )

    suspend fun fetchYear(year: Int): List<HolidayEntry> {
        val client = cn.wait.orbit.cmp.core.net.createHttpClient()
        try {
            val url = "https://raw.githubusercontent.com/NateScarlet/holiday-cn/master/$year.json"
            val response = client.get(url)
            if (response.status.value != 200) error("节假日接口 HTTP ${response.status.value}")
            val parsed = json.decodeFromString(YearFile.serializer(), response.bodyAsText())
            if (parsed.days.isEmpty()) error("节假日数据为空")
            return parsed.days
                .filter { it.date.isNotBlank() }
                .map { HolidayEntry(it.date, it.name, it.isOffDay) }
        } finally {
            client.close()
        }
    }
}
