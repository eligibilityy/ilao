# @ilao/api

Write Plugins for [ilao](https://github.com/eligibilityy/ilao), a keyboard launcher for Windows, in TypeScript and JSX.

```tsx
import { Action, ActionPanel, List, definePlugin, open } from "@ilao/api";

function Links() {
  return (
    <List>
      <List.Item
        id="lucide"
        title="Lucide"
        actions={
          <ActionPanel>
            <Action title="Open" onAction={() => open("https://lucide.dev")} />
          </ActionPanel>
        }
      />
    </List>
  );
}

export default definePlugin({ commands: { links: Links } });
```

[Writing a Plugin](https://github.com/eligibilityy/ilao/blob/main/docs/plugin-dev.md) takes you from an empty folder to a working Plugin, and covers the rest of the API.

The package also has two commands, which need [Bun](https://bun.sh). `ilao-dev` bundles your Plugin into ilao each time you save, and `ilao-publish` sends it to ilao's Store.

A Plugin written for `apiVersion` 1 keeps working when ilao updates.

## License

[MIT](./LICENSE). ilao itself is under the GPL, but your Plugins can have any license.
