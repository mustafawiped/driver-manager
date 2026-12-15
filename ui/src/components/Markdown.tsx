import { useMemo } from "react";
import { tr } from "../i18n";
import { parseMarkdown, type Block, type Inline } from "../lib/markdown";

/**
 * An assistant reply as React elements (`lib/markdown.ts`). Text only: no HTML is parsed or
 * injected, and URLs stay selectable text rather than links, because the app opens only
 * links the backend knows. Headings start at h3, under the view's h1 and the turn.
 */
export function Markdown({ text }: { text: string }) {
  const blocks = useMemo(() => parseMarkdown(text), [text]);
  return (
    <div className="md">
      <Blocks blocks={blocks} />
    </div>
  );
}

function Blocks({ blocks }: { blocks: readonly Block[] }) {
  return blocks.map((block, i) => <BlockView key={i} block={block} />);
}

function BlockView({ block }: { block: Block }) {
  switch (block.kind) {
    case "paragraph":
      return (
        <p>
          <Inlines content={block.content} />
        </p>
      );
    case "heading": {
      const content = <Inlines content={block.content} />;
      if (block.level <= 1) return <h3 className="md-h1">{content}</h3>;
      if (block.level === 2) return <h4 className="md-h2">{content}</h4>;
      return <h5 className="md-h3">{content}</h5>;
    }
    case "code":
      return (
        <pre className="md-pre scroll" tabIndex={0} aria-label={block.language === null ? tr.assistant.code : tr.assistant.codeIn(block.language)}>
          <code className="mono">{block.text}</code>
        </pre>
      );
    case "list": {
      const items = block.items.map((item, i) => (
        <li key={i}>
          <ListItem blocks={item} />
        </li>
      ));
      return block.ordered ? (
        <ol className="md-list md-ol" start={block.start === 1 ? undefined : block.start}>
          {items}
        </ol>
      ) : (
        <ul className="md-list md-ul">{items}</ul>
      );
    }
    case "quote":
      return (
        <blockquote className="md-quote">
          <Blocks blocks={block.blocks} />
        </blockquote>
      );
    case "rule":
      return <hr className="md-rule" />;
    case "table":
      return (
        <div className="md-table-wrap scroll">
          <table className="md-table">
            <thead>
              <tr>
                {block.header.map((cell, i) => (
                  <th key={i} scope="col">
                    <Inlines content={cell} />
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {block.rows.map((row, r) => (
                <tr key={r}>
                  {row.map((cell, i) => (
                    <td key={i}>
                      <Inlines content={cell} />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
  }
}

/** A tight item (one paragraph) renders its text without a paragraph around it. */
function ListItem({ blocks }: { blocks: readonly Block[] }) {
  const only = blocks.length === 1 ? blocks[0] : undefined;
  if (only?.kind === "paragraph") return <Inlines content={only.content} />;
  return <Blocks blocks={blocks} />;
}

function Inlines({ content }: { content: readonly Inline[] }) {
  return content.map((node, i) => <InlineView key={i} node={node} />);
}

function InlineView({ node }: { node: Inline }) {
  switch (node.kind) {
    case "text":
      return node.text;
    case "code":
      return <code className="md-code mono">{node.text}</code>;
    case "strong":
      return (
        <strong>
          <Inlines content={node.children} />
        </strong>
      );
    case "em":
      return (
        <em>
          <Inlines content={node.children} />
        </em>
      );
    case "link": {
      const label = <Inlines content={node.children} />;
      // The text, then where it points, as text the user can select and copy.
      const same = node.children.length === 1 && node.children[0]?.kind === "text" && node.children[0].text === node.url;
      return same ? (
        <span className="md-url mono">{node.url}</span>
      ) : (
        <>
          {label} (<span className="md-url mono">{node.url}</span>)
        </>
      );
    }
    case "url":
      return <span className="md-url mono">{node.url}</span>;
    case "break":
      return <br />;
  }
}
