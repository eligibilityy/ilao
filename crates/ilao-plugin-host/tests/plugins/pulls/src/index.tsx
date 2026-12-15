import { Action, ActionPanel, Grid, List, copy, definePlugin, fetch, push, useEffect, useState } from "@ilao/api";
import type { FilterDropdownProps } from "@ilao/api";

const PULLS = [
  { title: "Add tabs", state: "open" },
  { title: "Fix crash", state: "closed" },
  { title: "Add sounds", state: "closed" },
];

function PullActions({ title }: { title: string }) {
  return (
    <ActionPanel>
      <Action.CopyToClipboard content={title} />
      <Action title="Copy Loudly" onAction={() => copy(title.toUpperCase())} />
      <Action
        title="Copy Quietly"
        shortcut={{ ctrl: true, shift: false, alt: false, key: "P" }}
        onAction={() => copy(title.toLowerCase())}
      />
      <Action title="Open Plain" onAction={() => push(<Plain />)} />
    </ActionPanel>
  );
}

function Pulls() {
  const [state, setState] = useState("open");
  return (
    <List
      searchBarAccessory={
        <List.Dropdown value={state} onChange={setState}>
          <List.Dropdown.Item value="all" title="All Pulls" />
          <List.Dropdown.Section title="State">
            <List.Dropdown.Item value="open" title="Open" />
            <List.Dropdown.Item value="closed" title="Closed" />
          </List.Dropdown.Section>
        </List.Dropdown>
      }
    >
      {PULLS.filter((pull) => state === "all" || pull.state === state).map((pull) => (
        <List.Item key={pull.title} title={pull.title} actions={<PullActions title={pull.title} />} />
      ))}
    </List>
  );
}

function Plain() {
  return (
    <List>
      <List.Item title="Plain" actions={<PullActions title="Plain" />} />
    </List>
  );
}

function Repos() {
  const [repo, setRepo] = useState("nothing");
  const [loaded, setLoaded] = useState(false);
  return (
    <Grid
      searchBarAccessory={
        <Grid.Dropdown storeValue defaultValue="mine" onChange={setRepo}>
          {loaded && <Grid.Dropdown.Item value="ilao" title="ilao" />}
          <Grid.Dropdown.Item value="all" title="All Repos" />
          <Grid.Dropdown.Item value="mine" title="My Repos" />
        </Grid.Dropdown>
      }
    >
      <Grid.Item
        title={`Showing ${repo}`}
        content={{ type: "emoji", emoji: "📦" }}
        actions={
          <ActionPanel>
            <Action title="Load" onAction={() => setLoaded((was) => !was)} />
          </ActionPanel>
        }
      />
    </Grid>
  );
}

function States({ title, ...props }: { title: string } & FilterDropdownProps) {
  return (
    <List
      searchBarAccessory={
        <List.Dropdown {...props}>
          <List.Dropdown.Item value="open" title="Open" />
          <List.Dropdown.Item value="closed" title="Closed" />
        </List.Dropdown>
      }
    >
      <List.Item title={title} />
    </List>
  );
}

function Stored() {
  const [state, setState] = useState("open");
  return <States title={`State ${state}`} storeValue value={state} onChange={setState} />;
}

function Broken() {
  const fail = () => {
    throw new Error("no such state");
  };
  return <States title="Still here" storeValue value="open" onChange={fail} />;
}

function Fetched() {
  const [state, setState] = useState("closed");
  const [titles, setTitles] = useState<string[]>([]);
  useEffect(() => {
    fetch(`https://example.test/${state}`)
      .then((answer) => answer.text())
      .then((text) => setTitles(text.split(",")));
  }, [state]);
  return (
    <List
      searchBarAccessory={
        <List.Dropdown value={state} onChange={setState}>
          <List.Dropdown.Item value="all" title="All" />
          <List.Dropdown.Item value="closed" title="Closed" />
        </List.Dropdown>
      }
    >
      {titles.map((title) => (
        <List.Item key={title} title={title} />
      ))}
    </List>
  );
}

export default definePlugin({
  commands: {
    pulls: Pulls,
    plain: Plain,
    repos: Repos,
    forks: Repos,
    stored: Stored,
    refusing: () => <States title="Refusing" value="open" />,
    broken: Broken,
    fetched: Fetched,
  },
});
