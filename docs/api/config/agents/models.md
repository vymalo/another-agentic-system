# Every key: models

| Key | Type, default | Replaces |
|---|---|---|
| `models.endpoints.<name>.baseUrl` | `http(s)` URL up to, not including, `/responses`: the model gateway (`/openai/v1`; each call is signed in process with the orchestrator's [leaf](leaf.md)), as text or `{ env }` / `{ file }` (checked after it is read). A name is a slug (`a-z`, `0-9`, `-`, 1 to 32 characters) | `ORCH_MODEL_BASE_URL` (endpoint `default`) |
| `models.endpoints.<name>.apiKey` | **removed** ([ADR 0123](../../../architecture/09-architecture-decisions.md)): the orchestrator holds no model key. A configuration that still names it, or the variable, is exit 78 | `ORCH_MODEL_API_KEY` is refused |
| `models.endpoints.<name>.timeoutSecs` | ≥ 1, `20`; the longest one try of a task at this endpoint | `ORCH_MODEL_TIMEOUT_SECS` (endpoint `default`) |
| `models.endpoints.<name>.reasoningEffort` | `none`, `minimal`, `low`, `medium`, `high`, `xhigh` or `max`; absent | none |

`reasoningEffort` is sent as `reasoning.effort` on every call to the endpoint. Absent: the call has no `reasoning` member and the model's default applies. `none` suits a model that thinks unless told not to: a title has 32 tokens, which a thinking model spends before it writes a word. The gateway refuses a level its catalogue entry for the model does not list. An image older than this key refuses it (exit 78), so write it only for an image that reads it.
