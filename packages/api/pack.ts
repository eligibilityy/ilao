import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";
import app from "../../app/package.json";
import source from "./package.json";

const api = import.meta.dir;
const root = join(api, "../..");
const out = join(api, "dist");
const entries = ["index", "jsx-runtime"].map((name) => join(api, `src/${name}.ts`));

rmSync(out, { recursive: true, force: true });
mkdirSync(out);

const program = ts.createProgram([...entries, join(api, "src/host.d.ts")], {
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  strict: true,
  declaration: true,
  rootDir: root,
  outDir: out,
  lib: ["lib.es2022.d.ts"],
  types: [],
});
const { diagnostics } = program.emit();
const problems = [...ts.getPreEmitDiagnostics(program), ...diagnostics];
if (problems.length > 0) {
  console.error(problems.map((p) => ts.flattenDiagnosticMessageText(p.messageText, "\n")).join("\n"));
  process.exit(1);
}

const commands = ["dev", "publish"];
const entrypoints = commands.map((name) => join(api, `${name}.ts`));
const tools = await Bun.build({ entrypoints, outdir: out, target: "bun", throw: false });
if (!tools.success) {
  console.error(tools.logs.join("\n"));
  process.exit(1);
}

copyFileSync(join(api, "LICENSE"), join(out, "LICENSE"));
copyFileSync(join(api, "README.md"), join(out, "README.md"));
copyFileSync(join(root, "crates/ilao-core/plugins/manifest.schema.json"), join(out, "manifest.schema.json"));

const built = (name: string) => ({
  types: `./packages/api/src/${name}.d.ts`,
  default: `./packages/api/src/${name}.js`,
});
const { name, version, description, license, author, homepage, repository, bugs, keywords, type } = source;
const manifest = {
  name,
  version,
  description,
  keywords,
  homepage,
  bugs,
  repository,
  license,
  author,
  type,
  ilao: app.version,
  bin: { "ilao-dev": "dev.js", "ilao-publish": "publish.js" },
  exports: {
    ".": built("index"),
    "./jsx-runtime": built("jsx-runtime"),
    "./jsx-dev-runtime": built("jsx-runtime"),
    "./manifest.schema.json": "./manifest.schema.json",
  },
  publishConfig: { access: "public" },
};
for (const path of Object.values(manifest.exports).flatMap((e) => (typeof e === "string" ? [e] : Object.values(e)))) {
  if (!existsSync(join(out, path))) throw new Error(`The package has no ${path}`);
}
writeFileSync(join(out, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);

for (const name of commands) {
  if (!readFileSync(join(out, `${name}.js`), "utf8").startsWith("#!/usr/bin/env bun")) {
    throw new Error(`${name}.js has lost its first line, which runs it with Bun`);
  }
}
console.log(`${name} ${version} is in ${out}`);
