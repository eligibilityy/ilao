# TypeScript Plugins run in embedded QuickJS, with our own JSX runtime

Plugins are written in TypeScript, bundled to plain JavaScript ahead of time, and run inside the launcher in an embedded QuickJS engine (`rquickjs`, about 370 KB). Each Plugin gets its own engine instance on a worker thread, with a memory cap and a timeout, so a misbehaving Plugin cannot freeze Root Search. Plugins see only the launcher's own API, gated by the Permissions declared in their manifest. They get no Node built-ins, so npm packages that need `fs`, `net` and the like will not work, but pure-JS libraries will. Views are written in JSX and compiled by a small in-house JSX runtime (with `useState`/`useEffect`) into plain view data. It is not React.

## Considered Options

- **Out-of-process Node or Bun**: gives the full npm ecosystem, but costs tens of MB or more per runtime. Raycast's Node backend sits at 150–200 MB, which conflicts with being lightweight.
- **React with a custom reconciler** (Raycast's approach): heavier than needed when Views are already plain data. Our own runtime keeps the engine small and the protocol under our control.
- **Plain view objects without JSX**: simpler, but worse to write. The JSX runtime produces the same data anyway.

## Consequences

Permissions are enforced by the API from day one, even though every Plugin is currently first-party. Opening up to third-party Plugins later only needs a consent screen.
