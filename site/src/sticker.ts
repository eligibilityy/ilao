import { pointsOnPath, type Point } from "points-on-path";
import logo from "../../app/src-tauri/icons/ilao.svg?raw";
import { SYMBOLS } from "../../app/src/symbols";
import { ICONS } from "./icons";
import { escape, pictureOf, type Plugin, type Theme } from "./store";

export interface Cut {
  size: number;
  shape: string;
  edge: number;
  art: string;
}

const PETALS = / d="([^"]+)"/.exec(logo)![1];
const [PETAL, FACE, EYE] = ["path", "circle", "rect"].map(
  (tag) => new RegExp(`<${tag}[^>]*fill="(#[0-9A-Fa-f]+)"`).exec(logo)![1],
);
const PLAIN = "#636e7b";
const INK = "#1b1b1f";
const CARD = "M9 2H15A7 7 0 0 1 22 9V15A7 7 0 0 1 15 22H9A7 7 0 0 1 2 15V9A7 7 0 0 1 9 2Z";
const DISC = "M12 1A11 11 0 1 1 12 23A11 11 0 1 1 12 1Z";
const ICON_EDGE = 3.4;
const BRAND_EDGE = 2.6;
const PALE_EDGE = 5;
const ROUND = 0.95;

const path = (d: string, fill: string) => `<path d="${escape(d)}" fill="${escape(fill)}" fill-rule="evenodd"/>`;

function cut(shape: string, art: string, edge = ICON_EDGE, room = 3): Cut {
  return {
    size: 24 + 2 * room,
    shape: moved(shape, room),
    edge,
    art: `<g transform="translate(${room} ${room})">${art}</g>`,
  };
}

const moved = (shape: string, by: number) => `<g transform="translate(${by} ${by})">${shape}</g>`;
const outline = (...ds: string[]) => ds.map((d) => `<path d="${escape(d)}"/>`).join("");

function turn(o: Point, a: Point, b: Point): number {
  return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
}

function halfHull(points: Point[]): Point[] {
  const hull: Point[] = [];
  for (const p of points) {
    while (hull.length > 1 && turn(hull[hull.length - 2], hull[hull.length - 1], p) <= 0) hull.pop();
    hull.push(p);
  }
  return hull.slice(0, -1);
}

function nearlyRound(hull: Point[]): string | null {
  const [xs, ys] = [hull.map((p) => p[0]), hull.map((p) => p[1])];
  const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const r = Math.max(right - left, bottom - top) / 2;
  const area = Math.abs(hull.reduce((sum, p, i) => sum + turn([0, 0], p, hull[(i + 1) % hull.length]), 0)) / 2;
  if (area < ROUND * Math.PI * r * r) return null;
  const x = (left + right) / 2;
  return `M${x} ${top}a${r} ${r} 0 1 1 0 ${2 * r}a${r} ${r} 0 1 1 0 ${-2 * r}Z`;
}

function around(d: string): string {
  const points = pointsOnPath(d, 0.05)
    .flat()
    .sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const hull = [...halfHull(points), ...halfHull(points.toReversed())];
  return nearlyRound(hull) ?? `M${hull.map(([x, y]) => `${x.toFixed(2)} ${y.toFixed(2)}`).join("L")}Z`;
}

function isPale(color: string): boolean {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.85;
}

export function symbolSticker(svg: string, color = PLAIN): Cut {
  const ds = [...svg.matchAll(/<path[^>]*? d="([^"]+)"/g)].map((match) => match[1]);
  const outsides = ds.map((d) => d.slice(0, d.search(/z/i) + 1 || undefined));
  const tint = outsides.map((d) => `<path d="${d}" fill="${escape(color)}" fill-opacity="0.22"/>`).join("");
  return cut(outline(...outsides, ...ds), tint + ds.map((d) => path(d, color)).join(""));
}

export function pluginSticker(plugin: Plugin): Cut {
  const { icon } = plugin;
  const picture = pictureOf(plugin);
  if (picture) {
    const image = `<image href="${escape(picture)}" x="2" y="2" width="20" height="20" preserveAspectRatio="xMidYMid slice" style="clip-path: inset(0 round 5.5px)"/>`;
    return cut(outline(CARD), image);
  }
  switch (icon.type) {
    case "symbol":
      return symbolSticker(SYMBOLS[icon.symbol], icon.color);
    case "brand": {
      const hull = around(icon.path);
      const art = path(icon.path, icon.color);
      if (!isPale(icon.color)) return cut(outline(hull), art, BRAND_EDGE, 4);
      const back = `<path d="${hull}" fill="${INK}" stroke="${INK}" stroke-width="2.6" stroke-linejoin="round"/>`;
      return cut(outline(hull), back + art, PALE_EDGE, 4);
    }
    case "letter":
      return cut(
        outline(CARD),
        `${path(CARD, icon.color)}<text x="12" y="16.6" font-size="13" font-weight="700" text-anchor="middle" fill="${isPale(icon.color) ? INK : "#ffffff"}">${escape(icon.letter)}</text>`,
      );
    case "emoji":
      return cut(
        outline(DISC),
        `<text x="12" y="17" font-size="14" text-anchor="middle">${escape(icon.emoji)}</text>`,
        1,
      );
    case "color":
      return cut(outline(DISC), path(DISC, icon.color));
    default:
      return symbolSticker(ICONS.puzzle);
  }
}

function flower(petals: string, face: string, eyes: string, behind = face): Cut {
  const circle = (fill: string) => `<circle cx="100" cy="100" r="72.5" fill="${escape(fill)}"/>`;
  const eye = (x: number) => `<rect x="${x}" y="85" width="15" height="30" rx="7.5" fill="${escape(eyes)}"/>`;
  const art = path(PETALS, petals) + circle(behind) + circle(face) + eye(72.5) + eye(112.5);
  return { size: 240, shape: moved(outline(PETALS), 20), edge: 22, art: `<g transform="translate(20 20)">${art}</g>` };
}

export function themeSticker({ theme: { appearance, colors } }: Theme): Cut {
  return flower(colors.accent, colors.background, colors.text, appearance === "dark" ? "#202020" : "#f3f3f3");
}

export const ilaoSticker = flower(PETAL, FACE, EYE);
