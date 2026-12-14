package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import top.yukonga.miuix.kmp.basic.Text

/**
 * 轻量 Markdown 渲染（与 Flutter `markdown_lite.dart` 同源子集）：
 * 标题（#～######）/ 粗体 / 斜体 / 行内代码 / 链接 / 无序列表 / 空行段距。
 *
 * 解析是纯函数（[parseMarkdownInline] / [parseMarkdownBlocks]）便于单测；
 * 链接走 Compose `LinkAnnotation.Url`，由 `Text` 经 LocalUriHandler 打开系统浏览器。
 */
sealed class MdInline {
    data class Plain(val text: String) : MdInline()
    data class Code(val text: String) : MdInline()
    data class Bold(val text: String) : MdInline()
    data class Italic(val text: String) : MdInline()
    data class Link(val label: String, val url: String) : MdInline()
}

sealed class MdBlock {
    data class Paragraph(val text: String) : MdBlock()
    data class Heading(val text: String, val large: Boolean) : MdBlock()
    data class Bullet(val text: String) : MdBlock()
    data object Blank : MdBlock()
}

/** 行内解析：逐字符扫描（与 Flutter parseInlineNodes 逐分支对齐）。 */
fun parseMarkdownInline(text: String): List<MdInline> {
    val out = mutableListOf<MdInline>()
    val buf = StringBuilder()
    fun flush() {
        if (buf.isNotEmpty()) {
            out += MdInline.Plain(buf.toString())
            buf.clear()
        }
    }
    var i = 0
    while (i < text.length) {
        val ch = text[i]
        if (ch == '`') {
            val end = text.indexOf('`', i + 1)
            if (end > i) {
                flush()
                out += MdInline.Code(text.substring(i + 1, end))
                i = end + 1
                continue
            }
        }
        if (ch == '*' && text.startsWith("**", i)) {
            val end = text.indexOf("**", i + 2)
            if (end > i + 1) {
                flush()
                out += MdInline.Bold(text.substring(i + 2, end))
                i = end + 2
                continue
            }
        }
        if (ch == '*' && !text.startsWith("**", i)) {
            val end = text.indexOf('*', i + 1)
            if (end > i + 1) {
                flush()
                out += MdInline.Italic(text.substring(i + 1, end))
                i = end + 1
                continue
            }
        }
        if (ch == '[') {
            val closeText = text.indexOf(']', i + 1)
            if (closeText > i && closeText + 1 < text.length && text[closeText + 1] == '(') {
                val closeUrl = text.indexOf(')', closeText + 2)
                if (closeUrl > closeText) {
                    flush()
                    out += MdInline.Link(
                        label = text.substring(i + 1, closeText),
                        url = text.substring(closeText + 2, closeUrl),
                    )
                    i = closeUrl + 1
                    continue
                }
            }
        }
        buf.append(ch)
        i++
    }
    flush()
    return out
}

private val bulletRegex = Regex("^[-*]\\s+(.*)$")
private val headingRegex = Regex("^(#{1,6})\\s+(.*)$")

/** 按行解析为块（无序列表连续项各自成块，渲染层统一缩进加圆点）。 */
fun parseMarkdownBlocks(source: String): List<MdBlock> {
    val out = mutableListOf<MdBlock>()
    for (raw in source.split('\n')) {
        val trimmed = raw.trimStart()
        val bullet = bulletRegex.matchEntire(trimmed)
        if (bullet != null) {
            out += MdBlock.Bullet(bullet.groupValues[1])
            continue
        }
        val heading = headingRegex.matchEntire(trimmed)
        if (heading != null) {
            out += MdBlock.Heading(
                text = heading.groupValues[2],
                large = heading.groupValues[1].length <= 2,
            )
            continue
        }
        if (raw.isBlank()) {
            out += MdBlock.Blank
            continue
        }
        out += MdBlock.Paragraph(raw)
    }
    return out
}

@Composable
fun OrbitMarkdown(
    source: String,
    bodyColor: Color,
    accentColor: Color,
    modifier: Modifier = Modifier,
    fontSize: Int = 13,
) {
    Column(modifier.fillMaxWidth()) {
        parseMarkdownBlocks(source).forEach { block ->
            when (block) {
                is MdBlock.Blank -> Spacer(Modifier.height(6.dp))
                is MdBlock.Bullet -> Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 1.dp),
                    verticalAlignment = Alignment.Top,
                ) {
                    Spacer(Modifier.size(12.dp))
                    Spacer(
                        Modifier
                            .padding(top = 7.dp, end = 6.dp)
                            .size(4.dp)
                            .clip(CircleShape)
                            .background(bodyColor.copy(alpha = 0.6f)),
                    )
                    Text(
                        buildMarkdownAnnotated(block.text, bodyColor, accentColor, fontSize),
                        color = bodyColor,
                        fontSize = fontSize.sp,
                        lineHeight = (fontSize * 1.5).sp,
                        modifier = Modifier.weight(1f),
                    )
                }
                is MdBlock.Heading -> Text(
                    buildMarkdownAnnotated(block.text, bodyColor, accentColor, if (block.large) fontSize + 3 else fontSize + 2),
                    color = bodyColor,
                    fontSize = (if (block.large) fontSize + 3 else fontSize + 2).sp,
                    fontWeight = FontWeight.SemiBold,
                    lineHeight = (fontSize * 1.5).sp,
                    modifier = Modifier.padding(vertical = 1.dp),
                )
                is MdBlock.Paragraph -> Text(
                    buildMarkdownAnnotated(block.text, bodyColor, accentColor, fontSize),
                    color = bodyColor,
                    fontSize = fontSize.sp,
                    lineHeight = (fontSize * 1.5).sp,
                    modifier = Modifier.padding(vertical = 1.dp),
                )
            }
        }
    }
}

private fun buildMarkdownAnnotated(
    text: String,
    bodyColor: Color,
    accentColor: Color,
    fontSize: Int,
): AnnotatedString = buildAnnotatedString {
    parseMarkdownInline(text).forEach { node ->
        when (node) {
            is MdInline.Plain -> append(node.text)
            is MdInline.Code -> withStyle(
                SpanStyle(
                    fontFamily = FontFamily.Monospace,
                    color = bodyColor.copy(alpha = 0.8f),
                    fontSize = (fontSize - 1).sp,
                ),
            ) { append(node.text) }
            is MdInline.Bold -> withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) {
                append(node.text)
            }
            is MdInline.Italic -> withStyle(
                SpanStyle(fontStyle = FontStyle.Italic, color = bodyColor.copy(alpha = 0.85f)),
            ) { append(node.text) }
            is MdInline.Link -> withLink(
                LinkAnnotation.Url(
                    node.url,
                    TextLinkStyles(
                        style = SpanStyle(
                            color = accentColor,
                            textDecoration = TextDecoration.Underline,
                        ),
                    ),
                ),
            ) { append(node.label) }
        }
    }
}
