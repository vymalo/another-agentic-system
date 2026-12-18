# The orchestrator's configuration file: agents (9 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `tasks.title.system` | `{ inline: TEXT }` or `{ file: PATH }`, 1 to 4096 bytes; default: the core's guidance ("Reply with a 3 to 6 word title for the conversation, in plain text.") | — | now. Replaces the **guidance** only: the core always adds the form of the answer, the data clause, the fence and the language line ([ADR 0035](../../../architecture/09-architecture-decisions.md)) |
| `tasks.title.maxTokens` | 1 to 256, `32` | — | now |
| `tasks.title.language` | `conversation` (default) or `english`, `french`, `german`, `spanish`, `portuguese`, `italian`, `chinese`, `japanese`, `korean`, `cyrillic`, `arabic`, `hebrew`, `greek`, `devanagari`, `thai` | — | now. `conversation`: the language of the **person's** messages, found by the core and checked on the answer; a fixed language is named last and the answer is checked against **its** script |
| `tasks.description.endpoint`, `.model`, `.system`, `.maxTokens`, `.language` | as the title's; `maxTokens` 1 to 1024, `160`; default guidance: "Describe in one or two sentences what the conversation is about now: what the person wants and where it stands." | — | now. **No `tasks.description`, no descriptions**: no row, no model call |
