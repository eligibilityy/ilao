import { useLayoutEffect, useRef, useState } from "react";
import type { Dropdown } from "./bindings/Dropdown";
import type { DropdownList } from "./bindings/DropdownList";
import type { Input } from "./bindings/Input";
import { Keys } from "./ActionPanel";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";
import { SectionHeading } from "./SectionHeading";
import checkSvg from "lucide-static/icons/check.svg?raw";
import chevronSvg from "lucide-static/icons/chevron-down.svg?raw";

export function DropdownButton({ dropdown, send }: { dropdown: Dropdown; send: (input: Input) => void }) {
  const open = dropdown.list !== null;
  return (
    <button
      className={open ? "dropdown open" : "dropdown"}
      aria-haspopup="listbox"
      aria-expanded={open}
      tabIndex={-1}
      {...mouseTarget({ type: "dropdown" }, send)}
    >
      <span className="title">{dropdown.title}</span>
      <Keys shortcut={dropdown.shortcut} />
      <span className="glyph" aria-hidden="true" dangerouslySetInnerHTML={{ __html: chevronSvg }} />
    </button>
  );
}

export function DropdownPanel({
  list,
  closing,
  onClosed,
  send,
}: {
  list: DropdownList;
  closing: boolean;
  onClosed: () => void;
  send: (input: Input) => void;
}) {
  const [text, setText] = useState("");
  const options = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    options.current?.querySelector(".selected")?.scrollIntoView({ block: "nearest" });
  }, [list.selected, list.options]);

  return (
    <div
      className={closing ? "dropdown-panel closing" : "dropdown-panel"}
      inert={closing}
      onClick={(e) => e.stopPropagation()}
      onAnimationEnd={() => closing && onClosed()}
    >
      <input
        className="dropdown-filter"
        placeholder="Search options..."
        spellCheck={false}
        autoFocus
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          send({ type: "dropdownFilterChanged", value: e.target.value });
        }}
        onKeyDown={(e) => {
          const input = keyInput(e.nativeEvent, "list");
          if (!input) return;
          send(input);
          e.preventDefault();
        }}
      />
      <div ref={options} className="actions" role="listbox">
        {list.options.map((option, i) => (
          <div key={i} role="presentation">
            <SectionHeading sections={list.sections} at={i} />
            <div
              className={i === list.selected ? "action selected" : "action"}
              role="option"
              aria-selected={option.chosen}
              {...mouseTarget({ type: "dropdownOption", index: i }, send)}
            >
              <span className="title">{option.title}</span>
              {option.chosen && (
                <span className="glyph" aria-hidden="true" dangerouslySetInnerHTML={{ __html: checkSvg }} />
              )}
            </div>
          </div>
        ))}
        {list.options.length === 0 && <div className="action none">No matching options</div>}
      </div>
    </div>
  );
}
