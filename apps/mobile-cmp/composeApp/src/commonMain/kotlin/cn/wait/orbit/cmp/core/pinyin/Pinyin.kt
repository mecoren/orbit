package cn.wait.orbit.cmp.core.pinyin

/** 文本拼音投影（全拼 + 首字母；非汉字原样小写保留，与 Rust core `pinyin_index_text` 同口径）。 */
internal data class PinyinProjection(
    val full: String,
    val initials: String,
)

/**
 * 拼音/首字母纯函数（第四十六轮，对齐 Rust core `db/search_pinyin.rs`）：
 * - 汉字取 [PinyinData] 首选读音（去声调小写），非汉字原样保留；
 * - 查询词仅当全 ASCII 字母时启用拼音通道（数字/汉字交回原通道）；
 * - 匹配口径：首字母前缀（gzzj → 工作总结）或全拼子串（gongzuo）。
 */
internal object Pinyin {
    fun isPinyinQuery(keyword: String): Boolean = keyword.isNotEmpty() && keyword.all { it in 'a'..'z' || it in 'A'..'Z' }

    /** 文本 → 拼音投影；不含汉字时返回 null（调用方复用小写原文，零额外分配）。 */
    fun project(text: String): PinyinProjection? {
        var hasHanzi = false
        val full = StringBuilder(text.length * 4)
        val initials = StringBuilder(text.length)
        for (ch in text) {
            val syllable = if (ch == '〇') "ling" else PinyinData.syllableOf(ch)
            if (syllable == null) {
                full.append(ch)
                initials.append(ch)
            } else {
                hasHanzi = true
                full.append(syllable)
                if (syllable.isNotEmpty()) initials.append(syllable[0])
            }
        }
        if (!hasHanzi) return null
        return PinyinProjection(full.toString().lowercase(), initials.toString().lowercase())
    }

    /** 拼音匹配：首字母前缀或全拼子串（queryLower 需已小写）。 */
    fun matches(
        queryLower: String,
        textLower: String,
        projection: PinyinProjection?,
    ): Boolean {
        val initials = projection?.initials ?: textLower
        val full = projection?.full ?: textLower
        return initials.startsWith(queryLower) || full.contains(queryLower)
    }
}
