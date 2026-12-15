import { Action, ActionPanel, Form, type FormValues, List, showToast, useState } from "@ilao/api";
import { type Issue, type Repository, TokenRefused, createIssue } from "./github.ts";
import { Reading } from "./issues.tsx";
import { Nothing } from "./nothing.tsx";
import { useRepositories } from "./repositories.tsx";

function reasonOf(problem: unknown): string {
  if (problem instanceof TokenRefused) return `${problem.message}. Change it in Settings (Ctrl+,)`;
  return problem instanceof Error ? problem.message : String(problem);
}

function IssueForm({
  repositories,
  refused,
  onCreated,
}: {
  repositories: Repository[];
  refused?: TokenRefused;
  onCreated: (issue: Issue) => void;
}) {
  const [atFirst] = useState(repositories);
  const [error, setError] = useState<string>();
  const [creating, setCreating] = useState(false);
  const now = new Set(repositories.map(({ name }) => name));
  const offered = [...repositories, ...atFirst.filter(({ name }) => !now.has(name))];

  const create = async ({ repository, title, text }: FormValues) => {
    if (creating) return;
    const trimmed = String(title).trim();
    setError(trimmed ? undefined : "Enter a title");
    if (!trimmed) return;
    setCreating(true);
    const toast = showToast({ style: "working", title: "Creating issue…" });
    try {
      const issue = await createIssue(String(repository), trimmed, String(text));
      toast.style = "done";
      toast.title = "Issue created";
      toast.message = `${issue.repository} #${issue.number}`;
      onCreated(issue);
    } catch (problem) {
      toast.style = "problem";
      toast.title = "Couldn't create the issue";
      toast.message = reasonOf(problem);
    }
    setCreating(false);
  };

  return (
    <Form
      title="Create Issue"
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Create Issue" onSubmit={create} />
        </ActionPanel>
      }
    >
      <Form.Dropdown
        id="repository"
        title="Repository"
        defaultValue={atFirst[0].name}
        error={refused && reasonOf(refused)}
      >
        {offered.map(({ name }) => (
          <Form.Dropdown.Item key={name} value={name} title={name} />
        ))}
      </Form.Dropdown>
      <Form.TextField id="title" title="Title" error={error} />
      <Form.TextArea id="text" title="Text" placeholder="Markdown works here" />
    </Form>
  );
}

export function CreateIssue() {
  const { data = [], problem, tryAgain } = useRepositories();
  const [created, setCreated] = useState<Issue>();
  const repositories = data.filter(({ archived, hasIssues }) => hasIssues && !archived);
  if (created) return <Reading issue={created} />;
  if (repositories.length > 0) {
    const refused = problem instanceof TokenRefused ? problem : undefined;
    return <IssueForm repositories={repositories} refused={refused} onCreated={setCreated} />;
  }
  return (
    <List searchBarPlaceholder="Loading your repositories…">
      <Nothing problem={problem} tryAgain={tryAgain} title="None of your repositories take issues" />
    </List>
  );
}
