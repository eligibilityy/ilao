## Project

ilao is a keyboard launcher in the spirit of Raycast: super easy to use and lightweight, yet packed with features and customizable through plugins and themes. Solo project, Windows first. Rust core with a Tauri 2 UI (TypeScript web frontend in WebView2); Plugins are TypeScript running in embedded QuickJS in the Rust core. See `GLOSSARY.md` and `docs/adr/` before designing anything.

Format before committing: `cargo fmt --all` (Rust, `rustfmt.toml`) and `bun run format` in `app/` (TypeScript, Prettier; generated `app/src/bindings` are skipped) and in `site/` (Astro, TypeScript and CSS, Prettier).

Make the installer with `bun run release` in `app/`, never plain `tauri build`: it keeps this PC's paths out of the program.

## Agent skills

### Issue tracker

Issues are tracked as local markdown files under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five roles (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`), recorded as a `Status:` line in each issue file. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
