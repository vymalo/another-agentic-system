# The orchestrator's configuration file: agents (7 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `models.endpoints.<name>.baseUrl` | `http(s)` URL up to, not including, `/responses`: the model gateway (`/openai/v1`; each call is signed in process with the orchestrator's own leaf, see [`leaf`](leaf.md#leaf)), as text or read from `{ env: NAME }` or `{ file: PATH }` (checked after it is read); a name is a slug (`a-z`, `0-9`, `-`, 1 to 32 characters) | `ORCH_MODEL_BASE_URL` (endpoint `default`) | now: **several endpoints** |
| `models.endpoints.<name>.apiKey` | **removed** (ADR 0123): the orchestrator holds no model key | `ORCH_MODEL_API_KEY` is refused at load | removed. A configuration that still names it, or the variable, is exit 78 with a message that says so |
| `models.endpoints.<name>.timeoutSecs` | ≥ 1, `20`; the longest one try of a task at this endpoint may take | `ORCH_MODEL_TIMEOUT_SECS` (endpoint `default`) | now |
