package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.ui.components.MdBlock
import cn.wait.orbit.cmp.ui.components.MdInline
import cn.wait.orbit.cmp.ui.components.parseMarkdownBlocks
import cn.wait.orbit.cmp.ui.components.parseMarkdownInline
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 轻量 Markdown：行内标记解析与块级分行（与 Flutter markdown_lite 同子集）。 */
class MarkdownTest {

    @Test
    fun inlineParsesCodeBoldItalicAndLinks() {
        val nodes = parseMarkdownInline("看 `code`、**粗体**、*斜体* 和 [文档](https://example.com)")
        assertTrue(nodes.any { it is MdInline.Code && it.text == "code" })
        assertTrue(nodes.any { it is MdInline.Bold && it.text == "粗体" })
        assertTrue(nodes.any { it is MdInline.Italic && it.text == "斜体" })
        val link = nodes.filterIsInstance<MdInline.Link>().single()
        assertEquals("文档", link.label)
        assertEquals("https://example.com", link.url)
    }

    @Test
    fun unmatchedMarkersStayLiteral() {
        assertEquals(listOf(MdInline.Plain("**未闭合")), parseMarkdownInline("**未闭合"))
        assertEquals(listOf(MdInline.Plain("a * b")), parseMarkdownInline("a * b"))
    }

    @Test
    fun blocksParseHeadingsBulletsAndBlanks() {
        val blocks = parseMarkdownBlocks("# 标题\n- 第一条\n- 第二条\n\n正文")
        assertEquals(MdBlock.Heading("标题", large = true), blocks[0])
        assertEquals(MdBlock.Bullet("第一条"), blocks[1])
        assertEquals(MdBlock.Bullet("第二条"), blocks[2])
        assertEquals(MdBlock.Blank, blocks[3])
        assertEquals(MdBlock.Paragraph("正文"), blocks[4])
    }

    @Test
    fun deeperHeadingIsSmaller() {
        val blocks = parseMarkdownBlocks("### 三级\n###### 六级")
        assertEquals(MdBlock.Heading("三级", large = false), blocks[0])
        assertEquals(MdBlock.Heading("六级", large = false), blocks[1])
    }
}
