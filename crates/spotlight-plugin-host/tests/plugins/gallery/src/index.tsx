import { Action, ActionPanel, Detail, Grid, List, copy, definePlugin } from "@spotlight/api";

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

export default definePlugin({ commands: { letters: Letters, readme: ReadMe, tiles: Tiles } });
