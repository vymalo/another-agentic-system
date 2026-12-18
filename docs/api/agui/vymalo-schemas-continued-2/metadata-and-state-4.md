# AG-UI binding: vymalo.* schemas (continued) (6 of 11)

[All parts](../vymalo-schemas-continued-2.md)

| Where | Key | Shape |
|---|---|---|
| `STATE_SNAPSHOT.snapshot` | `thread` | `{state: "queued" \| "working" \| "verifying" \| "blocked" \| "idle" \| "done" \| "failed" \| "cancelled", title, description?, target: {agentId, release?}, tools?, jobNumber?, forkedFrom?, uiCatalog?, deferredUntil?}`. `jobNumber` is present from job 2 on (ADR 0020); a thread on its first job has none, as before. `deferredUntil` (RFC 3339) is present while the thread is `queued` and a limit defers its run to that time ([Limits](../../limits.md#a-run-a-limit-holds)); it is gone once the agent works |
| `STATE_SNAPSHOT.snapshot` | `thread.tools` | Only when MCP servers are attached to the thread (ADR 0024): the ids, sorted (at most 16); the same array is `Thread.tools` of the resource API. A thread with none has no member, as before. [Attaching MCP servers](../suggestions/suggestions-3.md#attaching-mcp-servers) |
| `STATE_SNAPSHOT.snapshot` | `thread.forkedFrom` | Only on a thread made by a fork, from its `thread_forked` on (ADR 0029): `{threadId, seq, kind}`, the thread it was cut from, the last event copied and `fork` or `edit`; the same object is `Thread.forkedFrom` of the resource API. A thread that was not forked has no member, as before. [Forks](../forks/forks.md#forks) |
