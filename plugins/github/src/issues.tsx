import { type Accessory, Action, ActionPanel, Detail, List, useState } from "@ilao/api";
import { type Issue, type Kind, TokenRefused, findOpen } from "./github.ts";
import { Nothing, symbol } from "./nothing.tsx";
import { useSaved } from "./saved.ts";
import { asMarkdown, matches, whenTitle, wordsOf } from "./text.ts";

const OPEN = "#1a7f37";
const DRAFT = "#6e7781";

interface Listed {
  kind: Kind;
  many: string;
  relations: { value: string; title: string }[];
}

const PULL_REQUESTS: Listed = {
  kind: "pr",
  many: "pull requests",
  relations: [
    { value: "author", title: "Opened by Me" },
    { value: "review-requested", title: "Waiting for My Review" },
    { value: "assignee", title: "Assigned to Me" },
  ],
};

const ISSUES: Listed = {
  kind: "issue",
  many: "issues",
  relations: [
    { value: "assignee", title: "Assigned to Me" },
    { value: "author", title: "Opened by Me" },
    { value: "mentions", title: "Mentioning Me" },
  ],
};

const nameOf = (issue: Issue) => `${issue.repository} #${issue.number}`;

function CopyLink({ issue }: { issue: Issue }) {
  return (
    <Action.CopyToClipboard
      title="Copy Link"
      icon={symbol("link")}
      content={issue.url}
      shortcut={{ ctrl: true, shift: true, alt: false, key: "C" }}
    />
  );
}

export function Reading({ issue }: { issue: Issue }) {
  return (
    <Detail
      title={nameOf(issue)}
      markdown={`# ${issue.title}\n\n${asMarkdown(issue.body) || "*No text*"}`}
      metadata={[
        { label: "Where", text: nameOf(issue) },
        { label: "Opened by", text: issue.author },
        ...(issue.labels.length > 0
          ? [{ label: "Labels", text: issue.labels.map(({ name }) => name).join(", ") }]
          : []),
        { label: "Comments", text: String(issue.comments) },
        { label: "Changed", text: whenTitle(issue.updated) },
      ]}
      actions={
        <ActionPanel>
          <Action.OpenInBrowser url={issue.url} />
          <CopyLink issue={issue} />
        </ActionPanel>
      }
    />
  );
}

function accessories(issue: Issue): Accessory[] {
  const labels = issue.labels.map(({ name, color }): Accessory => ({ type: "tag", text: name, color: `#${color}` }));
  return [
    ...(issue.draft ? [{ type: "tag", text: "Draft" } as const] : []),
    ...labels.slice(0, 2),
    { type: "text", text: whenTitle(issue.updated) },
  ];
}

function searched(issue: Issue): string {
  return [issue.title, nameOf(issue), ...issue.labels.map(({ name }) => name)].join(" ");
}

function Issues({ kind, many, relations }: Listed) {
  const [relation, setRelation] = useState<string>();
  const [search, setSearch] = useState("");
  const { data, problem, tryAgain } = useSaved(relation && `${kind}:${relation}`, () => findOpen(kind, relation!));
  const words = wordsOf(search);
  const refused = problem instanceof TokenRefused;
  const issues = refused ? [] : (data?.issues ?? []);
  const leftOut = data !== undefined && data.total > data.issues.length;
  return (
    <List
      onSearchTextChange={setSearch}
      searchBarPlaceholder={`Search ${many}…`}
      searchBarAccessory={
        <List.Dropdown storeValue onChange={setRelation}>
          {relations.map(({ value, title }) => (
            <List.Dropdown.Item key={value} value={value} title={title} />
          ))}
        </List.Dropdown>
      }
    >
      <Nothing
        problem={refused || !data ? problem : undefined}
        tryAgain={tryAgain}
        title={words.length > 0 ? `No ${many} found` : `No open ${many}`}
      />
      <List.Section title={leftOut ? `Latest ${data.issues.length} of ${data.total}` : undefined}>
        {issues
          .filter((issue) => matches(searched(issue), words))
          .map((issue) => (
            <List.Item
              key={issue.url}
              title={issue.title}
              subtitle={nameOf(issue)}
              icon={symbol(kind === "pr" ? "gitPullRequest" : "circleDot", issue.draft ? DRAFT : OPEN)}
              accessories={accessories(issue)}
              actions={
                <ActionPanel>
                  <Action.OpenInBrowser url={issue.url} />
                  <Action.Push title="Show Text" icon={symbol("text")} target={<Reading issue={issue} />} />
                  <CopyLink issue={issue} />
                </ActionPanel>
              }
            />
          ))}
      </List.Section>
    </List>
  );
}

export function MyPullRequests() {
  return <Issues {...PULL_REQUESTS} />;
}

export function MyIssues() {
  return <Issues {...ISSUES} />;
}
