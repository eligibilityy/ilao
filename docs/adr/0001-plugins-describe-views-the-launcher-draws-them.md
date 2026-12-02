# Plugins describe Views; the launcher draws them

A Plugin never draws its own UI. Its Commands describe Views (list, detail, form, grid) as data, and the launcher renders them in the active Theme. This keeps every screen consistent with the Theme, keeps Plugins small, and leaves the launcher free to use a native UI stack. Microsoft's Command Palette ships the same model (list/detail/form/markdown/grid pages) without a webview.

## Considered Options

- **Results only** (Flow Launcher, PowerToys Run): too limited for clipboard history, snippets or forms.
- **Free-form UI** (Plugins render HTML): Themes could not reach Plugin screens, and it effectively requires a webview, which conflicts with being lightweight.
- **Running Raycast extensions** (as Vicinae does): would tie the core to Node and React. Raycast reports 350–450 MB for its web UI plus Node backend. We borrow Raycast's shape (Commands, list/detail/form Views, Actions), not its runtime.
