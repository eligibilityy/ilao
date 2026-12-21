import { Fragment, type Ref } from "react";
import type { Input } from "./bindings/Input";
import type { ListView } from "./bindings/ListView";
import type { ShelvesScreen } from "./bindings/ShelvesScreen";
import { DetailView } from "./DetailView";
import { EmptyList } from "./EmptyList";
import { IconView } from "./IconView";
import { mouseTarget } from "./mouse";
import { AccessoryView } from "./ResultList";
import { SectionHeading } from "./SectionHeading";
import { ThemePreview } from "./ThemePreview";

export function StoreView({
  list,
  shelves,
  ref,
  send,
}: {
  list: ListView;
  shelves: ShelvesScreen;
  ref: Ref<HTMLDivElement>;
  send: (input: Input) => void;
}) {
  return (
    <div className="split store">
      <div ref={ref} className="grid shelves">
        {shelves.notice && (
          <p className="store-notice" role="status">
            {shelves.notice}
          </p>
        )}
        {list.results.map((r, i) => {
          const preview = shelves.previews[i];
          return (
            <Fragment key={r.id}>
              <SectionHeading sections={list.sections} at={i} />
              <div
                className={i === list.selected ? "cell card selected" : "cell card"}
                aria-label={r.title}
                {...mouseTarget({ type: "result", index: i }, send)}
              >
                {preview && <ThemePreview preview={[preview]} />}
                <div className="card-top">
                  {!preview && <IconView icon={r.icon} tile />}
                  <span className="card-title">{r.title}</span>
                  {r.accessories.map((a, at) => (
                    <AccessoryView key={at} accessory={a} />
                  ))}
                </div>
                {!preview && r.subtitle && <p className="card-about">{r.subtitle}</p>}
              </div>
            </Fragment>
          );
        })}
        {list.results.length === 0 && <EmptyList list={list} />}
      </div>
      {list.detail && <DetailView detail={list.detail} send={send} />}
    </div>
  );
}
