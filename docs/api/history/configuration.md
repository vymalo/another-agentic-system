# Thread history: configuration

Part of [thread history pages](../history.md).

| Key | Default | Meaning |
|---|---|---|
| `ui.history.initialTurns` | 12 | turns the web asks for when it opens a thread (served by `GET /api/config`) |
| `ui.history.pageTurns` | 20 | turns of the first older page. Later ones grow (20, 40, 80, up to `maxTurns`). |
| `ui.history.windowed` | `true` | whether the web opens a thread from its history. `false` replays the log. |
| `server.history.maxTurns` | 100 | the largest `limit`, and the most a `since` read goes back |
| `server.history.maxPageBytes` | 4 MiB | see rule 4 |

`ui.history.initialTurns` and `pageTurns` may not exceed `server.history.maxTurns`, or the file is refused at startup. `GET /api/config` also serves the `projection` version and the largest page accepted, beside `ui.history`. A client with stored frames compares the version before it paints from them. Full table: [`config.md`](../config.md).

[Capability and the public route](capability.md).
