# A2A extension: thread tools (v1): ask_agent, part 5

Part 5 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

Annotations: not read-only, not destructive, **not idempotent** (the same call key is, below), open world. A missing or
mistyped argument or an unknown member is `-32602` like any invalid argument.

### Result

As `structuredContent` and as the same JSON in one text content:

```json
{"ask": 2, "agent": "mock-browser", "state": "completed",
 "text": "Pictures: …", "artifacts": [{"name": "pitch.png", "uri": "…", "mimeType": "image/png"}]}
```

| Member | Meaning |
|---|---|
| `ask` | The number of the ask in the job, from 1 |
| `agent` | The `agentId` asked |
| `state` | `completed`, `input_required`, `auth_required`, `failed`, `rejected`, `canceled` or `timed_out` |
| `text` | The asked agent's last words, at most 64 KiB, **untrusted text** in the asker's model |
| `artifacts` | At most 20 `{name, uri?, mimeType?}`; a file is a reference to the thread's artifact store ([ADR 0032](../../architecture/09-architecture-decisions.md)), never its bytes |
| `question` | With `input_required` or `auth_required`: what the asked agent asks. Asking the same agent again **continues that task** with the answer, unless `form` is true |

Next: [part 6](ask-agent-6.md).
