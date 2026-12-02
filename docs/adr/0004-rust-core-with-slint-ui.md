# Rust core with a Slint UI

The launcher's core is Rust and its UI is Slint (1.19). Speed matters most, and idle memory comes a close second. A webview UI keeps roughly 120–200 MB alive even while hidden (Raycast's own measurements). Slint is the most mature Rust toolkit (stable 1.x), has the best animation support (declarative transitions and springs), and its markup with live preview fits a frontend-minded developer. Its known weakness, building UI dynamically from data, does not apply here: under ADR-0001 every View is one of a fixed set of types (list, detail, form, grid), so each becomes one Slint component fed by models.

This decision depends on a prototype spike. Slint draws its own text rather than using Windows' native text renderer (DirectWrite), and some users report it looks soft, and Mica/Acrylic need a community workaround. A throwaway prototype must show crisp-enough text, hotkey-to-visible near 50 ms, acceptable idle RAM, and a backdrop that survives hide/show. If text or backdrop fails, switch to GPUI.

## Considered Options

- **Tauri (WebView2)**: easiest for a TypeScript developer, but a hidden WebView2 keeps its memory cost, and Microsoft advises against webviews for an app's initial UI.
- **C# with WinUI 3 + NativeAOT** (how Microsoft's Command Palette is built): strong Windows integration, but Windows-only and the developer prefers Rust.
- **GPUI (gpui-kit)**: best Windows text (DirectWrite) and built-in Mica, but pre-1.0 with fragmented crates, no hot reload, and imperative animation. It is the fallback if the spike fails.
- **Dioxus Native**: RSX plus real CSS would be the most familiar, but it was still beta as of December 2026.
