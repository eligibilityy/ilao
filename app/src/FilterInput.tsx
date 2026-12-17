import { useState, type RefObject } from "react";
import type { Input } from "./bindings/Input";
import { keyInput } from "./keys";

export function FilterInput({
  className,
  placeholder,
  type,
  list,
  send,
}: {
  className: string;
  placeholder: string;
  type: "actionFilterChanged" | "dropdownFilterChanged";
  list: RefObject<HTMLElement | null>;
  send: (input: Input) => void;
}) {
  const [text, setText] = useState("");
  return (
    <input
      className={className}
      placeholder={placeholder}
      spellCheck={false}
      autoFocus
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        send({ type, value: e.target.value });
      }}
      onKeyDown={(e) => {
        const input = keyInput(e.nativeEvent, "list", list.current);
        if (!input) return;
        send(input);
        e.preventDefault();
      }}
    />
  );
}
