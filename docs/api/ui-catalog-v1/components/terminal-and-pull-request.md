# Version 6: Terminal and PullRequest

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Terminal` | `command` (required), `output`, `exitCode`, `title` | command 2,000; output 20,000; exit code -255 to 255 | the command after `$`, an **Exit 0 · passed** or **Exit 2 · failed** badge, and an output over 12 lines folded behind **Show all N lines** |
| `PullRequest` | `repo`, `number`, `title`, `state` (required), `branch`, `checks`, `url` | repo 200; title 300; branch 200; number 1 to 2,147,483,647; `checks` `passed`, `failed`, `pending` each 0 to 10,000 (all three or none); url 2,048 | repository and number, title as a link (`url`, new tab), `state` (`open`, `merged`, `closed`, `draft`) as word and icon, branch, three check counts |

Two rules JSON Schema cannot say, both the web's: a `FileCard`'s `artifact` must be the `sha256` of a **kept file of this thread** of any kind, else the surface is refused (rule `artifact`); a `PullRequest`'s `url` must be an absolute `http` or `https` URL with no user information (ADR 0013, rule `url`), checked by the walk of the surface.

The JSON is in [`version-6-code-and-files.json`](../../examples/ui-catalog/v1/version-6-code-and-files.json).
