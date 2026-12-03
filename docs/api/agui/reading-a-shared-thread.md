# AG-UI binding: Reading a shared thread

This page is part of [AG-UI binding](../agui.md).

## Reading a shared thread

A thread its owner shared ([ADR 0040](../../architecture/09-architecture-decisions.md)) is read through its link by two routes
that are the connect stream over the **reader projection** instead of the log: `GET /agui/shared/{token}/connect` for a signed-in
person (any role that holds `thread.read`; the identity layer applies) and `GET /agui/public/shared/{token}/connect` for **anybody**
(outside the identity layer: no identity is asked for, an `Authorization` header is ignored, and the edge strips it). `{token}` is the
link's capability, not the thread's id; a thread's own `/agui/threads/{id}/connect` is still the owner's.

**What is the same as the connect binding:** the request (`Last-Event-ID`, `?mode=run`, `Accept`), the frames (the same
projection, `id:` on resume points), the replay from the start or a cursor, the follow across runs, keepalive comments, and the
lifetime that ends the stream (ADR 0082). What the owner writes after sharing is shown too (a link is live, not a snapshot).

**What is different:**

- **The log goes through the reader projection** (`orch_app::reader`): a person's messages are by **"the owner"**, never an e-mail;
  the thread's `thread_forked`, `ui_catalog`, `thread_shared` and `thread_unshared` events are replaced by an inert event with the same
  `seq` (so numbering and a client's cursor hold, and the AG-UI projection says nothing for it); a step has its label and state and,
  for a **public** reader, no input, output or detail unless `sharing.public.stepIo`; a file is not named to a public reader unless
  `sharing.public.files`. The `href` of a kept file a reader is given names **the link's own route** (`/api/shared/{token}/artifacts/{sha256}` on the
  signed-in stream, `/api/public/shared/{token}/artifacts/{sha256}` on the public one, and in the pages of history and their carry), not the owner's
  `/api/threads/{id}/artifacts/{sha256}`, which is a 404 for somebody who has the link and not the thread; nothing else of a frame depends on it
  (`orch_agui_projection::FileRoute`). A public reader is not shown where the agent's disk was: `/work/workspaces/<id>` reads `…` in an artifact's text,
  a check's and a rework's findings and a step's label. Free text is shown as the owner wrote it.
- **Read-only.** The stream starts no run and takes no input; a run `POST` with the thread's id by anybody but the owner is the 404 it
  always was.
- **The stream ends** when the link is taken down, replaced by a new one (`POST …/share/rotate`), or narrowed below what the stream was
  opened for (`public` for the public route, `internal` for the signed-in one), at the deployment's lifetime like every stream
  (ADR 0082; a signed-in stream also at its token's expiry, and an hour at most either way). A reader whose stream ended at its
  lifetime reopens it with its last `id:`; one whose link was revoked gets the 404. The share is read again when a `thread_shared`
  or `thread_unshared` event passes, so a revocation ends a stream as soon as it is committed, and at least every 30 s whatever
  else happens (*unverified* under load; the number is the planner's); a store that cannot answer ends it too.
- **One 404** for every way a link can fail: an unknown or malformed token, a bad MAC, a private or revoked thread, a cap that was
  lowered, an `internal` link on the public route. The same body for each, before any stream byte.
- **The public route is rate limited** per link and in all, and holds one of the link's **stream permits** while open (5 per link and
  50 in all by default, `sharing.rateLimit`): 429 with `Retry-After` and `code: too_many_streams` when they are taken.
- **Headers:** `Cache-Control: no-store, no-transform`, `X-Accel-Buffering: no`, `X-Robots-Tag: noindex, nofollow`.
- **A reader joining late** sees a reply that is still being written once it is committed to the log, not the text in flight (live
  text is relayed, not stored: [ADR 0027](../../architecture/09-architecture-decisions.md)).

| Status | When |
|---|---|
| 400 | `Last-Event-ID` is not a non-negative integer, or `mode` is not `run` |
| 401 | Signed-in route: no identity |
| 403 | Signed-in route: no role of the caller holds `thread.read`, or their roles grant nothing |
| 404 | **Every** link that does not work (one body) |
| 406 | `Accept` excludes `text/event-stream` |
| 429 | Public route: too many open streams for this link or in all |

## Capabilities document

`GET /agui/agents/{agentId}/capabilities` → `200 application/json`, an `AgentCapabilities`
(validated against the vendored schema in tests), `Cache-Control: no-store`. The spec fixes the
shape and leaves retrieval open. Errors: 401 without an identity, 404 for an `agentId` that is not
listed, 503 when the agent registry cannot say whether it is (ADR 0022).

- `identity`: `name` is the display name from the configuration or the registry; `description` and `version` come from the live
  A2A card, and are absent when the card has none or cannot be read;
- `transport{streaming:true, resumable:true}`: `resumable` speaks of the connect stream above, a
  transport of our own (the spec: "a consumer MUST NOT expect either of the standard bindings to
  honour" it);
- `humanInTheLoop{supported:true, interrupts:true}`;
- `multiAgent{supported:true, delegation:true, subagents:[{name:<agentId>, description}]}`: the agent
  runs as a subagent of the run, and `name` is the `name` of its `SUBAGENT_STARTED` (`subagents` is
  a list in the 1.0 schema, not a flag);
- `custom["https://agents.vymalo.com/a2a/extensions/release-channels/v1"] = {defaultChannel,
  channels, revisions}` only when the card advertises the extension (ADR 0008);
- `custom[<uri>] = {}` for each extension of the orchestrator's own the card lists, by exact URI: `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2`, `…/thread-tools/v1`, `…/steps/v1`, `…/mentions/v1`, `…/text-stream/v1`, `…/steer/v1` and `…/usage/v1` (ADR 0008, ADR 0036, ADR 0056; the key is the signal, so a client can flag an agent before it sends anything: an agent that does not list `ui-catalog/v2` is sent no catalog);
- `custom["https://agents.vymalo.com/a2a/extensions/access-tier/v1"] = {tiers, default, maxTier?}` only while the live card lists the
  extension with well-formed `params` (ADR 0061, [`access-tier-v1.md`](../access-tier-v1.md)): `tiers` are the tiers the agent honours,
  lowest first (`plan`, `edits`, `auto`, `bypass`), `default` the one it works under when a message names none, and `maxTier`, the
  person's own, not the card's, the highest tier they may use of **this** agent over the roles that let them invoke it (absent when
  no role of theirs caps it; the document is per person and `no-store`). A card that lists
  the URI badly (a `default` that is not among the `tiers`, a repeated or unknown tier) is a card that does not list it: no key.
  The web draws its tier chip from this key, and shows none without it;
- `custom["https://agents.vymalo.com/a2a/extensions/commands/v1"] = {commands: [{name, description, argumentHint?}]}` only while the
  live card lists the extension with well-formed `params` (ADR 0079, [`commands-v1.md`](../commands-v1.md)): the agent's own prompt
  templates, sorted by name and each once, a hint only where the card has one. A card that lists it badly (no `commands`, an empty
  list, a name that is empty, has whitespace or starts with `/`, a blank description, a hint that is not a string) is a card that does
  not list it: no key. The web draws its `/` menu from this key and shows none without it;
- `custom["https://agents.vymalo.com/a2a/extensions/child-sessions/v1"] = {agents: [{name, description, config?}], maxOpen}` only
  while the live card lists the extension with well-formed `params` (ADR 0072, [`child-sessions-v1.md`](../child-sessions-v1.md)): the
  helpers a person may start a session with, each with the options it takes and their bounds when its entry lists them, and the
  most sessions open at once in one thread. A card that lists it badly (no agent, a name twice, a `maxOpen` that is not a whole
  number of at least 1) has no key; a malformed `agents[].config` is no config for that helper, which stays offered. The web draws
  its start form from the name and description alone today; the `config` is carried for a later screen;
- `custom["https://a2ui.org/a2a-extension/a2ui/v1.0"] = {supportedCatalogIds}`, only when the live card lists that exact
  URI (ADR 0013, ADR 0075: one dialect; `…/a2ui/v0.9.1` is not detected). `supportedCatalogIds` are the catalogs the web
  renders, not the agent's: `["https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"]`.

The card is read on every request and never cached (ADR 0008). A card that cannot be read in time
(3 s) gives the smaller document (fail closed): identity with the name only, and no `custom`. The
document is [the golden](../examples/pages/connect-streams.md#connect-streams) `capabilities-<agent>.json`.
