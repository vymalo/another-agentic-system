# A2A extension: UI catalog (v1): Version 6: code and files (6 of 7)

[All parts](../version-6-code-and-files.md)

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Checklist` | `items` (required): `label` and `state` (`done`, `doing`, `todo` or `failed`; from [version 8](../the-checklist/1-the-catalog-continued.md#the-checklist) also `dropped`) for each, and from version 8 a `note`; `title` | 1 to 50 items; label 200; note 200; title 120 | each item's state in words beside an icon, and a progress bar with "N of M done" (a dropped item is in neither number) |
| `Timeline` | `events` (required): `time` and `title`; `description`; `state` (the default is `done`); `title` | 1 to 50 events; time 40; title 200; description 1,000 | an ordered list: the time and the state in words, the title and the description |

Each child of a `Stack`, a `Tabs` or an `Accordion` is a component of the same surface, and is checked by the same rules as any
other. A `Stack`, a `Tabs` or an `Accordion` in the basic catalog is refused (rule `catalog`).
