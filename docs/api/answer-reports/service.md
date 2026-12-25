# Answer reports: the list a service reads

Part of [answer reports](../answer-reports.md). Support staff may work in a console of their own. Its service then lists the reports with one call on [the internal listener](../config/listeners/internal-and-agent-listeners.md). Off by default.

The list says that a report is there and how old it is. It holds no question, answer or note, and it does not name the person or the thread.

| Key | Type, default |
|---|---|
| `server.internal.reportReader` | **secret**, at least 32 bytes, not another caller's; none. The bearer token of that one service. Absent: no such route |

`GET /internal/answer-reports` takes `limit` (1 to 100, else 50) and `after` (the `next` of the page before). The token does nothing else.

| Member of a report | Meaning |
|---|---|
| `id` | the report |
| `kind`, `home`, `model` | as [the person sent them](../answer-reports.md#what-a-report-holds); no `model` when it is not known |
| `hasNote` | whether the person left a note |
| `createdAt`, `deleteAfter` | when it was made, and when it goes |

| Answer | Meaning |
|---|---|
| 200 `{"reports": [], "next": "…"}` | newest first; no `next` on the last page |
| 401 `unauthenticated` | no token, or one nobody holds |
| 404 | any other caller of the listener |
| 422 `invalid_page` | a wrong `limit` or `after`, or another parameter |
| 503, `Retry-After` | the store cannot be reached: ask again |

The service checks who its staff are and keeps the record of each read. The orchestrator knows only the token.
