import type { Theme } from "./bindings/Theme";

const BUTTON_SHADE = 0.82;
const LEAST_CONTRAST = 3;

function inkOver(color: string, shade: number): string {
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(color);
  if (!hex) return "#fff";
  const [r, g, b] = hex.slice(1).map((part) => {
    const c = (parseInt(part, 16) / 255) * shade;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return 1.05 / (luminance + 0.05) >= LEAST_CONTRAST ? "#fff" : "#16161a";
}

export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  for (const [name, value] of Object.entries(theme.colors)) {
    root.style.setProperty(`--sl-${name.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())}`, value);
  }
  root.style.setProperty("--sl-on-accent", inkOver(theme.colors.accent, 1));
  root.style.setProperty("--sl-on-accent-button", inkOver(theme.colors.accent, BUTTON_SHADE));
  root.style.setProperty("--sl-on-danger-button", inkOver(theme.colors.danger, BUTTON_SHADE));
  root.style.colorScheme = theme.appearance;
  root.dataset.backdrop = theme.backdrop;
}
