import type { Colors } from "./bindings/Colors";

export function ThemePreview({ preview }: { preview: Colors[] }) {
  return (
    <span className="theme-preview" aria-hidden="true">
      {preview.map((colors, i) => (
        <Miniature key={i} colors={colors} />
      ))}
    </span>
  );
}

function Miniature({ colors }: { colors: Colors }) {
  const bar = (className: string, color: string) => <i className={className} style={{ background: color }} />;
  return (
    <span
      className="theme-miniature"
      style={{
        background: `linear-gradient(${colors.background}, ${colors.background}), ${colors.backdrop}`,
        borderColor: colors.border,
      }}
    >
      {bar("query", colors.textSecondary)}
      <span style={{ background: colors.selection }}>
        {bar("icon", colors.accent)}
        {bar("long", colors.text)}
      </span>
      <span>
        {bar("icon", colors.accent)}
        {bar("longer", colors.textSecondary)}
      </span>
      <span>
        {bar("icon", colors.accent)}
        {bar("short", colors.textSecondary)}
      </span>
    </span>
  );
}
