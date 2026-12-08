# Quicklinks are Results, not Commands

A Quicklink is a Result that the Quicklinks Plugin adds to Root Search, found by its name and ranked with Frecency like an App. It is not a Command, so it has no Keyword or Hotkey of its own and doesn't show in Settings. Commands come from a Plugin's Manifest, which is fixed when the Plugin loads, and Keywords, Hotkeys, turning things on and off, and Settings' list of Commands are all keyed by it. Making each user-saved Quicklink a Command would mean Manifests that change while the launcher runs, which nothing else needs yet. Typing a few letters of a Quicklink's name, with Frecency, is close enough to a Keyword for now.

## Considered Options

- **Each Quicklink a Command, as in Raycast,** with its own alias and Hotkey: needs Plugins to add and remove Commands at run time, and Settings, Keywords and Hotkeys to follow them.
- **A Keyword and Hotkey stored on the Quicklink itself,** handled by the Plugin: a second, private way of doing what the core already does for Commands, which Settings couldn't show or check for clashes.

## Consequences

- Giving Quicklinks Keywords or Hotkeys later means letting a Plugin change its Commands at run time (or a "Hotkeys for Results" design); the Settings spec already puts Hotkeys for Results out of scope.
- A Quicklink's Result id must stay the same when it's renamed or its address changes, or its Frecency is lost.
