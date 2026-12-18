# The forms catalog of an ask

An agent the addressed agent **asks** gets not the thread's catalog but a **forms catalog** derived from it ([ADR 0026](../../../architecture/09-architecture-decisions.md)). With it the agent can draw a form, which ends the ask as the person's to answer, and nothing else.

| Member | Value |
|---|---|
| `catalogId` | the thread's id with `/forms` appended (no doubled slash), after any `?` or `#`: an opaque URL, never fetched |
| `version` | the thread's, unchanged |
| `components` | `{Choices: <the thread's Choices schema>}` and nothing else. From [version 8](../version-8/show.md) the schema is **without `show`**: the member and the description sentence offering it are cut, because the components `show` names are not in this catalog |
| `digest` | recomputed over the derived catalog ([digest](digest.md)); never the thread's, and nothing compares the two |

A form of an asked agent that names `show` anyway is not drawn. The ask ends with `form` and its task is cancelled (`cancel_form`). The ledger refuses a further ask of that agent in the job (`AskRefusal::FormPending`).

The forms catalog is derived at every send and **never recorded**: no `ui_catalog` event, nothing on the ledger. It travels as in [the message](message.md), inline (an asked agent has no `get_ui_catalog`), only to a card that lists the extension and accepts inline catalogs. A thread with no catalog or no `Choices`, or a derived id over 256 bytes, sends none (the last is logged as a warning). The addressed agent keeps the whole catalog.
