# The Store is static files built from a reviewed repo

Everyone's Plugins and Themes live as source in one public repo, `getilao/store`. A submission is a pull request. After it's merged, GitHub Actions builds every Plugin from that source and publishes a Catalogue and the built files to GitHub Pages, and ilao downloads them. There is no server.

The Catalogue lists the hash of every file and is signed with a key of its own, not the one that signs ilao's updates. ilao refuses a Catalogue with a wrong signature, or one older than the last it saw, and a file with a wrong hash. The signature and the Catalogue are in one file, so ilao can never fetch a mismatched pair.

There are no versions. The newest build is the only one, and a bad update is undone by reverting it in the repo. The Catalogue says which ilao each entry needs, and an older ilao shows the entry but won't install it.

## Considered Options

- **A list that points at each author's own repo, as Obsidian does:** less to host, but the code can change after the review.
- **Authors upload a built bundle:** simpler to publish, but nobody can tell whether the bundle matches its source.
- **Signing on the maintainer's PC:** safer against a stolen GitHub account, but every update would wait for that PC.
- **Versions written by authors:** Raycast does without them, and they'd be one more thing to forget.

## Consequences

- Building runs code from Plugins' packages, so the job that builds never has the key. A second job, which installs nothing, signs what it built.
- Whoever controls the GitHub account can publish to everyone who has installed something from the Store.
- A Plugin's author gives up some control: the maintainer can fix, remove or block it.
