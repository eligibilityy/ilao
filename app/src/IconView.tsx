import { convertFileSrc } from "@tauri-apps/api/core";
import type { Icon } from "./bindings/Icon";
import type { Symbol } from "./bindings/Symbol";

const GLYPHS: Record<Symbol, string> = {
  window: "",
  shield: "",
  folder: "",
  copy: "",
  globe: "",
  text: "",
  settings: "",
};

export function IconView({ icon }: { icon: Icon | null }) {
  if (!icon) return <span className="icon none" />;
  switch (icon.type) {
    case "app":
      return <img className="icon" src={convertFileSrc(icon.id, "icon")} alt="" loading="lazy" />;
    case "file":
      return <img className="icon" src={convertFileSrc(`file:${icon.path}`, "icon")} alt="" loading="lazy" />;
    case "image":
      return <img className="icon image" src={convertFileSrc(`thumb:${icon.path}`, "icon")} alt="" loading="lazy" />;
    case "symbol":
      return <span className="icon symbol">{GLYPHS[icon.symbol]}</span>;
    case "emoji":
      return <span className="icon emoji">{icon.emoji}</span>;
  }
}
