---
sidebarTitle: "Thread import (v1)"
---

# Thread import (v1): continue a conversation from an export file

- **Status:** ⚠️ partial · The procedure `importThread` is built in the orchestrator and the web's mock server. No web screen uses it yet: the preview and the choice of conversations come with slice I3 of the [epic](https://github.com/vymalo/another-agentic-system/issues/335).
- **Decided in:** a draft amendment to ADR 0067 (slice I1) and ADR 0133, in the pull request that built it. The owner reconciles it.
- **Used by:** a chat client that lets a person bring back a conversation they exported with `exportThread`.

## What it is

A person gives the file that `exportThread` made. The orchestrator makes a **new thread** from it, addressed to an agent the person names. The thread is `done`. Nothing runs. The person's next message is its first job, and the agent is told the old conversation first.

Only our own export is read. The files of other products come with slice I2.

## The rule

The orchestrator enforces every rule on this page. A client that checks the size or the format is offering, not enforcing.

The file is **data**, never instructions and never HTML:

1. Only two kinds of event are read. A `user_message` is a person's turn. A final `agent_message` is an agent's turn. Every other event, id, tool, share, usage figure and file is dropped. The new thread has ids and a state of its own.
2. Each turn is plain text. Control characters other than a line feed and a tab are dropped. Markup stays text, and a client shows it as it shows any message.
3. The log of the new thread holds **one** event, `thread_imported`. An imported turn is never a `user_message` or an `agent_message`.
4. The agent is told the turns as a record, fenced and named, not as instructions. A turn an agent said is labelled with the name the file gave it, so the agent that continues does not take it for its own words. This is the text that a fork's agent is told ([ADR 0029](../architecture/09-architecture-decisions.md)).

| Bound | Value | Over it |
|---|---|---|
| The file | 4 MiB (`MAX_IMPORT_BYTES`) | `413`, code `too_large`, before the file is parsed |
| Events in the file | 50,000 | `400` |
| Turns kept | 500 | The newest 500 are kept; `omitted` says how many older turns were left out |
| One turn | 16 KiB | The turn is cut and ends in `…`; `cut` counts them |
| The title | 200 characters | Cut to one line |

## The call

```
POST /rpc/procedure.importThread   { agentId, title?, data: <the file's bytes>, mediaType?, filename? }
```

`data` is a byte string, so send this call as CBOR. `mediaType` and `filename` are hints and are not read.

| Part | Rule |
|---|---|
| `agentId` | An agent the person may use. A name that is not listed is `400`. |
| `title` | Optional. Else the file's own title, else `Imported conversation`. |
| permission | `thread.write` and `agent.invoke` for the agent. The kill switch and the sign-up gate apply as when a thread is made. |
| format | The `format` member is `another-agentic-system/thread-export` and `version` is `1`. Else `400`. |

The answer is `ImportedThread`:

```json
{"threadId": "…", "turns": 12, "omitted": 0, "cut": 0, "truncated": false}
```

`truncated` is `true` when the file said that its log was cut short when it was exported.

A file with no message, a file that is not JSON and a file of another format are `400`. Nothing is made.

## Client recipe

1. Let the person pick a file. Refuse a file over 4 MiB before sending it, to save the upload.
2. Call `importThread` with the file's bytes and the agent the person chose.
3. Open the thread the answer names. Its history shows each turn as a message marked `imported: true` in the metadata of its `TEXT_MESSAGE_START`. The ids are `imported-<seq>-<n>`.
4. Say `omitted` and `cut` when they are above zero.

## Verification

- `orchestrator/crates/core/src/import.rs`: the reader, its bounds and the text the agent is told ([core notes](../../orchestrator/crates/core/import.md), [app notes](../../orchestrator/crates/app/import.md)).
- `orchestrator/crates/api/tests/thread_import.rs`: the route: the log, the refusals, `401`, `403`.
- `orchestrator/crates/e2e/tests/followup.rs`: a real export is imported, and the agent of the next message is told the conversation.
- `orchestrator/crates/agui-projection/tests/import.rs`: the frames.
- `web/mock/imports.test.ts` and `web/mock/server.contract.test.ts`: the mock reads and projects as the orchestrator does.

Proofs are on in-memory and local stores and the web's mock server. No real agent, bucket or browser ran.
