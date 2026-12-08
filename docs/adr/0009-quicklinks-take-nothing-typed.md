# Quicklinks take nothing typed; that's a Bang's job

A Quicklink only opens the folder, file or web address it was saved with. It has no `{query}` placeholder for text typed after it, unlike Raycast's Quicklinks. Sending what was typed to a website is what a Bang does (`!yt lofi`), and the user can already add their own Bangs. Two features that both turn typed text into a URL would compete for the same queries and leave the user guessing which one to make.

## Considered Options

- **Quicklinks with `{query}`, as in Raycast:** overlaps Bangs, and would need Root Search to decide whether "gh rust" opens a Quicklink called "gh" with "rust" or searches for both.
- **Merging Bangs into Quicklinks:** Bangs come with a long built-in list and their own `!` syntax, which Quicklinks don't need.
