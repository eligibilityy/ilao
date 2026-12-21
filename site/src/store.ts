import { Marked, type Tokens } from "marked";
import type { Colors } from "../../app/src/bindings/Colors";
import type { Icon } from "../../app/src/bindings/Icon";
import { STORE_REPO_URL } from "./site";

const STORE = "https://getilao.github.io/store/";
const PATIENCE = 8000;

interface Entry {
  id: string;
  name: string;
  description: string;
  author: string;
  license: string;
  updated: string;
  needs: string;
  readme: string | null;
}

export interface Plugin extends Entry {
  icon: Icon;
  commands: string[];
  permissions: string[];
  files: { path: string; url: string }[];
}

export interface Theme extends Entry {
  theme: { appearance: "light" | "dark"; colors: Colors };
}

export interface Catalogue {
  plugins: Plugin[];
  themes: Theme[];
}

const PERMISSIONS: Record<string, string> = {
  network: "Use the internet",
  "clipboard-read": "Read your clipboard",
  "clipboard-write": "Copy to your clipboard",
  paste: "Paste into other apps",
  open: "Open files and links",
  "run-process": "Run programs on your PC",
  system: "Control your PC's power and sound, and empty the Recycle Bin",
  "selected-text": "Read text you select in other apps",
};

export async function loadCatalogue(): Promise<Catalogue | null> {
  try {
    const answer = await fetch(`${STORE}catalogue.json`, { signal: AbortSignal.timeout(PATIENCE) });
    if (!answer.ok) throw new Error(`The Store answered ${answer.status}`);
    const { catalogue } = (await answer.json()) as { catalogue: string };
    return JSON.parse(catalogue) as Catalogue;
  } catch (error) {
    console.error("Couldn't load the Store:", error);
    return null;
  }
}

export function permissionTitle(permission: string): string {
  return PERMISSIONS[permission] ?? permission;
}

export function pictureOf({ icon, files }: Plugin): string | null {
  if (icon.type !== "image") return null;
  const file = files.find((f) => f.path === icon.path);
  return file ? new URL(file.url, STORE).href : null;
}

export function day(at: string): string {
  return new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" }).format(
    new Date(at),
  );
}

export function sourceOf(folder: string, id: string): string {
  return `${STORE_REPO_URL}/tree/main/${folder}/${id}`;
}

export function reportOf(folder: string, { id, name }: Entry): string {
  return `${STORE_REPO_URL}/issues/new?title=${encodeURIComponent(`${name} (${folder}/${id}): `)}`;
}

export function escape(text: string): string {
  return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function webAddress(href: string): string | null {
  const url = URL.canParse(href) ? new URL(href) : null;
  return url && ["http:", "https:"].includes(url.protocol) ? url.href : null;
}

const markdown = new Marked({
  gfm: true,
  renderer: {
    html: ({ text }: Tokens.HTML | Tokens.Tag) => escape(text),
    link({ href, tokens }: Tokens.Link) {
      const text = this.parser.parseInline(tokens);
      const address = webAddress(href);
      return address ? `<a href="${escape(address)}" rel="nofollow noopener noreferrer">${text}</a>` : text;
    },
    image: ({ text }: Tokens.Image) => escape(text),
  },
});

export function readmeHtml(readme: string): string {
  return markdown.parse(readme, { async: false });
}
