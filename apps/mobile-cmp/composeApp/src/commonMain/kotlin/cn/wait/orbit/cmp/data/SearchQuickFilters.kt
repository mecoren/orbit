package cn.wait.orbit.cmp.data

/**
 * 最近搜索本机偏好（第四十五轮）：最新在前、上限 8、大小写不敏感去重、
 * 清洗换行并截断超长输入；与 `recentCommands` 同口径，仅作本机体验保留。
 */
object RecentSearches {
    const val LIMIT = 8
    const val MAX_LENGTH = 120

    fun normalize(raw: List<String>): List<String> {
        val out = ArrayList<String>(LIMIT)
        val seen = HashSet<String>(LIMIT * 2)
        for (item in raw) {
            val cleaned = clean(item) ?: continue
            if (!seen.add(cleaned.lowercase())) continue
            out += cleaned
            if (out.size >= LIMIT) break
        }
        return out
    }

    fun add(
        query: String,
        current: List<String>,
    ): List<String> {
        val cleaned = clean(query) ?: return normalize(current)
        return normalize(listOf(cleaned) + current)
    }

    fun remove(
        query: String,
        current: List<String>,
    ): List<String> {
        val cleaned = clean(query) ?: return normalize(current)
        return normalize(current).filterNot { it.equals(cleaned, ignoreCase = true) }
    }

    private fun clean(raw: String): String? =
        raw
            .replace('\n', ' ')
            .replace('\r', ' ')
            .trim()
            .take(MAX_LENGTH)
            .trim()
            .takeIf { it.isNotEmpty() }
}

/** 搜索页空查询快捷筛选档（点按追加结构化操作符，走 S1-1 过滤倒排）。 */
data class SearchQuickFilter(
    val label: String,
    val token: String,
)

object SearchQuickFilters {
    val items: List<SearchQuickFilter> =
        listOf(
            SearchQuickFilter("未完成", "is:open"),
            SearchQuickFilter("已完成", "is:done"),
            SearchQuickFilter("逾期", "due:overdue"),
            SearchQuickFilter("今天", "due:today"),
            SearchQuickFilter("有提醒", "has:reminder"),
            SearchQuickFilter("有附件", "has:attachment"),
            SearchQuickFilter("有子任务", "has:subtask"),
        )

    /** 追加一个操作符 token；已有同 token 时幂等，空查询直接返回 token。 */
    fun append(
        raw: String,
        token: String,
    ): String {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return token
        val already = trimmed.split(' ', '\t', '\n').any { it.equals(token, ignoreCase = true) }
        return if (already) trimmed else "$trimmed $token"
    }
}
