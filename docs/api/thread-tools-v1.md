# A2A extension: thread tools (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/thread-tools/v1`
- **Status:** ✅ built · **every tool this page defines is built on the orchestrator's side** ([the tools](thread-tools-v1/the-tools.md#the-tools)). Accepted on the owner's
  delegation; the owner may revisit anything here. **Built 2026-10-01 (MVP slice 3):** `orch-thread-token` (the token, with the known-answer vectors
  below), `orch-surface-thread-tools` (the route, the guard, `get_ui_catalog`, the seam for later tools), the binary's
  `thread-tools` surface and `THREAD_TOOLS_*` settings, and the grant in the A2A message (the adapter mints at send
  time, only for an agent whose live card lists the extension). `turn_output` (an agent announces its answer,
  [ADR 0031](../architecture/09-architecture-decisions.md) amendment of 2026-10-02) is built, below.
  **Built 2026-10-02 (slice 8, first half):** the servers a person attaches to a thread (the configuration, the events
  and the API: [below](thread-tools-v1/attached-servers-and-the-relay-slice-8.md#what-is-attached-and-by-whom)) and the `attached` member of the message
  ([below](thread-tools-v1/the-message.md#the-attached-member)). **Built 2026-10-02 (slice 8, second half):** the relay of the attached servers' tools (their `_meta`, the
  step the orchestrator reports for each call, the error table), [below](thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8):
  `RelayTools` in `orch-surface-thread-tools`, composed by the binary behind the Cargo feature `tool-relay` (on by
  default). **Built 2026-10-03 (slice 10, PR-21):** `ask_agent` with the `ask:<n>` callers (`AskTools` in
  `orch-surface-thread-tools`, `App::ask`, the guard's rule 8 for an asked agent, the `asks.*` configuration, the
  projection), [below](thread-tools-v1/ask-agent.md#ask_agent); what the adam-rs side does with it is that repository's PR. **Built 2026-10-15
([ADR 0046](../architecture/09-architecture-decisions.md), slice 5a):** the servers a
person added themselves, attached to their threads and relayed with a fresh credential for every request,
[below](thread-tools-v1/a-person-s-own-servers.md#a-persons-own-servers). **Built 2026-10-17:** the `person` member of an asked agent's message, what the person
said in the thread ([below](thread-tools-v1/the-message.md#the-person-member);
[ADR 0026](../architecture/09-architecture-decisions.md)). **Built 2026-10-14 (6a):** `request_upload`, offered only while the
  deployment offers uploads ([`uploads-v1.md`](uploads-v1.md#3-the-tool-request_upload), whose status is its own).
  **Run against the real agent image:** with the `chat` agent on the then pinned adam (`sha-9f90f1e`, a scripted model),
  `dev/tools-e2e.sh` (the card, an attached server's tool relayed, the detach), `dev/mentions-e2e.sh` (`ask_agent`; the asked
  agents are mocks) and `dev/user-tools-relay-e2e.sh` (a person's own server) passed (*verified 2026-11-28* in the log of CI run
  46075358410, 2026-11-27); no run on the current pin `5883708` was checked, and no `dev/` scenario runs `request_upload`.
  The tools that [`memory-v1.md`](memory-v1.md) and [`windows-v1.md`](windows-v1.md) propose for this endpoint are those pages'
  own, planned, and not part of this status.
- **Decided in:** the status notes of [ADR 0023](../architecture/09-architecture-decisions.md) (the
  endpoint, the token, the refetch), [ADR 0024](../architecture/09-architecture-decisions.md) (the relay)
  and [ADR 0026](../architecture/09-architecture-decisions.md) (`ask_agent`); a second MCP endpoint
  beside the one of [ADR 0019](../architecture/09-architecture-decisions.md); the optional-extension pattern
  is [ADR 0008](../architecture/09-architecture-decisions.md).
- **Served by:** the orchestrator. **Used by:** agents whose card lists the extension.
- **Closes:** [open questions](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/open-questions.md) 34 (where `ask_agent` lives), 35 (the relay) and 36 (the
  refetch's transport).

## Purpose

Give an agent, for the thread it is working on, **one MCP endpoint** through which it reaches what the orchestrator
holds for that thread: the UI catalog (slice 3), the tools the person attached (slice 8), and the other agents it may
ask (slice 10). The agent needs no other credential, and no credential of a tool server ever travels in an A2A message
or reaches the event log or the outbox ([ADR 0024](../architecture/09-architecture-decisions.md)). The
orchestrator sees each call, so it can report it as a step ([ADR 0025](../architecture/09-architecture-decisions.md)).

An agent whose card does not list the extension gets nothing and works as it does today.

Facts about the RFCs and MCP are marked *verified* (with a date and a source) or *unverified*; see
[Verified and unverified](thread-tools-v1/the-child-task.md#verified-and-unverified-2026-10-01).

## The flow

```mermaid
sequenceDiagram
  accTitle: Interaction: A2A extension
  accDescr: A sequence diagram, between Dispatcher, A2A adapter, Agent (card lists thread-tools/v1), Thread tools endpoint (any replica), Store.
  autonumber
  participant D as Dispatcher
  participant X as A2A adapter
  participant A as Agent (card lists thread-tools/v1)
  participant E as Thread tools endpoint (any replica)
  participant S as Store

  D->>X: SendRequest with a grant {thread, job, agent, caller, depth} (no secret)
  X->>A: read the card (live, every send)
  X->>X: mint the token (HS256, key from the configuration), exp = now + TTL
  X->>A: message: metadata thread-tools/v1 {url, token, expiresAt}, extension activated
  Note over D,X: the token is not written to the log, the outbox or a log line
  A->>E: POST /thread-tools/{threadId}/mcp, Authorization: Bearer token, tools/list
  E->>E: verify the token (the checks below, in order)
  E->>S: the thread exists and the caller is its agent
  E-->>A: the tools: built-ins first, then each provider's
  A->>E: tools/call get_ui_catalog {knownDigest?}
  E->>S: read the thread's catalog
  E-->>A: result (structuredContent and the same JSON as text)
  A->>E: a call with a bad, expired or foreign token
  E-->>A: 401, WWW-Authenticate: Bearer error="invalid_token" (nothing written, nothing called)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: A2A extension
  [*] --> Minted: the A2A adapter signs it at send time
  Minted --> Sent: put in the message metadata
  Minted --> [*]: the send fails (nothing keeps the token)
  Sent --> Valid: a call passes every check
  Valid --> Valid: later calls pass
  Sent --> Expired: exp passes (plus 30 s of clock skew)
  Valid --> Expired: exp passes (plus 30 s of clock skew)
  Sent --> Rejected: a check fails (a key rotated out, another thread, another agent)
  Valid --> Rejected: a check fails
  Expired --> [*]: 401 on every call
  Rejected --> [*]: 401 on every call
```

A 401 is decided per request; a token that fails a check keeps failing it, so "expired" and "rejected" end the
token's useful life. A new message carries a new token.

## The card

```json
{"capabilities": {"extensions": [
  {"uri": "https://agents.vymalo.com/a2a/extensions/thread-tools/v1", "required": false}
]}}
```

The orchestrator reads the card on **every send**, never caches it, and fails closed: an unreadable card or a card
without the URI gives the agent no grant. The extensions a live card lists are read into one closed set (thread
tools, UI catalog, steps, mentions), and the AG-UI capabilities document lists each under `custom`, so the web can
flag an agent before the person sends ([`agui.md`](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).

## More of this page

These sections are on pages of their own:

- [The message](thread-tools-v1/the-message.md#the-message)
- [Trying it](thread-tools-v1/trying-it.md)
- [The token](thread-tools-v1/trying-it.md#the-token)
- [The endpoint](thread-tools-v1/trying-it.md#the-endpoint)
- [The tools](thread-tools-v1/the-tools.md#the-tools)
- [secret_collect](thread-tools-v1/secret-collect.md)
- [Attached servers and the relay (slice 8)](thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8)
- [As built](thread-tools-v1/as-built.md)
- [A person's own servers](thread-tools-v1/a-person-s-own-servers.md)
- [`ask_agent`](thread-tools-v1/ask-agent.md#ask_agent)
- [The child task](thread-tools-v1/the-child-task.md)
- [Security notes](thread-tools-v1/the-child-task.md#security-notes)
- [Verified and unverified (2026-10-01)](thread-tools-v1/the-child-task.md#verified-and-unverified-2026-10-01)
- [Verified and unverified (2026-10-02)](thread-tools-v1/verified-and-unverified-2026-10-02.md#verified-and-unverified-2026-10-02)
