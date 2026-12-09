---
sidebarTitle: "3 · Context and scope"
---

# Context and scope

It hosts no agents. It drives anything that speaks A2A, uses tools over MCP,
reacts to webhooks, and can be driven the same way.

## The system and its neighbours

```mermaid
flowchart LR
  accTitle: Context: another-agentic-system, its users and the systems it talks to
  you((You)) -- browser --> edge[Edge proxy<br/>oauth2-proxy]
  edge -- UI --> cp[Web chat surface<br/>Next.js + assistant-ui]
  edge -- "/rpc/*, /public/rpc/*, probes, downloads" --> orch[Orchestrator<br/>stateless Rust replicas]
  orch <--> db[(Postgres / CNPG<br/>chat · threads · outbox)]
  orch -- A2A --> agents[Agents — any A2A host<br/>another-agentic-platform · kagent · …]
  agents -- push branch --> git[(git → PR)]
  ext[Other systems · MCP clients · webhooks · timers] -- A2A / MCP / HTTP --> orch
  orch -- MCP --> tools[Tools: GitHub, docs, search…]
  orch -- OpenAI-compatible --> gw[Model endpoint<br/>EAIG / Agent Router · AISIX · …]
```

Everything drawn is built. The tools are the servers a deployment lists, relayed to agents. The model endpoint is the model gateway, for thread titles, descriptions and suggestions. The orchestrator signs each call with its own leaf. Each call carries the person's signed prompt. The orchestrator holds no model key. The web serves the UI only; the browser talks to the
orchestrator through the edge. Component, request and state diagrams:
[Architecture](../architecture.md).

## It is symmetric

The orchestrator is meant to be simultaneously a server and a client of each
protocol:

| Protocol | As a server (input) | As a client (output) | Status |
|---|---|---|---|
| A2A | Other agents hand it jobs | Delegates each thread to a configured A2A agent, whatever hosts it | ⚠️ partial · Client **built** (`orch-agent-a2a`); server **planned** (`orch-surface-a2a`, ADR 0012) |
| MCP | Claude Code, opencode or any MCP client can `start_job`, `get_job`, `wait_for_job`, `answer`, `cancel_job`, `list_agents` | Calls tools: GitHub, docs, search, … | ⚠️ partial · Server: **built** (`orch-surface-mcp`: `start_job`, `get_job`, `wait_for_job` with progress notifications, `answer`, `cancel_job` and `list_agents`, over streamable HTTP, stateless, with bearer tokens, going straight to `App` and not through the inbox, [ADR 0019](09-architecture-decisions.md)); client: the port (`ToolServerClient`) and its MCP implementation (`orch-tools-mcp`) are **built** ([ADR 0024](09-architecture-decisions.md)); the relay that calls the servers a person attached, for the agent, on the thread-tools endpoint is **built** (`orch-surface-thread-tools`, `src/relay/`, feature `tool-relay`; ADR 0024, and for a person's own servers ADR 0046; *verified 2026-11-27* against `orchestrator/bin/orchestrator/Cargo.toml` and `dev/tools-e2e.sh`) |
| AG-UI | The web, or any AG-UI client, `POST`s a `RunAgentInput` (a message, an answer by `resume`, an A2UI action) and attaches to a thread's connect stream | Streams the event log as AG-UI events: text, activities (status, artifacts, A2UI surfaces), interrupts, subagent invocations, run outcomes | 🧪 experimental · **Built** (`orch-surface-agui` over `orch-agui-projection` and `orch-agui-proto`; the default surface). See [Live updates](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/orchestrator.md#live-updates) |
| Chat API (legacy) | Old clients `POST` messages (`createThread`, `postMessage`) | Served the log as its own `Event` JSON over SSE (`listEvents`, `streamEvents`) | ➖ retired · **Removed** on 2026-09-30 (`orch-surface-chat-api` and its feature are gone; naming `chat-api` in `ORCH_SURFACES` is a startup error). AG-UI is the one user-facing door |
| Webhooks | CI results: GitHub (HMAC) and a generic signed shape, through the inbox; Slack events are not designed yet | Slack posts, outgoing webhooks | ⚠️ partial · **Built** (`orch-surface-webhook`): the generic signed shape (`POST /webhooks/ci`, MVP slice 6) and the GitHub adapter (`POST /webhooks/github`, slice 9) ([ADR 0017](09-architecture-decisions.md), [`api/webhooks.md`](../api/webhooks.md)). The route verifies the signature, calls `App::receive`, which stores the report, and the `InboxWorker` applies it |
| Timers | Scheduled events: the CI and verifier deadlines, and a person's schedules (cron and one-shot) | Schedules new timers (`Schedule`) | ⚠️ partial · **Built** (MVP slice 5): timers are inbox rows, armed by `Schedule` in the commit that asks for it and applied by the `InboxWorker` as `TimerFired` ([ADR 0016](09-architecture-decisions.md)). The CI and verifier deadlines are timers. A person's schedules (issue #414) are not inbox timers: a schedule has no thread until its first firing, so the due time is a column that the schedule worker reads and moves with one compare and swap ([schedules](../api/schedules-v1.md)). When the agent's card lists `schedules/v1`, the agent keeps the clock instead, and the worker reads its firings by `ListTasks` ([schedules](../api/schedules-v1.md)) |

::: in-depth The mounted surfaces, and the event origin and reply (design)

The chat's user-facing protocol is **AG-UI 1.0**, a pure projection of the event log
([ADR 0012](09-architecture-decisions.md), binding in [`api/agui.md`](../api/agui.md)). Since 0.18 the whole chat API is
served as **CrateStack RPC** ([ADR 0125](09-architecture-decisions.md)): `/rpc/procedure.<name>` behind the identity layer
(`schema/chat.cstack`). `/public/rpc/procedure.<name>` is behind the public routes' rate limit, with no identity
(`schema/public.cstack`). Both speak CBOR or JSON, with compact keys for a client that offers them. The four AG-UI streams (`runAgent`
and the three connects) are `application/cbor-seq` streams of frames. The export, the files and the downloads are procedures too, since 0.33
([ADR 0133](09-architecture-decisions.md)): a file is a stream of `FileFrame`, and an upload is the argument `data`. What stays a plain
route is what is not a call. That is the probes and metrics, the OAuth callback, the client metadata, the API catalogue, the webhooks
and `/mcp`. Each inbound surface (AG-UI, later
A2A) is an adapter crate behind a Cargo feature, and which ones are mounted is configuration
(`ORCH_SURFACES`, default `agui`). **Built:**

- the mechanism;
- the `agui` surface: the run route, the connect stream and the capabilities document;
- the `mcp` surface: a machine route with bearer tokens, off unless named;
- `webhook-generic` and `webhook-github`: machine routes.

**Planned:** `a2a`. The legacy `chat-api` surface was removed on
2026-09-30 ([ADR 0012](09-architecture-decisions.md)).

*Design, not built:* every event records its **origin**, and a `Reply` command goes back to
wherever the request came from. A job started over A2A gets A2A task updates. One started over MCP
gets MCP progress notifications. One started in the chat gets chat messages. The first step toward it is
**built**: `user_message` gains `origin: agui | mcp` (`orch_core::Origin`; `agui`, the default, is not written, so
older logs read as before; [ADR 0019](09-architecture-decisions.md)). Today every log event
records an `Actor`: `user`, `agent` or `system`. The only reply channel is the thread's own
event log, which every surface reads.

:::

## Agent hosts

This system does not care where an agent runs. Known hosts:

adam-coder, another-agentic-platform and kagent are the hosts known today, and any other A2A server works too.

::: in-depth Known hosts and what each adds

| Host | What it adds |
|---|---|
| **adam-coder** (default agent, shown as **Adam**, [ADR 0049](09-architecture-decisions.md)) | An A2A 1.0 agent that clones a repository, works on a branch, runs the checks, pushes and opens a pull request. It is the default because it is the first entry of `AGENTS_FILE`; the orchestrator has no code path of its own for it. Published as an image (about 2.9 GB, `linux/amd64`). ([ADR 0014](09-architecture-decisions.md), [The default agent](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#the-default-agent)) |
| **another-agentic-platform** (first-class) | Versioned agent services, release channels, scale-to-zero runtimes, per-run worktrees, credential broker. Its coding harness is ADK-Rust driving `opencode acp`. When a target comes from the platform, this system offers **release selection** through the platform's A2A extension. ([ADR 0008](09-architecture-decisions.md)) |
| **kagent** | Declarative agents on Kubernetes, reached over A2A 1.0: kagent 0.10 at `/api/a2a/{namespace}/{name}` when the client sends `A2A-Version: 1.0` (an agent is a plain Deployment), and kagent 1.x at `/agents/{namespace}/{name}` (alpha, on Agent Substrate). [`dev/kagent-e2e.sh`](../../dev/README.md) is the scenario (`KAGENT_VERSION=0.10` or `1.x`, written 2026-10-07 against `v0.10.3` and `v1.0.0-alpha8`, **not yet run**): plain A2A, no extension of ours, so no steps, streamed text, UI surfaces, release channels or thread tools; kagent's default authentication reads no credential; a paused task reaches the person as its question only (kagent's HITL extension is not activated); and **a first message names no contextId** ([ADR 0055](09-architecture-decisions.md)): kagent assigns the contextId and refuses one it did not (from its source), so the thread's binding adopts the one it answers with, and every later message is sent in it. |
| **Anything else** | Any A2A server. |

:::
