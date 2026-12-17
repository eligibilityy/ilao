import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import type { Dropdown } from "./bindings/Dropdown";
import type { DropdownList } from "./bindings/DropdownList";
import type { Input } from "./bindings/Input";
import { Keys } from "./ActionPanel";
import { FilterInput } from "./FilterInput";
import { mouseTarget } from "./mouse";
import { SectionHeading } from "./SectionHeading";
import checkSvg from "@coolicons/svg/fill/round/check.svg?raw";
import chevronSvg from "@coolicons/svg/fill/round/chevron-down.svg?raw";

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

const ROOM = 290;
const GAP = 4;
const NARROWEST = 220;

function placeBy(field: string, panel: HTMLElement): CSSProperties {
  const input = document.getElementById(`field-${field}`)?.getBoundingClientRect();
  const launcher = panel.offsetParent;
  if (!input || !(launcher instanceof HTMLElement)) return {};
  const around = launcher.getBoundingClientRect();
  const scale = around.width / launcher.offsetWidth;
  const top = (input.top - around.top) / scale;
  const bottom = (around.bottom - input.bottom) / scale;
  const opensUp = bottom < ROOM && top > bottom;
  const width = Math.max(input.width / scale, NARROWEST);
  const right = (input.right - around.left) / scale;
  return {
    boxSizing: "border-box",
    left: right - width - launcher.clientLeft,
    right: "auto",
    width,
    maxHeight: (opensUp ? top : bottom) - 2 * GAP,
    transformOrigin: opensUp ? "bottom" : "top",
    top: opensUp ? "auto" : launcher.offsetHeight - bottom - launcher.clientTop + GAP,
    bottom: opensUp ? launcher.offsetHeight - top - launcher.clientTop + GAP : "auto",
  };
}

export function DropdownPanel({
  list,
  field,
  closing,
  onClosed,
  send,
}: {
  list: DropdownList;
  field?: string;
  closing: boolean;
  onClosed: () => void;
  send: (input: Input) => void;
}) {
  const options = useRef<HTMLDivElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<CSSProperties>();

  useLayoutEffect(() => {
    if (field !== undefined && panel.current) setPlace(placeBy(field, panel.current));
  }, [field]);

  useLayoutEffect(() => {
    options.current?.querySelector(".selected")?.scrollIntoView({ block: "nearest" });
  }, [list.selected, list.options, place]);

  return (
    <div
      ref={panel}
      style={place}
      className={closing ? "dropdown-panel closing" : "dropdown-panel"}
      inert={closing}
      onClick={(e) => e.stopPropagation()}
      onAnimationEnd={() => closing && onClosed()}
    >
      <FilterInput
        className="dropdown-filter"
        placeholder="Search options..."
        type="dropdownFilterChanged"
        list={options}
        send={send}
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
