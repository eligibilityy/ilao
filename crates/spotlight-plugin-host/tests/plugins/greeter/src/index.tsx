import { List, definePlugin, settings } from "@spotlight/api";

interface Settings {
  greeting: string;
  excited: boolean;
}

function Greet() {
  const { greeting, excited } = settings<Settings>();
  return (
    <List>
      <List.Item id="greeting" title={`${greeting}, world${excited ? "!" : ""}`} />
    </List>
  );
}

export default definePlugin({ commands: { greet: Greet } });
