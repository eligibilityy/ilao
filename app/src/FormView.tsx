import { useEffect, useRef, useState } from "react";
import type { Field } from "./bindings/Field";
import type { Form } from "./bindings/Form";
import type { Input } from "./bindings/Input";
import { HotkeyRecorder, Keys } from "./HotkeyRecorder";
import { formKeyInput } from "./keys";
import chevronSvg from "@coolicons/svg/fill/round/chevron-down.svg?raw";

type Send = (input: Input) => void;

export function FormView({ form, active, send }: { form: Form; active: boolean; send: Send }) {
  const fields = useRef<(HTMLElement | null)[]>([]);

  useEffect(() => {
    if (active) fields.current[form.focused]?.focus();
  }, [form.focused, active]);

  const writing = form.fields.length === 1 && form.fields[0].kind.type === "textArea";
  return (
    <section className={writing ? "form writing" : "form"}>
      {form.fields.map((field, i) => (
        <div
          key={field.id}
          className={field.error ? "form-row invalid" : "form-row"}
          onMouseDown={() => send({ type: "clicked", value: { type: "field", index: i } })}
          onClick={(e) => field.kind.type === "dropdown" && e.stopPropagation()}
        >
          <label className="form-label" htmlFor={`field-${field.id}`}>
            {field.title}
          </label>
          <div className="form-control">
            <Control
              field={field}
              index={i}
              send={send}
              open={i === form.focused && form.choosing !== null}
              focusable={(e) => (fields.current[i] = e)}
            />
            {field.description && <span className="form-description">{field.description}</span>}
            {field.error && (
              <span className="form-error" role="alert">
                {field.error}
              </span>
            )}
          </div>
        </div>
      ))}
    </section>
  );
}

function useText(value: Field["value"]) {
  const [text, setText] = useState(String(value));
  const element = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (document.activeElement !== element.current) setText(String(value));
  }, [value]);
  return { text, setText, element };
}

function Control({
  field,
  index,
  open,
  send,
  focusable,
}: {
  field: Field;
  index: number;
  open: boolean;
  send: Send;
  focusable: (element: HTMLElement | null) => void;
}) {
  const change = (value: Field["value"]) => send({ type: "fieldChanged", value: { field: field.id, value } });
  const clicked: Input = { type: "clicked", value: { type: "field", index } };
  const keys = (e: React.KeyboardEvent) => {
    const input = formKeyInput(e.nativeEvent);
    if (!input) return;
    send(input);
    e.preventDefault();
  };
  const common = { id: `field-${field.id}`, onKeyDown: keys, spellCheck: false };
  const kind = field.kind;
  const { text, setText, element } = useText(field.value);
  const textRef = (e: HTMLElement | null) => {
    element.current = e;
    focusable(e);
  };
  const isTextArea = kind.type === "textArea";
  useEffect(() => {
    if (isTextArea) (element.current as HTMLTextAreaElement).setSelectionRange(text.length, text.length);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const typed = (value: string) => {
    setText(value);
    change(value);
  };

  switch (kind.type) {
    case "text":
    case "password":
    case "date":
      return (
        <input
          ref={textRef}
          {...common}
          className="form-input"
          type={kind.type}
          max={kind.type === "date" ? "9999-12-31" : undefined}
          placeholder={field.placeholder ?? undefined}
          value={text}
          onChange={(e) => typed(e.target.value)}
        />
      );
    case "textArea":
      return (
        <textarea
          ref={textRef}
          {...common}
          className="form-input form-textarea"
          placeholder={field.placeholder ?? undefined}
          value={text}
          onChange={(e) => typed(e.target.value)}
        />
      );
    case "dropdown":
      return (
        <button
          ref={focusable}
          {...common}
          className={open ? "form-input form-dropdown open" : "form-input form-dropdown"}
          type="button"
          aria-haspopup="listbox"
          aria-expanded={open}
          onKeyDown={(e) => {
            if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return keys(e);
            e.preventDefault();
            send(clicked);
          }}
          onClick={(e) => {
            if (e.detail === 0) send(clicked);
          }}
        >
          <span className="title">
            {kind.options.find((option) => option.value === field.value)?.title ?? String(field.value)}
          </span>
          <span className="glyph" aria-hidden="true" dangerouslySetInnerHTML={{ __html: chevronSvg }} />
        </button>
      );
    case "checkbox":
      return (
        <label className="form-checkbox">
          <input
            ref={focusable}
            {...common}
            type="checkbox"
            checked={field.value === true}
            onChange={(e) => change(e.target.checked)}
          />
          {kind.label}
        </label>
      );
    case "hotkey": {
      const chord = String(field.value);
      return (
        <HotkeyRecorder
          ref={focusable}
          id={common.id}
          className="form-input form-hotkey"
          value={chord}
          resting={chord ? <Keys chord={chord} /> : <span className="form-hotkey-empty">Press a key combination</span>}
          onRecord={change}
          onOtherKey={keys}
        />
      );
    }
    case "filePicker": {
      const paths = Array.isArray(field.value) ? field.value : [];
      return (
        <button
          ref={focusable}
          {...common}
          className="form-input form-files"
          type="button"
          onClick={(e) => {
            if (e.detail === 0) send(clicked);
          }}
        >
          {paths.length === 0 ? (kind.multiple ? "Choose Files…" : "Choose a File…") : paths.join(", ")}
        </button>
      );
    }
  }
}
