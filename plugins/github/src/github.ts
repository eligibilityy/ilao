import { fetch, settings } from "@ilao/api";

export interface Label {
  name: string;
  color?: string;
}

export interface Issue {
  number: number;
  title: string;
  url: string;
  repository: string;
  author: string;
  body: string;
  labels: Label[];
  comments: number;
  draft: boolean;
  updated: number;
}

export interface Found {
  total: number;
  issues: Issue[];
}

export interface Repository {
  name: string;
  description: string;
  url: string;
  cloneUrl: string;
  private: boolean;
  archived: boolean;
  hasIssues: boolean;
  pushed: number;
}

export type Kind = "pr" | "issue";
export type Relation = "author" | "assignee" | "mentions" | "review-requested";

interface IssueAnswer {
  number: number;
  title: string;
  html_url: string;
  repository_url: string;
  user: { login: string } | null;
  body: string | null;
  labels: { name: string; color: string | null }[];
  comments: number;
  draft?: boolean;
  updated_at: string;
}

interface RepositoryAnswer {
  full_name: string;
  description: string | null;
  html_url: string;
  clone_url: string;
  private: boolean;
  archived: boolean;
  has_issues: boolean;
  pushed_at: string | null;
}

const API = "https://api.github.com";
const AT_MOST = 50;
const PAGE = 100;
const MOST_PAGES = 10;
export const MOST_REPOSITORIES = PAGE * MOST_PAGES;

export class TokenRefused extends Error {
  constructor() {
    super("GitHub doesn't accept your token");
  }
}

export class NoAnswer extends Error {}

export function currentToken(): string {
  return settings<{ token: string }>().token.trim();
}

async function reasonIn(response: { status: number; json<T>(): Promise<T> }): Promise<string> {
  try {
    const { message, errors = [] } = await response.json<{ message: string; errors?: { message?: string }[] }>();
    return errors.find((error) => error.message)?.message ?? message;
  } catch {
    return `GitHub answered with ${response.status}`;
  }
}

async function ask<T>(token: string, path: string, post?: object): Promise<T> {
  if (!/^[!-~]+$/.test(token)) throw new TokenRefused();
  const response = await fetch(API + path, {
    method: post ? "POST" : "GET",
    headers: {
      Accept: "application/vnd.github+json",
      Authorization: `Bearer ${token}`,
      "Content-Type": "application/json",
      "X-GitHub-Api-Version": "2022-11-28",
    },
    body: post && JSON.stringify(post),
  }).catch((problem: Error) => {
    throw new NoAnswer(problem.message);
  });
  if (response.status === 401) throw new TokenRefused();
  if (!response.ok) throw new Error(await reasonIn(response));
  return response.json<T>();
}

function issueFrom(answer: IssueAnswer): Issue {
  return {
    number: answer.number,
    title: answer.title,
    url: answer.html_url,
    repository: answer.repository_url.slice(`${API}/repos/`.length),
    author: answer.user?.login ?? "ghost",
    body: answer.body ?? "",
    labels: answer.labels.map(({ name, color }) => ({ name, color: color ? `#${color}` : undefined })),
    comments: answer.comments,
    draft: answer.draft ?? false,
    updated: Date.parse(answer.updated_at),
  };
}

export async function findOpen(token: string, kind: Kind, relation: Relation): Promise<Found> {
  const query = encodeURIComponent(`is:open is:${kind} archived:false ${relation}:@me`);
  const path = `/search/issues?q=${query}&sort=updated&order=desc&per_page=${AT_MOST}`;
  const { total_count, items } = await ask<{ total_count: number; items: IssueAnswer[] }>(token, path);
  return { total: total_count, issues: items.map(issueFrom) };
}

function repositoryFrom(answer: RepositoryAnswer): Repository {
  return {
    name: answer.full_name,
    description: answer.description ?? "",
    url: answer.html_url,
    cloneUrl: answer.clone_url,
    private: answer.private,
    archived: answer.archived,
    hasIssues: answer.has_issues,
    pushed: Date.parse(answer.pushed_at ?? ""),
  };
}

export async function allRepositories(token: string): Promise<Repository[]> {
  const all = new Map<string, Repository>();
  for (let page = 1; page <= MOST_PAGES; page++) {
    const answers = await ask<RepositoryAnswer[]>(token, `/user/repos?sort=pushed&per_page=${PAGE}&page=${page}`);
    for (const answer of answers) all.set(answer.full_name, repositoryFrom(answer));
    if (answers.length < PAGE) break;
  }
  return [...all.values()];
}

export async function createIssue(repository: string, title: string, body: string): Promise<Issue> {
  return issueFrom(await ask<IssueAnswer>(currentToken(), `/repos/${repository}/issues`, { title, body }));
}
