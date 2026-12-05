#!/usr/bin/env bun
// Bundles a Plugin into Spotlight's plugins folder and bundles it again on every save. The
// running launcher notices the new bundle and reloads the Plugin.
//
//   bun run dev                 in a Plugin's folder (its package.json runs spotlight-dev)
//   bun spotlight-dev <folder>  for any Plugin folder
//
// SPOTLIGHT_PLUGINS_FOLDER overrides where the bundle goes.

import { existsSync, mkdirSync, readFileSync, renameSync, watch, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

// Tauri's app data folder for the launcher's identifier, in tauri.conf.json.
const APP_DATA = join(process.env.APPDATA ?? join(homedir(), "AppData", "Roaming"), "dev.spotlight.launcher");

const pluginFolder = resolve(process.argv[2] ?? process.cwd());
const pluginsFolder = process.env.SPOTLIGHT_PLUGINS_FOLDER ?? join(APP_DATA, "plugins");
const manifestPath = join(pluginFolder, "manifest.json");

if (!existsSync(manifestPath)) {
  console.error(`${pluginFolder} has no manifest.json, so it isn't a Plugin folder.`);
  process.exit(1);
}

// The launcher reads whole files only: each is written beside its place, then moved there.
function writeWhole(path: string, text: string) {
  writeFileSync(`${path}.tmp`, text);
  renameSync(`${path}.tmp`, path);
}

// A save can't stop the loop: an editor may have the manifest away for a moment, or the
// launcher may be reading the bundle while it's replaced.
async function bundle(): Promise<void> {
  try {
    await bundleOnce();
  } catch (e) {
    fail(String(e));
  }
}

async function bundleOnce(): Promise<void> {
  const started = performance.now();
  let manifest: { id?: unknown };
  const manifestText = readFileSync(manifestPath, "utf8");
  try {
    manifest = JSON.parse(manifestText);
  } catch (e) {
    return fail(`manifest.json isn't valid JSON: ${(e as Error).message}`);
  }
  if (typeof manifest.id !== "string") return fail('manifest.json has no "id".');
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
  mkdirSync(out, { recursive: true });
  // The Manifest goes first, so a bundle using a new Command never loads with the old one.
  writeWhole(join(out, "manifest.json"), manifestText);
  writeWhole(join(out, "index.js"), await built.outputs[0].text());
  const ms = Math.round(performance.now() - started);
  console.log(`${time()} Bundled ${manifest.id} in ${ms} ms into ${out}`);
}

// The previous bundle stays in place, so the launcher keeps running the previous version.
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

// Saves come in bursts, and a save during a bundle bundles again once it's done.
let timer: ReturnType<typeof setTimeout> | undefined;
let bundling: Promise<void> = Promise.resolve();
function saved() {
  clearTimeout(timer);
  timer = setTimeout(() => {
    bundling = bundling.then(bundle);
  }, 50);
}

await bundle();
// The whole folder is watched, since editors that save by replacing a file end a watch on it.
watch(pluginFolder, { recursive: true }, (_, file) => {
  const path = String(file ?? "").replaceAll("\\", "/");
  if (path === "manifest.json" || path.startsWith("src/")) saved();
});
console.log(`Watching ${pluginFolder} for saves. Press Ctrl+C to stop.`);
