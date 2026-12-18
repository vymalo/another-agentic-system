# API contracts: threads and messages

[Status icons](README.md#status-icons).

::: in-depth Every contract page: what it is, and its status

| Page | What it is | Status |
|---|---|---|
| [message-text-v1](message-text-v1.md) | What the text of an agent's answer may contain and how any client draws it | Contract written 2026-11-14 |
| [message-parts-v1](message-parts-v1.md) | Data and file ids on a run | ⚠️ partial |
| [file-refs-v1](file-refs-v1.md) | A person's data parts and files by id on a message and a steer | ⚠️ partial |
| [mentions-v1](mentions-v1.md) | Agents mentioned in a message as structured references | ✅ built |
| [steer-v1](steer-v1.md) | A message to a task that is running, read at the agent's next step (ADR 0036) | ✅ built |
| [text-stream-v1](text-stream-v1.md) | An agent's reply streamed as it is written, relayed live and logged once (A2A extension `text-stream/v1`) | ✅ built |
| [thread-markdown-v1](thread-markdown-v1.md) | A thread as one Markdown file, from the data of Export JSON and nothing else | 🧪 experimental |
| [thread-import-v1](thread-import-v1.md) | Continue a conversation from an export file | ⚠️ partial |
| [thread-search-v1](thread-search-v1.md) | Searching a person's own threads, for any client (ADR 0068) | 🧪 experimental |
| [history](history.md) | Thread history pages (ADR 0059) | **Built 2026-10-09** |
| [notifications-v1](notifications-v1.md) | Push notifications of a person's runs, for any client (ADR 0077) | 🚧 planned |
| [windows-v1](windows-v1.md) | A view onto something a run produces (ADR 0092) | 🚧 planned |

:::
