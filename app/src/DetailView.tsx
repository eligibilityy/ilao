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
      return `<img src="${escape(convertFileSrc(`image:${local[1]}`, "icon"))}" alt="${escape(text)}">`;
    },
  },
});

const ONLY_AN_IMAGE = /^\s*!\[[^\]]*\]\((?:<[^>]*>|[^)\s]*)\)\s*$/;

export function DetailView({ detail, wide }: { detail: Detail | null; wide?: boolean }) {
  const html = useMemo(() => (detail ? (markdown.parse(detail.markdown, { async: false }) as string) : ""), [detail]);
  const onlyAnImage = detail !== null && ONLY_AN_IMAGE.test(detail.markdown);
  return (
    <section className={wide ? "detail wide" : "detail"}>
      <div className={onlyAnImage ? "markdown only-image" : "markdown"} dangerouslySetInnerHTML={{ __html: html }} />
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
