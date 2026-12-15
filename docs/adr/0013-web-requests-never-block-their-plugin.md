# Web requests never block their Plugin

A Plugin's `fetch` held its whole engine until the answer came, so its View showed only once every request was done, and two requests ran one after the other. Requests will run outside the engine instead: `fetch` returns at once, the Plugin goes on working, and its View is drawn again as answers arrive. A Plugin can then show what it saved last time while it fetches, and show that it is loading. We change this before other people write Plugins, because it changes when a View is drawn and what can happen between two lines of a Plugin's code.

## Considered Options

- **Keep it blocking:** simpler, and the launcher itself never freezes either way (ADR-0006). But a Plugin built on a slow service would look broken, and loading states would mean nothing.
- **A second engine for each Plugin's requests:** costs memory for every Plugin, and the two would have to pass data between them.

## Consequences

- One run of a Plugin can answer more than once, so the Plugin Host sends a View again whenever it changes, not only when the run ends.
- An answer can arrive after its View has closed. It must not bring the View back or fail with an error.
