import { List, definePlugin, settings } from "@ilao/api";

function backwards(text: string) {
  return [...text].reverse().join("");
}

function Peek() {
  const values = settings<Record<string, string>>();
  return (
    <List>
      {Object.entries(values).map(([id, value]) => (
        <List.Item id={id} title={`${id}: ${backwards(value)}`} />
      ))}
    </List>
  );
}

export default definePlugin({ commands: { peek: Peek } });
