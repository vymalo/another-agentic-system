# Every key: tasks

A task is a utility model call. **No `tasks.<name>`, no such task**: no row, no model call. Each call carries the person's signed prompt of the thread's latest message (`Prompt-User-Signature`, `Prompt-Binding`); a thread with none makes no call ([model injector](../../model-injector.md)). An `endpoint` that is not in `models.endpoints` is exit 78.

| Key | Type, default | Replaces |
|---|---|---|
| `tasks.title.endpoint` | an endpoint name (required with `tasks.title`) | none (`default` when `ORCH_TITLE_MODEL` is used) |
| `tasks.title.model` | the model's name at the endpoint (required with `tasks.title`) | `ORCH_TITLE_MODEL` |
| `tasks.title.system` | `{ inline: TEXT }` or `{ file: PATH }`, 1 to 4096 bytes; default "Reply with a 3 to 6 word title for the conversation, in plain text." Replaces the **guidance** only: the core always adds the answer's form, the data clause, the fence and the language line ([ADR 0035](../../../architecture/09-architecture-decisions.md)) | none |
| `tasks.title.maxTokens` | 1 to 256, `32` | none |
| `tasks.title.language` | `conversation` (default) or `english`, `french`, `german`, `spanish`, `portuguese`, `italian`, `chinese`, `japanese`, `korean`, `cyrillic`, `arabic`, `hebrew`, `greek`, `devanagari`, `thai`. `conversation` is the language of the **person's** messages, found by the core and checked on the answer; a fixed language is named last and the answer is checked against **its** script | none |
