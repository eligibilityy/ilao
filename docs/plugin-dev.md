# Developing a Plugin

A Plugin is a folder with a `manifest.json` (see `crates/spotlight-core/plugins/manifest.schema.json`) and its TypeScript under `src/index.tsx` or `src/index.ts`, written against `@spotlight/api`.

## The dev command

With Spotlight running, in the Plugin's folder:

```sh
bun run dev
```

Or, for a folder whose `package.json` has no `dev` script, `bun packages/api/dev.ts <plugin folder>` from the repository root.

It bundles the Plugin with Bun into Spotlight's plugins folder (`%APPDATA%\dev.spotlight.launcher\plugins\<id>`), then bundles it again on every save of `src/` or `manifest.json`. Spotlight notices the new bundle and reloads only that Plugin, without restarting. If one of its Views is open, it draws again from the start.

When it goes wrong, the previous version keeps running:

- A bundle that fails to build is reported in the dev command's terminal, and nothing is written.
- A bundle that builds but fails to load (it throws while starting, say) is reported by a Windows notification from Spotlight.

A Plugin in the plugins folder replaces the Built-in Plugin with the same id, so running the dev command in `plugins/snippets` tries out changes to the Snippets Plugin. Delete its folder from the plugins folder and restart Spotlight to go back to the built-in one.

Set `SPOTLIGHT_PLUGINS_FOLDER` to bundle somewhere else.
