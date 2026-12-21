# Installed Plugins wait for approval

None of an Installed Plugin's code runs until the user approves all the Permissions in its Manifest at once. An approval is a Plugin's id and a list of Permissions, kept in `settings.json`. A Manifest that wants a Permission outside that list stops the Plugin until the user answers again. The core keeps unapproved Plugins apart from the running ones, so nothing that reaches a running Plugin can reach them, and the plugin host doesn't start their engine.

## Considered Options

- **Asking for each Permission when it's first used, as phones do:** it interrupts a Command while it runs, and every API call would need a way to wait for the answer.
- **Tying the approval to the code, by its hash:** safer, but every save would ask again while someone writes a Plugin.

## Consequences

- An approval covers what a Plugin can do, not what its code says. Code that changes within the same Permissions runs unasked, and so does another Plugin that takes an approved id. Checking the code is left to the Store.
- A Plugin that replaces a Built-in Plugin leaves it working until it's approved.
- A program that can write `settings.json` can approve a Plugin. It could also replace ilao's own files.
