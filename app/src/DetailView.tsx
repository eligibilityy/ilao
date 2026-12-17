import { useEffect, useMemo, useState, type KeyboardEvent, type RefObject } from "react";
import { Marked, type Tokens } from "marked";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Detail } from "./bindings/Detail";
import type { Input } from "./bindings/Input";
import { IconView } from "./IconView";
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

function webAddress(href: string): string | null {
  const url = URL.parse(href);
  return url && ["http:", "https:"].includes(url.protocol) ? url.href : null;
}

const markdown = new Marked({
  gfm: true,
  renderer: {
    html: ({ text }: Tokens.HTML | Tokens.Tag) => escape(text),
    link({ href, tokens }: Tokens.Link) {
      const text = this.parser.parseInline(tokens);
      const address = webAddress(href);
      if (!address) return text;
      const escaped = escape(address);
      return `<span class="link" role="link" tabindex="-1" title="${escaped}" data-address="${escaped}">${text}</span>`;
    },
    image({ href, text }: Tokens.Image) {
      const local = LOCAL_PATH.exec(decoded(href));
      if (!local) return escape(text);
      return `<img src="${escape(convertFileSrc(`image:${local[1]}`, "icon"))}" alt="${escape(text)}">`;
    },
  },
});

const ONLY_AN_IMAGE = /^\s*!\[[^\]]*\]\((?:<[^>]*>|[^)\s]*)\)\s*$/;

type Send = (input: Input) => void;

function addressOf(element: EventTarget | null): string | undefined {
  return element instanceof Element ? element.closest<HTMLElement>("[data-address]")?.dataset.address : undefined;
}

export function DetailView({ detail, send }: { detail: Detail | null; send: Send }) {
  return (
    <section className="detail">
      <DetailContent detail={detail} send={send} />
    </section>
  );
}

export function FullDetailView({
  detail,
  focusable,
  onLink,
  send,
}: {
  detail: Detail | null;
  focusable: RefObject<HTMLElement | null>;
  onLink: (address: string | null) => void;
  send: Send;
}) {
  const [page, setPage] = useState<HTMLElement | null>(null);
  useEffect(() => page?.focus(), [page]);
  useEffect(() => {
    if (document.activeElement === document.body) page?.focus();
    onLink(addressOf(document.activeElement) ?? null);
    return () => onLink(null);
  }, [page, detail?.markdown, onLink]);
  const moveToLink = (by: 1 | -1) => {
    const links = [...(page?.querySelectorAll<HTMLElement>("[data-address]") ?? [])];
    const stops = [page, ...links];
    const at = stops.findIndex((stop) => stop === document.activeElement);
    stops[(Math.max(at, 0) + by + stops.length) % stops.length]?.focus();
  };
  const keys = (e: KeyboardEvent) => {
    const address = addressOf(e.target);
    if (e.key === "Tab" && !e.ctrlKey && !e.altKey) {
      moveToLink(e.shiftKey ? -1 : 1);
      return e.preventDefault();
    }
    if (address && e.key === "Enter" && !e.ctrlKey && !e.altKey) {
      send({ type: "linkClicked", value: address });
      return e.preventDefault();
    }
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
        setPage(section);
      }}
      className="detail wide"
      tabIndex={-1}
      onKeyDown={keys}
      onFocus={(e) => onLink(addressOf(e.target) ?? null)}
    >
      <DetailContent detail={detail} send={send} />
    </section>
  );
}

function DetailContent({ detail, send }: { detail: Detail | null; send: Send }) {
  const html = useMemo(() => (detail ? (markdown.parse(detail.markdown, { async: false }) as string) : ""), [detail]);
  const onlyAnImage = detail !== null && ONLY_AN_IMAGE.test(detail.markdown);
  return (
    <>
      <div
        className={onlyAnImage ? "markdown only-image" : "markdown"}
        onMouseDown={(e) => addressOf(e.target) && e.preventDefault()}
        onClick={(e) => {
          const address = addressOf(e.target);
          if (!address) return;
          e.stopPropagation();
          if (e.detail < 2) send({ type: "linkClicked", value: address });
        }}
        dangerouslySetInnerHTML={{ __html: html }}
      />
      {detail && detail.metadata && detail.metadata.length > 0 && (
        <dl className="metadata">
          {detail.metadata.map((entry, i) => (
            <div key={i} className="metadata-entry">
              <dt>{entry.label}</dt>
              <dd>
                {entry.icon && <IconView icon={entry.icon} onlyIfFound />}
                {entry.text}
              </dd>
            </div>
          ))}
        </dl>
      )}
    </>
  );
}
