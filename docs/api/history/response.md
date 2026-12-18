# History: response

Part of [Thread history pages](../history.md). `200 application/json`, `Cache-Control: no-store` (and `X-Robots-Tag: noindex, nofollow` on the shared routes). The schema is `HistoryPage` in [`chat.cstack`](../../../orchestrator/schema/chat.cstack).

| Member | Meaning |
|---|---|
| `threadId` | The thread (not a capability on the shared routes). |
| `start` | The first event the page accounts for: a chain's first (`end + 1` for an empty page). |
| `end` | The last event it accounts for, and a **settled point**. Send it as `Last-Event-ID` to `connectThread` and nothing is missed or said twice. |
| `head` | The thread's last `seq` when read; more than `end` while a chain is open or a message just arrived. |
| `earlier` | Events exist before `start`. |
| `projection` | The version of the projection that wrote the frames. |
| `frames` | `[{id?, event}]`, with the `id`s a connect stream writes (absent where it has none). Not the frames of every connect stream (rule 2). Live text is never in a page: it is relayed, not stored ([ADR 0027](../../architecture/09-architecture-decisions.md)). |
| `anchor` | A catch-up only: `{seq, runId}` of the last run ended by event `after`. |
| `carry` | What the log before `start` adds to the whole-thread readouts: `turns`, `usage`, `files` (rule 9). Present when `earlier` and the read is not a catch-up. |
