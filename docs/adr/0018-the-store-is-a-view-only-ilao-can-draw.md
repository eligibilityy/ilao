# The Store is a View only ilao can draw

The Store shows Theme previews as cards beside the selected one's Detail, in the larger window Settings uses, and tries Themes on as the selection moves. No View in the Plugin API does that. As with Settings (ADR-0010), a field of the View that is never read from JSON turns a grid into the Store, so TypeScript Plugins can't send it. Everything else is an ordinary View: Results, sections, the dropdown, Actions and Detail.

`Store` is a Command of ilao's own Settings Plugin, as Switch Theme is. The core checks the Catalogue's signature, decides what is installed or changed, and asks the Shell only to download and to write files, so all of it is tested without a network.

ilao keeps the text of each Theme it installed. A file that no longer matches was changed by the user, and is never overwritten.

## Considered Options

- **A Plugin of its own, written in TypeScript:** it would need to write to the themes folder and change settings, which no Permission allows.
- **A cards-and-details View for every Plugin:** more API to keep stable, for one user today.
