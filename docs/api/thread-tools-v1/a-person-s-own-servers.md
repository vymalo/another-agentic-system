# A2A extension: thread tools (v1): A person's own servers

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## Attached servers and the relay (slice 8) (continued)

### A person's own servers

*Built 2026-10-15 ([ADR 0046](../../architecture/09-architecture-decisions.md), decisions
4 and 5, slice 5a).* With `userToolServers.enabled`, the relay also serves the servers a person added themselves
(`POST /api/user-tool-servers`, [`chat.cstack`](../../../orchestrator/schema/chat.cstack)). Everything above holds for them except what this section
changes, and each change is about trust: the URL is a stranger's, and the orchestrator calls it with the person's credential.

**What is attached, and by whom.** A person's server has an id of the form `u-` and ten letters or digits, and is attached
with `PUT /api/threads/{threadId}/tools` (or `vymalo.tools` at creation) like any other. It is accepted when **the thread's
owner owns it** and it is `ready` (the status the picker shows: connected, permitted, and not refused by today's egress
lists), else a **422**: with the `code` `tool_server_needs_auth` when the person has something to do (no key or
authorization yet, an ended one, a disconnection) and `tool_server_unavailable` when a cause outside them has to clear (the
permission `tools.user.add` taken away, the egress lists, a deployment that keeps no credentials); a server that is not the
owner's, one that does not exist, a malformed id and a deployment with the feature off are the same 422 with no code and the
sentence of an unknown id, so the answer does not say whether somebody else has a server by that id. Attaching asks the
credential broker for nothing. The 16 per thread count both kinds; a person's server has no `agents` list, so no agent is
excluded; a server the thread has already is not checked again. **A fork carries the servers its new owner owns** (having the
definition, ready or not) **and detaches the rest** in its own first events.

**On the endpoint.** For each of the thread owner's servers attached to the thread:

- **`tools/list`.** The definition is read, a **fresh lease** is taken from the broker, and the server is listed through a
  client that judges every connection. Tools are named `<id>__<tool>` as above, with these differences: the tool's
  `annotations` are **dropped** (a stranger's hints are not believed), its `description` is cut at **2 KiB** and its `title`
  at **256 bytes**, it has no `icons`, and `timeoutSecs` is 65 (60 s, the call's bound, plus the margin of 5; a person cannot
  set it yet). **A stranger's listing is bounded**: the client reads at most 10 pages and 200 tools and at most 4 MiB of any
  one response; a tool whose input schema is over 64 KiB of JSON, one named with the credential it was lent and every tool past
  the 200th are left out, and an output schema over 64 KiB is dropped (the log says how many, never which). A server that
  cannot be used is left out and logged by id and reason, never silently: see the table.
- **A place first.** At most **4** requests at once go to one person's servers and **16** in the whole process; a request waits
  up to **10 s** for its place and is `busy` after. The place is taken **before the lease**, so a request that waits holds no
  credential. (Why: a stranger's server holds a connection and up to 4 MiB of buffered answer as long as it likes, and a lookup
  that never answers pins a thread of the blocking pool that cannot be cancelled. The numbers are constants a deployment
  cannot set yet.)
- **`tools/call`.** The lease is taken again, for this one call, and **nothing is cached**: not in the relay, not between a list
  and a call. **The lease and the URL are of one revision**: the definition is read again after the lease, and if the person
  edited the server in between the lease is dropped and the whole is done once more on the new definition; if it moves again
  the call is not made ("could not be had now"). A lease shorter than 8 bytes is not lent. A `bearer` or `oauth2` lease is sent as `Authorization: Bearer <token>`; an `api_key` lease in the header the
  person named, with the value as it is; a server of the kind `none` is connected to with no credential and the broker is
  not asked. The call is **one step** as above, with `icon: "mcp-server:<u-id>"` (the web draws a person's server, which
  supplies no icon, as the glyph of a tool).
- **Re-checked at each call:** that the server is still attached to the thread, that its owner still owns it, and that the
  feature is still on. A server detached or deleted after the agent listed its tools is not on the endpoint any more
  (`-32602`, no step, no lease). The relay has the owner's identity from the thread and not their roles, so it cannot see a
  revoked `tools.user.add`; **the application does**: the next message, steer, stop & send, UI action or fork of an owner who no
  longer holds the permission takes their own servers off the thread **in the same commit**, before the message (a
  `tools_detached` event), so the job reads a set without them and this check then refuses the call. A job that is already
  running keeps its servers until it ends, and a job the system starts (a CI report, the verifier, a timer) uses the set the
  person's last message left. `userToolServers.enabled: false` stops every call at once.

| Situation | `tools/list` | The agent gets from `tools/call` | Step | The definition |
|---|---|---|---|---|
| The credential ended, was never given, or the server is not `connected` (`NeedsReauth` from the broker, state `added`, `needs_reauth` or `revoked`) | left out | `isError`: "the MCP server needs the person to sign in again" | `failed`, `detail` the same | state becomes `needs_reauth` when the broker said so |
| The server answers **401**, or **403 with a `WWW-Authenticate` challenge** (`insufficient_scope`, a step-up), to a server of a kind that holds a credential | left out | `isError`: the same sentence | `failed` | state becomes `needs_reauth` (a definition changed since is left as it is) |
| The server answers **403 with no challenge**, or **401 to a server added with no credential** (kind `none`) | left out | `isError`: "the MCP server '<name>' refused the call; the call did not run", or "... wants credentials and was added with none; ..." | `failed` | **unchanged**: no sign-in of the person's would change it |
| There is no place within 10 s (4 requests of the person, or 16 in the process, are in flight) | left out | `isError`: "the MCP server '<name>' is busy; the call did not run, try again" | `failed` | unchanged |
| The broker or the secret store is down, or the definitions cannot be read, or this deployment keeps no credentials | left out | `isError`: "the credential for the MCP server '<name>' could not be had now; the call did not run" (the id stands for the name when the definition is what cannot be read) | `failed` | unchanged |
| The egress guard refuses the server: today's lists, a refusal of the broker's own fetch, or **the address the name resolved to at the connection** | left out | `isError`: "the MCP server '<name>' is not reachable from here; the call did not run" (the same words for every rule) | `failed` | unchanged |
| The server was deleted between the read and the lease | left out | `isError`: "the MCP server '<name>' is no longer there; the call did not run" | `failed` | |
| Detached, deleted, not the owner's, the feature off, or a relay with no client for them | not listed | JSON-RPC `-32602` | none | |
| Anything else the server does (unreachable, no answer in time, a JSON-RPC error, `isError`, over 256 KiB, a call the agent drops) | | the rows of the table above | | |

None of the sentences holds a URL, an address, a rule or a secret. **What a server says in its answer is its own words, with
the credential it was lent taken out**: a server that echoes what it was sent (a tool that returns the request's headers, an
error that quotes the bad token) has the exact value of each secret replaced by `[redacted]` in a result's content and
structured part, in the message of a JSON-RPC error, and in a listed tool's title, description and schemas, before the words
reach the step (and so the log, the export and the AG-UI stream), the agent and the operator's log line. Only the exact value
and only a value of 8 bytes or more (a shorter one would redact ordinary words): a server that encodes the credential first
is not caught. The `rmcp` library logs what it receives (the server's own `instructions` at `info`, every message at
`debug` and `trace`) and the URL of a request that failed (at `warn` and `error`), which is not the relay's to scrub, so
**the orchestrator switches the library off**: `rmcp=off` is the default filter and is added to a `RUST_LOG` that does not name
`rmcp` (the chart's `RUST_LOG=info` runs as `info,rmcp=off`), and the client of a person's servers takes the URL and the
server's body out of its errors besides. An operator who names `rmcp` (`RUST_LOG=info,rmcp=info`) gets the library's lines, and
with them what a stranger's server said, the lent bearer included if it chose to say it back.

```mermaid
sequenceDiagram
  accTitle: Interaction: a person's own servers
  accDescr: A sequence diagram, between Agent, Relay (RelayTools), Definitions, Credential broker, Guarded client, The person's server, Event log.
  autonumber
  participant A as Agent
  participant R as Relay (RelayTools)
  participant D as Definitions
  participant B as Credential broker
  participant C as Guarded client
  participant S as The person's server
  participant L as Event log

  A->>R: tools/call u-…__search {query}
  R->>R: mode() first, then: attached? owned by the owner?
  R->>D: get(owner, server)
  R->>L: step running (icon mcp-server:u-…, input)
  R->>R: a place among the requests in flight (4 a person, 16 in all, 10 s)
  R->>R: connected? today's egress lists?
  R->>B: lease(owner, server)
  B-->>R: Bearer token, or a header and its value (fresh, short)
  R->>D: get(owner, server) again: the revision the lease was made for?
  R->>C: call_tool(endpoint with the lease)
  C->>C: check_url, the address the name resolved to, the peer address of the connection
  C->>S: the request with the credential (no redirect followed, at most 4 MiB read back)
  alt the server answers 401, or 403 with a challenge, and the kind holds a credential
    S-->>C: Unauthenticated
    R->>D: set_state(needs_reauth) on the revision the endpoint was made from
    R->>L: step failed
    R-->>A: isError "the MCP server needs the person to sign in again"
  else the server answers 403 with no challenge
    S-->>C: Forbidden
    R->>L: step failed (no state changes)
    R-->>A: isError "the MCP server '<name>' refused the call, the call did not run"
  else it answers
    S-->>R: result
    R->>L: step completed (output, cut to 8 KiB)
    R-->>A: the whole result
  end
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: a person's own servers
  accDescr: A state diagram with 10 states: Read, NotOnEndpoint, NeedsSignIn, Busy, NotReachable, Lease, CouldNotBeHad, Connect, Refused, Served.
  [*] --> Read: tools/list or tools/call
  Read --> NotOnEndpoint: no definition for the owner, the feature off, or detached
  Read --> NeedsSignIn: state is not connected
  Read --> Busy: no place within 10 s
  Read --> NotReachable: today's egress lists refuse it
  Read --> Lease: connected
  Lease --> NeedsSignIn: the broker says the credential ended
  Lease --> CouldNotBeHad: the broker or its store is down, or the definition moved twice
  Lease --> NotReachable: the broker's own fetch was refused by the guard
  Lease --> Read: the definition moved while the credential was leased (once)
  Lease --> Connect: a fresh lease, for the revision the URL was read from
  Connect --> NotReachable: the guard refuses the address at the connection
  Connect --> NeedsSignIn: the server answers 401, or 403 with a challenge
  Connect --> Refused: the server answers 403 with no challenge
  Connect --> Served: the server answers
  NotOnEndpoint --> [*]: -32602, no step
  Busy --> [*]: left out, or a failed step
  Refused --> [*]: left out, or a failed step, no state changes
  NeedsSignIn --> [*]: left out, or a failed step
  NotReachable --> [*]: left out, or a failed step
  CouldNotBeHad --> [*]: left out, or a failed step
  Served --> [*]: the result, one step
```

**The hint.** The `attached` member of the message tells the servers the deployment lists; it does not tell a person's own
(their tools are in `tools/list`, which is the truth). Whether it should name them is an open point of the ADR.
