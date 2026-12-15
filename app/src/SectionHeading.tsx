import type { Section } from "./bindings/Section";

export function SectionHeading({ sections, at }: { sections: Section[]; at: number }) {
  const section = sections.find((s) => s.start === at);
  if (!section || (!section.title && at === 0)) return null;
  return section.title ? <h2 className="section">{section.title}</h2> : <div className="section" />;
}
