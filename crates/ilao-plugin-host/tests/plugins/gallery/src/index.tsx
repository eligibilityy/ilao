import { Action, ActionPanel, Detail, Grid, List, copy, definePlugin, push, useState } from "@ilao/api";

function Letters() {
  return (
    <List isShowingDetail>
      {["Alpha", "Beta"].map((letter, i) => (
        <List.Item
          key={letter}
          title={letter}
          detail={<List.Item.Detail markdown={`# ${letter}`} metadata={[{ label: "Position", text: String(i + 1) }]} />}
        />
      ))}
    </List>
  );
}

function ReadMe() {
  return (
    <Detail
      markdown="# Read me"
      metadata={[{ label: "Size", text: "1 KB" }]}
      actions={
        <ActionPanel>
          <Action.CopyToClipboard content="read me" />
          <Action
            title="Forget"
            confirm={{ title: "Forget the read me?", confirmTitle: "Forget" }}
            onAction={() => copy("forgotten")}
          />
        </ActionPanel>
      }
    />
  );
}

function Tiles() {
  return (
    <Grid columns={3}>
      {[1, 2, 3, 4, 5, 6, 7].map((n) => (
        <Grid.Item key={n} title={`T${n}`} content={{ source: `C:\\Pictures\\${n}.png` }} />
      ))}
    </Grid>
  );
}

function NoIssues() {
  return (
    <List.EmptyView
      title="No issues"
      description="Nothing is waiting for you"
      icon={{ type: "emoji", emoji: "🎉" }}
      actions={
        <ActionPanel>
          <Action title="Create Issue" onAction={() => copy("created")} />
          <Action title="Open Letters" onAction={() => push(<Letters />)} />
        </ActionPanel>
      }
    />
  );
}

function Issues() {
  return (
    <List searchBarPlaceholder="Search issues…">
      <NoIssues />
      <List.Item title="All Issues" />
      <List.Section title="Open">
        <List.Item title="Crash on start" actions={<OpenLetters />} />
        <List.Item
          title="Slow start"
          actions={
            <ActionPanel>
              <Action title="Open" onAction={() => copy("open")} />
              <Action title="Edit" onAction={() => copy("edit")} />
              <ActionPanel.Section />
              <ActionPanel.Section title="Copy">
                <Action title="Copy Link" onAction={() => copy("link")} />
                <Action title="Copy Title" onAction={() => copy("title")} />
              </ActionPanel.Section>
              <ActionPanel.Section>
                <Action title="Delete" style="destructive" onAction={() => copy("deleted")} />
              </ActionPanel.Section>
            </ActionPanel>
          }
        />
      </List.Section>
      <List.Section title="Closed">
        <List.Item title="Start" />
        <List.Item title="Typo" />
      </List.Section>
    </List>
  );
}

function OpenLetters() {
  return (
    <ActionPanel>
      <Action title="Open Letters" onAction={() => push(<Letters />)} />
    </ActionPanel>
  );
}

function Shapes() {
  const shape = (title: string) => <Grid.Item key={title} title={title} content={{ type: "emoji", emoji: "🔷" }} />;
  return (
    <Grid columns={3} searchBarPlaceholder="Search shapes…">
      <Grid.EmptyView title="No shapes" />
      <Grid.Section title="Round">{["R1", "R2", "R3", "R4", "R5"].map(shape)}</Grid.Section>
      <Grid.Section title="Square">{["S1"].map(shape)}</Grid.Section>
      <Grid.Section title="Pointed">{["P1", "P2", "P3", "P4"].map(shape)}</Grid.Section>
    </Grid>
  );
}

function Loose() {
  const shape = (title: string) => <Grid.Item key={title} title={title} content={{ type: "emoji", emoji: "🔷" }} />;
  return (
    <Grid columns={3}>
      {["L1", "L2"].map(shape)}
      <Grid.Section title="">{["L3", "L4"].map(shape)}</Grid.Section>
      <Grid.Section title="Square">{["S1"].map(shape)}</Grid.Section>
    </Grid>
  );
}

function Found() {
  const [text, setText] = useState("");
  return (
    <List onSearchTextChange={setText} isLoading={text === "slow"}>
      <List.EmptyView title={text ? `Nothing called ${text}` : "Type to find things"} />
    </List>
  );
}

export default definePlugin({
  commands: {
    letters: Letters,
    readme: ReadMe,
    tiles: Tiles,
    issues: Issues,
    shapes: Shapes,
    loose: Loose,
    found: Found,
  },
});
