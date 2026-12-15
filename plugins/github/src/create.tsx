import {
  Action,
  ActionPanel,
  Form,
  type FormValues,
  List,
  showToast,
  useState,
} from "@ilao/api";
import {
  type Issue,
  NoAnswer,
  type Repository,
  TokenRefused,
  createIssue,
} from "./github.ts";
import { EmptyView, OpenSettings } from "./empty.tsx";
import { IssueDetail, nameOf } from "./issues.tsx";
import { useRepositories } from "./repositories.tsx";

function reasonOf(problem: unknown): string {
  if (problem instanceof TokenRefused)
    return `${problem.message}. Change it in Settings (Ctrl+,)`;
  return problem instanceof Error ? problem.message : String(problem);
}

function IssueForm({
  atFirst,
  repositories,
  refused,
  onCreated,
}: {
  atFirst: Repository[];
  repositories: Repository[];
  refused?: TokenRefused;
  onCreated: (issue: Issue) => void;
}) {
  const [error, setError] = useState<string>();
  const [creating, setCreating] = useState(false);
  const now = new Set(repositories.map(({ name }) => name));
  const offered = [
    ...repositories,
    ...atFirst.filter(({ name }) => !now.has(name)),
  ];

  const create = async ({ repository, title, text }: FormValues) => {
    if (creating) return;
    const trimmed = String(title).trim();
    setError(trimmed ? undefined : "Enter a title");
    if (!trimmed) return;
    setCreating(true);
    const toast = showToast({ style: "working", title: "Creating issue…" });
    try {
      const issue = await createIssue(
        String(repository),
        trimmed,
        String(text),
      );
      toast.style = "done";
      toast.title = "Issue created";
      toast.message = nameOf(issue);
      onCreated(issue);
    } catch (problem) {
      toast.style = "problem";
      const unsure = problem instanceof NoAnswer;
      toast.title = unsure
        ? "GitHub didn't answer"
        : "Couldn't create the issue";
      toast.message = unsure
        ? `It may have been created, so look before trying again: ${problem.message}`
        : reasonOf(problem);
    }
    setCreating(false);
  };

  return (
    <Form
      title="Create Issue"
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Create Issue" onSubmit={create} />
          <OpenSettings />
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
  const repositories = data.filter(
    ({ archived, hasIssues }) => hasIssues && !archived,
  );
  const [atFirst, setAtFirst] = useState<Repository[]>();
  if (!atFirst && repositories.length > 0) setAtFirst(repositories);
  if (created) return <IssueDetail issue={created} />;
  if (atFirst) {
    const refused = problem instanceof TokenRefused ? problem : undefined;
    return (
      <IssueForm
        atFirst={atFirst}
        repositories={repositories}
        refused={refused}
        onCreated={setCreated}
      />
    );
  }
  return (
    <List searchBarPlaceholder="Loading your repositories…">
      <EmptyView
        problem={problem}
        tryAgain={tryAgain}
        title="None of your repositories take issues"
      />
    </List>
  );
}
