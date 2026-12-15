import { Action, ActionPanel, List, definePlugin, readClipboard, showToast } from "@ilao/api";

const links = [
  "https://example.test/",
  "HTTP://example.test/",
  "file:///C:/Windows/notepad.exe",
  "ms-settings:display",
  " https://example.test/",
  "https:example.test",
];

function Links() {
  return (
    <List>
      {links.map((link) => (
        <List.Item
          title={link}
          actions={
            <ActionPanel>
              <Action.OpenInBrowser url={link} />
              <Action.Open target={link} />
              <Action.Open target="C:\notes.txt" title="Open Notes" icon={{ type: "symbol", symbol: "file" }} />
              <Action
                title="Read Clipboard"
                onAction={() => {
                  const text = readClipboard();
                  showToast({ style: "done", title: text === undefined ? "Nothing" : `Read ${JSON.stringify(text)}` });
                }}
              />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}

export default definePlugin({ commands: { links: Links } });
