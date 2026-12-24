package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/** 搜索截止过滤档。 */
enum class SearchDue { OVERDUE, TODAY, WEEK, NONE }

/** 搜索过滤 token 类型（用于搜索页筛选 chip 与点删）。 */
enum class SearchTokenKind { EXCLUDE, PROJECT, TAG, STATUS, DUE, PRIORITY, HAS }

/** 可点删的过滤条件 chip。 */
data class SearchToken(
    val kind: SearchTokenKind,
    val label: String,
    val rawValue: String,
    val range: IntRange,
)

/**
 * 搜索查询模型（纯数据）：无操作符时保持旧的三路全文搜索；出现操作符/排除词/
 * 引号短语时进入任务条件筛选。
 *
 * 语法：
 * - 自由词（空格分隔 AND）、`"多词短语"`、`-排除词`；
 * - `project:名称` / `项目:名称`、`tag:名称` / `标签:名称`；
 * - `is:open|done`、`due:overdue|today|week|none`；
 * - `priority:N` / `p:N` / `priority:>=N`；
 * - `has:reminder|attachment|subtask`。
 * 不认识的 `key:value` 保持为普通自由词，避免误伤时间/URL 等文本。
 */
data class SearchQuery(
    val raw: String,
    val terms: List<String>,
    val excludedTerms: List<String>,
    val projectName: String? = null,
    val tagName: String? = null,
    val done: Boolean? = null,
    val due: SearchDue? = null,
    val priorityExact: Int? = null,
    val priorityMin: Int? = null,
    val hasReminder: Boolean = false,
    val hasAttachment: Boolean = false,
    val hasSubtask: Boolean = false,
    val quotedPhrase: Boolean = false,
    val tokens: List<SearchToken> = emptyList(),
) {
    /** 是否走结构化任务筛选（否则保留旧全文三路搜索与排序）。 */
    val structured: Boolean
        get() =
            projectName != null ||
                tagName != null ||
                done != null ||
                due != null ||
                priorityExact != null ||
                priorityMin != null ||
                hasReminder ||
                hasAttachment ||
                hasSubtask ||
                excludedTerms.isNotEmpty() ||
                quotedPhrase

    /** 命中高亮词：仅自由词，不把操作符当关键词。 */
    val highlightTerms: List<String> get() = terms

    /** 去掉某个 chip 对应 token 后的新查询串（压缩多余空格）。 */
    fun withoutToken(token: SearchToken): String {
        if (token.range.first < 0 || token.range.last >= raw.length) return raw
        return normalizeSpaces(raw.removeRange(token.range))
    }

    /** 清除全部结构化过滤（保留自由词与排除词之外的普通词）。 */
    fun clearFilters(): String {
        var out = raw
        for (token in tokens.sortedByDescending { it.range.first }) {
            if (token.range.first >= 0 && token.range.last < out.length) {
                out = out.removeRange(token.range)
            }
        }
        return normalizeSpaces(out)
    }

    private fun normalizeSpaces(input: String): String =
        buildString {
            var lastSpace = false
            for (c in input) {
                if (c.isWhitespace()) {
                    if (!lastSpace && isNotEmpty()) append(' ')
                    lastSpace = true
                } else {
                    append(c)
                    lastSpace = false
                }
            }
        }.trim()

    /**
     * 结构化任务匹配（调用方负责先解析项目/标签名；未解析到时传入 null 并由
     * 仓库直接返回空结果，避免把未知引用误判为「无项目/无标签」）。
     */
    fun matches(
        task: Task,
        today: Int,
        projectScope: Set<Long>,
        labelId: Long?,
    ): Boolean {
        if (task.inTrash) return false
        if (excludedTerms.any { textMatches(task, it) }) return false
        for (term in terms) {
            if (!textMatches(task, term)) return false
        }
        if (projectName != null) {
            val pid = task.projectId ?: return false
            if (pid !in projectScope) return false
        }
        if (tagName != null) {
            val target = labelId ?: return false
            if (target !in task.labelIds) return false
        }
        done?.let { if (task.done != it) return false }
        due?.let { filter ->
            val dueDate = task.dueDate
            val hit =
                when (filter) {
                    SearchDue.OVERDUE -> !task.done && dueDate != null && dueDate < today
                    SearchDue.TODAY -> dueDate == today
                    SearchDue.WEEK -> dueDate != null && dueDate in today..(today + 6)
                    SearchDue.NONE -> dueDate == null
                }
            if (!hit) return false
        }
        priorityExact?.let { if (task.priority != it) return false }
        priorityMin?.let { if (task.priority < it) return false }
        if (hasReminder && task.reminders.isEmpty()) return false
        if (hasAttachment && task.attachments.isEmpty()) return false
        if (hasSubtask && task.subtasks.isEmpty()) return false
        return true
    }

    private fun textMatches(
        task: Task,
        term: String,
    ): Boolean {
        if (task.title.contains(term, ignoreCase = true)) return true
        if (task.description?.contains(term, ignoreCase = true) == true) return true
        return task.subtasks.any { it.title.contains(term, ignoreCase = true) }
    }

    companion object {
        fun parse(raw: String): SearchQuery {
            val tokens = ArrayList<String>()
            val ranges = ArrayList<IntRange>()
            val quotedFlags = ArrayList<Boolean>()
            var i = 0
            while (i < raw.length) {
                while (i < raw.length && raw[i].isWhitespace()) i++
                if (i >= raw.length) break
                val start = i
                if (raw[i] == '"') {
                    i++
                    val valueStart = i
                    while (i < raw.length && raw[i] != '"') i++
                    val text = raw.substring(valueStart, i)
                    val end = if (i < raw.length) i + 1 else raw.length
                    if (i < raw.length) i++
                    if (text.isNotEmpty()) {
                        tokens += text
                        ranges += start until end
                        quotedFlags += true
                    }
                } else {
                    while (i < raw.length && !raw[i].isWhitespace()) i++
                    val text = raw.substring(start, i)
                    tokens += text
                    ranges += start until i
                    quotedFlags += false
                }
            }

            val terms = ArrayList<String>()
            val excluded = ArrayList<String>()
            val chips = ArrayList<SearchToken>()
            var projectName: String? = null
            var tagName: String? = null
            var done: Boolean? = null
            var due: SearchDue? = null
            var priorityExact: Int? = null
            var priorityMin: Int? = null
            var hasReminder = false
            var hasAttachment = false
            var hasSubtask = false
            var quotedPhrase = false

            for (index in tokens.indices) {
                val token = tokens[index]
                val range = ranges[index]
                val quoted = quotedFlags[index]
                if (quoted) {
                    terms += token
                    quotedPhrase = true
                    continue
                }
                if (token.startsWith("-") && token.length > 1) {
                    val value = token.substring(1)
                    excluded += value
                    chips += SearchToken(SearchTokenKind.EXCLUDE, "排除: $value", value, range)
                    continue
                }
                val colon = token.indexOf(':')
                if (colon <= 0 || colon == token.lastIndex) {
                    terms += token
                    continue
                }
                val key = token.substring(0, colon).lowercase()
                val value = token.substring(colon + 1)
                val lower = value.lowercase()
                when (key) {
                    "project", "项目" -> {
                        projectName = value
                        chips += SearchToken(SearchTokenKind.PROJECT, "项目: $value", value, range)
                    }
                    "tag", "标签" -> {
                        tagName = value
                        chips += SearchToken(SearchTokenKind.TAG, "标签: $value", value, range)
                    }
                    "is", "status", "状态" -> {
                        when (lower) {
                            "open", "未完成", "待办" -> {
                                done = false
                                chips += SearchToken(SearchTokenKind.STATUS, "状态: 未完成", value, range)
                            }
                            "done", "已完成" -> {
                                done = true
                                chips += SearchToken(SearchTokenKind.STATUS, "状态: 已完成", value, range)
                            }
                            else -> terms += token
                        }
                    }
                    "due", "截止" -> {
                        val parsedDue =
                            when (lower) {
                                "overdue", "逾期" -> SearchDue.OVERDUE
                                "today", "今天" -> SearchDue.TODAY
                                "week", "本周", "近7天" -> SearchDue.WEEK
                                "none", "无" -> SearchDue.NONE
                                else -> null
                            }
                        if (parsedDue == null) {
                            terms += token
                        } else {
                            due = parsedDue
                            val label =
                                when (parsedDue) {
                                    SearchDue.OVERDUE -> "逾期"
                                    SearchDue.TODAY -> "今天"
                                    SearchDue.WEEK -> "本周"
                                    SearchDue.NONE -> "无截止"
                                }
                            chips += SearchToken(SearchTokenKind.DUE, "截止: $label", value, range)
                        }
                    }
                    "p", "priority", "优先级" -> {
                        val minValue = Regex("^>=\\s*([0-5])$").matchEntire(lower)
                        if (minValue != null) {
                            val n = minValue.groupValues[1].toInt()
                            priorityMin = n
                            chips += SearchToken(SearchTokenKind.PRIORITY, "优先级: ≥ $n", value, range)
                        } else {
                            val exact = lower.toIntOrNull()
                            if (exact != null && exact in 0..5) {
                                priorityExact = exact
                                chips += SearchToken(SearchTokenKind.PRIORITY, "优先级: $exact", value, range)
                            } else {
                                terms += token
                            }
                        }
                    }
                    "has" -> {
                        val label =
                            when (lower) {
                                "reminder", "提醒" -> {
                                    hasReminder = true
                                    "提醒"
                                }
                                "attachment", "附件" -> {
                                    hasAttachment = true
                                    "附件"
                                }
                                "subtask", "子任务" -> {
                                    hasSubtask = true
                                    "子任务"
                                }
                                else -> null
                            }
                        if (label == null) {
                            terms += token
                        } else {
                            chips += SearchToken(SearchTokenKind.HAS, "含: $label", value, range)
                        }
                    }
                    else -> terms += token
                }
            }
            return SearchQuery(
                raw = raw,
                terms = terms,
                excludedTerms = excluded,
                projectName = projectName,
                tagName = tagName,
                done = done,
                due = due,
                priorityExact = priorityExact,
                priorityMin = priorityMin,
                hasReminder = hasReminder,
                hasAttachment = hasAttachment,
                hasSubtask = hasSubtask,
                quotedPhrase = quotedPhrase,
                tokens = chips,
            )
        }
    }
}
