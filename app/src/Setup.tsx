import { useEffect, type ReactNode } from "react";
import type { SetupScreen } from "./bindings/SetupScreen";
import { HotkeyRecorder, Keys } from "./HotkeyRecorder";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";
import { send } from "./send";
import { ThemePreview } from "./ThemePreview";
import type { Key } from "./bindings/Key";
import logo from "../src-tauri/icons/ilao.svg";

const press = (value: Key) => () => send({ type: "key", value });

export function SetupPages({ setup, toast }: { setup: SetupScreen; toast: ReactNode }) {
  const { recording } = setup;
  useEffect(() => {
    if (recording) return;
    const down = (e: KeyboardEvent) => {
      const input = keyInput(e, "settings");
      if (!input || e.repeat) return;
      e.preventDefault();
      send(input);
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [recording]);

  return (
    <main className="launcher setup">
      <div key={setup.step} className="setup-page">
        {setup.step === "welcome" && <Welcome />}
        {setup.step === "hotkey" && <Hotkey setup={setup} />}
        {setup.step === "preferences" && <Preferences setup={setup} />}
      </div>
      <footer className="setup-footer">
        <button className="setup-link" tabIndex={-1} onClick={press("escape")}>
          {setup.at === 0 ? "Skip setup" : recording ? "Cancel" : "Back"} <kbd>Esc</kbd>
        </button>
        <Progress setup={setup} />
        <button className="setup-next" tabIndex={-1} disabled={recording} onClick={press("enter")}>
          {setup.at === 0 ? "Set up ilao" : "Next"} <kbd>↵</kbd>
        </button>
      </footer>
      {toast && <div className="toast-float">{toast}</div>}
    </main>
  );
}

function Welcome() {
  return (
    <>
      <img src={logo} width={104} height={104} alt="" />
      <h1>Welcome to ilao</h1>
      <p>
        A lightweight app launcher that includes a bunch of productivity tools to help you streamline your workflow.
      </p>
    </>
  );
}

function Hotkey({ setup }: { setup: SetupScreen }) {
  const { hotkey, wantedHotkey, presses, recording, error } = setup;
  const tried = presses > 0;
  const taken = hotkey === null;
  return (
    <>
      <h1>{tried ? "The hotkey works" : "Set your hotkey"}</h1>
      <p>
        {recording
          ? "Hold Ctrl, Alt or Win and press another key."
          : taken
            ? `Another app uses ${wantedHotkey}. Choose a different hotkey for ilao.`
            : tried
              ? "It shows and hides ilao from any app."
              : "Press it now to try it."}
      </p>
      {recording ? (
        <HotkeyRecorder
          ref={(e) => e?.focus()}
          className="setup-recorder"
          value={hotkey ?? ""}
          resting="Press the new hotkey…"
          onRecord={(value) => send({ type: "fieldChanged", value: { field: "hotkey", value } })}
          onOtherKey={(e) => {
            e.preventDefault();
            if (e.key === "Escape") press("escape")();
          }}
        />
      ) : (
        <div key={presses} className={["setup-hotkey", tried && "tried", taken && "taken"].filter(Boolean).join(" ")}>
          <Keys chord={hotkey ?? wantedHotkey} />
        </div>
      )}
      {error && (
        <p className="setup-error" role="alert">
          {error}
        </p>
      )}
      {!recording && (
        <button className="setup-link" tabIndex={-1} onClick={press("tab")}>
          Change the hotkey <kbd>Tab</kbd>
        </button>
      )}
    </>
  );
}

function Preferences({ setup }: { setup: SetupScreen }) {
  const on = setup.startAtLogin;
  return (
    <>
      <h1>Theme and startup</h1>
      <div className="setup-themes">
        {setup.themes.map((theme, i) => (
          <div
            key={theme.title}
            className={theme.chosen ? "theme-card selected kept" : "theme-card"}
            {...mouseTarget({ type: "result", index: i }, send)}
          >
            <ThemePreview preview={theme.preview} />
            <span className="title">{theme.title}</span>
          </div>
        ))}
      </div>
      <div className="setup-login" onClick={press("space")}>
        <div>
          <span>Start ilao when you sign in to Windows</span>
          <small>{on === null ? "Only in installed builds" : "The hotkey works only while ilao is running."}</small>
        </div>
        {on !== null && <kbd>Space</kbd>}
        <span
          className={["switch", on && "on", on === null && "disabled"].filter(Boolean).join(" ")}
          role="switch"
          aria-checked={on ?? false}
        />
      </div>
    </>
  );
}

function Progress({ setup }: { setup: SetupScreen }) {
  return (
    <span className="setup-progress" role="img" aria-label={`Step ${setup.at + 1} of ${setup.steps}`}>
      {Array.from({ length: setup.steps }, (_, i) => (
        <i key={i} className={i === setup.at ? "now" : i < setup.at ? "past" : undefined} />
      ))}
    </span>
  );
}

export function Practice({ setup }: { setup: SetupScreen }) {
  const { step, result } = setup;
  return (
    <>
      <div key={step} className="practice" role="status">
        <span>
          {step === "find" && (
            <>
              Type the name of an app, such as <b>calc</b>.
            </>
          )}
          {step === "open" && (
            <>
              Press <kbd>↵</kbd> to open {result}.
            </>
          )}
          {step === "actions" && (
            <>
              Nothing opens during setup. Press <Keys chord="Ctrl+K" /> to see other actions for {result}.
            </>
          )}
          {step === "done" && (
            <>
              Press <kbd>↵</kbd> to finish setup.
            </>
          )}
        </span>
        <Progress setup={setup} />
      </div>
      {step !== "done" && (
        <button
          className="setup-link practice-skip"
          tabIndex={-1}
          onMouseDown={(e) => e.preventDefault()}
          onClick={press("escape")}
        >
          Skip <kbd>Esc</kbd>
        </button>
      )}
    </>
  );
}
