import type { ListView } from "./bindings/ListView";
import { IconView } from "./IconView";

export function EmptyList({ list, otherwise = "" }: { list: ListView; otherwise?: string }) {
  if (!list.empty) return <p className="empty">{list.noResults ? `No results for "${list.query}"` : otherwise}</p>;
  const { icon, title, description } = list.empty;
  return (
    <div className="empty empty-view" role="status">
      <IconView icon={icon} tile />
      <p className="empty-title">{title}</p>
      {description && <p>{description}</p>}
    </div>
  );
}

export function SectionHeading({ list, at }: { list: ListView; at: number }) {
  const section = list.sections.find((s) => s.start === at);
  if (!section || (!section.title && at === 0)) return null;
  return section.title ? <h2 className="section">{section.title}</h2> : <div className="section" />;
}
