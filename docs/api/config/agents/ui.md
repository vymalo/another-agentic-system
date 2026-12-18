# Every key: ui

| Key | Type, default | Meaning |
|---|---|---|
| `ui.showDescriptions` | boolean, `true` | whether the web shows a thread's description (the API returns it either way) |
| `ui.languages` | 1 to 32 tags, none twice (subtags case-insensitive); each a **language, an optional 4-letter script and an optional region of 2 letters or 3 digits**, at most 35 bytes; default `en-GB`, `fr-FR`, `gsw-CH`, `fur-IT` ([ADR 0085](../../../architecture/09-architecture-decisions.md)) | the interface languages offered: the web draws a picker for exactly these and the picked tag rides each message as `locale/v1`. A tag outside the picker's shape is refused at startup. An image that does not know the key refuses it (the `ui` section is closed) |
| `ui.history.initialTurns`, `.pageTurns`, `.windowed` | `initialTurns` 1 to 100, `12`; `pageTurns` 1 to 100, `20`; `windowed` boolean, `true` | the turns the web asks for on opening a thread, then per older page (up to `server.history.maxTurns`, which neither count may exceed). `windowed` opens a thread from its history, newest first; `false` replays the whole log. Served with the build's `projection` version, and only by a process that serves the history route ([history](../../history.md)) |

`ui.*` is served by [`GET /api/config`](../file/get-api-config.md) and read by the web.
