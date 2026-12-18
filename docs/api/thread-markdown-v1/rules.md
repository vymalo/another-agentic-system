# Thread as Markdown: rules for the document

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

A client MUST write:

| Part | Rule |
|---|---|
| Front matter | Between `---` lines, the members `format`, `version`, `title`, `description`, `agent`, `thread`, `exported`, in that order (`description` only when the thread has one). `format` is `another-agentic-system/thread-markdown` and `version` is `1`. `title`, `description`, `agent` and `thread` are JSON strings (valid YAML). The first two have whitespace runs collapsed to one space and ends trimmed. Non-ASCII is written as is, never as `\u` escapes. |
| `exported` | The document's `exportedAt` in UTC, ISO 8601, to the second, ending in `Z`. The fraction is cut, never rounded. Never the client's own clock. |
| The thread's id | It is in the file so the person can find the chat again and tell two exports apart. It is not a capability. The share link and its nonce are never written. |
| Title | `# <title>` on one line, a [short string](escaping.md). `# Untitled chat` when empty. |

Next: [sections and headings](rules-sections.md), [an agent's turn](rules-turn.md), [files and artifacts](rules-files.md), [interfaces](rules-interfaces.md), [forks and errors](rules-forks.md).
