package cn.wait.orbit.cmp.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import top.yukonga.miuix.kmp.basic.Text

/**
 * 搜索命中区间：大小写不敏感的连续匹配（不重叠，按起点升序）。
 *
 * 纯函数便于单测；空查询/空文本返回空列表。查询先 trim 与搜索入口口径一致。
 */
fun highlightRanges(
    text: String,
    query: String,
): List<IntRange> {
    val q = query.trim()
    if (q.isEmpty() || text.isEmpty() || q.length > text.length) return emptyList()
    val out = ArrayList<IntRange>()
    var start = 0
    while (start <= text.length - q.length) {
        val index = text.indexOf(q, start, ignoreCase = true)
        if (index < 0) break
        out += index until index + q.length
        start = index + q.length
    }
    return out
}

/** 命中高亮 Span：主题强调色 + 12% 底纹 + 加粗，亮暗主题均走 token。 */
internal fun highlightSpanStyle(highlightColor: Color): SpanStyle =
    SpanStyle(
        color = highlightColor,
        background = highlightColor.copy(alpha = 0.12f),
        fontWeight = FontWeight.SemiBold,
    )

/**
 * 搜索结果文本：保留真实 `Text` 节点（`find.text` 可定位），命中片段叠主题色底纹。
 * 无命中时退化为普通 `Text`，不额外构造 AnnotatedString。
 */
@Composable
fun OrbitHighlightedText(
    text: String,
    query: String,
    color: Color,
    highlightColor: Color,
    fontSize: TextUnit,
    modifier: Modifier = Modifier,
    fontWeight: FontWeight? = null,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
) {
    val ranges = remember(text, query) { highlightRanges(text, query) }
    if (ranges.isEmpty()) {
        Text(
            text = text,
            color = color,
            fontSize = fontSize,
            fontWeight = fontWeight,
            maxLines = maxLines,
            overflow = overflow,
            modifier = modifier,
        )
        return
    }
    val annotated = remember(text, ranges, highlightColor) {
        buildAnnotatedString {
            append(text)
            val span = highlightSpanStyle(highlightColor)
            ranges.forEach { range -> addStyle(span, range.first, range.last + 1) }
        }
    }
    Text(
        text = annotated,
        color = color,
        fontSize = fontSize,
        fontWeight = fontWeight,
        maxLines = maxLines,
        overflow = overflow,
        modifier = modifier,
    )
}
