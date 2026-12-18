# State: `STATE_SNAPSHOT.snapshot`

| Key | Shape |
|---|---|
| `thread` | `{state: "queued" \| "working" \| "verifying" \| "blocked" \| "idle" \| "done" \| "failed" \| "cancelled", title, description?, target: {agentId, release?}, tools?, jobNumber?, forkedFrom?, uiCatalog?, deferredUntil?}`. `jobNumber` is present from job 2 on (ADR 0020). `deferredUntil` (RFC 3339) is present while the thread is `queued` and a limit defers its run to that time ([limits](../../limits.md)); it is gone once the agent works |
| `thread.tools` | Only when MCP servers are attached (ADR 0024): the ids, sorted, at most 16; the same array as `Thread.tools` ([attaching](../thread/mcp-servers.md)) |
| `thread.forkedFrom` | Only on a fork, from its `thread_forked` on (ADR 0029): `{threadId, seq, kind}`, the thread it was cut from, the last event copied and `fork` or `edit` (= `Thread.forkedFrom`, [forks](../thread/fork-state.md)) |
| `thread.uiCatalog` | Only when the thread recorded a UI catalog (ADR 0023): `{catalogId, version, digest}` of the current one, the highest version recorded. A screen compares it with its own to decide whether to send its catalog |
| `job` | Only when the gate requires something: `{number?, attempt, maxAttempts, gate: ["agent_checks", …], sha?}`. `number` is the thread's job (from job 2); `attempt` is the one the agent is on in **this job**, from 1; `gate` the sources that must pass; `sha` the commit pushed in this attempt. The same as `Thread.job` |
| Interrupt `responseSchema` | `{type:"object", required:["text"], properties:{text:{type:"string"}}}` |
