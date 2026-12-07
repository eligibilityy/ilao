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
        <span className="icon tile brand" style={{ background: icon.color }}>
          <svg viewBox="0 0 24 24" fill="#fff">
            <path d={icon.path} />
          </svg>
        </span>
      );
    case "emoji":
      return <span className="icon emoji">{icon.emoji}</span>;
  }
}
