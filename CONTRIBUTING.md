# Contributing

## Reporting a bug or suggesting an idea

[Open an issue](https://github.com/eligibilityy/ilao/issues/new/choose) and fill in the form. If it's a security problem, [report it privately](https://github.com/eligibilityy/ilao/security/advisories/new).

## Changing the code

For a small fix, go ahead and open a pull request. For a new feature or a bigger change, open an issue first, so you don't spend time on something that won't be merged.

If your idea works as a Plugin, you can [write one](./docs/plugin-dev.md) without changing ilao.

1. Fork the repository and make a branch.
2. Set it up as described in [Running locally](./README.md#running-locally).
3. Make your change. Read [`GLOSSARY.md`](./GLOSSARY.md) for the words the project uses, and [`docs/adr/`](./docs/adr) for why it's built the way it is.
4. Add a test if you fix a bug or change how something behaves.
5. Run the checks below, then open the pull request.

```sh
cargo fmt --all
cargo test --workspace
cd app
bun run format
bun run build
```

`cargo test` also writes the files in the `bindings` folders and the JSON schemas. Commit them if they change, but don't edit them by hand.

Keep each pull request to one change. GitHub runs the same checks on it, and they have to pass before it's merged.

## License

Your changes are released under the license of the part you change: [MIT](./packages/api/LICENSE) for `packages/api` and [GPL v3.0](./LICENSE) for everything else.
