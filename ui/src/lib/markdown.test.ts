import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Markdown } from "../components/Markdown";
import { inlineText, parseInline, parseMarkdown, type Block, type Inline } from "./markdown";

function render(text: string): string {
  return renderToStaticMarkup(createElement(Markdown, { text }));
}

function paragraph(text: string): Inline[] {
  const blocks = parseMarkdown(text);
  expect(blocks).toHaveLength(1);
  const [block] = blocks;
  if (block?.kind !== "paragraph") throw new Error(`expected a paragraph, got ${block?.kind}`);
  return block.content;
}

describe("parseMarkdown blocks", () => {
  it("reads paragraphs, headings, code blocks, lists, quotes, rules and tables", () => {
    const blocks = parseMarkdown(
      [
        "# Title",
        "",
        "First line",
        "second line",
        "",
        "## Steps",
        "1. One",
        "2. Two",
        "",
        "- Apple",
        "- Pear",
        "",
        "```powershell",
        "pnputil /enum-drivers",
        "  indented",
        "```",
        "> quoted",
        "",
        "---",
        "",
        "| Driver | Version |",
        "| --- | ---: |",
        "| Intel | `2.1.4.3` |",
      ].join("\n"),
    );
    expect(blocks.map((b) => b.kind)).toEqual([
      "heading", "paragraph", "heading", "list", "list", "code", "quote", "rule", "table",
    ]);
    expect(blocks[0]).toEqual({ kind: "heading", level: 1, content: [{ kind: "text", text: "Title" }] });
    expect(blocks[2]).toMatchObject({ kind: "heading", level: 2 });
    expect(blocks[3]).toMatchObject({ kind: "list", ordered: true, start: 1 });
    expect(blocks[4]).toMatchObject({ kind: "list", ordered: false });
    expect(blocks[5]).toEqual({ kind: "code", language: "powershell", text: "pnputil /enum-drivers\n  indented" });
    const table = blocks[8] as Extract<Block, { kind: "table" }>;
    expect(table.header.map(inlineText)).toEqual(["Driver", "Version"]);
    expect(table.rows[0]?.[1]).toEqual([{ kind: "code", text: "2.1.4.3" }]);
  });

  it("keeps a paragraph's line breaks", () => {
    expect(paragraph("one\ntwo")).toEqual([{ kind: "text", text: "one" }, { kind: "break" }, { kind: "text", text: "two" }]);
  });

  it("nests an indented list in its item and continues a numbered list after blank lines", () => {
    const blocks = parseMarkdown("1. First\n   - a\n   - b\n\n2. Second\n3) Third");
    expect(blocks).toHaveLength(1);
    const list = blocks[0] as Extract<Block, { kind: "list" }>;
    expect(list.items).toHaveLength(3);
    expect(list.items[0]?.map((b) => b.kind)).toEqual(["paragraph", "list"]);
    const nested = list.items[0]?.[1] as Extract<Block, { kind: "list" }>;
    expect(nested.items.map((item) => item.map((b) => (b.kind === "paragraph" ? inlineText(b.content) : b.kind)))).toEqual([
      ["a"],
      ["b"],
    ]);
  });

  it("starts an ordered list at its first number", () => {
    expect(parseMarkdown("3. Third\n4. Fourth")[0]).toMatchObject({ kind: "list", ordered: true, start: 3 });
  });

  it("runs an unclosed code fence to the end, as a reply does while it streams", () => {
    expect(parseMarkdown("Run this:\n```\nsfc /scannow")).toEqual([
      { kind: "paragraph", content: [{ kind: "text", text: "Run this:" }] },
      { kind: "code", language: null, text: "sfc /scannow" },
    ]);
  });

  it("does not take a hashtag or a dash glued to a word for a heading or a list", () => {
    expect(parseMarkdown("#hashtag")[0]?.kind).toBe("paragraph");
    expect(parseMarkdown("-flag")[0]?.kind).toBe("paragraph");
  });
});

describe("parseInline", () => {
  it("reads bold, italic, both, and inline code", () => {
    expect(parseInline("**bold** and *it* and _it_ and ***both*** and `x*y`")).toEqual([
      { kind: "strong", children: [{ kind: "text", text: "bold" }] },
      { kind: "text", text: " and " },
      { kind: "em", children: [{ kind: "text", text: "it" }] },
      { kind: "text", text: " and " },
      { kind: "em", children: [{ kind: "text", text: "it" }] },
      { kind: "text", text: " and " },
      { kind: "em", children: [{ kind: "strong", children: [{ kind: "text", text: "both" }] }] },
      { kind: "text", text: " and " },
      { kind: "code", text: "x*y" },
    ]);
  });

  it("nests emphasis", () => {
    expect(parseInline("*a **b** c*")).toEqual([
      {
        kind: "em",
        children: [
          { kind: "text", text: "a " },
          { kind: "strong", children: [{ kind: "text", text: "b" }] },
          { kind: "text", text: " c" },
        ],
      },
    ]);
  });

  it("leaves snake_case, arithmetic, escapes and unclosed markers as text", () => {
    expect(inlineText(parseInline("snake_case_name"))).toBe("snake_case_name");
    expect(parseInline("2 * 3 * 4")).toEqual([{ kind: "text", text: "2 * 3 * 4" }]);
    expect(parseInline("\\*not\\* bold")).toEqual([{ kind: "text", text: "*not* bold" }]);
    expect(parseInline("**open")).toEqual([{ kind: "text", text: "**open" }]);
    expect(parseInline("`open")).toEqual([{ kind: "text", text: "`open" }]);
  });

  it("keeps links and bare URLs as text, without sentence punctuation", () => {
    expect(parseInline("See [the notes](https://example.com/a) or https://example.com/b.")).toEqual([
      { kind: "text", text: "See " },
      { kind: "link", children: [{ kind: "text", text: "the notes" }], url: "https://example.com/a" },
      { kind: "text", text: " or " },
      { kind: "url", url: "https://example.com/b" },
      { kind: "text", text: "." },
    ]);
    expect(parseInline("(https://example.com/x_(y))")).toEqual([
      { kind: "text", text: "(" },
      { kind: "url", url: "https://example.com/x_(y)" },
      { kind: "text", text: ")" },
    ]);
    expect(parseInline("<https://example.com>")).toEqual([{ kind: "url", url: "https://example.com" }]);
  });
});

describe("Markdown rendering", () => {
  it("builds the elements for each block", () => {
    const html = render("## Steps\n\n1. **Open** it\n2. Run `pnputil`\n\n- one\n\n```\ncode\n```");
    expect(html).toContain('<h4 class="md-h2">Steps</h4>');
    expect(html).toContain('<ol class="md-list md-ol"><li><strong>Open</strong> it</li><li>Run <code class="md-code mono">pnputil</code></li></ol>');
    expect(html).toContain('<ul class="md-list md-ul"><li>one</li></ul>');
    expect(html).toContain('<code class="mono">code</code></pre>');
  });

  it("renders HTML and script in a reply as inert text", () => {
    const html = render('<script>alert("x")</script>\n\n<img src=x onerror=alert(1)> **<b>bold</b>**\n\n```\n<iframe src="https://evil.example"></iframe>\n```');
    expect(html).not.toMatch(/<script|<img|<b>|<iframe/i);
    expect(html).toContain("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;");
    expect(html).toContain("&lt;img src=x onerror=alert(1)&gt;");
    expect(html).toContain("<strong>&lt;b&gt;bold&lt;/b&gt;</strong>");
    expect(html).toContain("&lt;iframe src=&quot;https://evil.example&quot;&gt;&lt;/iframe&gt;");
  });

  it("shows links and URLs as selectable text, never as anchors", () => {
    const html = render("[click me](javascript:alert(1)) and [notes](https://example.com/n) and https://example.com/raw");
    expect(html).not.toContain("<a");
    expect(html).not.toContain("href");
    expect(html).toContain('click me (<span class="md-url mono">javascript:alert(1)</span>)');
    expect(html).toContain('notes (<span class="md-url mono">https://example.com/n</span>)');
    expect(html).toContain('<span class="md-url mono">https://example.com/raw</span>');
  });
});
