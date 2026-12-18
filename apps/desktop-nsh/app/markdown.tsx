// 轻量 Markdown 渲染子集（对齐 Tauri shared/markdown-lite.tsx 口径）：
// 标题(#) / 无序列表(-、*) / 有序列表(1.) / 引用(>，不嵌套) / 代码块(```) / 段落；
// 行内标记（**粗体**、*斜体*、`code`、~~删除线~~、[label](url)）在纯文本块渲染下
// 剥去标记保留可读内容，不做完整 CommonMark。
import { Text, View } from "nsh";

export interface MarkdownBlock {
  kind: "heading" | "paragraph" | "bullet" | "ordered" | "quote" | "code";
  text: string;
  level?: number;
  ordinal?: number;
}

/** 行内标记收敛为纯文本可读形式（链接保留 `label`）。 */
export function stripInlineMarkdown(text: string): string {
  return text
    .replace(/`([^`]*)`/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/~~([^~]+)~~/g, "$1")
    .replace(/\*([^*]+)\*/g, "$1")
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, "$1");
}

/** 块级解析：逐行归并段落/列表/引用/代码块。 */
export function parseMarkdownBlocks(raw: string): MarkdownBlock[] {
  const lines = (raw ?? "").replace(/\r\n?/g, "\n").split("\n");
  const blocks: MarkdownBlock[] = [];
  let paragraph: string[] = [];
  let quote: string[] = [];
  let code: string[] = [];
  let inCode = false;
  let orderedSeq = 0;

  const flushParagraph = () => {
    if (paragraph.length === 0) return;
    blocks.push({ kind: "paragraph", text: stripInlineMarkdown(paragraph.join("\n")) });
    paragraph = [];
  };
  const flushQuote = () => {
    if (quote.length === 0) return;
    blocks.push({ kind: "quote", text: stripInlineMarkdown(quote.join("\n")) });
    quote = [];
  };
  const flushCode = () => {
    if (code.length === 0) return;
    blocks.push({ kind: "code", text: code.join("\n") });
    code = [];
  };
  const flushAll = () => {
    flushParagraph();
    flushQuote();
    flushCode();
  };

  for (const line of lines) {
    if (line.trim().startsWith("```")) {
      if (inCode) {
        flushCode();
        inCode = false;
      } else {
        flushAll();
        inCode = true;
      }
      continue;
    }
    if (inCode) {
      code.push(line);
      continue;
    }
    const trimmed = line.trim();
    if (trimmed === "") {
      flushAll();
      continue;
    }
    const heading = /^(#{1,4})\s+(.*)$/.exec(trimmed);
    if (heading != null) {
      flushAll();
      blocks.push({
        kind: "heading",
        level: heading[1].length,
        text: stripInlineMarkdown(heading[2]),
      });
      continue;
    }
    const bullet = /^[-*]\s+(.*)$/.exec(trimmed);
    if (bullet != null) {
      flushParagraph();
      flushQuote();
      blocks.push({ kind: "bullet", text: stripInlineMarkdown(bullet[1]) });
      continue;
    }
    const ordered = /^(\d+)[.)]\s+(.*)$/.exec(trimmed);
    if (ordered != null) {
      flushParagraph();
      flushQuote();
      orderedSeq += 1;
      blocks.push({
        kind: "ordered",
        ordinal: Number(ordered[1]) || orderedSeq,
        text: stripInlineMarkdown(ordered[2]),
      });
      continue;
    }
    if (trimmed.startsWith(">")) {
      flushParagraph();
      quote.push(trimmed.replace(/^>\s?/, ""));
      continue;
    }
    flushQuote();
    paragraph.push(trimmed);
  }
  flushAll();
  return blocks;
}

/** 只读描述块渲染（详情/提示预览共用）。 */
export function MarkdownView(props: { text: string; tone?: "muted" | "default" }) {
  const blocks = () => parseMarkdownBlocks(props.text);
  const baseTone = () =>
    props.tone === "muted" ? "text-muted-foreground" : "text-foreground";
  return (
    <View class="flex-col gap-[4px]">
      <Each of={blocks()} key={(block, index) => `${block.kind}-${index}`}>
        {(block) => {
          const b = block();
          if (b.kind === "heading") {
            return (
              <Text
                class={
                  (b.level ?? 1) <= 1
                    ? `text-[15px] font-semibold ${baseTone()}`
                    : `text-[13px] font-semibold ${baseTone()}`
                }
              >
                {b.text}
              </Text>
            );
          }
          if (b.kind === "bullet") {
            return (
              <View class="flex-row items-start gap-[6px]">
                <Text class={`text-[13px] leading-[20px] ${baseTone()}`}>•</Text>
                <Text class={`flex-1 min-w-0 text-[13px] leading-[20px] ${baseTone()}`}>
                  {b.text}
                </Text>
              </View>
            );
          }
          if (b.kind === "ordered") {
            return (
              <View class="flex-row items-start gap-[6px]">
                <Text class={`text-[13px] leading-[20px] ${baseTone()}`}>
                  {`${b.ordinal ?? 1}.`}
                </Text>
                <Text class={`flex-1 min-w-0 text-[13px] leading-[20px] ${baseTone()}`}>
                  {b.text}
                </Text>
              </View>
            );
          }
          if (b.kind === "quote") {
            return (
              <View class="border-l-[2px] border-primary pl-[8px]">
                <Text class="text-[13px] leading-[20px] text-muted-foreground">{b.text}</Text>
              </View>
            );
          }
          if (b.kind === "code") {
            return (
              <View class="rounded-[10px] bg-muted px-[10px] py-[8px]">
                <Text class={`text-[12px] leading-[18px] ${baseTone()}`}>{b.text}</Text>
              </View>
            );
          }
          return (
            <Text class={`text-[13px] leading-[20px] ${baseTone()}`}>{b.text}</Text>
          );
        }}
      </Each>
    </View>
  );
}

/** 纯文本摘要（悬停提示用：块间以换行连接，剥离标记）。 */
export function markdownSummary(raw: string, maxChars = 280): string {
  const text = parseMarkdownBlocks(raw)
    .map((block) => block.text)
    .join("\n");
  return text.length > maxChars ? `${text.slice(0, maxChars)}…` : text;
}
