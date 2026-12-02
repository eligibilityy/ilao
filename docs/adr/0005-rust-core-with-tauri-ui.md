# Rust core with a Tauri (WebView2) UI

The launcher's core is Rust and its UI is a TypeScript web frontend hosted by Tauri 2 in WebView2. The developer's strongest skills are TypeScript and frontend design, and smooth animation and design freedom matter more than the last 100 MB of idle memory. Raycast itself idles at 350–450 MB, so roughly 100 MB or more is an accepted cost of being "lightweight" here. Asyar, an actively developed Raycast-style launcher (Rust + TypeScript + Svelte), is a working precedent for this stack.

The Rust core still owns all behavior, the Plugin Host and the Windows Adapters. The web UI only draws the core's screen model and sends back input events, so ADR-0001 (Plugins describe Views as data) and ADR-0003 (Plugins run in embedded QuickJS, not in the webview) are unchanged. Plugins never run inside the webview.

## Considered Options

- **Slint (the previous decision)**: a spike on 2 Dec 2026 (branch `prototype/slint-spike`) measured it.
  - **Show latency:** good, a median of 13–35 ms from hotkey to screen.
  - **Idle memory:** 83–143 MB private with GPU rendering. Only the software renderer was truly light (6.4 MB private), and its text was noticeably thin.
  - Dropped because the GPU path's memory advantage over a webview turned out small, while web tech gives far more design freedom in the developer's own language.
- **Iced**: Elm-style Rust and a good fit for data-driven Views, but it has had no release in 2026, animation support is basic, and Gauntlet, the launcher closest to this design, was built on it and is discontinued.
- **GPUI**: best native Windows text, but pre-1.0 with fragmented crates and Rust-only UI code.

## Consequences

- **The launcher window is never hidden; it is parked off-screen.** A spike (branch `prototype/tauri-spike`, ticket 01) found two things:
  - A real `hide()` makes WebView2 stop rendering, so every show has to wake it: p95 up to 72 ms, and 187 ms for the first show.
  - Parking the window off-screen gives about 10 ms from hotkey to screen (p95 under 15 ms) at the same RAM (about 180 MB private across the WebView2 process tree).

  Do not "fix" this back to `hide()`.
- **Because a parked window stays the foreground window, the Shell must hand focus back explicitly.** On hide, it activates the window that had focus before the hotkey (never itself). Failing that, it activates the next real app window in Z-order. Tauri also grabs focus at startup even with `visible: false`, so startup hands focus back the same way.
- **At startup the window warms up cloaked, at its real position.** A window that has never been composed on a monitor shows flat grey on its first frame, whatever the backdrop. So the Shell cloaks the window (Windows composes it without showing it), shows it where it will appear, waits until the page has painted, and then parks it and uncloaks it (ticket 02).
- Themes' design tokens map naturally onto CSS custom properties. The Theme file format (JSON tokens, as the spec defines it) stays the same.
