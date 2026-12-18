# The orchestrator's configuration file: cloudAgents (5 of 8)

[All parts](../cloud-agents.md)

| Field | Rule |
|---|---|
| `name` | 1 to 64 of `a-z`, `0-9` and `-`; no `-` at either end and no `--`; unique in the form. |
| `description` | One line of 1 to 1024 characters: when to use the skill. |
| `text` | The Markdown body, not empty, no control character. |
| `files` | Optional. Text files by path under `references/` or `assets/`, at most 32, at most 4 path segments, no segment that starts with `.`. |
