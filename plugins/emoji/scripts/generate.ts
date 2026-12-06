import data from "emojibase-data/en/compact.json" with { type: "json" };

const COMPONENT_GROUP = 2;

const emoji = data
  .filter((e) => e.group !== undefined && e.group !== COMPONENT_GROUP)
  .sort((a, b) => (a.order ?? 0) - (b.order ?? 0))
  .map((e) => [e.unicode, e.label, (e.tags ?? []).join(" ")]);

await Bun.write(new URL("../src/emoji.json", import.meta.url), JSON.stringify(emoji) + "\n");
console.log(`wrote ${emoji.length} emoji`);
