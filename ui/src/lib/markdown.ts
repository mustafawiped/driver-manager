// A small Markdown reader for the assistant's replies: paragraphs, headings, bold and
// italic, inline code, code blocks, bullet and numbered lists, quotes, rules and tables.
// It turns text into a tree that `components/Markdown.tsx` renders as React elements; no
// HTML is ever parsed or emitted, so markup in a reply is shown as the text it is. Links and
// bare URLs stay text: the app opens only links the backend knows (`open_link`). Pure.

export type Inline =
  | { kind: "text"; text: string }
  | { kind: "code"; text: string }
  | { kind: "strong"; children: Inline[] }
  | { kind: "em"; children: Inline[] }
  /** `[text](url)`: shown as the text, then the URL as text. */
  | { kind: "link"; children: Inline[]; url: string }
  /** A bare `https://…` or `<https://…>`. */
  | { kind: "url"; url: string }
  | { kind: "break" };

export type Block =
  | { kind: "paragraph"; content: Inline[] }
  | { kind: "heading"; level: number; content: Inline[] }
  | { kind: "code"; language: string | null; text: string }
  | { kind: "list"; ordered: boolean; start: number; items: Block[][] }
  | { kind: "quote"; blocks: Block[] }
  | { kind: "rule" }
  | { kind: "table"; header: Inline[][]; rows: Inline[][][] };

// Blocks ---------------------------------------------------------------------------------

const FENCE_OPEN = /^ {0,3}(`{3,}|~{3,})[ \t]*([^`\s]*)[^`]*$/;
const HEADING = /^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$/;
const RULE = /^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$/;
const QUOTE = /^ {0,3}> ?(.*)$/;
const LIST_ITEM = /^( *)([-*+]|\d{1,9}[.)])(?:([ \t]+)(.*))?$/;
const TABLE_SEPARATOR = /^ {0,3}\|?[ \t]*:?-+:?[ \t]*(?:\|[ \t]*:?-+:?[ \t]*)*\|?[ \t]*$/;

function isBlank(line: string): boolean {
  return line.trim() === "";
}

function indentOf(line: string): number {
  return line.length - line.trimStart().length;
}

interface ListMarker {
  indent: number;
  ordered: boolean;
  start: number;
  /** Where the item's own text starts: later lines indented this far belong to it. */
  contentOffset: number;
  content: string;
}

function listMarker(line: string): ListMarker | null {
  const m = LIST_ITEM.exec(line);
  if (m === null) return null;
  const indent = m[1]?.length ?? 0;
  const marker = m[2] ?? "-";
  const spaces = m[3] ?? "";
  const content = m[4] ?? "";
  // "-" alone on a line is an empty item; "-text" is not an item.
  if (spaces === "" && content !== "") return null;
  const ordered = /\d/.test(marker);
  const gap = spaces.length === 0 || spaces.length > 4 ? 1 : spaces.length;
  return { indent, ordered, start: ordered ? Number.parseInt(marker, 10) : 1, contentOffset: indent + marker.length + gap, content };
}

function isTableStart(lines: readonly string[], i: number): boolean {
  const head = lines[i];
  const separator = lines[i + 1];
  return head !== undefined && separator !== undefined && head.includes("|") && separator.includes("-") && TABLE_SEPARATOR.test(separator);
}

/** A line that ends a paragraph because it starts another block. */
function startsBlock(lines: readonly string[], i: number): boolean {
  const line = lines[i] ?? "";
  return (
    FENCE_OPEN.test(line) ||
    HEADING.test(line) ||
    RULE.test(line) ||
    QUOTE.test(line) ||
    (indentOf(line) < 4 && listMarker(line) !== null && listMarker(line)?.content !== "") ||
    isTableStart(lines, i)
  );
}

/** Cells of one table row: split on pipes that are not escaped, outer pipes dropped. */
function tableCells(line: string): string[] {
  let row = line.trim();
  if (row.startsWith("|")) row = row.slice(1);
  if (row.endsWith("|") && !row.endsWith("\\|")) row = row.slice(0, -1);
  const cells: string[] = [];
  let cell = "";
  for (let i = 0; i < row.length; i++) {
    const c = row[i];
    if (c === "\\" && row[i + 1] === "|") {
      cell += "|";
      i++;
    } else if (c === "|") {
      cells.push(cell.trim());
      cell = "";
    } else {
      cell += c;
    }
  }
  cells.push(cell.trim());
  return cells;
}

function parseBlocks(lines: readonly string[]): Block[] {
  const blocks: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i] ?? "";
    if (isBlank(line)) {
      i++;
      continue;
    }

    // A fence that is never closed (a reply still streaming) runs to the end.
    const fence = FENCE_OPEN.exec(line);
    if (fence !== null) {
      const marker = fence[1] ?? "```";
      const indent = indentOf(line);
      const body: string[] = [];
      i++;
      while (i < lines.length) {
        const l = lines[i] ?? "";
        const close = /^ {0,3}(`{3,}|~{3,})[ \t]*$/.exec(l);
        if (close !== null && close[1]?.[0] === marker[0] && (close[1]?.length ?? 0) >= marker.length) {
          i++;
          break;
        }
        // Lines lose as much indentation as the opening fence had.
        body.push(l.slice(Math.min(indent, indentOf(l))));
        i++;
      }
      blocks.push({ kind: "code", language: fence[2] ? fence[2] : null, text: body.join("\n") });
      continue;
    }

    const heading = HEADING.exec(line);
    if (heading !== null) {
      blocks.push({ kind: "heading", level: heading[1]?.length ?? 1, content: parseInline(heading[2] ?? "") });
      i++;
      continue;
    }

    if (RULE.test(line)) {
      blocks.push({ kind: "rule" });
      i++;
      continue;
    }

    if (QUOTE.test(line)) {
      const inner: string[] = [];
      while (i < lines.length) {
        const m = QUOTE.exec(lines[i] ?? "");
        if (m === null) break;
        inner.push(m[1] ?? "");
        i++;
      }
      blocks.push({ kind: "quote", blocks: parseBlocks(inner) });
      continue;
    }

    const first = indentOf(line) < 4 ? listMarker(line) : null;
    if (first !== null) {
      const list = parseList(lines, i, first);
      blocks.push(list.block);
      i = list.next;
      continue;
    }

    if (isTableStart(lines, i)) {
      const header = tableCells(line).map(parseInline);
      const rows: Inline[][][] = [];
      i += 2;
      while (i < lines.length && !isBlank(lines[i] ?? "") && (lines[i] ?? "").includes("|")) {
        rows.push(tableCells(lines[i] ?? "").map(parseInline));
        i++;
      }
      blocks.push({ kind: "table", header, rows });
      continue;
    }

    // A paragraph: up to a blank line or the start of another block.
    const text: string[] = [line.trim()];
    i++;
    while (i < lines.length && !isBlank(lines[i] ?? "") && !startsBlock(lines, i)) {
      text.push((lines[i] ?? "").trim());
      i++;
    }
    blocks.push({ kind: "paragraph", content: parseInline(text.join("\n")) });
  }
  return blocks;
}

function parseList(lines: readonly string[], from: number, first: ListMarker): { block: Block; next: number } {
  const items: Block[][] = [];
  let i = from;
  let marker: ListMarker | null = first;
  while (marker !== null) {
    const item: string[] = [marker.content];
    const { indent, contentOffset } = marker;
    i++;
    while (i < lines.length) {
      const l = lines[i] ?? "";
      if (isBlank(l)) {
        // A blank line ends the item unless the next text is indented under it.
        let j = i;
        while (j < lines.length && isBlank(lines[j] ?? "")) j++;
        if (j < lines.length && indentOf(lines[j] ?? "") >= contentOffset) {
          for (; i < j; i++) item.push("");
          continue;
        }
        break;
      }
      const own = indentOf(l);
      if (own >= contentOffset) {
        item.push(l.slice(contentOffset));
      } else if (listMarker(l) !== null) {
        // Deeper than this item's marker: a nested list, even if indented less than the text.
        if (own <= indent) break;
        item.push(l.slice(own));
      } else if (startsBlock(lines, i)) {
        break;
      } else {
        // A lazy continuation of the item's paragraph.
        item.push(l.trim());
      }
      i++;
    }
    items.push(parseBlocks(item));

    // The list goes on with the next item of the same kind, blank lines between allowed.
    let j = i;
    while (j < lines.length && isBlank(lines[j] ?? "")) j++;
    const next = j < lines.length ? listMarker(lines[j] ?? "") : null;
    if (next !== null && next.ordered === first.ordered && next.indent < first.contentOffset && next.indent < 4) {
      i = j;
      marker = next;
    } else {
      marker = null;
    }
  }
  return { block: { kind: "list", ordered: first.ordered, start: first.start, items }, next: i };
}

/** Reads a whole reply. Never throws: anything it does not recognise stays text. */
export function parseMarkdown(source: string): Block[] {
  return parseBlocks(source.replace(/\r\n?/g, "\n").split("\n"));
}

// Inline ---------------------------------------------------------------------------------

const ESCAPABLE = /[!-/:-@[-`{-~]/;
const ALNUM = /[\p{L}\p{N}]/u;
const URL_START = /^https?:\/\//i;
const URL_RUN = /^https?:\/\/[^\s<>"'`]+/i;

function isSpace(c: string | undefined): boolean {
  return c === undefined || /\s/.test(c);
}

/** Trims punctuation that ends the sentence rather than the URL; keeps balanced parentheses. */
function trimUrl(url: string): string {
  let out = url;
  for (;;) {
    const last = out[out.length - 1];
    if (last === undefined) return out;
    if (".,;:!?'\"]".includes(last)) {
      out = out.slice(0, -1);
    } else if (last === ")" && (out.match(/\(/g)?.length ?? 0) < (out.match(/\)/g)?.length ?? 0)) {
      out = out.slice(0, -1);
    } else {
      return out;
    }
  }
}

/**
 * Where emphasis of `size` (1 to 3) `*` or `_` that opens before `from` closes, or -1.
 * A closer is a run of the same character of that size, or of three (which closes an inner
 * emphasis too: `**bold *both***`); it follows text, and an `_` closer is not inside a word.
 */
function findCloser(src: string, from: number, c: string, size: number): number {
  let j = from;
  while (j < src.length) {
    const ch = src[j];
    if (ch === "\\") {
      j += 2;
      continue;
    }
    if (ch === "`") {
      // Emphasis does not close inside a code span.
      const run = /^`+/.exec(src.slice(j))?.[0] ?? "`";
      const end = src.indexOf(run, j + run.length);
      j = end === -1 ? j + run.length : end + run.length;
      continue;
    }
    if (ch === c) {
      const length = sameRun(src, j);
      const end = j + length;
      if ((length === size || length === 3) && j > from && !isSpace(src[j - 1]) && !(c === "_" && ALNUM.test(src[end] ?? ""))) {
        return end - size;
      }
      j = end;
      continue;
    }
    j++;
  }
  return -1;
}

/** Length of the run of the character at `i`. */
function sameRun(src: string, i: number): number {
  let j = i;
  while (src[j] === src[i]) j++;
  return j - i;
}

export function parseInline(src: string): Inline[] {
  const out: Inline[] = [];
  let text = "";
  const flush = () => {
    if (text !== "") out.push({ kind: "text", text });
    text = "";
  };

  let i = 0;
  while (i < src.length) {
    const c = src[i] ?? "";
    const rest = src.slice(i);

    if (c === "\\" && ESCAPABLE.test(src[i + 1] ?? "")) {
      text += src[i + 1];
      i += 2;
      continue;
    }

    if (c === "\n") {
      flush();
      out.push({ kind: "break" });
      i++;
      continue;
    }

    if (c === "`") {
      const run = /^`+/.exec(rest)?.[0] ?? "`";
      const end = src.indexOf(run, i + run.length);
      // The closer is a run of exactly the same length.
      let close = end;
      while (close !== -1 && src[close + run.length] === "`") close = src.indexOf(run, close + run.length + 1);
      if (close === -1) {
        text += run;
        i += run.length;
        continue;
      }
      let code = src.slice(i + run.length, close).replace(/\n/g, " ");
      if (code.length > 2 && code.startsWith(" ") && code.endsWith(" ") && code.trim() !== "") code = code.slice(1, -1);
      flush();
      out.push({ kind: "code", text: code });
      i = close + run.length;
      continue;
    }

    if (c === "*" || c === "_") {
      const length = sameRun(src, i);
      // `_` inside a word (snake_case) is text.
      const opens = c === "*" || !ALNUM.test(src[i - 1] ?? "");
      let matched = false;
      for (const size of [3, 2, 1]) {
        if (size > length || !opens || isSpace(src[i + length])) continue;
        const close = findCloser(src, i + length, c, size);
        if (close === -1) continue;
        const inner = parseInline(src.slice(i + length, close));
        const node: Inline =
          size === 3
            ? { kind: "em", children: [{ kind: "strong", children: inner }] }
            : size === 2
              ? { kind: "strong", children: inner }
              : { kind: "em", children: inner };
        flush();
        // Delimiters of the run beyond the ones used stay text.
        if (length > size) out.push({ kind: "text", text: c.repeat(length - size) });
        out.push(node);
        i = close + size;
        matched = true;
        break;
      }
      if (!matched) {
        text += c.repeat(length);
        i += length;
      }
      continue;
    }

    if (c === "[") {
      // The URL may hold balanced parentheses: (https://example.com/a_(b)).
      const link = /^\[([^\]\n]*)\]\(((?:[^()\s]|\([^()\s]*\))+)(?:[ \t]+"[^"\n]*")?\)/.exec(rest);
      if (link !== null) {
        flush();
        out.push({ kind: "link", children: parseInline(link[1] ?? ""), url: link[2] ?? "" });
        i += link[0].length;
        continue;
      }
    }

    if (c === "<") {
      const auto = /^<(https?:\/\/[^\s<>]+)>/i.exec(rest);
      if (auto !== null) {
        flush();
        out.push({ kind: "url", url: auto[1] ?? "" });
        i += auto[0].length;
        continue;
      }
    }

    if ((c === "h" || c === "H") && URL_START.test(rest) && !ALNUM.test(src[i - 1] ?? "")) {
      const url = trimUrl(URL_RUN.exec(rest)?.[0] ?? "");
      if (url.length > "https://".length - 1 && !/^https?:\/\/$/i.test(url)) {
        flush();
        out.push({ kind: "url", url });
        i += url.length;
        continue;
      }
    }

    text += c;
    i++;
  }
  flush();
  return out;
}

/** The plain text of inline content, for labels and tests. */
export function inlineText(content: readonly Inline[]): string {
  return content
    .map((n) => {
      switch (n.kind) {
        case "text":
        case "code":
          return n.text;
        case "strong":
        case "em":
          return inlineText(n.children);
        case "link":
          return inlineText(n.children);
        case "url":
          return n.url;
        case "break":
          return "\n";
      }
    })
    .join("");
}
