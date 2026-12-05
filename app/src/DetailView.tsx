import { useMemo } from "react";
import { Marked, type Tokens } from "marked";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Detail } from "./bindings/Detail";

function escape(text: string): string {
  return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

const LOCAL_PATH = /^(?:file:\/\/\/?)?([a-z]:[\\/].*)$/i;

function decoded(href: string): string {
  try {
    return decodeURI(href);
  } catch {
    return href;
  }
}

// A Plugin's markdown can't add markup of its own: raw HTML shows as text. Links show as
// text too, since following one would navigate the launcher's own page away. Images may be
// local files, drawn through the icon protocol; anything else shows its alt text.
const markdown = new Marked({
  gfm: true,
  renderer: {
    html: ({ text }: Tokens.HTML | Tokens.Tag) => escape(text),
    link({ tokens }: Tokens.Link) {
      return `<span class="link">${this.parser.parseInline(tokens)}</span>`;
    },
    image({ href, text }: Tokens.Image) {
      const local = LOCAL_PATH.exec(decoded(href));
      if (!local) return escape(text);
      return `<img src="${escape(convertFileSrc(`thumb:${local[1]}`, "icon"))}" alt="${escape(text)}">`;
    },
  },
});

export function DetailView({ detail, wide }: { detail: Detail | null; wide?: boolean }) {
  const html = useMemo(() => (detail ? (markdown.parse(detail.markdown, { async: false }) as string) : ""), [detail]);
  return (
    <section className={wide ? "detail wide" : "detail"}>
      <div className="markdown" dangerouslySetInnerHTML={{ __html: html }} />
      {detail && detail.metadata && detail.metadata.length > 0 && (
        <dl className="metadata">
          {detail.metadata.map((entry, i) => (
            <div key={i} className="metadata-entry">
              <dt>{entry.label}</dt>
              <dd>{entry.text}</dd>
            </div>
          ))}
        </dl>
      )}
    </section>
  );
}
