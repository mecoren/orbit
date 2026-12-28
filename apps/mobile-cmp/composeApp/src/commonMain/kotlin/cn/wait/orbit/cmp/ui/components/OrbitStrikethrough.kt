package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.orbitTween
import top.yukonga.miuix.kmp.basic.Text

/**
 * 完成态标题（对齐 Flutter `AnimatedStrikethrough` / 微软 To-Do 完成反馈）：
 *
 * 文字仍保留真实 `Text` 节点（测试 `find.text` 可定位、无障碍读屏可读），
 * 在其上按行度量叠画一条自左向右绘制的删除线，并同步把文字色过渡到完成态色。
 *
 * 首帧即终态：初始组合时 [Animatable] 直接落在 `done` 对应值，列表虚拟化
 * 重建不会重播划线；只有 `done` 真正翻转的那一次才播放 [OrbitMotion.strikethrough]。
 *
 * 线位置与 Flutter 同口径：基线向上偏移 `fontSize × 0.33`，线宽 1.5dp，
 * 多行文本每行按自身行宽乘进度绘制。
 */
@Composable
fun OrbitStrikethroughText(
    text: String,
    done: Boolean,
    color: Color,
    doneColor: Color,
    fontSize: TextUnit,
    modifier: Modifier = Modifier,
    fontWeight: FontWeight? = null,
    lineHeight: TextUnit = TextUnit.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
    /** 搜索命中高亮（空串不处理）；与完成态划线可同时生效。 */
    highlightQuery: String = "",
    highlightColor: Color = Color.Unspecified,
    /** 结构化搜索多自由词高亮；非空时优先于 [highlightQuery]。 */
    highlightQueries: List<String> = emptyList(),
) {
    val progress = remember { Animatable(if (done) 1f else 0f) }
    val reduceMotion = LocalOrbitReduceMotion.current
    val spec = orbitTween(OrbitMotion.strikethrough, OrbitMotion.standard)
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    val annotated = remember(text, highlightQuery, highlightQueries, highlightColor) {
        val ranges =
            if (highlightColor != Color.Unspecified) {
                if (highlightQueries.isNotEmpty()) {
                    highlightRanges(text, highlightQueries)
                } else if (highlightQuery.isNotBlank()) {
                    highlightRanges(text, highlightQuery)
                } else {
                    emptyList()
                }
            } else {
                emptyList()
            }
        buildAnnotatedString {
            append(text)
            if (ranges.isNotEmpty()) {
                val span = highlightSpanStyle(highlightColor)
                ranges.forEach { range -> addStyle(span, range.first, range.last + 1) }
            }
        }
    }
    LaunchedEffect(done, reduceMotion) {
        if (reduceMotion) {
            progress.snapTo(if (done) 1f else 0f)
        } else {
            progress.animateTo(targetValue = if (done) 1f else 0f, animationSpec = spec)
        }
    }
    Text(
        text = annotated,
        color = lerp(color, doneColor, progress.value),
        fontSize = fontSize,
        fontWeight = fontWeight,
        lineHeight = lineHeight,
        maxLines = maxLines,
        overflow = overflow,
        onTextLayout = { layout = it },
        modifier = modifier.drawWithContent {
            drawContent()
            val t = progress.value
            val lines = layout
            if (t <= 0f || lines == null) return@drawWithContent
            val strokeColor = lerp(color, doneColor, t)
            val thickness = 1.5.dp.toPx()
            val baselineOffset = fontSize.toPx() * 0.33f
            for (i in 0 until lines.lineCount) {
                val left = lines.getLineLeft(i)
                val width = (lines.getLineRight(i) - left) * t
                if (width <= 0f) continue
                val centerY = lines.getLineBaseline(i) - baselineOffset
                drawRect(
                    color = strokeColor,
                    topLeft = Offset(left, centerY - thickness / 2f),
                    size = Size(width, thickness),
                )
            }
        },
    )
}
