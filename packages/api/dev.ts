#!/usr/bin/env bun

import { existsSync, mkdirSync, readFileSync, renameSync, watch, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, normalize, resolve } from "node:path";
import type { Manifest } from "./src/index.ts";

const APP_DATA = join(process.env.APPDATA ?? join(homedir(), "AppData", "Roaming"), "dev.ilao.launcher");

const pluginFolder = resolve(process.argv[2] ?? process.cwd());
const pluginsFolder = process.env.ILAO_PLUGINS_FOLDER ?? join(APP_DATA, "plugins");
const manifestPath = join(pluginFolder, "manifest.json");

if (!existsSync(manifestPath)) {
  console.error(`${pluginFolder} has no manifest.json, so it isn't a Plugin folder.`);
  process.exit(1);
}

function writeWhole(path: string, content: string | Buffer) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(`${path}.tmp`, content);
  renameSync(`${path}.tmp`, path);
}

function imagesOf({ icon, commands = [], fallbacks = [] }: Partial<Manifest>): string[] {
  const icons = [icon, ...[...commands, ...fallbacks].map((c) => c.icon)];
  return icons.flatMap((i) => (i?.type === "image" ? [i.path] : []));
}

let images: string[] = [];

async function bundle(): Promise<void> {
  try {
    await bundleOnce();
  } catch (e) {
    fail(String(e));
  }
}

async function bundleOnce(): Promise<void> {
  const started = performance.now();
  let manifest: Partial<Manifest>;
  const manifestText = readFileSync(manifestPath, "utf8");
  try {
    manifest = JSON.parse(manifestText);
  } catch (e) {
    return fail(`manifest.json isn't valid JSON: ${(e as Error).message}`);
  }
  if (typeof manifest.id !== "string") return fail('manifest.json has no "id".');
  images = imagesOf(manifest);
  for (const image of images) {
    const inside = resolve(pluginFolder, image).startsWith(join(pluginFolder, "/"));
    if (!inside) return fail(`the image ${image} isn't in the Plugin's folder.`);
    if (!existsSync(join(pluginFolder, image))) return fail(`there is no image ${image}.`);
  }
  const entry = ["src/index.tsx", "src/index.ts"].map((e) => join(pluginFolder, e)).find(existsSync);
  if (!entry) return fail("there is no src/index.tsx or src/index.ts.");

  let built: Awaited<ReturnType<typeof Bun.build>>;
  try {
    built = await Bun.build({ entrypoints: [entry], format: "esm", target: "browser" });
  } catch (e) {
    const errors = e instanceof AggregateError ? e.errors : [e];
    return fail(errors.map(located).join("\n"));
  }
  if (!built.success) return fail(built.logs.map(located).join("\n"));

  const out = join(pluginsFolder, manifest.id);
  for (const image of images) writeWhole(join(out, image), readFileSync(join(pluginFolder, image)));
  writeWhole(join(out, "manifest.json"), manifestText);
  writeWhole(join(out, "index.js"), await built.outputs[0].text());
  const ms = Math.round(performance.now() - started);
  console.log(`${time()} Bundled ${manifest.id} in ${ms} ms into ${out}`);
}

function fail(problem: string) {
  console.error(`${time()} Not bundled, so the previous version keeps running: ${problem}`);
}

function located(error: unknown): string {
  const at = (error as BuildMessage).position;
  const message = (error as BuildMessage).message ?? String(error);
  return at ? `${at.file}:${at.line}:${at.column}: ${message}` : message;
}

function time() {
  return new Date().toLocaleTimeString();
}

let timer: ReturnType<typeof setTimeout> | undefined;
let bundling: Promise<void> = Promise.resolve();
function saved() {
  clearTimeout(timer);
  timer = setTimeout(() => {
    bundling = bundling.then(bundle);
  }, 50);
}

await bundle();
watch(pluginFolder, { recursive: true }, (_, file) => {
  const path = normalize(String(file ?? ""));
  if (path === "manifest.json" || path.startsWith(normalize("src/")) || images.some((i) => normalize(i) === path))
    saved();
});
console.log(`Watching ${pluginFolder} for saves. Press Ctrl+C to stop.`);
