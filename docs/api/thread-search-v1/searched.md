# What is searched

Vectors: [`queries/`](../examples/thread-search/queries/).

| Document | Searched | Never searched |
|---|---|---|
| title | always | |
| description | when the thread has one (an empty one is none) | |
| a person's message | the `text` of every `user_message` | attached files |
| an agent's message | the `text` of a **final** `agent_message` (`final: true`) whose `purpose` is not `working` | partial messages, working text, reasoning, steps, tool results, surfaces, plans, form answers, file names, usage, checks, shares |

A final `agent_message` **replaces** earlier ones of the thread with the same `messageId`: only the last is searched. It is not searched at all if it is working text. [Thread markdown](../thread-markdown-v1.md) uses the same rule. A person's messages are never replaced. A message with `final: false` is ignored: not searched, and it replaces nothing.

## Forks and branches

A fork's log starts with its parent's events up to the cut ([ADR 0029](../../architecture/09-architecture-decisions.md)), those with `seq` up to `copiedThrough`.

- **While the parent exists** (`forkedFrom.threadId` is set) the copied events give **no message hit**: the parent shows them. Once it is deleted they are the fork's own words.
- A fork's own title, description and events always count.
- A final message of the fork with the `messageId` of a copied one replaces it as in any log. The copy is then searched by nobody but the parent.

A thread made by editing a message is a **branch**, searched only when the request says `branches: include`, as in `listThreads`.
