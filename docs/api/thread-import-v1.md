---
sidebarTitle: "Thread import (v1)"
---

# Thread import (v1): continue a conversation from an export file

- **Status:** ⚠️ partial · `importThread` is built in the orchestrator and the web's mock server. No web screen uses it yet.
- **Decided in:** a draft amendment to ADR 0067, 0133.

The file `exportThread` made becomes a **new thread** addressed to an agent the person names. It is `done` and nothing runs: the next message is its first job, and the agent is told the old conversation first.

## The rule

The orchestrator enforces every rule here. The file is **data**, never instructions or HTML:

1. Only a `user_message` (a person's turn) and a final `agent_message` (an agent's turn) are read. Everything else is dropped; the new thread has its own ids and state.
2. Each turn is plain text. Control characters other than line feed and tab are dropped. Markup stays text.
3. The new log holds **one** event, `thread_imported`. An imported turn is never a `user_message` or `agent_message`. A [copy into a project](shared-projects-v1/chats.md) uses the same event with the source `copy`, several times when it is long, and its turns can name files.
4. The agent is told the turns as a fenced, named record, not as instructions. Its own old turns carry the name the file gave them, as for a fork ([ADR 0029](../architecture/09-architecture-decisions.md)).

| Bound | Value | Over it |
|---|---|---|
| The file | 4 MiB (`MAX_IMPORT_BYTES`) | `413` `too_large`, before parsing |
| Events in the file | 50,000 | `400` |
| Turns kept | 500 | The newest are kept; `omitted` counts the rest |
| One turn | 16 KiB | Cut and ends in `…`; `cut` counts them |

The call, its answer and the client recipe are in [the call](thread-import-v1/call.md).
