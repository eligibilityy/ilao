import { List, definePlugin, hud, settings } from "@ilao/api";

function account() {
  const { token, owner, host } = settings<{ token: string; owner: string; host: string }>();
  return `${owner}@${host} with ${token.length} characters`;
}

function Issues() {
  return (
    <List onSearchTextChange={() => {}}>
      <List.Item id="account" title={account()} />
    </List>
  );
}

export default definePlugin({
  rootSearch: async () => [],
  commands: {
    issues: Issues,
    sync: (query) => hud(`${account()}${query ? ` for ${query}` : ""}`),
    wipe: () => hud("Wiped"),
  },
});
