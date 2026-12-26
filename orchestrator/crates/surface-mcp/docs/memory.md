# Tools that read the person's memory

Reference for `memory_scopes` and `memory_search`. They let an MCP client, such as Codex or opencode, read what agents
noted about a person ([memory](../../../../docs/api/memory-v1.md)) and what they learned
([lessons](../../../../docs/api/memory-v1/lessons.md)). They write nothing.

A person makes an [API key](../../../../docs/api/api-keys.md) and picks what it reads. The key's scopes say it:

| Scope of the key | `scope` here | Reads |
|---|---|---|
| `memory.read:person` | `person` | every note of the person, and what every agent learned with them |
| `memory.read:agent/<id>` | `agent/<id>` | the notes that agent wrote for them, and what it learned with them |
| `memory.read:project/<id>` | `project/<id>` | what the agents of a shared project learned in it |
| `memory.read:thread/<id>` | `thread/<id>` | what was noted and learned in one chat |

An id is a UUID in lower case, with its hyphens. `person` holds nothing of a project. Each search checks again that the
person reads the place. A project they left is refused when `scope` names it, and left out otherwise.

A key with only these scopes can do nothing else. A token of `MCP_TOKENS_FILE` reads no memory.

| Tool | Arguments | Result |
|---|---|---|
| `memory_scopes` | none | `scopes`: a list, empty for a key that reads none |
| `memory_search` | `q?` (at most 200 characters), `scope?`, `limit?` (1 to 100, default 20), `offset?` | `entries`, newest first, `complete`, `unanswered?`, and `next?`, the `offset` of the next page |

- A note has `id`, `kind` (`note`), `text`, `learned_by` (an agent, or `person`) and `at`.
- A lesson has `id`, `kind` (`lesson`), `text` (what to do), `about` (what goes wrong without it), `why?`, `project_id?`
  and `at`, when it last changed.
- `complete` is `false` when a lesson may be missing. `unanswered` names the agents that did not answer. Search again later.
- Every word of `q` must be in the text, or in the `about` or `why` of a lesson, whatever its case. Without `q`, every entry matches.
- Without `scope`, all the key's scopes are read. A scope the key does not hold is refused.
- A deployment with no `memory` section answers `memory is not on in this deployment`.
- No word of a query or an entry is logged.

```mermaid
sequenceDiagram
  accTitle: Searching memory over MCP
  accDescr: The key is checked at each call, then its scopes, then the person's notes are read and the agents are asked.
  participant C as MCP client
  participant M as orch-surface-mcp
  participant A as App
  participant G as Agents
  C->>M: memory_search {q, scope}, Bearer ak_…
  M->>A: which key is this?
  alt revoked, expired or unknown
    M--xC: 401
  else a scope the key does not hold
    M--xC: not permitted
  else
    M->>A: the maker's notes and lessons in those scopes
    A->>G: memory/v1 list, signed as the maker
    alt an agent does not answer
      G--xA: named in unanswered
    else
      G-->>A: its lessons
    end
    M-->>C: entries, complete, next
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
