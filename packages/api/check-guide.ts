#!/usr/bin/env bun

import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import ts from "typescript";

const api = import.meta.dir;
const guide = readFileSync(join(api, "../../docs/plugin-dev.md"), "utf8").replaceAll("\r\n", "\n");
const out = resolve(process.argv[2] ?? join(api, "../../target/guide"));
const NOT_A_MANIFEST = ["package.json", "tsconfig.json"];

const options: ts.CompilerOptions = {
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  allowImportingTsExtensions: true,
  noEmit: true,
  strict: true,
  jsx: ts.JsxEmit.ReactJSX,
  jsxImportSource: "@ilao/api",
  lib: ["lib.es2022.d.ts"],
  types: [],
  paths: {
    "@ilao/api": [join(api, "src/index.ts")],
    "@ilao/api/jsx-runtime": [join(api, "src/jsx-runtime.ts")],
    "@ilao/api/jsx-dev-runtime": [join(api, "src/jsx-runtime.ts")],
  },
};

const problems: string[] = [];
const index = join(api, "src/index.ts");
const described = ts.createProgram([index], options);
const checker = described.getTypeChecker();
const exported = checker.getExportsOfModule(checker.getSymbolAtLocation(described.getSourceFile(index)!)!);
const offered = exported.map((symbol) => symbol.name);

function imported(code: string): string {
  if (code.includes('from "@ilao/api"')) return code;
  const declares = (name: string) => new RegExp(`^(?:async )?(?:const|function|interface|type) ${name}\\b`, "m");
  const used = offered.filter((name) => new RegExp(`\\b${name}\\b`).test(code) && !declares(name).test(code));
  return `import { ${used.join(", ")} } from "@ilao/api";\n${code}\nexport {};\n`;
}

rmSync(out, { recursive: true, force: true });
const files: string[] = [];
const bundled: string[] = [];
const lineOf = new Map<string, number>();
for (const { 1: language, 2: name, 3: code, index } of guide.matchAll(/^```(tsx|json)(?: (\S+))?\n(.*?)^```$/gms)) {
  if (NOT_A_MANIFEST.includes(name)) continue;
  const line = guide.slice(0, index).split("\n").length;
  const file = join(out, language === "tsx" && name ? name : `line-${line}.tsx`);
  mkdirSync(dirname(file), { recursive: true });
  if (language === "json") {
    const whole = code.startsWith("{");
    const type = whole ? "Manifest" : "Partial<Manifest>";
    const literal = whole ? code : `{${code}}`;
    const { $schema, ...manifest } = JSON.parse(literal);
    writeFileSync(
      file,
      `import type { Manifest } from "@ilao/api";\nexport const manifest: ${type} = ${JSON.stringify(manifest, null, 2)};\n`,
    );
    if (name) {
      mkdirSync(dirname(join(out, name)), { recursive: true });
      writeFileSync(join(out, name), code);
    }
  } else {
    writeFileSync(file, imported(code));
    bundled.push(file);
  }
  files.push(file);
  lineOf.set(resolve(file), line);
}

for (const { file, start, messageText } of ts.getPreEmitDiagnostics(ts.createProgram(files, options))) {
  const message = ts.flattenDiagnosticMessageText(messageText, "\n");
  const at = file && `${file.fileName}:${file.getLineAndCharacterOfPosition(start ?? 0).line + 1}`;
  const line = file && lineOf.get(resolve(file.fileName));
  problems.push(`The example at line ${line ?? "?"} doesn't fit (${at}): ${message}`);
}

writeFileSync(
  join(out, "tsconfig.json"),
  JSON.stringify({ compilerOptions: { jsx: "react-jsx", jsxImportSource: "@ilao/api", paths: options.paths } }),
);
for (const file of bundled) {
  const built = await Bun.build({ entrypoints: [file], format: "esm", target: "browser", throw: false });
  if (!built.success) {
    problems.push(`The example at line ${lineOf.get(resolve(file))} doesn't build: ${built.logs.join("\n")}`);
  } else if (file.includes("first-plugin")) {
    writeFileSync(join(out, "first-plugin/index.js"), await built.outputs[0].text());
  }
}

const TYPES_ONLY = /(Props|Spec|Values?|Kind|Style|Store|Options|Response|Definition)$/;
const NAMED_IN_WORDS = [
  "Manifest",
  "Component",
  "Element",
  "Node",
  "Accessory",
  "Color",
  "Signal",
  "Permission",
  "Ranking",
  "Toast",
];
const toCover = new Set(offered.filter((name) => !TYPES_ONLY.test(name) && !NAMED_IN_WORDS.includes(name)));

const INTERNAL = /(Detail|View|Field|Dropdown|DropdownItem)Spec$|^(FieldKind|Symbol|Layout|ThemeSwatch)$/;
function cover(node: ts.Node) {
  if (ts.isInterfaceDeclaration(node) || ts.isTypeAliasDeclaration(node)) {
    if (INTERNAL.test(node.name.text)) return;
  }
  if (ts.isPropertySignature(node) && (ts.isIdentifier(node.name) || ts.isStringLiteral(node.name))) {
    toCover.add(node.name.text);
  }
  if (ts.isLiteralTypeNode(node) && ts.isStringLiteral(node.literal)) toCover.add(node.literal.text);
  ts.forEachChild(node, cover);
}
const types = ts.createProgram([index], options).getSourceFiles();
for (const source of types.filter(({ fileName }) => fileName.includes("/bindings/"))) cover(source);
const views = types.find(({ fileName }) => fileName.endsWith("/views.ts"))!;
ts.forEachChild(views, (node) => {
  if (ts.isInterfaceDeclaration(node) && node.name.text.endsWith("Props")) cover(node);
});
for (const part of readFileSync(join(api, "src/views.ts"), "utf8").matchAll(/^ {2}([A-Z]\w+): Component</gm)) {
  toCover.add(part[1]);
}

const NOT_FOR_PLUGINS = ["children", "$schema", "launchersOwn", "section", "theme", "themes"];
for (const name of NOT_FOR_PLUGINS) toCover.delete(name);
const inCode = [...guide.matchAll(/```.*?^```$|`[^`\n]+`/gms)].map(([code]) => code).join("\n");
for (const name of toCover) {
  const mentioned = new RegExp(`(?<![\\w-])${name.replaceAll("$", "\\$")}(?![\\w-])`).test(inCode);
  if (!mentioned) problems.push(`${name} isn't in the guide.`);
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(`${files.length} examples build, and ${toCover.size} names are covered.`);
