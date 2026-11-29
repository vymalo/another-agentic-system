---
sidebarTitle: "0008 · Platform via an A2A extension"
---

# ADR 0008 — Optional another-agentic-platform integration via an A2A extension

- **Status:** accepted (2026-09-28)

## Context

When the target agent is hosted by another-agentic-platform, users should be
able to pick a release — a channel (`production`, `staging`) or an exact
revision — for example from a dropdown, without breaking ADR 0007
(protocol-only, stateless).

## Decision

Use the platform's **release-channels A2A extension**
(`https://agents.vymalo.com/a2a/extensions/release-channels/v1`, specified in
the another-agentic-platform repository):

- **Detect:** read the target's agent card; if `capabilities.extensions`
  contains the URI, the UI offers the channel/revision picker from its
  `params`. Otherwise the agent is plain A2A and no picker is shown.
- **Invoke:** send the `A2A-Extensions` header and the selected release in the
  message metadata under the extension URI.
- **Record:** the task's echoed metadata (`requested`, `revision`) is appended
  to the job's event log, so the chat shows which revision actually ran.

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: optional another-agentic-platform integration via an A2A extension
  [*] --> Discovering: target selected
  Discovering --> PlainA2A: no release-channels extension in the card
  Discovering --> PlatformAware: extension present
  Discovering --> Unreachable: card fetch fails
  PlainA2A --> [*]: invoke as-is
  PlatformAware --> [*]: invoke with the selected release
  Unreachable --> [*]: show the error, no job created
```

## Rules

- **No platform state here.** The channel list is read live from the card each
  time a choice is presented (honouring HTTP cache headers); nothing is cached
  in this system's database.
- **Fail closed.** If the platform rejects the release (unknown or no longer
  retained), the job step fails with that error; the system never retries on
  the default channel on its own.
- **Removable.** Deleting the adapter code leaves plain A2A working unchanged.

## Consequences

The same pattern is the template for any future host-specific convenience:
capability-detected, optional, carried by a standard protocol's extension
mechanism.

## Amended 2026-11-29 — what "nothing is cached" forbids, and what it does not

- **Status:** amended (2026-11-29, ANR-1702; proposed, the owner has not accepted this note yet).

The first rule above forbids caching **in this system's database**. It does not forbid a cache in
memory, and this note says so before anything is built on that reading:

- **Allowed:** an agent card fetched with a short TTL (2 to 5 s), single-flight so that concurrent
  sends share one fetch, revalidated with a conditional `GET` (`If-None-Match` on the card's
  `ETag`), and **honouring the card's own `Cache-Control`** — a card that says `no-store` makes the
  cache a no-op, which is the agent's decision to make, not ours. Reusing an A2A client per
  `(endpoint, card revision)` is the same kind of cache.
- **Still forbidden:** a card or a channel list kept in Postgres, and any cache that ignores the
  card's headers and answers a stale capability after the agent changed it. **Fail closed still
  holds**: a revalidation that fails is a failed fetch, never the cached answer, and a job never
  falls back to a capability the card no longer lists.

Why it matters: reading the card on every send and every connect is a round trip on a hot path
(ANR-1702). This note records that the rule above already allows the cache that removes it, so the
work needs no decision of its own — only the numbers.
