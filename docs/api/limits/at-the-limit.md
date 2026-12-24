# Limits: what happens at the limit

Part of [Limits](../limits.md). Every check runs before anything is written and before any agent is asked.

| Resource | Checked | `refuse` | `queue` | `pause` |
|---|---|---|---|---|
| `runsAtOnce` | In the commit that starts the job, under the person's lock. | 429 `over_limit`. | Waits `waitSecs` (default 5) for a slot, then 429. | No. |
| `messages` | Before a message is written, once per run. | 429; `Retry-After` is when the oldest message leaves the window. | No. | The message is accepted; the run starts when the oldest leaves the window. |
| `tokens` | Before work that starts an agent, and at each safe point. | 403 `allowance_spent`; the run stops at the next safe point. | No. | Accepted; the run starts at the next UTC month, and stops once the allowance is spent. |
| `threads` | Before a new thread or a fork is written. | 429. | No. | No. |
| `fileStorage` | Before an uploaded file is kept. | 429. | No. | No. |
| `sandboxCpu`, `sandboxMemory` | [Against the agent's card](sandbox.md). | 429; `Retry-After: 60`. | No. | No. |
| `sandboxTime` | [Before an agent that may run commands is sent anything](sandbox-time.md). | 429; `Retry-After` is the end of the UTC day or month. | No. | No. |

A 429 `over_limit` carries `limit`, `inUse` and `max`. The `limit` names: `runs_at_once`, `messages_per_minute`, `_hour`, `_day`, `tokens_per_month`, `threads`, `file_storage_bytes`, `sandbox_cpu_millis`, `sandbox_memory_bytes`, `sandbox_seconds_per_day`, `sandbox_seconds_per_month`. A job with no room never fails: nothing was written, and the message works once a slot frees.

`pause` defers only a message that starts a run. Some messages cannot wait, so `pause` refuses them as `refuse` does. They are a message to a run already queued or working, a Stop & send, a click on a card and a fork.

A store that cannot answer refuses the person (503 `limits_unavailable`, `Retry-After: 5`). It never lets someone through unchecked.
