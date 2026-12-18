# Thread tools: errors of a relayed call

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

| Situation | The agent gets | Step |
|---|---|---|
| The name is not on the endpoint (unknown, detached, left out by the allow-list or agent filter) | JSON-RPC `-32602` | none |
| The caller's task is over (thread terminal, job not the token's, ask finished) | `isError: true`, "this task is over" | none |
| The server cannot be reached, or the connection times out | `isError`: "the MCP server '<name>' could not be reached; the call did not run" | `failed` |
| No answer within the server's timeout | `isError`: "no answer within N s; it may still be running on the server" | `failed` |
| The server answers 401 or 403 | `isError`: "the MCP server refused the orchestrator's credentials" (and a warning in the operator's log) | `failed` |
| A JSON-RPC error | `isError` with its message, at most 1 KiB | `failed` |
| The result has `isError: true` | Passed through | `failed`, `detail` its first line |
| The result is over 256 KiB | The content cut, a note appended | `completed` |
| The agent cancels or drops the connection | The upstream call is dropped | `canceled` |

A server the deployment no longer lists, or whose credentials were rotated, fails like these rows: the thread keeps the attachment, and the failure names the server, never a credential.
