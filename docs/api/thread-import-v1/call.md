# Thread import: the call

Part of [thread import](../thread-import-v1.md).

```
POST /rpc/procedure.importThread   { agentId, title?, data, mediaType?, filename? }
```

`data` is the file's bytes, so send the call as CBOR. `mediaType` and `filename` are hints and are not read.

| Part | Rule |
|---|---|
| `agentId` | An agent the person may use; any other name is `400`. |
| `title` | Optional; up to 200 characters, one line. Else the file's, else `Imported conversation`. |
| permission | `thread.write` and `agent.invoke` for the agent. The kill switch and sign-up gate apply as for a new thread. |
| format | `format` is `another-agentic-system/thread-export` and `version` is `1`, else `400`. |

A file with no message, one that is not JSON and one of another format are `400`; nothing is made.

The answer, `ImportedThread`:

```json
{"threadId": "…", "turns": 12, "omitted": 0, "cut": 0, "truncated": false}
```

`truncated` is `true` when the file says its log was cut short at export.

## Client recipe

1. Refuse a file over 4 MiB before sending it.
2. Call `importThread` with the bytes and the chosen agent.
3. Open the thread. Each turn is a message with `imported: true` in the metadata of its `TEXT_MESSAGE_START`, ids `imported-<seq>-<n>`.
4. Say `omitted` and `cut` when above zero.

Tests: `orchestrator/crates/api/tests/thread_import.rs` (the route) and `orchestrator/crates/e2e/tests/followup.rs` (a real export). Proved on local stores and the mock server; no real agent or browser ran.
