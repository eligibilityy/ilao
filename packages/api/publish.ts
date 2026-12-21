#!/usr/bin/env bun

import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface, type Interface } from "node:readline";
import type { Manifest } from "./src/index.ts";

const STORE = "getilao/store";
const USUAL = ["manifest.json", "package.json", "bun.lock", "tsconfig.json", "README.md", "LICENSE"];
const SOURCE = /\.(tsx?|json)$/;

class Problem extends Error {}

type Ran = { ok: boolean; out: string; problem: string };

const options = process.argv.slice(2);
const onlyCheck = options.includes("--check");
const pluginFolder = resolve(options.find((option) => !option.startsWith("--")) ?? process.cwd());

async function run(command: string[], cwd = pluginFolder): Promise<Ran> {
  const ran = Bun.spawn(command, { cwd, stdin: "ignore", stdout: "pipe", stderr: "pipe" });
  const [out, problem, code] = await Promise.all([
    new Response(ran.stdout).text(),
    new Response(ran.stderr).text(),
    ran.exited,
  ]);
  return { ok: code === 0, out: out.trim(), problem: problem.trim() };
}

let terminal: Interface | undefined;
let typed: AsyncIterator<string> | undefined;

async function ask(question: string): Promise<string> {
  terminal ??= createInterface({ input: process.stdin });
  typed ??= terminal[Symbol.asyncIterator]();
  process.stdout.write(question);
  const { value } = await typed.next();
  return String(value ?? "").trim();
}

async function must(command: string[], otherwise: string, cwd?: string): Promise<string> {
  const { ok, out, problem } = await run(command, cwd);
  if (!ok) throw new Problem(`${otherwise}\n${problem || out}`);
  return out;
}

function imagesOf({ icon, commands = [], fallbacks = [] }: Partial<Manifest>): string[] {
  const icons = [icon, ...[...commands, ...fallbacks].map((c) => c.icon)];
  return icons.flatMap((i) => (i?.type === "image" ? [i.path] : []));
}

function readManifest(): Manifest {
  const path = join(pluginFolder, "manifest.json");
  if (!existsSync(path)) throw new Problem(`${pluginFolder} has no manifest.json, so it isn't a Plugin folder.`);
  let manifest: Manifest;
  try {
    manifest = JSON.parse(readFileSync(path, "utf8"));
  } catch (e) {
    throw new Problem(`manifest.json isn't valid JSON: ${(e as Error).message}`);
  }
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(manifest.id ?? "")) {
    throw new Problem('In the Store, the "id" can only have lowercase letters, digits and single hyphens.');
  }
  return manifest;
}

function filesToSend(manifest: Manifest): string[] {
  const images = imagesOf(manifest);
  for (const image of images) {
    if (!resolve(pluginFolder, image).startsWith(join(pluginFolder, "/"))) {
      throw new Problem(`The image ${image} isn't in the Plugin's folder.`);
    }
  }
  const source = existsSync(join(pluginFolder, "src"))
    ? readdirSync(join(pluginFolder, "src"), { recursive: true, withFileTypes: true })
        .filter((found) => found.isFile() && SOURCE.test(found.name))
        .map((found) => join(found.parentPath, found.name).slice(pluginFolder.length + 1))
    : [];
  const files = [...USUAL, ...images, ...source].map((file) => file.replaceAll("\\", "/"));
  return [...new Set(files)].filter((file) => existsSync(join(pluginFolder, file))).sort();
}

async function needTools() {
  if (!Bun.which("git")) throw new Problem("You need Git: https://git-scm.com");
  if (onlyCheck) return;
  if (!Bun.which("gh")) throw new Problem("You need the GitHub CLI: https://cli.github.com");
  if (!(await run(["gh", "auth", "status"])).ok) throw new Problem("Sign in to GitHub first, with `gh auth login`.");
}

async function publish(work: string) {
  const manifest = readManifest();
  const files = filesToSend(manifest);
  await needTools();

  const store = join(work, "store");
  const git = (...rest: string[]) => ["git", "-C", store, ...rest];
  console.log("Getting the Store's checks");
  await must(
    ["git", "clone", "--quiet", "--depth", "1", `https://github.com/${STORE}.git`, store],
    "Couldn't download the Store.",
  );

  const folder = `plugins/${manifest.id}`;
  const branch = `plugin-${manifest.id}`;
  const sender = onlyCheck ? null : await whoSends();
  const open = sender && (await openRequest(sender, branch));
  if (open) {
    const request = `refs/pull/${open.split("/").pop()}/head`;
    await must(git("fetch", "--quiet", "--depth", "1", "origin", request), "Couldn't download your open pull request.");
    await must(git("checkout", "--quiet", "-B", branch, "FETCH_HEAD"), "Couldn't open your pull request.");
  } else {
    await must(git("checkout", "--quiet", "-b", branch), "Couldn't make a branch.");
  }

  const inStore = join(store, folder, "manifest.json");
  const before: Partial<Manifest> | null = existsSync(inStore) ? JSON.parse(readFileSync(inStore, "utf8")) : null;
  rmSync(join(store, folder), { recursive: true, force: true });
  for (const file of files) {
    const to = join(store, folder, file);
    mkdirSync(dirname(to), { recursive: true });
    copyFileSync(join(pluginFolder, file), to);
  }

  console.log("Checking your Plugin");
  const bun = process.execPath;
  await must([bun, "install", "--frozen-lockfile", "--ignore-scripts"], "Couldn't install the Store's checks.", store);
  await must([bun, "--no-macros", "scripts/check.ts"], "The Store can't take this yet:", store);
  await must([bun, "--no-macros", "scripts/build.ts"], "Your Plugin doesn't build:", store);
  await must(git("add", "--all", "--", folder), "Couldn't add your files.");
  if ((await run(git("diff", "--cached", "--quiet"))).ok) {
    console.log(
      open ? `Nothing changed since you sent ${open}` : `The Store already has this version of ${manifest.name}.`,
    );
    return;
  }
  if (!sender) {
    console.log(`${manifest.name} is ready. Send it with \`bun run publish\`.`);
    return;
  }

  console.log(`\n${manifest.name} (${manifest.id}), ${manifest.license}`);
  console.log(`Permissions: ${manifest.permissions?.join(", ") || "none"}`);
  console.log(`These files will be public:\n${files.map((file) => `  ${file}`).join("\n")}`);
  const by = before?.author ?? manifest.author;
  if (by && by.toLowerCase() !== sender.login.toLowerCase()) {
    console.log(`Its author is ${by}, who has to agree before this is merged.`);
  }
  const updating = before !== null;
  const changed = updating && !open ? await ask("\nWhat changed? ") : undefined;
  if (!/^y(es)?$/i.test(await ask(`\nSend it to the Store as ${sender.login}? [y/N] `))) {
    console.log("Nothing was sent.");
    return;
  }

  const title = `${updating ? "Update" : "Add"} ${manifest.name}`;
  await must(
    git(
      "-c",
      `user.name=${sender.login}`,
      "-c",
      `user.email=${sender.id}+${sender.login}@users.noreply.github.com`,
      "commit",
      "--quiet",
      "--message",
      title,
    ),
    "Couldn't commit your files.",
  );
  const repo = await yourCopy(sender);
  await push(git, repo, branch, !open);
  if (open) {
    console.log(`Added to your pull request: ${open}`);
    return;
  }
  const body = changed || manifest.description || title;
  const head = `${repo.split("/")[0]}:${branch}`;
  const url = await must(
    ["gh", "pr", "create", "--repo", STORE, "--base", "main", "--head", head, "--title", title, "--body", body],
    "Your files are on GitHub, but the pull request couldn't be opened.",
    store,
  );
  console.log(`Sent: ${url}\nSomeone will look at it there. It's in the Store a few minutes after it's merged.`);
}

type Sender = { login: string; id: number; repo: string };

async function whoSends(): Promise<Sender> {
  const { login, id } = JSON.parse(await must(["gh", "api", "user"], "Couldn't ask GitHub who you are."));
  const { permissions } = JSON.parse(await must(["gh", "api", `repos/${STORE}`], "Couldn't find the Store on GitHub."));
  return { login, id, repo: permissions?.push ? STORE : "" };
}

async function openRequest({ login, repo }: Sender, branch: string): Promise<string | null> {
  const owner = repo ? repo.split("/")[0] : login;
  const search = ["--head", branch, "--state", "open", "--json", "url,headRepositoryOwner"];
  const found = await must(["gh", "pr", "list", "--repo", STORE, ...search], "Couldn't look for your pull requests.");
  const requests: { url: string; headRepositoryOwner: { login: string } }[] = JSON.parse(found);
  return requests.find((r) => r.headRepositoryOwner.login.toLowerCase() === owner.toLowerCase())?.url ?? null;
}

async function yourCopy({ repo }: Sender): Promise<string> {
  if (repo) return repo;
  const fork = await must(["gh", "api", "--method", "POST", `repos/${STORE}/forks`], "Couldn't fork the Store.");
  return JSON.parse(fork).full_name;
}

async function push(git: (...rest: string[]) => string[], repo: string, branch: string, replace: boolean) {
  const helper = ["-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential"];
  const to = `https://github.com/${repo}.git`;
  const command = git(...helper, "push", "--quiet", ...(replace ? ["--force"] : []), to, `HEAD:refs/heads/${branch}`);
  for (let tries = 1; ; tries++) {
    const { ok, problem } = await run(command);
    if (ok) return;
    if (/workflow/.test(problem)) {
      throw new Problem(
        "GitHub needs one more right for this. Run `gh auth refresh --scopes workflow`, then try again.",
      );
    }
    const forkNotReady = /not found/i.test(problem) && tries < 6;
    if (!forkNotReady) throw new Problem(`Couldn't send your files.\n${problem}`);
    await Bun.sleep(2000);
  }
}

const work = mkdtempSync(join(tmpdir(), "ilao-publish-"));
try {
  await publish(work);
} catch (e) {
  if (!(e instanceof Problem)) throw e;
  console.error(e.message);
  process.exitCode = 1;
} finally {
  terminal?.close();
  rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
}
