# The orchestrator's configuration file: agents (8 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `models.endpoints.<name>.reasoningEffort` | `none`, `minimal`, `low`, `medium`, `high`, `xhigh` or `max`; absent by default | — | now. Sent as `reasoning.effort` on every call to the endpoint. Absent: the call has no `reasoning` member and the model's own default applies. `none` is for a model that thinks unless told not to: a title has 32 tokens, which a thinking model spends before it writes a word. The gateway refuses a level its catalogue entry for the model does not list. An image older than this key refuses it (exit 78), so write it only for an image that reads it |
| `tasks.title.endpoint` | an endpoint name (required with `tasks.title`) | — (`default` when `ORCH_TITLE_MODEL` is used) | now. A name that is not in `models.endpoints` is exit 78. Each call carries the person's signed prompt of the thread's latest message (`Prompt-User-Signature`, `Prompt-Binding`); a thread with none makes no call ([model-injector.md](../../model-injector.md), "The orchestrator's own calls") |
| `tasks.title.model` | the model's name at the endpoint (required with `tasks.title`) | `ORCH_TITLE_MODEL` | now. **No `tasks.title`, no title model: titles are off**, as with `ORCH_TITLE_MODEL` unset |
