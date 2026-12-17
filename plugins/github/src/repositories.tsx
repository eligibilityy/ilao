import { type Accessory, Action, ActionPanel, List, useState } from "@ilao/api";
import { MOST_REPOSITORIES, type Repository, allRepositories } from "./github.ts";
import { EmptyView } from "./empty.tsx";
import { symbol } from "./icons.ts";
import { toShow, useSaved } from "./saved.ts";
import { matches, whenTitle, wordsOf } from "./text.ts";

export const useRepositories = () => useSaved("repositories", allRepositories);

function accessories(repository: Repository): Accessory[] {
  const tags = [repository.private && "Private", repository.archived && "Archived"].filter((tag) => tag !== false);
  return [
    ...tags.map((text): Accessory => ({ type: "tag", text })),
    ...(repository.pushed ? [{ type: "text", text: whenTitle(repository.pushed) } as const] : []),
  ];
}

export function MyRepositories() {
  const [search, setSearch] = useState("");
  const saved = useRepositories();
  const { data = [], problem } = toShow(saved);
  const words = wordsOf(search);
  return (
    <List onSearchTextChange={setSearch} searchBarPlaceholder="Search repositories…">
      <EmptyView
        problem={problem}
        tryAgain={saved.tryAgain}
        title={words.length > 0 ? "No repositories found" : "No repositories"}
      />
      <List.Section title={data.length >= MOST_REPOSITORIES ? `Latest ${data.length}` : undefined}>
        {data
          .filter(({ name, description }) => matches(`${name} ${description}`, words))
          .map((repository) => (
            <List.Item
              key={repository.name}
              title={repository.name}
              subtitle={repository.description}
              icon={symbol("bookMarked")}
              accessories={accessories(repository)}
              actions={
                <ActionPanel>
                  <ActionPanel.Section>
                    <Action.OpenInBrowser url={repository.url} />
                    {repository.hasIssues && (
                      <Action.OpenInBrowser
                        title="Open Issues"
                        icon={symbol("circleDot")}
                        url={`${repository.url}/issues`}
                        shortcut={{ ctrl: true, shift: false, alt: false, key: "I" }}
                      />
                    )}
                    <Action.OpenInBrowser
                      title="Open Pull Requests"
                      icon={symbol("gitPullRequest")}
                      url={`${repository.url}/pulls`}
                      shortcut={{ ctrl: true, shift: true, alt: false, key: "P" }}
                    />
                  </ActionPanel.Section>
                  <ActionPanel.Section>
                    <Action.CopyToClipboard
                      title="Copy Clone Address"
                      content={repository.cloneUrl}
                      shortcut={{ ctrl: true, shift: true, alt: false, key: "C" }}
                    />
                  </ActionPanel.Section>
                </ActionPanel>
              }
            />
          ))}
      </List.Section>
    </List>
  );
}
