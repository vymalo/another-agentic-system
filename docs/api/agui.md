# AG-UI binding

How the orchestrator speaks [AG-UI 1.0](https://docs.ag-ui.com/spec/1.0/index.md) to people
([ADR 0012](../architecture/09-architecture-decisions.md)), and how generative UI travels
([ADR 0013](../architecture/09-architecture-decisions.md)). The event log is the only source of truth:
every frame below is a function of the log. The resource API (agents, threads, cancel, health)
stays in [`chat.cstack`](../../orchestrator/schema/chat.cstack).

Status: **built** (2026-09-29). The legacy chat API was removed on 2026-09-30.

Built: the wire types (`orch-agui-proto`) and both directions of the mapping below as pure code (`orch-agui-projection`). Both are tested against the vendored schema and the reference client.

Built too: the three routes of `orch-surface-agui`. They are the **run route** (`POST /agui/agents/{agentId}`, see [Run binding](agui/run-binding/run-binding.md#run-binding)), the **connect stream** (`GET /agui/threads/{threadId}/connect`, see [Connect binding](agui/connect-binding/connect-binding.md#connect-binding)) and the **capabilities document** (`GET /agui/agents/{agentId}/capabilities`, see [Capabilities document](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)). All are tested end to end, and the connect stream also with a replica killed under it.

The three routes are operations of [`chat.cstack`](../../orchestrator/schema/chat.cstack) ([The contract](#the-contract)). The four legacy operations it used to deprecate are gone.

The **web runs on it** (2026-09-29): `@assistant-ui/react-ag-ui` over a `ThreadAgent` that follows the connect stream and sends runs to the run route, see [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#the-chat-layer).

**A2UI is relayed by the orchestrator** (2026-09-29): surfaces from agents, actions from users, capability detection, see [A2UI](agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui).

**The web renders it** (2026-09-29): a validator, a shadcn vocabulary and actions on a user gesture only, see [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a2ui-surfaces).

How it is served, as diagrams: [architecture](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#ag-ui-how-it-is-served) and [orchestrator: live updates](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#live-updates).

**The verification gate is projected** (2026-09-30, [ADR 0018](../architecture/09-architecture-decisions.md), MVP slice 3). A run stays open while the work is verified. The gate shows as `vymalo.check` and `vymalo.rework` activities, `job` in the `STATE_SNAPSHOT` and `RUN_ERROR` `checks_failed`. A run asks for the gate in `forwardedProps["vymalo.gate"]`. See [Verification](agui/verification-the-gate/verification-the-gate.md#verification-the-gate).

**A verifier agent appears as a subagent of its own** (2026-09-30, MVP slice 10). See [The verifier as a subagent](agui/the-agent-s-checks-artifact/the-agents-checks-artifact-3.md#the-verifier-as-a-subagent). The web renders it since MVP slice 4 (2026-09-30).

**CI reports are projected** (2026-09-30, [ADR 0017](../architecture/09-architecture-decisions.md), MVP slice 7): each report is a `vymalo.ci` activity, see [CI results](agui/verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci). The web renders it since MVP slice 8 (2026-09-30).

**The UI's component catalog is accepted** (2026-10-01, [ADR 0023](../architecture/09-architecture-decisions.md), MVP slice 3). It is `forwardedProps["vymalo.uiCatalog"]` on a run, the `ui_catalog` event, and `thread.uiCatalog` in the state snapshot. See [The UI catalog](agui/locale/commands-3.md#the-ui-catalog).

**Live text** (2026-10-01, [ADR 0027](../architecture/09-architecture-decisions.md), MVP slice 6). The words of a reply that is still being written are frames that are not in the log. They are never resume points. They are merged by message id with the final message. The run response and the connect stream carry them. The overlay is `orch-agui-projection`'s, and the pieces come from the dispatcher that holds the agent's stream, over the wakeup port. See [Live text](agui/the-agent-s-words/the-agents-words-6.md#live-text).

**A fork opens with its copied history and a marker** (2026-10-01, [ADR 0029](../architecture/09-architecture-decisions.md)). The `thread_forked` event is a run of its own with a `vymalo.fork` activity. Every `STATE_SNAPSHOT` from it on says `thread.forkedFrom`. See [Forks](agui/forks/forks.md#forks).

**Working text and the answer** (2026-10-02, [ADR 0031](../architecture/09-architecture-decisions.md)): an agent's words may be marked by what they are for. That is `metadata["vymalo.purpose"]` `"working"` or `"answer"` on the `TEXT_MESSAGE_START`. A live message that turns out to be working text says so on its `END`. See [The agent's words](agui/the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words).

**When a message or a turn happened** (2026-10-07). The person's `TEXT_MESSAGE_START` and an invocation's `SUBAGENT_STARTED` say when the log event happened, in `metadata["vymalo.at"]` (RFC 3339, the event's `at`). The runtime stamps a message with the time its frame reached the browser. For a log read again (a reload, a shared link) that is the moment of opening, the same for every message. A client that shows a time shows this one, and falls back to its own for an older orchestrator. A shared thread's reader projection has the same key. There the event's `at` is kept, and an event a reader may not see is replaced by an inert one with the same `at`. No other event carries it: an activity says its own `at` in its content.

**MCP servers attached to a thread** (2026-10-02, [ADR 0024](../architecture/09-architecture-decisions.md), MVP slice 8). It is `forwardedProps["vymalo.tools"]` on the run that creates a thread. Its events are `tools_attached` and `tools_detached`. It adds a `vymalo.tools` activity and `thread.tools` in the state snapshot. See [Attaching MCP servers](agui/suggestions/suggestions-3.md#attaching-mcp-servers).

**A fork can be made by the run that sends its first message** (2026-10-03, [ADR 0042](../architecture/09-architecture-decisions.md), decisions 8 and 9, backend). It is `forwardedProps["vymalo.fork"]` on the run that creates the thread. See [A fork made with its first message](agui/forks/a-fork-made-with-its-first-message.md#a-fork-made-with-its-first-message).

**Mentions** (2026-10-02, [ADR 0026](../architecture/09-architecture-decisions.md), MVP slice 10, contract [`mentions-v1.md`](mentions-v1.md)): `forwardedProps["vymalo.mentions"]` on the run that carries a message. It is checked before anything is written (400, 422, 503), recorded as `user_message.mentions`, and shown as `metadata["vymalo.mentions"]` on the `TEXT_MESSAGE_START` of the message. See [Mentions](agui/forks/mentions.md#mentions).

**Parts of a message** (2026-12-06, [ADR 0128](../architecture/09-architecture-decisions.md), contract [`message-parts-v1.md`](message-parts-v1.md)). A run that carries a message may name data and the ids of uploaded files in `forwardedProps["vymalo.parts"]`. The setting `chat.parts` is on by default. When a deployment sets it to `false`, a run that names a part is refused with `422 parts_unavailable`. The message shows its parts in `metadata["vymalo.parts"]` on its `TEXT_MESSAGE_START`. An agent that takes files lists `vymalo.inputModes` in its capabilities.

**Asked agents are subagents** (2026-10-03, [ADR 0026](../architecture/09-architecture-decisions.md), MVP slice 10, contract [`thread-tools-v1.md`](thread-tools-v1/ask-agent.md#ask_agent)). An agent the thread's agent asked with `ask_agent` is a `SUBAGENT_STARTED` named after it, `sub-ask-<n>`. It is nested by `parentSubagentRunId` under the one that asked, with a `vymalo.ask` activity. See [Asked agents as subagents](agui/asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents).

**Child sessions are subagents** (2026-11-19, [ADR 0072](../architecture/09-architecture-decisions.md), slice S2e, contract [`child-sessions-v1.md`](child-sessions-v1.md)): a helper session the agent opened is a `SUBAGENT_STARTED` named after the helper, `sub-session-<seq>`. It has a `vymalo.session` card and the child thread named in its metadata. See [Child sessions as subagents](agui/asked-agents-as-subagents/child-sessions-as-subagents.md#child-sessions-as-subagents).

Spec facts were *verified 2026-09-29* against the pages linked.

> **Access tier** (2026-10-11, [ADR 0061](../architecture/09-architecture-decisions.md), contract
> [`access-tier-v1.md`](access-tier-v1.md), orchestrator and web built, the agent side is adam-rs's): `forwardedProps["vymalo.tier"]` on
> the run that carries a message, checked before anything is written, shown on `TEXT_MESSAGE_START.metadata["vymalo.tier"]` of the
> message, and the capabilities document's `custom[<access-tier/v1 URI>] = {tiers, default, maxTier?}`; see [Access tier](agui/forks/mentions-3.md#access-tier).

> **Locale** (2026-11-22, [ADR 0085](../architecture/09-architecture-decisions.md), contract
> [`locale-v1.md`](locale-v1.md), built on both sides: the orchestrator's, and the web's, which sends the page's own tag; adam lists it whenever `DEFAULT_LOCALE` is set, which the stack's `chat` does, *verified 2026-11-27*): `forwardedProps["vymalo.locale"]` on the run
> that carries a message, a BCP 47 tag checked before anything is written (**400**), sent to an agent whose live card lists
> `locale/v1`. It is a hint: it is **not** on `TEXT_MESSAGE_START` and no activity is emitted for it, but the log records it on the
> `user_message` (the log is the state), so an export shows it.

> **Model pick** (2026-11-23, [ADR 0086](../architecture/09-architecture-decisions.md), contract
> [`model-pick-v1.md`](model-pick-v1.md), the orchestrator's side built; adam lists `model-pick/v1` when the deployment's profiles (`MODEL_ALIASES_FILE`) name models, which the stack's `chat` does (`compose.yaml`, `dev/model-profiles.json`, proven against the real chat by `dev/pick-real-e2e.sh`), *verified 2026-11-27*: adam-rs `9f90f1e` `crates/adam-service/src/config.rs` reads the file): `forwardedProps["vymalo.model"]`
> and `["vymalo.reasoningEffort"]` on the run that carries a message, checked against the agent's live card before anything is
> written (**422** `model_not_offered` / `reasoning_not_offered` with `offered`; not a hint); see [Model pick](agui/locale/locale-3.md#model-pick).

> **Commands** (2026-11-19, [ADR 0079](../architecture/09-architecture-decisions.md), contract
> [`commands-v1.md`](commands-v1.md), the orchestrator's card read and capabilities key built, adam's side built, the web's `/` menu
> next): the capabilities document's `custom[<commands/v1 URI>] = {commands: [{name, description, argumentHint?}]}` while the live card
> lists the extension well formed. There is no inbound member: a command is the message's **text** (`/name <arguments>`), which the
> orchestrator logs and sends as it stands; see [Commands](agui/locale/commands.md#commands).

## Endpoints

| Operation | Route | Standard? | Status |
|---|---|---|---|
| Run (create a thread, send a message, answer an interrupt, send an A2UI action) | `POST /agui/agents/{agentId}` | Yes: HTTP + SSE binding | Built |
| Attach, replay, follow across runs, resume | `GET /agui/threads/{threadId}/connect` | No: our extension ([Connect binding](agui/connect-binding/connect-binding.md#connect-binding)) | Built |
| Read a **page** of the replay, the newest turns first, or a catch-up | `GET /agui/threads/{threadId}/history` (and the two shared variants) | No: our extension ([`history.md`](history.md), [ADR 0059](../architecture/09-architecture-decisions.md)) | Built |
| Capabilities | `GET /agui/agents/{agentId}/capabilities` | Shape standard (`AgentCapabilities`), retrieval ours | Built |
| Follow a **shared** thread, read-only, signed in | `GET /agui/shared/{token}/connect` | No: our extension ([Reading a shared thread](agui/reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread), [ADR 0040](../architecture/09-architecture-decisions.md)) | Built |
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
`/agui/public/shared/…` ([Reading a shared thread](agui/reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)). Every
pre-stream rejection is an RFC 9457 `application/problem+json` response; nothing is streamed
before the checks pass.

## The contract

[`chat.cstack`](../../orchestrator/schema/chat.cstack) describes these routes as the procedures `runAgent`, `connectThread` and
`getAgentCapabilities`, beside the resource API; [the chat API reference](reference.md) lists them all. A client calls
`POST /rpc/procedure.<name>` ([ADR 0125](../architecture/09-architecture-decisions.md)); the `/agui/*` routes themselves are gone.

- **The run input stays JSON.** `runAgent` takes the AG-UI `RunAgentInput` as its argument `body`, typed `Json`: its messages are a
  union the schema language cannot say. The vendored schema, `orchestrator/crates/agui-proto/schema/ag-ui-1.0.schema.json`, is
  not copied into the contract.
- **Streams.** `runAgent`, `connectThread` and `connectSharedThread` are streams of `AguiFrame`, the compact items of
  [ADR 0118](../architecture/09-architecture-decisions.md). `[1, id, event]` is an event (`id` is the resume `seq`). `[2, seq]` is
  a cursor and `[6]` is a keep-alive. A refusal before the first frame is the stream's one item, an error.
- **Removed operations.** `createThread`, `postMessage`, `listEvents` and `streamEvents` were deprecated on 2026-09-29 and removed
  on 2026-09-30. No operation returns the log's own `Event`; the log is what this document projects.

## More of this page

These sections are on pages of their own:

- [Ids](agui/ids/ids.md#ids)
- [Outbound: log event → AG-UI](agui/ids/outbound-log-event--ag-ui.md#outbound-log-event--ag-ui)
- [Outbound: log event → AG-UI (continued)](agui/outbound-log-event-ag-ui-continued.md)
- [Outbound: log event → AG-UI (continued)](agui/outbound-log-event-ag-ui-continued-2.md)
- [The agent's words](agui/the-agent-s-words.md)
- [Reasoning](agui/reasoning.md)
- [Inbound: AG-UI → core input](agui/reasoning/inbound-ag-ui--core-input.md#inbound-ag-ui--core-input)
- [Inbound: AG-UI → core input (continued)](agui/inbound-ag-ui-core-input-continued.md)
- [Inbound: AG-UI → core input (continued)](agui/inbound-ag-ui-core-input-continued-2.md)
- [Sending while an agent works](agui/inbound-ag-ui-core-input-continued-2/sending-while-an-agent-works.md#sending-while-an-agent-works)
- [An agent that is asleep](agui/inbound-ag-ui-core-input-continued-2/an-agent-that-is-asleep.md#an-agent-that-is-asleep)
- [Verification (the gate)](agui/verification-the-gate/verification-the-gate.md#verification-the-gate)
- [The agent's checks artifact](agui/the-agent-s-checks-artifact.md)
- [Nested steps](agui/the-agent-s-checks-artifact/the-verifier-as-a-subagent-5.md#nested-steps)
- [Asked agents as subagents](agui/asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents)
- [Child sessions as subagents](agui/asked-agents-as-subagents/child-sessions-as-subagents.md#child-sessions-as-subagents)
- [A person starts, sends and closes a session](agui/a-person-starts-sends-and-closes-a-session/a-person-starts-sends-and-closes-a-session.md#a-person-starts-sends-and-closes-a-session)
- [Token usage](agui/a-person-starts-sends-and-closes-a-session/token-usage.md#token-usage)
- [Titles](agui/a-person-starts-sends-and-closes-a-session/titles.md#titles)
- [Descriptions](agui/a-person-starts-sends-and-closes-a-session/descriptions.md#descriptions)
- [Suggestions](agui/suggestions/suggestions.md#suggestions)
- [Attaching MCP servers](agui/suggestions/suggestions-3.md#attaching-mcp-servers)
- [Forks](agui/forks/forks.md#forks)
- [Mentions](agui/forks/mentions.md#mentions)
- [Access tier](agui/forks/mentions-3.md#access-tier)
- [Locale](agui/locale/locale.md#locale)
- [Model pick](agui/locale/locale-3.md#model-pick)
- [Commands](agui/locale/commands.md#commands)
- [The UI catalog](agui/locale/commands-3.md#the-ui-catalog)
- [Chat contract of an application client](agui/locale/chat-contract-of-an-application-client.md#chat-contract-of-an-application-client)
- [Run binding](agui/run-binding/run-binding.md#run-binding)
- [Connect binding](agui/connect-binding/connect-binding.md#connect-binding)
- [Compact answers](agui/connect-binding/compact-answers.md#compact-answers)
- [Reading a shared thread](agui/reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)
- [Capabilities document](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)
- [A2UI (generative UI)](agui/a2ui-generative-ui/a2ui-generative-ui.md#a2ui-generative-ui)
- [Actions](agui/actions.md)
- [`vymalo.*` schemas](agui/actions/vymalo-schemas.md#vymalo-schemas)
- [vymalo.* schemas (continued)](agui/vymalo-schemas-continued.md)
- [vymalo.* schemas (continued)](agui/vymalo-schemas-continued-2.md)
- [Worked example](agui/vymalo-schemas-continued-2/worked-example.md#worked-example)
