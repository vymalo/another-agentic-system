# Thread as Markdown: sections and headings

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

| Part | Rule |
|---|---|
| Sections | One `##` section per turn, in the log's order. Every person event opens its own section (`user_message`, form answer, action on an interface), so two messages in a row are two sections. An agent's turn is everything between two person events, or a fork marker, and the end. |
| Person's heading | `## *Person*`. |
| Agent's heading | `## <name>`, a short string with every `*` escaped (`\*`), so no agent name can equal the person's heading. The name is the `actor.name` of the turn's first agent event, else the thread's `target.agentId`, else `agent`. |
| A person's message | The `text` of the `user_message` as a block quote. `*Empty message.*` when it has none. |
| Everything else | Checks, CI, reworks, usage, tools, asks, titles and shares are not written. |
| File name | `thread-<id>.md`, the id with anything but letters, digits and hyphens dropped. Media type `text/markdown;charset=utf-8`. |

The file is LF only, separates blocks with exactly one blank line, and ends with one newline.
