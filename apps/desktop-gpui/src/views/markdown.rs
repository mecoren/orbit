//! 详情描述 Markdown 渲染（R11 长尾）。
//!
//! 口径（与 React 版 `react-markdown` 的常用子集对齐，不引第三方解析库）：
//! - 块级：标题（#–######）、段落、无序/有序列表（含 `[ ]`/`[x]` 任务清单）、
//!   引用（>）、围栏代码（```）、分隔线（--- / *** / ___）。
//! - 行内：`**粗体**`、`*斜体*`/`_斜体_`、`` `代码` ``、`~~删除线~~`、
//!   `[文字](链接)`（着色+下划线；点击经系统默认浏览器打开，见 [`styled_line`]）。
//! - 解析是纯函数 [`parse_markdown`]（`tests/pure_logic.rs` 覆盖），渲染只做
//!   样式映射，不在这里写业务规则。

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::SelectableText;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ElementId, FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveText,
    StyledText, TextStyle, TextStyleRefinement, UnderlineStyle, div, px,
};

use crate::theme::{self, Palette};
use crate::ui::tokens::*;
use crate::ui::widgets;

// 单条最近 Markdown 文本的解析缓存：详情/新建描述在状态变化引起的重绘中
// 命中同一文本，避免逐帧重复解析长描述；超 32 KiB 不入缓存（防长尾内存）。
// bounded: 单条最近文本缓存（<=32KiB），新文本替换旧条目，线程本地。
thread_local! {
    static MARKDOWN_CACHE: RefCell<Option<(String, Rc<Vec<Block>>)>> = const { RefCell::new(None) };
}

const MARKDOWN_CACHE_MAX_BYTES: usize = 32 * 1024;

/// 解析 Markdown 子集（带单条最近文本缓存；解析语义与 [`parse_markdown`] 完全一致）。
pub fn parse_markdown_cached(text: &str) -> Rc<Vec<Block>> {
    MARKDOWN_CACHE.with(|cell| {
        {
            let guard = cell.borrow();
            if let Some((cached, blocks)) = guard.as_ref()
                && cached == text
            {
                return blocks.clone();
            }
        }
        let blocks = Rc::new(parse_markdown(text));
        if text.len() <= MARKDOWN_CACHE_MAX_BYTES {
            *cell.borrow_mut() = Some((text.to_string(), blocks.clone()));
        } else {
            *cell.borrow_mut() = None;
        }
        blocks
    })
}

/// 行内片段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    /// `Some(url)` = 链接（渲染为可点击文本，点击交给系统浏览器）。
    pub link: Option<String>,
}

impl Span {
    fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: false,
            italic: false,
            code: false,
            strike: false,
            link: None,
        }
    }
}

/// 块级节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Paragraph(Vec<Span>),
    ListItem {
        ordered: bool,
        /// `Some` = 任务清单项（false = 未勾选，true = 已完成）。
        checked: Option<bool>,
        marker: String,
        spans: Vec<Span>,
    },
    Quote(Vec<Span>),
    Code(String),
    Hr,
}

/// 解析 Markdown 子集（纯函数；空行分隔段落，围栏代码内原样保留）。
pub fn parse_markdown(input: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut paragraph: Vec<Span> = Vec::new();
    let mut code: Option<String> = None;
    let mut code_lines: Vec<String> = Vec::new();

    let flush_paragraph = |paragraph: &mut Vec<Span>, blocks: &mut Vec<Block>| {
        if paragraph.is_empty() {
            return;
        }
        let spans = std::mem::take(paragraph);
        if spans.iter().any(|span| !span.text.is_empty()) {
            blocks.push(Block::Paragraph(spans));
        }
    };

    for line in input.lines() {
        let trimmed = line.trim_end();
        if let Some(language) = code.as_ref() {
            if trimmed.trim_start().starts_with("```") {
                let _ = language;
                blocks.push(Block::Code(code_lines.join("\n")));
                code_lines.clear();
                code = None;
            } else {
                code_lines.push(line.to_string());
            }
            continue;
        }
        if trimmed.trim_start().starts_with("```") {
            flush_paragraph(&mut paragraph, &mut blocks);
            code = Some(trimmed.trim_start().trim_start_matches('`').to_string());
            continue;
        }
        if trimmed.trim().is_empty() {
            flush_paragraph(&mut paragraph, &mut blocks);
            continue;
        }
        let content = trimmed.trim_start();
        if let Some((level, rest)) = parse_heading(content) {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(Block::Heading(level, parse_inline(rest)));
            continue;
        }
        if is_hr(content) {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(Block::Hr);
            continue;
        }
        if let Some(rest) = content.strip_prefix('>') {
            flush_paragraph(&mut paragraph, &mut blocks);
            let rest = rest.strip_prefix(' ').unwrap_or(rest);
            blocks.push(Block::Quote(parse_inline(rest)));
            continue;
        }
        if let Some(item) = parse_list_item(content) {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(item);
            continue;
        }
        // 普通段落：连续行以换行连接（保留用户显式换行）。
        if !paragraph.is_empty() {
            paragraph.push(Span::plain("\n"));
        }
        paragraph.extend(parse_inline(content));
    }
    if let Some(language) = code {
        let _ = language;
        blocks.push(Block::Code(code_lines.join("\n")));
    }
    flush_paragraph(&mut paragraph, &mut blocks);
    blocks
}

fn parse_heading(content: &str) -> Option<(u8, &str)> {
    let hashes = content.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &content[hashes..];
    rest.strip_prefix(' ').map(|rest| (hashes as u8, rest))
}

fn is_hr(content: &str) -> bool {
    let compact: String = content.chars().filter(|ch| !ch.is_whitespace()).collect();
    compact.len() >= 3
        && (compact.chars().all(|ch| ch == '-')
            || compact.chars().all(|ch| ch == '*')
            || compact.chars().all(|ch| ch == '_'))
}

fn parse_list_item(content: &str) -> Option<Block> {
    // 无序：- / * / +；任务清单：- [ ] / - [x]。
    if let Some(rest) = content
        .strip_prefix("- ")
        .or_else(|| content.strip_prefix("* "))
        .or_else(|| content.strip_prefix("+ "))
    {
        let (checked, rest) = parse_checkbox(rest);
        return Some(Block::ListItem {
            ordered: false,
            checked,
            marker: "•".into(),
            spans: parse_inline(rest),
        });
    }
    // 有序：1. / 1)。
    let digits = content.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &content[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(Block::ListItem {
                ordered: true,
                checked: None,
                marker: format!("{}.", &content[..digits]),
                spans: parse_inline(rest),
            });
        }
    }
    None
}

fn parse_checkbox(rest: &str) -> (Option<bool>, &str) {
    let lower = rest.to_ascii_lowercase();
    if let Some(after) = lower.strip_prefix("[ ] ") {
        let _ = after;
        return (Some(false), &rest[4..]);
    }
    if let Some(after) = lower.strip_prefix("[x] ") {
        let _ = after;
        return (Some(true), &rest[4..]);
    }
    (None, rest)
}

/// 行内解析：`text` 为不含块级标记的一行。
pub fn parse_inline(text: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    parse_inline_into(text, Style::default(), &mut spans);
    spans
        .into_iter()
        .filter(|span| !span.text.is_empty())
        .collect()
}

#[derive(Clone, Copy, Default)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    link: bool,
}

fn parse_inline_into(text: &str, style: Style, spans: &mut Vec<Span>) {
    let mut buffer = String::new();
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        // 转义：反斜杠后一个字符原样输出。
        if let Some(after) = rest.strip_prefix('\\')
            && let Some(ch) = after.chars().next()
        {
            buffer.push(ch);
            index += 1 + ch.len_utf8();
            continue;
        }
        if rest.starts_with("**") || rest.starts_with("__") {
            let marker = &rest[..2];
            if let Some(end) = rest[2..].find(marker) {
                push_buffer(&mut buffer, style, spans);
                parse_inline_into(
                    &rest[2..2 + end],
                    Style {
                        bold: true,
                        ..style
                    },
                    spans,
                );
                index += 2 + end + 2;
                continue;
            }
        }
        if let Some(inner) = rest.strip_prefix("~~")
            && let Some(end) = inner.find("~~")
        {
            push_buffer(&mut buffer, style, spans);
            parse_inline_into(
                &inner[..end],
                Style {
                    strike: true,
                    ..style
                },
                spans,
            );
            index += 2 + end + 2;
            continue;
        }
        let marker = rest.chars().next().expect("non-empty remainder");
        if matches!(marker, '*' | '_')
            && let Some(inner) = rest.strip_prefix(marker)
            && let Some(end) = inner.find(marker)
            && end > 0
        {
            push_buffer(&mut buffer, style, spans);
            parse_inline_into(
                &inner[..end],
                Style {
                    italic: true,
                    ..style
                },
                spans,
            );
            index += 1 + end + 1;
            continue;
        }
        if let Some(inner) = rest.strip_prefix('`')
            && let Some(end) = inner.find('`')
        {
            push_buffer(&mut buffer, style, spans);
            spans.push(Span {
                text: inner[..end].to_string(),
                code: true,
                ..Span::plain("")
            });
            index += 1 + end + 1;
            continue;
        }
        if rest.starts_with('[')
            && let Some(close) = rest.find(']')
            && rest[close..].starts_with("](")
            && let Some(end) = rest[close + 2..].find(')')
        {
            let label = &rest[1..close];
            let url = &rest[close + 2..close + 2 + end];
            push_buffer(&mut buffer, style, spans);
            let mut link_spans = Vec::new();
            parse_inline_into(
                label,
                Style {
                    link: true,
                    ..style
                },
                &mut link_spans,
            );
            for mut span in link_spans {
                // `push_buffer` 只标记「属于链接」，URL 在这里统一写实。
                span.link = Some(url.to_string());
                spans.push(span);
            }
            index += close + 2 + end + 1;
            continue;
        }
        let ch = rest.chars().next().expect("non-empty remainder");
        buffer.push(ch);
        index += ch.len_utf8();
    }
    push_buffer(&mut buffer, style, spans);
}

fn push_buffer(buffer: &mut String, style: Style, spans: &mut Vec<Span>) {
    if buffer.is_empty() {
        return;
    }
    spans.push(Span {
        text: std::mem::take(buffer),
        bold: style.bold,
        italic: style.italic,
        code: false,
        strike: style.strike,
        link: style.link.then(String::new),
    });
}

/// 渲染 Markdown 为 GPUI 元素（详情描述只读态）。
pub fn render_markdown(text: &str, p: &Palette, base_size: f32) -> AnyElement {
    let p = *p;
    let blocks = parse_markdown_cached(text);
    if blocks.is_empty() {
        return div().into_any_element();
    }
    let mut column = div().flex().flex_col().gap(px(SPACE_XS)).w_full();
    for (block_index, block) in blocks.iter().enumerate() {
        let element: AnyElement = match block {
            Block::Heading(level, spans) => {
                let size = match *level {
                    1 => base_size + 6.,
                    2 => base_size + 4.,
                    3 => base_size + 2.,
                    4 => base_size + 1.,
                    _ => base_size,
                };
                div()
                    .w_full()
                    .child(styled_line(
                        spans.as_slice(),
                        &p,
                        size,
                        FontWeight::SEMIBOLD,
                        p.ink,
                        block_index as u64,
                    ))
                    .into_any_element()
            }
            Block::Paragraph(spans) => styled_line(
                spans.as_slice(),
                &p,
                base_size,
                crate::theme::body_weight(),
                p.ink,
                block_index as u64,
            ),
            Block::ListItem {
                ordered,
                checked,
                marker,
                spans,
            } => {
                let marker = if *ordered {
                    marker.clone()
                } else if checked.is_some() {
                    String::new()
                } else {
                    marker.clone()
                };
                let mut row = div().flex().items_start().gap(px(SPACE_SM)).w_full();
                if let Some(done) = checked {
                    row = row.child(
                        div()
                            .mt(px(1.))
                            .child(widgets::checkbox(&p, *done, p.accent)),
                    );
                } else {
                    row = row.child(
                        div()
                            .w(px(16.))
                            .flex_shrink_0()
                            .text_size(crate::theme::font(base_size))
                            .text_color(p.muted)
                            .child(marker),
                    );
                }
                row.child(div().flex_1().min_w_0().child(styled_line(
                    spans.as_slice(),
                    &p,
                    base_size,
                    crate::theme::body_weight(),
                    p.ink,
                    block_index as u64,
                )))
                .into_any_element()
            }
            Block::Quote(spans) => div()
                .flex()
                .w_full()
                .border_l_2()
                .border_color(p.accent)
                .pl(px(SPACE_MD))
                .py(px(2.))
                .child(styled_line(
                    spans.as_slice(),
                    &p,
                    base_size,
                    crate::theme::body_weight(),
                    p.muted,
                    block_index as u64,
                ))
                .into_any_element(),
            Block::Code(code) => div()
                .w_full()
                .rounded(px(crate::theme::radius_menu()))
                .bg(p.control)
                .border_1()
                .border_color(p.stroke)
                .p(px(SPACE_SM))
                .font(theme::fonts::mono_font())
                .text_size(crate::theme::font(base_size - 1.))
                .text_color(p.ink)
                .child(code.clone())
                .into_any_element(),
            Block::Hr => div().w_full().h(px(1.)).bg(p.stroke).into_any_element(),
        };
        column = column.child(element);
    }
    column.into_any_element()
}

/// 一段行内文本 → StyledText（粗体/斜体/代码/删除线/链接按 run 着色）。
///
/// 含链接时改用 `InteractiveText`：其 `on_click` 按字符区间定位，可把
/// 点击交还系统浏览器（`cx.open_url`），同时保留整段文本的自动换行。
/// `id_seed` 由块序号传入，保证同一描述里多个链接文本的 ElementId 唯一。
fn styled_line(
    spans: &[Span],
    p: &Palette,
    size: f32,
    weight: FontWeight,
    color: Hsla,
    id_seed: u64,
) -> AnyElement {
    let mut plain = String::new();
    let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    let mut links: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for span in spans {
        let start = plain.len();
        plain.push_str(&span.text);
        let end = plain.len();
        let mut style = HighlightStyle::default();
        let mut touched = false;
        if span.bold {
            style.font_weight = Some(FontWeight::SEMIBOLD);
            touched = true;
        }
        if span.italic {
            style.font_style = Some(FontStyle::Italic);
            touched = true;
        }
        if span.code {
            style.color = Some(p.muted);
            style.background_color = Some(p.control);
            touched = true;
        }
        if span.strike {
            style.strikethrough = Some(gpui_kit::StrikethroughStyle::default());
            touched = true;
        }
        if let Some(url) = span.link.as_deref().filter(|url| !url.is_empty()) {
            style.color = Some(p.accent);
            style.underline = Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(p.accent),
                wavy: false,
            });
            touched = true;
            if start < end {
                links.push((start..end, url.to_string()));
            }
        }
        if touched && start < end {
            highlights.push((start..end, style));
        }
    }
    if plain.is_empty() {
        return div().into_any_element();
    }
    let font = theme::fonts::ui_font();
    let text_style = TextStyle {
        color,
        font_family: font.family,
        font_features: font.features,
        font_fallbacks: font.fallbacks,
        font_size: px(size).into(),
        font_weight: weight,
        font_style: font.style,
        ..Default::default()
    };
    if links.is_empty() {
        // 纯文本行走窗口级可选文本：拖选/双击选词/Ctrl+C 复制由根
        // `TextSelectionLayer` 承担；含链接的行仍走 InteractiveText（点击打开）。
        return div()
            .w_full()
            .child(
                SelectableText::new(
                    ElementId::NamedInteger("markdown-selectable".into(), id_seed),
                    plain,
                )
                .text_style(TextStyleRefinement {
                    color: Some(text_style.color),
                    font_family: Some(text_style.font_family.clone()),
                    font_features: Some(text_style.font_features.clone()),
                    font_fallbacks: text_style.font_fallbacks.clone(),
                    font_size: Some(text_style.font_size),
                    font_weight: Some(text_style.font_weight),
                    font_style: Some(text_style.font_style),
                    ..Default::default()
                })
                .highlights(highlights),
            )
            .into_any_element();
    }
    let text = StyledText::new(plain).with_default_highlights(&text_style, highlights);
    let ranges = links.iter().map(|(range, _)| range.clone()).collect();
    let urls = links.into_iter().map(|(_, url)| url).collect::<Vec<_>>();
    div()
        .w_full()
        .child(
            InteractiveText::new(
                ElementId::NamedInteger("markdown-link".into(), id_seed),
                text,
            )
            .on_click(ranges, move |index, _window, cx| {
                if let Some(url) = urls.get(index) {
                    cx.open_url(url);
                }
            }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_and_paragraphs() {
        let blocks = parse_markdown("# 标题\n\n正文 **粗** 与 `code`");
        assert_eq!(blocks.len(), 2);
        assert!(matches!(&blocks[0], Block::Heading(1, spans) if spans[0].text == "标题"));
        let Block::Paragraph(spans) = &blocks[1] else {
            panic!("expected paragraph");
        };
        assert!(spans.iter().any(|span| span.bold && span.text == "粗"));
        assert!(spans.iter().any(|span| span.code && span.text == "code"));
    }

    #[test]
    fn parses_lists_checkboxes_and_quotes() {
        let blocks = parse_markdown("- [ ] 待办\n- [x] 完成\n1. 第一\n> 引用");
        assert!(matches!(
            &blocks[0],
            Block::ListItem {
                checked: Some(false),
                ..
            }
        ));
        assert!(matches!(
            &blocks[1],
            Block::ListItem {
                checked: Some(true),
                ..
            }
        ));
        assert!(matches!(
            &blocks[2],
            Block::ListItem { ordered: true, marker, .. } if marker == "1."
        ));
        assert!(matches!(&blocks[3], Block::Quote(_)));
    }

    #[test]
    fn parses_fenced_code_verbatim() {
        let blocks = parse_markdown("```rust\nfn main() {}\n# not heading\n```");
        assert_eq!(
            blocks,
            vec![Block::Code("fn main() {}\n# not heading".into())]
        );
    }

    #[test]
    fn inline_styles_and_links() {
        let spans = parse_inline("a **b** *c* ~~d~~ [e](https://x.y)");
        assert!(spans.iter().any(|span| span.bold && span.text == "b"));
        assert!(spans.iter().any(|span| span.italic && span.text == "c"));
        assert!(spans.iter().any(|span| span.strike && span.text == "d"));
        assert!(
            spans
                .iter()
                .any(|span| span.link.as_deref() == Some("https://x.y") && span.text == "e")
        );
    }
}
