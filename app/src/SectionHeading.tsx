import type { ListView } from "./bindings/ListView";

export function SectionHeading({ list, at }: { list: ListView; at: number }) {
  const section = list.sections.find((s) => s.start === at);
  if (!section || (!section.title && at === 0)) return null;
  return section.title ? <h2 className="section">{section.title}</h2> : <div className="section" />;
}
