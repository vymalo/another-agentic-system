# Every key: suggestions, ui, catalog

| Key | Type, default | Meaning |
|---|---|---|
| `tasks.suggestions.endpoint`, `.model`, `.system`, `.maxTokens`, `.language` | as the title's; `maxTokens` 1 to 512, `200`; default "Offer up to three short next things the person could say or ask, one per line." | Asked after a job's final answer (`done` or `blocked`), at most once per job, from the **last exchange only**. At most 3 suggestions of at most 80 characters (fixed by the core), logged as one `thread_suggested`. They **fill the message box and never send** (ADR 0013 rule 7). A fork inherits none |
| `tasks.turnSummary`, `tasks.stepLabel` | names kept for later tasks | reserved, refused |
