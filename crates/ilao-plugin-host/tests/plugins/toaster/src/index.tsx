import { Action, ActionPanel, List, copy, definePlugin, fetch, push, showToast, useEffect, useState } from "@ilao/api";

async function read(path: string): Promise<string> {
  const response = await fetch(`https://example.test/${path}`);
  return response.text();
}

async function create() {
  const toast = showToast({ style: "working", title: "Creating issue…" });
  try {
    toast.message = await read("create");
    toast.style = "done";
    toast.title = "Issue created";
  } catch {
    toast.style = "problem";
    toast.title = "Couldn't create the issue";
  }
}

async function carelessly(path: string) {
  const toast = showToast({ style: "working", title: `Reading ${path}…` });
  await read(path);
  toast.style = "done";
  toast.title = `Read ${path}`;
}

function Syncing() {
  useEffect(() => void carelessly("sync"), []);
  return <List />;
}

function Breaking() {
  const [text, setText] = useState("");
  useEffect(() => {
    showToast({ style: "working", title: "Breaking" });
    read("sync").then(setText);
  }, []);
  if (text) throw new Error("can't draw this");
  return <List />;
}

function Issues() {
  const [syncs, setSyncs] = useState(0);
  const [shared, setShared] = useState<ReturnType<typeof showToast>>();
  useEffect(() => {
    if (syncs === 0) return;
    read("sync").then(() => {
      shared!.style = "done";
      shared!.title = "Synced";
    });
  }, [syncs]);
  return (
    <List>
      <List.Item
        title="Issues"
        actions={
          <ActionPanel>
            <Action title="Create" onAction={create} />
            <Action title="Create Carelessly" onAction={() => carelessly("create")} />
            <Action title="Read Sync" onAction={() => carelessly("sync")} />
            <Action title="Forget" onAction={() => void showToast({ style: "working", title: "Forgotten" })} />
            <Action title="Show Problem" onAction={() => void showToast({ style: "problem", title: "Oh no" })} />
            <Action title="Open Syncing" onAction={() => push(<Syncing />)} />
            <Action title="Open Breaking" onAction={() => push(<Breaking />)} />
            <Action
              title="Read Both"
              onAction={async () => {
                showToast({ style: "working", title: "Reading both" });
                await Promise.all([read("create"), read("sync")]);
              }}
            />
            <Action
              title="Save then Sync"
              onAction={async () => {
                showToast({ style: "done", title: "Saved" });
                await carelessly("sync");
              }}
            />
            <Action
              title="Turn then Spin"
              onAction={async () => {
                const toast = showToast({ style: "working", title: "Turning" });
                await read("create");
                toast.style = "done";
                toast.title = "Turned";
                for (;;) {}
              }}
            />
            <Action
              title="Share"
              onAction={() => {
                setShared(showToast({ style: "working", title: "Sharing" }));
                setSyncs((n) => n + 1);
              }}
            />
            <Action
              title="Rename Later"
              onAction={async () => {
                const toast = showToast({ style: "done", title: "First name" });
                await read("create");
                toast.title = "Second name";
              }}
            />
            <Action
              title="Done and Copy"
              onAction={async () => {
                await create();
                copy("the link");
              }}
            />
            <Action
              title="Loop"
              onAction={async () => {
                showToast({ style: "working", title: "Looping" });
                await read("create");
                for (;;) {}
              }}
            />
          </ActionPanel>
        }
      />
    </List>
  );
}

export default definePlugin({
  commands: {
    issues: Issues,
    fail: () => carelessly("create"),
    ask: () => {},
    tell: () => void showToast({ style: "done", title: "Told", message: "you" }),
  },
});
