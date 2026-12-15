import {
  Action,
  ActionPanel,
  Detail,
  Form,
  Grid,
  List,
  copy,
  definePlugin,
  fetch,
  open,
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

function Closing() {
  const [loading, setLoading] = useState(true);
  useEffect(() => {
    (async () => {
      try {
        await read("closing");
      } finally {
        setLoading(false);
      }
    })();
  }, []);
  return <Detail markdown={loading ? "Closing" : "Closed"} />;
}

function Looping() {
  useEffect(() => {
    read("news").then(() => {
      for (;;) {}
    });
  }, []);
  return (
    <List>
      <List.Item title="About to loop" />
    </List>
  );
}

function Feed() {
  const [news, setNews] = useState("loading");
  const [weather, setWeather] = useState("loading");
  const [count, setCount] = useState(0);
  const [hidden, setHidden] = useState(false);
  const [late, setLate] = useState("");
  const [token] = useState(() => read("token"));
  useEffect(() => {
    read("news").then(setNews);
    read("weather").then(setWeather);
    read("hidden").then(
      () => setHidden(true),
      () => {},
    );
  }, []);
  useEffect(() => {
    if (!hidden) return;
    (async () => {
      await null;
      setLate("late");
    })();
  }, [hidden]);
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
            <Action title="Open Link" onAction={async () => open(await read("details"))} />
            <Action title="Copy Token" onAction={async () => copy(await token)} />
            <Action title="Open Closing" onAction={() => push(<Closing />)} />
            <Action
              title="Push Then Wait"
              onAction={async () => {
                push(<Detail markdown="First pushed" />);
                await read("save");
              }}
            />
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
            <Action
              title="Read Both"
              onAction={async () => void (await Promise.all([read("save"), read("details")]))}
            />
            <Action title="Wait Forever" onAction={() => new Promise<void>(() => {})} />
            <Action title="Copy Without Waiting" onAction={() => void read("details").then(copy)} />
          </ActionPanel>
        }
      />
      <List.Item id="weather" title={`Weather: ${weather}`} />
      <List.Item id="count" title={`Count: ${count}${late}`} />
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

function Loads() {
  const [text, setText] = useState("");
  const [kind, loading] = text.split(" ");
  const isLoading = loading === "true";
  useEffect(() => {
    if (loading === "false") read("news");
  }, [loading]);
  switch (kind) {
    case "list":
      return <List isLoading={isLoading} />;
    case "grid":
      return <Grid isLoading={isLoading} />;
    case "detail":
      return <Detail isLoading={isLoading} markdown="" />;
    case "form":
      return <Form isLoading={isLoading} />;
    default:
      return <List onSearchTextChange={setText} />;
  }
}

function Search() {
  const [text, setText] = useState("");
  const [found, setFound] = useState<string[]>([]);
  useEffect(() => {
    if (text) read(`find/${text}`).then((answer) => setFound(answer.split(",").filter(Boolean)));
  }, [text]);
  return (
    <List onSearchTextChange={setText}>
      {found.map((title) => (
        <List.Item key={title} title={title} />
      ))}
    </List>
  );
}

export default definePlugin({
  commands: {
    feed: Feed,
    find: Find,
    loads: Loads,
    looping: Looping,
    search: Search,
    refresh: async () => {
      await read("save");
    },
  },
});
