# Settings Views live in the Launcher Core

Settings change the launcher itself: the hotkey, the Theme, which Plugins and Commands are on, Keywords, and every Plugin's own values. So the Settings Views are a Plugin that lives inside the Launcher Core. It describes its Views as data and answers on the same protocol as any other Plugin (ADR-0001, ADR-0002), but it is the one exception to ADR-0002's "no reaching into the launcher's internals". It reads a snapshot of the launcher's settings, Plugins and Themes that the core keeps up to date. It asks for changes with `Request::ChangeSetting`, which only it can send, since no Plugin API offers it. It can't be disabled or replaced.

The core applies each change, saves the settings file, and shows the Settings Views again. Other Plugins only ever see their own values, through "settings changed".

## Considered Options

- **A Rust Built-in Plugin given everything through the protocol:** every Plugin would receive every other Plugin's Manifest and the whole settings file just so one Plugin could draw them.
- **Settings as a separate window:** ruled out by story 69, "settings to be Views inside the launcher".
