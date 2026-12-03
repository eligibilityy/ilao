import type { Theme } from "./bindings/Theme";

export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  for (const [name, value] of Object.entries(theme.colors)) {
    root.style.setProperty(`--sl-${name.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())}`, value);
  }
  root.style.colorScheme = theme.appearance;
  root.dataset.backdrop = theme.backdrop;
}
