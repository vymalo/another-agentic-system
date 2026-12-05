# AG-UI binding

How the orchestrator speaks [AG-UI 1.0](https://docs.ag-ui.com/spec/1.0/index.md) to people
([ADR 0012](../architecture/09-architecture-decisions.md)), and how generative UI travels
([ADR 0013](../architecture/09-architecture-decisions.md)). The event log is the only source of truth:
every frame below is a function of the log. The resource API (agents, threads, cancel, health)
stays in [`chat.cstack`](../../orchestrator/schema/chat.cstack).

> Status: **built** (2026-09-29); the legacy chat API was removed on 2026-09-30. Built: the wire types
> (`orch-agui-proto`), both directions of the mapping below as pure code (`orch-agui-projection`), tested against the vendored schema
> and the reference client, and the three routes of `orch-surface-agui`: the **run route**
> (`POST /agui/agents/{agentId}`, see [Run binding](agui/run-binding.md#run-binding)), the **connect stream**
> (`GET /agui/threads/{threadId}/connect`, see [Connect binding](agui/connect-binding.md#connect-binding)) and the
> **capabilities document** (`GET /agui/agents/{agentId}/capabilities`, see
> [Capabilities document](agui/reading-a-shared-thread.md#capabilities-document)), all tested end to end, the connect stream also
> with a replica killed under it. The three routes are operations of [`chat.cstack`](../../orchestrator/schema/chat.cstack)
> ([The contract](#the-contract)); the four legacy operations it used to deprecate are gone. The **web runs on it** (2026-09-29): `@assistant-ui/react-ag-ui` over a `ThreadAgent`
> that follows the connect stream and sends runs to the run route, see
> [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#the-chat-layer). **A2UI is relayed by the orchestrator**
> (2026-09-29): surfaces from agents, actions from users, capability detection, see
> [A2UI](agui/a2ui-generative-ui.md#a2ui-generative-ui). **The web renders it** (2026-09-29): a validator, a shadcn vocabulary and
> actions on a user gesture only, see [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a2ui-surfaces). How it is served, as
> diagrams: [architecture](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#ag-ui-how-it-is-served) and
> [orchestrator: live updates](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#live-updates).
> **The verification gate is projected** (2026-09-30, [ADR 0018](../architecture/09-architecture-decisions.md),
> MVP slice 3): a run stays open while the work is verified, `vymalo.check` and `vymalo.rework` activities,
> `job` in the `STATE_SNAPSHOT`, `RUN_ERROR` `checks_failed`, and the gate a run asks for in
> `forwardedProps["vymalo.gate"]`; see [Verification](agui/verification-the-gate.md#verification-the-gate). **A verifier agent appears as a
> subagent of its own** (2026-09-30, MVP slice 10): see [The verifier as a subagent](agui/the-agent-s-checks-artifact.md#the-verifier-as-a-subagent).
> The web renders it since MVP slice 4 (2026-09-30).
> **CI reports are projected** (2026-09-30, [ADR 0017](../architecture/09-architecture-decisions.md), MVP slice 7): each
> report is a `vymalo.ci` activity, see [CI results](agui/verification-the-gate.md#ci-results-vymaloci). The web renders it since MVP slice 8 (2026-09-30).
> **The UI's component catalog is accepted** (2026-10-01, [ADR 0023](../architecture/09-architecture-decisions.md), MVP
> slice 3): `forwardedProps["vymalo.uiCatalog"]` on a run, the `ui_catalog` event, and `thread.uiCatalog` in the state
> snapshot; see [The UI catalog](agui/locale.md#the-ui-catalog).
> **Live text** (2026-10-01, [ADR 0027](../architecture/09-architecture-decisions.md), MVP slice 6): the words of a reply
> that is still being written are frames that are not in the log and are never resume points, merged by message id with
> the final message; the run response and the connect stream carry them (the overlay is `orch-agui-projection`'s, the
> pieces come from the dispatcher that holds the agent's stream, over the wakeup port), see [Live text](agui/the-agent-s-words.md#live-text).
> **A fork opens with its copied history and a marker** (2026-10-01, [ADR 0029](../architecture/09-architecture-decisions.md)):
> the `thread_forked` event is a run of its own with a `vymalo.fork` activity, and every `STATE_SNAPSHOT` from it on says
> `thread.forkedFrom`; see [Forks](agui/forks.md#forks).
> **Working text and the answer** (2026-10-02, [ADR 0031](../architecture/09-architecture-decisions.md)): an
> agent's words may be marked by what they are for, `metadata["vymalo.purpose"]` `"working"` or `"answer"` on the
> `TEXT_MESSAGE_START`, and a live message that turns out to be working text says so on its `END`; see
> [The agent's words](agui/the-agent-s-words.md#the-agents-words).
> **When a message or a turn happened** (2026-10-07): the person's `TEXT_MESSAGE_START` and an invocation's `SUBAGENT_STARTED` say
> when the log event happened, `metadata["vymalo.at"]` (RFC 3339, the event's `at`). The runtime stamps a message with the time its
> frame reached the browser, which for a log read again (a reload, a shared link) is the moment of opening and the same for every
> message; a client that shows a time shows this one, and falls back to its own for an older orchestrator. The same key, the same
> time, in a shared thread's reader projection (the event's `at` is kept there, and an event a reader may not see is replaced by an
> inert one with the same `at`). No other event carries it: an activity says its own `at` in its content.
> **MCP servers attached to a thread** (2026-10-02, [ADR 0024](../architecture/09-architecture-decisions.md), MVP
> slice 8): `forwardedProps["vymalo.tools"]` on the run that creates a thread, the `tools_attached` and `tools_detached`
> events, a `vymalo.tools` activity and `thread.tools` in the state snapshot; see [Attaching MCP servers](agui/suggestions.md#attaching-mcp-servers).
>
> **A fork can be made by the run that sends its first message** (2026-10-03, [ADR 0042](../architecture/09-architecture-decisions.md),
> decisions 8 and 9, backend): `forwardedProps["vymalo.fork"]` on the run that creates the thread; see
> [A fork made with its first message](agui/forks.md#a-fork-made-with-its-first-message).
> **Mentions** (2026-10-02, [ADR 0026](../architecture/09-architecture-decisions.md), MVP slice 10, contract
> [`mentions-v1.md`](mentions-v1.md)): `forwardedProps["vymalo.mentions"]` on the run that carries a message, checked before
> anything is written (400, 422, 503), recorded as `user_message.mentions`, and shown as `metadata["vymalo.mentions"]` on the
> `TEXT_MESSAGE_START` of the message; see [Mentions](agui/forks.md#mentions).
> **Asked agents are subagents** (2026-10-03, [ADR 0026](../architecture/09-architecture-decisions.md), MVP slice 10,
> contract [`thread-tools-v1.md`](thread-tools-v1/ask-agent.md#ask_agent)): an agent the thread's agent asked with `ask_agent` is a
> `SUBAGENT_STARTED` named after it, `sub-ask-<n>`, nested by `parentSubagentRunId` under the one that asked, with a
> `vymalo.ask` activity; see [Asked agents as subagents](agui/asked-agents-as-subagents.md#asked-agents-as-subagents).
> **Child sessions are subagents** (2026-11-19, [ADR 0072](../architecture/09-architecture-decisions.md),
> slice S2e, contract [`child-sessions-v1.md`](child-sessions-v1.md)): a helper session the agent opened is a `SUBAGENT_STARTED` named
> after the helper, `sub-session-<seq>`, with a `vymalo.session` card and the child thread named in its metadata; see
> [Child sessions as subagents](agui/asked-agents-as-subagents.md#child-sessions-as-subagents).
> Spec facts were *verified 2026-09-29* against the pages linked.

> **Access tier** (2026-10-11, [ADR 0061](../architecture/09-architecture-decisions.md), contract
> [`access-tier-v1.md`](access-tier-v1.md), orchestrator and web built, the agent side is adam-rs's): `forwardedProps["vymalo.tier"]` on
> the run that carries a message, checked before anything is written, shown on `TEXT_MESSAGE_START.metadata["vymalo.tier"]` of the
> message, and the capabilities document's `custom[<access-tier/v1 URI>] = {tiers, default, maxTier?}`; see [Access tier](agui/forks.md#access-tier).

> **Locale** (2026-11-22, [ADR 0085](../architecture/09-architecture-decisions.md), contract
> [`locale-v1.md`](locale-v1.md), built on both sides: the orchestrator's, and the web's, which sends the page's own tag; adam lists it whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does, *verified 2026-11-27*): `forwardedProps["vymalo.locale"]` on the run
> that carries a message, a BCP 47 tag checked before anything is written (**400**), sent to an agent whose live card lists
> `locale/v1`. It is a hint: it is **not** on `TEXT_MESSAGE_START` and no activity is emitted for it, but the log records it on the
> `user_message` (the log is the state), so an export shows it.

> **Model pick** (2026-11-23, [ADR 0086](../architecture/09-architecture-decisions.md), contract
> [`model-pick-v1.md`](model-pick-v1.md), the orchestrator's side built; adam lists `model-pick/v1` when the deployment's profiles (`MODEL_ALIASES_FILE`) name models, which the stack's `chat` does (`compose.yaml`, `dev/model-profiles.json`, proven against the real chat by `dev/pick-real-e2e.sh`), *verified 2026-11-27*: adam-rs `9f90f1e` `crates/adam-service/src/config.rs` reads the file): `forwardedProps["vymalo.model"]`
> and `["vymalo.reasoningEffort"]` on the run that carries a message, checked against the agent's live card before anything is
> written (**422** `model_not_offered` / `reasoning_not_offered` with `offered`; not a hint); see [Model pick](agui/locale.md#model-pick).

> **Commands** (2026-11-19, [ADR 0079](../architecture/09-architecture-decisions.md), contract
> [`commands-v1.md`](commands-v1.md), the orchestrator's card read and capabilities key built, adam's side built, the web's `/` menu
> next): the capabilities document's `custom[<commands/v1 URI>] = {commands: [{name, description, argumentHint?}]}` while the live card
> lists the extension well formed. There is no inbound member: a command is the message's **text** (`/name <arguments>`), which the
> orchestrator logs and sends as it stands; see [Commands](agui/locale.md#commands).

## Endpoints

| Operation | Route | Standard? | Status |
|---|---|---|---|
| Run (create a thread, send a message, answer an interrupt, send an A2UI action) | `POST /agui/agents/{agentId}` | Yes: HTTP + SSE binding | Built |
| Attach, replay, follow across runs, resume | `GET /agui/threads/{threadId}/connect` | No: our extension ([Connect binding](agui/connect-binding.md#connect-binding)) | Built |
| Read a **page** of the replay, the newest turns first, or a catch-up | `GET /agui/threads/{threadId}/history` (and the two shared variants) | No: our extension ([`history.md`](history.md), [ADR 0059](../architecture/09-architecture-decisions.md)) | Built |
| Capabilities | `GET /agui/agents/{agentId}/capabilities` | Shape standard (`AgentCapabilities`), retrieval ours | Built |
| Follow a **shared** thread, read-only, signed in | `GET /agui/shared/{token}/connect` | No: our extension ([Reading a shared thread](agui/reading-a-shared-thread.md#reading-a-shared-thread), [ADR 0040](../architecture/09-architecture-decisions.md)) | Built |
| Follow a **public** shared thread, anybody | `GET /agui/public/shared/{token}/connect` | No: our extension, outside the identity layer | Built |
| Agent list, thread list and details, export, cancel, health | `/api/agents`, `/api/threads`, `/api/threads/{id}`, `/api/threads/{id}/export`, `/api/threads/{id}/cancel`, `/healthz`, `/readyz` | REST resource API |
| Legacy interaction (`createThread`, `postMessage`, `listEvents`, `streamEvents`) | `/api/threads…` | Removed on 2026-09-30 | Gone |

The default, and the only surface, is `ORCH_SURFACES=agui`: the AG-UI routes and the resource API. The four
legacy routes (`POST /api/threads`, `POST /api/threads/{id}/messages`, `GET /api/threads/{id}/events`
and `…/stream`) were deprecated on 2026-09-29 and removed on 2026-09-30: they answer 404 (`POST
/api/threads` answers 405, because its path also serves the thread list), and an `ORCH_SURFACES` that
still names `chat-api` stops the process at startup with an error that points here
([`bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#surfaces)). To start a thread and
send a message, `POST /agui/agents/{agentId}` with a thread id you mint; to read the log,
`GET /agui/threads/{threadId}/connect`. `{agentId}` may be an alias of an agent (`aliases` of `GET /api/agents`, [ADR 0049](../architecture/09-architecture-decisions.md)): the run is about that agent, a new thread is created under its `id`, and a thread made under the old name before the rename is continued (the URL names the same agent as its `agentId`, so no 409).

All `/agui/*` routes sit behind the edge identity (`X-Auth-Request-Email`, fail closed), except
`/agui/public/shared/…` ([Reading a shared thread](agui/reading-a-shared-thread.md#reading-a-shared-thread)). Every
pre-stream rejection is an RFC 9457 `application/problem+json` response; nothing is streamed
before the checks pass.

## The contract

[`chat.cstack`](../../orchestrator/schema/chat.cstack) (OpenAPI 3.1.0) describes these routes as `runAgent`, `connectThread`
and `getAgentCapabilities`, beside the resource API.

- **Schemas by reference.** `AgUiRunAgentInput`, `AgUiEvent` and `AgUiAgentCapabilities` are
  `$ref`s to `$defs/RunAgentInput`, `$defs/Event` and `$defs/AgentCapabilities` of the vendored
  schema, `orchestrator/crates/agui-proto/schema/ag-ui-1.0.schema.json`, by relative file path. The
  schema is not copied. *Verified 2026-09-29* against the
  [OpenAPI 3.1.0 specification](https://spec.openapis.org/oas/v3.1.0.html) (section 4.4: the Schema
  Object is a superset of JSON Schema 2020-12; section 4.7: relative references resolve against the
  document's URI), and by generating the web types from it with openapi-typescript 7.13.0.
- **Streams.** OpenAPI 3.1 cannot say what one server-sent message holds: `itemSchema` arrived in
  [3.2](https://spec.openapis.org/oas/v3.2.0.html) (*verified 2026-09-29*). The `text/event-stream`
  media type is `type: string`, and the item is `x-itemSchema` (`AgUiSseFrame`: `data` is one
  `AgUiEvent` as JSON text, `id` the resume `seq`), which a move to 3.2 renames.
- **Problems.** Every status in the table of each route above is documented with the `Problem`
  response, and only those: `orch-surface-agui`'s `tests/contract.rs` drives each operation over
  HTTP and fails when the statuses documented and the statuses answered differ, and validates every
  body and every frame against the contract's schemas (through the reference to the vendored one).
  One status is documented and not driven: a store that fails to read a thread, the 503 of
  `connectThread` (the in-memory store fails commits and creates only).
- **Removed operations.** `createThread`, `postMessage`, `listEvents` and `streamEvents` were
  `deprecated: true`, and answered with `Deprecation: @1790640000` (RFC 9745, an sf-date; *verified
  2026-09-29* against [RFC 9745](https://www.rfc-editor.org/rfc/rfc9745) section 2.1), from
  2026-09-29 until they were removed on 2026-09-30 (no `Sunset` and no `Link` were ever sent). The
  contract has none of them now, nor the `Deprecation` header component or the `NewThread` and
  `NewMessage` schemas. Its `Event` schemas remain: no operation returns an `Event`, but they describe
  the log this document projects, and `orch-api`'s `tests/contract.rs` validates real events and the
  goldens against them.
- **The web.** `pnpm gen:api` types the operations, and `src/lib/api/contract.typecheck.ts` holds
  deliberate mismatches for them.

## More of this page

These sections are on pages of their own:

- [Ids](agui/ids.md#ids)
- [Outbound: log event → AG-UI](agui/ids.md#outbound-log-event--ag-ui)
- [Outbound: log event → AG-UI (continued)](agui/outbound-log-event-ag-ui-continued.md)
- [Outbound: log event → AG-UI (continued)](agui/outbound-log-event-ag-ui-continued-2.md)
- [The agent's words](agui/the-agent-s-words.md)
- [Reasoning](agui/reasoning.md)
- [Inbound: AG-UI → core input](agui/reasoning.md#inbound-ag-ui--core-input)
- [Inbound: AG-UI → core input (continued)](agui/inbound-ag-ui-core-input-continued.md)
- [Inbound: AG-UI → core input (continued)](agui/inbound-ag-ui-core-input-continued-2.md)
- [Sending while an agent works](agui/inbound-ag-ui-core-input-continued-2.md#sending-while-an-agent-works)
- [An agent that is asleep](agui/inbound-ag-ui-core-input-continued-2.md#an-agent-that-is-asleep)
- [Verification (the gate)](agui/verification-the-gate.md#verification-the-gate)
- [The agent's checks artifact](agui/the-agent-s-checks-artifact.md)
- [Nested steps](agui/the-agent-s-checks-artifact.md#nested-steps)
- [Asked agents as subagents](agui/asked-agents-as-subagents.md#asked-agents-as-subagents)
- [Child sessions as subagents](agui/asked-agents-as-subagents.md#child-sessions-as-subagents)
- [A person starts, sends and closes a session](agui/a-person-starts-sends-and-closes-a-session.md#a-person-starts-sends-and-closes-a-session)
- [Token usage](agui/a-person-starts-sends-and-closes-a-session.md#token-usage)
- [Titles](agui/a-person-starts-sends-and-closes-a-session.md#titles)
- [Descriptions](agui/a-person-starts-sends-and-closes-a-session.md#descriptions)
- [Suggestions](agui/suggestions.md#suggestions)
- [Attaching MCP servers](agui/suggestions.md#attaching-mcp-servers)
- [Forks](agui/forks.md#forks)
- [Mentions](agui/forks.md#mentions)
- [Access tier](agui/forks.md#access-tier)
- [Locale](agui/locale.md#locale)
- [Model pick](agui/locale.md#model-pick)
- [Commands](agui/locale.md#commands)
- [The UI catalog](agui/locale.md#the-ui-catalog)
- [Chat contract of an application client](agui/locale.md#chat-contract-of-an-application-client)
- [Run binding](agui/run-binding.md#run-binding)
- [Connect binding](agui/connect-binding.md#connect-binding)
- [Compact answers](agui/connect-binding.md#compact-answers)
- [Reading a shared thread](agui/reading-a-shared-thread.md#reading-a-shared-thread)
- [Capabilities document](agui/reading-a-shared-thread.md#capabilities-document)
- [A2UI (generative UI)](agui/a2ui-generative-ui.md#a2ui-generative-ui)
- [Actions](agui/actions.md)
- [`vymalo.*` schemas](agui/actions.md#vymalo-schemas)
- [vymalo.* schemas (continued)](agui/vymalo-schemas-continued.md)
- [vymalo.* schemas (continued)](agui/vymalo-schemas-continued-2.md)
- [Worked example](agui/vymalo-schemas-continued-2.md#worked-example)
