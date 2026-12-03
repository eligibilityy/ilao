import type { Theme } from "./bindings/Theme";

/**
 * Apply the active Theme to the page: each color becomes a CSS custom property named
 * after it (`textSecondary` is `--sl-text-secondary`), which theme.css draws with.
 */
export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  for (const [name, value] of Object.entries(theme.colors)) {
    root.style.setProperty(`--sl-${name.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())}`, value);
  }
  // Text boxes, scrollbars and the like follow the Theme, not Windows' mode.
  root.style.colorScheme = theme.appearance;
  // With a solid backdrop the page paints the window's color itself (theme.css).
  root.dataset.backdrop = theme.backdrop;
}
