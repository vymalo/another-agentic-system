# Every key: the description task

| Key | Type, default | Replaces |
|---|---|---|
| `tasks.description.endpoint`, `.model`, `.system`, `.maxTokens`, `.language` | as the title's; `maxTokens` 1 to 1024, `160`; default "Describe in one or two sentences what the conversation is about now: what the person wants and where it stands." | none |
| `tasks.description.maxChars` | 40 to 500, `300`; the cleaned answer is cut to it at a word | none |
| `tasks.description.recompute.minNewMessages` | ≥ 1, `4`; messages (the person's and the agent's final words) since the last description before a new one is asked for; fewer is **no model call** | none |
