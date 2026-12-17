import { type Accessory, Action, ActionPanel, Detail, List, useState } from "@ilao/api";
import { type Issue, type Kind, type Relation, findOpen } from "./github.ts";
import { EmptyView } from "./empty.tsx";
import { symbol } from "./icons.ts";
import { toShow, useSaved } from "./saved.ts";
import { asMarkdown, escaped, matches, whenTitle, wordsOf } from "./text.ts";

const OPEN = "#1a7f37";
const DRAFT = "#6e7781";

interface ListOptions {
  kind: Kind;
  many: string;
  relations: { value: Relation; title: string }[];
}

const PULL_REQUESTS: ListOptions = {
  kind: "pr",
  many: "pull requests",
  relations: [
    { value: "author", title: "Opened by Me" },
    { value: "review-requested", title: "Waiting for My Review" },
    { value: "assignee", title: "Assigned to Me" },
  ],
};

const ISSUES: ListOptions = {
  kind: "issue",
  many: "issues",
  relations: [
    { value: "assignee", title: "Assigned to Me" },
    { value: "author", title: "Opened by Me" },
    { value: "mentions", title: "Mentioning Me" },
  ],
};

export const nameOf = (issue: Issue) => `${issue.repository} #${issue.number}`;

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

export function IssueDetail({ issue }: { issue: Issue }) {
  return (
    <Detail
      title={nameOf(issue)}
      markdown={`# ${escaped(issue.title)}\n\n${asMarkdown(issue.body) || "*No text*"}`}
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
          <ActionPanel.Section>
            <Action.OpenInBrowser url={issue.url} />
          </ActionPanel.Section>
          <ActionPanel.Section>
            <CopyLink issue={issue} />
          </ActionPanel.Section>
        </ActionPanel>
      }
    />
  );
}

function accessories(issue: Issue): Accessory[] {
  const labels = issue.labels.map(({ name, color }): Accessory => ({ type: "tag", text: name, color }));
  return [
    ...(issue.draft ? [{ type: "tag", text: "Draft" } as const] : []),
    ...labels.slice(0, 2),
    { type: "text", text: whenTitle(issue.updated) },
  ];
}

function searched(issue: Issue): string {
  return [issue.title, nameOf(issue), ...issue.labels.map(({ name }) => name)].join(" ");
}

function Issues({ kind, many, relations }: ListOptions) {
  const [relation, setRelation] = useState<Relation>();
  const [search, setSearch] = useState("");
  const saved = useSaved(relation && `${kind}:${relation}`, (token) => findOpen(token, kind, relation!));
  const { data, problem } = toShow(saved);
  const words = wordsOf(search);
  const leftOut = data !== undefined && data.total > data.issues.length;
  return (
    <List
      onSearchTextChange={setSearch}
      searchBarPlaceholder={`Search ${many}…`}
      searchBarAccessory={
        <List.Dropdown storeValue onChange={(value) => setRelation(value as Relation)}>
          {relations.map(({ value, title }) => (
            <List.Dropdown.Item key={value} value={value} title={title} />
          ))}
        </List.Dropdown>
      }
    >
      <EmptyView
        problem={problem}
        tryAgain={saved.tryAgain}
        title={words.length > 0 ? `No ${many} found` : `No open ${many}`}
      />
      <List.Section title={leftOut ? `Latest ${data.issues.length} of ${data.total}` : undefined}>
        {data?.issues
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
                  <ActionPanel.Section>
                    <Action.OpenInBrowser url={issue.url} />
                    <Action.Push title="Show Text" icon={symbol("text")} target={<IssueDetail issue={issue} />} />
                  </ActionPanel.Section>
                  <ActionPanel.Section>
                    <CopyLink issue={issue} />
                  </ActionPanel.Section>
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
