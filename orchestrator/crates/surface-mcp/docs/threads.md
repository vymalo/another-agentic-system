# Tools that find and read threads

Reference for `search_threads`, `list_threads` and `get_thread` ([ADR 0019](../../../../docs/architecture/09-architecture-decisions.md)). They write nothing. They need `thread.read` and see the token's own person only. A `thread_id` is a `job_id`.

| Tool | Arguments | Result |
|---|---|---|
| `search_threads` | `q`, `limit?`, `cursor?`, `archived?`, `branches?` | The page of [thread search](../../../../docs/api/thread-search-v1.md): `query`, `results`, `next?` |
| `list_threads` | `limit?` (1 to 100, default 50), `before?`, `archived?`, `branches?` | `threads`, as `listThreads` gives them, newest first. `next` is the `before` of the next page, given when the page is full |
| `get_thread` | `thread_id`, `before?`, `limit?` (turns) | `thread`, `messages`, `before?`, `newer` |

`get_thread` reads from the thread's end, cut in the same turns as a [history page](../../../../docs/api/history.md).

- A message has `seq`, `role` (`person` or `agent`), `at` and `text`. Its `seq` is the one a search hit names. The messages are [those search reads](../../../../docs/api/thread-search-v1/searched.md): no steps, reasoning, files or cards.
- A text over 32,768 characters is cut and has `truncated: true`.
- `newer: true` says that events follow this page, such as an answer being written.
- A thread that is another person's, one that does not exist and a malformed id all answer `no such thread`.

```mermaid
sequenceDiagram
  accTitle: Finding and reading a thread over MCP
  accDescr: The client searches, reads the end of a thread, then an earlier page. A foreign thread is not found.
  participant C as MCP client
  participant M as orch-surface-mcp
  participant A as App
  C->>M: search_threads {q}
  M->>A: search as the token's person
  M-->>C: threads, snippets, seq
  C->>M: get_thread {thread_id}
  M->>A: read the log, if it is the person's
  alt not the person's
    M--xC: no such thread
  else theirs
    M-->>C: newest turns, before
  end
  C->>M: get_thread {thread_id, before}
  M-->>C: earlier turns
```

```mermaid
stateDiagram-v2
  accTitle: Reading a thread back
  accDescr: Each page gives a before cursor until the beginning is reached.
  [*] --> End: get_thread
  End --> Earlier: before given
  Earlier --> Earlier: before given
  End --> Beginning: no before
  Earlier --> Beginning: no before
  Beginning --> [*]
```

No word of a query, a snippet or a message is logged. A search over the person's rate, or while the process runs 8 searches, is a tool error that says when to try again.
