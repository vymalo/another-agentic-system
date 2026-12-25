# Tools that read the person's memory

Reference for `memory_scopes` and `memory_search`. They let an MCP client, such as Codex or opencode, read what agents
noted about a person ([memory](../../../../docs/api/memory-v1.md)). They write nothing.

A person makes an [API key](../../../../docs/api/api-keys.md) and picks what it reads. The key's scopes say it:

| Scope of the key | `scope` here | Reads |
|---|---|---|
| `memory.read:person` | `person` | every note of the person |
| `memory.read:agent/<id>` | `agent/<id>` | the notes that agent wrote for them |

A key with only these scopes can do nothing else. A token of `MCP_TOKENS_FILE` reads no memory.

| Tool | Arguments | Result |
|---|---|---|
| `memory_scopes` | none | `scopes`: a list, empty for a key that reads none |
| `memory_search` | `q?` (at most 200 characters), `scope?`, `limit?` (1 to 100, default 20), `offset?` | `entries`, newest first, and `next?`, the `offset` of the next page |

- An entry has `id`, `kind` (`note`), `text`, `learned_by` (an agent, or `person`) and `at`.
- Every word of `q` must be in the text, whatever its case. Without `q`, every entry matches.
- Without `scope`, all the key's scopes are read. A scope the key does not hold is refused.
- A deployment with no `memory` section answers `memory is not on in this deployment`.
- No word of a query or an entry is logged.

```mermaid
sequenceDiagram
  accTitle: Searching memory over MCP
  accDescr: The key is checked at each call, then its scopes, then the person's notes are read.
  participant C as MCP client
  participant M as orch-surface-mcp
  participant A as App
  C->>M: memory_search {q, scope}, Bearer ak_…
  M->>A: which key is this?
  alt revoked, expired or unknown
    M--xC: 401
  else a scope the key does not hold
    M--xC: not permitted
  else
    M->>A: the maker's notes in those scopes
    M-->>C: entries, next
  end
```

```mermaid
stateDiagram-v2
  accTitle: The life of a key that reads memory
  accDescr: A key works until it is revoked or expires, and its scopes never change.
  [*] --> Working: the person makes it and picks its scopes
  Working --> Working: a call, checked again each time
  Working --> Refused: revoked
  Working --> Refused: expired
  Refused --> [*]
```
