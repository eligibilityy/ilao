# Commands declare that they use Selected Text

A Command that uses the text highlighted in the app the user was in says so in its Manifest (`"selectedText": true`), beside the `selected-text` Permission. The launcher reads the text first and then starts the Command, whose code gets it at once from `selectedText()`. A Command opened by its Hotkey takes the focus from that app as soon as its View shows, and some apps only give up their text to Ctrl+C, which needs the focus. So the text has to be read before the Command starts, and the launcher has to know which Commands want it.

## Considered Options

- **A function that reads when it's called, as in Raycast:** by then the View has the focus, so apps that need Ctrl+C would have to come back to the front each time, and a Plugin could read at any moment while it runs.
- **Reading it every time the launcher opens:** simple for Plugins, but slower, and it takes text the user never meant to share.

## Consequences

- The text is as it was when the Command started. A View that stays open doesn't see Selected Text from later on.
- Nothing is read when the user typed text for the Command with a Keyword or a Fallback Command: what they typed wins.
- Windows' own clipboard history (Win+V) may keep the copy made in apps that need Ctrl+C. The launcher can't prevent that.
