import { useEffect, useMemo, type KeyboardEvent, type RefObject } from "react";
import { Marked, type Tokens } from "marked";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Detail } from "./bindings/Detail";
import type { Input } from "./bindings/Input";
import { keyInput } from "./keys";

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

export function DetailView({ detail }: { detail: Detail | null }) {
  return (
    <section className="detail">
      <DetailContent detail={detail} />
    </section>
  );
}

export function FullDetailView({
  detail,
  focusable,
  send,
}: {
  detail: Detail | null;
  focusable: RefObject<HTMLElement | null>;
  send: (input: Input) => void;
}) {
  useEffect(() => focusable.current?.focus(), [focusable]);
  const keys = (e: KeyboardEvent) => {
    const input = keyInput(e.nativeEvent, "list");
    const scrolls = input?.type === "key" && (input.value === "up" || input.value === "down");
    if (!input || scrolls) return;
    send(input);
    e.preventDefault();
  };
  return (
    <section
      ref={(section) => {
        if (section) focusable.current = section;
      }}
      className="detail wide"
      tabIndex={-1}
      onKeyDown={keys}
    >
      <DetailContent detail={detail} />
    </section>
  );
}

function DetailContent({ detail }: { detail: Detail | null }) {
  const html = useMemo(() => (detail ? (markdown.parse(detail.markdown, { async: false }) as string) : ""), [detail]);
  const onlyAnImage = detail !== null && ONLY_AN_IMAGE.test(detail.markdown);
  return (
    <>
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
    </>
  );
}
