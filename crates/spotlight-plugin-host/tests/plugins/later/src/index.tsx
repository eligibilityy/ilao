import { Action, ActionPanel, List, definePlugin, paste, useEffect, useState } from "@spotlight/api";

function Show() {
  const [count, setCount] = useState(0);
  const [status, setStatus] = useState("Loading");
  useEffect(() => {
    Promise.resolve("Loaded").then(setStatus);
  }, []);
  return (
    <List>
      <List.Item
        id="count"
        title={`Count ${count}`}
        actions={
          <ActionPanel>
            <Action
              title="Add One Later"
              onAction={async () => {
                await null;
                setCount((c) => c + 1);
              }}
            />
            <Action
              title="Paste Later"
              onAction={async () => {
                await null;
                paste("pasted later");
              }}
            />
          </ActionPanel>
        }
      />
      <List.Item id="status" title={status} />
    </List>
  );
}

export default definePlugin({ commands: { show: Show } });
