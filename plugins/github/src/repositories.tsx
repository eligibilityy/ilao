import { type Accessory, Action, ActionPanel, List, useState } from "@ilao/api";
import { type Repository, TokenRefused, allRepositories } from "./github.ts";
import { Nothing, symbol } from "./nothing.tsx";
import { useSaved } from "./saved.ts";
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
  const { data = [], problem, tryAgain } = useRepositories();
  const words = wordsOf(search);
  const refused = problem instanceof TokenRefused;
  const repositories = refused ? [] : data;
  return (
    <List onSearchTextChange={setSearch} searchBarPlaceholder="Search repositories…">
      <Nothing
        problem={refused || data.length === 0 ? problem : undefined}
        tryAgain={tryAgain}
        title={words.length > 0 ? "No repositories found" : "No repositories"}
      />
      {repositories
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
                <Action.CopyToClipboard
                  title="Copy Clone Address"
                  content={repository.cloneUrl}
                  shortcut={{ ctrl: true, shift: true, alt: false, key: "C" }}
                />
              </ActionPanel>
            }
          />
        ))}
    </List>
  );
}
