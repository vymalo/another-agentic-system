# Answer reports: what a service reads

Part of [answer reports](../answer-reports.md). Support staff may work in a console of their own. Its service lists the reports and opens one on [the internal listener](../config/listeners/internal-and-agent-listeners.md). Off by default.

| Key | Type, default |
|---|---|
| `server.internal.reportReader` | **secret**, at least 32 bytes, not another caller's; none. The bearer token of that one service. Absent: no such route |

The token does nothing else. The service checks who its staff are, and **it records each read before it shows a text**. The orchestrator knows only the token.

## The list

`GET /internal/answer-reports` takes `limit` (1 to 100, else 50) and `after` (the `next` of the page before). It holds no question, answer or note, and it does not name the person or the thread.

| Member of a report | Meaning |
|---|---|
| `id` | the report |
| `kind`, `home`, `model` | as [the person sent them](../answer-reports.md#what-a-report-holds); no `model` when it is not known |
| `hasNote` | whether the person left a note |
| `createdAt`, `deleteAfter` | when it was made, and when it goes |

## One report

`GET /internal/answer-reports/{id}` has the same members, but no `hasNote`. It adds `questionText`, `answerText` and, when there is one, `note`. It does not name the person, the thread or the run.

## Answers

| Answer | Meaning |
|---|---|
| 200 `{"reports": [], "next": "…"}` | the list, newest first; no `next` on the last page |
| 200, a report | the report with its text |
| 401 `unauthenticated` | no token, or one nobody holds |
| 404 `report_not_found` | nobody made that report, or its 90 days are over |
| 404 `not_found` | any other caller of the listener |
| 422 `invalid_page` | a wrong `limit` or `after`, or another parameter |
| 503, `Retry-After` | the store cannot be reached: ask again |
