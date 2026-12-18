# The orchestrator's configuration file: agents (10 of 15)

[All parts](../agents.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `tasks.description.maxChars` | 40 to 500, `300`; the cleaned answer is cut to it at a word | — | now |
| `tasks.description.recompute.minNewMessages` | ≥ 1, `4`; the messages (the person's, and the agent's final words) since the last description before a new one is asked for; fewer is **no model call** | — | now |
| `tasks.suggestions.endpoint`, `.model`, `.system`, `.maxTokens`, `.language` | as the title's; `maxTokens` 1 to 512, `200`; default guidance: "Offer up to three short next things the person could say or ask, one per line." | — | now. **No `tasks.suggestions`, no suggestions**: no row, no model call. Asked for after a job's final answer (`done` or `blocked`), at most once per job, from the **last exchange only**; the answer is at most 3 suggestions of at most 80 characters each (the core's fixed form, not a setting), logged as one `thread_suggested`, and they **fill the message box and never send** (ADR 0013, rule 7). A fork inherits none |
| `tasks.turnSummary`, `tasks.stepLabel` | names kept for later tasks | — | reserved, no PR yet: refused |
