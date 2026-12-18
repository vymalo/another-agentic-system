# A2A extension: thread tools (v1): Attached servers and the relay (slice 8): Errors of a call

Part 14 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

### Errors of a call

| Situation | The agent gets | Step |
|---|---|---|
| The name is not on the endpoint: unknown, detached, left out by the allow-list or the agent filter | JSON-RPC `-32602` (unknown tool) | none |
| The caller's task is over (the thread is terminal, the job is not the token's, the ask finished) | a result with `isError: true`, "this task is over" | none |
| The server cannot be reached, or the connection times out | `isError`: "the MCP server '<name>' could not be reached; the call did not run" | `failed` |
| No answer within the server's timeout | `isError`: "no answer within N s; it may still be running on the server" | `failed` |
| The server answers 401 or 403 (a 403 with no challenge is told apart by the client as `Forbidden`; for the deployment's servers the words are the same) | `isError`: "the MCP server refused the orchestrator's credentials" (and the operator's log has a warning) | `failed` |
| The server answers with a JSON-RPC error | `isError` with its message, at most 1 KiB | `failed` |
| The server's result has `isError: true` | passed through as it is | `failed`, `detail` its first line |

Next: [part 15](attached-servers-and-the-relay-slice-8-15.md).
