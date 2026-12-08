# Settings has a View only it can describe

Settings needs a sidebar of categories beside a page of controls that save as they change (`.scratch/settings-ux/spec.md`). ADR-0001's fixed set of Views (list, detail, form, grid) has neither. Rather than add a general "sidebar and page" View to the Plugin API, the Settings Plugin, which already lives in the Launcher Core (ADR-0007), describes its sidebar and pages in a field of the View that is never read from or written to JSON. TypeScript Plugins can't send it, it isn't in `@spotlight/api`, and the launcher draws it in the active Theme like any other View. The core keeps the focus (sidebar or page, row, control) and the Theme being tried, as it does for lists and Forms, and turns each change into an Action run on the Settings Plugin.

## Considered Options

- **A general sidebar-and-page View for every Plugin:** more API to design, document and keep stable, for one user today.
- **Settings drawn entirely by the page:** the core would no longer know what is focused, so Settings couldn't be tested without a browser, and keyboard handling would split between two places.

## Consequences

- Opening the layout to Plugins later means giving it a JSON form and documenting it in `docs/plugin-dev.md`.
