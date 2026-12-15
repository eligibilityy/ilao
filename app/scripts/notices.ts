import { existsSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";

const root = resolve(import.meta.dir, "../..");
const saved = (name: string) => readFileSync(join(import.meta.dir, "licences", name), "utf8");

interface Library {
  name: string;
  version: string;
  licence: string;
  source: string;
  texts: string[];
}

interface Crate {
  id: string;
  name: string;
  version: string;
  license: string | null;
  repository: string | null;
  source: string | null;
  manifest_path: string;
  targets: { kind: string[] }[];
}

interface Metadata {
  packages: Crate[];
  resolve: { nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[] };
}

const LICENCE_FILE = /^(licen[sc]e|copying|notice|copyright|unlicense)/i;

function textsIn(folder: string, licence: string): string[] {
  const files = readdirSync(folder, { withFileTypes: true })
    .filter((f) => f.isFile() && LICENCE_FILE.test(f.name))
    .map((f) => f.name);
  const mit = files.filter((f) => /mit/i.test(f));
  const eitherWillDo = /\bMIT\b/.test(licence) && !/\bAND\b/.test(licence) && mit.length > 0;
  return (eitherWillDo ? mit : files).map((f) => readFileSync(join(folder, f), "utf8"));
}

const INSIDE_CRATES: Record<string, string[]> = {
  "regex-syntax": ["src/unicode_tables/LICENSE-UNICODE"],
  "rquickjs-sys": ["quickjs/LICENSE"],
  "tracing-core": ["src/spin/LICENSE"],
};

const SAME_LICENCE_AS: Record<string, string> = {
  "alloc-stdlib": "alloc-no-stdlib",
  "rquickjs-core": "rquickjs",
  "rquickjs-sys": "rquickjs",
  selectors: "cssparser",
};

const SAVED: Record<string, string[]> = {
  "webview2-com": ["webview2-rs.txt"],
  "webview2-com-sys": ["webview2-rs.txt", "webview2-loader.txt"],
};

function crates(): Library[] {
  const asked = Bun.spawnSync(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"],
    { cwd: root },
  );
  if (!asked.success) throw new Error(asked.stderr.toString());
  const { packages, resolve: graph } = JSON.parse(asked.stdout.toString()) as Metadata;
  const byId = new Map(packages.map((p) => [p.id, p]));
  const nodes = new Map(graph.nodes.map((n) => [n.id, n]));
  const runsOnlyInBuilds = (id: string) => byId.get(id)!.targets.some((t) => t.kind.includes("proc-macro"));

  const found = new Set<string>();
  const left = packages.filter((p) => p.name === "ilao-app").map((p) => p.id);
  while (left.length > 0) {
    const id = left.pop()!;
    if (found.has(id)) continue;
    found.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id)!.deps) {
      if (dep_kinds.some((d) => d.kind === null) && !runsOnlyInBuilds(pkg)) left.push(pkg);
    }
  }

  const used = [...found].map((id) => byId.get(id)!).filter((p) => p.source !== null);
  return used.map((crate) => {
    const folder = dirname(crate.manifest_path);
    const licence = crate.license ?? "See its licence below";
    const twin = used.find((p) => p.name === SAME_LICENCE_AS[crate.name]);
    const texts = [
      ...textsIn(folder, licence),
      ...(INSIDE_CRATES[crate.name] ?? []).map((f) => readFileSync(join(folder, f), "utf8")),
      ...(twin ? textsIn(dirname(twin.manifest_path), licence) : []),
      ...(SAVED[crate.name] ?? []).map(saved),
    ];
    const source = crate.repository ?? `https://crates.io/crates/${crate.name}`;
    return { name: crate.name, version: crate.version, licence, source, texts };
  });
}

const OWN = /^(@ilao\/|allo-font$)/;

function packages(): Library[] {
  const plugins = readdirSync(join(root, "plugins")).map((p) => join(root, "plugins", p));
  const left: { name: string; from: string }[] = [];
  for (const folder of [join(root, "app"), ...plugins]) {
    for (const file of new Bun.Glob("{src,scripts}/**/*.{ts,tsx}").scanSync(folder)) {
      if (folder.endsWith("app") && !file.startsWith("src")) continue;
      for (const [, name] of readFileSync(join(folder, file), "utf8").matchAll(
        /\bfrom "((?:@[\w-]+\/)?[a-z][\w.-]*)(?:\/[^"]*)?"/g,
      )) {
        left.push({ name, from: folder });
      }
    }
  }

  const found = new Map<string, Library>();
  while (left.length > 0) {
    const { name, from } = left.pop()!;
    if (found.has(name) || OWN.test(name) || name.startsWith("node")) continue;
    const folder = folderOf(name, from);
    const { version, license, repository, dependencies } = JSON.parse(
      readFileSync(join(folder, "package.json"), "utf8"),
    );
    const source = `https://www.npmjs.com/package/${name}`;
    found.set(name, {
      name,
      version,
      licence: license,
      source: typeof repository === "string" && repository.startsWith("https") ? repository : source,
      texts: textsIn(folder, license),
    });
    for (const dependency of Object.keys(dependencies ?? {})) left.push({ name: dependency, from: folder });
  }
  return [...found.values()];
}

function folderOf(name: string, from: string): string {
  for (let at = from; ; at = dirname(at)) {
    const folder = join(at, "node_modules", name);
    if (existsSync(join(folder, "package.json"))) return realpathSync(folder);
    if (dirname(at) === at) throw new Error(`${name} isn't installed, so its licence can't be read.`);
  }
}

function rust(): Library {
  const version = Bun.spawnSync(["rustc", "--version"]).stdout.toString().split(" ")[1];
  const source = "https://github.com/rust-lang/rust";
  return { name: "Rust standard library", version, licence: "MIT OR Apache-2.0", source, texts: [saved("rust.txt")] };
}

const tidy = (text: string) =>
  text
    .replace(/^\uFEFF/, "")
    .replaceAll("\r\n", "\n")
    .replace(/[ \t]+$/gm, "")
    .trim();

export function writeNotices(file: string) {
  const libraries = [rust(), ...crates(), ...packages()].sort((a, b) => a.name.localeCompare(b.name, "en"));
  const without = libraries.filter((l) => l.texts.length === 0).map((l) => `${l.name} ${l.version} (${l.licence})`);
  if (without.length > 0) throw new Error(`No licence text was found for ${without.join(", ")}.`);

  const users = new Map<string, string[]>();
  for (const { name, version, texts } of libraries) {
    for (const text of new Set(texts.map(tidy))) users.set(text, [...(users.get(text) ?? []), `${name} ${version}`]);
  }
  const line = "=".repeat(80);
  const sections = [...users].map(([text, names]) => `${line}\n${names.join(", ")}\n${line}\n\n${text}\n`);
  const list = libraries.map((l) => `${l.name} ${l.version}, ${l.licence}\n  ${l.source}`);
  const intro =
    "ilao is built with these libraries. Their licences are below, and their source code is at these addresses.";
  writeFileSync(file, `${intro}\n\n${list.join("\n")}\n\n${sections.join("\n")}`);
  console.log(`Wrote the licences of ${libraries.length} libraries`);
}

if (import.meta.main) writeNotices(join(root, "app/src-tauri/licences/Libraries.txt"));
