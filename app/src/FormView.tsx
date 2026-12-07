import { useEffect, useRef, useState } from "react";
import type { Field } from "./bindings/Field";
import type { Form } from "./bindings/Form";
import type { Input } from "./bindings/Input";
import { formKeyInput, hotkeyChord } from "./keys";

type Send = (input: Input) => void;

export function FormView({ form, active, send }: { form: Form; active: boolean; send: Send }) {
  const fields = useRef<(HTMLElement | null)[]>([]);

  useEffect(() => {
    if (active) fields.current[form.focused]?.focus();
  }, [form.focused, active]);

  return (
    <section className="form">
      {form.fields.map((field, i) => (
        <div
          key={field.id}
          className={field.error ? "form-row invalid" : "form-row"}
          onMouseDown={() => send({ type: "clicked", value: { type: "field", index: i } })}
        >
          <label className="form-label" htmlFor={`field-${field.id}`}>
            {field.title}
          </label>
          <div className="form-control">
            <Control field={field} index={i} send={send} focusable={(e) => (fields.current[i] = e)} />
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
  send,
  focusable,
}: {
  field: Field;
  index: number;
  send: Send;
  focusable: (element: HTMLElement | null) => void;
}) {
  const change = (value: Field["value"]) => send({ type: "fieldChanged", value: { field: field.id, value } });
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
  const typed = (value: string) => {
    setText(value);
    change(value);
  };

  switch (kind.type) {
    case "text":
    case "date":
      return (
        <input
          ref={textRef}
          {...common}
          className="form-input"
          type={kind.type}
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
        <select
          ref={focusable}
          {...common}
          className="form-input"
          value={String(field.value)}
          onChange={(e) => change(e.target.value)}
        >
          {kind.options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.title}
            </option>
          ))}
        </select>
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
      const record = (e: React.KeyboardEvent) => {
        const recorded = hotkeyChord(e.nativeEvent);
        if (recorded === undefined) return keys(e);
        e.preventDefault();
        if (recorded !== null) change(recorded);
      };
      return (
        <div ref={focusable} id={common.id} className="form-input form-hotkey" tabIndex={0} onKeyDown={record}>
          {chord ? (
            <span className="keys">
              {chord.split("+").map((key) => (
                <kbd key={key}>{key}</kbd>
              ))}
            </span>
          ) : (
            <span className="form-hotkey-empty">Press a key combination</span>
          )}
        </div>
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
            if (e.detail === 0) send({ type: "clicked", value: { type: "field", index } });
          }}
        >
          {paths.length === 0 ? (kind.multiple ? "Choose Files…" : "Choose a File…") : paths.join(", ")}
        </button>
      );
    }
  }
}
