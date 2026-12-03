# another-agentic-system

<img src="web/public/brand/panda.svg" alt="A boring giant panda in three colours, the mark of another-agentic-system" width="96" height="96" align="right">

A protocol-agnostic **orchestration layer** for multi-agent work. You start a
job from a chat — or another system starts one over A2A, MCP or a webhook.
An agent works it (and may ask the other agents you mentioned), the system
verifies it against real checks, and a pull request comes back. You read the
chat surface. Planner-led parallel work and reviewer agents are post-MVP.

Documentation site: <https://vymalo.github.io/another-agentic-system/>

> **Status, 2026-10-03: the MVP is complete against its build order** — the orchestrator
> (`orchestrator/`) and the chat surface (`web/`) carry every slice of the [MVP](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md) and every
> requirement of the [vision](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/vision.md) that is not listed there as post-MVP: a live registry of agents, rich
> answers and questions through the web's own components, tools attached to a conversation, several agents in one
> message by mention, nested steps, workspaces and the devcontainer contract for the coder (the dev path was removed
> from this stack on 2026-11-19: [ADR 0028](docs/architecture/09-architecture-decisions.md)), writing while an agent works, forks,
> files, roles. **Complete is not accepted.** Everything is proven on mocks (WireMock agents, a scripted model, mock
> GitHub, search, registry and sign-in) by the scenario scripts of [`dev/`](dev/README.md) and by tests; nothing was run
> against a live model, GitHub.com, the platform or a live web page (the browser agent of [ADR 0057](docs/architecture/09-architecture-decisions.md)
> reads a local page; the browser in the football example is still a mock), and the owner, who judged the first build "not ready" on 2026-10-01, has not tried this state.
> What is built and how it is proven, requirement by requirement: [vision](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/vision.md#requirement-by-requirement-2026-10-03);
> what is post-MVP: [MVP](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md#post-mvp); the decision: [ADR 0037](docs/architecture/09-architecture-decisions.md)
> (proposed). What exists, with diagrams: [Architecture: as built](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#as-built).
> Decisions are recorded as ADRs; what is not yet verified is listed in
> [open questions](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/open-questions.md).

It hosts no agents. It drives anything that speaks A2A, uses tools over MCP,
reacts to webhooks, and can be driven the same way. Its processes are
stateless; the only durable state is the job ledger and event log (the chat)
in Postgres.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="web/e2e/__screens__/desktop-dark-done-pull-request.png">
  <img src="web/e2e/__screens__/desktop-light-done-pull-request.png" alt="A finished job in the chat. Left: the thread list. Middle: the coder’s answer under the line “9 steps · 4s”, with a code block and a pull request card with a View pull request button. Right: the Activity panel listing the steps, from reading the code to the passing checks and the opened pull request." width="720">
</picture>

*A finished job in the chat surface: the answer and its pull request in the middle, the steps the agent took in the panel on the right, the threads on the left. The screenshot is from the web’s own mock server (`pnpm screens`), not from the compose stack. More screens, phone layouts included: [`web/README.md`](web/README.md#what-it-looks-like).*

## In one picture

```mermaid
flowchart LR
  you((You)) -- browser --> edge[Edge proxy<br/>oauth2-proxy]
  edge -- UI --> cp[Web chat surface<br/>Next.js + assistant-ui]
  edge -- "/api/*, /agui/*" --> orch[Orchestrator<br/>stateless Rust replicas]
  orch <--> db[(Postgres / CNPG<br/>chat · threads · outbox)]
  orch -- A2A --> agents[Agents — any A2A host<br/>another-agentic-platform · kagent · …]
  agents -- push branch --> git[(git → PR)]
  ext[Other systems · MCP clients · webhooks · timers] -- A2A / MCP / HTTP --> orch
  orch -- MCP --> tools[Tools: GitHub, docs, search…]
  orch -- OpenAI-compatible --> gw[Model endpoint<br/>EAIG / Agent Router · AISIX · …]
```

Everything drawn is built (tools are the servers a deployment lists, relayed to agents; the model endpoint is the orchestrator's own, for thread titles and descriptions). The web serves the UI only; the browser talks to the
orchestrator through the edge. Component, request and state diagrams:
[Architecture](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/architecture.md#as-built).

## Features

✅ built and tested in CI · ⚠️ built, but partial or not yet proven end to end · 🚧 being built · 📋 planned · ⏸️ on hold. Updated with every change that moves a row.

*Checked against `main` on 2026-11-27.* A row is ✅ only when CI runs it on the real dependency it names: Postgres, the
real oauth2-proxy, RustFS, OpenBao, a kind cluster, kagent. A row proven on mock agents, a scripted model, a mock GitHub,
registry or sign-in, or on the web's mock server, is ⚠️ and says *mocks only*. No live model, GitHub.com, platform or live
web page was used for any row, and the owner has not accepted this state. The 37 scenarios of
[`dev/e2e-all.sh`](dev/e2e-all.sh) passed in CI on 2026-11-27 (Coder E2E run 45977668014, at `dbafabb`; see [`dev/`](dev/README.md)).

| Area | Feature | Status | Notes |
|---|---|---|---|
| Orchestrator | Stateless processes on one event log: the job ledger, the inbox, the outbox; a control plane and workers | ✅ | Postgres 19 conformance suite in CI; [`dev/split-e2e.sh`](dev/split-e2e.sh) kills the worker that holds a task (its agents are mocks). [ADR 0001](docs/architecture/09-architecture-decisions.md), [0016](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | Dispatcher: leases and a fair share per person | ✅ | The fair claim tested on Postgres in CI. [ADR 0066](docs/architecture/09-architecture-decisions.md) (proposed) |
| Orchestrator | The SQL adapters keep their rules in the database: a function for each mutation that carries one, views for such reads, PostgreSQL 18 at least | 🚧 | Slice P0 built (2026-11-27): a server below PostgreSQL 18 is refused before any DDL (exit 78), the SQLSTATE class `OR` is read by both PostgreSQL adapters, CI runs the store suites on 18.7 and 19.0, the chart refuses an older image; no function or view has moved yet (P1 next). [ADR 0107](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | A2A 1.0 client: one context per thread, the agent assigns it, tasks followed to the end | ✅ | Against the pinned adam image and real kagent 0.10 and 1.x in kind; the models are scripted. [ADR 0021](docs/architecture/09-architecture-decisions.md), [0055](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | Live text, and nested steps with their input and output | ⚠️ | Mocks only: the pinned adam image on a scripted model, [`dev/coder-e2e.sh`](dev/coder-e2e.sh). [ADR 0025](docs/architecture/09-architecture-decisions.md), [0027](docs/architecture/09-architecture-decisions.md), [0030](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | Verification gate, bounded rework loop, verifier agent, CI results by webhook (generic and GitHub) | ⚠️ | Mocks only: [`dev/verify-e2e.sh`](dev/verify-e2e.sh), [`dev/verifier-e2e.sh`](dev/verifier-e2e.sh), [`dev/ci-e2e.sh`](dev/ci-e2e.sh); no real GitHub webhook. [ADR 0017](docs/architecture/09-architecture-decisions.md), [0018](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | Driven over MCP: tools, bearer tokens, `wait_for_job` | ⚠️ | Mocks only: [`dev/mcp-e2e.sh`](dev/mcp-e2e.sh). OIDC on this surface is planned. [ADR 0019](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | Thread titles and descriptions from a model of the orchestrator's own | ⚠️ | Mocks only (a scripted model): [`dev/title-e2e.sh`](dev/title-e2e.sh), [`dev/description-e2e.sh`](dev/description-e2e.sh). [ADR 0035](docs/architecture/09-architecture-decisions.md) |
| Orchestrator | One YAML configuration, secrets by reference; JSON or CBOR bodies | ✅ | Unit, API and doc-example tests in CI, green on `main` (Orchestrator run 45997532780 at `63e0f92`, *verified 2026-11-27*); no hot reload. [ADR 0034](docs/architecture/09-architecture-decisions.md), [0102](docs/architecture/09-architecture-decisions.md) |
| Chat | The chat web over AG-UI 1.0: streaming, follow-ups, cancel, reconnect, a long thread opening at its end | ⚠️ | A real browser against the real orchestrator on Postgres with fake agents (`system.yml`), and Playwright on the web's mock server; never against a live agent. [ADR 0012](docs/architecture/09-architecture-decisions.md), [0059](docs/architecture/09-architecture-decisions.md) |
| Chat | Rich answers and questions in A2UI v1.0: Choices, Cards, Mermaid, Image, an agent's plan | ⚠️ | Mocks only: [`dev/choices-e2e.sh`](dev/choices-e2e.sh), [`dev/cards-e2e.sh`](dev/cards-e2e.sh); the newer question kinds and the plan on the web's mock only. [ADR 0013](docs/architecture/09-architecture-decisions.md), [0075](docs/architecture/09-architecture-decisions.md) |
| Chat | The person's thread list: pinned, archived, ordered, forks nested under their parent | ⚠️ | [`dev/rail-e2e.sh`](dev/rail-e2e.sh) on mocks; dragging a row is not built. [ADR 0042](docs/architecture/09-architecture-decisions.md) (proposed) |
| Chat | Fork a thread from any turn; edit a message into a branch | ⚠️ | Mocks only: [`dev/fork-e2e.sh`](dev/fork-e2e.sh). [ADR 0029](docs/architecture/09-architecture-decisions.md) |
| Chat | Write while an agent works: Send steers it, Stop & send ends it | ⚠️ | Mocks only: [`dev/steer-e2e.sh`](dev/steer-e2e.sh). [ADR 0036](docs/architecture/09-architecture-decisions.md) |
| Chat | Per message: a model, a reasoning level, the interface's language, an access tier; reasoning shown beside the answer | ⚠️ | Mocks only: [`dev/pick-real-e2e.sh`](dev/pick-real-e2e.sh) and [`dev/locale-real-e2e.sh`](dev/locale-real-e2e.sh) on the pinned adam with a scripted model, [`dev/tier-e2e.sh`](dev/tier-e2e.sh) on a mock agent, [`dev/reasoning-e2e.sh`](dev/reasoning-e2e.sh). [ADR 0044](docs/architecture/09-architecture-decisions.md), [0061](docs/architecture/09-architecture-decisions.md), [0085](docs/architecture/09-architecture-decisions.md), [0086](docs/architecture/09-architecture-decisions.md) |
| Chat | Search a person's own threads | ⚠️ | The API is tested on Postgres in CI and by [`dev/search-e2e.sh`](dev/search-e2e.sh); the web's box only on its mock server. [ADR 0068](docs/architecture/09-architecture-decisions.md) (proposed), [`thread-search-v1`](docs/api/thread-search-v1.md) |
| Chat | Prompt library, and a `/` menu with the agent's own commands | ⚠️ | The prompts API is tested on Postgres in CI and by [`dev/prompts-e2e.sh`](dev/prompts-e2e.sh); the page "My prompts" only on the web's mock; the form that fills a prompt is not built and the `/` menu is in progress. [ADR 0070](docs/architecture/09-architecture-decisions.md), [0079](docs/architecture/09-architecture-decisions.md) |
| Chat | Quote a message, copy it as Markdown, export a thread; read aloud; the keyboard help | ⚠️ | The web's mock server only. [`thread-markdown-v1`](docs/api/thread-markdown-v1.md), [ADR 0078](docs/architecture/09-architecture-decisions.md) |
| Chat | Share a thread by a revocable link, signed-in or public | ✅ | [`dev/share-e2e.sh`](dev/share-e2e.sh) through the real oauth2-proxy edge in CI. [ADR 0040](docs/architecture/09-architecture-decisions.md) |
| Chat | Deleting a thread erases it and its files | ✅ | [`dev/delete-e2e.sh`](dev/delete-e2e.sh) on Postgres and the artifact volume in CI. [ADR 0043](docs/architecture/09-architecture-decisions.md) (proposed) |
| Chat | Attachments from the browser; a person's memory | 🚧 | Attachments: the server half, no control in the web ([`attachments`](docs/api/attachments.md)). Memory: the core's types and rules only ([ADR 0091](docs/architecture/09-architecture-decisions.md)) |
| Chat | Still to build: temporary chats, tags, import, an artifacts panel, French; the components List, Stepper, Web view; trusted components | 📋 | [ADR 0067](docs/architecture/09-architecture-decisions.md), [0083](docs/architecture/09-architecture-decisions.md), [MVP: post-MVP](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md#post-mvp) |
| Access | Sign-in and roles: an OAuth2 resource server behind oauth2-proxy, the web's own DPoP tokens; nobody reads another person's thread | ⚠️ | [`dev/rbac-e2e.sh`](dev/rbac-e2e.sh) through the real oauth2-proxy and [`dev/browser-auth-e2e.sh`](dev/browser-auth-e2e.sh), both with a mock issuer; a real identity provider is *unverified*. [ADR 0033](docs/architecture/09-architecture-decisions.md), [0039](docs/architecture/09-architecture-decisions.md), [0054](docs/architecture/09-architecture-decisions.md) |
| Access | Limits per person before a run starts | 🚧 | Per-role limits in the configuration and a refusal over the messages per minute; the rest of the record is not built. [ADR 0081](docs/architecture/09-architecture-decisions.md) |
| Access | Signed prompts; deleting an account | 🚧 | Ports, a pure statement builder and a test signer; no signing app, no delete route. [ADR 0087](docs/architecture/09-architecture-decisions.md), [0098](docs/architecture/09-architecture-decisions.md) |
| Access | The agent knows who the person is; a linked GitHub account | 📋 | Accepted, nothing built. [ADR 0064](docs/architecture/09-architecture-decisions.md) |
| Access | An admin dashboard in the web | 📋 | Only its first decision, who may use an agent, is built (the registry row). [ADR 0045](docs/architecture/09-architecture-decisions.md) |
| Tools | MCP tools a deployment lists, attached to a conversation from the UI | ⚠️ | Mocks only: [`dev/tools-e2e.sh`](dev/tools-e2e.sh), the pinned chat agent with a scripted model and a mock search server. [ADR 0024](docs/architecture/09-architecture-decisions.md) |
| Tools | A person's own MCP servers: a token, a key or OAuth, credentials sealed | ⚠️ | Mocks only: [`dev/user-tools-e2e.sh`](dev/user-tools-e2e.sh), [`dev/user-tools-relay-e2e.sh`](dev/user-tools-relay-e2e.sh); the icon an upstream server offers is not built. [ADR 0046](docs/architecture/09-architecture-decisions.md) |
| Tools | Secret stores: sealed in Postgres, or OpenBao | ✅ | Both adapters' testkits run on Postgres and OpenBao in CI. [ADR 0046](docs/architecture/09-architecture-decisions.md) |
| Tools | Requests to a tool server signed for the person | ⚠️ | CI checks the signature with the verifier's own library; no real tool server. [ADR 0080](docs/architecture/09-architecture-decisions.md) |
| Files | Files from agents in an artifact store, on a volume or S3 | ✅ | Both stores' testkits in CI, S3 on RustFS; [`dev/artifact-e2e.sh`](dev/artifact-e2e.sh) on mocks. [ADR 0032](docs/architecture/09-architecture-decisions.md) |
| Files | Large files up through a presigned URL | ⚠️ | The orchestrator's side, on mocks and an S3 stub. [ADR 0058](docs/architecture/09-architecture-decisions.md) |
| Usage | Tokens per model call: the gauge beside Send, the page "Usage" | ⚠️ | Mocks only: [`dev/usage-e2e.sh`](dev/usage-e2e.sh), [`dev/greeting-e2e.sh`](dev/greeting-e2e.sh); the page on the web's mock only. [ADR 0056](docs/architecture/09-architecture-decisions.md) |
| Usage | A usage ledger per person, read by the month | ✅ | On Postgres in CI and by [`dev/usage-ledger-e2e.sh`](dev/usage-ledger-e2e.sh). [ADR 0065](docs/architecture/09-architecture-decisions.md) (proposed) |
| Agents | A live registry of agents, who may use each (its audience), releases from each card | ⚠️ | [`dev/registry-e2e.sh`](dev/registry-e2e.sh) on a mock registry; the platform's own CI read its real registry with an older pin (2026-10-17). [ADR 0022](docs/architecture/09-architecture-decisions.md), [0045](docs/architecture/09-architecture-decisions.md) |
| Agents | kagent agents over plain A2A | ✅ | `kagent-e2e.yml`: real kagent 0.10 and 1.x in kind, a scripted model. [ADR 0055](docs/architecture/09-architecture-decisions.md) |
| Agents | The coder: a chat to a pull request, workspaces of several repositories, a token or a GitHub App | ⚠️ | Mocks only: the pinned adam image with a mock GitHub and a scripted model, [`dev/coder-e2e.sh`](dev/coder-e2e.sh), [`dev/workspace-e2e.sh`](dev/workspace-e2e.sh). A repository's devcontainer as its environment waits on adam ([ADR 0028](docs/architecture/09-architecture-decisions.md)). [ADR 0014](docs/architecture/09-architecture-decisions.md) |
| Agents | A person's own agent, made on the platform before their message | ⚠️ | Mocks only: [`dev/provisioner-e2e.sh`](dev/provisioner-e2e.sh) on a stand-in of the platform. [ADR 0103](docs/architecture/09-architecture-decisions.md) (proposed) |
| Agents | Several agents: mentions and `ask_agent`, child sessions as nested threads | ⚠️ | Mocks only: [`dev/mentions-e2e.sh`](dev/mentions-e2e.sh), [`dev/child-sessions-e2e.sh`](dev/child-sessions-e2e.sh). [ADR 0026](docs/architecture/09-architecture-decisions.md), [0072](docs/architecture/09-architecture-decisions.md) |
| Agents | The browser agent, with obscura as its sidecar | ⚠️ | [`dev/browser-e2e.sh`](dev/browser-e2e.sh), [`dev/chat-browser-e2e.sh`](dev/chat-browser-e2e.sh): real obscura on a local page, a scripted model; no live web page. [ADR 0057](docs/architecture/09-architecture-decisions.md) |
| Agents | Agent-team: several primary agents in one chat | 🚧 | The core's team ledger, its hand-off gate and the presets API; the web draws no team yet. [ADR 0074](docs/architecture/09-architecture-decisions.md), [`teams-v1`](docs/api/teams-v1.md) |
| Agents | Windows: a view onto what a run makes | 🚧 | The port, its URL guard and a fake; no real adapter. [ADR 0092](docs/architecture/09-architecture-decisions.md) |
| Deploy | The Helm chart: Helm 4, Kubernetes 1.37 at least, every secret an ExternalSecret | ✅ | Renders and refusals in CI (`deploy.yml`). [ADR 0041](docs/architecture/09-architecture-decisions.md), [0105](docs/architecture/09-architecture-decisions.md), [chart](deploy/chart/README.md) |
| Deploy | Releases: a tag publishes the orchestrator and web images and the chart at `X.Y.Z`, copied by digest from `main`'s tested builds, signed, never `latest` | ⚠️ | Its dry run on pull requests only; no tag has run `release.yml` yet. [ADR 0106](docs/architecture/09-architecture-decisions.md), [chart: Releases](deploy/chart/README.md#releases) |
| Deploy | Continuous backups of the database to S3, and a restore | ✅ | `backup-e2e.yml` on kind: a base backup, WAL and a restore. Never restored on a real deployment. [ADR 0041](docs/architecture/09-architecture-decisions.md) |
| Deploy | A connection pooler, and a rate limit per client address at the ingress | ✅ | `pooler-e2e.yml` and `ratelimit-e2e.yml` (a real Traefik) on kind. Whether a real ingress gives the right address is open. [chart](deploy/chart/README.md) |
| Deploy | Retention: an idle thread is erased after 90 days | ⚠️ | Built for threads; files, the local journal and the inbox are not swept yet. [ADR 0094](docs/architecture/09-architecture-decisions.md) |
| Apps | Desktop and mobile apps on the one UI (Tauri 2) | ⚠️ | An unsigned Linux bundle is built in CI (`desktop.yml`); the mobile release has not succeeded yet. [ADR 0047](docs/architecture/09-architecture-decisions.md), [`apps/tauri`](apps/tauri/README.md) |
| Apps | The orchestrator embedded in an application, on SQLite | 🚧 | The SQLite store, the library root and resuming a killed application, in CI (`embed`); local agents and the target builds are not finished. [ADR 0076](docs/architecture/09-architecture-decisions.md), [`orch-embed`](orchestrator/crates/embed/README.md) |
| Apps | Push notifications for a person's runs | 🚧 | The core folds the notification intents from the log; no devices, routes or delivery. [ADR 0077](docs/architecture/09-architecture-decisions.md) |
| Later | Schedules, projects, missions, an inspector, a terminal client, cold threads, regions, a network tier, a model endpoint per thread | 📋 | Decided or proposed, nothing built here. [ADR 0062](docs/architecture/09-architecture-decisions.md), [0063](docs/architecture/09-architecture-decisions.md), [0088](docs/architecture/09-architecture-decisions.md), [0093](docs/architecture/09-architecture-decisions.md), [0095](docs/architecture/09-architecture-decisions.md), [0097](docs/architecture/09-architecture-decisions.md), [0099](docs/architecture/09-architecture-decisions.md), [0100](docs/architecture/09-architecture-decisions.md), [0104](docs/architecture/09-architecture-decisions.md) |

## Principles

1. **Protocols only** — no agent host, gateway product or SDK is a hard
   dependency. ([ADR 0007](docs/architecture/09-architecture-decisions.md))
2. **Stateless processes, one event log.**
   ([ADR 0001](docs/architecture/09-architecture-decisions.md))
3. **Verification over consensus.**
   ([ADR 0002](docs/architecture/09-architecture-decisions.md))
4. **git is the artifact.**
   ([ADR 0003](docs/architecture/09-architecture-decisions.md))
5. **The orchestrator never sees a protocol** — adapters around a pure core.
   ([orchestrator](docs/orchestrator.md))

## Documents

| Document | What it covers |
|---|---|
| [Architecture](docs/architecture.md) | Components, agent hosts, **as built** (component diagram, a chat turn over AG-UI, thread state, how AG-UI is served), the target job flow and lifecycle, where it runs |
| [Orchestrator](docs/orchestrator.md) | Ports & adapters, the crate dependency graph, event flow (design against built), outbox lifecycle, transition table, core types, data model, live updates (how AG-UI streams come from the log), testing |
| [Orchestrator workspace](orchestrator/README.md) | Running it, configuration, shutdown, error classes; each crate has its own README (role, API, environment, tests) |
| [MVP](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/mvp.md) | Build order, smallest working loop first, with what is built |
| [API contract](docs/api/chat-api.yaml) | OpenAPI 3.1: the resource API (agents, threads, cancel, health), the AG-UI operations (the legacy REST interaction endpoints were removed on 2026-09-30) |
| [AG-UI binding](docs/api/agui.md) | How the orchestrator speaks AG-UI 1.0: run and connect endpoints, log-to-AG-UI mapping, `vymalo.*` schemas |
| [Webhooks](docs/api/webhooks.md) | CI results by webhook: the generic signed shape (built) and the GitHub adapter (planned): headers, HMAC, body, conclusions, response codes, a worked signature and known-answer vectors |
| [Model injector](docs/api/model-injector.md) | The internal model path: who the injector is, what it checks before a model call (the agent pod's service-account token, a run id, the run's live lease), its refusals, and why `Authorization` and `x-account-id` at the model endpoint are the injector's statement and not the client's |
| [API index](docs/api/README.md) | What is in `docs/api/`, and the optional A2A extensions the orchestrator speaks (**every one, with its status and who uses it, in [one table](docs/api/extensions.md)**; the first two: [`ui-catalog/v1`](docs/api/ui-catalog-v1.md) (the web's component catalog, sent to agents) and [`thread-tools/v1`](docs/api/thread-tools-v1.md) (a per-thread MCP endpoint for agents, with an HMAC token); contracts accepted 2026-10-01 and built (the catalog handshake, the thread tools with their token and `get_ui_catalog`), except what [`thread-tools/v1`](docs/api/thread-tools-v1.md) marks as later slices; the later ones, `usage`, `uploads`, `network-tier` and `model-relay` among them, are in the table) |
| [Deployment chart](deploy/chart/README.md) | A real deployment on Kubernetes ([ADR 0041](docs/architecture/09-architecture-decisions.md)): the Helm chart, the AWS secret's properties and which pod reads each, the owner's manual steps, the Keycloak client ([`deploy/keycloak`](deploy/keycloak/README.md)) |
| [Open questions](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/open-questions.md) | Open, closed, and moved to the platform |
| [Lessons from Agent Canvas](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/docs/lessons-from-agent-canvas.md) | What running OpenHands Agent Canvas taught us, as requirements |

### API catalogue

The orchestrator serves a public API catalogue at `/.well-known/api-catalog`, as [RFC 9727](https://www.rfc-editor.org/rfc/rfc9727.html)
defines it. It is a Linkset (`application/linkset+json; profile="https://www.rfc-editor.org/info/rfc9727"`, arrays as in
[RFC 9264](https://www.rfc-editor.org/rfc/rfc9264.html)). It lists the resource API, its documentation and its health endpoint. It needs no sign-in. The optional `catalog`
section of the configuration file sets the origin and the APIs. The edge does not route the path yet. See
[the contract](docs/api/api-catalog.md) and [ADR 0117](docs/architecture/09-architecture-decisions.md).

## Decisions

[Arc42 section 9](docs/architecture/09-architecture-decisions.md) lists the decisions by number and title.

## Local development

`compose.yaml` runs everything except the agents' real work: Postgres, two
[WireMock](https://wiremock.org/) stand-ins for an A2A 1.0 coding agent, and, with the `app`
profile, the real orchestrator and chat UI behind one origin, plus the default agent, adam-coder (shown as Adam, ADR 0049)
([ADR 0014](docs/architecture/09-architecture-decisions.md)), on scripted mocks of its
model, GitHub and git remote, and a CI stand-in, and two more agents that are only a folder each, a chat and a researcher
([Several agents](dev/README.md#several-agents)). Docker with Compose v2 is all it needs; the mocks need no agent host,
model or GitHub token. **Start with [Test it locally](dev/README.md#test-it-locally)** (prerequisites, URLs, what the chat shows, MCP,
going live, troubleshooting); the rest of [`dev/README.md`](dev/README.md) is the reference and the scenarios.

```sh
docker compose up -d --wait                          # postgres + mocks: nothing is built, seconds
docker compose --profile app up --build              # the whole system (first build takes minutes, the coder image is 2.9 GB); add -d --wait to return when healthy
open http://127.0.0.1:8080                           # the chat UI; the coder is preselected, "Mock coder" is one click away
dev/e2e-all.sh                                       # every scenario against the running stack, then a summary (curl, jq, git, openssl)
dev/greeting-e2e.sh                                  # or one of them: "hi" gets a greeting that says the coder's name, not a request for a task
dev/agents-e2e.sh                                    # or one of them: the coder, a chat and a researcher each answer in their role (the researcher cites a mock search result)
dev/coder-e2e.sh                                     # or one of them: a chat message becomes a pull request, gated on the coder's checks and CI
dev/ci-e2e.sh                                        # a gated mock agent: a signed CI report sends it back, then ends the job
dev/try-thread.sh "add a health endpoint"            # or drive a mock thread from the terminal (curl, jq)
dev/mcp-e2e.sh                                       # or start a job as an MCP client would, with a bearer token (curl, jq)
docker compose --profile app down -v                 # stop and forget the database
```

The `split` profile adds two workers, so the orchestrator can run as a control plane beside them
([`dev/README.md`](dev/README.md#the-split-profile-a-control-plane-and-two-workers)):

```sh
ORCHESTRATOR_ROLE=control-plane docker compose --profile app --profile split up -d --build --wait
dev/split-e2e.sh                                     # kills the worker that holds a task; the other finishes it
```

| Profile | Services | Ports on 127.0.0.1 |
|---|---|---|
| default | `postgres`, `mock-agent`, `mock-agent-releases`, `mock-verifier` | 5432, 8081, 8082, 8083 |
| `app` | + `orchestrator`, `web`, `edge` | 8080 (`/api/*` to the orchestrator, the rest to the UI) |
| `split` | + `orchestrator-worker-1`, `orchestrator-worker-2` (dispatcher only; beside `app`, with `ORCHESTRATOR_ROLE=control-plane`) | none published |
| `app` | + `coder`, `coder-postgres`, `mock-openai`, `mock-github`, `git-server` (the default agent and its mocks), `mock-ci` (a CI stand-in: the coder is gated on its own checks and on CI and ends `done` when `mock-ci` has reported the pushed commit, [`dev/README.md`](dev/README.md#ci-the-gate-by-webhook)), `mock-mcp-search` (a mock web-search MCP server with canned results, [`dev/README.md`](dev/README.md#mock-web-search-mcp)), `chat`, `researcher`, `agents-postgres` and `mock-model` (two more agents, each only a folder under [`dev/agents/`](dev/agents/) served by `adam-agent` from the coder's image, on a scripted model; the researcher searches through the mock web search; [Several agents](dev/README.md#several-agents), and [how to add a fourth](dev/README.md#add-a-fourth-agent-by-writing-a-folder)). The coder reads its agent folder (name, card, instructions) from [`dev/coder/agent/`](dev/coder/agent/instructions.md), mounted at `/etc/adam/agent`: edit it and `docker compose --profile app up -d coder`, no rebuild ([Change what the coder says](dev/README.md#change-what-the-coder-says)) | 8090 (`coder`), 8091 (`mock-openai`), 8092 (`mock-github`), 8093 (`git-server`), 8094 (`mock-model`), 8096 (`mock-mcp-search`), 8097 (`chat`), 8098 (`researcher`); `coder-postgres` and `agents-postgres` are not published |
| `smee` | + `smee`, `smee-proxy` (opt-in: forwards GitHub webhooks from smee.io, a third party that sees them; needs `SMEE_URL`) | none published |
| `local-agent` | `orchestrator-local`, `local-postgres` (opt-in: the orchestrator built with `agent-local`, hosting an `echo` agent) | 8095 |

To point the coder at a real model and GitHub, copy [`.env.example`](.env.example) to `.env` and add the override:
`docker compose -f compose.yaml -f compose.live.yaml --profile app up --build` (Compose v2.24.4 or newer;
[`dev/README.md`](dev/README.md#going-live)).

Locally the sign-in is real and costs nothing to use: the `edge` proxy asks a real oauth2-proxy, which signs a browser in at `mock-oidc`, a mock issuer
that approves it as `dev@example.com` (a user; `admin@example.com` is an administrator), and the orchestrator validates the token as an OAuth2 resource server;
the scripts get a token from the mock. It is for a laptop, never for production
([`dev/README.md`](dev/README.md#sign-in-a-mock-issuer-and-oauth2-proxy)).

To run the code you are changing against the mocks (compose supplies only the infrastructure):

| Variable | Value | For |
|---|---|---|
| `DATABASE_URL` | `postgres://postgres:postgres@localhost:5432/orch` | the orchestrator |
| `AGENTS_FILE` | `dev/agents.local.yaml` (agents on `127.0.0.1:8081`/`8082`/`8083`) | the orchestrator |
| `MOCK_AGENT_TOKEN` | `dev-mock-token` (any non-empty value; the mocks only require a bearer) | the orchestrator, named by `tokenEnv` |
| `AUTH_DEV_USER` | `dev@example.com` | the orchestrator without the edge proxy |
| `ORCH_TEST_DATABASE_URL` | `postgres://postgres:postgres@localhost:5432/orch_test` | `cargo test --workspace` |
| `ORCH_TEST_MOCK_AGENT_URL`, `ORCH_TEST_MOCK_AGENT_RELEASES_URL`, `ORCH_TEST_MOCK_VERIFIER_URL` | `http://127.0.0.1:8081`, `http://127.0.0.1:8082`, `http://127.0.0.1:8083` | `cargo test -p orch-e2e --test wiremock_agent` |

The mock agent picks its script from a word in your message:

| Say | The thread |
|---|---|
| anything else | works, opens a "pull request" artifact, ends `done` |
| `ask` | asks a question and ends `blocked`; answer it in the same thread |
| `fail` / `reject` / `error` | ends `failed` (agent failure / agent rejection / JSON-RPC error) |
| `slow` | like the default, over 8 seconds |

`mock-agent-releases` declares the release-channels extension, so only it has a **Release** group in the
agent menu of a new chat: channels `production`, `staging`, `latest` and three revisions. Ports can be moved with
`POSTGRES_PORT`, `MOCK_AGENT_PORT`, `MOCK_AGENT_RELEASES_PORT`, `MOCK_VERIFIER_PORT`, `EDGE_PORT`, `CODER_PORT`,
`MOCK_OPENAI_PORT`, `MOCK_GITHUB_PORT`, `GIT_SERVER_PORT`, `MOCK_MODEL_PORT`, `MOCK_MCP_SEARCH_PORT`, `CHAT_PORT` and `RESEARCHER_PORT`. CI keeps the mocks
honest: [`compose.yml`](.github/workflows/compose.yml) starts them, runs
[`dev/check-mocks.sh`](dev/check-mocks.sh) (and [`dev/check-agent-mocks.sh`](dev/check-agent-mocks.sh) for the mock web search and the agents' scripted models) and the real orchestrator client against them, and
[`coder-e2e.yml`](.github/workflows/coder-e2e.yml) runs the whole `app` profile, coder included, and
checks that the mocks and the agent folder vendored under `dev/coder` still equal upstream.

The coder, the chat and the researcher are not reachable from an orchestrator running on the host (their cards advertise
`http://coder:8080/` and so on), so `dev/agents.local.yaml` leaves them out.

## Related

- **another-agentic-platform** — the agent platform: versioned agent services,
  release channels, runtimes, harnesses. This system consumes it over A2A like
  any other host, with an optional release picker.

## Roadmap and contributing

- [`ROADMAP.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/ROADMAP.md): where the project is going (milestones M1 to M5), what is left, and what you can pick up.
  Every piece of work is a GitHub issue.
- [`CONTRIBUTING.md`](CONTRIBUTING.md): how to build, test and open a pull request.
- [`SECURITY.md`](SECURITY.md): how to report a vulnerability privately.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Vendored agent skills keep their own
licenses; see [third-party-notices.md](third-party-notices.md).
