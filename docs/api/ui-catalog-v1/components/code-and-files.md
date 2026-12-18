# Version 6: code and files

Version 6 adds the components for code, a change, a run or a pull request, in four groups. An agent uses them only when the thread's catalog is version 6 or higher. A heavy component (`Code`, `Diff`, `Terminal`, `Table`, `Chart`, `Gallery`, `Video`, `Audio`, `FileCard`) is drawn once: a second reference in one surface is refused (rule `expansion`). Every string is the agent's and is drawn as text. Naming one of these in the basic catalog is refused (rule `catalog`).

Group 1 sends nothing, holds no state and fetches nothing, except a `FileCard`'s download.

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Code` | `code` (required), `title`, `filename`, `language` | code 20,000; title 120; filename 200; language 40 | a monospace block with title, file name and **Copy code**; no highlighting |
| `Diff` | `diff` (required), `title` | diff 20,000; title 120 | unified-diff lines: file header and hunk muted, added or removed lines tinted with their sign and, for a screen reader, "Added:" or "Removed:" |
| `FileCard` | `artifact` (required: the `sha256`) | 64 lower-case hex | the file's name, size and type, and the download of the thread's file cards |
