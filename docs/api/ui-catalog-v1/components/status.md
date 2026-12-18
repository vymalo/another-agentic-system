# Version 6: Callout, Checklist and Timeline

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Callout` | `title`, `text` (required); `tone`: `info` (default), `success`, `warning`, `error` | title 120; text 2,000 | a box with icon, the tone in words, title and text |
| `Checklist` | `items` (required): `label`, `state` (`done`, `doing`, `todo`, `failed`; `dropped` from [version 8](../version-8/checklist.md)) and from version 8 `note`; `title` | 1 to 50 items; label 200; note 200; title 120 | each state in words beside an icon, and a progress bar "N of M done" |
| `Timeline` | `events` (required): `time`, `title`, `description`, `state` (default `done`); `title` | 1 to 50 events; time 40; title 200; description 1,000 | an ordered list: time and state in words, title, description |

A `Stack`, `Tabs` or `Accordion` in the basic catalog is refused (rule `catalog`).

The JSON of all six components of group 2 is in [`version-6-structure-and-status-2.json`](../../examples/ui-catalog/v1/version-6-structure-and-status-2.json).
