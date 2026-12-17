import { useState, type KeyboardEvent, type RefObject } from "react";
import type { ArgumentField } from "./bindings/ArgumentField";
import type { Arguments } from "./bindings/Arguments";
import type { Input } from "./bindings/Input";
import { mouseTarget } from "./mouse";
import chevronSvg from "@coolicons/svg/fill/round/chevron-down.svg?raw";

interface BoxProps {
  field: ArgumentField;
  index: number;
  focused: boolean;
  keyboard: RefObject<HTMLElement | null>;
  onKeyDown: (e: KeyboardEvent<HTMLElement>) => void;
  send: (input: Input) => void;
}

function TextBox({ field, index, focused, keyboard, onKeyDown, send }: BoxProps) {
  const [text, setText] = useState(field.value);
  return (
    <input
      ref={(box) => {
        if (box && focused) keyboard.current = box;
      }}
      id={`field-${field.id}`}
      className={field.missing ? "argument missing" : "argument"}
      aria-label={field.title}
      aria-required={field.required}
      aria-invalid={field.missing}
      placeholder={field.title}
      spellCheck={false}
      tabIndex={-1}
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        send({ type: "fieldChanged", value: { field: field.id, value: e.target.value } });
      }}
      onClick={(e) => {
        e.stopPropagation();
        send({ type: "clicked", value: { type: "argument", index } });
      }}
      onKeyDown={(e) => {
        if (e.key === "Backspace" && text === "") {
          if (!e.repeat) send({ type: "key", value: "backspace" });
          e.preventDefault();
          return;
        }
        onKeyDown(e);
      }}
    />
  );
}

function DropdownBox({ field, index, focused, keyboard, onKeyDown, send }: BoxProps) {
  return (
    <button
      ref={(box) => {
        if (box && focused) keyboard.current = box;
      }}
      id={`field-${field.id}`}
      className={field.missing ? "argument choice missing" : "argument choice"}
      aria-label={`${field.title}: ${field.chosen || "None"}`}
      aria-haspopup="listbox"
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.key === "Backspace") {
          if (!e.repeat) send({ type: "key", value: "backspace" });
          return;
        }
        onKeyDown(e);
      }}
      {...mouseTarget({ type: "argument", index }, send)}
    >
      <span className={field.chosen ? "title" : "title unset"}>{field.chosen || field.title}</span>
      <span className="glyph" aria-hidden="true" dangerouslySetInnerHTML={{ __html: chevronSvg }} />
    </button>
  );
}

export function ArgumentBoxes({
  fields,
  focused,
  ...box
}: Omit<BoxProps, "field" | "index" | "focused"> & Pick<Arguments, "fields" | "focused">) {
  return (
    <div
      className="arguments"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) e.preventDefault();
      }}
    >
      {fields.map((field, index) => {
        const Box = field.chosen === null ? TextBox : DropdownBox;
        return <Box key={field.id} field={field} index={index} focused={focused === index} {...box} />;
      })}
    </div>
  );
}
