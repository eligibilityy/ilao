import { convertFileSrc } from "@tauri-apps/api/core";
import type { Icon } from "./bindings/Icon";
import { SYMBOLS } from "./symbols";

export function IconView({ icon, tile = false }: { icon: Icon | null; tile?: boolean }) {
  if (!icon) return <span className="icon none" />;
  switch (icon.type) {
    case "app":
      return <img className="icon" src={convertFileSrc(icon.id, "icon")} alt="" loading="lazy" />;
    case "file":
      return <img className="icon" src={convertFileSrc(`file:${icon.path}`, "icon")} alt="" loading="lazy" />;
    case "image":
      return <img className="icon image" src={convertFileSrc(`thumb:${icon.path}`, "icon")} alt="" loading="lazy" />;
    case "symbol":
      return (
        <span
          className={tile ? "icon symbol tile" : "icon symbol"}
          style={icon.color ? (tile ? { background: icon.color } : { color: icon.color }) : undefined}
          dangerouslySetInnerHTML={{ __html: SYMBOLS[icon.symbol] }}
        />
      );
    case "brand":
      return (
        <span
          className={tile ? "icon tile brand" : "icon brand"}
          style={tile ? { background: icon.color, color: inkOn(icon.color) } : { color: icon.color }}
        >
          <svg viewBox="0 0 24 24" fill="currentColor">
            <path d={icon.path} />
          </svg>
        </span>
      );
    case "letter":
      return (
        <span className="icon tile letter" style={{ background: icon.color, color: inkOn(icon.color) }}>
          {icon.letter}
        </span>
      );
    case "emoji":
      return <span className="icon emoji">{icon.emoji}</span>;
  }
}

function inkOn(color: string): string {
  const hex = color.length === 4 ? [...color.slice(1)].map((c) => c + c).join("") : color.slice(1);
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.6 ? "rgb(0 0 0 / 0.85)" : "#fff";
}
