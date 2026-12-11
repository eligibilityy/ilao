# Solid Themes draw their own window corners

The launcher's look follows Apple's concentric corners: the window is a 20px squircle, and everything inside it takes that radius minus the gap to the window's edge (rows and the Action Panel 12px, the panel's rows 8px, key caps as capsules). Windows 11 rounds every window at a fixed 8px, which is too tight for rows at 12px. So when the Theme's backdrop is Solid, the Shell tells Windows not to round the window or draw its border, turns off the window's shadow, and the page draws the 20px squircle (`corner-shape: squircle`) with the Theme's border, leaving the corners outside it transparent. The shipped Themes are Solid.

## Considered Options

- **Keep Windows' corners and round the inside to match (8px):** every corner inside the window would stay as tight as Windows' own, which is the look this replaces.
- **Draw our own corners with Acrylic and Mica too:** Windows paints those effects over the window's whole rectangle, so the blur shows outside the rounded shape as a second edge. Acrylic and Mica Themes keep Windows' rounding, border and shadow.
- **A library such as Lisse:** it clips with `clip-path`, which also cuts off focus rings, scrollbars and anything that overflows, and it measures every rounded element from JavaScript. `corner-shape` is in the WebView2 we run on (Chromium 139 and later).

## Consequences

- A Solid window has no shadow, so its edge is the Theme's `border` colour.
- The launcher stops 2 CSS pixels short of the page's right and bottom edges. Chromium rounds the page up to whole CSS pixels, so at most scalings it is a little larger than the window, and a border on the page's own edge would be cut off. Measured in WebView2 at 19 scalings from 100% to 500%, the overhang is always under 2 CSS pixels.
- The window's shadow changes only when the backdrop switches between Solid and the others, never on every look change.
- A Solid Theme's `background` is painted over its `backdrop` colour, so a see-through `background` still gives an opaque window.
- Rows and panels are rounded the same whatever the backdrop, so in an Acrylic or Mica Theme they sit inside Windows' tighter 8px corners.
