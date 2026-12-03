# AG-UI binding: A2UI (generative UI)

This page is part of [AG-UI binding](../agui.md).

## A2UI (generative UI)

- **Status:** ✅ built · **v1.0 only** ([the index](../extensions.md#the-table))

An agent's result is sometimes an interface: a form that answers its question, a card, a button that
opens the pull request. [ADR 0013](../../architecture/09-architecture-decisions.md) chose
[A2UI](https://a2ui.org/) for it, end to end over standards: **agent → A2A (A2UI extension) →
orchestrator → AG-UI `a2ui-surface` activity → web**, and the user's action the other way. This section
is what the orchestrator does with it. The renderer, and the rules that only a renderer can enforce
(vocabulary, expansion, links), are the web's ([ADR 0013](../../architecture/09-architecture-decisions.md)).

**This section describes what is built: A2UI v1.0, and nothing older.** The hard cutover
([ADR 0075](../../architecture/09-architecture-decisions.md), built 2026-11-20) has its contract in
[`ui-catalog-v2.md`](../ui-catalog-v2.md): the card entry `https://a2ui.org/a2a-extension/a2ui/v1.0`,
`a2uiRendererCapabilities` keyed `"1.0"`, no surface in a turn without them, and actions with five members only
([section 5](../ui-catalog-v2/2-digest-version-and-the-lock.md#5-to-the-agent-the-extension)). A `v0.9.1` agent — the release this system spoke before
the cutover — is a card that speaks no A2UI to this build: it is sent no capabilities and draws nothing.

### Facts this rests on

*Verified 2026-11-19* from `a2ui-project/a2ui` at `b4f91c26fcf62abc0720c21a65840220941d0a3f`
(`specification/v1_0/json/*.json`, `catalogs/basic/v1/catalog.json`) and
<https://a2ui.org/specification/v1.0-a2ui-extension-specification/>, unless it says otherwise. The
[assistant-ui A2UI page](https://www.assistant-ui.com/docs/tools/a2ui.md) and the npm package
`@ag-ui/a2ui-middleware` 0.0.10 (its `dist/index.d.ts` and `dist/index.js`, read from the registry tarball)
were the AG-UI side of it on 2026-09-29.

| Claim | A2UI v1.0 |
|---|---|
| Media type of a part that carries A2UI | `application/a2ui+json`, on the part (`mediaType`) and in `DataPart.metadata["mimeType"]` |
| The part's `data` | "MUST be an array of messages", processed in order, a failing message not stopping the rest |
| A2A extension URI | `https://a2ui.org/a2a-extension/a2ui/v1.0` |
| Advertising it in the card, activating it | both optional ("encouraged" for the card); activation is by the `A2A-Extensions` header (the spec's examples write `X-A2A-Extensions`, and both are sent) |
| What the client sends with a message | `message.metadata["a2uiRendererCapabilities"] = {"1.0": {"supportedCatalogIds": [...], "inlineCatalogs"?}}`, scoped to that message's turn |
| Card extension `params` | the inner `"1.0"` object: `supportedCatalogIds?`, `acceptsInlineCatalogs?` (default `false`) |
| `version` member of every message and of an action | `"1.0"` (not `"v1.0"`: `agent_to_renderer.json` has `"const": "1.0"`) |
| Operations, one per message | `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`, and `callRendererFunction` / `agentFunctionResponse` |
| Component shape | `{"id", "component": "Text", …}`, plus A2UI's own `@catalogId`, `@accessibility` and `@metadata` at a component's root |
| An action, back to the agent | `{"version": "1.0", "action": {"name", "surfaceId", "sourceComponentId", "timestamp", "context"}}`, all five required (and an optional `userMessage` and `metadata`, never forwarded), in a data part of the same media type |
| Basic catalog id | `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json` |
| A catalog | `{catalogId, protocolVersion, components, …}`, `protocolVersion` exactly `"1.0"`; a v0.9 catalog cannot be used by a v1.0 runtime |

The AG-UI side (*verified 2026-09-29*): the ecosystem carries A2UI as `ACTIVITY_SNAPSHOT` with
`activityType: "a2ui-surface"`, `content.a2ui_operations` and `replace: true` (`@ag-ui/a2ui-middleware`);
a surface is keyed by the `surfaceId` inside the operations, not by `messageId`; an action returns as
`forwardedProps.a2uiAction.userAction`, whose members are all optional in the middleware's type
(`name`, `surfaceId`, `sourceComponentId`, `context`, `timestamp`). The middleware's own dialect is
`"v0.9"`, which the web lowers to: it is the client's business, never the orchestrator's.

*Unverified:* whether an A2A 1.0 agent puts the media type in `Part.mediaType` or in
`metadata.mimeType`. The A2UI pages predate A2A 1.0 and show `metadata`; so both are read and both
are written. Whether A2UI's SDKs read the `A2A-Extensions` header (the spec's examples write
`X-A2A-Extensions`) is unknown; both are sent, and adam-rs reads the card and the metadata, not the header.

### Capability detection

ADR 0008: read live, never cached, fail closed. The A2A adapter reads the live card for every call
that sends a message and for every capabilities request.

- The card **lists** A2UI when `capabilities.extensions` has an entry whose `uri` is exactly
  `https://a2ui.org/a2a-extension/a2ui/v1.0`. Any other URI — `…/a2ui/v0.9.1` above all — a different scheme,
  a trailing slash or another case is not A2UI (ADR 0075: one dialect, fail closed).
- **Listed:** the message carries `a2uiRendererCapabilities` keyed `"1.0"` with the basic catalog the web
  renders, the URI is added to `A2A-Extensions` and to `message.extensions` (with the release-channels URI when a
  release is selected), and the capabilities document declares `custom[<uri>] = {supportedCatalogIds}`.
- **Not listed** (or the card unreadable): nothing A2UI-specific is sent or declared. The next message
  after a card changes follows the new card.
- **The UI catalog** (ADR 0023, `ui-catalog/v2`) rides on A2UI and is its own extension, `ui-catalog/v2`: it is sent only when the card **also** lists
  `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2` (read for that very message). Then the message carries
  `metadata["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {catalogId, version, digest, inline}`, the A2UI
  `supportedCatalogIds` start with our `catalogId` in **every** such message (so a strict A2UI agent never thinks the screen lost the
  catalog), and the catalog is in `inlineCatalogs` only in the message that made it current, when the agent's A2UI entry says
  `acceptsInlineCatalogs: true` (`inline: true`); in every other message, `inline: false`: the agent has the catalog or asks for it
  again. A card without the URI gets exactly the message it got before.
- A surface is **relayed whether or not the card lists the extension**: activation is optional in
  A2UI and a part is recognised by its media type. An **action** goes to the agent that sent the surface
  whatever the card says now, always as A2UI v1.0, and only for a surface whose operations are `"1.0"`.

```mermaid
sequenceDiagram
  accTitle: Interaction: capability detection
  accDescr: A sequence diagram, between Web, Orchestrator, Postgres event log, A2A agent.
  participant W as Web
  participant O as Orchestrator
  participant DB as Postgres event log
  participant Ag as A2A agent
  W->>O: POST run "pick one"
  O->>Ag: GET agent card (live)
  Ag-->>O: card lists the A2UI extension
  O->>Ag: message + a2uiRendererCapabilities {"1.0": …}, A2A-Extensions: a2ui/v1.0
  Ag-->>O: artifact / message / status with a data part, application/a2ui+json
  O->>O: envelope check per part (array, cap, version, one operation, surfaceId)
  O->>DB: ui_surface {operations}, or error (part refused)
  Ag-->>O: input-required
  O->>DB: agent_status, thread_state blocked
  DB-->>W: ACTIVITY_SNAPSHOT a2ui-surface (whole surface, replace), then RUN_FINISHED interrupt
  W->>O: POST run, forwardedProps.a2uiAction.userAction
  O->>O: shape, size, the thread has this surface, thread blocked
  O->>DB: ui_action (user), outbox row
  O->>Ag: message with a data part [action] on the same task
  DB-->>W: vymalo.action activity, then the agent's answer
```

### The envelope check

Every A2UI part passes it before anything is stored or shown; there is no path around it
(`orch_core::check_operations`, run by the A2A adapter on each part and again by `transition` on every
`AgentUpdate::Ui`, so an adapter that forgot cannot put an unchecked payload in the log). A part that fails becomes an `error` event (`retryable:false`, the rule
that broke, attributed to the agent) and **nothing of it is passed on**; the rest of the message, and
the turn, go on.

| Rule | Limit |
|---|---|
| The part is a data part whose `data` is a JSON array | not text, raw or a URL, even with the media type |
| Not empty; at most | 256 messages |
| Serialised size at most | 64 KiB (the renderer's per-surface limit, so a payload it would refuse is never stored) |
| Every message is an object with a string `version` | `"1.0"`; anything else — `"v0.9"`, `"v0.9.1"`, `"v1.0"` — is refused as an unknown version (ADR 0075) |
| Every message has exactly one operation | `createSurface`, `updateComponents`, `updateDataModel` or `deleteSurface`; `callRendererFunction` and `agentFunctionResponse` are not relayed |
| The operation body is an object with a `surfaceId` | 1 to 256 bytes |

Components are **not** validated against a catalog here: that is the renderer's job and it refuses what
it does not know. The error text names the rule and repeats at most a 32-character excerpt of what the
agent sent. Replays are safe: a part's idempotency key is its place in the message, artifact or
status (`a2a:<task>:artifact:<id>:ui:<part>`, `a2a:msg:<id>:ui:<part>`,
`a2a:<task>:status-msg:<id>:ui:<part>`), so a poll after a crash and the stream it replaces collapse
into one event. A surface that accompanies `input-required` is recorded **before** the status, so it is
inside the run that the question ends.

### Surfaces in the projection

The projector keeps, per surface, the operations received so far. A snapshot carries all of them, so a
client that holds only the last snapshot of a surface renders it completely, and a viewer that connects
late or resumes with a cursor gets the same story. A surface whose operations are not `"1.0"` — one of a thread from
before the cutover — is relayed as the log holds it, so a client can show it as made by an earlier version, and an action
on it is refused ([Surfaces from before the cutover](../ui-catalog-v2/8-what-the-web-does-with-a-surface.md#9-surfaces-from-before-the-cutover)). A surface keeps only the operations that are **alive**: a `createSurface` for a surface the projector holds starts it over,
so the operations before it are dropped, and a `deleteSurface` ends the surface. The alive operations are capped at
256 KiB (`MAX_SURFACE_BYTES`, 262,144 bytes); past that the viewer gets one `vymalo.error` line, the surface keeps its last good snapshot and
its later updates are not shown, until a `createSurface` starts it over (then it is shown again if the new copy fits). The projector also knows which surfaces the thread has and the dialect
each speaks — `"1.0"`, or one from before the cutover — and the inbound side uses that to refuse an action on the older
ones.

**A surface sent again** (an agent's plan: [`ui-catalog-v1.md`](../ui-catalog-v1/a-surface-sent-again.md#a-surface-sent-again), where the rule is written once).
The same `surfaceId` is the same surface, under the `messageId` of the event that created it in every run,
and each snapshot is the whole surface that is alive. A `createSurface` for a surface that exists starts it over (the catalog's rule), so
the projector drops the operations before it: the snapshot after it holds the create and what follows, never the dead copies, and a plan sent
200 times is one copy in the buffer and in every replay to a late or reconnecting viewer. The frames keep their kinds, order and ids, and what a client draws is the same; what changed is the **content of a snapshot after a re-create**, on the live stream and in
every replay alike: it holds the alive operations and not the dead copies before them. A snapshot a client stored before
(`PROJECTION_VERSION` 1) is therefore not the one this projection writes for the same log, which is why the version rose to 2
([`history.md`](../history.md) rule 7: a client discards what it stored under another version). It rose to **3** at the A2UI v1.0
cutover: a surface whose operations are not `"1.0"` — one of a thread from before the cutover — is now relayed as the log holds it,
where 2 skipped it, so the frames of a log that already held such a surface changed ([Surfaces from before the
cutover](../ui-catalog-v2/8-what-the-web-does-with-a-surface.md#9-surfaces-from-before-the-cutover)). A payload
that names several surfaces is cut per surface, so each snapshot names one surface and the client can skip its dead part. A copy in a later run is the live one and the
earlier says it was updated, except for a **plan** (`surfaceId` starting with `plan-`), whose copies are matched by `surfaceId` and drawn once per
stretch of the thread between two messages of a person, so that a plan the person answered is never rewritten on the page (rule 4 of the catalog's rule).

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: surfaces in the projection
  [*] --> Live: first operation for a surfaceId (a2ui-seq is its message id)
  Live --> Live: operation, snapshot of the whole surface
  Live --> Live: createSurface, the surface starts over (earlier operations dropped)
  Live --> Capped: more than 256 KiB of alive operations
  Capped --> Capped: later operations are not shown
  Capped --> Live: createSurface, and the new copy fits
  Live --> Deleted: deleteSurface (its snapshot ends in the delete)
  Capped --> Deleted: deleteSurface
  Deleted --> Live: a later operation, a new surface under a new message id
  Deleted --> [*]
```
