import { afterAll, afterEach, beforeAll, beforeEach, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join } from "node:path";

const tools = mkdtempSync(join(tmpdir(), "ilao-gh-"));
let folder: string;

const MANIFEST = {
  id: "greeter",
  name: "Greeter",
  apiVersion: 1,
  description: "Says hello to whoever you name.",
  author: "someone",
  license: "MIT",
  icon: { type: "image", path: "images/wave.png" },
  permissions: ["network"],
};
const CHECK = `
import { existsSync } from "node:fs";
if (existsSync("plugins/greeter/src/bad.ts")) { console.error("plugins/greeter: it's bad."); process.exit(1); }`;

function write(root: string, files: Record<string, unknown>) {
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), typeof content === "string" ? content : JSON.stringify(content));
  }
}

function git(where: string, ...args: string[]): string {
  const as = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "init.defaultBranch=main"];
  const ran = Bun.spawnSync(["git", ...as, "-C", join(folder, where), ...args], { stderr: "pipe" });
  if (!ran.success) throw new Error(`git ${args.join(" ")}: ${ran.stderr}`);
  return ran.stdout.toString().trim();
}

const github = (about: { push?: boolean; requests?: object[] }) =>
  write(folder, { "github.json": { push: false, requests: [], ...about } });
const asked = () =>
  readFileSync(join(folder, "asked.txt"), "utf8")
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line) as string[]);
const filesOn = (repo: string, branch: string) =>
  git(repo, "ls-tree", "-r", "--name-only", branch, "plugins").split("\n").filter(Boolean);

async function publish(answers: string, ...args: string[]) {
  const urls = { "getilao/store.git": "store.git", "someone/store-1.git": "fork.git" };
  const config = Object.entries(urls).flatMap(([url, repo], i) => [
    [`GIT_CONFIG_KEY_${i}`, `url.${join(folder, repo).replaceAll("\\", "/")}.insteadOf`],
    [`GIT_CONFIG_VALUE_${i}`, `https://github.com/${url}`],
  ]);
  const { PATH, Path, ...env } = process.env;
  const ran = Bun.spawn([process.execPath, join(import.meta.dir, "../publish.ts"), ...args], {
    cwd: join(folder, "greeter"),
    env: {
      ...env,
      ...Object.fromEntries(config),
      GIT_CONFIG_COUNT: "2",
      FAKE_GITHUB: folder,
      PATH: [tools, PATH ?? Path].join(delimiter),
    },
    stdin: new Blob([answers]),
    stdout: "pipe",
    stderr: "pipe",
  });
  const [out, problem, code] = await Promise.all([
    new Response(ran.stdout).text(),
    new Response(ran.stderr).text(),
    ran.exited,
  ]);
  return { said: out + problem, code };
}

beforeAll(() => {
  const gh = join(tools, process.platform === "win32" ? "gh.exe" : "gh");
  const built = Bun.spawnSync([
    process.execPath,
    "build",
    "--compile",
    "--outfile",
    gh,
    join(import.meta.dir, "fake-gh.ts"),
  ]);
  if (!built.success) throw new Error(built.stderr.toString());
});
afterAll(() => rmSync(tools, { recursive: true, force: true, maxRetries: 5 }));

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "ilao-publish-test-"));
  write(join(folder, "work"), {
    "package.json": { name: "store" },
    "scripts/check.ts": CHECK,
    "scripts/build.ts": "",
    ".gitignore": "node_modules/\nbun.lock\n",
  });
  git("work", "init", "--quiet");
  git("work", "add", "--all");
  git("work", "commit", "--quiet", "--message", "The Store");
  for (const repo of ["store.git", "fork.git"]) git(".", "clone", "--quiet", "--bare", "work", repo);
  write(join(folder, "greeter"), {
    "manifest.json": MANIFEST,
    "package.json": { name: "greeter" },
    "bun.lock": "{}",
    "src/index.tsx": "export default {};",
    "src/lib/names.json": "[]",
    "src/notes.txt": "mine",
    "images/wave.png": "png",
    ".env": "SECRET=1",
    "node_modules/x/index.js": "",
  });
  github({});
});
afterEach(() => rmSync(folder, { recursive: true, force: true, maxRetries: 5 }));

const SENT = ["images/wave.png", "manifest.json", "package.json", "src/index.tsx", "src/lib/names.json"];
const inStore = SENT.map((file) => `plugins/greeter/${file}`);

test("a new Plugin becomes a pull request from the author's fork, with only the files the Store takes", async () => {
  const { said, code } = await publish("y\n");
  expect(said).toContain("Sent: https://github.com/getilao/store/pull/9");
  expect(said).toContain("Permissions: network");
  expect(said).not.toContain(".env");
  expect(code).toBe(0);
  expect(filesOn("fork.git", "plugin-greeter")).toEqual(inStore);
  expect(git("fork.git", "log", "-1", "--format=%an|%ae|%s", "plugin-greeter")).toBe(
    "someone|7+someone@users.noreply.github.com|Add Greeter",
  );
  const create = asked().at(-1)!;
  expect(create[create.indexOf("--head") + 1]).toBe("someone:plugin-greeter");
  expect(create.slice(-1)).toEqual([MANIFEST.description]);
});

test("nothing is sent without a yes", async () => {
  const { said } = await publish("n\n");
  expect(said).toContain("Nothing was sent.");
  expect(git("fork.git", "branch", "--list", "plugin-greeter")).toBe("");
  expect(asked().some((args) => args.includes("POST") || args.includes("create"))).toBe(false);
});

test("--check needs no GitHub account", async () => {
  const { said, code } = await publish("", "--check");
  expect(said).toContain("Greeter is ready.");
  expect(code).toBe(0);
  expect(existsSync(join(folder, "asked.txt"))).toBe(false);
});

test("the Store's own check says what's wrong", async () => {
  write(join(folder, "greeter"), { "src/bad.ts": "" });
  const { said, code } = await publish("y\n");
  expect(said).toContain("The Store can't take this yet:\nplugins/greeter: it's bad.");
  expect(code).toBe(1);
});

test("an update says what changed and drops files that are gone", async () => {
  write(join(folder, "work"), { "plugins/greeter/manifest.json": MANIFEST, "plugins/greeter/src/old.ts": "" });
  git("work", "add", "--all");
  git("work", "commit", "--quiet", "--message", "Greeter");
  git("work", "push", "--quiet", "../store.git", "main");
  await publish("Greets twice.\ny\n");
  expect(filesOn("fork.git", "plugin-greeter")).toEqual(inStore);
  expect(asked().at(-1)!.slice(-4)).toEqual(["--title", "Update Greeter", "--body", "Greets twice."]);
});

test("sending again adds to the open pull request and keeps what's on it", async () => {
  github({ push: true });
  await publish("y\n");
  git("store.git", "update-ref", "refs/pull/9/head", "plugin-greeter");
  const url = "https://github.com/getilao/store/pull/9";
  github({ push: true, requests: [{ url, headRepositoryOwner: { login: "getilao" } }] });

  expect((await publish("")).said).toContain(`Nothing changed since you sent ${url}`);
  write(join(folder, "greeter"), { "src/index.tsx": "export default { hi: 1 };" });
  expect((await publish("y\n")).said).toContain(`Added to your pull request: ${url}`);
  expect(git("store.git", "rev-list", "--count", "main..plugin-greeter")).toBe("2");
  expect(asked().filter((args) => args.includes("create")).length).toBe(1);
});

test("someone else's Plugin needs its author's OK, and an image can't come from outside", async () => {
  write(join(folder, "greeter"), { "manifest.json": { ...MANIFEST, author: "ada" } });
  expect((await publish("n\n")).said).toContain("Its author is ada, who has to agree");
  const outside = { ...MANIFEST, icon: { type: "image", path: "../secret.png" } };
  write(join(folder, "greeter"), { "manifest.json": outside });
  expect((await publish("y\n")).said).toContain("The image ../secret.png isn't in the Plugin's folder.");
});
