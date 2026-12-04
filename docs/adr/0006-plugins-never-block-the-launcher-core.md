# Plugins never block the Launcher Core

Every Plugin call (running a Command, running an Action, answering a Root Search query) may answer now or later. A later answer comes back to the Launcher Core as an Input. The core runs on the Shell's main thread, and TypeScript Plugins run in QuickJS on worker threads (ADR-0003), so waiting on one would freeze the window. Rust Built-in Plugins implement the same trait, so the protocol stays one contract (ADR-0002). Most of them always answer now. One that waits on something slow, such as File Search asking Everything, answers later from its own thread like any other Plugin.

## Considered Options

- **Block with a timeout:** keeps calls synchronous and simple, but a slow Plugin freezes the window for the length of the timeout, which story 20 rules out.
- **Move the Launcher Core off the main thread:** the window stays responsive, but the screen still can't change until the Plugin answers. It also adds a thread hop to every keystroke, against the 16 ms budget.
