import { convertFileSrc } from "@tauri-apps/api/core";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { Icon } from "./bindings/Icon";
import type { Symbol } from "./bindings/Symbol";

/** The launcher's own pictures, as characters of Windows' icon font. */
const GLYPHS: Record<Symbol, string> = {
  window: "", // OpenInNewWindow
  shield: "", // Shield
  folder: "", // FolderOpen
  copy: "", // Copy
};

/** An icon from the Screen Model; an empty square of the same size if there is none. */
export function IconView({ icon }: { icon: Icon | null }) {
  if (!icon) return <span className="icon none" />;
  switch (icon.type) {
    case "app":
      // Served by the Shell's icon:// protocol.
      return <img className="icon" src={convertFileSrc(icon.id, "icon")} alt="" loading="lazy" />;
    case "symbol":
      return <span className="icon symbol">{GLYPHS[icon.symbol]}</span>;
  }
}
