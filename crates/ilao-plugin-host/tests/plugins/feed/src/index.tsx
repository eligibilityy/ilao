import {
  Action,
  ActionPanel,
  Detail,
  List,
  copy,
  definePlugin,
  fetch,
  paste,
  push,
  useEffect,
  useState,
} from "@ilao/api";

const SITE = "https://example.test";

async function read(path: string): Promise<string> {
  const response = await fetch(`${SITE}/${path}`);
  return response.text();
}

function Feed() {
  const [news, setNews] = useState("loading");
  const [weather, setWeather] = useState("loading");
  const [count, setCount] = useState(0);
  useEffect(() => {
    read("news").then(setNews);
    read("weather").then(setWeather);
  }, []);
  return (
    <List>
      {news === "busy" && <List.Item id="breaking" title="Breaking" />}
      <List.Item
        id="news"
        title={`News: ${news}`}
        actions={
          <ActionPanel>
            <Action title="Count Up" onAction={() => setCount((c) => c + 1)} />
            <Action
              title="Save"
              onAction={async () => {
                const id = await read("save");
                copy(await read(id));
              }}
            />
            <Action title="Details" onAction={async () => push(<Detail markdown={await read("details")} />)} />
            <Action
              title="Show and Copy"
              onAction={async () => {
                const details = await read("details");
                push(<Detail markdown={details} />);
                copy(details);
              }}
            />
            <Action title="Paste" onAction={async () => paste(await read("details"))} />
            <Action
              title="Spin After"
              onAction={async () => {
                await read("details");
                for (;;) {}
              }}
            />
            <Action title="Wait Forever" onAction={() => new Promise<void>(() => {})} />
            <Action title="Copy Without Waiting" onAction={() => void read("details").then(copy)} />
          </ActionPanel>
        }
      />
      <List.Item id="weather" title={`Weather: ${weather}`} />
      <List.Item id="count" title={`Count: ${count}`} />
    </List>
  );
}

function Find() {
  const [text, setText] = useState("");
  const [found, setFound] = useState<string[]>([]);
  useEffect(() => {
    if (text) read(`find/${text}`).then((answer) => setFound(answer.split(",")));
  }, [text]);
  return (
    <List onSearchTextChange={setText}>
      <List.Item id="typed" title={`Typed: ${text}`} />
      {found.map((title) => (
        <List.Item key={title} title={title} />
      ))}
    </List>
  );
}

export default definePlugin({ commands: { feed: Feed, find: Find } });
