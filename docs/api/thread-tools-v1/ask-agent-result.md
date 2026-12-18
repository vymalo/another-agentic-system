# Thread tools: `ask_agent` result

Part of [`ask_agent`](ask-agent.md).

As `structuredContent` and the same JSON as text: `{"ask": 2, "agent": "mock-browser", "state": "completed", "text": "Pictures: …", "artifacts": [{"name": "pitch.png", "uri": "…", "mimeType": "image/png"}]}`

| Member | Meaning |
|---|---|
| `ask` | The ask's number in the job, from 1 |
| `agent` | The `agentId` asked |
| `state` | `completed`, `input_required`, `auth_required`, `failed`, `rejected`, `canceled` or `timed_out` |
| `text` | The asked agent's last words, at most 64 KiB, untrusted text in the asker's model |
| `artifacts` | At most 20 `{name, uri?, mimeType?}`; a file is a reference to the thread's artifact store ([ADR 0032](../../architecture/09-architecture-decisions.md)), never its bytes |
| `question` | With `input_required` or `auth_required`: what the asked agent asks. Asking the same agent again continues that task with the answer, unless `form` is true |
| `form` | `true` when the asked agent showed an interface and then waited (or a claim that re-attached to its task saw it wait, so it cannot know what was drawn). It waits for the person's answer to a form the person cannot see. The ask is over, the task cancelled, and asking that agent again in this job is refused: a model never answers a form |
| `error` | With a failure: the public reason |

`isError` is true unless the state is `completed`, `input_required` or `auth_required`.
