import { useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Icon } from "./bindings/Icon";
import type { Symbol } from "./bindings/Symbol";
import { SYMBOLS } from "./symbols";

export function IconView({
  icon,
  tile = false,
  onlyIfFound = false,
}: {
  icon: Icon | null;
  tile?: boolean;
  onlyIfFound?: boolean;
}) {
  const orElse = (symbol: Symbol) => (onlyIfFound ? null : symbol);
  if (!icon) return <span className="icon none" />;
  switch (icon.type) {
    case "app":
      return <Picture key={icon.id} id={icon.id} fallback={orElse("window")} tile={tile} />;
    case "file":
      return <Picture key={icon.path} id={`file:${icon.path}`} fallback={orElse("file")} tile={tile} />;
    case "image":
      return (
        <Picture
          key={icon.path}
          className="icon image"
          id={`thumb:${icon.path}`}
          fallback={orElse("image")}
          tile={tile}
        />
      );
    case "symbol": {
      const tiled = tile && icon.tile !== false;
      const bare = tile ? "icon symbol bare" : "icon symbol";
      return (
        <span
          className={tiled ? "icon symbol tile" : bare}
          style={
            icon.color
              ? tiled
                ? { background: icon.color, color: inkOn(icon.color) }
                : { color: icon.color }
              : undefined
          }
          dangerouslySetInnerHTML={{ __html: SYMBOLS[icon.symbol] }}
        />
      );
    }
    case "brand":
      return (
        <span
          className={tile ? "icon tile" : "icon brand"}
          style={tile ? { background: icon.color, color: inkOn(icon.color) } : { color: icon.color }}
        >
          <svg className="full-frame" viewBox="0 0 24 24" fill="currentColor">
            <path d={icon.path} />
          </svg>
        </span>
      );
    case "color":
      return <span className="icon tile color" style={{ background: icon.color }} />;
    case "letter":
      return (
        <span className="icon tile letter" style={{ background: icon.color, color: inkOn(icon.color) }}>
          {icon.letter}
        </span>
      );
    case "theme":
      return (
        <span className="icon tile theme">
          {icon.themes.map(({ backdrop, background, accent }, i) => (
            <i
              key={i}
              style={{
                color: accent,
                background: `linear-gradient(${background}, ${background}), ${backdrop}`,
              }}
            />
          ))}
        </span>
      );
    case "emoji":
      return <span className="icon emoji">{icon.emoji}</span>;
  }
}

function Picture({
  id,
  fallback,
  tile,
  className = "icon",
}: {
  id: string;
  fallback: Symbol | null;
  tile: boolean;
  className?: string;
}) {
  const [missing, setMissing] = useState(false);
  if (missing) return fallback && <IconView icon={{ type: "symbol", symbol: fallback }} tile={tile} />;
  return (
    <img
      className={className}
      src={convertFileSrc(id, "icon")}
      alt=""
      loading="lazy"
      onError={() => setMissing(true)}
    />
  );
}

function inkOn(color: string): string {
  const hex = color.length === 4 ? [...color.slice(1)].map((c) => c + c).join("") : color.slice(1);
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.6 ? "rgb(0 0 0 / 0.85)" : "#fff";
}
