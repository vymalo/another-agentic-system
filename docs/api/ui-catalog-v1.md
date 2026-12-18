# A2A extension: UI catalog (v1)

**This page is a record (note of 2026-11-28).** `ui-catalog/v2` was built on 2026-11-20, in the A2UI v1.0 cutover of [ADR 0075](../architecture/09-architecture-decisions.md), and v1 is no longer detected. **What is built is [`ui-catalog-v2.md`](ui-catalog-v2.md).** Everything below the status and the retirement note says what was true until 2026-11-20, and where it says "is", "sends" or "built" of v1, read the past. It is kept, not rewritten. v2 still links to sections here for the components, forms and answers it keeps unchanged in meaning; where the two differ, v2 is right.

- **URI:** `https://agents.vymalo.com/a2a/extensions/ui-catalog/v1`
- **Status:** ➖ retired · **contract accepted (2026-10-01, on the owner's delegation); the orchestrator's side was built (MVP
  slice 3: the run member, the `ui_catalog` event and its ledger, `thread.uiCatalog`, the A2A adapter, and the refetch,
  the [thread tools](thread-tools-v1.md) with `get_ui_catalog`, section 6).** The web's catalog, Choices, Cards and
  Mermaid, Image, the questions of Choices with a title, typed answers and pictures (versions 1 to 5), the components of version 6, the five more kinds of question of [version 7](ui-catalog-v1/version-7-more-kinds-of-question/1-the-catalog-continued.md#version-7-more-kinds-of-question), and the questions that show what they ask about and the checklist that carries a plan of [version 8](ui-catalog-v1/version-8-a-question-that-shows-what-it-asks/1-the-catalog-continued.md#version-8-a-question-that-shows-what-it-asks-about-and-a-plan) were built (the web's side of MVP slices 3 and 4, and of slices 9 and 10 of [ADR 0067](../architecture/09-architecture-decisions.md)); the adam-rs side (an agent that turns the
  catalog into model tools and refetches) is that repository's slice; see
  [`mvp.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md#the-new-build-order). The owner may revisit anything here.
- **Retired by the A2UI v1.0 cutover** ([ADR 0075](../architecture/09-architecture-decisions.md), accepted 2026-11-19, built
  2026-11-20): A2UI v1.0 requires `"protocolVersion": "1.0"` on a catalog, which broke this page's document, so the cutover
  moved to `ui-catalog/v2` (a new URI and page, the same `catalogId`, version 9 onwards). This page stays as the record of v1.
  On 2026-11-19 (slice C0) [`ui-catalog-v2.md`](ui-catalog-v2.md) was written with nothing of it built, so this page was
  still the contract of what was built; that ended on 2026-11-20, when the cutover was built. v2 kept this page's
  components, forms and answers unchanged in meaning, and links to its sections for them.
- **Decided in:** [ADR 0023](../architecture/09-architecture-decisions.md) and its status note;
  the A2UI transport is [ADR 0013](../architecture/09-architecture-decisions.md); the optional-extension pattern is
  [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the web (the catalog). **Carried by:** the orchestrator. **Used by:** agents that speak A2UI.
- **Closes:** [open question 36](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/open-questions.md).

## Purpose

Let an agent learn which components the person's screen can draw, answer and ask through them, and keep working when
the chat is opened from a newer or an older version of the UI, **using only the A2A card, A2A message metadata, A2UI's
own capabilities and one MCP tool**. The components are the web's; their parameters are all that change from one
message to the next, so the catalog goes to the agent once and is refetched when it may be stale
([ADR 0023](../architecture/09-architecture-decisions.md)).

An agent that does not list the extension gets exactly the message it gets today: A2UI capabilities for the basic
catalog and nothing else. The rest of this page is for agents that do, and for the web and orchestrator that serve
them.

Facts about A2UI and MCP are marked *verified* (with a date and a source) or *unverified*; see
[Verified and unverified](ui-catalog-v1/verified-and-unverified-2026-10-01/verified-and-unverified-2026-10-01.md#verified-and-unverified-2026-10-01).

## Who does what

| Part | Does |
|---|---|
| **Web** | Owns the catalog (`catalog.json`, its `version` and digest), sends it to the orchestrator at conversation start and when a newer one exists, validates every surface against it and refuses visibly what it cannot draw ([the web's rules](ui-catalog-v1/4-in-the-log/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface)). |
| **Orchestrator** | Checks the catalog as a document (it does not interpret it), records it once per digest as a `ui_catalog` event, tells the agent about the thread's current catalog on each message, and serves the refetch (`get_ui_catalog` on [the thread tools](thread-tools-v1.md)). |
| **Agent** | Lists the extension in its card, reads the catalog, turns it into something its model can call (one tool per component, or one `show` tool whose schema is the catalog), emits A2UI surfaces that name our `catalogId`, and refetches when its copy may be stale. |

## The handshake

```mermaid
sequenceDiagram
  accTitle: Interaction: the handshake
  accDescr: A sequence diagram, between Web (UI version 2), Orchestrator, Event log, Agent (card lists ui-catalog/v1), Web (UI version 1, older).
  autonumber
  participant W2 as Web (UI version 2)
  participant O as Orchestrator
  participant L as Event log
  participant A as Agent (card lists ui-catalog/v1)
  participant W1 as Web (UI version 1, older)

  W2->>O: run: message + forwardedProps["vymalo.uiCatalog"] (version 2, digest, catalog)
  O->>O: check the document, the digest, each component schema
  O->>L: ui_catalog (version 2), then user_message
  O->>A: message: metadata ui-catalog/v1 {version 2, digest, inline true}, A2UI inlineCatalogs [catalog]
  A-->>O: A2UI surface: createSurface (our catalogId) with a Choices component
  O->>L: ui_surface
  O-->>W2: AG-UI activity: the surface (Choices is drawn)

  Note over W1,O: the same thread, opened later in an older UI
  W1->>O: run: message (an older UI sends no catalog)
  O->>A: message: metadata {version 2, digest, inline false}, our catalogId listed
  A-->>O: A2UI surface with a Choices component
  O-->>W1: AG-UI activity: the surface
  W1->>W1: Choices is not in version 1, the thread is at version 2: shows "needs a newer version of the app"

  Note over A,O: an agent that restarted and lost its copy
  A->>O: thread tools: get_ui_catalog {knownDigest?}
  O-->>A: {catalogId, version 2, digest, unchanged, catalog}
```

A thread's catalog moves only forward. Older catalogs stay in the log, and never become current:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the handshake
  [*] --> NoCatalog: thread created
  NoCatalog --> CurrentV1: ui_catalog version 1 recorded
  NoCatalog --> CurrentV2: ui_catalog version 2 recorded
  CurrentV1 --> CurrentV1: the same digest again (nothing recorded)
  CurrentV1 --> CurrentV2: ui_catalog version 2 recorded (higher version)
  CurrentV2 --> CurrentV2: ui_catalog version 1 recorded (older: kept in the log, never current)
  CurrentV2 --> [*]: thread deleted (its catalogs go with its log)
```

## More of this page

These sections are on pages of their own:

- [1. The catalog](ui-catalog-v1/1-the-catalog/1-the-catalog.md#1-the-catalog)
- [Version 6: code and files](ui-catalog-v1/version-6-code-and-files.md)
- [Version 6: data](ui-catalog-v1/version-6-data.md)
- [Version 7: more kinds of question](ui-catalog-v1/version-7-more-kinds-of-question.md)
- [Receiving an answer](ui-catalog-v1/receiving-an-answer.md)
- [1. The catalog (continued)](ui-catalog-v1/1-the-catalog-continued.md)
- [The Choices schema, as the catalog holds it](ui-catalog-v1/the-choices-schema-as-the-catalog-holds-it.md)
- [Version 8: a question that shows what it asks about, and a plan](ui-catalog-v1/version-8-a-question-that-shows-what-it-asks.md)
- [The checklist](ui-catalog-v1/the-checklist.md)
- [A surface sent again](ui-catalog-v1/a-surface-sent-again.md)
- [The plan](ui-catalog-v1/the-plan.md)
- [2. Digest, version and the lock](ui-catalog-v1/the-plan/2-digest-version-and-the-lock.md#2-digest-version-and-the-lock)
- [3. From the web to the orchestrator](ui-catalog-v1/the-plan/2-digest-version-and-the-lock-2.md#3-from-the-web-to-the-orchestrator)
- [4. In the log](ui-catalog-v1/4-in-the-log/4-in-the-log.md#4-in-the-log)
- [5. To the agent: the extension](ui-catalog-v1/4-in-the-log/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)
- [6. The refetch](ui-catalog-v1/4-in-the-log/6-the-refetch.md#6-the-refetch)
- [7. In AG-UI](ui-catalog-v1/4-in-the-log/6-the-refetch.md#7-in-ag-ui)
- [8. What the web does with a surface](ui-catalog-v1/4-in-the-log/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface)
- [Verified and unverified (2026-10-01)](ui-catalog-v1/verified-and-unverified-2026-10-01/verified-and-unverified-2026-10-01.md#verified-and-unverified-2026-10-01)
